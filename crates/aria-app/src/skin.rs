//! Colours from a classic Winamp skin (since 0.5.9): a `.wsz` file is a zip holding, among the
//! pictures, `pledit.txt` (the playlist's text and background colours) and `viscolor.txt` (the
//! visualizer's). Aria reads only those two and makes a colour scheme of the user's own from
//! them; no picture of the skin is used. Nothing here writes or runs anything from the file.

use std::fmt;
use std::io::Read;
use std::path::Path;

use aria_core::settings::{CustomColours, Rgb, UserScheme};
use eframe::egui::Color32;

use crate::ui::theme::palette::{contrast_ratio, mix};

/// The largest skin file read, and the most read out of one entry.
const FILE_MAX: u64 = 16 * 1024 * 1024;
const ENTRY_MAX: u64 = 256 * 1024;

/// Why a skin gave no colours.
#[derive(Debug, PartialEq, Eq)]
pub enum SkinError {
    /// The file could not be read, or is too large.
    Unreadable,
    /// It is not a zip Aria can read.
    NotAZip,
    /// It holds no `pledit.txt` with the playlist's colours.
    NoColours,
}

impl fmt::Display for SkinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SkinError::Unreadable => "the skin could not be read",
            SkinError::NotAZip => "the skin is not a zip Aria can read",
            SkinError::NoColours => "the skin has no playlist colours",
        })
    }
}

impl std::error::Error for SkinError {}

/// The colours a skin gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinColours {
    /// The playlist's text, the current track's, its background and the selection's.
    pub normal: Rgb,
    pub current: Rgb,
    pub normal_bg: Rgb,
    pub selected_bg: Rgb,
    /// The visualizer's colours, as many as could be read.
    pub vis: Vec<Rgb>,
}

/// The colours of the skin at `path`.
pub fn read(path: &Path) -> Result<SkinColours, SkinError> {
    let file = std::fs::File::open(path).map_err(|_| SkinError::Unreadable)?;
    let mut bytes = Vec::new();
    file.take(FILE_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| SkinError::Unreadable)?;
    if bytes.len() as u64 > FILE_MAX {
        return Err(SkinError::Unreadable);
    }
    read_bytes(&bytes)
}

/// The colours of a skin's bytes.
pub fn read_bytes(bytes: &[u8]) -> Result<SkinColours, SkinError> {
    let entries = entries(bytes)?;
    let find = |name: &str| {
        entries
            .iter()
            .find(|entry| file_name(&entry.name).eq_ignore_ascii_case(name))
    };
    let pledit = find("pledit.txt")
        .and_then(|entry| entry.text(bytes))
        .ok_or(SkinError::NoColours)?;
    let vis = find("viscolor.txt")
        .and_then(|entry| entry.text(bytes))
        .map(|text| parse_viscolor(&text))
        .unwrap_or_default();
    parse_pledit(&pledit, vis).ok_or(SkinError::NoColours)
}

/// The last part of a path inside the zip.
fn file_name(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// The playlist's colours from `pledit.txt`; `None` without a text and a background colour.
fn parse_pledit(text: &str, vis: Vec<Rgb>) -> Option<SkinColours> {
    let mut found: [Option<Rgb>; 4] = [None; 4];
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let slot = match key.trim().to_ascii_lowercase().as_str() {
            "normal" => 0,
            "current" => 1,
            "normalbg" => 2,
            "selectedbg" => 3,
            _ => continue,
        };
        let value = value.trim();
        let hex: String = value
            .trim_start_matches('#')
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        if let Ok(rgb) = hex.parse::<Rgb>() {
            found[slot] = Some(rgb);
        }
    }
    let [normal, current, normal_bg, selected_bg] = found;
    let (normal, normal_bg) = (normal?, normal_bg?);
    Some(SkinColours {
        normal,
        current: current.unwrap_or(normal),
        normal_bg,
        selected_bg: selected_bg.unwrap_or(normal_bg),
        vis,
    })
}

/// The visualizer's colours from `viscolor.txt`: each line starts with "r,g,b".
fn parse_viscolor(text: &str) -> Vec<Rgb> {
    text.lines()
        .filter_map(|line| {
            let mut numbers = line
                .split(|c: char| !c.is_ascii_digit())
                .filter(|part| !part.is_empty())
                .map(str::parse::<u8>);
            let (r, g, b) = (numbers.next()?, numbers.next()?, numbers.next()?);
            Some(Rgb {
                r: r.ok()?,
                g: g.ok()?,
                b: b.ok()?,
            })
        })
        .take(24)
        .collect()
}

/// A scheme of the user's own from a skin's colours, `name` it. The same colours serve both
/// themes. The text is made readable on the background whatever the skin chose; the accent is the
/// most colourful of the skin's colours that stands out from the background.
pub fn scheme(skin: &SkinColours, name: String) -> UserScheme {
    let colour = |c: Rgb| Color32::from_rgb(c.r, c.g, c.b);
    let mut bg = colour(skin.normal_bg);
    let (current, normal) = (colour(skin.current), colour(skin.normal));
    let candidates: Vec<Color32> = [skin.selected_bg, skin.normal, skin.current]
        .into_iter()
        .chain(skin.vis.iter().copied())
        .map(colour)
        .collect();
    let mut colours = build(bg, current, normal, &candidates);
    // A background in the middle reads badly with any text: it moves away from the text, a
    // little at a time, until everything reads well.
    for _ in 0..40 {
        if crate::ui::theme::Palette::from_custom(&colours).readable() {
            break;
        }
        bg = mix(bg, opposite(extreme(bg)), 0.1);
        colours = build(bg, current, normal, &candidates);
    }
    UserScheme {
        name,
        dark: Some(colours),
        light: Some(colours),
    }
}

/// White or black, whichever reads better on `bg`.
fn extreme(bg: Color32) -> Color32 {
    if contrast_ratio(Color32::WHITE, bg) >= contrast_ratio(Color32::BLACK, bg) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

fn opposite(c: Color32) -> Color32 {
    if c == Color32::WHITE {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// Every colour of the scheme on `bg`, from the skin's two text colours and its other colours.
fn build(bg: Color32, current: Color32, normal: Color32, candidates: &[Color32]) -> CustomColours {
    let (mut text, mut muted) = if contrast_ratio(current, bg) >= contrast_ratio(normal, bg) {
        (current, normal)
    } else {
        (normal, current)
    };
    // The text reads on the background and on the panels, which lean toward the text.
    if contrast_ratio(text, bg) < 4.5 || contrast_ratio(text, mix(bg, text, 0.06)) < 4.5 {
        text = extreme(bg);
    }
    if contrast_ratio(muted, bg) < 3.0 || muted == text {
        let mut toward_bg = 0.3;
        muted = mix(text, bg, toward_bg);
        while contrast_ratio(muted, bg) < 3.0 && toward_bg > 0.0 {
            toward_bg -= 0.05;
            muted = mix(text, bg, toward_bg.max(0.0));
        }
    }
    let accent = candidates
        .iter()
        .copied()
        .filter(|c| contrast_ratio(*c, bg) >= 3.0)
        .max_by(|a, b| saturation(*a).total_cmp(&saturation(*b)))
        .unwrap_or(muted);
    let dark = contrast_ratio(Color32::WHITE, bg) >= contrast_ratio(Color32::BLACK, bg);
    let danger = if dark {
        Color32::from_rgb(255, 110, 110)
    } else {
        Color32::from_rgb(190, 30, 40)
    };
    let rgb = |c: Color32| Rgb {
        r: c.r(),
        g: c.g(),
        b: c.b(),
    };
    CustomColours {
        bg: rgb(bg),
        surface: rgb(mix(bg, text, 0.06)),
        raised: rgb(mix(bg, text, 0.12)),
        border: rgb(mix(bg, text, 0.22)),
        text: rgb(text),
        muted: rgb(muted),
        accent: rgb(accent),
        danger: rgb(danger),
    }
}

/// How colourful a colour is, 0 (grey) to 1.
fn saturation(c: Color32) -> f32 {
    let max = c.r().max(c.g()).max(c.b());
    let min = c.r().min(c.g()).min(c.b());
    if max == 0 {
        0.0
    } else {
        f32::from(max - min) / f32::from(max)
    }
}

/// One file in a zip, from its central directory.
struct Entry {
    name: String,
    method: u16,
    compressed: u64,
    size: u64,
    /// Where its local header starts.
    local: usize,
}

impl Entry {
    /// Its contents as text, if it is stored or deflated, not too large, and reads whole.
    fn text(&self, bytes: &[u8]) -> Option<String> {
        if self.size > ENTRY_MAX {
            return None;
        }
        let header = bytes.get(self.local..self.local.checked_add(30)?)?;
        if u32_at(header, 0)? != 0x0403_4b50 {
            return None;
        }
        let skip = 30 + usize::from(u16_at(header, 26)?) + usize::from(u16_at(header, 28)?);
        let start = self.local.checked_add(skip)?;
        let end = start.checked_add(usize::try_from(self.compressed).ok()?)?;
        let data = bytes.get(start..end)?;
        let mut out = Vec::new();
        match self.method {
            // The directory's size may lie: the stored body itself is held to the limit.
            0 if data.len() as u64 <= ENTRY_MAX => out.extend_from_slice(data),
            8 => {
                flate2::read::DeflateDecoder::new(data)
                    .take(ENTRY_MAX)
                    .read_to_end(&mut out)
                    .ok()?;
            }
            _ => return None,
        }
        // Skins come from Windows: text that is not UTF-8 is read as Latin-1, which keeps the
        // ASCII the colours are written in.
        Some(match String::from_utf8(out) {
            Ok(text) => text,
            Err(error) => error.into_bytes().iter().map(|b| char::from(*b)).collect(),
        })
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let b = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The files a zip lists in its central directory.
fn entries(bytes: &[u8]) -> Result<Vec<Entry>, SkinError> {
    // The end record is in the last 22 bytes, or before a comment of up to 64 KiB.
    let earliest = bytes.len().saturating_sub(22 + 0xFFFF);
    let end = (earliest..=bytes.len().saturating_sub(22))
        .rev()
        .find(|at| u32_at(bytes, *at) == Some(0x0605_4b50))
        .ok_or(SkinError::NotAZip)?;
    let count = u16_at(bytes, end + 10).ok_or(SkinError::NotAZip)?;
    let mut at = usize::try_from(u32_at(bytes, end + 16).ok_or(SkinError::NotAZip)?)
        .map_err(|_| SkinError::NotAZip)?;
    let mut entries = Vec::new();
    for _ in 0..count {
        let entry = (|| {
            if u32_at(bytes, at)? != 0x0201_4b50 {
                return None;
            }
            let method = u16_at(bytes, at + 10)?;
            let compressed = u64::from(u32_at(bytes, at + 20)?);
            let size = u64::from(u32_at(bytes, at + 24)?);
            let name_len = usize::from(u16_at(bytes, at + 28)?);
            let extra = usize::from(u16_at(bytes, at + 30)?);
            let comment = usize::from(u16_at(bytes, at + 32)?);
            let local = usize::try_from(u32_at(bytes, at + 42)?).ok()?;
            let name_at = at.checked_add(46)?;
            let name = bytes.get(name_at..name_at.checked_add(name_len)?)?;
            let entry = Entry {
                name: String::from_utf8_lossy(name).into_owned(),
                method,
                compressed,
                size,
                local,
            };
            at = name_at
                .checked_add(name_len)?
                .checked_add(extra)?
                .checked_add(comment)?;
            Some(entry)
        })()
        .ok_or(SkinError::NotAZip)?;
        entries.push(entry);
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::ui::theme::Palette;

    /// A zip of `files`, each stored or deflated.
    fn zip(files: &[(&str, &str, bool)]) -> Vec<u8> {
        let (mut out, mut central) = (Vec::new(), Vec::new());
        for (name, text, deflate) in files {
            let data = if *deflate {
                let mut encoder =
                    flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(text.as_bytes()).unwrap();
                encoder.finish().unwrap()
            } else {
                text.as_bytes().to_vec()
            };
            let method: u16 = if *deflate { 8 } else { 0 };
            let local = out.len() as u32;
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend([20, 0, 0, 0]);
            out.extend(method.to_le_bytes());
            out.extend([0; 8]); // time, date, crc
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((text.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend([0, 0]);
            out.extend(name.as_bytes());
            out.extend(&data);
            central.extend(0x0201_4b50u32.to_le_bytes());
            central.extend([20, 0, 20, 0, 0, 0]);
            central.extend(method.to_le_bytes());
            central.extend([0; 8]);
            central.extend((data.len() as u32).to_le_bytes());
            central.extend((text.len() as u32).to_le_bytes());
            central.extend((name.len() as u16).to_le_bytes());
            central.extend([0; 12]);
            central.extend(local.to_le_bytes());
            central.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        let size = central.len() as u32;
        out.extend(central);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    const PLEDIT: &str = "[Text]\r\nNormal=#00FF00\r\nCurrent=#FFFFFF\r\nNormalBG=#000000\r\n\
        SelectedBG=#0000C6\r\nFont=Arial\r\n";

    fn rgb(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    #[test]
    fn a_skin_gives_its_playlist_and_visualizer_colours() {
        let bytes = zip(&[
            ("main.bmp", "not read", false),
            ("Skin/PLEDIT.TXT", PLEDIT, true),
            (
                "Skin/viscolor.txt",
                "0,0,0, // background\n24,33,41\nbad\n255,64,0,// x\n",
                false,
            ),
        ]);
        let skin = read_bytes(&bytes).unwrap();
        assert_eq!(skin.normal, rgb(0, 255, 0));
        assert_eq!(skin.current, rgb(255, 255, 255));
        assert_eq!(skin.normal_bg, rgb(0, 0, 0));
        assert_eq!(skin.selected_bg, rgb(0, 0, 198));
        assert_eq!(skin.vis, [rgb(0, 0, 0), rgb(24, 33, 41), rgb(255, 64, 0)]);
    }

    #[test]
    fn what_is_not_a_skin_says_why() {
        assert_eq!(read_bytes(b"hello"), Err(SkinError::NotAZip));
        let bytes = zip(&[("main.bmp", "x", false)]);
        assert_eq!(read_bytes(&bytes), Err(SkinError::NoColours));
        let bytes = zip(&[("pledit.txt", "[Text]\nFont=Arial\n", false)]);
        assert_eq!(read_bytes(&bytes), Err(SkinError::NoColours));
        let mut broken = zip(&[("pledit.txt", PLEDIT, true)]);
        let half = broken.len() / 2;
        broken.drain(..half);
        assert!(read_bytes(&broken).is_err());
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            read(&dir.path().join("none.wsz")),
            Err(SkinError::Unreadable)
        );
    }

    #[test]
    fn colours_are_read_loosely() {
        let skin = parse_pledit(
            "normal = 00ff00 ; green\nnormalbg=#102030\ncurrent=#zzzzzz\n",
            Vec::new(),
        )
        .unwrap();
        assert_eq!(skin.normal, rgb(0, 255, 0));
        assert_eq!(skin.normal_bg, rgb(16, 32, 48));
        assert_eq!(skin.current, skin.normal, "a bad colour falls back");
    }

    #[test]
    fn the_scheme_reads_well_and_takes_a_colourful_accent() {
        let skin = read_bytes(&zip(&[("pledit.txt", PLEDIT, false)])).unwrap();
        let mine = scheme(&skin, "Base".to_owned());
        assert_eq!(mine.name, "Base");
        let colours = mine.dark.unwrap();
        assert_eq!(mine.light, Some(colours), "the same in both themes");
        assert_eq!(colours.bg, rgb(0, 0, 0));
        assert_eq!(colours.text, rgb(255, 255, 255));
        assert_eq!(colours.accent, rgb(0, 255, 0), "green, not the dark blue");
        assert!(Palette::from_custom(&colours).readable());
    }

    #[test]
    fn broken_skins_never_panic() {
        let sample = zip(&[
            ("Skin/pledit.txt", PLEDIT, true),
            (
                "viscolor.txt",
                "0,0,0
24,33,41
",
                false,
            ),
        ]);
        let mut seed: u64 = 0x5eed_0006;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..4_000 {
            let mut bytes = sample.clone();
            for _ in 0..=next() % 6 {
                let len = bytes.len().max(1) as u64;
                let at = (next() % len) as usize;
                match next() % 4 {
                    0 => bytes.truncate(at),
                    1 if at < bytes.len() => bytes[at] = next() as u8,
                    2 => bytes
                        .splice(at.min(bytes.len())..at.min(bytes.len()), [0xff; 4])
                        .for_each(drop),
                    _ => bytes
                        .splice(at.min(bytes.len())..at.min(bytes.len()), [0; 4])
                        .for_each(drop),
                }
            }
            if let Ok(skin) = read_bytes(&bytes) {
                let _ = scheme(&skin, String::new());
            }
        }
    }

    #[test]
    fn every_grey_skin_reads_well() {
        for bg in (0..=255).step_by(5) {
            for text in [0x76, 0x80, bg as u8, 255 - bg as u8] {
                let skin = SkinColours {
                    normal: rgb(text, text, text),
                    current: rgb(text, text, text),
                    normal_bg: rgb(bg as u8, bg as u8, bg as u8),
                    selected_bg: rgb(bg as u8, bg as u8, bg as u8),
                    vis: Vec::new(),
                };
                let colours = scheme(&skin, String::new()).dark.unwrap();
                assert!(
                    Palette::from_custom(&colours).readable(),
                    "bg {bg}, text {text}: {colours:?}"
                );
            }
        }
    }

    #[test]
    fn a_stored_entry_larger_than_its_limit_is_not_read() {
        let big = format!(
            "[Text]\nNormal=#00FF00\nNormalBG=#000000\n{}",
            " ".repeat(300_000)
        );
        let mut bytes = zip(&[("pledit.txt", &big, false)]);
        // The central directory says it is empty; the stored body is larger than the limit.
        let central = bytes
            .windows(4)
            .position(|w| w == 0x0201_4b50u32.to_le_bytes())
            .unwrap();
        bytes[central + 24..central + 28].fill(0);
        assert_eq!(read_bytes(&bytes), Err(SkinError::NoColours));
    }

    #[test]
    fn a_skin_with_unreadable_text_is_made_readable() {
        let skin = SkinColours {
            normal: rgb(40, 40, 40),
            current: rgb(50, 50, 50),
            normal_bg: rgb(30, 30, 30),
            selected_bg: rgb(35, 35, 35),
            vis: Vec::new(),
        };
        let colours = scheme(&skin, "Murk".to_owned()).dark.unwrap();
        assert_eq!(colours.text, rgb(255, 255, 255));
        assert!(Palette::from_custom(&colours).readable());
    }
}
