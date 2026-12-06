//! The Settings page: General, Playback, Soundboard, Library, Advanced and About, each a card
//! of rows, and the dialog that confirms a reset, a folder's removal or clearing the artwork cache.

mod appearance;
mod equalizer;
mod library;
mod playback;
mod soundboard;
mod spotify;
mod vinyls;

use aria_core::{
    i18n::Localizer,
    settings::{Language, LogLevel, Rgb, Scheme, Settings, Theme, UpdateChecks},
    update_service::{UpdateRequest, UpdateStatus},
};
use aria_library::FolderId;
use eframe::egui::{
    Align, Button, Checkbox, Color32, ComboBox, Direction, Frame, Id, Label, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Separator, Shape, Sides, Stroke, StrokeKind, TextStyle, Ui,
    WidgetInfo, accesskit::Role, epaint::RectShape, vec2,
};

use super::{PageAction, PageCtx};
use crate::{
    nav::Route,
    ui::{
        theme::{
            Palette, fonts,
            visuals::{SPACE, TITLE_SIZE},
        },
        widgets::{Confirm, confirm_dialog, section_header},
    },
};

/// Aria's version, from its manifest.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Aria's license, from its manifest: the SPDX expression `MIT OR Apache-2.0`.
const LICENSE: &str = env!("CARGO_PKG_LICENSE");
/// The user guide of this version (since 0.6.2): the guide as it was at this version's tag, so
/// it describes the Aria that is installed.
const GUIDE_BASE: &str = concat!(
    "https://github.com/Hixenov/Aria/blob/v",
    env!("CARGO_PKG_VERSION"),
    "/docs/guide/"
);

/// The guide's index in `language` where there is a translation (Russian, since 0.6.3), and the
/// English one otherwise.
fn guide_url(language: Language) -> String {
    match language {
        Language::Ru => format!("{GUIDE_BASE}ru/README.md"),
        Language::En | Language::Hy => format!("{GUIDE_BASE}README.md"),
    }
}

/// Widest the cards get, so a row stays easy to scan in a wide window.
const MAX_WIDTH: f32 = 640.0;
/// Below this card width, a row's controls go under its label instead of beside it.
const STACK_BELOW: f32 = 420.0;
/// Height of a row.
const ROW_HEIGHT: f32 = 40.0;
/// Corner radius of a card, and of the theme switch.
const CARD_RADIUS: u8 = 8;
/// Gap around and between the theme switch's buttons.
const SEGMENT_GAP: i8 = 2;
/// Width of the theme switch's outline.
const TRACK_STROKE: f32 = 1.0;
/// Width of a combo box.
const COMBO_WIDTH: f32 = 180.0;
/// Id of the confirmation dialog.
const DIALOG_ID: &str = "aria_reset_dialog";
/// Where the open dialog's kind is kept between frames.
const DIALOG_KIND_ID: &str = "aria_settings_dialog_kind";

/// What the confirmation dialog asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialog {
    /// Restore the default settings.
    Reset,
    /// Take a folder out of the library.
    RemoveFolder(FolderId),
    /// Delete the saved artwork thumbnails.
    ClearArtwork,
    /// Forget every recorded play.
    ClearHistory,
    /// Sign out of Spotify.
    SpotifyDisconnect,
}

/// Opens the confirmation dialog for `dialog`.
fn open_dialog(ui: &Ui, modal_open: &mut bool, dialog: Dialog) {
    ui.data_mut(|data| data.insert_temp(Id::unique(DIALOG_KIND_ID), dialog));
    *modal_open = true;
}

/// The theme choices, in the order shown.
const THEMES: [Theme; 3] = [Theme::Dark, Theme::Light, Theme::System];
/// The language choices: the OS language, then each language by its own name.
const LANGUAGES: [Option<Language>; 4] = [
    None,
    Some(Language::En),
    Some(Language::Ru),
    Some(Language::Hy),
];
/// The log levels, least verbose first.
const LOG_LEVELS: [LogLevel; 5] = [
    LogLevel::Error,
    LogLevel::Warn,
    LogLevel::Info,
    LogLevel::Debug,
    LogLevel::Trace,
];

/// Draws the page, and the reset dialog while it is open.
pub fn show(ui: &mut Ui, ctx: &mut PageCtx<'_>) {
    section_header(ui, &ctx.tr.tr(Route::Settings.label_key()));
    ui.add_space(SPACE[3]);

    let mut settings = ctx.settings.clone();
    let id = Id::unique(CATEGORY_ID);
    let mut category: Category = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let every = ui
        .data(|data| data.get_temp::<bool>(Id::unique(SHOW_ALL_ID)))
        .unwrap_or(false);
    let narrow = ui.available_width() < NAV_BESIDE_FROM;
    if every {
        ScrollArea::vertical()
            .id_salt("aria_settings")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(MAX_WIDTH));
                for category in Category::ALL {
                    category_cards(ui, ctx, &mut settings, category);
                }
            });
    } else if narrow {
        // Too narrow for a column: the categories wrap above the cards.
        ui.horizontal_wrapped(|ui| category_buttons(ui, ctx.tr, &mut category));
        ui.add_space(SPACE[2]);
        show_cards(ui, ctx, &mut settings, category);
    } else {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(NAV_WIDTH, ui.available_height()),
                Layout::top_down_justified(Align::Min),
                |ui| category_buttons(ui, ctx.tr, &mut category),
            );
            ui.add_space(SPACE[3]);
            ui.vertical(|ui| show_cards(ui, ctx, &mut settings, category));
        });
    }
    ui.data_mut(|data| data.insert_temp(id, category));
    if settings != *ctx.settings {
        ctx.out.push(PageAction::UpdateSettings(settings));
    }

    if *ctx.modal_open {
        settings_dialog(ui, ctx);
    }
}

/// Where "every category at once" is kept.
const SHOW_ALL_ID: &str = "aria_settings_show_all";

/// Shows every category's cards on one page, one after the other (as before 0.5.7), instead of
/// one category at a time. The tests that reach across categories turn this on.
pub fn show_every_category(ctx: &eframe::egui::Context) {
    ctx.data_mut(|data| data.insert_temp(Id::unique(SHOW_ALL_ID), true));
}

/// Where the chosen category is kept between frames.
const CATEGORY_ID: &str = "aria_settings_category";
/// The width of the categories' column.
const NAV_WIDTH: f32 = 170.0;
/// Below this page width the categories wrap above the cards instead.
const NAV_BESIDE_FROM: f32 = 640.0;

/// The settings' categories (since 0.5.7), each its own view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Category {
    #[default]
    General,
    Appearance,
    Playback,
    Equalizer,
    Lyrics,
    Library,
    Soundboard,
    Spotify,
    Updates,
    Advanced,
    About,
}

impl Category {
    /// Every category, in the order the list shows them.
    pub(crate) const ALL: [Category; 11] = [
        Category::General,
        Category::Appearance,
        Category::Playback,
        Category::Equalizer,
        Category::Lyrics,
        Category::Library,
        Category::Soundboard,
        Category::Spotify,
        Category::Updates,
        Category::Advanced,
        Category::About,
    ];

    /// The message id of its name.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Category::General => "settings-cat-general",
            Category::Appearance => "settings-cat-appearance",
            Category::Playback => "settings-cat-playback",
            Category::Equalizer => "settings-cat-equalizer",
            Category::Lyrics => "settings-cat-lyrics",
            Category::Library => "settings-cat-library",
            Category::Soundboard => "settings-cat-soundboard",
            Category::Spotify => "settings-cat-spotify",
            Category::Updates => "settings-cat-updates",
            Category::Advanced => "settings-cat-advanced",
            Category::About => "settings-cat-about",
        }
    }
}

/// One button per category, the chosen one lit.
fn category_buttons(ui: &mut Ui, tr: &Localizer, category: &mut Category) {
    for choice in Category::ALL {
        let button = Button::selectable(*category == choice, tr.tr(choice.key()));
        if ui.add(button).clicked() {
            *category = choice;
        }
    }
}

/// The cards of one category.
fn category_cards(ui: &mut Ui, ctx: &mut PageCtx<'_>, s: &mut Settings, category: Category) {
    match category {
        Category::General => general(ui, ctx.tr, &ctx.palette, s),
        Category::Appearance => {
            if appearance(ui, ctx.tr, &ctx.palette, s) {
                ctx.out.push(PageAction::ImportSkin);
            }
            let (palette, title) = (ctx.palette, ctx.tr.tr("settings-background"));
            group(ui, &palette, &title, |ui| {
                appearance::background(ui, ctx, s)
            });
            let title = ctx.tr.tr("settings-record");
            group(ui, &palette, &title, |ui| vinyls::show(ui, ctx, s));
        }
        Category::Playback => playback::show(ui, ctx, s),
        Category::Equalizer => equalizer::show(ui, ctx.tr, &ctx.palette, s),
        Category::Lyrics => lyrics(ui, ctx.tr, &ctx.palette, s),
        Category::Library => library::show(ui, ctx, s),
        Category::Soundboard => soundboard::show(ui, ctx, s),
        Category::Spotify => spotify::show(ui, ctx),
        Category::Updates => updates(ui, ctx, s),
        Category::Advanced => advanced(ui, ctx, &mut s.log_level),
        Category::About => about(ui, ctx.tr, &ctx.palette),
    }
}

/// A switch row with its hint under it, the hint also its description for assistive
/// technology.
fn switch_row(ui: &mut Ui, tr: &Localizer, p: &Palette, keys: [&str; 2], value: &mut bool) {
    let [name, hint] = keys.map(|key| tr.tr(key));
    row(ui, p, &name, |ui| {
        let checkbox = Checkbox::without_text(value);
        let response = ui.add(checkbox).accessible_name(&*name);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(&*hint));
    });
    caption(ui, p, &hint, TextStyle::Small);
}

/// Language, the tray, starting with the system, notifications and media keys.
fn general(ui: &mut Ui, tr: &Localizer, p: &Palette, s: &mut Settings) {
    group(ui, p, &tr.tr("settings-general"), |ui| {
        let language = tr.tr("settings-language");
        row(ui, p, &language, |ui| {
            language_combo(ui, tr, &language, &mut s.language);
        });
        divider(ui);
        let keys = [
            "settings-minimize-to-tray",
            "settings-minimize-to-tray-hint",
        ];
        switch_row(ui, tr, p, keys, &mut s.minimize_to_tray);
        divider(ui);
        let keys = ["settings-close-to-tray", "settings-close-to-tray-hint"];
        switch_row(ui, tr, p, keys, &mut s.close_to_tray);
        divider(ui);
        let keys = [
            "settings-start-with-system",
            "settings-start-with-system-hint",
        ];
        switch_row(ui, tr, p, keys, &mut s.start_with_system);
        divider(ui);
        let keys = ["settings-notify-track", "settings-notify-track-hint"];
        switch_row(ui, tr, p, keys, &mut s.notify_track_change);
        divider(ui);
        let keys = ["settings-media-controls", "settings-media-controls-hint"];
        switch_row(ui, tr, p, keys, &mut s.media_controls);
    });
}

/// The theme, the colour scheme (and the custom one's colours), the accents, the interface
/// size and the visualizer.
/// Whether a Winamp skin was asked for.
fn appearance(ui: &mut Ui, tr: &Localizer, p: &Palette, s: &mut Settings) -> bool {
    let mut import = false;
    group(ui, p, &tr.tr("settings-cat-appearance"), |ui| {
        row(ui, p, &tr.tr("settings-theme"), |ui| {
            theme_switch(ui, tr, p, &mut s.theme);
        });
        divider(ui);
        let scheme = tr.tr("settings-scheme");
        row(ui, p, &scheme, |ui| {
            import = scheme_combo(ui, tr, &scheme, s)
        });
        divider(ui);
        if s.scheme == Scheme::Custom {
            appearance::custom_colours(ui, tr, p, s);
        } else {
            let dark = Palette::of(s.scheme, true).accent;
            accent_row(ui, tr, p, "settings-accent-dark", dark, &mut s.accent_dark);
            divider(ui);
            let light = Palette::of(s.scheme, false).accent;
            accent_row(
                ui,
                tr,
                p,
                "settings-accent-light",
                light,
                &mut s.accent_light,
            );
            divider(ui);
        }
        appearance::ui_scale(ui, tr, p, s);
        divider(ui);
        let keys = ["settings-visualizer", "settings-visualizer-hint"];
        switch_row(ui, tr, p, keys, &mut s.visualizer);
    });
    import
}

/// Where lyrics may come from.
fn lyrics(ui: &mut Ui, tr: &Localizer, p: &Palette, s: &mut Settings) {
    group(ui, p, &tr.tr("settings-cat-lyrics"), |ui| {
        let keys = ["settings-lyrics-online", "settings-lyrics-online-hint"];
        switch_row(ui, tr, p, keys, &mut s.lyrics_online);
    });
}

/// The chosen category's cards, scrolling.
fn show_cards(ui: &mut Ui, ctx: &mut PageCtx<'_>, s: &mut Settings, category: Category) {
    ScrollArea::vertical()
        .id_salt(("aria_settings", category))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // `set_max_width` can also widen a `Ui`: never past the page.
            ui.set_max_width(ui.available_width().min(MAX_WIDTH));
            category_cards(ui, ctx, s, category);
        });
}

/// The log level, the folders and the reset.
fn advanced(ui: &mut Ui, ctx: &mut PageCtx<'_>, log_level: &mut LogLevel) {
    let tr = ctx.tr;
    let p = ctx.palette;
    group(ui, &p, &tr.tr("settings-advanced"), |ui| {
        let label = tr.tr("settings-log-level");
        row(ui, &p, &label, |ui| {
            log_level_combo(ui, tr, &label, log_level)
        });
        divider(ui);
        buttons_row(ui, |ui| {
            let folders = [
                ("settings-open-config", PageAction::OpenConfigDir),
                ("settings-open-logs", PageAction::OpenLogDir),
            ];
            for (key, action) in folders {
                let button = Button::new(tr.tr(key));
                if ui.add_enabled(ctx.paths_available, button).clicked() {
                    ctx.out.push(action);
                }
            }
        });
        divider(ui);
        buttons_row(ui, |ui| {
            if ui.button(tr.tr("settings-reset")).clicked() {
                open_dialog(ui, ctx.modal_open, Dialog::Reset);
            }
        });
    });
}

/// Automatic checks, "Check for updates", and where the checker stands.
fn updates(ui: &mut Ui, ctx: &mut PageCtx<'_>, s: &mut Settings) {
    let tr = ctx.tr;
    let p = ctx.palette;
    group(ui, &p, &tr.tr("settings-updates"), |ui| {
        let auto = tr.tr("settings-update-auto");
        let hint = tr.tr("settings-update-auto-hint");
        row(ui, &p, &auto, |ui| {
            let mut on = s.update_checks == UpdateChecks::On;
            let response = ui
                .add(Checkbox::without_text(&mut on))
                .accessible_name(&*auto);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(&*hint));
            if response.changed() {
                s.update_checks = if on {
                    UpdateChecks::On
                } else {
                    UpdateChecks::Off
                };
            }
        });
        caption(ui, &p, &hint, TextStyle::Small);
        divider(ui);
        let status = crate::update::status_text(tr, ctx.update);
        row(ui, &p, &status, |ui| {
            if ui
                .button(tr.tr("settings-check-updates"))
                .on_hover_text(tr.tr("settings-check-updates-hint"))
                .clicked()
            {
                ctx.out.push(PageAction::Update(UpdateRequest::CheckNow));
            }
            let restart = matches!(ctx.update, UpdateStatus::Ready(_))
                && ui.button(tr.tr("update-restart")).clicked();
            if restart {
                ctx.out.push(PageAction::Update(UpdateRequest::Install));
            }
            if let UpdateStatus::Available { page, .. } = ctx.update
                && ui.button(tr.tr("update-open-page")).clicked()
            {
                crate::update::open_page(ui, page);
            }
        });
    });
}

/// Version, license, the user guide and third-party notices.
fn about(ui: &mut Ui, tr: &Localizer, p: &Palette) {
    group(ui, p, &tr.tr("settings-about"), |ui| {
        for (key, value) in [("settings-version", VERSION), ("settings-license", LICENSE)] {
            row(ui, p, &tr.tr(key), |ui| {
                let text = RichText::new(value).color(p.text_muted);
                ui.add(Label::new(text).selectable(false));
            });
            divider(ui);
        }
        ui.add_space(SPACE[2]);
        ui.hyperlink_to(tr.tr("settings-guide"), guide_url(tr.language()));
        ui.add_space(SPACE[2]);
        caption(ui, p, &tr.tr("settings-third-party"), TextStyle::Body);
    });
}

/// The language combo box, named `name` for assistive technology.
fn language_combo(ui: &mut Ui, tr: &Localizer, name: &str, language: &mut Option<Language>) {
    let text = |choice: Option<Language>| {
        let key = match choice {
            None => "settings-language-system",
            Some(Language::En) => "lang-en",
            Some(Language::Ru) => "lang-ru",
            Some(Language::Hy) => "lang-hy",
        };
        tr.tr(key).into_owned()
    };
    ComboBox::from_id_salt("aria_language")
        .width(COMBO_WIDTH)
        .selected_text(text(*language))
        .show_ui(ui, |ui| {
            for choice in LANGUAGES {
                ui.selectable_value(language, choice, text(choice));
            }
        })
        .response
        .accessible_name(name);
}

/// The log level combo box, named `name` for assistive technology.
fn log_level_combo(ui: &mut Ui, tr: &Localizer, name: &str, level: &mut LogLevel) {
    let text = |level: LogLevel| {
        let key = match level {
            LogLevel::Error => "settings-log-level-error",
            LogLevel::Warn => "settings-log-level-warn",
            LogLevel::Info => "settings-log-level-info",
            LogLevel::Debug => "settings-log-level-debug",
            LogLevel::Trace => "settings-log-level-trace",
        };
        tr.tr(key).into_owned()
    };
    ComboBox::from_id_salt("aria_log_level")
        .width(COMBO_WIDTH)
        .selected_text(text(*level))
        .show_ui(ui, |ui| {
            for choice in LOG_LEVELS {
                ui.selectable_value(level, choice, text(choice));
            }
        })
        .response
        .accessible_name(name);
}

/// The colour scheme menu: the ready-made schemes, then the user's own by name, then "New
/// scheme". Each name sits beside a dot of its accent for the theme shown now, in the menu's own
/// text colour, so the chosen one stays readable on its highlight.
fn scheme_combo(ui: &mut Ui, tr: &Localizer, name: &str, s: &mut Settings) -> bool {
    let mut import = false;
    let dark = ui.visuals().dark_mode;
    let shown = match (s.scheme, s.user_schemes.get(s.user_scheme)) {
        (Scheme::Custom, Some(mine)) => mine.name.clone(),
        (scheme, _) => tr.tr(scheme.key()).into_owned(),
    };
    let dot = |ui: &mut Ui, accent: Color32| {
        let (rect, _) = ui.allocate_exact_size(eframe::egui::vec2(12.0, 12.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 5.0, accent);
    };
    ComboBox::from_id_salt("aria_scheme")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for choice in Scheme::READY {
                let accent = Palette::of(choice, dark).accent;
                ui.horizontal(|ui| {
                    dot(ui, accent);
                    if ui
                        .selectable_label(s.scheme == choice, tr.tr(choice.key()))
                        .clicked()
                    {
                        s.scheme = choice;
                    }
                });
            }
            for index in 0..s.user_schemes.len() {
                let mine = &s.user_schemes[index];
                let colours = if dark { mine.dark } else { mine.light };
                let accent = colours.map_or(Palette::of(Scheme::Teal, dark).accent, |c| {
                    Palette::from_custom(&c).accent
                });
                let chosen = s.scheme == Scheme::Custom && s.user_scheme == index;
                let label = if mine.name.is_empty() {
                    tr.tr("scheme-custom").into_owned()
                } else {
                    mine.name.clone()
                };
                ui.horizontal(|ui| {
                    dot(ui, accent);
                    if ui.selectable_label(chosen, label).clicked() {
                        s.scheme = Scheme::Custom;
                        s.user_scheme = index;
                    }
                });
            }
            if s.user_schemes.len() < aria_core::settings::USER_SCHEMES_MAX {
                ui.separator();
                if ui.selectable_label(false, tr.tr("custom-new")).clicked() {
                    appearance::new_scheme(tr, s);
                }
                if ui.selectable_label(false, tr.tr("skin-import")).clicked() {
                    import = true;
                }
            }
        })
        .response
        .accessible_name(name);
    import
}

/// Dark, Light and System side by side, the current one filled with the accent.
fn theme_switch(ui: &mut Ui, tr: &Localizer, p: &Palette, theme: &mut Theme) {
    let mut choices = THEMES;
    if ui.layout().main_dir() == Direction::RightToLeft {
        // Added from the right edge: reverse them, so they still read left to right.
        choices.reverse();
    }
    // The track is painted behind the buttons once their size is known. A frame around them
    // would take the row's full height, since the row centers its items vertically.
    let track = ui.painter().add(Shape::Noop);
    let gap = f32::from(SEGMENT_GAP);
    let mut buttons = Rect::NOTHING;
    ui.scope(|ui| {
        let spacing = ui.spacing_mut();
        spacing.item_spacing.x = gap;
        // Shorter buttons, so the track is as tall as a plain button.
        spacing.button_padding.y = (spacing.button_padding.y - gap - TRACK_STROKE).max(0.0);
        for choice in choices {
            let key = match choice {
                Theme::Dark => "settings-theme-dark",
                Theme::Light => "settings-theme-light",
                Theme::System => "settings-theme-system",
            };
            let response = ui.selectable_value(theme, choice, tr.tr(key).into_owned());
            buttons = buttons.union(response.rect);
        }
    });
    let shape = RectShape::new(
        buttons.expand(gap + TRACK_STROKE),
        CARD_RADIUS,
        p.bg,
        Stroke::new(TRACK_STROKE, p.border),
        StrokeKind::Inside,
    );
    ui.painter().set(track, shape);
}

/// The row for one theme's accent: a color well, which shows `default` while there is no
/// override, and a button that removes the override.
fn accent_row(
    ui: &mut Ui,
    tr: &Localizer,
    p: &Palette,
    key: &str,
    default: Color32,
    accent: &mut Option<Rgb>,
) {
    let label = tr.tr(key);
    row(ui, p, &label, |ui| {
        let mut srgb = accent.map_or([default.r(), default.g(), default.b()], |c| [c.r, c.g, c.b]);
        // As tall as the button beside it.
        let padding = ui.spacing().button_padding.y;
        ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Button) + 2.0 * padding;
        let well = ui
            .color_edit_button_srgb(&mut srgb)
            .accessible_name(&*label);
        if well.changed() {
            let [r, g, b] = srgb;
            *accent = Some(Rgb { r, g, b });
        }
        let reset = Button::new(tr.tr("settings-accent-reset"));
        let reset = ui.add_enabled(accent.is_some(), reset);
        // Both accent rows have this button: say which accent it resets.
        ui.ctx()
            .accesskit_node_builder(reset.id, |node| node.set_description(&*label));
        if reset.clicked() {
            *accent = None;
        }
    });
}

/// A titled card of rows.
fn group(ui: &mut Ui, p: &Palette, title_text: &str, add: impl FnOnce(&mut Ui)) {
    title(ui, p, title_text);
    ui.add_space(SPACE[1]);
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::symmetric(SPACE[3] as i8, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
    ui.add_space(SPACE[4]);
}

/// A row of a card: `label` on the left, and the controls `add` lays out from the right
/// edge. On a narrow card the controls go under the label instead, from the left.
fn row(ui: &mut Ui, p: &Palette, label: &str, add: impl FnOnce(&mut Ui)) {
    let text = RichText::new(label).color(p.text);
    if ui.available_width() < STACK_BELOW {
        ui.add_space(SPACE[1]);
        ui.add(Label::new(text).selectable(false).wrap());
        ui.add_space(SPACE[0]);
        ui.horizontal_wrapped(add);
        ui.add_space(SPACE[1]);
        return;
    }
    // `Sides` takes only the height of what it holds; the frame keeps every row as tall.
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        ui.set_min_height(ROW_HEIGHT);
        Sides::new()
            .height(ROW_HEIGHT)
            .spacing(SPACE[3])
            .shrink_left()
            .truncate()
            .show(
                ui,
                |ui| {
                    ui.add(Label::new(text).selectable(false));
                },
                add,
            );
    });
}

/// A row of buttons, from the left; they wrap on a narrow card.
fn buttons_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(SPACE[1]);
    ui.horizontal_wrapped(add);
    ui.add_space(SPACE[1]);
}

/// Muted text across the card, under a row.
fn caption(ui: &mut Ui, p: &Palette, text: &str, style: TextStyle) {
    let text = RichText::new(text).color(p.text_muted).text_style(style);
    ui.add(Label::new(text).selectable(false).wrap());
    ui.add_space(SPACE[2]);
}

/// The line between two rows.
fn divider(ui: &mut Ui) {
    ui.add(Separator::default().spacing(1.0));
}

/// A card or dialog title, which assistive technology sees as a heading.
fn title(ui: &mut Ui, p: &Palette, text: &str) {
    let rich = RichText::new(text)
        .font(fonts::semibold(TITLE_SIZE))
        .color(p.text);
    let response = ui.add(Label::new(rich).selectable(false).wrap());
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
}

/// The title and body keys of the dialog asking about `dialog`.
fn dialog_text(dialog: Dialog) -> (&'static str, &'static str) {
    match dialog {
        Dialog::Reset => (
            "settings-reset-confirm-title",
            "settings-reset-confirm-body",
        ),
        Dialog::RemoveFolder(_) => (
            "settings-remove-folder-title",
            "settings-remove-folder-body",
        ),
        Dialog::ClearArtwork => (
            "settings-clear-artwork-title",
            "settings-clear-artwork-body",
        ),
        Dialog::ClearHistory => (
            "settings-history-clear-confirm",
            "settings-history-clear-body",
        ),
        Dialog::SpotifyDisconnect => (
            "settings-spotify-disconnect",
            "settings-spotify-disconnect-confirm",
        ),
    }
}

/// Asks before a change that cannot be taken back. Cancel, Escape and a click outside close
/// it; Confirm closes it and makes the request.
fn settings_dialog(ui: &Ui, ctx: &mut PageCtx<'_>) {
    let tr = ctx.tr;
    let p = ctx.palette;
    // Without a kind there is nothing to confirm, and guessing could do the wrong thing: close.
    let Some(dialog) = ui.data(|data| data.get_temp::<Dialog>(Id::unique(DIALOG_KIND_ID))) else {
        *ctx.modal_open = false;
        return;
    };
    // A folder that has left the library since the dialog opened has nothing to remove.
    if let Dialog::RemoveFolder(id) = dialog
        && !ctx.library.snapshot.folders.iter().any(|f| f.id == id)
    {
        *ctx.modal_open = false;
        ui.data_mut(|data| data.remove::<Dialog>(Id::unique(DIALOG_KIND_ID)));
        return;
    }
    let (title_key, body_key) = dialog_text(dialog);
    let text = Confirm {
        title: &tr.tr(title_key),
        body: &tr.tr(body_key),
        confirm: &tr.tr("settings-confirm"),
        cancel: &tr.tr("settings-cancel"),
    };
    let confirmed = confirm_dialog(ui, &p, Id::unique(DIALOG_ID), &text, |ui| {
        if let Dialog::RemoveFolder(id) = dialog
            && let Some(folder) = ctx.library.snapshot.folders.iter().find(|f| f.id == id)
        {
            // The user's own folder list, where paths are shown.
            let path = RichText::new(folder.path.display().to_string()).color(p.text);
            ui.add_space(SPACE[2]);
            ui.add(Label::new(path).selectable(false).wrap());
        }
    });
    if confirmed.is_some() {
        *ctx.modal_open = false;
        ui.data_mut(|data| data.remove::<Dialog>(Id::unique(DIALOG_KIND_ID)));
    }
    if confirmed == Some(true) {
        ctx.out.push(match dialog {
            Dialog::Reset => PageAction::ResetSettings,
            Dialog::RemoveFolder(id) => PageAction::RemoveFolder(id),
            Dialog::ClearArtwork => PageAction::ClearArtwork,
            Dialog::ClearHistory => PageAction::ClearHistory,
            Dialog::SpotifyDisconnect => {
                PageAction::Spotify(aria_core::spotify_service::SpotifyRequest::SignOut)
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use aria_core::settings::{ReplayGainMode, UpdateChecks};
    use aria_core::update_service::{UpdateRequest, UpdateStatus};
    use aria_library::Collections;
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::Queryable as _;

    use super::{
        super::{
            LibraryView,
            test_support::{World, harness},
        },
        *,
    };

    /// Scrolls the page to the control `label` of `role`, which may be below the fold, and
    /// clicks it.
    fn click_on(harness: &mut egui_kittest::Harness<'static, World>, role: Role, label: &str) {
        harness.get_by_role_and_label(role, label).scroll_to_me();
        harness.run();
        harness.get_by_role_and_label(role, label).click();
    }

    fn page_by_category() -> egui_kittest::Harness<'static, World> {
        let world = World::new(Collections::default(), LibraryView::default());
        crate::ui::pages::test_support::harness_by_category(world, |ui, world| world.page(ui, show))
    }

    #[test]
    fn the_guide_link_opens_this_versions_guide() {
        let version = env!("CARGO_PKG_VERSION");
        let base = format!("https://github.com/Hixenov/Aria/blob/v{version}/");
        for (language, page) in [
            (Language::En, "docs/guide/README.md"),
            (Language::Ru, "docs/guide/ru/README.md"),
            (Language::Hy, "docs/guide/README.md"),
        ] {
            assert_eq!(guide_url(language), format!("{base}{page}"), "{language:?}");
            let guide = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(page);
            assert!(
                guide.is_file(),
                "the guide the link opens is in the repository: {page}"
            );
        }
    }

    #[test]
    fn about_links_the_user_guide() {
        let mut harness = page_by_category();
        let about = harness.state().english("settings-cat-about");
        harness.get_by_role_and_label(Role::Button, &about).click();
        harness.run();
        let guide = harness.state().english("settings-guide");
        assert!(
            harness
                .query_by_role_and_label(Role::Link, &guide)
                .is_some()
        );
    }

    #[test]
    fn settings_open_on_general_and_show_one_category_at_a_time() {
        let mut harness = page_by_category();
        let en = |key: &str| harness.state().english(key);
        let (language, equalizer, category) = (
            en("settings-language"),
            en("settings-equalizer-on"),
            en("settings-cat-equalizer"),
        );
        let has = |harness: &egui_kittest::Harness<'_, World>, role, label: &str| {
            harness.query_by_role_and_label(role, label).is_some()
        };
        assert!(has(&harness, Role::ComboBox, &language), "General first");
        assert!(!has(&harness, Role::CheckBox, &equalizer));
        harness
            .get_by_role_and_label(Role::Button, &category)
            .click();
        harness.run();
        assert!(has(&harness, Role::CheckBox, &equalizer));
        assert!(!has(&harness, Role::ComboBox, &language));
    }

    #[test]
    fn every_category_can_be_opened() {
        let mut harness = page_by_category();
        for category in Category::ALL {
            let name = harness.state().english(category.key());
            harness.get_by_role_and_label(Role::Button, &name).click();
            harness.run();
            let id = Id::unique(CATEGORY_ID);
            let shown: Option<Category> = harness.ctx.data(|data| data.get_temp(id));
            assert_eq!(shown, Some(category), "{name}");
        }
    }

    fn page() -> egui_kittest::Harness<'static, World> {
        let world = World::new(Collections::default(), LibraryView::default());
        harness(world, |ui, world| world.page(ui, show))
    }

    #[test]
    fn the_track_notification_switch_turns_them_off() {
        let mut harness = page();
        let label = harness.state().english("settings-notify-track");
        assert_eq!(label, "Notify when the track changes");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(!settings.notify_track_change);
    }

    #[test]
    fn the_lyrics_online_switch_allows_lrclib() {
        let mut harness = page();
        let label = harness.state().english("settings-lyrics-online");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(settings.lyrics_online);
    }

    #[test]
    fn the_equalizer_is_turned_on_and_given_a_preset() {
        let mut harness = page();
        let label = harness.state().english("settings-equalizer-on");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(settings.equalizer.on);
        let settings = settings.clone();
        harness.state_mut().out.clear();
        harness.state_mut().settings = settings;
        harness.run();
        let preset = harness.state().english("settings-equalizer-preset");
        click_on(&mut harness, Role::ComboBox, &preset);
        harness.run();
        let rock = harness.state().english("eq-preset-rock");
        harness
            .get_by_role(Role::ListBox)
            .get_by_role_and_label(Role::Button, &rock)
            .click();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.equalizer.bands, equalizer::PRESETS[4].bands);
    }

    #[test]
    fn a_new_scheme_of_ones_own_is_made_from_the_menu_and_can_be_deleted() {
        let mut harness = page();
        let label = harness.state().english("settings-scheme");
        click_on(&mut harness, Role::ComboBox, &label);
        harness.run();
        let new = harness.state().english("custom-new");
        harness
            .get_by_role(Role::ListBox)
            .get_by_role_and_label(Role::Button, &new)
            .click();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.scheme, Scheme::Custom);
        assert_eq!(settings.user_schemes.len(), 1);
        assert_eq!(settings.user_schemes[0].name, "My scheme 1");
        assert!(
            settings.user_schemes[0].dark.is_some(),
            "it starts from the colours shown"
        );
        let settings = settings.clone();
        harness.state_mut().out.clear();
        harness.state_mut().settings = settings;
        harness.run();
        let delete = harness.state().english("custom-delete");
        harness
            .get_by_role_and_label(Role::Button, &delete)
            .click_accesskit();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(settings.user_schemes.is_empty());
        assert_eq!(settings.scheme, Scheme::Teal, "back to Aria's own");
    }

    #[test]
    fn a_vinyl_of_ones_own_is_made_from_the_finish_menu_and_can_be_deleted() {
        use aria_core::settings::{VinylFinish, VinylStyle};
        let mut harness = page();
        let label = harness.state().english("vinyl-finish");
        click_on(&mut harness, Role::ComboBox, &label);
        harness.run();
        let new = harness.state().english("vinyl-new");
        harness
            .get_by_role(Role::ListBox)
            .get_by_role_and_label(Role::Button, &new)
            .click();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.vinyl_finish, VinylFinish::Custom);
        assert_eq!(settings.user_vinyls.len(), 1);
        assert_eq!(settings.user_vinyls[0].name, "My vinyl 1");
        assert_eq!(settings.user_vinyls[0].style, VinylStyle::Solid);
        let settings = settings.clone();
        harness.state_mut().out.clear();
        harness.state_mut().settings = settings;
        harness.run();
        let delete = harness.state().english("vinyl-delete");
        harness
            .get_by_role_and_label(Role::Button, &delete)
            .click_accesskit();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(settings.user_vinyls.is_empty());
        assert_eq!(settings.vinyl_finish, VinylFinish::Black, "back to black");
    }

    #[test]
    fn the_crossfade_slider_saves_whole_seconds() {
        use eframe::egui;
        let mut harness = page();
        let name = harness.state().english("settings-crossfade");
        harness
            .get_by_role_and_label(Role::Slider, &name)
            .scroll_to_me();
        harness.run();
        harness.get_by_role_and_label(Role::Slider, &name).focus();
        harness.run();
        harness.key_press(egui::Key::ArrowRight);
        harness.run();
        let Some(PageAction::UpdateSettings(settings)) = harness.state().out.last() else {
            panic!("expected UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.crossfade_secs, 1);
    }

    #[test]
    fn a_ready_finish_is_chosen_from_the_finish_menu() {
        use aria_core::settings::VinylFinish;
        let mut harness = page();
        let label = harness.state().english("vinyl-finish");
        click_on(&mut harness, Role::ComboBox, &label);
        harness.run();
        let marble = harness.state().english("vinyl-finish-marble");
        harness
            .get_by_role(Role::ListBox)
            .get_by_role_and_label(Role::Button, &marble)
            .click();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.vinyl_finish, VinylFinish::Marble);
    }

    #[test]
    fn a_picture_vinyl_shows_the_choose_button_and_no_colours() {
        use aria_core::settings::{UserVinyl, VinylFinish, VinylStyle, default_vinyl_colours};
        let mut world = World::new(Collections::default(), LibraryView::default());
        world.settings.vinyl_finish = VinylFinish::Custom;
        world.settings.user_vinyls = vec![UserVinyl {
            name: "Photo".to_owned(),
            style: VinylStyle::Picture,
            colours: default_vinyl_colours(),
            picture: None,
        }];
        let harness = harness(world, |ui, world| world.page(ui, show));
        let choose = harness.state().english("vinyl-picture-choose");
        assert!(
            harness
                .query_by_role_and_label(Role::Button, &choose)
                .is_some()
        );
        let colour = harness.state().english("vinyl-colour-main");
        assert!(harness.query_by_label(&colour).is_none());
    }

    #[test]
    fn a_winamp_skin_is_asked_for_from_the_scheme_menu() {
        let mut harness = page();
        let label = harness.state().english("settings-scheme");
        click_on(&mut harness, Role::ComboBox, &label);
        harness.run();
        let import = harness.state().english("skin-import");
        harness
            .get_by_role(Role::ListBox)
            .get_by_role_and_label(Role::Button, &import)
            .click();
        harness.run();
        assert!(
            harness.state().out.contains(&PageAction::ImportSkin),
            "{:?}",
            harness.state().out
        );
    }

    #[test]
    fn a_scheme_of_ones_own_is_deleted_by_its_button() {
        let mut world = World::new(Collections::default(), LibraryView::default());
        world.settings.scheme = Scheme::Custom;
        world.settings.user_schemes = vec![aria_core::settings::UserScheme {
            name: "Mine".to_owned(),
            dark: None,
            light: None,
        }];
        let mut harness = harness(world, |ui, world| world.page(ui, show));
        let delete = harness.state().english("custom-delete");
        harness
            .get_by_role_and_label(Role::Button, &delete)
            .click_accesskit();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(settings.user_schemes.is_empty());
    }

    #[test]
    fn a_colour_scheme_is_chosen_from_its_menu() {
        let mut harness = page();
        let label = harness.state().english("settings-scheme");
        click_on(&mut harness, Role::ComboBox, &label);
        harness.run();
        let forest = harness.state().english("scheme-forest");
        harness
            .get_by_role(Role::ListBox)
            .get_by_role_and_label(Role::Button, &forest)
            .click();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.scheme, Scheme::Forest);
    }

    #[test]
    fn the_start_with_system_switch_updates_settings() {
        let mut harness = page();
        let label = harness.state().english("settings-start-with-system");
        assert_eq!(label, "Start with the system");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(settings.start_with_system);
    }

    #[test]
    fn the_close_to_tray_switch_updates_settings() {
        let mut harness = page();
        let label = harness.state().english("settings-close-to-tray");
        assert_eq!(label, "Close to tray");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(settings.close_to_tray);
    }

    #[test]
    fn the_minimize_to_tray_hint_no_longer_waits_for_phase_4() {
        let harness = page();
        let hint = harness.state().english("settings-minimize-to-tray-hint");
        assert!(!hint.contains("Phase 4"), "{hint}");
    }

    #[test]
    fn the_media_controls_switch_updates_settings() {
        let mut harness = page();
        let label = harness.state().english("settings-media-controls");
        assert_eq!(label, "Show in the system's media controls");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(!settings.media_controls);
    }

    #[test]
    fn the_history_switch_updates_settings() {
        let mut harness = page();
        let label = harness.state().english("settings-history");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(!settings.history_enabled);
    }

    #[test]
    fn replay_gain_is_chosen_in_the_playback_card() {
        let mut harness = page();
        let label = harness.state().english("settings-replay-gain");
        // The card may sit below the fold, where its list would open out of sight.
        click_on(&mut harness, Role::ComboBox, &label);
        harness.run();
        let by_album = harness.state().english("settings-replay-gain-album");
        harness
            .get_by_role(Role::ListBox)
            .get_by_role_and_label(Role::Button, &by_album)
            .click();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.replay_gain, ReplayGainMode::Album);
    }

    fn page_with(update: UpdateStatus) -> egui_kittest::Harness<'static, World> {
        let mut world = World::new(Collections::default(), LibraryView::default());
        world.update = update;
        harness(world, |ui, world| world.page(ui, show))
    }

    fn opened_urls(harness: &egui_kittest::Harness<'static, World>) -> Vec<String> {
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .filter_map(|command| match command {
                eframe::egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            })
            .collect()
    }

    fn v036() -> aria_update::Version {
        aria_update::Version::new(0, 3, 6)
    }

    #[test]
    fn check_for_updates_sends_check_now() {
        let mut harness = page();
        let label = harness.state().english("settings-check-updates");
        click_on(&mut harness, Role::Button, &label);
        harness.run();
        assert_eq!(
            harness.state().out,
            [PageAction::Update(UpdateRequest::CheckNow)]
        );
        // Nothing opens in the browser any more.
        harness.step();
        assert_eq!(opened_urls(&harness), Vec::<String>::new());
    }

    #[test]
    fn the_automatic_update_switch_turns_checks_on() {
        let mut harness = page();
        let label = harness.state().english("settings-update-auto");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.update_checks, UpdateChecks::On);
    }

    #[test]
    fn the_automatic_update_switch_turns_checks_off() {
        let mut world = World::new(Collections::default(), LibraryView::default());
        world.settings.update_checks = UpdateChecks::On;
        let mut harness = harness(world, |ui, world| world.page(ui, show));
        let label = harness.state().english("settings-update-auto");
        click_on(&mut harness, Role::CheckBox, &label);
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert_eq!(settings.update_checks, UpdateChecks::Off);
    }

    #[test]
    fn the_update_row_shows_the_status() {
        let mut args = aria_core::i18n::FluentArgs::new();
        args.set("version", "0.3.6");
        args.set("percent", 42);
        let harness = page_with(UpdateStatus::Downloading {
            version: v036(),
            percent: 42,
        });
        let text = harness.state().english_with("update-downloading", &args);
        assert_eq!(text, "Downloading 0.3.6\u{2026} 42%");
        harness.get_by_label(&text);

        let harness = page_with(UpdateStatus::Failed(aria_update::UpdateError::Offline));
        let mut args = aria_core::i18n::FluentArgs::new();
        args.set("reason", harness.state().english("update-reason-offline"));
        let text = harness.state().english_with("update-failed", &args);
        assert_eq!(text, "Couldn't check: no connection to GitHub");
        harness.get_by_label(&text);

        let harness = page();
        let idle = harness.state().english("update-idle");
        harness.get_by_label(&idle);
    }

    #[test]
    fn ready_offers_restart_to_update() {
        let mut harness = page_with(UpdateStatus::Ready(v036()));
        let label = harness.state().english("update-restart");
        click_on(&mut harness, Role::Button, &label);
        harness.run();
        assert_eq!(
            harness.state().out,
            [PageAction::Update(UpdateRequest::Install)]
        );
    }

    #[test]
    fn available_opens_the_release_page() {
        let page_url = "https://github.com/Hixenov/Aria/releases/tag/v0.3.6".to_owned();
        let mut harness = page_with(UpdateStatus::Available {
            version: v036(),
            page: page_url.clone(),
        });
        let label = harness.state().english("update-open-page");
        click_on(&mut harness, Role::Button, &label);
        harness.step();
        assert_eq!(opened_urls(&harness), [page_url]);
    }

    #[test]
    fn back_up_and_restore_ask_for_a_folder() {
        for (key, action) in [
            ("settings-back-up", PageAction::PickBackupFolder),
            ("settings-restore", PageAction::PickRestoreFolder),
        ] {
            let mut harness = page();
            let label = harness.state().english(key);
            click_on(&mut harness, Role::Button, &label);
            harness.run();
            assert_eq!(harness.state().out, [action], "{key}");
        }
    }

    #[test]
    fn the_watch_folders_switch_updates_settings() {
        let mut harness = page();
        let label = harness.state().english("settings-watch-folders");
        // The Library card is further down the page.
        harness
            .get_by_role_and_label(Role::CheckBox, &label)
            .scroll_to_me();
        harness.run();
        harness
            .get_by_role_and_label(Role::CheckBox, &label)
            .click();
        harness.run();
        let [PageAction::UpdateSettings(settings)] = harness.state().out.as_slice() else {
            panic!("expected one UpdateSettings, got {:?}", harness.state().out);
        };
        assert!(!settings.watch_folders);
    }

    #[test]
    fn clear_history_asks_first() {
        let mut harness = page();
        let clear = harness.state().english("settings-history-clear");
        click_on(&mut harness, Role::Button, &clear);
        harness.run();
        assert!(harness.state().out.is_empty(), "cleared without asking");
        assert!(harness.state().modal_open);

        let confirm = harness.state().english("settings-confirm");
        harness
            .get_by_role_and_label(Role::Button, &confirm)
            .click();
        harness.run();
        assert_eq!(harness.state().out, [PageAction::ClearHistory]);
        assert!(!harness.state().modal_open);
    }

    #[test]
    fn cancelling_clear_history_sends_nothing() {
        let mut harness = page();
        let clear = harness.state().english("settings-history-clear");
        click_on(&mut harness, Role::Button, &clear);
        harness.run();
        let cancel = harness.state().english("settings-cancel");
        harness.get_by_role_and_label(Role::Button, &cancel).click();
        harness.run();
        assert!(harness.state().out.is_empty());
        assert!(!harness.state().modal_open);
    }
}
