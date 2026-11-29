//! Track-change notifications (since 0.4.4): when a new track starts while Aria is in the
//! background, the system shows a small, silent notification with what plays.
//!
//! [`TrackWatch`] decides when; [`ShowNote`] shows. The per-system backends:
//!
//! - Windows: WinRT toasts, under the app id [`APP_ID`], which Aria registers for the current
//!   user (`HKCU\Software\Classes\AppUserModelId\io.github.hixenov.aria`). A new one replaces
//!   the last; a click brings the window back.
//! - Linux and the BSDs: the freedesktop notification service, through `notify-rust`.
//! - macOS: the notification center, through `mac-notification-sys`, as Aria's bundle.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use crate::media_controls::NowPlaying;

/// The app id Windows knows Aria's notifications by, and the bundle id on macOS.
pub const APP_ID: &str = "io.github.hixenov.aria";

/// How long a new track must have played before it is told, so skipping through tracks tells
/// only the one you stop at.
pub const SETTLE: Duration = Duration::from_millis(1500);

/// What a notification says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackNote {
    /// The heading: the track's title.
    pub title: String,
    /// The artist, and " — album" when there is one. May be empty.
    pub body: String,
    /// The cover, when it is a local file.
    pub image: Option<PathBuf>,
}

impl TrackNote {
    /// The notification for what plays now.
    pub fn of(now: &NowPlaying) -> Self {
        let title = if now.title.trim().is_empty() {
            now.identity.clone()
        } else {
            now.title.clone()
        };
        let artist = now.artist.trim();
        let album = now.album.as_deref().map(str::trim).unwrap_or_default();
        let body = match (artist.is_empty(), album.is_empty()) {
            (false, false) => format!("{artist} — {album}"),
            (false, true) => artist.to_owned(),
            (true, false) => album.to_owned(),
            (true, true) => String::new(),
        };
        let image = now.cover_url.as_deref().and_then(cover_path);
        Self { title, body, image }
    }
}

/// The file a `file://` cover URL made by [`crate::media_controls::cover_file_url`] names, if it
/// is one.
pub fn cover_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    if cfg!(windows) {
        return (!rest.is_empty()).then(|| PathBuf::from(rest));
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let text = String::from_utf8(out).ok()?;
    (!text.is_empty()).then(|| PathBuf::from(text))
}

/// Decides when a track change is told.
#[derive(Debug, Default)]
pub struct TrackWatch {
    /// Whether a track has been seen: the first one is not new.
    started: bool,
    /// The last track seen, playing or not.
    seen: Option<String>,
    /// A new track not told yet, and since when it has played (`None` while it doesn't).
    pending: Option<(String, Option<Instant>)>,
}

impl TrackWatch {
    /// Looks at what plays now. Returns the notification to show, once, when a new track has
    /// played for [`SETTLE`]: told if Aria is in the `background` at that moment, dropped if
    /// not. The first track seen is the one Aria started with (its queue comes back paused, a
    /// little after the first frame), and is not told.
    pub fn step(
        &mut self,
        now: Option<&NowPlaying>,
        background: bool,
        at: Instant,
    ) -> Option<TrackNote> {
        let Some(now) = now else {
            // Nothing plays: a pending track waits, but its count starts over, so nothing is
            // due (and nothing wakes the window) until it plays again.
            if let Some((_, since)) = &mut self.pending {
                *since = None;
            }
            return None;
        };
        let first = !self.started;
        self.started = true;
        if self.seen.as_deref() != Some(now.identity.as_str()) {
            self.seen = Some(now.identity.clone());
            self.pending = (!first).then(|| (now.identity.clone(), None));
        }
        let (_, since) = self.pending.as_mut()?;
        if !now.playing {
            *since = None;
            return None;
        }
        let since = *since.get_or_insert(at);
        if at.saturating_duration_since(since) < SETTLE {
            return None;
        }
        self.pending = None;
        background.then(|| TrackNote::of(now))
    }

    /// How long until a pending track is due, to wake for it.
    pub fn due_in(&self, at: Instant) -> Option<Duration> {
        let (_, since) = self.pending.as_ref()?;
        let since = (*since)?;
        Some(SETTLE.saturating_sub(at.saturating_duration_since(since)))
    }
}

/// Shows notifications. Never blocks for long: a slow system is waited on elsewhere.
pub trait ShowNote {
    /// Shows `note`, replacing the last one where the system can. An error says why not, in
    /// words for the log.
    fn show(&mut self, note: &TrackNote) -> Result<(), String>;
}

/// The system's notifications, and the clicks on them that should bring the window back.
pub struct Notifications {
    pub show: Box<dyn ShowNote>,
    pub clicks: Option<Receiver<()>>,
}

/// Escapes text for XML and for the markup freedesktop notification bodies allow.
pub fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0 forbids most control characters, even escaped.
            c if c.is_control() && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// Escapes text for the markup freedesktop notification bodies may have: only `&`, `<` and
/// `>`, which servers without markup show as they are anyway.
pub fn markup_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Whether `exe` runs from inside an `.app` bundle whose `Info.plist` says it is Aria
/// ([`APP_ID`]).
#[cfg(any(test, target_os = "macos"))]
pub fn in_aria_bundle(exe: &Path) -> bool {
    let Some(macos) = exe.parent() else {
        return false;
    };
    let Some(contents) = macos.parent() else {
        return false;
    };
    let bundle = contents.parent();
    let names_fit = macos.file_name().is_some_and(|name| name == "MacOS")
        && contents.file_name().is_some_and(|name| name == "Contents")
        && bundle
            .and_then(Path::extension)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
    if !names_fit {
        return false;
    }
    let Ok(plist) = std::fs::read_to_string(contents.join("Info.plist")) else {
        return false;
    };
    let Some((_, after)) = plist.split_once("<key>CFBundleIdentifier</key>") else {
        return false;
    };
    let Some(value) = after
        .trim_start()
        .strip_prefix("<string>")
        .and_then(|rest| rest.split_once("</string>"))
    else {
        return false;
    };
    value.0.trim() == APP_ID
}

/// A `file:///` URI for a local path, as a toast's image source.
pub fn file_uri(path: &std::path::Path) -> String {
    let text = path.to_string_lossy();
    let text = if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    };
    let mut out = String::from("file:///");
    for byte in text.trim_start_matches('/').bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The toast Windows is given: silent, with the cover as its logo when there is one.
pub fn toast_xml(note: &TrackNote) -> String {
    let mut xml = String::from(r#"<toast><visual><binding template="ToastGeneric">"#);
    let _ = write!(xml, "<text>{}</text>", xml_escape(&note.title));
    if !note.body.is_empty() {
        let _ = write!(xml, "<text>{}</text>", xml_escape(&note.body));
    }
    if let Some(image) = &note.image {
        let _ = write!(
            xml,
            r#"<image placement="appLogoOverride" src="{}"/>"#,
            xml_escape(&file_uri(image))
        );
    }
    xml.push_str(r#"</binding></visual><audio silent="true"/></toast>"#);
    xml
}

/// The system's notifications. `wake` repaints the window after a click; `cache_dir` is where
/// Windows is pointed to Aria's icon.
pub fn system(wake: Arc<dyn Fn() + Send + Sync>, cache_dir: Option<PathBuf>) -> Notifications {
    #[cfg(windows)]
    {
        let (clicks_tx, clicks) = std::sync::mpsc::channel();
        Notifications {
            show: Box::new(toast::Toasts::new(clicks_tx, wake, cache_dir)),
            clicks: Some(clicks),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (wake, cache_dir);
        Notifications {
            show: Box::new(Worker::spawn()),
            clicks: None,
        }
    }
}

/// Where Aria's icon is written for Windows' notifications.
pub fn icon_file(cache_dir: &Path) -> PathBuf {
    cache_dir.join("notification-icon.png")
}

/// Writes Aria's icon as a PNG into `cache_dir`, unless it is there already.
pub fn write_icon(cache_dir: &Path) -> std::io::Result<PathBuf> {
    let path = icon_file(cache_dir);
    if std::fs::read(&path).is_ok_and(|bytes| bytes == crate::icon::PNG) {
        return Ok(path);
    }
    std::fs::create_dir_all(cache_dir)?;
    std::fs::write(&path, crate::icon::PNG)?;
    Ok(path)
}

/// Shows notifications on a thread of its own, where a slow notification service only delays
/// the next one. Notes that pile up meanwhile are dropped but the newest.
#[cfg(not(windows))]
struct Worker {
    tx: std::sync::mpsc::Sender<TrackNote>,
}

#[cfg(not(windows))]
impl Worker {
    fn spawn() -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<TrackNote>();
        let spawned = std::thread::Builder::new()
            .name("aria-notify".to_owned())
            .spawn(move || {
                let mut backend = backend::Backend::default();
                let mut failed = false;
                while let Ok(mut note) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        note = newer;
                    }
                    match backend.show(&note) {
                        Ok(()) => failed = false,
                        Err(error) => {
                            if !failed {
                                tracing::warn!(%error, "a track notification could not be shown");
                            }
                            failed = true;
                        }
                    }
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "the notification thread could not start");
        }
        Self { tx }
    }
}

#[cfg(not(windows))]
impl ShowNote for Worker {
    fn show(&mut self, note: &TrackNote) -> Result<(), String> {
        self.tx
            .send(note.clone())
            .map_err(|_| "the notification thread has stopped".to_owned())
    }
}

/// Linux and the BSDs: the freedesktop notification service.
#[cfg(all(unix, not(target_os = "macos")))]
mod backend {
    use super::{TrackNote, file_uri, markup_escape};
    use notify_rust::{Hint, Notification, NotificationHandle, Urgency};

    /// The desktop entry and icon name Aria is installed under (`packaging/linux`).
    const DESKTOP_ENTRY: &str = "aria";

    #[derive(Default)]
    pub struct Backend {
        /// The last notification, which the next one replaces. Kept, with its connection, so
        /// the server doesn't take Aria for gone and close it.
        last: Option<NotificationHandle>,
    }

    impl Backend {
        pub fn show(&mut self, note: &TrackNote) -> Result<(), String> {
            let mut notification = Notification::new();
            notification
                .appname(crate::APP_NAME)
                .summary(&note.title)
                .body(&markup_escape(&note.body))
                .icon(DESKTOP_ENTRY)
                .hint(Hint::DesktopEntry(DESKTOP_ENTRY.to_owned()))
                .hint(Hint::Transient(true))
                .hint(Hint::SuppressSound(true))
                .urgency(Urgency::Low);
            if let Some(image) = &note.image {
                notification.image_path(&file_uri(image));
            }
            if let Some(last) = &self.last {
                notification.id(last.id());
            }
            let handle = notification.show().map_err(|error| error.to_string())?;
            self.last = Some(handle);
            Ok(())
        }
    }
}

/// macOS: the notification center, as Aria's bundle.
#[cfg(target_os = "macos")]
mod backend {
    use super::{APP_ID, TrackNote};

    #[derive(Default)]
    pub struct Backend {
        named: bool,
    }

    impl Backend {
        pub fn show(&mut self, note: &TrackNote) -> Result<(), String> {
            if !self.named {
                // Never sent in another app's name. mac-notification-sys hooks the bundle id
                // before it checks it, so it is only asked from Aria's own bundle.
                let exe = std::env::current_exe().map_err(|error| error.to_string())?;
                if !super::in_aria_bundle(&exe) {
                    return Err("Aria is not running from Aria.app".to_owned());
                }
                mac_notification_sys::set_application(APP_ID).map_err(|error| error.to_string())?;
                self.named = true;
            }
            let image = note
                .image
                .as_ref()
                .map(|image| image.to_string_lossy().into_owned());
            let mut notification = mac_notification_sys::Notification::new();
            notification
                .title(&note.title)
                .message(&note.body)
                .asynchronous(true);
            if let Some(image) = &image {
                notification.content_image(image);
            }
            notification.send().map_err(|error| error.to_string())?;
            Ok(())
        }
    }
}

/// Systems with no notifications Aria knows.
#[cfg(not(any(windows, unix)))]
mod backend {
    use super::TrackNote;

    #[derive(Default)]
    pub struct Backend;

    impl Backend {
        pub fn show(&mut self, _note: &TrackNote) -> Result<(), String> {
            Err("this system has no notifications Aria can show".to_owned())
        }
    }
}

/// Windows: WinRT toasts under [`APP_ID`].
#[cfg(windows)]
pub mod toast {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::mpsc::Sender;

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastNotifier};
    use windows::core::{HSTRING, IInspectable};
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use super::{APP_ID, ShowNote, TrackNote, toast_xml, write_icon};

    /// Where unpackaged programs tell Windows their notifications' name and icon.
    pub const APP_ID_KEY: &str = r"Software\Classes\AppUserModelId";
    /// The tag every track toast shares, so each replaces the last.
    const TAG: &str = "now-playing";
    const GROUP: &str = "aria";

    pub struct Toasts {
        notifier: Option<ToastNotifier>,
        /// The last toast, kept so its click still reaches Aria.
        last: Option<ToastNotification>,
        clicks: Sender<()>,
        wake: Arc<dyn Fn() + Send + Sync>,
        cache_dir: Option<PathBuf>,
    }

    impl Toasts {
        pub fn new(
            clicks: Sender<()>,
            wake: Arc<dyn Fn() + Send + Sync>,
            cache_dir: Option<PathBuf>,
        ) -> Self {
            Self {
                notifier: None,
                last: None,
                clicks,
                wake,
                cache_dir,
            }
        }

        /// Registers the app id (once) and makes the notifier.
        fn notifier(&mut self) -> Result<&ToastNotifier, String> {
            if self.notifier.is_none() {
                let icon = match &self.cache_dir {
                    Some(dir) => match write_icon(dir) {
                        Ok(path) => Some(path),
                        Err(error) => {
                            tracing::warn!(%error, "the notification icon could not be written");
                            None
                        }
                    },
                    None => None,
                };
                register(APP_ID_KEY, APP_ID, icon.as_deref())
                    .map_err(|error| format!("registering the app id: {error}"))?;
                let notifier =
                    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
                        .map_err(|error| error.to_string())?;
                self.notifier = Some(notifier);
            }
            self.notifier
                .as_ref()
                .ok_or_else(|| "no notifier".to_owned())
        }
    }

    impl ShowNote for Toasts {
        fn show(&mut self, note: &TrackNote) -> Result<(), String> {
            let document = XmlDocument::new().map_err(|error| error.to_string())?;
            document
                .LoadXml(&HSTRING::from(toast_xml(note)))
                .map_err(|error| error.to_string())?;
            let toast = ToastNotification::CreateToastNotification(&document)
                .map_err(|error| error.to_string())?;
            toast
                .SetTag(&HSTRING::from(TAG))
                .and_then(|()| toast.SetGroup(&HSTRING::from(GROUP)))
                .map_err(|error| error.to_string())?;
            let clicks = self.clicks.clone();
            let wake = Arc::clone(&self.wake);
            let handler = TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, _| {
                let _ = clicks.send(());
                wake();
                Ok(())
            });
            toast
                .Activated(&handler)
                .map_err(|error| error.to_string())?;
            self.notifier()?
                .Show(&toast)
                .map_err(|error| error.to_string())?;
            self.last = Some(toast);
            Ok(())
        }
    }

    /// Writes `HKEY_CURRENT_USER\<root>\<id>` with Aria's name and, when there is one, its icon.
    pub fn register(root: &str, id: &str, icon: Option<&Path>) -> std::io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"{root}\{id}"))?;
        key.set_value("DisplayName", &crate::APP_NAME)?;
        match icon {
            Some(icon) => key.set_value("IconUri", &icon.to_string_lossy().into_owned())?,
            None => match key.delete_value("IconUri") {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            },
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A throwaway key under HKCU, deleted when dropped.
        struct TestKey(String);

        impl TestKey {
            fn new() -> Self {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos();
                Self(format!(
                    r"Software\AriaTest-notify-{}-{nanos}",
                    std::process::id()
                ))
            }
        }

        impl Drop for TestKey {
            fn drop(&mut self) {
                let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
            }
        }

        #[test]
        fn register_writes_the_name_and_icon_and_drops_a_missing_icon() {
            let root = TestKey::new();
            let icon = Path::new(r"C:\cache\notification-icon.png");
            register(&root.0, APP_ID, Some(icon)).unwrap();
            let key = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(format!(r"{}\{APP_ID}", root.0))
                .unwrap();
            let name: String = key.get_value("DisplayName").unwrap();
            let uri: String = key.get_value("IconUri").unwrap();
            assert_eq!(name, "Aria");
            assert_eq!(uri, icon.to_string_lossy());
            register(&root.0, APP_ID, None).unwrap();
            assert!(key.get_value::<String, _>("IconUri").is_err());
            register(&root.0, APP_ID, None).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(identity: &str, playing: bool) -> NowPlaying {
        NowPlaying {
            identity: identity.to_owned(),
            title: format!("Title {identity}"),
            artist: "Artist".to_owned(),
            album: Some("Album".to_owned()),
            duration_ms: Some(200_000),
            cover_url: None,
            position_ms: 0,
            playing,
        }
    }

    /// Steps the watch at `t0 + ms`.
    fn at(
        watch: &mut TrackWatch,
        t0: Instant,
        ms: u64,
        now: Option<&NowPlaying>,
        bg: bool,
    ) -> Option<TrackNote> {
        watch.step(now, bg, t0 + Duration::from_millis(ms))
    }

    #[test]
    fn the_track_there_at_start_is_not_told() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        let a = track("a", true);
        for ms in [0, 1000, 2000, 5000] {
            assert_eq!(at(&mut watch, t0, ms, Some(&a), true), None);
        }
    }

    #[test]
    fn a_new_track_is_told_once_after_it_settles() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        let (a, b) = (track("a", true), track("b", true));
        at(&mut watch, t0, 0, Some(&a), true);
        assert_eq!(at(&mut watch, t0, 100, Some(&b), true), None);
        assert_eq!(at(&mut watch, t0, 1500, Some(&b), true), None, "too soon");
        let note = at(&mut watch, t0, 1600, Some(&b), true).expect("told");
        assert_eq!(note.title, "Title b");
        assert_eq!(note.body, "Artist — Album");
        assert_eq!(at(&mut watch, t0, 5000, Some(&b), true), None, "told once");
    }

    #[test]
    fn skipping_through_tracks_tells_only_the_last() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), true);
        let mut told = Vec::new();
        for (ms, id) in [
            (100, "b"),
            (600, "c"),
            (1100, "d"),
            (1600, "d"),
            (3200, "d"),
        ] {
            told.extend(at(&mut watch, t0, ms, Some(&track(id, true)), true));
        }
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].title, "Title d");
    }

    #[test]
    fn nothing_is_told_while_aria_is_in_front() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), false);
        let b = track("b", true);
        at(&mut watch, t0, 100, Some(&b), false);
        assert_eq!(at(&mut watch, t0, 2000, Some(&b), false), None);
        assert_eq!(
            at(&mut watch, t0, 4000, Some(&b), true),
            None,
            "not told later"
        );
    }

    #[test]
    fn pause_and_resume_of_the_same_track_tell_nothing() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), true);
        at(&mut watch, t0, 100, Some(&track("a", false)), true);
        assert_eq!(
            at(&mut watch, t0, 5000, Some(&track("a", true)), true),
            None
        );
    }

    #[test]
    fn a_track_chosen_while_paused_is_told_once_it_has_played() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), true);
        let paused = track("b", false);
        assert_eq!(at(&mut watch, t0, 100, Some(&paused), true), None);
        assert_eq!(
            at(&mut watch, t0, 9000, Some(&paused), true),
            None,
            "never played"
        );
        let b = track("b", true);
        assert_eq!(at(&mut watch, t0, 10_000, Some(&b), true), None);
        assert!(at(&mut watch, t0, 11_500, Some(&b), true).is_some());
    }

    #[test]
    fn a_moment_with_nothing_playing_loses_no_change() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), true);
        let b = track("b", true);
        at(&mut watch, t0, 100, Some(&b), true);
        assert_eq!(at(&mut watch, t0, 200, None, true), None);
        assert_eq!(
            at(&mut watch, t0, 1700, Some(&b), true),
            None,
            "the count started over"
        );
        assert!(at(&mut watch, t0, 3200, Some(&b), true).is_some());
    }

    #[test]
    fn nothing_playing_leaves_nothing_due() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), true);
        at(&mut watch, t0, 100, Some(&track("b", true)), true);
        // A podcast episode, or the queue cleared, before "b" was told.
        for ms in [5_000, 60_000] {
            assert_eq!(at(&mut watch, t0, ms, None, true), None);
            assert_eq!(
                watch.due_in(t0 + Duration::from_millis(ms)),
                None,
                "nothing to wake for"
            );
        }
    }

    #[test]
    fn the_track_restored_after_an_empty_start_is_not_new() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, None, true);
        // The queue comes back paused, and is then played from the tray.
        at(&mut watch, t0, 50, Some(&track("a", false)), true);
        let a = track("a", true);
        at(&mut watch, t0, 9_000, Some(&a), true);
        assert_eq!(at(&mut watch, t0, 12_000, Some(&a), true), None);
        let b = track("b", true);
        at(&mut watch, t0, 13_000, Some(&b), true);
        assert!(at(&mut watch, t0, 15_000, Some(&b), true).is_some());
    }

    #[test]
    fn going_back_to_an_earlier_track_is_told_again() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), true);
        at(&mut watch, t0, 100, Some(&track("b", true)), true);
        assert!(at(&mut watch, t0, 2000, Some(&track("b", true)), true).is_some());
        at(&mut watch, t0, 3000, Some(&track("a", true)), true);
        assert!(at(&mut watch, t0, 5000, Some(&track("a", true)), true).is_some());
    }

    #[test]
    fn due_in_counts_down_only_while_a_new_track_plays() {
        let t0 = Instant::now();
        let mut watch = TrackWatch::default();
        at(&mut watch, t0, 0, Some(&track("a", true)), true);
        assert_eq!(watch.due_in(t0), None);
        at(&mut watch, t0, 100, Some(&track("b", true)), true);
        assert_eq!(
            watch.due_in(t0 + Duration::from_millis(600)),
            Some(Duration::from_millis(1000))
        );
        at(&mut watch, t0, 700, Some(&track("b", false)), true);
        assert_eq!(watch.due_in(t0 + Duration::from_millis(800)), None);
    }

    #[test]
    fn the_body_leaves_out_what_is_missing() {
        let mut now = track("a", true);
        now.album = None;
        assert_eq!(TrackNote::of(&now).body, "Artist");
        now.artist = " ".to_owned();
        assert_eq!(TrackNote::of(&now).body, "");
        now.album = Some("Album".to_owned());
        assert_eq!(TrackNote::of(&now).body, "Album");
        now.title = String::new();
        assert_eq!(
            TrackNote::of(&now).title,
            "a",
            "an empty title falls back to the identity"
        );
    }

    #[test]
    fn a_local_cover_becomes_the_image_and_a_web_one_does_not() {
        let mut now = track("a", true);
        let file = std::env::temp_dir().join("aria cover #1.jpg");
        now.cover_url = Some(crate::media_controls::cover_file_url(&file));
        assert_eq!(TrackNote::of(&now).image, Some(file));
        now.cover_url = Some("https://i.scdn.co/image/x".to_owned());
        assert_eq!(TrackNote::of(&now).image, None);
    }

    #[test]
    fn cover_path_refuses_broken_urls() {
        assert_eq!(cover_path("file://"), None);
        assert_eq!(cover_path("http://x/y.jpg"), None);
        if !cfg!(windows) {
            assert_eq!(cover_path("file:///a%2"), None);
            assert_eq!(cover_path("file:///a%zz"), None);
        }
    }

    #[test]
    fn the_toast_is_silent_and_escaped() {
        let note = TrackNote {
            title: "Rock & <Roll>".to_owned(),
            body: "\"AC\" 'DC'\u{1}".to_owned(),
            image: None,
        };
        let xml = toast_xml(&note);
        assert!(
            xml.contains("<text>Rock &amp; &lt;Roll&gt;</text>"),
            "{xml}"
        );
        assert!(
            xml.contains("<text>&quot;AC&quot; &apos;DC&apos;</text>"),
            "{xml}"
        );
        assert!(xml.ends_with(r#"<audio silent="true"/></toast>"#), "{xml}");
        assert!(!xml.contains("<image"));
    }

    #[test]
    fn the_toast_leaves_out_an_empty_body_and_shows_the_cover() {
        let note = TrackNote {
            title: "T".to_owned(),
            body: String::new(),
            image: Some(PathBuf::from(r"C:\Users\Me\cache\artwork\a b.jpg")),
        };
        let xml = toast_xml(&note);
        assert_eq!(xml.matches("<text>").count(), 1, "{xml}");
        let src = if cfg!(windows) {
            "file:///C:/Users/Me/cache/artwork/a%20b.jpg"
        } else {
            "file:///C:%5CUsers%5CMe%5Ccache%5Cartwork%5Ca%20b.jpg"
        };
        assert!(
            xml.contains(&format!(
                r#"<image placement="appLogoOverride" src="{src}"/>"#
            )),
            "{xml}"
        );
    }

    #[test]
    fn the_icon_is_written_once() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let path = write_icon(&cache).unwrap();
        assert_eq!(path, icon_file(&cache));
        assert_eq!(std::fs::read(&path).unwrap(), crate::icon::PNG);
        std::fs::write(&path, b"old").unwrap();
        write_icon(&cache).unwrap();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            crate::icon::PNG,
            "a stale icon is rewritten"
        );
    }

    #[test]
    fn markup_escape_leaves_quotes_alone() {
        assert_eq!(
            markup_escape("Tom & \"Jerry\" <3 'x'"),
            "Tom &amp; \"Jerry\" &lt;3 'x'"
        );
    }

    #[test]
    fn only_aria_s_own_bundle_counts() {
        let dir = tempfile::tempdir().unwrap();
        let contents = dir.path().join("Aria.app").join("Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        let exe = contents.join("MacOS").join("aria");
        assert!(!in_aria_bundle(&exe), "no Info.plist");
        let plist = |id: &str| {
            format!("<dict>\n  <key>CFBundleIdentifier</key>\n  <string>{id}</string>\n</dict>")
        };
        std::fs::write(contents.join("Info.plist"), plist("com.example.other")).unwrap();
        assert!(!in_aria_bundle(&exe), "another app's id");
        std::fs::write(contents.join("Info.plist"), plist(APP_ID)).unwrap();
        assert!(in_aria_bundle(&exe));
        assert!(!in_aria_bundle(&dir.path().join("aria")), "a bare binary");
        let loose = dir
            .path()
            .join("Aria")
            .join("Contents")
            .join("MacOS")
            .join("aria");
        assert!(!in_aria_bundle(&loose), "not in an .app");
    }

    #[test]
    fn file_uri_of_a_unix_path() {
        assert_eq!(
            file_uri(std::path::Path::new("/home/me/a b.jpg")),
            "file:///home/me/a%20b.jpg"
        );
    }
}
