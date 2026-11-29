//! Lyrics for Aria (since 0.5.0): the LRC reader and the LRCLIB client.
//!
//! [`lrc::parse`] turns lyrics text, from a `.lrc` file, a tag or LRCLIB, into [`Lyrics`].
//! [`Client::find`] asks LRCLIB (<https://lrclib.net>), a free public lyrics database, for a
//! track by its title, artist, album and length. Nothing else is sent.

pub mod lrc;

use std::time::Duration;

use serde_json::Value;
use ureq::http::StatusCode;
use ureq::tls::{RootCerts, TlsConfig};

/// LRCLIB's address.
pub const LRCLIB: &str = "https://lrclib.net";
/// How long one question may take.
const TIMEOUT: Duration = Duration::from_secs(10);
/// The most an answer may weigh.
const ANSWER_CAP: u64 = 2 * 1024 * 1024;
/// How far LRCLIB's length of a track may be from ours, in seconds, for its lyrics to fit.
const LENGTH_SLACK_S: f64 = 3.0;

/// One line of synced lyrics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncedLine {
    /// When the line starts, from the start of the track.
    pub at_ms: u64,
    /// The line; empty for a pause.
    pub text: String,
}

/// A track's lyrics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lyrics {
    /// Lines with the time each starts, in order.
    Synced(Vec<SyncedLine>),
    /// Text without times.
    Plain(String),
}

/// What LRCLIB knows of a track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Lyrics(Lyrics),
    /// The track has no words.
    Instrumental,
    NotFound,
}

/// The track to look up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    /// The track's length, in whole seconds.
    pub duration_s: Option<u64>,
}

/// Why LRCLIB gave no answer.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LyricsError {
    #[error("couldn't reach LRCLIB: {0}")]
    Network(String),
    #[error("LRCLIB is busy")]
    Busy,
    #[error("LRCLIB's answer didn't make sense")]
    Answer,
}

/// Asks LRCLIB.
pub struct Client {
    agent: ureq::Agent,
    base: String,
}

impl Client {
    /// A client for LRCLIB at `base` ([`LRCLIB`], or a fake in tests), which says it is Aria
    /// `version`, as LRCLIB asks of the apps that use it.
    pub fn new(base: &str, version: &str) -> Client {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .user_agent(format!("Aria/{version} (https://github.com/Hixenov/Aria)"))
            .timeout_global(Some(TIMEOUT))
            .https_only(base.starts_with("https://"))
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        Client {
            agent: config.into(),
            base: base.trim_end_matches('/').to_owned(),
        }
    }

    /// The lyrics of `query`'s track. With its album and length known, LRCLIB is asked for
    /// that exact track first; otherwise, or if it has none, its search is, and the best
    /// match whose length fits is taken, synced lyrics first.
    pub fn find(&self, query: &Query) -> Result<Found, LyricsError> {
        if query.title.trim().is_empty() || query.artist.trim().is_empty() {
            return Ok(Found::NotFound);
        }
        if let (Some(album), Some(duration)) = (&query.album, query.duration_s)
            && !album.trim().is_empty()
        {
            let found = self.exact(query, album, duration)?;
            if found != Found::NotFound {
                return Ok(found);
            }
        }
        self.search(query)
    }

    fn exact(&self, query: &Query, album: &str, duration_s: u64) -> Result<Found, LyricsError> {
        let duration = duration_s.to_string();
        let answer = self.ask(
            "/api/get",
            &[
                ("track_name", query.title.trim()),
                ("artist_name", query.artist.trim()),
                ("album_name", album.trim()),
                ("duration", &duration),
            ],
        )?;
        let Some(answer) = answer else {
            return Ok(Found::NotFound);
        };
        record(&answer).ok_or(LyricsError::Answer)
    }

    fn search(&self, query: &Query) -> Result<Found, LyricsError> {
        let answer = self.ask(
            "/api/search",
            &[
                ("track_name", query.title.trim()),
                ("artist_name", query.artist.trim()),
            ],
        )?;
        let Some(answer) = answer else {
            return Ok(Found::NotFound);
        };
        let records = answer.as_array().ok_or(LyricsError::Answer)?;
        Ok(best(records, query.duration_s))
    }

    /// GETs `path` with `params`. `None` when LRCLIB has no such track (404).
    fn ask(&self, path: &str, params: &[(&str, &str)]) -> Result<Option<Value>, LyricsError> {
        let mut request = self.agent.get(format!("{}{path}", self.base));
        for (key, value) in params {
            request = request.query(*key, *value);
        }
        let mut response = request
            .call()
            .map_err(|error| LyricsError::Network(error.to_string()))?;
        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
            return Err(LyricsError::Busy);
        }
        if !status.is_success() {
            return Err(LyricsError::Answer);
        }
        let text = response
            .body_mut()
            .with_config()
            .limit(ANSWER_CAP)
            .read_to_string()
            .map_err(|error| LyricsError::Network(error.to_string()))?;
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|_| LyricsError::Answer)
    }
}

/// What one of LRCLIB's records says, or `None` if it isn't one.
fn record(value: &Value) -> Option<Found> {
    let object = value.as_object()?;
    if object.get("instrumental").and_then(Value::as_bool) == Some(true) {
        return Some(Found::Instrumental);
    }
    let text = |key: &str| object.get(key).and_then(Value::as_str).and_then(lrc::parse);
    let synced = text("syncedLyrics").filter(|lyrics| matches!(lyrics, Lyrics::Synced(_)));
    Some(
        synced
            .or_else(|| text("plainLyrics"))
            .map_or(Found::NotFound, Found::Lyrics),
    )
}

/// The best of LRCLIB's search results for a track of `duration_s`: of those whose length
/// fits, the first with synced lyrics, else the first with plain ones, else an instrumental.
fn best(records: &[Value], duration_s: Option<u64>) -> Found {
    let fits = |value: &&Value| {
        let theirs = value.get("duration").and_then(Value::as_f64);
        match (duration_s, theirs) {
            (Some(ours), Some(theirs)) => {
                let ours = f64::from(u32::try_from(ours).unwrap_or(u32::MAX));
                (ours - theirs).abs() <= LENGTH_SLACK_S
            }
            _ => true,
        }
    };
    let found: Vec<Found> = records.iter().filter(fits).filter_map(record).collect();
    let pick = |wanted: fn(&Found) -> bool| found.iter().find(|found| wanted(found)).cloned();
    pick(|found| matches!(found, Found::Lyrics(Lyrics::Synced(_))))
        .or_else(|| pick(|found| matches!(found, Found::Lyrics(Lyrics::Plain(_)))))
        .or_else(|| pick(|found| *found == Found::Instrumental))
        .unwrap_or(Found::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aria_spotify::fake::{FakeSpotify, Reply};

    fn query(album: Option<&str>, duration_s: Option<u64>) -> Query {
        Query {
            title: "Song".to_owned(),
            artist: "Band".to_owned(),
            album: album.map(str::to_owned),
            duration_s,
        }
    }

    fn client(fake: &FakeSpotify) -> Client {
        Client::new(&fake.base(), "0.5.0")
    }

    const SYNCED: &str = r#"{"id":1,"trackName":"Song","artistName":"Band","albumName":"Album","duration":200.0,"instrumental":false,"plainLyrics":"First\nSecond","syncedLyrics":"[00:01.00]First\n[00:02.00]Second"}"#;

    #[test]
    fn an_exact_match_gives_synced_lyrics_and_sends_only_the_track() {
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/get", Reply::json(200, SYNCED));
        let found = client(&fake)
            .find(&query(Some("Album"), Some(200)))
            .unwrap();
        let Found::Lyrics(Lyrics::Synced(lines)) = found else {
            panic!("expected synced lyrics, got {found:?}");
        };
        assert_eq!(lines.len(), 2);
        let seen = fake.requests();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].param("track_name"), Some("Song"));
        assert_eq!(seen[0].param("artist_name"), Some("Band"));
        assert_eq!(seen[0].param("album_name"), Some("Album"));
        assert_eq!(seen[0].param("duration"), Some("200"));
        let agent = seen[0]
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("user-agent"))
            .map(|(_, value)| value.as_str());
        assert_eq!(agent, Some("Aria/0.5.0 (https://github.com/Hixenov/Aria)"));
    }

    #[test]
    fn no_exact_match_falls_back_to_the_search() {
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/get", Reply::json(404, r#"{"code":404}"#));
        let results = r#"[{"duration":120.0,"instrumental":false,"syncedLyrics":"[00:01.00]Wrong length"},
                {"duration":201.4,"instrumental":false,"plainLyrics":"Plain one","syncedLyrics":null},
                {"duration":199.0,"instrumental":false,"syncedLyrics":"[00:03.00]Right"}]"#;
        fake.reply("GET", "/api/search", Reply::json(200, results));
        let found = client(&fake)
            .find(&query(Some("Album"), Some(200)))
            .unwrap();
        assert_eq!(
            found,
            Found::Lyrics(Lyrics::Synced(vec![SyncedLine {
                at_ms: 3_000,
                text: "Right".to_owned()
            }]))
        );
    }

    #[test]
    fn without_an_album_only_the_search_is_asked() {
        let fake = FakeSpotify::start();
        fake.reply(
            "GET",
            "/api/search",
            Reply::json(200, r#"[{"duration":200.0,"plainLyrics":"Words"}]"#),
        );
        let found = client(&fake).find(&query(None, Some(200))).unwrap();
        assert_eq!(found, Found::Lyrics(Lyrics::Plain("Words".to_owned())));
        assert_eq!(fake.requests().len(), 1);
    }

    #[test]
    fn an_instrumental_is_told_as_one() {
        let fake = FakeSpotify::start();
        fake.reply(
            "GET",
            "/api/get",
            Reply::json(
                200,
                r#"{"instrumental":true,"plainLyrics":null,"syncedLyrics":null}"#,
            ),
        );
        let found = client(&fake)
            .find(&query(Some("Album"), Some(200)))
            .unwrap();
        assert_eq!(found, Found::Instrumental);
    }

    #[test]
    fn nothing_found_anywhere() {
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/search", Reply::json(200, "[]"));
        assert_eq!(
            client(&fake).find(&query(None, None)).unwrap(),
            Found::NotFound
        );
    }

    #[test]
    fn a_track_without_title_or_artist_is_not_asked() {
        let fake = FakeSpotify::start();
        let mut q = query(None, None);
        q.artist = " ".to_owned();
        assert_eq!(client(&fake).find(&q).unwrap(), Found::NotFound);
        assert!(fake.requests().is_empty());
    }

    #[test]
    fn busy_and_broken_answers_are_errors() {
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/search", Reply::json(429, "{}"));
        assert_eq!(
            client(&fake).find(&query(None, None)),
            Err(LyricsError::Busy)
        );
        let fake = FakeSpotify::start();
        fake.reply("GET", "/api/search", Reply::json(200, "not json"));
        assert_eq!(
            client(&fake).find(&query(None, None)),
            Err(LyricsError::Answer)
        );
        let fake = FakeSpotify::start();
        fake.reply(
            "GET",
            "/api/search",
            Reply::json(200, r#"{"not":"a list"}"#),
        );
        assert_eq!(
            client(&fake).find(&query(None, None)),
            Err(LyricsError::Answer)
        );
    }

    #[test]
    fn an_unreachable_lrclib_is_a_network_error() {
        let fake = FakeSpotify::start();
        fake.set_offline(true);
        assert!(matches!(
            client(&fake).find(&query(None, None)),
            Err(LyricsError::Network(_))
        ));
    }

    #[test]
    fn the_real_lrclib_is_https_only() {
        // Built, never called: tests never reach the network.
        let client = Client::new(LRCLIB, "0.5.0");
        assert_eq!(client.base, "https://lrclib.net");
    }
}
