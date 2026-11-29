//! The Equalizer card (since 0.5.1): a switch, a preset, the preamp and ten bands, for Aria's
//! own playback.

use aria_core::{
    i18n::Localizer,
    settings::{EQ_BANDS, EQ_MAX_DB, EqualizerSettings, Settings},
};
use eframe::egui::{
    self, Align, Checkbox, ComboBox, Label, Layout, RichText, ScrollArea, Slider, TextStyle, Ui,
};

use super::{buttons_row, caption, divider, group, row};
use crate::ui::theme::{Palette, visuals::SPACE};

/// The bands' labels, low to high.
pub const BAND_LABELS: [&str; EQ_BANDS] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
/// The bands' names for assistive technology.
const BAND_NAMES: [&str; EQ_BANDS] = [
    "31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
];
/// How tall the sliders are.
const SLIDER_HEIGHT: f32 = 120.0;
/// How wide each band's column is.
const COLUMN: f32 = 36.0;

/// One preset: its message id, its bands and its preamp.
pub struct Preset {
    pub key: &'static str,
    pub bands: [f32; EQ_BANDS],
    pub preamp: f32,
}

/// The presets, in the order the menu lists them. Each lowers the preamp by its largest boost
/// and 1.5 dB more, since neighbouring bands add up, so it rarely clips.
pub const PRESETS: [Preset; 9] = [
    Preset {
        key: "eq-preset-flat",
        bands: [0.0; EQ_BANDS],
        preamp: 0.0,
    },
    Preset {
        key: "eq-preset-bass",
        bands: [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        preamp: -7.5,
    },
    Preset {
        key: "eq-preset-treble",
        bands: [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 4.0, 5.0, 6.0],
        preamp: -7.5,
    },
    Preset {
        key: "eq-preset-vocal",
        bands: [-2.0, -2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 2.0, 0.0, -1.0],
        preamp: -5.5,
    },
    Preset {
        key: "eq-preset-rock",
        bands: [5.0, 4.0, 2.0, -1.0, -2.0, -1.0, 2.0, 3.0, 4.0, 5.0],
        preamp: -6.5,
    },
    Preset {
        key: "eq-preset-pop",
        bands: [-1.0, 1.0, 3.0, 4.0, 3.0, 1.0, -1.0, -1.0, 1.0, 2.0],
        preamp: -5.5,
    },
    Preset {
        key: "eq-preset-jazz",
        bands: [3.0, 2.0, 1.0, 2.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0],
        preamp: -4.5,
    },
    Preset {
        key: "eq-preset-classical",
        bands: [4.0, 3.0, 2.0, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0],
        preamp: -5.5,
    },
    Preset {
        key: "eq-preset-electronic",
        bands: [5.0, 4.0, 1.0, 0.0, -2.0, 1.0, 0.0, 1.0, 4.0, 5.0],
        preamp: -6.5,
    },
];

/// The preset these settings are, if any.
pub fn preset_of(eq: &EqualizerSettings) -> Option<&'static Preset> {
    PRESETS
        .iter()
        .find(|preset| preset.bands == eq.bands && preset.preamp == eq.preamp)
}

pub(super) fn show(ui: &mut Ui, tr: &Localizer, p: &Palette, s: &mut Settings) {
    group(ui, p, &tr.tr("settings-equalizer"), |ui| {
        let name = tr.tr("settings-equalizer-on");
        let hint = tr.tr("settings-equalizer-hint");
        row(ui, p, &name, |ui| {
            let checkbox = Checkbox::without_text(&mut s.equalizer.on);
            let response = ui.add(checkbox).accessible_name(&*name);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(&*hint));
        });
        caption(ui, p, &hint, TextStyle::Small);
        divider(ui);
        // The rest only matters while it is on.
        let on = s.equalizer.on;
        ui.add_enabled_ui(on, |ui| {
            let preset = tr.tr("settings-equalizer-preset");
            row(ui, p, &preset, |ui| {
                preset_combo(ui, tr, &preset, &mut s.equalizer)
            });
            divider(ui);
            sliders(ui, tr, p, &mut s.equalizer);
            buttons_row(ui, |ui| {
                if ui.button(tr.tr("settings-equalizer-reset")).clicked() {
                    s.equalizer.bands = [0.0; EQ_BANDS];
                    s.equalizer.preamp = 0.0;
                }
            });
        });
    });
}

fn preset_combo(ui: &mut Ui, tr: &Localizer, name: &str, eq: &mut EqualizerSettings) {
    let current = preset_of(eq).map_or_else(
        || tr.tr("eq-preset-custom").into_owned(),
        |preset| tr.tr(preset.key).into_owned(),
    );
    ComboBox::from_id_salt("aria_eq_preset")
        .selected_text(current)
        .show_ui(ui, |ui| {
            for preset in &PRESETS {
                let chosen = preset_of(eq).is_some_and(|now| now.key == preset.key);
                if ui.selectable_label(chosen, tr.tr(preset.key)).clicked() {
                    eq.bands = preset.bands;
                    eq.preamp = preset.preamp;
                }
            }
        })
        .response
        .accessible_name(name);
}

/// The preamp, then the ten bands, each a vertical slider over its label.
fn sliders(ui: &mut Ui, tr: &Localizer, p: &Palette, eq: &mut EqualizerSettings) {
    ui.add_space(SPACE[1]);
    // In a narrow window the row scrolls rather than widening the page.
    ScrollArea::horizontal()
        .id_salt("aria_eq_sliders")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let preamp = tr.tr("settings-equalizer-preamp");
                column(ui, p, &preamp, &preamp, &mut eq.preamp);
                ui.add_space(SPACE[2]);
                let bands = eq.bands.iter_mut().zip(BAND_LABELS).zip(BAND_NAMES);
                for ((band, label), name) in bands {
                    column(ui, p, label, name, band);
                }
            });
        });
    ui.add_space(SPACE[1]);
}

fn column(ui: &mut Ui, p: &Palette, label: &str, name: &str, value: &mut f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(COLUMN, SLIDER_HEIGHT + 40.0),
        Layout::top_down(Align::Center),
        |ui| {
            let text = RichText::new(format!("{value:+.0}"))
                .small()
                .color(p.text_muted);
            ui.add(Label::new(text).selectable(false));
            ui.spacing_mut().slider_width = SLIDER_HEIGHT;
            let slider = Slider::new(value, -EQ_MAX_DB..=EQ_MAX_DB)
                .vertical()
                .step_by(0.5)
                .show_value(false);
            ui.add(slider).accessible_name(name);
            let text = RichText::new(label).small().color(p.text_muted);
            ui.add(Label::new(text).selectable(false).truncate());
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_headroom_for_its_boosts() {
        for preset in &PRESETS {
            let boost = preset.bands.iter().fold(0.0_f32, |most, db| most.max(*db));
            // Flat boosts nothing and needs no headroom.
            assert!(
                boost == 0.0 || preset.preamp <= -boost - 1.0,
                "{} would clip",
                preset.key
            );
            assert!(preset.bands.iter().all(|db| db.abs() <= EQ_MAX_DB));
        }
    }

    #[test]
    fn settings_are_matched_to_their_preset() {
        let mut eq = EqualizerSettings::default();
        assert_eq!(preset_of(&eq).map(|p| p.key), Some("eq-preset-flat"));
        eq.bands = PRESETS[4].bands;
        eq.preamp = PRESETS[4].preamp;
        assert_eq!(preset_of(&eq).map(|p| p.key), Some("eq-preset-rock"));
        eq.bands[0] = 1.0;
        assert!(preset_of(&eq).is_none(), "changed by hand: custom");
    }
}
