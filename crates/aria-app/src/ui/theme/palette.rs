//! Color tokens. The only place color literals are allowed.

use aria_core::settings::{CustomColours, Rgb, Scheme, Settings};
use eframe::egui::{self, Color32};

/// Semantic color tokens for one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_raised: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub focus: Color32,
    pub danger: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Share of the way `accent_hover` moves toward white (dark) or black (light).
const HOVER_MIX: f32 = 0.12;

impl Palette {
    /// Base dark palette.
    pub const fn dark() -> Self {
        let accent = rgb(0x2E, 0xC4, 0xB6);
        Self {
            bg: rgb(0x12, 0x14, 0x17),
            surface: rgb(0x1A, 0x1D, 0x21),
            surface_raised: rgb(0x23, 0x27, 0x2D),
            border: rgb(0x2E, 0x33, 0x3A),
            text: rgb(0xE8, 0xEA, 0xED),
            text_muted: rgb(0x9A, 0xA0, 0xA6),
            accent,
            accent_hover: accent,
            focus: accent,
            danger: rgb(0xE5, 0x48, 0x4D),
        }
    }

    /// Base light palette.
    pub const fn light() -> Self {
        let accent = rgb(0x13, 0x89, 0x7F);
        Self {
            bg: rgb(0xF7, 0xF8, 0xFA),
            surface: rgb(0xFF, 0xFF, 0xFF),
            surface_raised: rgb(0xEE, 0xF0, 0xF3),
            border: rgb(0xD9, 0xDD, 0xE3),
            text: rgb(0x16, 0x18, 0x1C),
            text_muted: rgb(0x5F, 0x66, 0x70),
            accent,
            accent_hover: accent,
            focus: accent,
            danger: rgb(0xC6, 0x28, 0x28),
        }
    }

    /// The base palette of `scheme`, dark or light.
    pub const fn of(scheme: Scheme, dark: bool) -> Self {
        // bg, surface, raised, border, text, muted, accent, danger
        let c: [Color32; 8] = match (scheme, dark) {
            // The custom scheme's own colours come from the settings; without them it is Teal.
            (Scheme::Teal | Scheme::Custom, true) => return Self::dark(),
            (Scheme::Teal | Scheme::Custom, false) => return Self::light(),
            (Scheme::Midnight, true) => [
                rgb(0x0E, 0x12, 0x20),
                rgb(0x15, 0x1A, 0x2C),
                rgb(0x1D, 0x23, 0x38),
                rgb(0x2A, 0x31, 0x50),
                rgb(0xE6, 0xE9, 0xF2),
                rgb(0x9A, 0xA2, 0xBC),
                rgb(0x6C, 0x8C, 0xFF),
                rgb(0xE5, 0x48, 0x4D),
            ],
            (Scheme::Midnight, false) => [
                rgb(0xF5, 0xF7, 0xFD),
                rgb(0xFF, 0xFF, 0xFF),
                rgb(0xEC, 0xEF, 0xF8),
                rgb(0xD5, 0xDA, 0xEA),
                rgb(0x14, 0x18, 0x26),
                rgb(0x58, 0x60, 0x79),
                rgb(0x3A, 0x5B, 0xD9),
                rgb(0xC6, 0x28, 0x28),
            ],
            (Scheme::Forest, true) => [
                rgb(0x0F, 0x15, 0x12),
                rgb(0x16, 0x1E, 0x19),
                rgb(0x1E, 0x28, 0x22),
                rgb(0x2A, 0x37, 0x2F),
                rgb(0xE5, 0xEC, 0xE7),
                rgb(0x98, 0xA6, 0x9D),
                rgb(0x5C, 0xC2, 0x7A),
                rgb(0xE5, 0x48, 0x4D),
            ],
            (Scheme::Forest, false) => [
                rgb(0xF5, 0xF8, 0xF5),
                rgb(0xFF, 0xFF, 0xFF),
                rgb(0xEB, 0xF0, 0xEC),
                rgb(0xD3, 0xDD, 0xD6),
                rgb(0x13, 0x1A, 0x15),
                rgb(0x56, 0x64, 0x5A),
                rgb(0x2E, 0x7D, 0x46),
                rgb(0xC6, 0x28, 0x28),
            ],
            (Scheme::Sunset, true) => [
                rgb(0x17, 0x12, 0x0F),
                rgb(0x1F, 0x18, 0x14),
                rgb(0x29, 0x20, 0x1A),
                rgb(0x3A, 0x2D, 0x24),
                rgb(0xF0, 0xE8, 0xE2),
                rgb(0xA8, 0x9A, 0x90),
                rgb(0xF0, 0x8A, 0x3C),
                rgb(0xE5, 0x48, 0x4D),
            ],
            (Scheme::Sunset, false) => [
                rgb(0xFB, 0xF7, 0xF3),
                rgb(0xFF, 0xFF, 0xFF),
                rgb(0xF3, 0xEC, 0xE5),
                rgb(0xE3, 0xD7, 0xCC),
                rgb(0x1C, 0x16, 0x11),
                rgb(0x6B, 0x5D, 0x52),
                rgb(0xA8, 0x50, 0x10),
                rgb(0xC6, 0x28, 0x28),
            ],
            (Scheme::Rose, true) => [
                rgb(0x17, 0x10, 0x14),
                rgb(0x1F, 0x16, 0x1B),
                rgb(0x29, 0x1D, 0x24),
                rgb(0x3A, 0x2A, 0x33),
                rgb(0xF0, 0xE6, 0xEB),
                rgb(0xA8, 0x97, 0x9F),
                rgb(0xF0, 0x62, 0x92),
                rgb(0xE5, 0x48, 0x4D),
            ],
            (Scheme::Rose, false) => [
                rgb(0xFC, 0xF6, 0xF8),
                rgb(0xFF, 0xFF, 0xFF),
                rgb(0xF4, 0xEA, 0xEE),
                rgb(0xE6, 0xD5, 0xDC),
                rgb(0x1C, 0x12, 0x17),
                rgb(0x6D, 0x58, 0x62),
                rgb(0xC2, 0x18, 0x5B),
                rgb(0xC6, 0x28, 0x28),
            ],
            (Scheme::Graphite, true) => [
                rgb(0x11, 0x11, 0x11),
                rgb(0x18, 0x18, 0x18),
                rgb(0x20, 0x20, 0x20),
                rgb(0x2E, 0x2E, 0x2E),
                rgb(0xED, 0xED, 0xED),
                rgb(0xA0, 0xA0, 0xA0),
                // A cool steel tint, so the accent never reads as just another grey text.
                rgb(0x7F, 0xB2, 0xE0),
                rgb(0xE5, 0x48, 0x4D),
            ],
            (Scheme::Graphite, false) => [
                rgb(0xF6, 0xF6, 0xF6),
                rgb(0xFF, 0xFF, 0xFF),
                rgb(0xEC, 0xEC, 0xEC),
                rgb(0xD6, 0xD6, 0xD6),
                rgb(0x16, 0x16, 0x16),
                rgb(0x5E, 0x5E, 0x5E),
                rgb(0x2B, 0x5F, 0x8F),
                rgb(0xC6, 0x28, 0x28),
            ],
        };
        Self {
            bg: c[0],
            surface: c[1],
            surface_raised: c[2],
            border: c[3],
            text: c[4],
            text_muted: c[5],
            accent: c[6],
            accent_hover: c[6],
            focus: c[6],
            danger: c[7],
        }
    }

    /// A palette of the user's own colours.
    pub fn from_custom(c: &CustomColours) -> Self {
        let colour = |c: Rgb| rgb(c.r, c.g, c.b);
        Self {
            bg: colour(c.bg),
            surface: colour(c.surface),
            surface_raised: colour(c.raised),
            border: colour(c.border),
            text: colour(c.text),
            text_muted: colour(c.muted),
            accent: colour(c.accent),
            accent_hover: colour(c.accent),
            focus: colour(c.accent),
            danger: colour(c.danger),
        }
    }

    /// These colours as the user's own, to start a custom scheme from.
    pub fn to_custom(&self) -> CustomColours {
        let rgb = |c: Color32| Rgb {
            r: c.r(),
            g: c.g(),
            b: c.b(),
        };
        CustomColours {
            bg: rgb(self.bg),
            surface: rgb(self.surface),
            raised: rgb(self.surface_raised),
            border: rgb(self.border),
            text: rgb(self.text),
            muted: rgb(self.text_muted),
            accent: rgb(self.accent),
            danger: rgb(self.danger),
        }
    }

    /// The base palette for `dark` or light as the settings say: the scheme's, or the user's
    /// own for the custom scheme, before any accent override.
    pub fn base(s: &Settings, dark: bool) -> Self {
        let custom = s
            .user_schemes
            .get(s.user_scheme)
            .and_then(|mine| if dark { mine.dark } else { mine.light });
        match (s.scheme, custom) {
            (Scheme::Custom, Some(colours)) => Self::from_custom(&colours),
            (scheme, _) => Self::of(scheme, dark),
        }
    }

    /// Whether the main pairs read well: text 4.5:1 on the background and the panels, muted
    /// text and the accent 3:1. A custom scheme that fails is warned about, not refused.
    pub fn readable(&self) -> bool {
        contrast_ratio(self.text, self.bg) >= 4.5
            && contrast_ratio(self.text, self.surface) >= 4.5
            && contrast_ratio(self.text_muted, self.bg) >= 3.0
            && contrast_ratio(self.accent, self.bg) >= 3.0
    }

    /// Applies an optional accent override and derives `accent_hover` and `focus`.
    ///
    /// Dark versus light is decided by the relative luminance of `bg` (below 0.5 is dark).
    /// Hover mixes 12% toward white in dark mode and 12% toward black in light mode.
    pub fn with_accent(mut self, accent: Option<Rgb>) -> Self {
        if let Some(a) = accent {
            self.accent = rgb(a.r, a.g, a.b);
        }
        let target = if luminance(self.bg) < 0.5 {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        self.accent_hover = mix(self.accent, target, HOVER_MIX);
        self.focus = self.accent;
        self
    }

    /// Palette for a theme with the user's per-mode accent override applied.
    /// A scheme of the user's own has its own accent, so the override is left out.
    pub fn for_theme(theme: egui::Theme, s: &Settings) -> Self {
        let own = s.scheme == Scheme::Custom && s.user_schemes.get(s.user_scheme).is_some();
        let accent = |a: Option<aria_core::settings::Rgb>| if own { None } else { a };
        match theme {
            egui::Theme::Dark => Self::base(s, true).with_accent(accent(s.accent_dark)),
            egui::Theme::Light => Self::base(s, false).with_accent(accent(s.accent_light)),
        }
    }

    /// Black or white, whichever contrasts more with `accent`.
    pub fn on_accent(&self) -> Color32 {
        if contrast_ratio(Color32::BLACK, self.accent)
            >= contrast_ratio(Color32::WHITE, self.accent)
        {
            Color32::BLACK
        } else {
            Color32::WHITE
        }
    }
}

/// `a` moved toward `b` by `t` (0 to 1).
pub(crate) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// WCAG relative luminance of an sRGB color.
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio between two colors (1.0 to 21.0).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::visuals::visuals;

    #[test]
    fn a_scheme_of_ones_own_keeps_its_own_accent() {
        use aria_core::settings::{Rgb, Settings, UserScheme};
        let mut colours = Palette::of(Scheme::Teal, true).to_custom();
        colours.accent = Rgb {
            r: 255,
            g: 0,
            b: 128,
        };
        let mut s = Settings {
            scheme: Scheme::Custom,
            user_schemes: vec![UserScheme {
                name: "Mine".to_owned(),
                dark: Some(colours),
                light: None,
            }],
            accent_dark: Some(Rgb { r: 1, g: 2, b: 3 }),
            ..Settings::default()
        };
        let accent = |s: &Settings| Palette::for_theme(egui::Theme::Dark, s).accent;
        assert_eq!(accent(&s), Color32::from_rgb(255, 0, 128));
        s.scheme = Scheme::Teal;
        assert_eq!(
            accent(&s),
            Color32::from_rgb(1, 2, 3),
            "Teal keeps the override"
        );
    }

    #[test]
    fn text_contrast_meets_aa() {
        for p in [Palette::dark(), Palette::light()] {
            assert!(contrast_ratio(p.text, p.bg) >= 7.0);
            assert!(contrast_ratio(p.text_muted, p.bg) >= 4.5);
            assert!(contrast_ratio(p.text, p.surface) >= 4.5);
        }
    }
    /// Every ready-made scheme's palettes, dark and light.
    fn every_palette() -> Vec<(Scheme, bool, Palette)> {
        Scheme::READY
            .into_iter()
            .flat_map(|scheme| [true, false].map(|dark| (scheme, dark, Palette::of(scheme, dark))))
            .collect()
    }

    #[test]
    fn every_scheme_meets_the_contrast_rules() {
        for (scheme, dark, p) in every_palette() {
            let p = p.with_accent(None);
            let name = format!("{scheme:?} dark={dark}");
            assert!(contrast_ratio(p.text, p.bg) >= 7.0, "{name}: text");
            assert!(contrast_ratio(p.text_muted, p.bg) >= 4.5, "{name}: muted");
            assert!(
                contrast_ratio(p.text, p.surface) >= 4.5,
                "{name}: text on surface"
            );
            assert!(contrast_ratio(p.accent, p.bg) >= 3.0, "{name}: accent");
            assert!(
                contrast_ratio(p.on_accent(), p.accent) >= 4.5,
                "{name}: on accent"
            );
            assert!(contrast_ratio(p.danger, p.bg) >= 3.0, "{name}: danger");
            assert_eq!(luminance(p.bg) < 0.5, dark, "{name}: dark or light");
            // The accent marks the playing row and selected toggles by colour alone: it must
            // have a hue, not be one more grey beside the text.
            let [r, g, b, _] = p.accent.to_array();
            let spread = r.max(g).max(b) - r.min(g).min(b);
            assert!(spread >= 40, "{name}: the accent is grey");
        }
    }

    #[test]
    fn the_custom_scheme_uses_the_users_colours_and_starts_as_teal() {
        let mut s = Settings {
            scheme: Scheme::Custom,
            ..Settings::default()
        };
        assert_eq!(Palette::base(&s, true), Palette::dark(), "unedited: Teal");
        let mut colours = Palette::of(Scheme::Rose, true).to_custom();
        colours.accent = Rgb { r: 1, g: 200, b: 3 };
        s.user_schemes = vec![aria_core::settings::UserScheme {
            name: "Mine".to_owned(),
            dark: Some(colours),
            light: None,
        }];
        let p = Palette::for_theme(egui::Theme::Dark, &s);
        assert_eq!(p.accent, Color32::from_rgb(1, 200, 3));
        assert_eq!(p.bg, Palette::of(Scheme::Rose, true).bg);
        assert_eq!(
            Palette::base(&s, false),
            Palette::light(),
            "light still Teal"
        );
        assert_eq!(Palette::from_custom(&colours).to_custom(), colours);
    }

    #[test]
    fn unreadable_custom_colours_are_noticed() {
        let mut colours = Palette::dark().to_custom();
        assert!(Palette::from_custom(&colours).readable());
        colours.text = colours.bg;
        assert!(!Palette::from_custom(&colours).readable());
    }

    #[test]
    fn the_scheme_setting_picks_the_palette() {
        let s = Settings {
            scheme: Scheme::Forest,
            ..Settings::default()
        };
        assert_eq!(
            Palette::for_theme(egui::Theme::Dark, &s).bg,
            Palette::of(Scheme::Forest, true).bg
        );
        assert_eq!(
            Palette::for_theme(egui::Theme::Light, &s).accent,
            Palette::of(Scheme::Forest, false).accent
        );
        assert_eq!(Palette::of(Scheme::Teal, true), Palette::dark());
    }

    #[test]
    fn accent_is_visible_against_bg() {
        for p in [Palette::dark(), Palette::light()] {
            assert!(contrast_ratio(p.accent, p.bg) >= 3.0);
        }
    }
    #[test]
    fn on_accent_is_readable() {
        for p in [Palette::dark(), Palette::light()] {
            assert!(contrast_ratio(p.on_accent(), p.accent) >= 4.5);
        }
    }
    #[test]
    fn accent_override_applies_per_mode() {
        let s = Settings {
            accent_dark: Some(Rgb {
                r: 255,
                g: 0,
                b: 128,
            }),
            ..Settings::default()
        };
        assert_eq!(
            Palette::for_theme(egui::Theme::Dark, &s).accent,
            Color32::from_rgb(255, 0, 128)
        );
        assert_eq!(
            Palette::for_theme(egui::Theme::Light, &s).accent,
            Palette::light().accent
        );
    }
    #[test]
    fn hover_moves_away_from_bg_direction() {
        let d = Palette::dark().with_accent(None);
        assert!(luminance(d.accent_hover) > luminance(d.accent));
        let l = Palette::light().with_accent(None);
        assert!(luminance(l.accent_hover) < luminance(l.accent));
    }
    #[test]
    fn visuals_follow_palette() {
        let v = visuals(&Palette::dark(), true);
        assert!(v.dark_mode);
        assert_eq!(v.panel_fill, Palette::dark().surface);
        assert_eq!(v.window_fill, Palette::dark().surface_raised);
    }
    #[test]
    fn text_follows_widget_state() {
        for (p, dark) in [(Palette::dark(), true), (Palette::light(), false)] {
            let p = p.with_accent(None);
            let v = visuals(&p, dark);
            assert!(v.override_text_color.is_none());
            assert_eq!(v.widgets.active.fg_stroke.color, p.on_accent());
            assert_eq!(v.widgets.noninteractive.fg_stroke.color, p.text);
        }
    }
}
