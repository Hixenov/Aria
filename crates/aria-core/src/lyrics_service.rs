//! Finds the lyrics of what plays (since 0.5.0), on a thread of its own: the track's own
//! lyrics first (its `.lrc` file, then its tags), then LRCLIB, only when the user allowed it.
//!
//! LRCLIB's answers are kept in `<cache>/lyrics/`, one small JSON file per track, named by the
//! SHA-256 of what was asked. "Not found" is asked again after [`NOT_FOUND_FOR`].

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use aria_lyrics::{Client, Found, Lyrics, LyricsError, Query, SyncedLine};
use crossbeam_channel::{Receiver, Sender, unbounded};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::runtime::Waker;

const THREAD_NAME: &str = "aria-lyrics";
const CACHE_DIR: &str = "lyrics";
/// How long LRCLIB's "not found" is believed, in seconds: a week.
pub const NOT_FOUND_FOR: u64 = 7 * 24 * 60 * 60;

/// The track whose lyrics are wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricsTrack {
    /// What plays: the file's path, or the Spotify URI.
    pub identity: String,
    /// The file, for a local track.
    pub path: Option<PathBuf>,
    /// What LRCLIB is asked.
    pub query: Query,
}

/// One question to the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricsRequest {
    pub track: LyricsTrack,
    /// Whether LRCLIB may be asked.
    pub online: bool,
}

/// Where lyrics came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyricsSource {
    /// The track's `.lrc` file or tags.
    Local,
    Lrclib,
}

/// What the service found for a track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LyricsState {
    Found(Lyrics, LyricsSource),
    /// LRCLIB says the track has no words.
    Instrumental,
    NotFound,
    /// No lyrics of its own, and LRCLIB may not be asked.
    NotAsked,
    /// LRCLIB could not be asked; trying again may work.
    Failed(String),
}

/// The answer for one track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricsAnswer {
    pub identity: String,
    /// Whether LRCLIB was allowed for the question this answers.
    pub online: bool,
    pub state: LyricsState,
}

/// What the service needs.
#[derive(Clone)]
pub struct LyricsDeps {
    /// LRCLIB's address ([`aria_lyrics::LRCLIB`], or a fake in tests).
    pub base: String,
    /// Aria's version, which LRCLIB is told.
    pub version: String,
    /// Where LRCLIB's answers are kept; `None` keeps nothing.
    pub cache_dir: Option<PathBuf>,
    /// Seconds since 1970, UTC.
    pub now: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl LyricsDeps {
    /// LRCLIB, this build's version and the system clock.
    pub fn system(cache_dir: Option<PathBuf>) -> LyricsDeps {
        LyricsDeps {
            base: aria_lyrics::LRCLIB.to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            cache_dir,
            now: Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs())
            }),
        }
    }
}

/// The running service. Dropping it ends the thread once it has answered what it was asking;
/// nobody waits for that (one track takes at most two questions to LRCLIB, of 10 s each).
pub struct LyricsService {
    requests: Sender<LyricsRequest>,
    answers: Receiver<LyricsAnswer>,
    _thread: Option<JoinHandle<()>>,
}

impl LyricsService {
    /// Starts the thread. `wake` is called after each answer.
    pub fn start(deps: LyricsDeps, wake: Waker) -> LyricsService {
        let (requests, inbox) = unbounded::<LyricsRequest>();
        let (outbox, answers) = unbounded();
        let thread = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || run(&deps, &inbox, &outbox, &wake));
        let thread = match thread {
            Ok(thread) => Some(thread),
            Err(error) => {
                tracing::warn!(%error, "the lyrics thread could not start");
                None
            }
        };
        LyricsService {
            requests,
            answers,
            _thread: thread,
        }
    }

    /// Asks for a track's lyrics. Questions that pile up are answered newest only.
    pub fn ask(&self, request: LyricsRequest) {
        let _ = self.requests.send(request);
    }

    /// The answers that arrived since the last call.
    pub fn answers(&self) -> Vec<LyricsAnswer> {
        self.answers.try_iter().collect()
    }
}

fn run(
    deps: &LyricsDeps,
    inbox: &Receiver<LyricsRequest>,
    outbox: &Sender<LyricsAnswer>,
    wake: &Waker,
) {
    let client = Client::new(&deps.base, &deps.version);
    while let Ok(mut request) = inbox.recv() {
        while let Ok(newer) = inbox.try_recv() {
            request = newer;
        }
        let state = find(deps, &client, &request);
        let answer = LyricsAnswer {
            identity: request.track.identity.clone(),
            online: request.online,
            state,
        };
        if outbox.send(answer).is_err() {
            return;
        }
        wake();
    }
}

/// The lyrics for `request`: local first, then the cache, then LRCLIB.
fn find(deps: &LyricsDeps, client: &Client, request: &LyricsRequest) -> LyricsState {
    let local = request
        .track
        .path
        .as_deref()
        .and_then(aria_library::read_local_lyrics)
        .and_then(|text| aria_lyrics::lrc::parse(&text));
    if let Some(lyrics) = local {
        return LyricsState::Found(lyrics, LyricsSource::Local);
    }
    if !request.online {
        return LyricsState::NotAsked;
    }
    let query = &request.track.query;
    let file = deps.cache_dir.as_deref().map(|dir| cache_file(dir, query));
    let now = (deps.now)();
    if let Some(found) = file.as_deref().and_then(|file| read_cache(file, now)) {
        return state_of(found);
    }
    match client.find(query) {
        Ok(found) => {
            if let Some(file) = &file
                && let Err(error) = write_cache(file, &found, now)
            {
                tracing::warn!(%error, "an LRCLIB answer could not be kept");
            }
            state_of(found)
        }
        Err(error) => {
            tracing::info!(%error, "LRCLIB gave no answer");
            LyricsState::Failed(match error {
                LyricsError::Network(_) => "network".to_owned(),
                LyricsError::Busy => "busy".to_owned(),
                LyricsError::Answer => "answer".to_owned(),
            })
        }
    }
}

fn state_of(found: Found) -> LyricsState {
    match found {
        Found::Lyrics(lyrics) => LyricsState::Found(lyrics, LyricsSource::Lrclib),
        Found::Instrumental => LyricsState::Instrumental,
        Found::NotFound => LyricsState::NotFound,
    }
}

/// The file LRCLIB's answer for `query` is kept in.
pub fn cache_file(cache_dir: &Path, query: &Query) -> PathBuf {
    let mut hash = Sha256::new();
    for part in [
        query.artist.trim(),
        query.title.trim(),
        query.album.as_deref().unwrap_or_default().trim(),
    ] {
        hash.update(part.to_lowercase().as_bytes());
        hash.update([0]);
    }
    hash.update(query.duration_s.unwrap_or_default().to_le_bytes());
    cache_dir
        .join(CACHE_DIR)
        .join(format!("{}.json", hex::encode(hash.finalize())))
}

/// A kept answer, as it is written.
#[derive(Serialize, Deserialize)]
struct Kept {
    /// When it was asked, in seconds since 1970.
    at: u64,
    /// "synced", "plain", "instrumental" or "none".
    kind: String,
    #[serde(default)]
    lines: Vec<(u64, String)>,
    #[serde(default)]
    text: String,
}

fn read_cache(file: &Path, now: u64) -> Option<Found> {
    let text = fs::read_to_string(file).ok()?;
    let kept: Kept = serde_json::from_str(&text).ok()?;
    match kept.kind.as_str() {
        "synced" if !kept.lines.is_empty() => Some(Found::Lyrics(Lyrics::Synced(
            kept.lines
                .into_iter()
                .map(|(at_ms, text)| SyncedLine { at_ms, text })
                .collect(),
        ))),
        "plain" if !kept.text.trim().is_empty() => Some(Found::Lyrics(Lyrics::Plain(kept.text))),
        "instrumental" => Some(Found::Instrumental),
        "none" if now.saturating_sub(kept.at) < NOT_FOUND_FOR && kept.at <= now => {
            Some(Found::NotFound)
        }
        _ => None,
    }
}

fn write_cache(file: &Path, found: &Found, now: u64) -> std::io::Result<()> {
    let mut kept = Kept {
        at: now,
        kind: String::new(),
        lines: Vec::new(),
        text: String::new(),
    };
    match found {
        Found::Lyrics(Lyrics::Synced(lines)) => {
            "synced".clone_into(&mut kept.kind);
            kept.lines = lines
                .iter()
                .map(|line| (line.at_ms, line.text.clone()))
                .collect();
        }
        Found::Lyrics(Lyrics::Plain(text)) => {
            "plain".clone_into(&mut kept.kind);
            text.clone_into(&mut kept.text);
        }
        Found::Instrumental => "instrumental".clone_into(&mut kept.kind),
        Found::NotFound => "none".clone_into(&mut kept.kind),
    }
    let json = serde_json::to_string(&kept).map_err(std::io::Error::other)?;
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = file.with_extension("json.partial");
    fs::write(&partial, json)?;
    fs::rename(&partial, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aria_spotify::fake::{FakeSpotify, Reply};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    const SYNCED: &str =
        r#"{"duration":200.0,"instrumental":false,"syncedLyrics":"[00:01.00]Online words"}"#;

    fn track(path: Option<PathBuf>) -> LyricsTrack {
        LyricsTrack {
            identity: "track".to_owned(),
            path,
            query: Query {
                title: "Song".to_owned(),
                artist: "Band".to_owned(),
                album: Some("Album".to_owned()),
                duration_s: Some(200),
            },
        }
    }

    fn deps(fake: &FakeSpotify, cache: &Path, clock: &Arc<AtomicU64>) -> LyricsDeps {
        let clock = Arc::clone(clock);
        LyricsDeps {
            base: fake.base(),
            version: "0.5.0".to_owned(),
            cache_dir: Some(cache.to_path_buf()),
            now: Arc::new(move || clock.load(Ordering::SeqCst)),
        }
    }

    fn ask(deps: &LyricsDeps, request: &LyricsRequest) -> LyricsState {
        find(deps, &Client::new(&deps.base, &deps.version), request)
    }

    fn online(words: &str) -> LyricsState {
        LyricsState::Found(
            Lyrics::Synced(vec![SyncedLine {
                at_ms: 1_000,
                text: words.to_owned(),
            }]),
            LyricsSource::Lrclib,
        )
    }

    #[test]
    fn local_lyrics_win_and_nothing_is_asked() {
        let fake = FakeSpotify::start();
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("song.mp3");
        fs::write(&song, b"not audio").unwrap();
        fs::write(song.with_extension("lrc"), "Local words").unwrap();
        let clock = Arc::new(AtomicU64::new(1_000));
        let state = ask(
            &deps(&fake, dir.path(), &clock),
            &LyricsRequest {
                track: track(Some(song)),
                online: true,
            },
        );
        assert_eq!(
            state,
            LyricsState::Found(Lyrics::Plain("Local words".to_owned()), LyricsSource::Local)
        );
        assert!(fake.requests().is_empty());
    }

    #[test]
    fn without_permission_lrclib_is_never_asked() {
        let fake = FakeSpotify::start();
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicU64::new(1_000));
        let request = LyricsRequest {
            track: track(None),
            online: false,
        };
        assert_eq!(
            ask(&deps(&fake, dir.path(), &clock), &request),
            LyricsState::NotAsked
        );
        assert!(fake.requests().is_empty());
    }

    #[test]
    fn an_lrclib_answer_is_kept_and_reused() {
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/get", Reply::json(200, SYNCED));
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicU64::new(1_000));
        let deps = deps(&fake, dir.path(), &clock);
        let request = LyricsRequest {
            track: track(None),
            online: true,
        };
        assert_eq!(ask(&deps, &request), online("Online words"));
        assert_eq!(ask(&deps, &request), online("Online words"));
        assert_eq!(fake.requests().len(), 1, "the second came from the cache");
        assert!(cache_file(dir.path(), &request.track.query).is_file());
    }

    #[test]
    fn not_found_is_believed_for_a_week() {
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/get", Reply::json(404, "{}"));
        fake.reply("GET", "/api/search", Reply::json(200, "[]"));
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicU64::new(1_000));
        let deps = deps(&fake, dir.path(), &clock);
        let request = LyricsRequest {
            track: track(None),
            online: true,
        };
        assert_eq!(ask(&deps, &request), LyricsState::NotFound);
        clock.store(1_000 + NOT_FOUND_FOR - 1, Ordering::SeqCst);
        assert_eq!(ask(&deps, &request), LyricsState::NotFound);
        assert_eq!(fake.requests().len(), 2, "asked once: get, then search");
        // The fake repeats its last reply; start it over with the lyrics there now.
        fake.clear();
        fake.reply("GET", "/api/get", Reply::json(200, SYNCED));
        clock.store(1_000 + NOT_FOUND_FOR, Ordering::SeqCst);
        assert_eq!(ask(&deps, &request), online("Online words"));
    }

    #[test]
    fn a_failure_is_told_and_not_kept() {
        let fake = FakeSpotify::start();
        fake.set_offline(true);
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicU64::new(1_000));
        let deps = deps(&fake, dir.path(), &clock);
        let request = LyricsRequest {
            track: track(None),
            online: true,
        };
        assert_eq!(
            ask(&deps, &request),
            LyricsState::Failed("network".to_owned())
        );
        assert!(!cache_file(dir.path(), &request.track.query).exists());
    }

    #[test]
    fn a_broken_cache_file_is_asked_again() {
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/get", Reply::json(200, SYNCED));
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicU64::new(1_000));
        let deps = deps(&fake, dir.path(), &clock);
        let request = LyricsRequest {
            track: track(None),
            online: true,
        };
        let file = cache_file(dir.path(), &request.track.query);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{broken").unwrap();
        assert_eq!(ask(&deps, &request), online("Online words"));
    }

    #[test]
    fn the_cache_key_ignores_case_and_spaces() {
        let dir = Path::new("cache");
        let mut a = track(None).query;
        let b = a.clone();
        a.title = " SONG ".to_owned();
        assert_eq!(cache_file(dir, &a), cache_file(dir, &b));
        a.duration_s = Some(201);
        assert_ne!(cache_file(dir, &a), cache_file(dir, &b));
    }

    #[test]
    fn the_thread_answers_the_newest_question() {
        let fake = FakeSpotify::start();
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicU64::new(1_000));
        let woken = Arc::new(AtomicU64::new(0));
        let seen = Arc::clone(&woken);
        let service = LyricsService::start(
            deps(&fake, dir.path(), &clock),
            Arc::new(move || {
                seen.fetch_add(1, Ordering::SeqCst);
            }),
        );
        service.ask(LyricsRequest {
            track: track(None),
            online: false,
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut answers = Vec::new();
        while answers.is_empty() && std::time::Instant::now() < deadline {
            answers = service.answers();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            answers,
            vec![LyricsAnswer {
                identity: "track".to_owned(),
                online: false,
                state: LyricsState::NotAsked
            }]
        );
        assert!(woken.load(Ordering::SeqCst) >= 1);
    }
}
