//! The lyrics beside the record in the full-screen mode (since 0.5.3): synced lines glide up as
//! the music goes, the current one lit in the middle; plain lyrics scroll.

use aria_core::i18n::Localizer;
use aria_core::lyrics_service::LyricsState;
use aria_lyrics::{Lyrics, SyncedLine, lrc::current_line};
use eframe::egui::{
    self, Align, Button, Id, Label, Layout, Rect, RichText, ScrollArea, Sense, TextWrapMode, Ui,
    UiBuilder, pos2, vec2,
};

use crate::ui::theme::{Palette, fonts::semibold};

/// What the lyrics column draws.
pub struct VinylLyrics<'a> {
    /// What was found for what plays; `None` while it is looked for.
    pub state: Option<&'a LyricsState>,
    pub position_ms: u64,
}

/// What the user did in the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyricsClick {
    Seek(u64),
    AllowOnline,
    Retry,
}

/// How many lines show above and below the current one.
const AROUND: usize = 5;
/// How long the lines take to glide to the next one, in seconds.
const GLIDE: f32 = 0.35;

/// Draws the lyrics in `rect`, and returns what was clicked.
pub fn show(
    ui: &mut Ui,
    tr: &Localizer,
    p: &Palette,
    rect: Rect,
    lyrics: &VinylLyrics<'_>,
) -> Option<LyricsClick> {
    let size = (rect.height() / 16.0).clamp(18.0, 32.0);
    match lyrics.state {
        None => {
            note(ui, rect, &tr.tr("lyrics-looking"), p, size);
            None
        }
        Some(LyricsState::Found(Lyrics::Synced(lines), _)) => {
            synced(ui, p, rect, lines, lyrics.position_ms, size)
        }
        Some(LyricsState::Found(Lyrics::Plain(text), _)) => {
            plain(ui, p, rect, text, size);
            None
        }
        Some(LyricsState::Instrumental) => {
            note(ui, rect, &tr.tr("lyrics-instrumental"), p, size);
            None
        }
        Some(LyricsState::NotFound) => {
            note(ui, rect, &tr.tr("lyrics-not-found"), p, size);
            None
        }
        Some(LyricsState::NotAsked) => offer(
            ui,
            p,
            rect,
            &tr.tr("lyrics-online-offer"),
            &tr.tr("lyrics-online-button"),
            LyricsClick::AllowOnline,
        ),
        Some(LyricsState::Failed(_)) => offer(
            ui,
            p,
            rect,
            &tr.tr("lyrics-failed"),
            &tr.tr("lyrics-retry"),
            LyricsClick::Retry,
        ),
    }
}

/// The synced lines: the current one in the middle, lit, the others fading with their
/// distance from it. A change of line glides; a click on a line plays from there.
fn synced(
    ui: &mut Ui,
    p: &Palette,
    rect: Rect,
    lines: &[SyncedLine],
    position_ms: u64,
    size: f32,
) -> Option<LyricsClick> {
    let current = current_line(lines, position_ms);
    let target = current.map_or(-1.0, |index| index as f32);
    let shown =
        ui.ctx()
            .animate_value_with_time(Id::unique("aria_vinyl_lyrics_line"), target, GLIDE);
    let step = size * 1.9;
    let centre = rect.center().y;
    let from = current.unwrap_or(0).saturating_sub(AROUND + 1);
    let to = (current.unwrap_or(0) + AROUND + 2).min(lines.len());
    let painter_clip = ui.clip_rect().intersect(rect);
    let mut clicked = None;
    for (index, line) in lines.iter().enumerate().take(to).skip(from) {
        let offset = index as f32 - shown;
        let distance = offset.abs();
        if distance > AROUND as f32 + 0.5 {
            continue;
        }
        let lit = current == Some(index);
        let text = if line.text.is_empty() {
            "♪"
        } else {
            &line.text
        };
        let fade = (1.0 - distance / (AROUND as f32 + 1.0)).clamp(0.0, 1.0);
        let colour = if lit {
            p.text
        } else {
            p.text_muted.gamma_multiply(0.35 + 0.65 * fade)
        };
        let rich = if lit {
            RichText::new(text)
                .font(semibold(size * 1.15))
                .color(colour)
        } else {
            RichText::new(text).size(size).color(colour)
        };
        let y = centre + offset * step;
        let line_rect = Rect::from_center_size(pos2(rect.center().x, y), vec2(rect.width(), step));
        if !painter_clip.intersects(line_rect) {
            continue;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(line_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.set_clip_rect(painter_clip);
        let response = child
            .add(
                Label::new(rich)
                    .wrap_mode(TextWrapMode::Truncate)
                    .selectable(false)
                    .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            clicked = Some(LyricsClick::Seek(line.at_ms));
        }
    }
    clicked
}

fn plain(ui: &mut Ui, p: &Palette, rect: Rect, text: &str, size: f32) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ScrollArea::vertical()
            .id_salt("aria_vinyl_lyrics_plain")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add(
                    Label::new(RichText::new(text).size(size * 0.8).color(p.text))
                        .wrap_mode(TextWrapMode::Wrap),
                );
            });
    });
}

/// A short message in the middle of the column.
fn note(ui: &mut Ui, rect: Rect, text: &str, p: &Palette, size: f32) {
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min).with_main_align(Align::Center)),
        |ui| {
            ui.add(
                Label::new(RichText::new(text).size(size * 0.8).color(p.text_muted))
                    .wrap_mode(TextWrapMode::Wrap)
                    .selectable(false),
            );
        },
    );
}

/// A message with one button under it.
fn offer(
    ui: &mut Ui,
    p: &Palette,
    rect: Rect,
    message: &str,
    button: &str,
    click: LyricsClick,
) -> Option<LyricsClick> {
    let mut clicked = None;
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min).with_main_align(Align::Center)),
        |ui| {
            ui.add(
                Label::new(RichText::new(message).color(p.text_muted))
                    .wrap_mode(TextWrapMode::Wrap),
            );
            ui.add_space(8.0);
            if ui
                .add(Button::new(RichText::new(button).color(p.accent)))
                .clicked()
            {
                clicked = Some(click);
            }
        },
    );
    clicked
}
