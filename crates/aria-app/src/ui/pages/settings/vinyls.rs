//! The record's finish, and vinyls of the user's own (since 0.5.7): each a name, a style, and
//! its colours or a picture.

use aria_core::{
    i18n::Localizer,
    settings::{
        Rgb, Settings, USER_SCHEME_NAME_MAX, USER_VINYLS_MAX, UserVinyl, VinylFinish, VinylStyle,
        default_vinyl_colours,
    },
};
use eframe::egui::{
    self, Button, Color32, ComboBox, Sense, TextEdit, TextStyle, TextureHandle, Ui,
};

use super::{PageAction, PageCtx, buttons_row, caption, divider, row};
use crate::ui::theme::Palette;
use crate::ui::vinyl::{draw, finish, finish_key};

/// The side of the preview, in points.
const PREVIEW: f32 = 112.0;

/// The finish menu, and the chosen vinyl of the user's own under it.
pub(super) fn show(ui: &mut Ui, ctx: &mut PageCtx<'_>, s: &mut Settings) {
    let (tr, p) = (ctx.tr, ctx.palette);
    let name = tr.tr("vinyl-finish");
    row(ui, &p, &name, |ui| finish_combo(ui, tr, &name, s));
    if s.vinyl_finish == VinylFinish::Custom && s.user_vinyl < s.user_vinyls.len() {
        divider(ui);
        editor(ui, ctx, s);
    }
}

/// What a vinyl of the user's own is called in menus.
fn label_of(tr: &Localizer, vinyl: &UserVinyl) -> String {
    if vinyl.name.is_empty() {
        tr.tr("vinyl-finish-custom").into_owned()
    } else {
        vinyl.name.clone()
    }
}

/// The message id of a style's name.
fn style_key(style: VinylStyle) -> &'static str {
    match style {
        VinylStyle::Solid => "vinyl-style-solid",
        VinylStyle::Splatter => "vinyl-style-splatter",
        VinylStyle::Marble => "vinyl-style-marble",
        VinylStyle::Picture => "vinyl-style-picture",
    }
}

/// Aria's finishes, then the user's own vinyls, then "New vinyl…".
fn finish_combo(ui: &mut Ui, tr: &Localizer, name: &str, s: &mut Settings) {
    let shown = match (s.vinyl_finish, s.user_vinyls.get(s.user_vinyl)) {
        (VinylFinish::Custom, Some(mine)) => label_of(tr, mine),
        (finish, _) => tr.tr(finish_key(finish)).into_owned(),
    };
    ComboBox::from_id_salt("aria_vinyl_finish")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for choice in VinylFinish::ALL {
                if ui
                    .selectable_label(s.vinyl_finish == choice, tr.tr(finish_key(choice)))
                    .clicked()
                {
                    s.vinyl_finish = choice;
                }
            }
            for index in 0..s.user_vinyls.len() {
                let chosen = s.vinyl_finish == VinylFinish::Custom && s.user_vinyl == index;
                if ui
                    .selectable_label(chosen, label_of(tr, &s.user_vinyls[index]))
                    .clicked()
                {
                    s.vinyl_finish = VinylFinish::Custom;
                    s.user_vinyl = index;
                }
            }
            if s.user_vinyls.len() < USER_VINYLS_MAX {
                ui.separator();
                if ui.selectable_label(false, tr.tr("vinyl-new")).clicked() {
                    new_vinyl(tr, s);
                }
            }
        })
        .response
        .accessible_name(name);
}

/// A new vinyl of the user's own, named "My vinyl N", worn at once.
fn new_vinyl(tr: &Localizer, s: &mut Settings) {
    if s.user_vinyls.len() >= USER_VINYLS_MAX {
        return;
    }
    let mut args = aria_core::i18n::FluentArgs::new();
    args.set("number", s.user_vinyls.len() + 1);
    s.user_vinyls.push(UserVinyl {
        name: tr.tr_args("vinyl-new-name", &args).into_owned(),
        style: VinylStyle::Solid,
        colours: default_vinyl_colours(),
        picture: None,
    });
    s.user_vinyl = s.user_vinyls.len() - 1;
    s.vinyl_finish = VinylFinish::Custom;
}

/// The chosen vinyl: its name, a delete button, its style, and its colours with a preview or
/// its picture.
fn editor(ui: &mut Ui, ctx: &mut PageCtx<'_>, s: &mut Settings) {
    let (tr, p) = (ctx.tr, ctx.palette);
    let index = s.user_vinyl;
    let Some(mine) = s.user_vinyls.get_mut(index) else {
        return;
    };
    let name = tr.tr("vinyl-name");
    row(ui, &p, &name, |ui| {
        let mut text = mine.name.clone();
        let edit = TextEdit::singleline(&mut text)
            .char_limit(USER_SCHEME_NAME_MAX)
            .desired_width(180.0);
        if ui.add(edit).accessible_name(&*name).changed() {
            mine.name = text;
        }
    });
    let mut delete = false;
    buttons_row(ui, |ui| {
        if ui.add(Button::new(tr.tr("vinyl-delete"))).clicked() {
            delete = true;
        }
    });
    if delete {
        s.user_vinyls.remove(index);
        if s.user_vinyls.is_empty() {
            s.vinyl_finish = VinylFinish::Black;
            s.user_vinyl = 0;
        } else {
            s.user_vinyl = index.saturating_sub(1);
        }
        return;
    }
    let style = tr.tr("vinyl-style");
    row(ui, &p, &style, |ui| {
        ComboBox::from_id_salt("aria_vinyl_style")
            .selected_text(tr.tr(style_key(mine.style)))
            .show_ui(ui, |ui| {
                for choice in VinylStyle::ALL {
                    if ui
                        .selectable_label(mine.style == choice, tr.tr(style_key(choice)))
                        .clicked()
                    {
                        mine.style = choice;
                    }
                }
            })
            .response
            .accessible_name(&*style);
    });
    if mine.style == VinylStyle::Picture {
        let label = tr.tr("vinyl-picture");
        let paths_available = ctx.paths_available;
        let mut choose = false;
        row(ui, &p, &label, |ui| {
            let button = Button::new(tr.tr("vinyl-picture-choose"));
            choose = ui.add_enabled(paths_available, button).clicked();
        });
        if choose {
            ctx.out.push(PageAction::ChooseVinylPicture);
        }
        if mine.picture.is_none() {
            caption(ui, &p, &tr.tr("vinyl-picture-none"), TextStyle::Small);
        }
        return;
    }
    let keys: &[&str] = if mine.style == VinylStyle::Solid {
        &["vinyl-colour"]
    } else {
        &[
            "vinyl-colour-main",
            "vinyl-colour-second",
            "vinyl-colour-third",
        ]
    };
    for (key, colour) in keys.iter().zip(mine.colours.iter_mut()) {
        colour_row(ui, &p, &tr.tr(key), colour);
    }
    preview(ui, tr, &p, mine);
}

/// One colour well in its row.
fn colour_row(ui: &mut Ui, p: &Palette, label: &str, colour: &mut Rgb) {
    row(ui, p, label, |ui| {
        let mut srgb = [colour.r, colour.g, colour.b];
        let padding = ui.spacing().button_padding.y;
        ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Button) + 2.0 * padding;
        if ui
            .color_edit_button_srgb(&mut srgb)
            .accessible_name(label)
            .changed()
        {
            let [r, g, b] = srgb;
            *colour = Rgb { r, g, b };
        }
    });
}

/// The vinyl as the record will wear it, rendered again only when it changes.
fn preview(ui: &mut Ui, tr: &Localizer, p: &Palette, vinyl: &UserVinyl) {
    let Some((look, colours)) = finish::drawn(vinyl) else {
        return;
    };
    let key = draw::finish_key(look, &colours);
    let id = egui::Id::unique("aria_vinyl_preview");
    let cached = ui
        .ctx()
        .data(|d| d.get_temp::<(u64, TextureHandle)>(id))
        .filter(|(k, _)| *k == key)
        .map(|(_, texture)| texture);
    let texture = cached.unwrap_or_else(|| {
        let image = finish::render(look, &colours, (PREVIEW * 2.0) as u32);
        let size = [image.width() as usize, image.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
        let texture =
            ui.ctx()
                .load_texture("aria-vinyl-preview", pixels, egui::TextureOptions::LINEAR);
        ui.ctx()
            .data_mut(|d| d.insert_temp(id, (key, texture.clone())));
        texture
    });
    let label = tr.tr("vinyl-preview");
    row(ui, p, &label, |ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(PREVIEW, PREVIEW), Sense::hover());
        let painter = ui.painter();
        painter.circle_filled(rect.center(), PREVIEW / 2.0, Color32::from_rgb(14, 14, 16));
        crate::artwork::paint_cover(painter, rect, (PREVIEW / 2.0) as u8, &texture);
    });
}
