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

/// Where the window goes, in physical pixels: above the tray icon `icon` (left, top, right,
/// bottom; zero-sized when unknown, then the click stands for it), its right edge near the
/// click, or below the icon when there is no room above; always on `monitor`, the screen the
/// click is on. `size` is the window's own size in physical pixels.
pub fn place(click: Pos2, icon: Rect, monitor: Option<Rect>, size: Vec2) -> Pos2 {
    let icon = if icon.width() > 0.0 && icon.height() > 0.0 {
        icon
    } else {
        Rect::from_center_size(click, Vec2::ZERO)
    };
    let x = click.x - size.x + GAP;
    let above = icon.top() - size.y - GAP;
    let mut at = pos2(x, above);
    if let Some(screen) = monitor {
        if above < screen.top() {
            at.y = icon.bottom() + GAP;
        }
        // A taskbar on the left: open to the right of the icon rather than over the bar.
        if at.x < screen.left() {
            at.x = icon.right() + GAP;
        }
        at.x =
            at.x.clamp(screen.left(), (screen.right() - size.x).max(screen.left()));
        at.y =
            at.y.clamp(screen.top(), (screen.bottom() - size.y).max(screen.top()));
    }
    at
}

/// How many frames the window asks for the focus before it gives up asking: a refused focus
/// must not tap Alt at the app in front for ever.
const FOCUS_TRIES: u32 = 20;

#[derive(Default)]
pub struct TrayPopup {
    /// The click and the icon, in physical pixels, while it is open.
    at: Option<(Pos2, Rect)>,
    /// It has been moved to its place by its own scale.
    placed: bool,
    /// It has had the focus since it opened, so losing it closes it.
    focused_once: bool,
    /// Frames it has asked for the focus.
    focus_asked: u32,
    cover: LocalCover,
}

impl TrayPopup {
    pub fn is_open(&self) -> bool {
        self.at.is_some()
    }

    /// Opens the window for a right click at `click` on the icon `icon` (physical pixels), or
    /// moves it there.
    pub fn open(&mut self, click: Pos2, icon: Rect) {
        self.at = Some((click, icon));
        self.placed = false;
        self.focused_once = false;
        self.focus_asked = 0;
    }

    pub fn close(&mut self) {
        self.at = None;
    }

    /// Draws the window while it is open, and returns what the user did in it.
    /// `monitors` are the screens, in physical pixels.
    pub fn show(
        &mut self,
        ctx: &Context,
        bar: &mut PlayerBar<'_>,
        local: Option<(TrackId, &Path)>,
        monitors: &[Rect],
    ) -> Vec<PopupAction> {
        let Some((click, icon)) = self.at else {
            return Vec::new();
        };
        let monitor = monitors.iter().copied().find(|m| m.contains(click));
        // A first guess by the main window's scale; the window moves to its true place by its
        // own scale once it is there.
        let guess_ppp = ctx.pixels_per_point().max(0.1);
        let guess = place(click, icon, monitor, SIZE * guess_ppp) / guess_ppp;
        let builder = ViewportBuilder::default()
            .with_title("Aria")
            .with_inner_size(SIZE)
            .with_position(guess)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false);
        let mut out = Vec::new();
        let mut close = false;
        let focused_once = &mut self.focused_once;
        let focus_asked = &mut self.focus_asked;
        let placed = &mut self.placed;
        let cover = &mut self.cover;
        ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
            let ctx = ui.ctx().clone();
            if !*placed {
                *placed = true;
                let ppp = ctx.pixels_per_point().max(0.1);
                let at = place(click, icon, monitor, SIZE * ppp) / ppp;
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(at));
            }
            let (focused, escape) = ctx.input(|input| {
                (
                    input.viewport().focused,
                    input.key_pressed(egui::Key::Escape),
                )
            });
            if !*focused_once && *focus_asked < FOCUS_TRIES {
                *focus_asked += 1;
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
            // As the player bar lays it out: from the right.
            ui.scope_builder(
                UiBuilder::new().layout(Layout::right_to_left(Align::Center)),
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

    const SCREEN: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2::new(1920.0, 1080.0),
    };

    fn icon_at(x: f32, y: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(24.0, 40.0))
    }

    #[test]
    fn the_window_opens_above_the_icon_left_of_the_click() {
        let size = vec2(360.0, 232.0);
        let icon = icon_at(1790.0, 1040.0);
        let at = place(pos2(1800.0, 1060.0), icon, Some(SCREEN), size);
        assert_eq!(at, pos2(1800.0 - size.x + GAP, 1040.0 - size.y - GAP));
        assert!(at.y + size.y <= icon.top(), "it never covers the taskbar");
    }

    #[test]
    fn the_window_stays_on_the_screen_whatever_side_the_taskbar_is() {
        let size = vec2(360.0, 232.0);
        // At the top: below the icon.
        let at = place(pos2(1900.0, 10.0), icon_at(1890.0, 0.0), Some(SCREEN), size);
        assert_eq!(at.y, 40.0 + GAP);
        assert!(at.x + size.x <= SCREEN.right());
        // At the left: right of the icon, not over the bar.
        let at = place(pos2(20.0, 600.0), icon_at(8.0, 590.0), Some(SCREEN), size);
        assert_eq!(at.x, 32.0 + GAP);
    }

    #[test]
    fn a_second_monitor_left_of_the_first_is_respected() {
        let size = vec2(720.0, 464.0);
        let left = Rect::from_min_max(pos2(-2560.0, 0.0), pos2(0.0, 1440.0));
        let at = place(
            pos2(-100.0, 1420.0),
            icon_at(-110.0, 1400.0),
            Some(left),
            size,
        );
        assert!(left.contains_rect(Rect::from_min_size(at, size)), "{at:?}");
    }

    #[test]
    fn opening_and_closing() {
        let mut popup = TrayPopup::default();
        assert!(!popup.is_open());
        popup.open(pos2(10.0, 10.0), Rect::NOTHING);
        assert!(popup.is_open());
        popup.close();
        assert!(!popup.is_open());
    }
}
