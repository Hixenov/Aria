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
        let text = String::from_utf8(bytes)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned());
        (!text.trim().is_empty()).then_some(text)
    })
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
