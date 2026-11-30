//! The Playback card: the output device, gapless playback, levelling and exclusive mode.

use aria_core::{
    DeviceId, DeviceInfo,
    i18n::Localizer,
    settings::{ReplayGainMode, Settings},
};
use eframe::egui::{Button, Checkbox, ComboBox, TextStyle, Ui};

use super::{Dialog, PageCtx, buttons_row, caption, divider, group, open_dialog, row};

/// Width of the device combo box, wider than the others since device names are long.
const DEVICE_COMBO_WIDTH: f32 = 260.0;

/// How long tracks fade into each other: a slider of whole seconds, "Off" at 0.
fn crossfade(ui: &mut Ui, tr: &Localizer, p: &crate::ui::theme::Palette, s: &mut Settings) {
    let name = tr.tr("settings-crossfade");
    let off = tr.tr("settings-crossfade-off");
    row(ui, p, &name, |ui| {
        let slider = eframe::egui::Slider::new(
            &mut s.crossfade_secs,
            0..=aria_core::settings::CROSSFADE_MAX_SECS,
        )
        .step_by(1.0)
        .custom_formatter(|value, _| {
            if value < 0.5 {
                off.to_string()
            } else {
                format!("{value:.0} s")
            }
        });
        ui.add(slider).accessible_name(&*name);
    });
    caption(ui, p, &tr.tr("settings-crossfade-hint"), TextStyle::Small);
}

/// The output device, gapless playback and the playback history.
pub(super) fn show(ui: &mut Ui, ctx: &mut PageCtx<'_>, s: &mut Settings) {
    let tr = ctx.tr;
    let p = ctx.palette;
    group(ui, &p, &tr.tr("settings-playback"), |ui| {
        let device = tr.tr("settings-output-device");
        row(ui, &p, &device, |ui| {
            let choice = DeviceChoice {
                salt: "aria_output_device",
                none_key: "settings-device-system-default",
            };
            device_combo(ui, tr, &device, ctx.devices, &mut s.output_device, &choice);
        });
        divider(ui);
        let gapless = tr.tr("settings-gapless");
        row(ui, &p, &gapless, |ui| {
            let checkbox = Checkbox::without_text(&mut s.gapless);
            ui.add(checkbox).accessible_name(&*gapless);
        });
        divider(ui);
        crossfade(ui, tr, &p, s);
        divider(ui);
        let levelling = tr.tr("settings-replay-gain");
        let hint = tr.tr("settings-replay-gain-hint");
        row(ui, &p, &levelling, |ui| {
            replay_gain_combo(ui, tr, &levelling, &mut s.replay_gain);
        });
        caption(ui, &p, &hint, TextStyle::Small);
        divider(ui);
        let exclusive = tr.tr("settings-exclusive");
        let hint = tr.tr(if ctx.exclusive_supported {
            "settings-exclusive-hint"
        } else {
            "settings-exclusive-windows-only"
        });
        row(ui, &p, &exclusive, |ui| {
            let checkbox = Checkbox::without_text(&mut s.exclusive_output);
            let response = ui
                .add_enabled(ctx.exclusive_supported, checkbox)
                .accessible_name(&*exclusive);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(&*hint));
        });
        caption(ui, &p, &hint, TextStyle::Small);
        divider(ui);
        let history = tr.tr("settings-history");
        let hint = tr.tr("settings-history-hint");
        row(ui, &p, &history, |ui| {
            let checkbox = Checkbox::without_text(&mut s.history_enabled);
            let response = ui.add(checkbox).accessible_name(&*history);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(&*hint));
        });
        caption(ui, &p, &hint, TextStyle::Small);
        divider(ui);
        buttons_row(ui, |ui| {
            if ui.button(tr.tr("settings-history-clear")).clicked() {
                open_dialog(ui, ctx.modal_open, Dialog::ClearHistory);
            }
        });
    });
}

/// How a device combo box differs from another.
pub(super) struct DeviceChoice {
    /// Tells it from the other combo boxes on the page.
    pub(super) salt: &'static str,
    /// The message id of the first entry, the one that stands for no particular device.
    pub(super) none_key: &'static str,
}

/// An output device combo box, named `name` for assistive technology: the `choice`'s first
/// entry ("System default" for the music, "None" for the second device), then each device. A
/// saved device that is not in `devices` stays selected as "Unavailable device", so the
/// setting is kept until the user chooses another. Its id is never shown.
pub(super) fn device_combo(
    ui: &mut Ui,
    tr: &Localizer,
    name: &str,
    devices: &[DeviceInfo],
    selected: &mut Option<DeviceId>,
    choice: &DeviceChoice,
) {
    let system_default = tr.tr(choice.none_key);
    let unavailable = tr.tr("settings-device-unavailable");
    let listed = |id: &DeviceId| devices.iter().find(|d| d.id == *id);
    let missing = selected.as_ref().is_some_and(|id| listed(id).is_none());
    let text = match selected {
        None => system_default.to_string(),
        Some(id) => listed(id).map_or_else(|| unavailable.to_string(), |d| d.name.clone()),
    };
    ComboBox::from_id_salt(choice.salt)
        .width(DEVICE_COMBO_WIDTH)
        .truncate()
        .selected_text(text)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, None, &*system_default);
            for device in devices {
                ui.selectable_value(selected, Some(device.id.clone()), &device.name);
            }
            if missing {
                // Already the value: clicking it changes nothing.
                ui.add(Button::selectable(true, &*unavailable));
            }
        })
        .response
        .accessible_name(name);
}

/// Off, by track or by album.
fn replay_gain_combo(ui: &mut Ui, tr: &Localizer, name: &str, mode: &mut ReplayGainMode) {
    let text = |mode: ReplayGainMode| {
        tr.tr(match mode {
            ReplayGainMode::Off => "settings-replay-gain-off",
            ReplayGainMode::Track => "settings-replay-gain-track",
            ReplayGainMode::Album => "settings-replay-gain-album",
        })
        .into_owned()
    };
    ComboBox::from_id_salt("aria_replay_gain")
        .selected_text(text(*mode))
        .show_ui(ui, |ui| {
            for choice in [
                ReplayGainMode::Off,
                ReplayGainMode::Track,
                ReplayGainMode::Album,
            ] {
                ui.selectable_value(mode, choice, text(choice));
            }
        })
        .response
        .accessible_name(name);
}
