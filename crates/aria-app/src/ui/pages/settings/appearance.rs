//! The custom colour scheme's editor and the interface size (since 0.5.6), in the General card.

use aria_core::{
    i18n::Localizer,
    settings::{
        CustomColours, Rgb, Scheme, Settings, UI_SCALE_MAX, UI_SCALE_MIN, USER_SCHEME_NAME_MAX,
        USER_SCHEMES_MAX, UserScheme,
    },
};
use eframe::egui::{Button, ComboBox, Slider, TextEdit, TextStyle, Ui};

use super::{caption, divider, row};
use crate::ui::theme::Palette;

/// Where one editable colour is kept.
type Field = fn(&mut CustomColours) -> &mut Rgb;

/// Each editable colour: its message id and where it is kept.
const TOKENS: [(&str, Field); 8] = [
    ("custom-bg", |c| &mut c.bg),
    ("custom-surface", |c| &mut c.surface),
    ("custom-raised", |c| &mut c.raised),
    ("custom-border", |c| &mut c.border),
    ("custom-text", |c| &mut c.text),
    ("custom-muted", |c| &mut c.muted),
    ("custom-accent", |c| &mut c.accent),
    ("custom-danger", |c| &mut c.danger),
];

/// A new scheme of the user's own, from the colours shown now, named "My scheme N".
pub(super) fn new_scheme(tr: &Localizer, s: &mut Settings) {
    if s.user_schemes.len() >= USER_SCHEMES_MAX {
        return;
    }
    let mut args = aria_core::i18n::FluentArgs::new();
    args.set("number", s.user_schemes.len() + 1);
    let name = tr.tr_args("custom-new-name", &args).into_owned();
    let mine = UserScheme {
        name,
        dark: Some(Palette::for_theme(eframe::egui::Theme::Dark, s).to_custom()),
        light: Some(Palette::for_theme(eframe::egui::Theme::Light, s).to_custom()),
    };
    s.user_schemes.push(mine);
    s.user_scheme = s.user_schemes.len() - 1;
    s.scheme = Scheme::Custom;
}

/// The chosen scheme of the user's own: its name, a delete button, its colours for the theme
/// shown now, a menu to start them from a ready-made scheme, and a warning when they read
/// badly. Shown only while one of the user's schemes is chosen.
pub(super) fn custom_colours(ui: &mut Ui, tr: &Localizer, p: &Palette, s: &mut Settings) {
    let dark = ui.visuals().dark_mode;
    let current = Palette::base(s, dark).to_custom();
    let index = s.user_scheme;
    let Some(mine) = s.user_schemes.get_mut(index) else {
        return;
    };
    let name = tr.tr("custom-name");
    let mut delete = false;
    row(ui, p, &name, |ui| {
        let mut text = mine.name.clone();
        let edit = TextEdit::singleline(&mut text)
            .char_limit(USER_SCHEME_NAME_MAX)
            .desired_width(180.0);
        if ui.add(edit).accessible_name(&*name).changed() {
            mine.name = text;
        }
    });
    // Its own row: beside the name field a pointer could not reach it.
    super::buttons_row(ui, |ui| {
        if ui.add(Button::new(tr.tr("custom-delete"))).clicked() {
            delete = true;
        }
    });
    if delete {
        s.user_schemes.remove(index);
        if s.user_schemes.is_empty() {
            s.scheme = Scheme::Teal;
            s.user_scheme = 0;
        } else {
            s.user_scheme = index.saturating_sub(1);
        }
        return;
    }
    let slot = if dark {
        &mut mine.dark
    } else {
        &mut mine.light
    };
    let mut colours = slot.unwrap_or(current);
    let hint = tr.tr(if dark {
        "custom-editing-dark"
    } else {
        "custom-editing-light"
    });
    caption(ui, p, &hint, TextStyle::Small);
    let start = tr.tr("custom-start-from");
    row(ui, p, &start, |ui| {
        ComboBox::from_id_salt("aria_custom_start")
            .selected_text(tr.tr("custom-choose"))
            .show_ui(ui, |ui| {
                for scheme in Scheme::READY {
                    if ui.selectable_label(false, tr.tr(scheme.key())).clicked() {
                        colours = Palette::of(scheme, dark).to_custom();
                    }
                }
            })
            .response
            .accessible_name(&*start);
    });
    for (key, field) in TOKENS {
        let label = tr.tr(key);
        row(ui, p, &label, |ui| {
            let colour = field(&mut colours);
            let mut srgb = [colour.r, colour.g, colour.b];
            let padding = ui.spacing().button_padding.y;
            ui.spacing_mut().interact_size.y =
                ui.text_style_height(&TextStyle::Button) + 2.0 * padding;
            if ui
                .color_edit_button_srgb(&mut srgb)
                .accessible_name(&*label)
                .changed()
            {
                let [r, g, b] = srgb;
                *colour = Rgb { r, g, b };
            }
        });
    }
    if !Palette::from_custom(&colours).readable() {
        let warning = tr.tr("custom-hard-to-read");
        ui.colored_label(p.danger, &*warning);
    }
    if Some(colours) != *slot && (slot.is_some() || colours != current) {
        *slot = Some(colours);
    }
    divider(ui);
}

/// The picture behind the pages: choose or remove it, how strongly it is veiled, and whether it
/// is also behind the full-screen record.
pub(super) fn background(ui: &mut Ui, ctx: &mut super::PageCtx<'_>, s: &mut Settings) {
    let (tr, p) = (ctx.tr, ctx.palette);
    let name = tr.tr("settings-background");
    row(ui, &p, &name, |ui| {
        if s.background.is_some() && ui.button(tr.tr("settings-background-remove")).clicked() {
            s.background = None;
        }
        let choose = ui
            .add_enabled(
                ctx.paths_available,
                Button::new(tr.tr("settings-background-choose")),
            )
            .accessible_name(&*name);
        if choose.clicked() {
            ctx.out.push(super::PageAction::ChooseBackground);
        }
    });
    if s.background.is_some() {
        let dim = tr.tr("settings-background-dim");
        row(ui, &p, &dim, |ui| {
            let mut percent = (s.background_dim * 100.0).round();
            let slider = Slider::new(
                &mut percent,
                0.0..=(aria_core::settings::BACKGROUND_DIM_MAX * 100.0),
            )
            .step_by(5.0)
            .suffix(" %");
            if ui.add(slider).accessible_name(&*dim).changed() {
                s.background_dim = percent / 100.0;
            }
        });
        let full = tr.tr("settings-background-full-screen");
        row(ui, &p, &full, |ui| {
            let checkbox = eframe::egui::Checkbox::without_text(&mut s.background_full_screen);
            ui.add(checkbox).accessible_name(&*full);
        });
    }
    divider(ui);
}

/// The size of the whole interface, from 80 % to 150 %.
pub(super) fn ui_scale(ui: &mut Ui, tr: &Localizer, p: &Palette, s: &mut Settings) {
    let name = tr.tr("settings-ui-scale");
    row(ui, p, &name, |ui| {
        let mut percent = (s.ui_scale * 100.0).round();
        let slider = Slider::new(
            &mut percent,
            (UI_SCALE_MIN * 100.0)..=(UI_SCALE_MAX * 100.0),
        )
        .step_by(5.0)
        .suffix(" %");
        // Applied when the drag ends: the page must not move under the pointer while it drags.
        let response = ui.add(slider).accessible_name(&*name);
        if response.drag_stopped() || (response.changed() && !response.dragged()) {
            s.ui_scale = percent / 100.0;
        }
    });
}
