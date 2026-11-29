//! A track's own lyrics (since 0.5.0): a `.lrc` file beside it, or the lyrics in its tags.
//! Read when the lyrics are shown, from the files themselves; nothing is stored.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;

/// The most a `.lrc` file may weigh to be read.
const LRC_CAP: u64 = 1024 * 1024;

/// The lyrics text of the track at `path`: its `.lrc` file (`Song.lrc` for `Song.flac`, in
/// either case) first, then the lyrics in its tags. `None` when it has neither.
pub fn read_local_lyrics(path: &Path) -> Option<String> {
    sidecar(path).or_else(|| tagged(path))
}

/// The `.lrc` files that may sit beside `path`.
pub fn sidecar_paths(path: &Path) -> [PathBuf; 2] {
    [path.with_extension("lrc"), path.with_extension("LRC")]
}

fn sidecar(path: &Path) -> Option<String> {
    sidecar_paths(path).into_iter().find_map(|lrc| {
        let size = std::fs::metadata(&lrc).ok()?.len();
        if size > LRC_CAP || lrc == path {
            return None;
        }
        let bytes = std::fs::read(&lrc).ok()?;
        let text = decode_text(&bytes);
        (!text.trim().is_empty()).then_some(text)
    })
}

/// Text from a file in whatever encoding lyrics files come in: UTF-8 (with or without a BOM),
/// UTF-16 with a BOM, or else an old 8-bit code page. Of those, Windows-1251 (Cyrillic) is
/// taken when most letters are high bytes, as in Russian text, and Windows-1252 (Western)
/// otherwise.
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    let utf16 = |rest: &[u8], little: bool| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                if little {
                    u16::from_le_bytes(*pair)
                } else {
                    u16::from_be_bytes(*pair)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    let high = bytes.iter().filter(|byte| **byte >= 0xC0).count();
    let letters = high
        + bytes
            .iter()
            .filter(|byte| byte.is_ascii_alphabetic())
            .count();
    let cyrillic = letters > 0 && high * 10 >= letters * 3;
    bytes
        .iter()
        .map(|&byte| match byte {
            0x00..=0x7F => char::from(byte),
            _ if cyrillic => cp1251(byte),
            _ => cp1252(byte),
        })
        .collect()
}

/// One byte above 0x7F of Windows-1251.
fn cp1251(byte: u8) -> char {
    const LOW: [u16; 64] = [
        0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021, 0x20AC, 0x2030, 0x0409,
        0x2039, 0x040A, 0x040C, 0x040B, 0x040F, 0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022,
        0x2013, 0x2014, 0xFFFD, 0x2122, 0x0459, 0x203A, 0x045A, 0x045C, 0x045B, 0x045F, 0x00A0,
        0x040E, 0x045E, 0x0408, 0x00A4, 0x0490, 0x00A6, 0x00A7, 0x0401, 0x00A9, 0x0404, 0x00AB,
        0x00AC, 0x00AD, 0x00AE, 0x0407, 0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6,
        0x00B7, 0x0451, 0x2116, 0x0454, 0x00BB, 0x0458, 0x0405, 0x0455, 0x0457,
    ];
    let code = match byte {
        0x80..=0xBF => LOW[usize::from(byte - 0x80)],
        // А..я
        _ => 0x0410 + u16::from(byte - 0xC0),
    };
    char::from_u32(u32::from(code)).unwrap_or('\u{FFFD}')
}

/// One byte above 0x7F of Windows-1252.
fn cp1252(byte: u8) -> char {
    const LOW: [u16; 32] = [
        0x20AC, 0xFFFD, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
        0x2039, 0x0152, 0xFFFD, 0x017D, 0xFFFD, 0xFFFD, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022,
        0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0xFFFD, 0x017E, 0x0178,
    ];
    let code = match byte {
        0x80..=0x9F => LOW[usize::from(byte - 0x80)],
        _ => u16::from(byte),
    };
    char::from_u32(u32::from(code)).unwrap_or('\u{FFFD}')
}

fn tagged(path: &Path) -> Option<String> {
    let options = ParseOptions::new()
        .read_properties(false)
        .read_cover_art(false);
    let read = catch_unwind(AssertUnwindSafe(|| {
        Probe::open(path).ok()?.options(options).read().ok()
    }));
    let file = read.ok()??;
    file.tags().iter().find_map(|tag| {
        // ID3v2 keeps lyrics only as unsynced (`USLT`); others may have both.
        let lyrics = tag
            .get_string(ItemKey::Lyrics)
            .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))?;
        (!lyrics.trim().is_empty()).then(|| lyrics.to_owned())
    })
}
