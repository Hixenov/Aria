//! Reading a track's own lyrics: its `.lrc` file, then its tags.

use std::fs;
use std::path::{Path, PathBuf};

use aria_library::read_local_lyrics;
use lofty::config::WriteOptions;
use lofty::tag::{ItemKey, Tag, TagExt, TagType};

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => panic!("test setup failed: {e:?}"),
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../aria-audio/tests/fixtures")
        .join(name)
}

/// A copy of fixture `name` in `dir`, with `lyrics` in a tag of `tag_type` when given.
fn copy(dir: &Path, name: &str, lyrics: Option<(TagType, &str)>) -> PathBuf {
    let copy = dir.join(name);
    ok(fs::copy(fixture(name), &copy));
    if let Some((tag_type, lyrics)) = lyrics {
        let mut tag = Tag::new(tag_type);
        // ID3v2 takes lyrics only as unsynced (`USLT`).
        let key = if tag_type == TagType::Id3v2 {
            ItemKey::UnsyncLyrics
        } else {
            ItemKey::Lyrics
        };
        assert!(tag.insert_text(key, lyrics.to_owned()));
        ok(tag.save_to_path(&copy, WriteOptions::default()));
    }
    copy
}

#[test]
fn lyrics_are_read_from_id3_and_vorbis_tags() {
    let dir = tempfile::tempdir().unwrap();
    for (name, tag_type) in [
        ("tone.mp3", TagType::Id3v2),
        ("tone.flac", TagType::VorbisComments),
    ] {
        let path = copy(dir.path(), name, Some((tag_type, "[00:01.00]Sung words")));
        assert_eq!(
            read_local_lyrics(&path).as_deref(),
            Some("[00:01.00]Sung words"),
            "{name}"
        );
    }
}

#[test]
fn a_lrc_file_beside_the_track_wins_over_its_tags() {
    let dir = tempfile::tempdir().unwrap();
    let path = copy(
        dir.path(),
        "tone.flac",
        Some((TagType::VorbisComments, "From the tag")),
    );
    fs::write(path.with_extension("lrc"), "[00:02.00]From the file").unwrap();
    assert_eq!(
        read_local_lyrics(&path).as_deref(),
        Some("[00:02.00]From the file")
    );
}

#[test]
fn an_upper_case_lrc_file_is_found_too() {
    let dir = tempfile::tempdir().unwrap();
    let path = copy(dir.path(), "tone.mp3", None);
    fs::write(path.with_extension("LRC"), "Words").unwrap();
    assert_eq!(read_local_lyrics(&path).as_deref(), Some("Words"));
}

#[test]
fn an_empty_lrc_file_falls_back_to_the_tags() {
    let dir = tempfile::tempdir().unwrap();
    let path = copy(dir.path(), "tone.mp3", Some((TagType::Id3v2, "Tag words")));
    fs::write(path.with_extension("lrc"), " \n").unwrap();
    assert_eq!(read_local_lyrics(&path).as_deref(), Some("Tag words"));
}

#[test]
fn a_track_without_lyrics_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = copy(dir.path(), "tone.mp3", None);
    assert_eq!(read_local_lyrics(&path), None);
    assert_eq!(read_local_lyrics(&dir.path().join("missing.mp3")), None);
}
