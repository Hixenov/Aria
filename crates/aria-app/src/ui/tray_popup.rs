//! The window a right click on the tray icon opens (since 0.5.6, on Windows): what plays, with
//! its cover, the transport and seek bar, the volume, and buttons to show Aria, open the
//! mini-player or quit. It sits over the icon and closes when it loses the focus.

use std::path::Path;

use aria_core::TrackId;
use eframe::egui::{
    self, Align, Button, Context, CornerRadius, Frame, Label, Layout, Margin, Pos2, Rect, RichText,
    Stroke, Ui, UiBuilder, Vec2, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2,
};

use crate::ui::layout::player_bar::{self, PlayerAction, PlayerBar};
use crate::ui::mini::paint_cover;
use crate::ui::now_shown;
use crate::ui::theme::{Palette, fonts::semibold};
use crate::ui::vinyl::cover::LocalCover;

/// The window's size, in points.
pub const SIZE: Vec2 = vec2(360.0, 232.0);
/// The cover's side.
const COVER: f32 = 84.0;
/// How far the window keeps from the click.
const GAP: f32 = 8.0;

/// What the user did in the window.
#[derive(Clone, Debug, PartialEq)]
pub enum PopupAction {
    Player(PlayerAction),
    ShowMain,
    ToggleMini,
    Quit,
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("aria_tray_popup")
}

/// Where the window goes for a click at `click` (points, on the screen), on a screen of
/// `screen` points: above and to the left of it, as the taskbar sits at the bottom right;
/// below it when there is no room above, and always on the screen.
pub fn place(click: Pos2, screen: Vec2) -> Pos2 {
    let x = (click.x - SIZE.x + GAP).clamp(0.0, (screen.x - SIZE.x).max(0.0));
    let above = click.y - SIZE.y - GAP;
    let y = if above >= 0.0 { above } else { click.y + GAP };
    pos2(x, y.clamp(0.0, (screen.y - SIZE.y).max(0.0)))
}

#[derive(Default)]
pub struct TrayPopup {
    /// Where it is, while it is open.
    at: Option<Pos2>,
    /// It has had the focus since it opened, so losing it closes it.
    focused_once: bool,
    cover: LocalCover,
}

impl TrayPopup {
    pub fn is_open(&self) -> bool {
        self.at.is_some()
    }

    /// Opens the window at `at` (points), or moves it there.
    pub fn open(&mut self, at: Pos2) {
        self.at = Some(at);
        self.focused_once = false;
    }

    pub fn close(&mut self) {
        self.at = None;
    }

    /// Draws the window while it is open, and returns what the user did in it.
    pub fn show(
        &mut self,
        ctx: &Context,
        bar: &mut PlayerBar<'_>,
        local: Option<(TrackId, &Path)>,
    ) -> Vec<PopupAction> {
        let Some(at) = self.at else {
            return Vec::new();
        };
        let builder = ViewportBuilder::default()
            .with_title("Aria")
            .with_inner_size(SIZE)
            .with_position(at)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false);
        let mut out = Vec::new();
        let mut close = false;
        let focused_once = &mut self.focused_once;
        let cover = &mut self.cover;
        ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
            let ctx = ui.ctx().clone();
            let (focused, escape) = ctx.input(|input| {
                (
                    input.viewport().focused,
                    input.key_pressed(egui::Key::Escape),
                )
            });
            if !*focused_once {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            match focused {
                Some(true) => *focused_once = true,
                Some(false) if *focused_once => close = true,
                _ => {}
            }
            if escape || ctx.input(|input| input.viewport().close_requested()) {
                close = true;
            }
            body(ui, bar, local, cover, &mut out);
        });
        if close
            || out
                .iter()
                .any(|action| !matches!(action, PopupAction::Player(_)))
        {
            self.close();
        }
        out
    }
}

fn body(
    ui: &mut Ui,
    bar: &mut PlayerBar<'_>,
    local: Option<(TrackId, &Path)>,
    cover: &mut LocalCover,
    out: &mut Vec<PopupAction>,
) {
    let p: Palette = *bar.palette;
    let rect = ui.max_rect();
    ui.painter().rect(
        rect,
        CornerRadius::ZERO,
        p.surface,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let ctx = ui.ctx().clone();
    let mut player = Vec::new();
    let shown = now_shown::what_plays(&ctx, bar, local, cover, &mut player);
    let inner = rect.shrink(14.0);

    // The cover, the title and the artist.
    let cover_rect = Rect::from_min_size(inner.min, Vec2::splat(COVER));
    paint_cover(ui.painter(), cover_rect, &shown, &p);
    let text = Rect::from_min_max(
        pos2(cover_rect.right() + 12.0, inner.top()),
        pos2(inner.right(), cover_rect.bottom()),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(text)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            let title = if shown.title.is_empty() {
                bar.tr.tr("tray-popup-nothing").into_owned()
            } else {
                shown.title.clone()
            };
            ui.add(
                Label::new(RichText::new(title).font(semibold(16.0)).color(p.text))
                    .truncate()
                    .selectable(false),
            );
            if !shown.artist.is_empty() {
                ui.add(
                    Label::new(RichText::new(&shown.artist).color(p.text_muted))
                        .truncate()
                        .selectable(false),
                );
            }
            ui.add_space(6.0);
            ui.scope_builder(
                UiBuilder::new().layout(Layout::left_to_right(Align::Center)),
                |ui| player_bar::volume_controls(ui, bar, &mut player),
            );
        },
    );

    // The transport and the seek bar.
    let controls = Rect::from_min_max(
        pos2(inner.left(), cover_rect.bottom() + 8.0),
        pos2(inner.right(), cover_rect.bottom() + 8.0 + 56.0),
    );
    player_bar::controls(ui, controls, bar, &mut player, false);

    // Show Aria, the mini-player, quit.
    let buttons = Rect::from_min_max(pos2(inner.left(), controls.bottom() + 6.0), inner.max);
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(buttons)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            let frame = Frame::new().inner_margin(Margin::symmetric(0, 0));
            frame.show(ui, |ui| {
                if ui.add(Button::new(bar.tr.tr("tray-popup-show"))).clicked() {
                    out.push(PopupAction::ShowMain);
                }
                if ui
                    .add(Button::new(bar.tr.tr("player-mini-player")))
                    .clicked()
                {
                    out.push(PopupAction::ToggleMini);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(bar.tr.tr("tray-quit"))).clicked() {
                        out.push(PopupAction::Quit);
                    }
                });
            });
        },
    );
    out.extend(player.into_iter().map(PopupAction::Player));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_opens_above_and_left_of_a_click_at_the_bottom_right() {
        let screen = vec2(1920.0, 1080.0);
        let at = place(pos2(1800.0, 1060.0), screen);
        assert_eq!(at, pos2(1800.0 - SIZE.x + GAP, 1060.0 - SIZE.y - GAP));
    }

    #[test]
    fn the_window_stays_on_the_screen() {
        let screen = vec2(1920.0, 1080.0);
        // A taskbar at the top: below the click.
        let at = place(pos2(1900.0, 10.0), screen);
        assert_eq!(at.y, 10.0 + GAP);
        assert!(at.x + SIZE.x <= screen.x);
        // A taskbar at the left: never off the left edge.
        let at = place(pos2(20.0, 600.0), screen);
        assert_eq!(at.x, 0.0);
    }

    #[test]
    fn opening_and_closing() {
        let mut popup = TrayPopup::default();
        assert!(!popup.is_open());
        popup.open(pos2(10.0, 10.0));
        assert!(popup.is_open());
        popup.close();
        assert!(!popup.is_open());
    }
}
