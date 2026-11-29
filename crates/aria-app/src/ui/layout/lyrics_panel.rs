//! The right panel's lyrics view (since 0.5.0), opened from the player bar's lyrics button:
//! the lyrics of what plays, the current line lit and kept in view when they are synced.
//!
//! The view draws what it is given and returns what the user asked for as [`LyricsAction`]s.

use aria_core::i18n::Localizer;
use aria_core::lyrics_service::{LyricsSource, LyricsState};
use aria_lyrics::{Lyrics, SyncedLine, lrc::current_line};
use eframe::egui::{
    self, Align, Button, Id, Label, Layout, Panel, RichText, ScrollArea, Sense, TextStyle,
    TextWrapMode, Ui, vec2,
};

use super::{right_panel, surface_frame};
use crate::ui::{
    theme::{
        Palette, fonts, icons,
        visuals::{SPACE, TITLE_SIZE},
    },
    widgets::empty_state,
};

/// What the user did in the lyrics view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyricsAction {
    /// Play from this point of the track: a synced line was clicked.
    Seek(u64),
    /// Let Aria ask LRCLIB.
    AllowOnline,
    /// Ask again after a failure.
    Retry,
}

/// What the lyrics view draws.
pub struct LyricsView<'a> {
    /// Whether anything plays.
    pub playing_something: bool,
    /// What was found for it; `None` while it is being looked for.
    pub state: Option<&'a LyricsState>,
    /// Where the track is.
    pub position_ms: u64,
    /// Whether it is playing, so the view knows when the next line is due.
    pub playing: bool,
}

/// Shows the panel on its lyrics while `open`, and returns what the user did in it.
pub fn show(
    ui: &mut Ui,
    tr: &Localizer,
    p: &Palette,
    open: bool,
    view: &LyricsView<'_>,
) -> Vec<LyricsAction> {
    let mut actions = Vec::new();
    let mut expanded = open;
    Panel::right(right_panel::ID)
        .resizable(false)
        .exact_size(right_panel::WIDTH)
        .frame(surface_frame(p, SPACE[3]))
        .show_collapsible(ui, &mut expanded, |ui| {
            title(ui, tr, p);
            body(ui, tr, p, view, &mut actions);
        });
    actions
}

fn title(ui: &mut Ui, tr: &Localizer, p: &Palette) {
    let row = vec2(
        ui.available_width(),
        ui.text_style_height(&TextStyle::Heading),
    );
    ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
        let title = RichText::new(tr.tr("lyrics-title"))
            .font(fonts::semibold(TITLE_SIZE))
            .color(p.text);
        ui.add(Label::new(title).selectable(false).truncate());
    });
}

fn body(
    ui: &mut Ui,
    tr: &Localizer,
    p: &Palette,
    view: &LyricsView<'_>,
    out: &mut Vec<LyricsAction>,
) {
    if !view.playing_something {
        empty_state(ui, icons::QUOTES, &tr.tr("lyrics-nothing-playing"), "", p);
        return;
    }
    let Some(state) = view.state else {
        empty_state(ui, icons::QUOTES, &tr.tr("lyrics-looking"), "", p);
        return;
    };
    match state {
        LyricsState::Found(Lyrics::Synced(lines), source) => {
            synced(ui, p, lines, view, out);
            credit(ui, tr, p, *source);
        }
        LyricsState::Found(Lyrics::Plain(text), source) => {
            plain(ui, p, text);
            credit(ui, tr, p, *source);
        }
        LyricsState::Instrumental => {
            empty_state(ui, icons::QUOTES, &tr.tr("lyrics-instrumental"), "", p);
        }
        LyricsState::NotFound => {
            empty_state(ui, icons::QUOTES, &tr.tr("lyrics-not-found"), "", p);
        }
        LyricsState::NotAsked => {
            offer(
                ui,
                p,
                &tr.tr("lyrics-online-offer"),
                &tr.tr("lyrics-online-button"),
                LyricsAction::AllowOnline,
                out,
            );
        }
        LyricsState::Failed(_) => {
            offer(
                ui,
                p,
                &tr.tr("lyrics-failed"),
                &tr.tr("lyrics-retry"),
                LyricsAction::Retry,
                out,
            );
        }
    }
}

/// Synced lines: the current one lit and, when it changes, scrolled to the middle. A click on
/// a line plays from there.
fn synced(
    ui: &mut Ui,
    p: &Palette,
    lines: &[SyncedLine],
    view: &LyricsView<'_>,
    out: &mut Vec<LyricsAction>,
) {
    let current = current_line(lines, view.position_ms);
    let last_id = Id::unique("aria_lyrics_scrolled_to");
    let scrolled_to: Option<Option<usize>> = ui.data(|data| data.get_temp(last_id));
    let scroll = scrolled_to != Some(current);
    let size = TextStyle::Body.resolve(ui.style()).size * 1.15;
    let height = ui.available_height() - ui.text_style_height(&TextStyle::Small) - SPACE[2];
    ScrollArea::vertical()
        .id_salt("aria_lyrics_lines")
        .auto_shrink(false)
        .max_height(height.max(0.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE[1];
            for (index, line) in lines.iter().enumerate() {
                let lit = current == Some(index);
                let text = if line.text.is_empty() {
                    "♪"
                } else {
                    &line.text
                };
                let rich = if lit {
                    RichText::new(text)
                        .font(fonts::semibold(size))
                        .color(p.text)
                } else {
                    RichText::new(text).size(size).color(p.text_muted)
                };
                let response = ui
                    .add(
                        Label::new(rich)
                            .wrap_mode(TextWrapMode::Wrap)
                            .selectable(false)
                            .sense(Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    out.push(LyricsAction::Seek(line.at_ms));
                }
                if lit && scroll {
                    response.scroll_to_me(Some(Align::Center));
                }
            }
        });
    if scroll {
        ui.data_mut(|data| data.insert_temp(last_id, current));
    }
    if view.playing
        && let Some(next) = lines
            .get(current.map_or(0, |index| index + 1))
            .filter(|next| next.at_ms > view.position_ms)
    {
        let wait = next.at_ms - view.position_ms;
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(wait));
    }
}

fn plain(ui: &mut Ui, p: &Palette, text: &str) {
    let height = ui.available_height() - ui.text_style_height(&TextStyle::Small) - SPACE[2];
    ScrollArea::vertical()
        .id_salt("aria_lyrics_plain")
        .auto_shrink(false)
        .max_height(height.max(0.0))
        .show(ui, |ui| {
            ui.add(
                Label::new(RichText::new(text).color(p.text))
                    .wrap_mode(TextWrapMode::Wrap)
                    .selectable(true),
            );
        });
}

/// Where the lyrics came from, when it was LRCLIB.
fn credit(ui: &mut Ui, tr: &Localizer, p: &Palette, source: LyricsSource) {
    if source == LyricsSource::Lrclib {
        ui.add_space(SPACE[1]);
        let text = RichText::new(tr.tr("lyrics-from-lrclib"))
            .small()
            .color(p.text_muted);
        ui.add(Label::new(text).selectable(false));
    }
}

/// A message with one button under it.
fn offer(
    ui: &mut Ui,
    p: &Palette,
    message: &str,
    button: &str,
    action: LyricsAction,
    out: &mut Vec<LyricsAction>,
) {
    ui.add_space(SPACE[3]);
    ui.add(Label::new(RichText::new(message).color(p.text_muted)).wrap_mode(TextWrapMode::Wrap));
    ui.add_space(SPACE[2]);
    let text = RichText::new(button).color(p.accent);
    if ui.add(Button::new(text)).clicked() {
        out.push(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aria_core::{i18n::Localizer, settings::Language};
    use eframe::egui;
    use egui_kittest::{Harness, kittest::Queryable};

    struct World {
        tr: Localizer,
        state: Option<LyricsState>,
        playing_something: bool,
        position_ms: u64,
        out: Vec<LyricsAction>,
    }

    fn harness(state: Option<LyricsState>, position_ms: u64) -> Harness<'static, World> {
        let world = World {
            tr: Localizer::new(Language::En).unwrap(),
            state,
            playing_something: true,
            position_ms,
            out: Vec::new(),
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(800.0, 600.0))
            .with_context_setup(crate::ui::theme::fonts::install)
            .build_ui_state(
                |ui, world: &mut World| {
                    let p = Palette::dark();
                    let view = LyricsView {
                        playing_something: world.playing_something,
                        state: world.state.as_ref(),
                        position_ms: world.position_ms,
                        playing: false,
                    };
                    let out = show(ui, &world.tr, &p, true, &view);
                    world.out.extend(out);
                },
                world,
            );
        harness.run();
        harness
    }

    fn lines() -> LyricsState {
        LyricsState::Found(
            Lyrics::Synced(vec![
                SyncedLine {
                    at_ms: 1_000,
                    text: "First line".to_owned(),
                },
                SyncedLine {
                    at_ms: 5_000,
                    text: "Second line".to_owned(),
                },
            ]),
            LyricsSource::Lrclib,
        )
    }

    #[test]
    fn synced_lines_show_with_their_source_and_seek_on_click() {
        let mut harness = harness(Some(lines()), 6_000);
        harness.get_by_label("First line").click();
        harness.run();
        assert_eq!(harness.state().out, vec![LyricsAction::Seek(1_000)]);
        assert!(harness.query_by_label("Lyrics from LRCLIB").is_some());
    }

    #[test]
    fn local_lyrics_have_no_credit() {
        let state = LyricsState::Found(Lyrics::Plain("Some words".to_owned()), LyricsSource::Local);
        let harness = harness(Some(state), 0);
        assert!(harness.query_by_label("Some words").is_some());
        assert!(harness.query_by_label("Lyrics from LRCLIB").is_none());
    }

    #[test]
    fn the_online_offer_asks_before_anything_is_sent() {
        let mut harness = harness(Some(LyricsState::NotAsked), 0);
        harness.get_by_label("Look up on LRCLIB").click();
        harness.run();
        assert_eq!(harness.state().out, vec![LyricsAction::AllowOnline]);
    }

    #[test]
    fn a_failure_offers_to_try_again() {
        let mut harness = harness(Some(LyricsState::Failed("network".to_owned())), 0);
        harness.get_by_label("Try again").click();
        harness.run();
        assert_eq!(harness.state().out, vec![LyricsAction::Retry]);
    }

    #[test]
    fn each_state_says_what_it_is() {
        for (state, text) in [
            (None, "Looking for lyrics…"),
            (
                Some(LyricsState::NotFound),
                "No lyrics found for this track.",
            ),
            (Some(LyricsState::Instrumental), "Instrumental"),
        ] {
            let harness = harness(state, 0);
            assert!(harness.query_by_label(text).is_some(), "{text}");
        }
        let mut idle = harness(None, 0);
        idle.state_mut().playing_something = false;
        idle.run();
        assert!(
            idle.query_by_label("Lyrics show here while a track plays.")
                .is_some()
        );
    }
}
