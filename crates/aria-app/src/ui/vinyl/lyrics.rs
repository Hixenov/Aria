//! The lyrics beside the record in the full-screen mode (since 0.5.3): synced lines glide up as
//! the music goes, the current one lit in the middle; plain lyrics scroll.

use aria_core::i18n::Localizer;
use aria_core::lyrics_service::{LyricsSource, LyricsState};
use aria_lyrics::{Lyrics, SyncedLine, lrc::current_line};
use eframe::egui::{
    self, Align, Button, FontId, Id, Label, Layout, Rect, RichText, ScrollArea, Sense,
    TextWrapMode, Ui, UiBuilder, pos2, vec2,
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
    let size = (rect.height() / 16.0)
        .min(rect.width() / 16.0)
        .clamp(16.0, 32.0);
    match lyrics.state {
        None => {
            note(ui, rect, &tr.tr("lyrics-looking"), p, size);
            None
        }
        Some(LyricsState::Found(Lyrics::Synced(lines), source)) => {
            let (body, credit_rect) = split_credit(rect, *source);
            let clicked = synced(ui, p, body, lines, lyrics.position_ms, size);
            credit(ui, tr, p, credit_rect);
            clicked
        }
        Some(LyricsState::Found(Lyrics::Plain(text), source)) => {
            let (body, credit_rect) = split_credit(rect, *source);
            plain(ui, p, body, text, size);
            credit(ui, tr, p, credit_rect);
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
/// distance from it. Long lines wrap. A change of line glides; a jump (a new track, a seek)
/// snaps. A click on a line plays from there.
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
    let id = Id::unique("aria_vinyl_lyrics_line");
    let mut shown = ui.ctx().animate_value_with_time(id, target, GLIDE);
    if (target - shown).abs() > 1.5 {
        shown = ui.ctx().animate_value_with_time(id, target, 0.0);
    }
    let anchor = current.unwrap_or(0);
    let from = anchor.saturating_sub(AROUND);
    let to = (anchor + AROUND + 1).min(lines.len());
    let gap = size * 0.7;
    // Each line's font, colour and measured height, wrapped to the column.
    let laid: Vec<(usize, RichText, f32)> = (from..to)
        .map(|index| {
            let line = &lines[index];
            let lit = current == Some(index);
            let text = if line.text.is_empty() {
                "♪"
            } else {
                &line.text
            };
            let distance = (index as f32 - shown).abs();
            let fade = (1.0 - distance / (AROUND as f32 + 1.0)).clamp(0.0, 1.0);
            let (font, colour) = if lit {
                (semibold(size * 1.15), p.text)
            } else {
                (
                    FontId::proportional(size),
                    p.text_muted.gamma_multiply(0.35 + 0.65 * fade),
                )
            };
            let height = ui
                .painter()
                .layout(text.to_owned(), font.clone(), colour, rect.width())
                .size()
                .y;
            (index, RichText::new(text).font(font).color(colour), height)
        })
        .collect();
    // Stack them around the anchor line, whose middle is the column's middle, then move the
    // stack by how far the glide still has to go.
    let mut tops = vec![0.0_f32; laid.len()];
    let anchor_at = anchor - from;
    let anchor_height = laid.get(anchor_at).map_or(size, |(_, _, h)| *h);
    let mut y = rect.center().y - anchor_height / 2.0;
    for i in (0..anchor_at).rev() {
        y -= laid[i].2 + gap;
        tops[i] = y;
    }
    let mut y = rect.center().y - anchor_height / 2.0;
    for (i, top) in tops.iter_mut().enumerate().skip(anchor_at) {
        *top = y;
        y += laid[i].2 + gap;
    }
    let step = anchor_height + gap;
    let glide = (target - shown) * step;
    let clip = ui.clip_rect().intersect(rect);
    let mut clicked = None;
    for ((index, rich, height), top) in laid.into_iter().zip(tops) {
        let line_rect =
            Rect::from_min_size(pos2(rect.left(), top + glide), vec2(rect.width(), height));
        if !clip.intersects(line_rect) {
            continue;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(line_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_clip_rect(clip);
        let response = child
            .add(
                Label::new(rich)
                    .wrap_mode(TextWrapMode::Wrap)
                    .selectable(false)
                    .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            clicked = Some(LyricsClick::Seek(lines[index].at_ms));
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

/// The column without, and the row for, "Lyrics from LRCLIB" when they came from there.
fn split_credit(rect: Rect, source: LyricsSource) -> (Rect, Option<Rect>) {
    if source != LyricsSource::Lrclib {
        return (rect, None);
    }
    let row = 24.0;
    let body = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - row));
    let credit = Rect::from_min_max(pos2(rect.left(), rect.bottom() - row), rect.max);
    (body, Some(credit))
}

fn credit(ui: &mut Ui, tr: &Localizer, p: &Palette, rect: Option<Rect>) {
    let Some(rect) = rect else {
        return;
    };
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        let text = RichText::new(tr.tr("lyrics-from-lrclib"))
            .small()
            .color(p.text_muted);
        ui.add(Label::new(text).selectable(false));
    });
}

/// The part of the column a message goes in: from two fifths down, so it sits about the
/// middle.
fn message_rect(rect: Rect) -> Rect {
    Rect::from_min_max(
        pos2(rect.left(), rect.top() + rect.height() * 0.4),
        rect.max,
    )
}

/// A short message about the middle of the column.
fn note(ui: &mut Ui, rect: Rect, text: &str, p: &Palette, size: f32) {
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(message_rect(rect))
            .layout(Layout::top_down(Align::Min)),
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
            .max_rect(message_rect(rect))
            .layout(Layout::top_down(Align::Min)),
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
