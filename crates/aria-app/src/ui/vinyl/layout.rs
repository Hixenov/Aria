//! Where things go on the screen: the sleeve and the record side by side on a wide window, the
//! record large and partly off the left edge on a narrow one.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// From this width-to-height ratio on, the sleeve lies beside the record.
pub const WIDE_RATIO: f32 = 1.4;
/// The height of the control strip along the bottom.
pub const STRIP: f32 = 96.0;
/// How far the artist line reaches below the title block's anchor.
pub const ARTIST_BELOW: f32 = 32.0;
/// The margin around the title.
const MARGIN: f32 = 48.0;
/// The narrowest the lyrics column may be.
const LYRICS_MIN_WIDTH: f32 = 220.0;

/// Where the volume goes in the control strip: at its right, centred in its height.
pub fn volume_rect(strip: Rect) -> Rect {
    let height = 40.0;
    Rect::from_min_max(
        pos2(strip.right() - 260.0, strip.center().y - height / 2.0),
        pos2(strip.right() - 24.0, strip.center().y + height / 2.0),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The sleeve, on a wide window.
    pub sleeve: Option<Rect>,
    /// The record's square.
    pub record: Rect,
    /// Where the tonearm turns, outside the record at its top right.
    pub arm_pivot: Pos2,
    /// The bottom left of the title block.
    pub title: Pos2,
    /// Where the lyrics go, right of the record, when there is room for them.
    pub lyrics: Option<Rect>,
}

pub fn layout(screen: Rect) -> Layout {
    let (w, h) = (screen.width(), screen.height());
    let title = pos2(
        screen.left() + MARGIN,
        screen.bottom() - STRIP - ARTIST_BELOW - MARGIN / 3.0,
    );
    let (sleeve, record) = if w >= WIDE_RATIO * h {
        let side = 0.62 * h;
        // The sleeve, then the record over its right edge, reaching a quarter past it.
        let group = side * 1.25;
        let left = screen.center().x - 0.05 * w - group / 2.0;
        let top = screen.center().y - 0.04 * h - side / 2.0;
        let sleeve = Rect::from_min_size(pos2(left, top), Vec2::splat(side));
        let centre = pos2(sleeve.right() - side / 4.0, sleeve.center().y);
        (
            Some(sleeve),
            Rect::from_center_size(centre, Vec2::splat(side)),
        )
    } else {
        let d = 1.15 * w.min(h);
        let centre = pos2(screen.left() + 0.3 * d, screen.top() + 0.4 * h);
        (None, Rect::from_center_size(centre, Vec2::splat(d)))
    };
    let d = record.width();
    let arm_pivot = record.center() + vec2(0.4 * d, -0.4 * d);
    // Past the record and its tonearm, down to the title's top.
    let left = (record.right() + 0.03 * w).max(screen.left() + 0.5 * w);
    let lyrics = Rect::from_min_max(
        pos2(left, screen.top() + 0.1 * h),
        pos2(screen.right() - MARGIN, title.y - 2.0 * ARTIST_BELOW),
    );
    let lyrics = (lyrics.width() >= LYRICS_MIN_WIDTH && lyrics.height() >= 120.0).then_some(lyrics);
    Layout {
        sleeve,
        record,
        arm_pivot,
        title,
        lyrics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(w, h))
    }

    /// The share of the record's disc inside `screen`, sampled on a grid.
    fn inside(record: Rect, screen: Rect) -> f32 {
        let (mut all, mut seen) = (0.0, 0.0);
        let r = record.width() / 2.0;
        for i in 0..100 {
            for j in 0..100 {
                let p =
                    record.min + vec2(i as f32 + 0.5, j as f32 + 0.5) * (record.width() / 100.0);
                if p.distance(record.center()) <= r {
                    all += 1.0;
                    if screen.contains(p) {
                        seen += 1.0;
                    }
                }
            }
        }
        seen / all
    }

    #[test]
    fn the_lyrics_sit_right_of_the_record_inside_the_screen() {
        for (w, h) in [
            (1920.0, 1080.0),
            (1280.0, 720.0),
            (2560.0, 1080.0),
            (1366.0, 768.0),
        ] {
            let s = screen(w, h);
            let place = layout(s);
            let lyrics = place
                .lyrics
                .unwrap_or_else(|| panic!("no lyrics at {w}x{h}"));
            assert!(s.contains_rect(lyrics), "{w}x{h}: {lyrics:?}");
            assert!(
                lyrics.left() >= place.record.right(),
                "{w}x{h}: over the record"
            );
            assert!(lyrics.bottom() <= place.title.y, "{w}x{h}: over the title");
        }
    }

    #[test]
    fn a_narrow_screen_keeps_room_for_lyrics_or_shows_none() {
        for (w, h) in [(900.0, 600.0), (1024.0, 1024.0), (800.0, 1280.0)] {
            let s = screen(w, h);
            if let Some(lyrics) = layout(s).lyrics {
                assert!(s.contains_rect(lyrics));
                assert!(lyrics.width() >= LYRICS_MIN_WIDTH);
            }
        }
    }

    #[test]
    fn the_title_clears_the_control_strip() {
        for (w, h) in [
            (1920.0, 1080.0),
            (1280.0, 1024.0),
            (800.0, 1200.0),
            (3440.0, 1440.0),
        ] {
            let s = screen(w, h);
            let title = layout(s).title;
            assert!(
                title.y + ARTIST_BELOW <= s.bottom() - STRIP,
                "{w}x{h}: the artist line ends at {} under the strip at {}",
                title.y + ARTIST_BELOW,
                s.bottom() - STRIP
            );
        }
    }

    #[test]
    fn the_volume_is_centred_in_the_strip() {
        let s = screen(1920.0, 1080.0);
        let strip = Rect::from_min_max(pos2(s.left(), s.bottom() - STRIP), s.max);
        let volume = volume_rect(strip);
        assert!((volume.center().y - strip.center().y).abs() < 0.5);
        assert!(strip.contains_rect(volume));
        assert!(volume.right() < strip.right());
    }

    #[test]
    fn layout_is_wide_from_1_4() {
        assert!(layout(screen(1400.0, 1000.0)).sleeve.is_some());
        assert!(layout(screen(1399.0, 1000.0)).sleeve.is_none());
    }

    #[test]
    fn the_record_is_on_screen_enough() {
        let narrow = screen(800.0, 1200.0);
        assert!(inside(layout(narrow).record, narrow) >= 0.7);
        let wide = screen(1920.0, 1080.0);
        let l = layout(wide);
        let sleeve = l.sleeve.unwrap();
        assert!(
            sleeve.intersects(l.record),
            "the record lies over the sleeve"
        );
        for rect in [sleeve, l.record] {
            assert!(rect.top() >= 0.0 && rect.bottom() <= 1080.0, "{rect:?}");
        }
        assert!(inside(l.record, wide) > 0.99);
        assert!(wide.contains(l.arm_pivot));
    }
}
