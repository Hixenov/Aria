//! Application state and the per-frame shell: player bar, sidebar, right panel and page.

use aria_core::event::ActivePlayer;
use aria_core::spotify_service::{SpotifyAccount, SpotifyEvent, SpotifyRequest};
use aria_core::update_service::{UpdateEvent, UpdateRequest, UpdateStatus};

use crate::spotify::{RemoteCovers, SpotifyUi};
use crate::ui::mini::{
    self, MiniAction, MiniInput, MiniPlayer, WindowSpot, place::place_on_screen,
};
use crate::ui::vinyl::{VinylAction, VinylInput, VinylMode};
use std::{
    io, mem,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use aria_core::{
    Collections, DeviceInfo, PlaybackClock,
    command::Command,
    event::Event,
    hotkey::Hotkey,
    i18n::{Localizer, os_language},
    instance::Instance,
    logging::LogLevelHandle,
    notice::{Notice, NoticeLevel},
    paths::AppPaths,
    playback_service::PlayerView,
    player::queue::RepeatMode,
    runtime::BackendHandle,
    settings::{SIDEBAR_MAX, SIDEBAR_MIN, Settings},
    soundboard::SoundboardState,
};
use aria_library::{LibrarySnapshot, PLAYLIST_NAME_MAX, PlaylistId, SOUND_NAME_MAX, SoundId};
use eframe::egui::{self, CentralPanel, Frame, Margin, UiBuilder, accesskit::Role};

use crate::{
    artwork::ArtworkTextures,
    folders::{FolderOpener, FolderPicker, SoundPicker},
    hotkeys::{HotkeyAction, HotkeyBackend, Hotkeys, NoHotkeys, SystemHotkeys},
    nav::{History, Route},
    shortcuts::read_shortcuts,
    ui::{
        layout::{
            lyrics_panel::{self, LyricsAction, LyricsView},
            player_bar::{self, NowPlaying, PlayerAction, PlayerBar},
            right_panel::{self, QueueAction, QueuePanel},
            sidebar::{self, SidebarAction},
        },
        pages::{self, LibraryView, NameFor, PageAction, PageCtx},
        theme::{
            Palette, fonts,
            visuals::{self, SPACE},
        },
        widgets::{HotkeyAnswer, HotkeyCapture, HotkeyDialog, NameAnswer, NameDialog, Toasts},
    },
    whole_ms,
};

/// How long [`eframe::App::on_exit`] waits for the backend to save and stop.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);
/// How long, in seconds, the app redraws often after a command that moves the position.
const SETTLE_FOR: f64 = 1.0;
/// How often it redraws then.
const SETTLE_REPAINT: Duration = Duration::from_millis(50);
/// Shown when the system refused a hotkey the user chose, which is then not saved.
const HOTKEY_UNAVAILABLE: Notice = Notice::new(NoticeLevel::Warning, "hotkey-unavailable");

/// Shown when global hotkeys cannot be had at all this session, and some are set.
const HOTKEYS_UNAVAILABLE: Notice = Notice::new(NoticeLevel::Warning, "hotkeys-unavailable");

/// Shown when the system refused `count` of the hotkeys Aria has, which do not work now.
fn hotkeys_inactive(count: usize) -> Notice {
    Notice::new(NoticeLevel::Warning, "hotkeys-inactive").with_arg("count", count.to_string())
}

/// Shown when a folder could not be opened in the file manager.
const OPEN_FOLDER_FAILED: Notice = Notice {
    level: NoticeLevel::Warning,
    key: "notice-open-folder-failed",
    args: Vec::new(),
};

/// Shown when the folder dialog could not be opened.
const PICK_FOLDER_FAILED: Notice = Notice {
    level: NoticeLevel::Warning,
    key: "notice-pick-folder-failed",
    args: Vec::new(),
};

/// Shown when the sound file dialog could not be opened.
const PICK_SOUNDS_FAILED: Notice = Notice {
    level: NoticeLevel::Warning,
    key: "notice-pick-sounds-failed",
    args: Vec::new(),
};

/// What the hotkey dialog sets the hotkey of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HotkeyFor {
    /// This sound's.
    Sound(SoundId),
    /// The one of "Stop all".
    StopAll,
    /// The one that turns the microphone on and off.
    Microphone,
}

/// The handles the shell drives. Each is optional, so tests, and a start-up that lost one,
/// still run.
#[derive(Default)]
pub struct AppDeps {
    /// The backend thread; without it nothing is saved.
    pub backend: Option<BackendHandle>,
    /// Changes the log level live. `main` keeps the logging guard itself, so the log file
    /// stays open until after the window has closed.
    pub logging: Option<LogLevelHandle>,
    /// Aria's directories, when they could be resolved.
    pub paths: Option<AppPaths>,
    /// Where playback is. Taken from `backend` when left out.
    pub clock: Option<Arc<PlaybackClock>>,
    /// What the music sounds like right now, for the visualizer. Taken from `backend` when
    /// left out.
    pub scope: Option<Arc<aria_audio::scope::Scope>>,
    /// The system's global hotkeys, made on the main thread before the window. Without them
    /// every hotkey is refused.
    pub hotkeys: Option<SystemHotkeys>,
    /// This copy's hold on the data folder, kept until the app ends, and the requests of later
    /// copies to show the window.
    pub instance: Option<Instance>,
    /// Starts the downloaded installer once Aria has shut down. Without it nothing is started.
    pub launcher: Option<crate::update::Launcher>,
    /// Makes the system's media controls. Without it media keys do nothing.
    pub media: Option<crate::media_controls::MediaFactory>,
    /// Makes the tray icon. Without it there is none, and minimizing and closing stay as
    /// they are whatever the settings say.
    pub tray: Option<crate::tray::TrayFactory>,
    /// Registers Aria to start at login, or removes that ("Start with the system"). Without it
    /// the setting changes nothing.
    pub autostart: Option<crate::autostart::Autostart>,
    /// Started at login: the window starts hidden, waiting in the tray, and appears minimized
    /// if it cannot wait there.
    pub start_hidden: bool,
    /// Shows track-change notifications ("Notify when the track changes"). Without it none are
    /// shown.
    pub notifications: Option<crate::track_notify::Notifications>,
    /// Where lyrics are looked for. Without it the lyrics view only ever says it is looking.
    pub lyrics: Option<aria_core::lyrics_service::LyricsDeps>,
}

impl AppDeps {
    /// No backend, logging, paths or hotkeys, for tests.
    pub fn none() -> Self {
        Self::default()
    }
}

/// How many bars the visualizer draws.
const VISUALIZER_BARS: usize = 48;
/// How fast a bar falls, in its full height a second.
const VISUALIZER_FALL: f32 = 1.6;

/// How long without new samples counts as silence: longer than an audio period, so bars
/// don't sag between the callbacks of an output with large periods.
const VISUALIZER_QUIET_AFTER: f64 = 0.1;
/// A gap this long between updates (the view closed, Spotify played) starts the bars afresh.
const VISUALIZER_STALE_AFTER: f64 = 0.25;

/// The visualizer's bars: they jump up with the music and fall back slowly.
#[derive(Default)]
struct Visualizer {
    levels: Vec<f32>,
    /// The scope's count when last read, to tell when nothing new is playing.
    written: u64,
    /// When the bars were last updated, in egui's seconds.
    at: Option<f64>,
    /// When new samples last came, and the spectrum they gave.
    heard_at: Option<f64>,
    heard: Vec<f32>,
    samples: Vec<f32>,
}

impl Visualizer {
    fn update(&mut self, scope: &aria_audio::scope::Scope, now: f64) {
        if self.levels.len() != VISUALIZER_BARS {
            self.levels = vec![0.0; VISUALIZER_BARS];
            self.samples = vec![0.0; aria_audio::scope::SCOPE_LEN];
        }
        let gap = self.at.map_or(f64::INFINITY, |at| now - at);
        if gap >= VISUALIZER_STALE_AFTER {
            // Bars from an earlier song must not show again.
            self.levels.fill(0.0);
            self.heard.clear();
            self.heard_at = None;
        }
        let dt = gap.clamp(0.0, VISUALIZER_STALE_AFTER) as f32;
        self.at = Some(now);
        let written = scope.latest(&mut self.samples);
        if written != self.written {
            self.written = written;
            self.heard = aria_audio::scope::spectrum(&self.samples, scope.rate(), VISUALIZER_BARS);
            self.heard_at = Some(now);
        }
        let quiet = self
            .heard_at
            .is_none_or(|at| now - at >= VISUALIZER_QUIET_AFTER);
        for (index, level) in self.levels.iter_mut().enumerate() {
            let heard = if quiet {
                0.0
            } else {
                self.heard.get(index).copied().unwrap_or(0.0)
            };
            *level = heard.max(*level - VISUALIZER_FALL * dt);
        }
    }
}

/// The lyrics of what plays, as the lyrics view shows them.
#[derive(Default)]
struct LyricsWatch {
    /// Started the first time the lyrics show.
    service: Option<aria_core::lyrics_service::LyricsService>,
    /// What was last asked: the track, and whether LRCLIB was allowed.
    asked: Option<(String, bool)>,
    /// The answer for it; `None` while it is being looked for.
    state: Option<aria_core::lyrics_service::LyricsState>,
}

/// What a picture being chosen is for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PickFor {
    Background,
    /// A vinyl of the user's own: where it was and what it was, to find it again if the list
    /// changes while the dialog is open.
    Vinyl {
        index: usize,
        name: String,
        picture: Option<String>,
    },
}

impl PickFor {
    /// For the vinyl at `index` in `s`.
    fn vinyl(s: &Settings, index: usize) -> PickFor {
        let vinyl = s.user_vinyls.get(index);
        PickFor::Vinyl {
            index,
            name: vinyl.map(|v| v.name.clone()).unwrap_or_default(),
            picture: vinyl.and_then(|v| v.picture.clone()),
        }
    }
}

/// The application: settings, localization, navigation and the handles it drives.
pub struct AriaApp {
    settings: Settings,
    localizer: Localizer,
    history: History,
    deps: AppDeps,
    /// Startup notices, until the first frame shows them as toasts.
    pending_notices: Vec<Notice>,
    /// Fonts go in on the first frame, once there is a context.
    fonts_installed: bool,
    /// Visuals must be applied before the next frame draws anything.
    style_dirty: bool,
    /// The sidebar must take `settings.sidebar_width` next frame, overriding the width egui
    /// remembers.
    sidebar_width_dirty: bool,
    /// Last frame, the window was narrower than the saved sidebar width.
    sidebar_squeezed: bool,
    /// Notices on screen.
    toasts: Toasts,
    /// Folders being opened in the file manager.
    folders: FolderOpener,
    /// The dialog for choosing a folder to add to the library.
    picker: FolderPicker,
    /// The dialog for choosing sound files to add to the soundboard.
    sound_picker: SoundPicker,
    /// The dialog for choosing where a backup goes.
    backup_picker: FolderPicker,
    /// The dialog for choosing a backup to restore.
    restore_picker: FolderPicker,
    /// The dialog for choosing an M3U file to import.
    import_picker: FolderPicker,
    /// The dialog for choosing where a playlist is exported, and the playlist it is for.
    export_picker: FolderPicker,
    exporting: Option<PlaylistId>,
    /// What the backend last reported of the library and the player. Starts empty, since a
    /// disabled library sends nothing at all.
    library: LibraryView,
    /// What the backend last reported of the player.
    player: PlayerView,
    /// The tracks opened from outside the library this session, as the backend last reported
    /// them.
    opened: Arc<[aria_library::Track]>,
    /// The library's snapshot with the opened tracks in it too, once something has been opened:
    /// the player bar and the queue name whatever plays, while the pages list the library's own.
    /// See [`Self::playing_snapshot`].
    playing: Arc<LibrarySnapshot>,
    /// Favorites, playlists and recent plays as the backend last reported them. Empty until
    /// it does.
    collections: Arc<Collections>,
    /// The soundboard as the backend last reported it. Empty until it does.
    soundboard: Arc<SoundboardState>,
    /// The playlist name dialog, while it is open: what it is for and the text typed so far.
    name_dialog: Option<(NameFor, String)>,
    /// The track a new Spotify playlist starts with, while its name dialog is open.
    spotify_new_first: Option<String>,
    /// The hotkey dialog, while it is open: what it is for and the combination pressed so far.
    hotkey_dialog: Option<(HotkeyFor, HotkeyCapture)>,
    /// The global hotkeys registered with the system.
    hotkeys: Hotkeys<Box<dyn HotkeyBackend>>,
    /// Whether the system's hotkey manager could be made. Without it every hotkey is refused,
    /// and the notice says so rather than blaming other programs.
    hotkeys_available: bool,
    /// What the hotkeys are for changed, or the dialog opened or closed: they are synced at the
    /// end of the frame.
    hotkeys_dirty: bool,
    /// "Play in Aria" or the language changed: the Spotify thread is told, with the player
    /// page's texts, at the start of the next frame.
    play_in_aria_dirty: bool,
    /// The hotkeys the system refused at the last sync, marked on their tiles.
    inactive_hotkeys: Vec<Hotkey>,
    /// The output devices the backend last listed. Empty until it answers.
    devices: Vec<DeviceInfo>,
    /// The microphones, as the backend last listed them.
    input_devices: Vec<DeviceInfo>,
    /// Whether the Settings page was on screen last frame, so that entering it asks for the
    /// devices once, not on every frame.
    on_settings: bool,
    /// Where playback is, read each frame by the player bar.
    clock: Option<Arc<PlaybackClock>>,
    /// Cover textures. Made on the first frame, once there is a context and a cache folder.
    artwork: Option<ArtworkTextures>,
    /// Until when, in egui's time, the app redraws often so that a seek or a skip shows its
    /// new position. The clock changes without any event to say so.
    settle_until: f64,
    /// Whether making `artwork` has been tried.
    artwork_started: bool,
    /// Whether a page's confirmation dialog is open: the Settings page's, or the Playlists
    /// page's delete question. The page sets and clears it;
    /// [`App::modal_open`] combines it with the name dialog.
    page_dialog_open: bool,
    /// Resets sent to the backend that it has not answered yet. Each answer brings the
    /// defaults, which are applied already, and changes made since are newer: it is ignored.
    outstanding_resets: u32,
    /// Every command sent, for tests to read.
    #[cfg(test)]
    sent: std::cell::RefCell<Vec<Command>>,
    /// When `main` began, until the first frame logs how long it took to arrive.
    startup: Option<Instant>,
    /// Spotify, as the backend last reported it.
    spotify: SpotifyUi,
    /// Spotify's covers.
    covers: RemoteCovers,
    /// Where the update checker stands.
    update: UpdateStatus,
    /// The checked installer to start once the backend has shut down ("Restart to update").
    install_on_exit: Option<std::path::PathBuf>,
    /// The system's media controls, while the setting has them on.
    media: Option<crate::media_controls::MediaSync>,
    /// What the system's media controls ask, from their thread.
    media_events: Option<std::sync::mpsc::Receiver<crate::media_controls::MediaEvent>>,
    /// Making the media controls failed; not tried again until the setting is turned off and on.
    media_failed: bool,
    /// The main window's HWND on Windows, from eframe's frame, once it has one.
    window_handle: Option<isize>,
    /// When Spotify was last asked for its state while the window is minimized.
    spotify_refreshed_at: Option<Instant>,
    /// The Spotify track whose end was last reported, so it is asked about once.
    spotify_end_asked: Option<String>,
    /// Whether the window was shown at the last frame, as last told to the backend.
    window_shown: Option<bool>,
    /// The full-screen record.
    vinyl: VinylMode,
    /// The mini-player.
    mini: MiniPlayer,
    /// Its window as it was made when it opened; kept unchanged while it is open, so egui
    /// sends the window no new size or place.
    mini_builder: Option<egui::ViewportBuilder>,
    /// A new place and size of its window not saved yet, and when it last changed.
    mini_moved: Option<(WindowSpot, f64)>,
    /// The monitors, in physical pixels, for whether the mini-player's saved place is on one,
    /// and when they were last looked at.
    monitors: Vec<egui::Rect>,
    monitors_at: Option<f64>,
    /// How many times the mini-player asked for the main window, for tests.
    main_window_asked: u32,
    /// The tray icon, once made.
    tray: Option<Box<dyn crate::tray::TrayBackend>>,
    /// What the tray's clicks ask, queued by its handlers.
    tray_events: Option<std::sync::mpsc::Receiver<crate::tray::TrayEvent>>,
    /// Making the tray failed; it is not tried again.
    tray_failed: bool,
    /// What the tray was last told.
    tray_sent: Option<crate::tray::TrayState>,
    /// The main window is hidden to the tray (off the taskbar and Alt+Tab).
    hidden: bool,
    /// The main window cannot be hidden here (Wayland ignores it), only minimized.
    cannot_hide: bool,
    /// Started at login and not hidden yet: eframe shows every window once its first frame is
    /// drawn, whatever it was built with, so the first frame with a tray hides it again.
    hide_on_start: bool,
    /// What "Start with the system" was last applied as; `None` until the first frame, which
    /// checks the entry once.
    autostart_applied: Option<bool>,
    /// Decides when a new track is told with a notification.
    track_watch: crate::track_notify::TrackWatch,
    /// The last notification failed; the next failure is not logged again.
    track_note_failed: bool,
    /// The right panel shows the lyrics instead of the queue.
    panel_lyrics: bool,
    /// The visualizer's bars, as last drawn.
    visualizer: Visualizer,
    /// The window a right click on the tray icon opens.
    tray_popup: crate::ui::tray_popup::TrayPopup,
    /// The dialog for choosing a picture of the user's own.
    image_picker: crate::folders::Picker<std::path::PathBuf>,
    /// What the picture being chosen is for.
    picking_for: PickFor,
    /// The dialog for choosing a Winamp skin.
    skin_picker: crate::folders::Picker<std::path::PathBuf>,
    /// The background picture, decoded.
    backdrop: crate::ui::backdrop::Backdrop,
    /// The lyrics of what plays.
    lyrics: LyricsWatch,
    /// Starting Aria again would show a hidden window. Where a tray may have no host to draw
    /// its icon (Linux and the BSDs), that is the way back, so without it nothing hides.
    can_relaunch: bool,
    /// Aria quits for real: a close is never turned into hiding.
    quitting: bool,
    /// The main window read as minimized last frame, so "Minimize to tray" hides once per
    /// minimize.
    was_minimized: bool,
}

/// How long the mini-player's window must be still before its place is saved, in seconds.
const MINI_SAVE_AFTER: f64 = 1.0;
/// How often the monitors are looked at, in seconds.
const MONITORS_EVERY: f64 = 2.0;

impl AriaApp {
    /// Creates the app. Nothing touches egui until the first frame, which installs the
    /// fonts and visuals.
    ///
    /// `localizer` should already speak `settings.language`. `startup_notices` wait in
    /// [`Self::pending_notices`] to be shown.
    pub fn new(
        settings: Settings,
        localizer: Localizer,
        mut deps: AppDeps,
        startup_notices: Vec<Notice>,
    ) -> AriaApp {
        let hotkeys_available = deps.hotkeys.is_some();
        let can_relaunch = !cfg!(all(unix, not(target_os = "macos"))) || deps.instance.is_some();
        let start_hidden = deps.start_hidden;
        let hotkeys: Box<dyn HotkeyBackend> = match deps.hotkeys.take() {
            Some(system) => Box::new(system),
            None => Box::new(NoHotkeys),
        };
        let clock = deps
            .clock
            .clone()
            .or_else(|| deps.backend.as_ref().map(BackendHandle::clock));
        if deps.scope.is_none() {
            deps.scope = deps.backend.as_ref().map(BackendHandle::scope);
        }
        AriaApp {
            settings: settings.sanitized(),
            localizer,
            history: History::new(Route::Home),
            deps,
            pending_notices: startup_notices,
            fonts_installed: false,
            style_dirty: true,
            sidebar_width_dirty: true,
            sidebar_squeezed: false,
            toasts: Toasts::new(player_bar::HEIGHT),
            folders: FolderOpener::default(),
            picker: FolderPicker::default(),
            sound_picker: SoundPicker::default(),
            backup_picker: FolderPicker::default(),
            restore_picker: FolderPicker::default(),
            import_picker: FolderPicker::new(crate::folders::pick_playlist_file_with_system),
            export_picker: FolderPicker::default(),
            exporting: None,
            library: LibraryView::default(),
            player: PlayerView::default(),
            opened: Arc::from(Vec::new()),
            playing: Arc::default(),
            collections: Arc::default(),
            soundboard: Arc::default(),
            name_dialog: None,
            spotify_new_first: None,
            hotkey_dialog: None,
            hotkeys: Hotkeys::new(hotkeys),
            hotkeys_available,
            hotkeys_dirty: true,
            play_in_aria_dirty: true,
            inactive_hotkeys: Vec::new(),
            devices: Vec::new(),
            input_devices: Vec::new(),
            on_settings: false,
            clock,
            artwork: None,
            artwork_started: false,
            settle_until: 0.0,
            #[cfg(test)]
            sent: std::cell::RefCell::default(),
            page_dialog_open: false,
            outstanding_resets: 0,
            startup: None,
            spotify: SpotifyUi::default(),
            covers: RemoteCovers::default(),
            update: UpdateStatus::Idle,
            install_on_exit: None,
            media: None,
            media_events: None,
            media_failed: false,
            window_handle: None,
            spotify_refreshed_at: None,
            spotify_end_asked: None,
            window_shown: None,
            vinyl: VinylMode::default(),
            mini: MiniPlayer::default(),
            mini_builder: None,
            mini_moved: None,
            monitors: Vec::new(),
            monitors_at: None,
            main_window_asked: 0,
            tray: None,
            tray_events: None,
            tray_failed: false,
            tray_sent: None,
            hidden: start_hidden,
            hide_on_start: start_hidden,
            autostart_applied: None,
            track_watch: crate::track_notify::TrackWatch::default(),
            track_note_failed: false,
            panel_lyrics: false,
            visualizer: Visualizer::default(),
            tray_popup: crate::ui::tray_popup::TrayPopup::default(),
            image_picker: crate::folders::Picker::new(crate::folders::pick_image_with_system),
            picking_for: PickFor::Background,
            skin_picker: crate::folders::Picker::new(crate::folders::pick_skin_with_system),
            backdrop: crate::ui::backdrop::Backdrop::default(),
            lyrics: LyricsWatch::default(),
            cannot_hide: false,
            can_relaunch,
            quitting: false,
            was_minimized: false,
        }
    }

    /// Has the first frame log `startup stage=first_frame ms=<n>`, measured from `started`,
    /// the instant `main` began.
    /// Without it, as in tests, nothing is logged.
    pub fn with_startup_instant(mut self, started: Instant) -> AriaApp {
        self.startup = Some(started);
        self
    }

    /// The route on screen.
    pub fn current_route(&self) -> Route {
        self.history.current()
    }

    /// The settings in effect.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Whether the full-screen record is open.
    /// Whether the mini-player is open.
    pub fn mini_open(&self) -> bool {
        self.mini.is_open()
    }

    /// How many times the mini-player asked for the main window.
    pub fn main_window_asked(&self) -> u32 {
        self.main_window_asked
    }

    pub fn vinyl_open(&self) -> bool {
        self.vinyl.is_open()
    }

    /// The last OS full-screen command the full-screen record sent.
    pub fn vinyl_requested_fullscreen(&self) -> Option<bool> {
        self.vinyl.requested_fullscreen()
    }

    /// Spotify as the backend last reported it.
    pub fn spotify(&self) -> &SpotifyUi {
        &self.spotify
    }

    /// The soundboard as the backend last reported it.
    pub fn soundboard(&self) -> &SoundboardState {
        &self.soundboard
    }

    /// Startup notices not shown yet, oldest first. The first frame shows them as toasts.
    pub fn pending_notices(&self) -> &[Notice] {
        &self.pending_notices
    }

    /// Draws one whole frame into the root `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if let Some(started) = self.startup.take() {
            let ms = whole_ms(started.elapsed());
            tracing::info!(stage = %"first_frame", ms, "startup");
        }
        let ctx = ui.ctx().clone();
        // Events first, so settings the backend replaced are styled in this very frame.
        self.drain_events(&ctx);
        if mem::take(&mut self.play_in_aria_dirty) {
            self.send(Command::Spotify(SpotifyRequest::PlayInAria {
                on: self.settings.spotify_play_in_aria,
                strings: crate::spotify::player_page_strings(&self.localizer),
            }));
        }
        self.tell_window_shown(&ctx);
        self.vinyl.leave_restored_fullscreen(&ctx);
        if !self.vinyl.is_open() && !self.mini.is_open() && !self.tray_popup.is_open() {
            // Only the full-screen record, the mini-player and the tray window show a large
            // cover.
            self.covers.clear_large();
        }
        self.prepare_style(ui);
        for notice in mem::take(&mut self.pending_notices) {
            self.notify(&ctx, notice);
        }
        self.collect_folder_failures(&ctx);
        self.collect_picked_folder();
        self.collect_picked_sounds();
        self.collect_picked_image(&ctx);
        self.collect_picked_skin(&ctx);
        self.open_dropped(&ctx);
        self.handle_shortcuts(&ctx);

        self.poll_artwork(&ctx);

        let palette = Palette::for_theme(ctx.theme(), &self.settings);
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if (minimized || self.hidden) && self.mini.is_open() {
            // Nothing of the main window can be seen. The mini-player is drawn alone and last:
            // the textures and glyphs of this frame go up with the last window painted.
            self.run_hotkeys(&ctx);
            self.show_mini(&ctx, &palette);
            self.show_tray_popup(&ctx, &palette);
            return;
        }
        if self.hidden {
            // In the tray: nothing of the main window to draw.
            self.run_hotkeys(&ctx);
            self.show_tray_popup(&ctx, &palette);
            return;
        }
        if self.vinyl.is_open() && !self.vinyl.follow_os(&ctx) {
            // The full-screen record takes the whole window; only the toasts stay over it.
            self.show_vinyl(ui, &ctx, &palette);
            self.run_hotkeys(&ctx);
            self.toasts.show(&ctx, &self.localizer, &palette);
            self.show_tray_popup(&ctx, &palette);
            return;
        }
        // The player bar goes first so it spans the full width of the window.
        self.show_player_bar(ui, &ctx, &palette);
        self.show_sidebar(ui, &ctx, &palette);
        self.show_right_panel(ui, &palette);
        self.show_page(ui, &ctx, &palette);
        self.show_name_dialog(&ctx, &palette);
        self.show_hotkey_dialog(&ctx, &palette);
        // After the dialogs, so one that opened this frame already has the keys to itself.
        self.run_hotkeys(&ctx);
        self.toasts.show(&ctx, &self.localizer, &palette);
        self.show_drop_hint(&ctx, &palette);
        self.show_mini(&ctx, &palette);
        self.show_tray_popup(&ctx, &palette);
    }

    /// The tray window, while it is open: drawn last, after every other window.
    fn show_tray_popup(&mut self, ctx: &egui::Context, palette: &Palette) {
        if !self.tray_popup.is_open() {
            return;
        }
        let now = NowPlaying::of(&self.player, self.playing_snapshot(), &self.localizer);
        let local = self.player.current.and_then(|id| {
            self.playing_snapshot()
                .track(id)
                .map(|track| (id, track.path.clone()))
        });
        let position_ms = self.clock.as_ref().map_or(0, |clock| {
            player_bar::position_ms(clock.read(), &self.player)
        });
        let idle = aria_core::spotify_service::SpotifyPlayback {
            state: aria_core::PlaybackState {
                device: None,
                item: None,
                progress_ms: 0,
                playing: false,
                shuffle: false,
                repeat: aria_core::RepeatState::Off,
            },
            at: std::time::Instant::now(),
        };
        let spotify = (self.spotify.active == ActivePlayer::Spotify)
            .then(|| self.spotify.playback.as_deref().unwrap_or(&idle));
        let actions = {
            let mut bar = PlayerBar {
                tr: &self.localizer,
                palette,
                view: &self.player,
                now: now.as_ref(),
                position_ms,
                settings: &self.settings,
                queue_open: false,
                lyrics_open: false,
                mini_open: self.mini.is_open(),
                artwork: self.artwork.as_mut(),
                collections: &self.collections,
                spotify,
                spotify_devices: None,
                covers: Some(&mut self.covers),
                spotify_ui: Some(&self.spotify),
            };
            self.tray_popup.show(
                ctx,
                &mut bar,
                local.as_ref().map(|(id, path)| (*id, path.as_path())),
                &self.monitors,
            )
        };
        for action in actions {
            use crate::ui::tray_popup::PopupAction;
            match action {
                PopupAction::Player(action) => self.handle_player_action(ctx, action),
                PopupAction::ShowMain => {
                    self.show_main_window(ctx);
                    self.main_window_asked += 1;
                }
                PopupAction::ToggleMini => self.toggle_mini(ctx),
                PopupAction::Quit => self.quit(ctx),
            }
        }
    }

    /// What [`eframe::App::logic`] does: it runs before every drawn frame, and alone while the
    /// window is minimized.
    pub fn logic_frame(&mut self, ctx: &egui::Context) {
        let requests = self.window_requests();
        if !requests.is_empty() {
            // Another Aria was started: the window comes back, from the tray too.
            self.hidden = false;
        }
        for command in requests {
            ctx.send_viewport_cmd(command);
        }
        self.open_requested();
        self.drain_events(ctx);
        self.tell_window_shown(ctx);
        self.run_hotkeys(ctx);
        self.run_media_controls(ctx);
        self.run_tray(ctx);
        self.run_autostart(ctx);
        self.run_track_notes(ctx, Instant::now());
        self.run_lyrics(ctx);
        if self.tray_popup.is_open() {
            // While the tray window is open, its frames must be drawn even with Aria
            // minimized, which Windows otherwise skips: asked for frame by frame.
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::RequestPaintWhileHidden,
            );
        }
    }

    /// While the lyrics show, asks for those of what plays whenever it changes (or LRCLIB was
    /// just allowed), and takes the answers in.
    fn run_lyrics(&mut self, ctx: &egui::Context) {
        let shown = !self.hidden && self.window_shown != Some(false);
        let in_panel = self.settings.right_panel_open && self.panel_lyrics;
        let in_full_screen = self.vinyl.is_open() && self.settings.vinyl_lyrics;
        if !((in_panel || in_full_screen) && shown) {
            return;
        }
        let Some(deps) = &self.deps.lyrics else {
            return;
        };
        if self.lyrics.service.is_none() {
            let wake = ctx.clone();
            self.lyrics.service = Some(aria_core::lyrics_service::LyricsService::start(
                deps.clone(),
                Arc::new(move || wake.request_repaint()),
            ));
        }
        let answers = self
            .lyrics
            .service
            .as_ref()
            .map(aria_core::lyrics_service::LyricsService::answers)
            .unwrap_or_default();
        for answer in answers {
            let asked = self.lyrics.asked.as_ref();
            if asked.is_some_and(|(identity, online)| {
                *identity == answer.identity && *online == answer.online
            }) {
                self.lyrics.state = Some(answer.state);
            }
        }
        let Some(now) = self.now_playing() else {
            self.lyrics.asked = None;
            self.lyrics.state = None;
            return;
        };
        let online = self.settings.lyrics_online;
        if self
            .lyrics
            .asked
            .as_ref()
            .is_some_and(|(identity, asked_online)| {
                *identity == now.identity && *asked_online == online
            })
        {
            return;
        }
        let spotify = self.spotify.active == aria_core::event::ActivePlayer::Spotify;
        // Spotify names every artist; LRCLIB knows a track by its first.
        let first_artist = || {
            let playback = self.spotify.playback.as_ref()?;
            let Some(aria_core::NowItem::Track(track)) = &playback.state.item else {
                return None;
            };
            track.artists.first().cloned()
        };
        let artist = if spotify {
            first_artist().unwrap_or_else(|| now.artist.clone())
        } else {
            now.artist.clone()
        };
        let request = aria_core::lyrics_service::LyricsRequest {
            track: aria_core::lyrics_service::LyricsTrack {
                identity: now.identity.clone(),
                path: (!spotify).then(|| std::path::PathBuf::from(&now.identity)),
                query: aria_lyrics::Query {
                    title: now.title.clone(),
                    artist,
                    album: now.album.clone(),
                    duration_s: now.duration_ms.map(|ms| (ms + 500) / 1000),
                },
            },
            online,
        };
        if let Some(service) = &self.lyrics.service {
            service.ask(request);
        }
        self.lyrics.asked = Some((now.identity, online));
        self.lyrics.state = None;
    }

    fn lyrics_action(&mut self, ctx: &egui::Context, action: LyricsAction) {
        match action {
            LyricsAction::Seek(at_ms) => {
                self.settle_until = ctx.input(|input| input.time) + SETTLE_FOR;
                if self.spotify.active == aria_core::event::ActivePlayer::Spotify {
                    self.send(Command::Spotify(SpotifyRequest::Seek(at_ms)));
                } else {
                    self.send(Command::Seek(at_ms));
                }
            }
            LyricsAction::AllowOnline => {
                let mut settings = self.settings.clone();
                settings.lyrics_online = true;
                self.update_settings(ctx, settings);
            }
            LyricsAction::Retry => self.lyrics.asked = None,
        }
    }

    /// The queue button: back to the queue if the panel shows the lyrics, else open or close.
    fn toggle_queue(&mut self, ctx: &egui::Context) {
        if self.settings.right_panel_open && self.panel_lyrics {
            self.panel_lyrics = false;
        } else {
            self.toggle_right_panel(ctx);
        }
    }

    /// The lyrics button: closes the panel if it shows the lyrics, else opens it on them.
    fn toggle_lyrics(&mut self, ctx: &egui::Context) {
        if self.settings.right_panel_open && self.panel_lyrics {
            self.toggle_right_panel(ctx);
            return;
        }
        self.panel_lyrics = true;
        if !self.settings.right_panel_open {
            self.toggle_right_panel(ctx);
        }
    }

    /// Tells a new track with a system notification while Aria is in the background ("Notify
    /// when the track changes"), and brings the window back when one is clicked.
    fn run_track_notes(&mut self, ctx: &egui::Context, at: Instant) {
        let clicked = self
            .deps
            .notifications
            .as_ref()
            .and_then(|notifications| notifications.clicks.as_ref())
            .is_some_and(|clicks| clicks.try_iter().count() > 0);
        if clicked {
            self.show_main_window(ctx);
        }
        let background = self.settings.notify_track_change
            && self.deps.notifications.is_some()
            && self.in_background(ctx);
        let now = self.now_playing();
        let note = self.track_watch.step(now.as_ref(), background, at);
        if let Some(due) = self.track_watch.due_in(at) {
            ctx.request_repaint_after(due);
        }
        let (Some(note), Some(notifications)) = (note, &mut self.deps.notifications) else {
            return;
        };
        match notifications.show.show(&note) {
            Ok(()) => self.track_note_failed = false,
            Err(error) => {
                if !self.track_note_failed {
                    tracing::warn!(%error, "a track notification could not be shown");
                }
                self.track_note_failed = true;
            }
        }
    }

    /// Aria is in the background: its window hidden, minimized or not focused, and the
    /// mini-player (which shows the track) not open.
    fn in_background(&self, ctx: &egui::Context) -> bool {
        if self.mini.is_open() {
            return false;
        }
        let (minimized, focused) = ctx.input(|i| (i.viewport().minimized, i.viewport().focused));
        self.hidden || minimized == Some(true) || focused == Some(false)
    }

    /// Applies "Start with the system" at the first frame (so the entry follows Aria if it
    /// moved) and whenever the setting changes. A failure is told once and tried again at the
    /// next start or change.
    fn run_autostart(&mut self, ctx: &egui::Context) {
        let want = self.settings.start_with_system;
        if self.autostart_applied == Some(want) {
            return;
        }
        self.autostart_applied = Some(want);
        let Some(apply) = &mut self.deps.autostart else {
            return;
        };
        if let Err(error) = apply(want) {
            tracing::warn!(%error, want, "the startup entry could not be changed");
            self.notify(
                ctx,
                Notice::new(NoticeLevel::Error, "notice-autostart-failed"),
            );
        }
    }

    /// Makes the tray icon once, acts on its clicks, hides the window for "Minimize to tray"
    /// and "Close to tray", and tells the tray what changed.
    fn run_tray(&mut self, ctx: &egui::Context) {
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if self.tray.is_none()
            && !self.tray_failed
            && let Some(factory) = &self.deps.tray
        {
            let (events_tx, events) = std::sync::mpsc::channel();
            let state = self.tray_state(minimized);
            match factory(events_tx, ctx.clone(), &state) {
                Ok(tray) => {
                    self.tray = Some(tray);
                    self.tray_events = Some(events);
                    self.tray_sent = Some(state);
                }
                Err(error) => {
                    tracing::warn!(%error, "the tray icon is not available");
                    self.tray_failed = true;
                }
            }
        }
        if self.hidden && !self.can_hide() {
            // Started hidden at login, but nothing here could bring the window back: it
            // appears, minimized.
            for command in [
                egui::ViewportCommand::Visible(true),
                egui::ViewportCommand::Minimized(true),
            ] {
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, command);
            }
            self.hidden = false;
            self.hide_on_start = false;
        }
        if self.tray.is_none() {
            return;
        }
        if mem::take(&mut self.hide_on_start) && self.hidden {
            // A login start: back into the tray after eframe's first frame showed the window.
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::Visible(false),
            );
        }
        let events: Vec<_> = self
            .tray_events
            .as_ref()
            .map(|events| events.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            self.tray_action(ctx, event, minimized);
        }
        let minimized_now = minimized && !self.was_minimized;
        if minimized_now && !self.hidden && self.settings.minimize_to_tray && self.can_hide() {
            self.hide_main_window(ctx);
        }
        self.was_minimized = minimized;
        let close = ctx.input(|i| i.viewport().close_requested());
        if close && self.settings.close_to_tray && !self.quitting && self.can_hide() {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::CancelClose);
            self.hide_main_window(ctx);
        }
        let state = self.tray_state(minimized);
        if self.tray_sent.as_ref() != Some(&state) {
            if let Some(tray) = &mut self.tray {
                tray.update(&state);
            }
            self.tray_sent = Some(state);
        }
    }

    /// Whether the main window may be hidden: only with a tray icon to bring it back, where
    /// hiding works at all (not on Wayland), and where starting Aria again can show it.
    fn can_hide(&self) -> bool {
        self.tray.is_some() && !self.cannot_hide && self.can_relaunch
    }

    /// What the tray shows now.
    fn tray_state(&self, minimized: bool) -> crate::tray::TrayState {
        let now = self.now_playing();
        crate::tray::TrayState {
            window_shown: !(minimized || self.hidden),
            playing: now.as_ref().is_some_and(|now| now.playing),
            tooltip: crate::tray::tooltip(now.as_ref()),
            labels: crate::tray::TrayLabels::new(&self.localizer),
        }
    }

    fn tray_action(&mut self, ctx: &egui::Context, event: crate::tray::TrayEvent, minimized: bool) {
        use crate::tray::TrayEvent;
        match event {
            TrayEvent::Toggle => {
                if self.hidden || minimized {
                    self.show_main_window(ctx);
                } else if self.can_hide() {
                    self.hide_main_window(ctx);
                } else {
                    ctx.send_viewport_cmd_to(
                        egui::ViewportId::ROOT,
                        egui::ViewportCommand::Minimized(true),
                    );
                }
            }
            TrayEvent::TogglePlay => self.send(Command::TogglePlay),
            TrayEvent::Next => self.send(Command::Next),
            TrayEvent::Previous => self.send(Command::Previous),
            TrayEvent::Quit => self.quit(ctx),
            TrayEvent::Popup { click, icon } => {
                let point = |x: i32, y: i32| egui::pos2(x as f32, y as f32);
                let [left, top, right, bottom] = icon;
                self.tray_popup.open(
                    point(click[0], click[1]),
                    egui::Rect::from_min_max(point(left, top), point(right, bottom)),
                );
                // Windows draws nothing for a minimized window: ask for this frame.
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::ROOT,
                    egui::ViewportCommand::RequestPaintWhileHidden,
                );
                ctx.request_repaint();
            }
        }
    }

    /// Hides the main window to the tray: off the taskbar and Alt+Tab. Only while there is a
    /// tray to bring it back.
    fn hide_main_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Visible(false),
        );
        self.hidden = true;
    }

    /// Shows the main window, restored and in front, from the tray or minimized.
    fn show_main_window(&mut self, ctx: &egui::Context) {
        for command in [
            egui::ViewportCommand::Visible(true),
            egui::ViewportCommand::Minimized(false),
            egui::ViewportCommand::Focus,
        ] {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, command);
        }
        self.hidden = false;
    }

    /// Closes Aria for real, whatever "Close to tray" says.
    fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
    }

    /// Makes or drops the system's media controls as the setting says, acts on what they asked,
    /// and tells them what plays now.
    fn run_media_controls(&mut self, ctx: &egui::Context) {
        if !self.settings.media_controls {
            // Events still queued are dropped with their receiver, unread.
            self.media = None;
            self.media_events = None;
            self.media_failed = false;
            return;
        }
        if self.media.is_none() && !self.media_failed {
            // Windows ties the controls to the window: wait for its handle.
            if cfg!(windows) && self.window_handle.is_none() {
                return;
            }
            let Some(factory) = &self.deps.media else {
                return;
            };
            let (events_tx, events) = std::sync::mpsc::channel();
            match factory(self.window_handle, events_tx, ctx.clone()) {
                Ok(backend) => {
                    self.media = Some(crate::media_controls::MediaSync::new(backend));
                    self.media_events = Some(events);
                }
                Err(error) => {
                    tracing::warn!(%error, "the system's media controls are not available");
                    self.media_failed = true;
                    return;
                }
            }
        }
        let now = self.now_playing();
        let events: Vec<_> = self
            .media_events
            .as_ref()
            .map(|events| events.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            if let Some(action) = crate::media_controls::action_for(event, now.as_ref()) {
                self.media_action(ctx, action);
            }
        }
        if let Some(media) = &mut self.media {
            media.sync(now.as_ref(), Instant::now());
        }
        self.refresh_spotify_while_minimized(ctx, now.as_ref());
    }

    /// While the window is minimized the backend stops polling Spotify, yet the system's media
    /// controls still show it and track notifications tell its changes: ask now and then, and
    /// when the track should have ended.
    fn refresh_spotify_while_minimized(
        &mut self,
        ctx: &egui::Context,
        now: Option<&crate::media_controls::NowPlaying>,
    ) {
        const PERIOD: Duration = Duration::from_secs(15);
        let spotify = self.spotify.active == aria_core::event::ActivePlayer::Spotify;
        // The media controls show what plays, and track notifications tell when it changes.
        let watching = self.media.is_some()
            || (self.settings.notify_track_change && self.deps.notifications.is_some());
        if !watching || self.window_shown != Some(false) || !spotify {
            self.spotify_refreshed_at = None;
            return;
        }
        let at = Instant::now();
        let due = self
            .spotify_refreshed_at
            .is_none_or(|last| at.saturating_duration_since(last) >= PERIOD);
        let ended = now
            .filter(|now| now.playing && now.duration_ms.is_some_and(|end| now.position_ms >= end));
        let ended =
            ended.filter(|now| self.spotify_end_asked.as_deref() != Some(now.identity.as_str()));
        if due || ended.is_some() {
            self.send(Command::Spotify(SpotifyRequest::Refresh));
            self.spotify_refreshed_at = Some(at);
            if let Some(ended) = ended {
                self.spotify_end_asked = Some(ended.identity.clone());
            }
        }
        ctx.request_repaint_after(PERIOD);
    }

    fn media_action(&mut self, ctx: &egui::Context, action: crate::media_controls::MediaAction) {
        use crate::media_controls::MediaAction;
        match action {
            MediaAction::TogglePlay => self.send(Command::TogglePlay),
            MediaAction::Next => self.send(Command::Next),
            MediaAction::Previous => self.send(Command::Previous),
            MediaAction::SeekTo(position_ms) => self.send(Command::Seek(position_ms)),
            MediaAction::SetVolume(volume) => {
                let mut settings = self.settings.clone();
                settings.volume = volume;
                self.update_settings(ctx, settings);
            }
            MediaAction::Raise => self.show_main_window(ctx),
        }
    }

    /// What plays now, as the player bar shows it: Spotify while the bar shows Spotify,
    /// otherwise the loaded local track.
    fn now_playing(&self) -> Option<crate::media_controls::NowPlaying> {
        use crate::media_controls::NowPlaying;
        if self.spotify.active == aria_core::event::ActivePlayer::Spotify {
            let playback = self.spotify.playback.as_ref()?;
            let state = &playback.state;
            let Some(aria_core::NowItem::Track(track)) = &state.item else {
                return None;
            };
            let since = if state.playing {
                u64::try_from(playback.at.elapsed().as_millis()).unwrap_or(u64::MAX)
            } else {
                0
            };
            let duration_ms = (track.duration_ms > 0).then_some(track.duration_ms);
            let position_ms = state.progress_ms.saturating_add(since);
            return Some(NowPlaying {
                identity: track.uri.clone().unwrap_or_else(|| track.name.clone()),
                title: track.name.clone(),
                artist: track.artists.join(", "),
                album: (!track.album.is_empty()).then(|| track.album.clone()),
                duration_ms,
                cover_url: track
                    .image_large
                    .clone()
                    .or_else(|| track.image.clone())
                    .filter(|url| url.starts_with("https://")),
                position_ms: duration_ms.map_or(position_ms, |end| position_ms.min(end)),
                playing: state.playing,
            });
        }
        let id = self.player.current?;
        let track = self.playing_snapshot().track(id)?;
        let reading = self.clock.as_ref().map(|clock| clock.read());
        let (position_ms, playing) = match reading {
            Some(reading) if reading.token == self.player.token && reading.token != 0 => {
                (reading.position_ms, reading.playing)
            }
            _ => (0, self.player.playing),
        };
        let cover_url = track.artwork.as_ref().and_then(|artwork| {
            let file = self
                .deps
                .paths
                .as_ref()?
                .cache_dir
                .join("artwork")
                .join(format!("{}.jpg", artwork.0));
            file.is_file()
                .then(|| crate::media_controls::cover_file_url(&file))
        });
        Some(NowPlaying {
            identity: track.path.to_string_lossy().into_owned(),
            title: track.title.clone(),
            artist: track.artist.as_deref().unwrap_or_default().to_owned(),
            album: track.album.as_deref().map(str::to_owned),
            duration_ms: (self.player.duration_ms > 0).then_some(self.player.duration_ms),
            cover_url,
            position_ms,
            playing,
        })
    }

    /// Tells the backend when the window is minimized or shown again, so Spotify is not polled
    /// while nobody can see it. The first frame tells it the window is shown.
    fn tell_window_shown(&mut self, ctx: &egui::Context) {
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        // The mini-player shows what plays while the main window is minimized or in the tray.
        let shown = !(minimized || self.hidden) || self.mini.is_open();
        if self.window_shown != Some(shown) {
            self.window_shown = Some(shown);
            self.send(Command::WindowShown(shown));
        }
    }

    /// Opens what was dropped on the window this frame, in the order dropped: files play, and
    /// folders are added to the library.
    fn open_dropped(&mut self, ctx: &egui::Context) {
        let paths: Vec<std::path::PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .filter(|path| !path.as_os_str().is_empty())
                .collect()
        });
        if !paths.is_empty() {
            self.send(Command::OpenPaths(paths));
        }
    }

    /// While files are held over the window, says what dropping them does.
    fn show_drop_hint(&self, ctx: &egui::Context, p: &Palette) {
        if ctx.input(|input| input.raw.hovered_files.is_empty()) {
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("aria_drop_hint"),
        ));
        painter.rect_filled(screen, 0.0, p.bg.gamma_multiply(0.85));
        painter.text(
            screen.center(),
            egui::Align2::CENTER_CENTER,
            self.localizer.tr("drop-hint"),
            egui::TextStyle::Heading.resolve(&ctx.global_style()),
            p.text,
        );
    }

    fn show_right_panel(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        if self.panel_lyrics {
            let now = self.now_playing();
            let view = LyricsView {
                playing_something: now.is_some(),
                state: self.lyrics.state.as_ref(),
                position_ms: now.as_ref().map_or(0, |now| now.position_ms),
                playing: now.as_ref().is_some_and(|now| now.playing),
            };
            let actions = lyrics_panel::show(
                ui,
                &self.localizer,
                palette,
                self.settings.right_panel_open,
                &view,
            );
            let ctx = ui.ctx().clone();
            for action in actions {
                self.lyrics_action(&ctx, action);
            }
            return;
        }
        let mut queue = QueuePanel {
            view: &self.player,
            snapshot: if self.opened.is_empty() {
                &self.library.snapshot
            } else {
                &self.playing
            },
            artwork: self.artwork.as_mut(),
        };
        let actions = right_panel::show(
            ui,
            &self.localizer,
            palette,
            self.settings.right_panel_open,
            &mut queue,
        );
        for action in actions {
            self.send(match action {
                QueueAction::Remove(index) => Command::RemoveFromQueue(index),
                QueueAction::Move { from, to } => Command::MoveInQueue { from, to },
                QueueAction::Clear => Command::ClearQueue,
                QueueAction::Shuffle => Command::ShuffleQueue,
                QueueAction::Play { at, track } => Command::JumpInQueue { at, track },
            });
        }
    }

    /// Starts the cover textures once, if there is a cache folder, and uploads what the worker
    /// has decoded.
    fn poll_artwork(&mut self, ctx: &egui::Context) {
        if !self.artwork_started {
            self.artwork_started = true;
            self.artwork = self
                .deps
                .paths
                .as_ref()
                .map(|paths| ArtworkTextures::new(paths.cache_dir.join("artwork"), ctx));
        }
        if let Some(artwork) = &mut self.artwork {
            artwork.poll();
        }
    }

    fn show_player_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, palette: &Palette) {
        let now = NowPlaying::of(&self.player, self.playing_snapshot(), &self.localizer);
        let position_ms = self.clock.as_ref().map_or(0, |clock| {
            player_bar::position_ms(clock.read(), &self.player)
        });
        // The bar shows Spotify even while Spotify plays nothing: its controls then wait.
        let idle = aria_core::spotify_service::SpotifyPlayback {
            state: aria_core::PlaybackState {
                device: None,
                item: None,
                progress_ms: 0,
                playing: false,
                shuffle: false,
                repeat: aria_core::RepeatState::Off,
            },
            at: std::time::Instant::now(),
        };
        let spotify = (self.spotify.active == ActivePlayer::Spotify)
            .then(|| self.spotify.playback.as_deref().unwrap_or(&idle));
        let mut bar = PlayerBar {
            tr: &self.localizer,
            palette,
            view: &self.player,
            now: now.as_ref(),
            position_ms,
            settings: &self.settings,
            queue_open: self.settings.right_panel_open && !self.panel_lyrics,
            lyrics_open: self.settings.right_panel_open && self.panel_lyrics,
            mini_open: self.mini.is_open(),
            artwork: self.artwork.as_mut(),
            collections: &self.collections,
            spotify,
            spotify_devices: self
                .spotify
                .signed_in()
                .then_some(self.spotify.devices.as_slice()),
            covers: Some(&mut self.covers),
            spotify_ui: Some(&self.spotify),
        };
        let actions = player_bar::show(ui, &mut bar);
        let now = ctx.input(|input| input.time);
        let moves_position = |action: &PlayerAction| {
            matches!(
                action,
                PlayerAction::Seek(_)
                    | PlayerAction::Previous
                    | PlayerAction::Next
                    | PlayerAction::TogglePlay
                    | PlayerAction::Spotify(
                        SpotifyRequest::Seek(_)
                            | SpotifyRequest::Previous
                            | SpotifyRequest::Next
                            | SpotifyRequest::TogglePlay
                    )
            )
        };
        if actions.iter().any(moves_position) {
            self.settle_until = now + SETTLE_FOR;
        }
        for action in actions {
            self.handle_player_action(ctx, action);
        }
        if now < self.settle_until {
            ctx.request_repaint_after(SETTLE_REPAINT);
        }
    }

    /// Opens or closes the full-screen record; opening it closes the mini-player.
    fn toggle_vinyl(&mut self, ctx: &egui::Context) {
        if !self.vinyl.is_open() && self.mini.is_open() {
            self.close_mini(ctx);
        }
        self.vinyl.toggle(ctx);
    }

    /// Opens or closes the mini-player; opening it closes the full-screen record.
    fn toggle_mini(&mut self, ctx: &egui::Context) {
        if self.mini.is_open() {
            self.close_mini(ctx);
            return;
        }
        if self.vinyl.is_open() {
            self.vinyl.close(ctx);
        }
        let saved = self.settings.mini_player;
        let move_to = saved
            .place
            .filter(|place| place_on_screen(*place, saved.size, &self.monitors));
        self.mini.open(move_to);
        self.mini_builder = None;
        self.mini_moved = None;
    }

    /// Closes the mini-player, saving where its window was.
    fn close_mini(&mut self, ctx: &egui::Context) {
        self.save_mini_place(ctx);
        self.mini.close();
        self.mini_builder = None;
    }

    /// The mini-player's window as it opens: its saved size, where the system puts it (it is
    /// then moved to its saved place, see [`MiniPlayer::open`]).
    fn mini_viewport(&self) -> egui::ViewportBuilder {
        let saved = self.settings.mini_player;
        let level = if saved.on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        egui::ViewportBuilder::default()
            .with_title(self.localizer.tr("mini-title"))
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size(saved.size)
            .with_min_inner_size([aria_core::settings::MINI_SIZE_MIN; 2])
            .with_max_inner_size([aria_core::settings::MINI_SIZE_MAX; 2])
            .with_taskbar(false)
            .with_window_level(level)
    }

    /// Draws the mini-player in its own window, with the player bar's data, and carries out
    /// what was done in it.
    fn show_mini(&mut self, ctx: &egui::Context, palette: &Palette) {
        if !self.mini.is_open() {
            return;
        }
        let builder = match &self.mini_builder {
            Some(builder) => builder.clone(),
            None => {
                let builder = self.mini_viewport();
                self.mini_builder = Some(builder.clone());
                builder
            }
        };
        let now = NowPlaying::of(&self.player, self.playing_snapshot(), &self.localizer);
        let local = self.player.current.and_then(|id| {
            self.playing_snapshot()
                .track(id)
                .map(|track| (id, track.path.clone()))
        });
        let position_ms = self.clock.as_ref().map_or(0, |clock| {
            player_bar::position_ms(clock.read(), &self.player)
        });
        let idle = aria_core::spotify_service::SpotifyPlayback {
            state: aria_core::PlaybackState {
                device: None,
                item: None,
                progress_ms: 0,
                playing: false,
                shuffle: false,
                repeat: aria_core::RepeatState::Off,
            },
            at: std::time::Instant::now(),
        };
        let spotify = (self.spotify.active == ActivePlayer::Spotify)
            .then(|| self.spotify.playback.as_deref().unwrap_or(&idle));
        let on_top = self.settings.mini_player.on_top;
        let actions = {
            let mut bar = PlayerBar {
                tr: &self.localizer,
                palette,
                view: &self.player,
                now: now.as_ref(),
                position_ms,
                settings: &self.settings,
                queue_open: self.settings.right_panel_open && !self.panel_lyrics,
                lyrics_open: self.settings.right_panel_open && self.panel_lyrics,
                mini_open: true,
                artwork: self.artwork.as_mut(),
                collections: &self.collections,
                spotify,
                spotify_devices: None,
                covers: Some(&mut self.covers),
                spotify_ui: Some(&self.spotify),
            };
            let mini = &mut self.mini;
            ctx.show_viewport_immediate(mini::viewport_id(), builder, |ui, class| {
                let input = MiniInput {
                    local: local.as_ref().map(|(id, path)| (*id, path.as_path())),
                    on_top,
                    own_window: !matches!(class, egui::ViewportClass::EmbeddedWindow),
                };
                mini.show(ui, &mut bar, &input)
            })
        };
        for action in actions {
            self.handle_mini_action(ctx, action);
        }
        self.track_mini_window(ctx);
    }

    fn handle_mini_action(&mut self, ctx: &egui::Context, action: MiniAction) {
        match action {
            MiniAction::Player(action) => self.handle_player_action(ctx, action),
            MiniAction::Close => self.close_mini(ctx),
            MiniAction::ShowMain => {
                self.show_main_window(ctx);
                self.main_window_asked += 1;
            }
            MiniAction::SetOnTop(on) => {
                let mut settings = self.settings.clone();
                settings.mini_player.on_top = on;
                self.update_settings(ctx, settings);
                let level = if on {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                };
                if let Some(builder) = self.mini_builder.take() {
                    self.mini_builder = Some(builder.with_window_level(level));
                }
                ctx.send_viewport_cmd_to(
                    mini::viewport_id(),
                    egui::ViewportCommand::WindowLevel(level),
                );
            }
        }
    }

    /// Notes a new place or size of the mini-player's window, and saves it once it has been
    /// still for a second: a drag is not written to disk at every step.
    fn track_mini_window(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some(spot) = self.mini.window_spot() {
            let saved = self.settings.mini_player;
            let is_saved = saved.place == Some(spot.place) && saved.size == spot.size;
            match self.mini_moved {
                Some((moved, _)) if moved == spot => {}
                _ if is_saved => self.mini_moved = None,
                _ => self.mini_moved = Some((spot, now)),
            }
        }
        if let Some((_, at)) = self.mini_moved {
            let waited = now - at;
            if waited >= MINI_SAVE_AFTER {
                self.save_mini_place(ctx);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    MINI_SAVE_AFTER - waited,
                ));
            }
        }
    }

    /// Saves the mini-player's window place and size, if they changed.
    fn save_mini_place(&mut self, ctx: &egui::Context) {
        if let Some((spot, _)) = self.mini_moved.take() {
            let mut settings = self.settings.clone();
            settings.mini_player.place = Some(spot.place);
            settings.mini_player.size = spot.size;
            self.update_settings(ctx, settings);
        }
    }

    /// Looks at the monitors every few seconds, for the mini-player's saved place.
    fn refresh_monitors(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let now = ctx.input(|i| i.time);
        if self.monitors_at.is_some_and(|at| now - at < MONITORS_EVERY) {
            return;
        }
        self.monitors_at = Some(now);
        let Some(window) = frame.winit_window() else {
            return;
        };
        self.monitors = window
            .available_monitors()
            .map(|monitor| {
                let (at, size) = (monitor.position(), monitor.size());
                egui::Rect::from_min_size(
                    egui::pos2(at.x as f32, at.y as f32),
                    egui::vec2(size.width as f32, size.height as f32),
                )
            })
            .collect();
    }

    /// Draws the full-screen record, with the player bar's own controls.
    fn show_vinyl(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, palette: &Palette) {
        let now = NowPlaying::of(&self.player, self.playing_snapshot(), &self.localizer);
        let local = self.player.current.and_then(|id| {
            self.playing_snapshot()
                .track(id)
                .map(|track| (id, track.path.clone()))
        });
        let position_ms = self.clock.as_ref().map_or(0, |clock| {
            player_bar::position_ms(clock.read(), &self.player)
        });
        let idle = aria_core::spotify_service::SpotifyPlayback {
            state: aria_core::PlaybackState {
                device: None,
                item: None,
                progress_ms: 0,
                playing: false,
                shuffle: false,
                repeat: aria_core::RepeatState::Off,
            },
            at: std::time::Instant::now(),
        };
        let spotify = (self.spotify.active == ActivePlayer::Spotify)
            .then(|| self.spotify.playback.as_deref().unwrap_or(&idle));
        // Not asked for at all when it stays off the record, so the pages keep theirs.
        let backdrop = if self.settings.background_full_screen {
            let file = self.background_file();
            self.backdrop.texture(ctx, file.as_deref()).cloned()
        } else {
            None
        };
        let backdrop_dim = self.settings.background_dim;
        let show_bars = self.settings.visualizer && self.spotify.active != ActivePlayer::Spotify;
        let lyrics_position = self.now_playing().map_or(0, |now| now.position_ms);
        let now_s = ctx.input(|input| input.time);
        if show_bars && let Some(scope) = &self.deps.scope {
            self.visualizer.update(scope, now_s);
        }
        let user_vinyl = self.settings.user_vinyls.get(self.settings.user_vinyl);
        let vinyl_picture = self.vinyl_picture_file();
        let custom = user_vinyl.and_then(|v| {
            use crate::ui::vinyl::{CustomLook, CustomVinyl};
            let look = match crate::ui::vinyl::finish::drawn(v) {
                Some((finish, colours)) => CustomLook::Drawn(finish, colours),
                None => CustomLook::Picture(vinyl_picture.as_deref()?),
            };
            Some(CustomVinyl {
                name: &v.name,
                look,
            })
        });
        let input = VinylInput {
            custom,
            finish: self.settings.vinyl_finish,
            rpm: self.settings.vinyl_rpm,
            dark: ctx.theme() == egui::Theme::Dark,
            local: local.as_ref().map(|(id, path)| (*id, path.as_path())),
            spectrum: (show_bars && self.deps.scope.is_some())
                .then_some(self.visualizer.levels.as_slice()),
            backdrop: backdrop.as_ref().map(|texture| (texture, backdrop_dim)),
            lyrics: self
                .settings
                .vinyl_lyrics
                .then_some(crate::ui::vinyl::lyrics::VinylLyrics {
                    state: self.lyrics.state.as_ref(),
                    // Spotify's position while the bar shows Spotify, the engine's otherwise.
                    position_ms: if self.spotify.active == ActivePlayer::Spotify {
                        lyrics_position
                    } else {
                        position_ms
                    },
                }),
        };
        let actions = {
            let mut bar = PlayerBar {
                tr: &self.localizer,
                palette,
                view: &self.player,
                now: now.as_ref(),
                position_ms,
                settings: &self.settings,
                queue_open: self.settings.right_panel_open && !self.panel_lyrics,
                lyrics_open: self.settings.right_panel_open && self.panel_lyrics,
                mini_open: false,
                artwork: self.artwork.as_mut(),
                collections: &self.collections,
                spotify,
                spotify_devices: self
                    .spotify
                    .signed_in()
                    .then_some(self.spotify.devices.as_slice()),
                covers: Some(&mut self.covers),
                spotify_ui: Some(&self.spotify),
            };
            let vinyl = &mut self.vinyl;
            egui::CentralPanel::default()
                .frame(Frame::NONE)
                .show(ui, |ui| vinyl.show(ui, &mut bar, &input))
                .inner
        };
        for action in actions {
            match action {
                VinylAction::Close | VinylAction::Player(PlayerAction::ToggleFullScreen) => {
                    self.vinyl.close(ctx);
                }
                VinylAction::Player(action) => self.handle_player_action(ctx, action),
                VinylAction::SetFinish(finish) => {
                    let mut settings = self.settings.clone();
                    settings.vinyl_finish = finish;
                    self.update_settings(ctx, settings);
                }
                VinylAction::SetRpm(rpm) => {
                    let mut settings = self.settings.clone();
                    settings.vinyl_rpm = rpm;
                    self.update_settings(ctx, settings);
                }
                VinylAction::ToggleLyrics => {
                    let mut settings = self.settings.clone();
                    settings.vinyl_lyrics = !settings.vinyl_lyrics;
                    self.update_settings(ctx, settings);
                }
                VinylAction::Lyrics(click) => {
                    use crate::ui::vinyl::lyrics::LyricsClick;
                    self.lyrics_action(
                        ctx,
                        match click {
                            LyricsClick::Seek(at_ms) => LyricsAction::Seek(at_ms),
                            LyricsClick::AllowOnline => LyricsAction::AllowOnline,
                            LyricsClick::Retry => LyricsAction::Retry,
                        },
                    );
                }
            }
        }
    }

    fn handle_player_action(&mut self, ctx: &egui::Context, action: PlayerAction) {
        let mut settings = self.settings.clone();
        match action {
            PlayerAction::ToggleFullScreen => return self.toggle_vinyl(ctx),
            PlayerAction::ToggleMiniPlayer => return self.toggle_mini(ctx),
            PlayerAction::TogglePlay => return self.send(Command::TogglePlay),
            PlayerAction::Next => return self.send(Command::Next),
            PlayerAction::Previous => return self.send(Command::Previous),
            PlayerAction::Seek(position_ms) => return self.send(Command::Seek(position_ms)),
            PlayerAction::ToggleQueue => return self.toggle_queue(ctx),
            PlayerAction::ToggleLyrics => return self.toggle_lyrics(ctx),
            PlayerAction::ToggleMicrophone => return self.send(Command::ToggleMicrophone),
            PlayerAction::SetSleepTimer(timer) => {
                return self.send(Command::SetSleepTimer(timer));
            }
            PlayerAction::SetFavorite { track, favorite } => {
                return self.send(Command::SetFavorite { track, favorite });
            }
            PlayerAction::Spotify(request) => return self.send(Command::Spotify(request)),
            PlayerAction::SpotifyDevice(id) => {
                return self.send(Command::Spotify(SpotifyRequest::Device(id)));
            }
            PlayerAction::SetVolume(volume) => {
                settings.volume = volume;
                // Raising the volume is asking to hear it.
                if volume > 0.0 {
                    settings.muted = false;
                }
            }
            PlayerAction::ToggleMute => settings.muted = !settings.muted,
            PlayerAction::ToggleShuffle => settings.shuffle = !settings.shuffle,
            PlayerAction::CycleRepeat => {
                settings.repeat = match settings.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
            }
        }
        self.update_settings(ctx, settings);
    }

    /// Installs the fonts on the first frame and applies the visuals when they changed.
    fn prepare_style(&mut self, ui: &mut egui::Ui) {
        if !self.fonts_installed {
            // No text has been laid out this pass yet, so the fonts apply right away.
            fonts::install(ui.ctx());
            self.fonts_installed = true;
        }
        if self.style_dirty {
            visuals::apply(ui.ctx(), &self.settings);
            // The root `Ui` copied the old style when the pass began.
            ui.reset_style();
            self.style_dirty = false;
        }
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        let events = match &self.deps.backend {
            Some(backend) => backend.drain(),
            None => return,
        };
        for event in events {
            self.handle_event(ctx, event);
        }
    }

    /// The snapshot the player bar and the queue name tracks from: the library's, with the tracks
    /// opened from outside it.
    fn playing_snapshot(&self) -> &LibrarySnapshot {
        if self.opened.is_empty() {
            &self.library.snapshot
        } else {
            &self.playing
        }
    }

    /// Rebuilds [`Self::playing`], once something has been opened: a copy of the library's
    /// snapshot with the opened tracks added, which sort first by their negative ids.
    fn rebuild_playing(&mut self) {
        if self.opened.is_empty() {
            return;
        }
        let mut playing = (*self.library.snapshot).clone();
        playing.tracks.extend(self.opened.iter().cloned());
        playing.tracks.sort_by_key(|track| track.id);
        self.playing = Arc::new(playing);
    }

    /// Applies one event from the backend. [`Self::show`] does this for each event the backend
    /// has sent; tests call it to play the backend's part.
    pub fn handle_event(&mut self, ctx: &egui::Context, event: Event) {
        match event {
            Event::Notice(notice) => self.notify(ctx, notice),
            Event::SettingsReplaced(settings) => {
                if self.outstanding_resets > 0 {
                    self.outstanding_resets -= 1;
                    tracing::debug!("the backend confirmed a reset");
                } else {
                    self.apply_settings(ctx, *settings);
                }
            }
            Event::SettingsSaved => tracing::trace!("settings saved"),
            Event::LibraryUpdated(snapshot) => {
                self.library.snapshot = snapshot;
                self.rebuild_playing();
            }
            Event::Opened(opened) => {
                self.opened = opened;
                self.rebuild_playing();
            }
            Event::Collections(collections) => self.collections = collections,
            Event::Soundboard(soundboard) => {
                self.soundboard = soundboard;
                self.hotkeys_dirty = true;
            }
            Event::ScanProgress(scan) => {
                // Covers that were missing may have been written by the scan that just ended;
                // between snapshots, a missing cover stays missing.
                let finished = self.library.scan.is_some() && scan.is_none();
                self.library.scan = scan;
                if finished && let Some(artwork) = &mut self.artwork {
                    artwork.retry_failed();
                }
            }
            Event::Player(player) => {
                self.library.current = player.current;
                self.player = player;
            }
            Event::OutputDevices(devices) => self.devices = devices,
            Event::InputDevices(devices) => self.input_devices = devices,
            Event::ActivePlayer(active) => self.spotify.active = active,
            Event::Spotify(SpotifyEvent::Notice(notice)) => self.notify(ctx, notice),
            Event::Spotify(SpotifyEvent::Cover(cover)) => self.covers.insert(ctx, &cover),
            Event::Spotify(event) => {
                if let SpotifyEvent::Account(SpotifyAccount::SignedOut { .. }) = &event {
                    self.covers.clear();
                }
                self.spotify.apply(event);
            }
            Event::Update(event) => self.update_event(ctx, event),
        }
    }

    fn update_event(&mut self, ctx: &egui::Context, event: UpdateEvent) {
        match event {
            UpdateEvent::Status(status) => self.update = status,
            UpdateEvent::Checked(at) => {
                let mut settings = self.settings.clone();
                settings.update_checked_at = Some(at);
                self.update_settings(ctx, settings);
            }
            UpdateEvent::Install(installer) => {
                // Aria closes as on any quit, saving everything; `on_exit` starts the installer.
                self.install_on_exit = Some(installer);
                self.quit(ctx);
            }
            UpdateEvent::Notice(notice) => self.notify(ctx, notice),
        }
    }

    /// Shows `notice` as a toast from now on.
    fn notify(&mut self, ctx: &egui::Context, notice: Notice) {
        self.toasts.push(notice, ctx.input(|i| i.time));
    }

    /// Turns folders that failed to open since the last frame into a toast.
    fn collect_folder_failures(&mut self, ctx: &egui::Context) {
        if self.folders.failures() > 0 {
            self.notify(ctx, OPEN_FOLDER_FAILED);
        }
    }

    /// Adds the folder the user chose in the dialog, if one was chosen since the last frame.
    fn collect_picked_folder(&mut self) {
        if let Some(folder) = self.picker.picked() {
            self.send(Command::AddFolder(folder));
        }
        if let Some(folder) = self.backup_picker.picked() {
            self.send(Command::BackUp(folder));
        }
        if let Some(folder) = self.restore_picker.picked() {
            self.send(Command::Restore(folder));
        }
        if let Some(file) = self.import_picker.picked() {
            self.send(Command::ImportPlaylist(file));
        }
        if let Some(to) = self.export_picker.picked()
            && let Some(id) = self.exporting.take()
        {
            self.send(Command::ExportPlaylist { id, to });
        }
    }

    /// Adds the sound files the user chose in the dialog, if some were chosen since the last
    /// frame.
    /// The folder pictures of the user's own are copied into.
    fn appearance_dir(&self) -> Option<std::path::PathBuf> {
        self.deps
            .paths
            .as_ref()
            .map(|paths| paths.data_dir.join("appearance"))
    }

    /// The background picture's file, if there is one.
    fn background_file(&self) -> Option<std::path::PathBuf> {
        let name = self.settings.background.as_ref()?;
        Some(self.appearance_dir()?.join(name))
    }

    /// The chosen vinyl's picture's file, while it wears one.
    fn vinyl_picture_file(&self) -> Option<std::path::PathBuf> {
        let vinyl = self.settings.user_vinyls.get(self.settings.user_vinyl)?;
        if vinyl.style != aria_core::settings::VinylStyle::Picture {
            return None;
        }
        Some(self.appearance_dir()?.join(vinyl.picture.as_ref()?))
    }

    /// Opens the picture dialog, for `purpose`.
    fn pick_image(&mut self, ctx: &egui::Context, purpose: PickFor) {
        if self.image_picker.is_open() {
            // The open dialog's picture goes where it was asked for.
            return;
        }
        self.picking_for = purpose;
        if let Err(err) = self.image_picker.start(ctx) {
            tracing::warn!(%err, "could not open the picture dialog");
        }
    }

    /// Copies a chosen picture into Aria's own folder, so it stays when the original moves,
    /// and makes it the background or the vinyl's picture. The picture it replaces is removed.
    fn collect_picked_image(&mut self, ctx: &egui::Context) {
        let Some(file) = self.image_picker.picked() else {
            return;
        };
        let purpose = self.picking_for.clone();
        let Some(dir) = self.appearance_dir() else {
            return;
        };
        let extension = file
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| crate::ui::backdrop::EXTENSIONS.contains(&e.as_str()));
        let Some(extension) = extension else {
            self.notify(
                ctx,
                Notice::new(NoticeLevel::Error, "notice-background-failed"),
            );
            return;
        };
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        let prefix = match purpose {
            PickFor::Background => "background",
            PickFor::Vinyl { .. } => "vinyl",
        };
        let name = format!("{prefix}-{stamp}.{extension}");
        let copied =
            std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&file, dir.join(&name)));
        if let Err(error) = copied {
            tracing::warn!(%error, "the background picture could not be copied");
            self.notify(
                ctx,
                Notice::new(NoticeLevel::Error, "notice-background-failed"),
            );
            return;
        }
        // The picture it replaces goes when the settings change.
        let mut settings = self.settings.clone();
        match purpose {
            PickFor::Background => settings.background = Some(name),
            PickFor::Vinyl {
                index,
                name: vinyl_name,
                picture,
            } => {
                let same = |v: &aria_core::settings::UserVinyl| {
                    v.name == vinyl_name && v.picture == picture
                };
                let found = settings
                    .user_vinyls
                    .get(index)
                    .filter(|v| same(v))
                    .map(|_| index)
                    .or_else(|| settings.user_vinyls.iter().position(same));
                let Some(vinyl) = found.and_then(|i| settings.user_vinyls.get_mut(i)) else {
                    // Deleted while the dialog was open.
                    let _ = std::fs::remove_file(dir.join(&name));
                    return;
                };
                vinyl.picture = Some(name);
            }
        }
        self.update_settings(ctx, settings);
    }

    /// Makes a scheme of the user's own from the Winamp skin chosen, if one was, named after its
    /// file, and chooses it.
    fn collect_picked_skin(&mut self, ctx: &egui::Context) {
        let Some(file) = self.skin_picker.picked() else {
            return;
        };
        let colours = match crate::skin::read(&file) {
            Ok(colours) => colours,
            Err(error) => {
                tracing::warn!(%error, "a Winamp skin could not be used");
                self.notify(ctx, Notice::new(NoticeLevel::Error, "notice-skin-failed"));
                return;
            }
        };
        let mut settings = self.settings.clone();
        if settings.user_schemes.len() >= aria_core::settings::USER_SCHEMES_MAX {
            return;
        }
        let name = file
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        settings
            .user_schemes
            .push(crate::skin::scheme(&colours, name));
        settings.user_scheme = settings.user_schemes.len() - 1;
        settings.scheme = aria_core::settings::Scheme::Custom;
        self.update_settings(ctx, settings);
    }

    fn collect_picked_sounds(&mut self) {
        if let Some(files) = self.sound_picker.picked() {
            self.send(Command::AddSounds(files));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.modal_open() {
            // The dialog is modal: nothing behind it changes until it is closed.
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let shortcuts = ctx.input_mut(|input| read_shortcuts(input, typing));
        if shortcuts.toggle_play {
            self.settle_until = ctx.input(|input| input.time) + SETTLE_FOR;
            self.send(Command::TogglePlay);
        }
        if shortcuts.toggle_full_screen {
            self.toggle_vinyl(ctx);
        }
        if self.vinyl.is_open() {
            // Esc closes the finish panel first, then the mode; page shortcuts are off.
            if shortcuts.escape && !self.vinyl.escape() {
                self.vinyl.close(ctx);
            }
            return;
        }
        if shortcuts.toggle_right_panel {
            self.toggle_right_panel(ctx);
        }
        if let Some(route) = shortcuts.jump {
            self.history.navigate(route);
        }
        if shortcuts.back {
            self.history.back();
        }
        if shortcuts.forward {
            self.history.forward();
        }
    }

    fn show_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, palette: &Palette) {
        // A window narrower than the saved width squeezes the panel, and egui then remembers
        // the squeezed width. Restore the saved one once there is room again.
        let squeezed = ui.available_width() < self.settings.sidebar_width;
        if self.sidebar_squeezed && !squeezed {
            self.sidebar_width_dirty = true;
        }
        self.sidebar_squeezed = squeezed;

        let output = sidebar::show(
            ui,
            &self.localizer,
            palette,
            &self.history,
            self.settings.sidebar_width,
            mem::take(&mut self.sidebar_width_dirty),
            &self.update,
        );
        match output.action {
            Some(SidebarAction::Navigate(route)) => self.history.navigate(route),
            Some(SidebarAction::Back) => {
                self.history.back();
            }
            Some(SidebarAction::Forward) => {
                self.history.forward();
            }
            Some(SidebarAction::RestartToUpdate) => {
                self.send(Command::Update(UpdateRequest::Install));
            }
            None => {}
        }
        if !squeezed {
            self.save_sidebar_width(ctx, output.width);
        }
    }

    /// Saves the sidebar's width once a resize has ended: the panel's width differs from
    /// the saved one and no pointer button is held.
    fn save_sidebar_width(&mut self, ctx: &egui::Context, width: f32) {
        let resized = (width - self.settings.sidebar_width).abs() > 0.5;
        let in_range = (SIDEBAR_MIN - 0.5..=SIDEBAR_MAX + 0.5).contains(&width);
        if resized && in_range && !ctx.input(|i| i.pointer.any_down()) {
            let mut settings = self.settings.clone();
            settings.sidebar_width = width;
            self.update_settings(ctx, settings);
        }
    }

    fn show_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, palette: &Palette) {
        let backdrop = self.background_file();
        let dim = self.settings.background_dim;
        let texture = self.backdrop.texture(ctx, backdrop.as_deref()).cloned();
        let mut actions = Vec::new();
        let mut page = PageCtx {
            tr: &self.localizer,
            palette: *palette,
            settings: &self.settings,
            paths_available: self.deps.paths.is_some(),
            exclusive_supported: aria_core::playback_service::EXCLUSIVE_SUPPORTED,
            modal_open: &mut self.page_dialog_open,
            out: &mut actions,
            library: &self.library,
            collections: &self.collections,
            soundboard: &self.soundboard,
            inactive_hotkeys: &self.inactive_hotkeys,
            devices: &self.devices,
            input_devices: &self.input_devices,
            artwork: self.artwork.as_mut(),
            spotify: &self.spotify,
            covers: &mut self.covers,
            update: &self.update,
        };
        let route = self.history.current();
        let frame = Frame::new()
            .fill(palette.bg)
            .inner_margin(Margin::symmetric(SPACE[4] as i8, SPACE[3] as i8));
        CentralPanel::default().frame(frame).show(ui, |ui| {
            if let Some(texture) = &texture {
                // The picture under the page, veiled so its text reads; the margin too.
                let rect = ui.max_rect().expand2(egui::vec2(SPACE[4], SPACE[3]));
                let veil = crate::ui::backdrop::veil(palette.bg, dim);
                crate::ui::backdrop::paint(ui.painter(), rect, texture, veil);
            }
            let main = UiBuilder::new().accessibility_role(Role::Main);
            ui.scope_builder(main, |ui| {
                if let Some(answered) =
                    crate::update::card(ui, page.tr, &page.palette, page.settings)
                {
                    page.out.push(PageAction::UpdateSettings(answered));
                }
                pages::show(route, ui, &mut page);
            });
        });
        for action in actions {
            self.handle_page_action(ctx, action);
        }
        self.list_devices_on_entering_settings(route);
    }

    /// Asks the backend for the output devices and the microphones once per entry into the
    /// Settings route, so the lists are as fresh as the user's last visit and no frame waits for
    /// them. A cable installed since is found this way too.
    fn list_devices_on_entering_settings(&mut self, route: Route) {
        let on_settings = route == Route::Settings;
        if on_settings && !self.on_settings {
            self.send(Command::ListDevices);
            self.send(Command::ListInputDevices);
        }
        self.on_settings = on_settings;
    }

    fn handle_page_action(&mut self, ctx: &egui::Context, action: PageAction) {
        match action {
            PageAction::UpdateSettings(settings) => self.update_settings(ctx, settings),
            PageAction::Update(request) => self.send(Command::Update(request)),
            PageAction::Spotify(SpotifyRequest::SignIn { .. }) => {
                let done = self.localizer.tr("spotify-signed-in-page");
                let failed = self.localizer.tr("spotify-sign-in-failed-page");
                self.send(Command::Spotify(SpotifyRequest::SignIn {
                    done_page: crate::spotify::signed_in_page(&done),
                    failed_page: crate::spotify::signed_in_page(&failed),
                }));
            }
            PageAction::Spotify(SpotifyRequest::Search(text)) => {
                self.spotify.search_text.clone_from(&text);
                self.send(Command::Spotify(SpotifyRequest::Search(text)));
            }
            PageAction::Spotify(request) => self.send(Command::Spotify(request)),
            PageAction::ResetSettings => {
                let old = self.settings.clone();
                self.apply_settings(ctx, Settings::default());
                self.prune_appearance(&old);
                self.outstanding_resets = self.outstanding_resets.saturating_add(1);
                self.send(Command::ResetSettings);
            }
            PageAction::OpenConfigDir => self.open_folder(ctx, |paths| &paths.config_dir),
            PageAction::OpenLogDir => self.open_folder(ctx, |paths| &paths.log_dir),
            PageAction::PlayContext { ids, start } => {
                self.send(Command::PlayContext { ids, start });
            }
            PageAction::PlayNext(id) => self.send(Command::PlayNext(id)),
            PageAction::AddToQueue(id) => self.send(Command::AddToQueue(id)),
            PageAction::PickFolder => self.pick_folder(ctx),
            PageAction::ImportPlaylist => {
                if let Err(err) = self.import_picker.start(ctx) {
                    tracing::warn!(%err, "could not open the file dialog");
                    self.notify(ctx, PICK_FOLDER_FAILED);
                }
            }
            PageAction::ExportPlaylist { id, name } => {
                let started = self.export_picker.start_with(ctx, move || {
                    crate::folders::save_playlist_file_with_system(&name)
                });
                match started {
                    Ok(()) => self.exporting = Some(id),
                    Err(err) => {
                        tracing::warn!(%err, "could not open the save dialog");
                        self.notify(ctx, PICK_FOLDER_FAILED);
                    }
                }
            }
            PageAction::PickBackupFolder => {
                if let Err(err) = self.backup_picker.start(ctx) {
                    tracing::warn!(%err, "could not open the folder dialog");
                    self.notify(ctx, PICK_FOLDER_FAILED);
                }
            }
            PageAction::PickRestoreFolder => {
                if let Err(err) = self.restore_picker.start(ctx) {
                    tracing::warn!(%err, "could not open the folder dialog");
                    self.notify(ctx, PICK_FOLDER_FAILED);
                }
            }
            PageAction::RemoveFolder(id) => self.send(Command::RemoveFolder(id)),
            PageAction::Rescan => self.send(Command::Rescan),
            PageAction::ClearArtwork => self.send(Command::ClearArtwork),
            PageAction::SetFavorite { track, favorite } => {
                self.send(Command::SetFavorite { track, favorite });
            }
            PageAction::AddToPlaylist { playlist, track } => {
                self.send(Command::AddToPlaylist { playlist, track });
            }
            PageAction::RemoveFromPlaylist { playlist, position } => {
                self.send(Command::RemoveFromPlaylist { playlist, position });
            }
            PageAction::MoveInPlaylist { playlist, from, to } => {
                self.send(Command::MoveInPlaylist { playlist, from, to });
            }
            PageAction::DeletePlaylist(id) => self.send(Command::DeletePlaylist(id)),
            PageAction::ClearHistory => self.send(Command::ClearHistory),
            PageAction::AskPlaylistName(purpose) => self.open_name_dialog(purpose),
            PageAction::AskSpotifyPlaylistName { first } => {
                self.spotify_new_first = first;
                self.open_name_dialog(NameFor::SpotifyPlaylist);
            }
            PageAction::AddSounds => self.pick_sounds(ctx),
            PageAction::ChooseBackground => self.pick_image(ctx, PickFor::Background),
            PageAction::ImportSkin => {
                if let Err(err) = self.skin_picker.start(ctx) {
                    tracing::warn!(%err, "could not open the skin dialog");
                }
            }
            PageAction::ChooseVinylPicture => {
                let purpose = PickFor::vinyl(&self.settings, self.settings.user_vinyl);
                self.pick_image(ctx, purpose);
            }
            PageAction::AskSoundName(id) => self.open_name_dialog(NameFor::Sound(id)),
            PageAction::SetSoundVolume { id, volume } => {
                self.send(Command::SetSoundVolume { id, volume });
            }
            PageAction::RemoveSound(id) => self.send(Command::RemoveSound(id)),
            PageAction::PlaySound(id) => self.send(Command::PlaySound(id)),
            PageAction::StopSounds => self.send(Command::StopSounds),
            PageAction::AskSoundHotkey(id) => self.open_hotkey_dialog(HotkeyFor::Sound(id)),
            PageAction::AskStopHotkey => self.open_hotkey_dialog(HotkeyFor::StopAll),
            PageAction::AskMicHotkey => self.open_hotkey_dialog(HotkeyFor::Microphone),
        }
    }

    /// Opens the name dialog for `purpose`, with the playlist's current name when renaming.
    fn open_name_dialog(&mut self, purpose: NameFor) {
        let text = match purpose {
            NameFor::New { .. } | NameFor::SpotifyPlaylist => String::new(),
            NameFor::Rename(id) => match self.playlist_name(id) {
                Some(name) => name.to_owned(),
                None => {
                    tracing::debug!(id = id.0, "no such playlist to rename");
                    return;
                }
            },
            NameFor::Sound(id) => match self.sound_name(id) {
                Some(name) => name.to_owned(),
                None => {
                    tracing::debug!(id = id.0, "no such sound to rename");
                    return;
                }
            },
        };
        self.name_dialog = Some((purpose, text));
    }

    /// Whether a modal dialog is open: a page's confirmation (Settings or Playlists), the name
    /// dialog or the hotkey dialog. Navigation and panel shortcuts wait while one is. Each dialog
    /// owns its own state, so closing one cannot close the other's hold on the app.
    fn modal_open(&self) -> bool {
        self.page_dialog_open || self.name_dialog.is_some() || self.hotkey_dialog.is_some()
    }

    /// The name of playlist `id`, if the collections know it.
    fn playlist_name(&self, id: aria_library::PlaylistId) -> Option<&str> {
        let playlists = &self.collections.playlists;
        let playlist = playlists.iter().find(|playlist| playlist.id == id)?;
        Some(&playlist.name)
    }

    /// The name of sound `id`, if the soundboard has it.
    fn sound_name(&self, id: aria_library::SoundId) -> Option<&str> {
        let sound = self.soundboard.sounds.iter().find(|sound| sound.id == id)?;
        Some(&sound.name)
    }

    /// The hotkey `target` has now, or `None` for a sound the soundboard no longer has.
    fn hotkey_of(&self, target: HotkeyFor) -> Option<Option<Hotkey>> {
        match target {
            HotkeyFor::Sound(id) => {
                let sounds = &self.soundboard.sounds;
                sounds.iter().find(|sound| sound.id == id).map(|s| s.hotkey)
            }
            HotkeyFor::StopAll => Some(self.settings.stop_sounds_hotkey),
            HotkeyFor::Microphone => Some(self.settings.mic_toggle_hotkey),
        }
    }

    /// What each hotkey is for: the sounds' first, then the one of Stop all, then the
    /// microphone's.
    fn wanted_hotkeys(&self) -> Vec<(Hotkey, HotkeyAction)> {
        let sounds = self.soundboard.sounds.iter();
        let sounds = sounds.filter_map(|sound| Some((sound.hotkey?, HotkeyAction::Play(sound.id))));
        let stop = self
            .settings
            .stop_sounds_hotkey
            .map(|hotkey| (hotkey, HotkeyAction::StopAll));
        let microphone = self
            .settings
            .mic_toggle_hotkey
            .map(|hotkey| (hotkey, HotkeyAction::ToggleMicrophone));
        sounds.chain(stop).chain(microphone).collect()
    }

    /// Opens the hotkey dialog for `target`, unless it is a sound the soundboard does not have.
    /// The hotkeys are unregistered while it is open, so the combination reaches the dialog.
    fn open_hotkey_dialog(&mut self, target: HotkeyFor) {
        let Some(current) = self.hotkey_of(target) else {
            tracing::debug!(?target, "no such sound to set a hotkey for");
            return;
        };
        self.hotkey_dialog = Some((target, HotkeyCapture::new(current)));
        self.hotkeys_dirty = true;
    }

    /// Draws the hotkey dialog while it is open, and saves what it was confirmed with. A hotkey
    /// the system refuses is not saved.
    fn show_hotkey_dialog(&mut self, ctx: &egui::Context, palette: &Palette) {
        let Some((target, mut capture)) = self.hotkey_dialog.take() else {
            return;
        };
        // A sound removed while its dialog was open has nothing left to set.
        let Some(current) = self.hotkey_of(target) else {
            self.hotkeys_dirty = true;
            return;
        };
        // The hotkeys used elsewhere in Aria: refused here, before anything is sent.
        let taken: Vec<Hotkey> = self
            .wanted_hotkeys()
            .into_iter()
            .filter(|(_, action)| match (target, action) {
                (HotkeyFor::Sound(id), HotkeyAction::Play(other)) => *other != id,
                (HotkeyFor::StopAll, HotkeyAction::StopAll)
                | (HotkeyFor::Microphone, HotkeyAction::ToggleMicrophone) => false,
                _ => true,
            })
            .map(|(hotkey, _)| hotkey)
            .collect();
        let dialog = HotkeyDialog {
            current,
            taken: &taken,
        };
        match dialog.show(ctx, &self.localizer, palette, &mut capture) {
            HotkeyAnswer::Open => {
                self.hotkey_dialog = Some((target, capture));
                return;
            }
            HotkeyAnswer::Cancelled => {}
            HotkeyAnswer::Cleared => {
                if current.is_some() {
                    self.set_hotkey(ctx, target, None);
                }
            }
            HotkeyAnswer::Confirmed(hotkey) if Some(hotkey) == current => {}
            HotkeyAnswer::Confirmed(hotkey) => {
                if self.hotkeys.try_register(hotkey) {
                    self.set_hotkey(ctx, target, Some(hotkey));
                } else {
                    self.notify(ctx, HOTKEY_UNAVAILABLE);
                }
            }
        }
        self.hotkeys_dirty = true;
    }

    /// Saves `hotkey` as the one of `target`.
    fn set_hotkey(&mut self, ctx: &egui::Context, target: HotkeyFor, hotkey: Option<Hotkey>) {
        match target {
            HotkeyFor::Sound(id) => self.send(Command::SetSoundHotkey { id, hotkey }),
            HotkeyFor::StopAll => {
                let mut settings = self.settings.clone();
                settings.stop_sounds_hotkey = hotkey;
                self.update_settings(ctx, settings);
            }
            HotkeyFor::Microphone => {
                let mut settings = self.settings.clone();
                settings.mic_toggle_hotkey = hotkey;
                self.update_settings(ctx, settings);
            }
        }
    }

    /// Syncs the hotkeys with the system when that is due, and fires what was pressed.
    fn run_hotkeys(&mut self, ctx: &egui::Context) {
        if mem::take(&mut self.hotkeys_dirty) {
            self.sync_hotkeys(ctx);
        }
        self.fire_hotkeys();
    }

    /// Sends what the hotkeys pressed since the last look are for. A press wakes the window
    /// itself, and eframe then runs [`eframe::App::logic`], which calls this, even while the
    /// window is minimized and draws nothing.
    fn fire_hotkeys(&mut self) {
        for action in self.hotkeys.poll() {
            self.send(match action {
                HotkeyAction::Play(id) => Command::PlaySound(id),
                HotkeyAction::StopAll => Command::StopSounds,
                HotkeyAction::ToggleMicrophone => Command::ToggleMicrophone,
            });
        }
    }

    /// Registers the hotkeys wanted now: none while the switch is off or the hotkey dialog is
    /// open. The hotkeys the system refused are marked, and one notice counts them when some
    /// are newly refused.
    fn sync_hotkeys(&mut self, ctx: &egui::Context) {
        let suspended = self.hotkey_dialog.is_some();
        let enabled = self.settings.global_hotkeys && !suspended;
        let wanted = self.wanted_hotkeys();
        let refused = self.hotkeys.sync(enabled, &wanted);
        // Nothing was asked of the system while the dialog is open: the marks stay as they were.
        if suspended {
            return;
        }
        let newly = refused
            .iter()
            .any(|hotkey| !self.inactive_hotkeys.contains(hotkey));
        if newly {
            let now = ctx.input(|input| input.time);
            if self.hotkeys_available {
                // One notice counts them all, in place of one that counted fewer.
                self.toasts
                    .push_replacing(hotkeys_inactive(refused.len()), now);
            } else {
                self.toasts.push(HOTKEYS_UNAVAILABLE, now);
            }
        }
        self.inactive_hotkeys = refused;
    }

    /// Draws the name dialog while it is open, and sends what it was confirmed for.
    fn show_name_dialog(&mut self, ctx: &egui::Context, palette: &Palette) {
        let Some((purpose, mut text)) = self.name_dialog.take() else {
            return;
        };
        // A playlist deleted while its rename was open has nothing left to rename.
        if let NameFor::Rename(id) = purpose
            && self.playlist_name(id).is_none()
        {
            return;
        }
        // A sound removed while its rename was open has nothing left to rename.
        if let NameFor::Sound(id) = purpose
            && self.sound_name(id).is_none()
        {
            return;
        }
        let (title, confirm, max_chars) = match purpose {
            NameFor::New { .. } | NameFor::SpotifyPlaylist => {
                ("playlist-new", "playlist-create", PLAYLIST_NAME_MAX)
            }
            NameFor::Rename(_) => ("playlist-rename", "playlist-rename", PLAYLIST_NAME_MAX),
            NameFor::Sound(_) => ("sound-rename", "sound-rename", SOUND_NAME_MAX),
        };
        let (title, confirm) = (self.localizer.tr(title), self.localizer.tr(confirm));
        let dialog = NameDialog {
            title: &title,
            confirm: &confirm,
            max_chars,
        };
        match dialog.show(ctx, &self.localizer, palette, &mut text) {
            NameAnswer::Open => {
                self.name_dialog = Some((purpose, text));
            }
            NameAnswer::Cancelled => self.spotify_new_first = None,
            NameAnswer::Confirmed(name) => {
                let command = match purpose {
                    NameFor::New { first } => Command::CreatePlaylist { name, first },
                    NameFor::Rename(id) => Command::RenamePlaylist { id, name },
                    NameFor::Sound(id) => Command::RenameSound { id, name },
                    NameFor::SpotifyPlaylist => Command::Spotify(SpotifyRequest::CreatePlaylist {
                        name,
                        first: self.spotify_new_first.take(),
                    }),
                };
                self.send(command);
            }
        }
    }

    /// Opens the folder `pick` chooses in the file manager. Only folders Aria computed are
    /// ever opened.
    fn open_folder(&mut self, ctx: &egui::Context, pick: fn(&AppPaths) -> &PathBuf) {
        let started = match &self.deps.paths {
            Some(paths) => self.folders.open(ctx, pick(paths).clone()),
            None => Err(io::Error::other("Aria's folders are unknown")),
        };
        if let Err(err) = started {
            tracing::warn!(%err, "could not open the folder");
            self.notify(ctx, OPEN_FOLDER_FAILED);
        }
    }

    /// Opens the folder dialog, unless one is open already.
    fn pick_folder(&mut self, ctx: &egui::Context) {
        if let Err(err) = self.picker.start(ctx) {
            tracing::warn!(%err, "could not open the folder dialog");
            self.notify(ctx, PICK_FOLDER_FAILED);
        }
    }

    /// Opens the sound file dialog, unless one is open already.
    fn pick_sounds(&mut self, ctx: &egui::Context) {
        if let Err(err) = self.sound_picker.start(ctx) {
            tracing::warn!(%err, "could not open the sound file dialog");
            self.notify(ctx, PICK_SOUNDS_FAILED);
        }
    }

    fn toggle_right_panel(&mut self, ctx: &egui::Context) {
        let mut settings = self.settings.clone();
        settings.right_panel_open = !settings.right_panel_open;
        self.update_settings(ctx, settings);
    }

    /// The one place settings change: applies `new` and has the backend save it.
    fn update_settings(&mut self, ctx: &egui::Context, new: Settings) {
        let new = new.sanitized();
        if new == self.settings {
            return;
        }
        let old = self.settings.clone();
        self.apply_settings(ctx, new.clone());
        self.prune_appearance(&old);
        self.send(Command::UpdateSettings(new));
    }

    /// Removes Aria's copies of the pictures `old` used and the settings no longer do. Only
    /// for changes the user made here: settings that come from the backend may be older.
    fn prune_appearance(&self, old: &Settings) {
        let Some(dir) = self.appearance_dir() else {
            return;
        };
        let used = |s: &Settings| -> Vec<String> {
            s.background
                .iter()
                .chain(s.user_vinyls.iter().filter_map(|v| v.picture.as_ref()))
                .cloned()
                .collect()
        };
        let now = used(&self.settings);
        for name in used(old) {
            if !now.contains(&name) {
                let _ = std::fs::remove_file(dir.join(&name));
            }
        }
    }

    /// Applies `new` to the running app without asking the backend to save it.
    fn apply_settings(&mut self, ctx: &egui::Context, new: Settings) {
        let old = mem::replace(&mut self.settings, new.sanitized());
        let new = &self.settings;
        if old.theme != new.theme
            || old.scheme != new.scheme
            || old.user_schemes != new.user_schemes
            || old.user_scheme != new.user_scheme
            || old.ui_scale != new.ui_scale
            || old.accent_dark != new.accent_dark
            || old.accent_light != new.accent_light
        {
            self.style_dirty = true;
        }
        if old.language != new.language {
            let language = new.language.unwrap_or_else(os_language);
            if let Err(err) = self.localizer.set_language(language) {
                tracing::warn!(%err, "could not switch the interface language");
            }
        }
        if old.language != new.language || old.spotify_play_in_aria != new.spotify_play_in_aria {
            self.play_in_aria_dirty = true;
        }
        if old.log_level != new.log_level
            && let Some(logging) = &self.deps.logging
        {
            logging.set_level(new.log_level);
        }
        if old.sidebar_width != new.sidebar_width {
            self.sidebar_width_dirty = true;
        }
        if old.global_hotkeys != new.global_hotkeys
            || old.stop_sounds_hotkey != new.stop_sounds_hotkey
            || old.mic_toggle_hotkey != new.mic_toggle_hotkey
        {
            self.hotkeys_dirty = true;
        }
        ctx.request_repaint();
    }

    fn send(&self, command: Command) {
        #[cfg(test)]
        self.sent.borrow_mut().push(command.clone());
        if let Some(backend) = &self.deps.backend {
            backend.send(command);
        }
    }
}

impl AriaApp {
    /// What brings the window forward, when another copy of Aria has asked for it since the
    /// last call: shown, restored if minimized, and focused.
    /// Opens the files and folders another launch of Aria was started with, as it asked.
    fn open_requested(&mut self) {
        let Some(instance) = &self.deps.instance else {
            return;
        };
        let paths = instance.take_opened();
        if !paths.is_empty() {
            self.send(Command::OpenPaths(paths));
        }
    }

    fn window_requests(&self) -> Vec<egui::ViewportCommand> {
        let asked = self.deps.instance.as_ref().is_some_and(Instance::take_wake);
        if !asked {
            return Vec::new();
        }
        vec![
            egui::ViewportCommand::Visible(true),
            egui::ViewportCommand::Minimized(false),
            egui::ViewportCommand::Focus,
        ]
    }
}

impl eframe::App for AriaApp {
    /// Runs before every [`Self::ui`], and alone while the window is minimized. So the
    /// backend's events (a new soundboard list, replaced settings) are taken in and the hotkeys
    /// synced here too: an Aria started minimized registers its hotkeys without a drawn frame.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.window_handle.is_none() && !self.cannot_hide {
            use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
            if let Ok(handle) = frame.window_handle() {
                match handle.as_raw() {
                    RawWindowHandle::Win32(win32) => self.window_handle = Some(win32.hwnd.get()),
                    // winit cannot hide a window on Wayland.
                    RawWindowHandle::Wayland(_) => self.cannot_hide = true,
                    _ => {}
                }
            }
        }
        self.logic_frame(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.refresh_monitors(&ctx, frame);
        self.show(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Aria leaves the system's media controls and the tray first, so no stale entry stays
        // behind.
        self.media = None;
        self.media_events = None;
        self.tray = None;
        self.tray_events = None;
        if let Some(backend) = self.deps.backend.take() {
            let clean = backend.shutdown(SHUTDOWN_TIMEOUT);
            tracing::debug!(clean, "backend stopped");
        }
        // After the settings are written: the installer waits for Aria to be gone, then
        // replaces it and starts the new one.
        if let Some(installer) = self.install_on_exit.take()
            && let Some(launch) = &self.deps.launcher
        {
            let name = installer
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            match launch(&installer) {
                Ok(()) => tracing::info!(?name, "started the update"),
                Err(error) => tracing::warn!(?name, %error, "could not start the update"),
            }
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        // The page background, so newly exposed areas never flash another color on resize.
        visuals.extreme_bg_color.to_normalized_gamma_f32()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread,
        time::{Duration, Instant},
    };

    use aria_core::{
        CaptureFormat, FakeCapture, FakeFactory, OutputFormat,
        notice::NoticeLevel,
        runtime::{Backend, BackendConfig, BackendServices, Waker},
        settings::{Language, Theme},
    };
    use egui_kittest::Harness;

    use super::*;

    fn paths() -> AppPaths {
        AppPaths {
            config_dir: "config".into(),
            data_dir: "data".into(),
            cache_dir: "cache".into(),
            log_dir: "logs".into(),
        }
    }

    #[test]
    fn answers_to_own_resets_are_ignored() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        app.handle_page_action(&ctx, PageAction::ResetSettings);
        app.handle_page_action(&ctx, PageAction::ResetSettings);
        assert_eq!(app.settings, Settings::default());

        // A change made after the resets, before the backend answered them.
        let dark = Settings {
            theme: Theme::Dark,
            ..Settings::default()
        };
        app.update_settings(&ctx, dark.clone());
        for _ in 0..2 {
            app.handle_event(&ctx, Event::SettingsReplaced(Box::default()));
            assert_eq!(
                app.settings, dark,
                "a late answer to a reset undid a change"
            );
        }

        // A replacement the app did not ask for is adopted.
        let light = Settings {
            theme: Theme::Light,
            ..Settings::default()
        };
        app.handle_event(&ctx, Event::SettingsReplaced(Box::new(light.clone())));
        assert_eq!(app.settings, light);
    }

    #[test]
    fn replaced_settings_are_styled_in_the_frame_that_brings_them() {
        let woke = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&woke);
        let waker: Waker = Arc::new(move || flag.store(true, Ordering::SeqCst));
        // Read-only: nothing is written, and a reset is still answered.
        let services = BackendServices {
            spotify: None,
            update: None,
            library: None,
            output: Box::new(FakeFactory::new(OutputFormat {
                sample_rate: 48_000,
                channels: 2,
            })),
            capture: Box::new(
                FakeCapture::new(CaptureFormat {
                    sample_rate: 48_000,
                    channels: 1,
                })
                .0,
            ),
            settings: Settings::default(),
        };
        let backend = Backend::start(None, services, waker, BackendConfig::default()).unwrap();
        let settings = Settings {
            language: Some(Language::En),
            theme: Theme::Light,
            ..Settings::default()
        };
        let deps = AppDeps {
            backend: Some(backend),
            ..AppDeps::none()
        };
        let localizer = Localizer::new(Language::En).unwrap();
        let app = AriaApp::new(settings, localizer, deps, vec![]);
        let mut harness =
            Harness::builder().build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app);
        assert_eq!(harness.ctx.theme(), egui::Theme::Light);

        // Sent past the reset count, so the answer is a replacement the app adopts.
        harness.state().send(Command::ResetSettings);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !woke.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(woke.load(Ordering::SeqCst), "the backend did not answer");

        // The frame that receives the defaults already draws with their theme, which follows
        // the OS: kittest reports none, so egui falls back to dark.
        harness.step();
        assert_eq!(harness.state().settings().theme, Theme::System);
        assert_eq!(harness.ctx.theme(), egui::Theme::Dark);
    }

    #[test]
    fn backend_notices_become_toasts() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        let failed = Notice {
            level: NoticeLevel::Error,
            key: "notice-settings-save-failed",
            args: Vec::new(),
        };
        app.handle_event(&ctx, Event::Notice(failed.clone()));
        assert_eq!(app.toasts.notices().collect::<Vec<_>>(), [&failed]);
    }

    #[test]
    fn failed_folder_open_shows_a_warning_toast() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        app.deps.paths = Some(paths());
        app.folders = FolderOpener::new(|_| Err(io::Error::other("no file manager")));
        app.handle_page_action(&ctx, PageAction::OpenLogDir);

        let deadline = Instant::now() + Duration::from_secs(5);
        while app.toasts.is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
            app.collect_folder_failures(&ctx);
        }
        assert_eq!(
            app.toasts.notices().collect::<Vec<_>>(),
            [&OPEN_FOLDER_FAILED]
        );
    }

    #[test]
    fn folder_request_without_paths_warns_at_once() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        app.handle_page_action(&ctx, PageAction::OpenConfigDir);
        assert_eq!(
            app.toasts.notices().collect::<Vec<_>>(),
            [&OPEN_FOLDER_FAILED]
        );
    }

    fn app(notices: Vec<Notice>) -> AriaApp {
        let settings = Settings {
            language: Some(Language::En),
            ..Settings::default()
        };
        let localizer = Localizer::new(Language::En).unwrap();
        AriaApp::new(settings, localizer, AppDeps::none(), notices)
    }

    #[test]
    fn failed_covers_are_retried_when_a_scan_ends_not_with_every_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(vec![]);
        let id = aria_library::ArtworkId("gone".into());
        let mut textures = ArtworkTextures::new(dir.path().to_path_buf(), &ctx);
        assert!(textures.get(&id).is_none());
        let deadline = Instant::now() + Duration::from_secs(10);
        while !textures.has_failed(&id) {
            assert!(Instant::now() < deadline, "the cover was not tried");
            thread::sleep(Duration::from_millis(2));
            textures.poll();
        }
        app.artwork = Some(textures);

        // A snapshot, even during a scan, leaves the failure alone.
        let scan = aria_library::ScanProgress::default();
        app.handle_event(&ctx, Event::ScanProgress(Some(scan)));
        app.handle_event(&ctx, Event::LibraryUpdated(Arc::default()));
        assert!(app.artwork.as_ref().is_some_and(|a| a.has_failed(&id)));

        // The end of the scan forgets it, so the next draw asks again.
        app.handle_event(&ctx, Event::ScanProgress(None));
        let Some(artwork) = app.artwork.as_mut() else {
            panic!("the textures are there");
        };
        assert!(!artwork.has_failed(&id));
        assert!(artwork.get(&id).is_none());
        assert!(artwork.is_pending(&id));
    }

    #[test]
    fn no_startup_instant_by_default() {
        assert!(app(vec![]).startup.is_none());
    }

    #[test]
    fn first_frame_takes_the_startup_instant_once() {
        let app = app(vec![]).with_startup_instant(Instant::now());
        assert!(app.startup.is_some());
        let mut harness =
            Harness::builder().build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app);
        harness.step();
        assert!(
            harness.state().startup.is_none(),
            "the first frame logs its timing and forgets the instant"
        );
    }

    #[test]
    fn startup_notices_wait_to_be_shown() {
        let notice = Notice {
            level: NoticeLevel::Warning,
            key: "notice-settings-recovered",
            args: Vec::new(),
        };
        assert_eq!(app(vec![notice.clone()]).pending_notices(), [notice]);
    }

    #[test]
    fn starts_home_with_sanitized_settings() {
        let settings = Settings {
            sidebar_width: 9000.0,
            ..Settings::default()
        };
        let localizer = Localizer::new(Language::En).unwrap();
        let app = AriaApp::new(settings, localizer, AppDeps::none(), vec![]);
        assert_eq!(app.current_route(), Route::Home);
        assert_eq!(app.settings().sidebar_width, SIDEBAR_MAX);
    }

    #[test]
    fn a_second_launch_brings_the_window_forward_once() {
        use aria_core::instance::{self, Claim};
        let dir = tempfile::tempdir().unwrap();
        let Claim::First(held) = instance::claim(dir.path(), instance::REACH_WAIT).unwrap() else {
            panic!("expected to be the first");
        };
        let deps = AppDeps {
            instance: Some(held),
            ..AppDeps::none()
        };
        let localizer = Localizer::new(Language::En).unwrap();
        let app = AriaApp::new(Settings::default(), localizer, deps, vec![]);
        assert!(app.window_requests().is_empty());

        let second = instance::claim(dir.path(), instance::REACH_WAIT).unwrap();
        assert!(matches!(second, Claim::Running { reached: true }));
        let started = std::time::Instant::now();
        let mut requests = Vec::new();
        while requests.is_empty() && started.elapsed() < std::time::Duration::from_secs(10) {
            requests = app.window_requests();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            requests,
            vec![
                egui::ViewportCommand::Visible(true),
                egui::ViewportCommand::Minimized(false),
                egui::ViewportCommand::Focus,
            ]
        );
        assert!(app.window_requests().is_empty(), "asked once, shown once");
    }

    #[test]
    fn update_settings_skips_unchanged_settings() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        app.sidebar_width_dirty = false;
        app.update_settings(&ctx, app.settings.clone());
        assert!(!app.sidebar_width_dirty);
        let mut wider = app.settings.clone();
        wider.sidebar_width = 300.0;
        app.update_settings(&ctx, wider);
        assert_eq!(app.settings.sidebar_width, 300.0);
        assert!(app.sidebar_width_dirty);
    }

    #[test]
    fn theme_and_accent_changes_restyle() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        app.style_dirty = false;
        let mut settings = app.settings.clone();
        settings.log_level = aria_core::settings::LogLevel::Debug;
        app.update_settings(&ctx, settings.clone());
        assert!(!app.style_dirty, "a log level change needs no restyle");
        settings.accent_dark = Some(aria_core::settings::Rgb { r: 1, g: 2, b: 3 });
        app.update_settings(&ctx, settings);
        assert!(app.style_dirty);
    }

    fn plain_app() -> AriaApp {
        let localizer = Localizer::new(Language::En).unwrap();
        AriaApp::new(Settings::default(), localizer, AppDeps::none(), vec![])
    }

    #[test]
    fn spotify_events_reach_the_ui_state() {
        use aria_core::event::ActivePlayer;
        let ctx = egui::Context::default();
        let mut app = plain_app();
        app.handle_event(
            &ctx,
            Event::Spotify(SpotifyEvent::Account(SpotifyAccount::SignedIn {
                name: "Ann".to_owned(),
                can_edit: true,
            })),
        );
        app.handle_event(&ctx, Event::ActivePlayer(ActivePlayer::Spotify));
        assert!(app.spotify().signed_in());
        assert_eq!(app.spotify().active, ActivePlayer::Spotify);
        app.handle_event(
            &ctx,
            Event::Spotify(SpotifyEvent::Cover(std::sync::Arc::new(
                aria_core::spotify_service::Cover {
                    url: "https://i.scdn.co/a".to_owned(),
                    width: 1,
                    height: 1,
                    rgba: vec![0; 4],
                    large: false,
                },
            ))),
        );
        assert_eq!(app.covers.len(), 1);
        app.handle_event(
            &ctx,
            Event::Spotify(SpotifyEvent::Account(SpotifyAccount::SignedOut {
                keyring: true,
            })),
        );
        assert!(app.covers.is_empty(), "covers go with the sign-out");
    }

    #[test]
    fn minimizing_tells_the_backend() {
        let mut harness =
            Harness::builder().build_ui_state(|ui, app: &mut AriaApp| app.show(ui), plain_app());
        harness.run();
        let shown = |harness: &Harness<'_, AriaApp>| -> Vec<bool> {
            harness
                .state()
                .sent
                .borrow()
                .iter()
                .filter_map(|c| match c {
                    Command::WindowShown(shown) => Some(*shown),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(shown(&harness), [true], "the first frame says shown, once");
        harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .minimized = Some(true);
        harness.step();
        assert_eq!(shown(&harness), [true, false]);
    }

    #[test]
    fn minimizing_is_told_without_a_drawn_frame() {
        let mut app = plain_app();
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .minimized = Some(true);
        ctx.begin_pass(input);
        // eframe runs only `logic` while the window is minimized.
        app.logic_frame(&ctx);
        // No painter takes the frame's textures in a test: drop them on purpose.
        ctx.end_pass().textures_delta.clear();
        let sent = app.sent.borrow();
        assert!(
            sent.iter()
                .any(|c| matches!(c, Command::WindowShown(false))),
            "{sent:?}"
        );
    }

    #[test]
    fn play_in_aria_is_sent_at_start() {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), plain_app());
        harness.run_steps(2);
        let sent = harness.state().sent.borrow();
        let plays: Vec<_> = sent
            .iter()
            .filter(|c| matches!(c, Command::Spotify(SpotifyRequest::PlayInAria { .. })))
            .collect();
        assert!(
            matches!(
                plays.as_slice(),
                [Command::Spotify(SpotifyRequest::PlayInAria { on: true, strings })]
                    if strings.contains("player-page-playing")
            ),
            "{sent:?}"
        );
    }

    #[test]
    fn sign_in_carries_the_page_text() {
        let ctx = egui::Context::default();
        let mut app = plain_app();
        app.handle_page_action(
            &ctx,
            PageAction::Spotify(SpotifyRequest::SignIn {
                done_page: String::new(),
                failed_page: String::new(),
            }),
        );
        let sent = app.sent.borrow();
        let [Command::Spotify(SpotifyRequest::SignIn { done_page, .. })] = sent.as_slice() else {
            panic!("{sent:?}");
        };
        assert!(done_page.contains("You can close this tab"), "{done_page}");
    }

    fn toggles_sent(harness: &Harness<'_, AriaApp>) -> usize {
        harness
            .state()
            .sent
            .borrow()
            .iter()
            .filter(|command| matches!(command, Command::TogglePlay))
            .count()
    }

    #[test]
    fn files_a_second_launch_was_started_with_are_opened_here() {
        use aria_core::instance::{self, Claim};
        let dir = tempfile::tempdir().unwrap();
        let Claim::First(held) = instance::claim(dir.path(), instance::REACH_WAIT).unwrap() else {
            panic!("expected to be the first");
        };
        let deps = AppDeps {
            instance: Some(held),
            ..AppDeps::none()
        };
        let localizer = Localizer::new(Language::En).unwrap();
        let mut app = AriaApp::new(Settings::default(), localizer, deps, vec![]);
        let paths: Vec<std::path::PathBuf> = vec!["C:/Music/a.mp3".into()];
        let second = instance::claim_opening(dir.path(), instance::REACH_WAIT, &paths).unwrap();
        assert!(matches!(second, Claim::Running { reached: true }));
        let started = std::time::Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(10) {
            app.open_requested();
            if !app.sent.borrow().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let sent = app.sent.borrow();
        assert!(
            matches!(sent.as_slice(), [Command::OpenPaths(opened)] if *opened == paths),
            "{sent:?}"
        );
    }

    #[test]
    fn files_dropped_on_the_window_are_opened_in_the_order_dropped() {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 780.0))
            .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app(vec![]));
        harness.run();
        let paths: Vec<std::path::PathBuf> = vec!["C:/Music/a.mp3".into(), "C:/Music/Album".into()];
        /// A file dropped by the test: only its path is read.
        #[derive(Debug)]
        struct Dropped(std::path::PathBuf);
        impl egui::DroppedFile for Dropped {
            fn path(&self) -> &std::path::Path {
                &self.0
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                Err("not read".into())
            }
        }
        harness.input_mut().dropped_files = paths
            .iter()
            .map(|path| Arc::new(Dropped(path.clone())) as egui::DroppedFileHandle)
            .collect();
        harness.run();
        let opened: Vec<Vec<std::path::PathBuf>> = harness
            .state()
            .sent
            .borrow()
            .iter()
            .filter_map(|command| match command {
                Command::OpenPaths(paths) => Some(paths.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(opened, [paths], "dropped once, opened once");
    }

    fn list_devices_sent(harness: &Harness<'_, AriaApp>) -> usize {
        harness
            .state()
            .sent
            .borrow()
            .iter()
            .filter(|command| matches!(command, Command::ListDevices))
            .count()
    }

    #[test]
    fn entering_settings_lists_the_devices_once_per_entry() {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 780.0))
            .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app(vec![]));
        harness.run();
        assert_eq!(list_devices_sent(&harness), 0, "listed away from Settings");
        harness.state_mut().history.navigate(Route::Settings);
        // Several frames on the page: still one request.
        harness.run();
        harness.run();
        assert_eq!(list_devices_sent(&harness), 1);
        harness.state_mut().history.navigate(Route::Home);
        harness.run();
        harness.state_mut().history.navigate(Route::Settings);
        harness.run();
        assert_eq!(list_devices_sent(&harness), 2, "a second visit asks again");
    }

    #[test]
    fn the_device_list_is_kept() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        let device = DeviceInfo {
            id: aria_core::DeviceId("a".into()),
            name: "Speakers".into(),
            is_default: true,
        };
        app.handle_event(&ctx, Event::OutputDevices(vec![device.clone()]));
        assert_eq!(app.devices, [device]);
    }

    #[test]
    fn the_microphone_list_requests_input_devices() {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 780.0))
            .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app(vec![]));
        harness.run();
        let listed =
            |harness: &Harness<'_, AriaApp>| sent_like(harness.state(), &Command::ListInputDevices);
        assert_eq!(listed(&harness), 0, "listed away from Settings");
        harness.state_mut().history.navigate(Route::Settings);
        harness.run();
        harness.run();
        assert_eq!(listed(&harness), 1);

        let ctx = harness.ctx.clone();
        let mic = DeviceInfo {
            id: aria_core::DeviceId("mic".into()),
            name: "Microphone".into(),
            is_default: true,
        };
        harness
            .state_mut()
            .handle_event(&ctx, Event::InputDevices(vec![mic.clone()]));
        assert_eq!(harness.state().input_devices, [mic]);
    }

    #[test]
    fn the_microphone_hotkey_sends_toggle() {
        let fake = crate::hotkeys::fake::Fake::default();
        let mut harness = hotkey_harness(vec![], &fake);
        let ctx = harness.ctx.clone();
        let mut settings = harness.state().settings.clone();
        settings.mic_toggle_hotkey = Some(key("Ctrl+Alt+M"));
        harness.state_mut().update_settings(&ctx, settings);
        harness.run();
        assert_eq!(fake.registered(), [key("Ctrl+Alt+M")].into());

        fake.press(key("Ctrl+Alt+M"));
        harness.run();

        assert_eq!(sent_like(harness.state(), &Command::ToggleMicrophone), 1);
    }

    #[test]
    fn the_microphone_hotkey_is_saved_in_the_settings() {
        let fake = crate::hotkeys::fake::Fake::default();
        let mut harness = hotkey_harness(vec![], &fake);
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskMicHotkey);
        harness.run();
        harness.key_press(egui::Key::F8);
        harness.run();
        click(&mut harness, "settings-confirm");

        assert_eq!(harness.state().settings.mic_toggle_hotkey, Some(key("F8")));
        assert_eq!(fake.registered(), [key("F8")].into());
    }

    #[test]
    fn the_dialog_refuses_a_hotkey_taken_by_a_sound() {
        use egui_kittest::kittest::{NodeT as _, Queryable as _};
        let fake = crate::hotkeys::fake::Fake::default();
        let mut harness = hotkey_harness(vec![keyed(1, "Airhorn", "Ctrl+1")], &fake);
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskMicHotkey);
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Num1);
        harness.run();

        harness.get_by_label(&english("hotkey-taken"));
        let label = english("settings-confirm");
        let confirm = harness.get_by_role_and_label(egui::accesskit::Role::Button, &label);
        assert!(confirm.accesskit_node().is_disabled());
        assert_eq!(harness.state().settings.mic_toggle_hotkey, None);
    }

    #[test]
    fn the_microphone_icon_click_toggles() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        app.handle_player_action(&ctx, PlayerAction::ToggleMicrophone);
        assert_eq!(sent_like(&app, &Command::ToggleMicrophone), 1);
    }

    #[test]
    fn the_soundboard_is_kept() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        assert!(app.soundboard().sounds.is_empty());
        let state = SoundboardState {
            sounds: vec![aria_core::soundboard::SoundView {
                id: aria_core::SoundId(1),
                name: "Horn".into(),
                volume: 0.5,
                hotkey: None,
                missing: false,
                playing: true,
            }],
        };
        app.handle_event(&ctx, Event::Soundboard(Arc::new(state.clone())));
        assert_eq!(*app.soundboard(), state);
    }

    fn opened_track(id: i64, title: &str) -> aria_library::Track {
        aria_library::Track {
            id: aria_library::TrackId(id),
            folder: aria_library::FolderId(0),
            path: format!("C:/Downloads/{title}.mp3").into(),
            title: title.to_owned(),
            artist: Some(Arc::from("Somebody")),
            album: None,
            album_artist: None,
            track_no: None,
            disc_no: None,
            year: None,
            genre: None,
            duration_ms: 1000,
            sample_rate: 44_100,
            channels: 2,
            bits_per_sample: 0,
            codec: Arc::from("mp3"),
            artwork: None,
            added_at: 0,
        }
    }

    #[test]
    fn a_track_opened_from_outside_the_library_is_named_on_the_bar_and_in_the_queue() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        app.handle_event(
            &ctx,
            Event::Opened(Arc::from(vec![opened_track(-1, "Outside")])),
        );
        app.handle_event(
            &ctx,
            Event::Player(PlayerView {
                current: Some(aria_library::TrackId(-1)),
                ..PlayerView::default()
            }),
        );
        let now = NowPlaying::of(&app.player, app.playing_snapshot(), &app.localizer);
        let now = now.expect("a current track");
        assert_eq!(
            (now.title.as_str(), now.artist.as_str()),
            ("Outside", "Somebody")
        );
        // Not in the library's own lists.
        assert!(app.library.snapshot.tracks.is_empty());
    }

    fn space_harness() -> Harness<'static, AriaApp> {
        let mut app = app(vec![]);
        let track = aria_library::Track {
            id: aria_library::TrackId(1),
            folder: aria_library::FolderId(1),
            path: "music/1.flac".into(),
            title: "Song".to_owned(),
            artist: None,
            album: None,
            album_artist: None,
            track_no: None,
            disc_no: None,
            year: None,
            genre: None,
            duration_ms: 1000,
            sample_rate: 44_100,
            channels: 2,
            bits_per_sample: 0,
            codec: Arc::from("flac"),
            artwork: None,
            added_at: 1,
        };
        app.library.snapshot = Arc::new(aria_library::LibrarySnapshot {
            tracks: vec![track],
            folders: vec![aria_library::Folder {
                id: aria_library::FolderId(1),
                path: "music".into(),
                available: true,
            }],
            ..aria_library::LibrarySnapshot::default()
        });
        app.history.navigate(Route::LocalMusic);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 780.0))
            .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app);
        harness.run();
        harness
    }

    #[test]
    fn space_toggles_play() {
        let mut harness = space_harness();
        harness.key_press(egui::Key::Space);
        harness.run();
        assert_eq!(toggles_sent(&harness), 1);
    }

    #[test]
    fn space_in_search_field_types_a_space() {
        use egui_kittest::kittest::Queryable as _;
        let mut harness = space_harness();
        let english = Localizer::new(Language::En).unwrap();
        let label = english.tr("local-search");
        let field = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, &label);
        field.focus();
        harness.run();
        harness.key_press(egui::Key::Space);
        harness.run();
        assert_eq!(toggles_sent(&harness), 0, "Space played while typing");
    }

    fn playlist(id: i64, name: &str) -> aria_library::Playlist {
        aria_library::Playlist {
            id: aria_library::PlaylistId(id),
            name: name.to_owned(),
            items: Vec::new(),
            unavailable: 0,
        }
    }

    /// How many of the commands sent read as `expected` does.
    fn sent_like(app: &AriaApp, expected: &Command) -> usize {
        let expected = format!("{expected:?}");
        app.sent
            .borrow()
            .iter()
            .filter(|command| format!("{command:?}") == expected)
            .count()
    }

    #[test]
    fn a_collections_event_is_kept() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        let collections = Arc::new(aria_library::Collections::new(
            vec![aria_library::TrackId(3)],
            vec![playlist(1, "Road")],
            vec![aria_library::TrackId(2)],
        ));
        app.handle_event(&ctx, Event::Collections(Arc::clone(&collections)));
        assert_eq!(app.collections, collections);
    }

    #[test]
    fn page_actions_become_collection_commands() {
        use aria_library::{PlaylistId, TrackId};
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        let (playlist, track) = (PlaylistId(4), TrackId(7));
        let pairs = [
            (
                PageAction::SetFavorite {
                    track,
                    favorite: true,
                },
                Command::SetFavorite {
                    track,
                    favorite: true,
                },
            ),
            (
                PageAction::AddToPlaylist { playlist, track },
                Command::AddToPlaylist { playlist, track },
            ),
            (
                PageAction::RemoveFromPlaylist {
                    playlist,
                    position: 2,
                },
                Command::RemoveFromPlaylist {
                    playlist,
                    position: 2,
                },
            ),
            (
                PageAction::MoveInPlaylist {
                    playlist,
                    from: 1,
                    to: 3,
                },
                Command::MoveInPlaylist {
                    playlist,
                    from: 1,
                    to: 3,
                },
            ),
            (
                PageAction::DeletePlaylist(playlist),
                Command::DeletePlaylist(playlist),
            ),
            (PageAction::ClearHistory, Command::ClearHistory),
        ];
        for (action, command) in pairs {
            app.handle_page_action(&ctx, action);
            assert_eq!(
                sent_like(&app, &command),
                1,
                "{command:?} was not sent once"
            );
        }
        assert_eq!(app.sent.borrow().len(), 6);
    }

    #[test]
    fn the_player_bar_heart_sets_the_favorite() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        let track = aria_library::TrackId(9);
        app.handle_player_action(
            &ctx,
            PlayerAction::SetFavorite {
                track,
                favorite: false,
            },
        );
        let command = Command::SetFavorite {
            track,
            favorite: false,
        };
        assert_eq!(sent_like(&app, &command), 1);
    }

    fn dialog_harness(collections: aria_library::Collections) -> Harness<'static, AriaApp> {
        let mut app = app(vec![]);
        app.collections = Arc::new(collections);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 780.0))
            .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app);
        harness.run();
        harness
    }

    fn english(key: &str) -> String {
        Localizer::new(Language::En).unwrap().tr(key).into_owned()
    }

    #[test]
    fn the_name_dialog_refuses_an_empty_name_and_creates_on_enter() {
        use egui_kittest::kittest::{NodeT as _, Queryable as _};
        let mut harness = dialog_harness(aria_library::Collections::default());
        let track = aria_library::TrackId(5);
        let ctx = harness.ctx.clone();
        harness.state_mut().handle_page_action(
            &ctx,
            PageAction::AskPlaylistName(NameFor::New { first: Some(track) }),
        );
        harness.run();
        assert!(
            harness.state().modal_open(),
            "the dialog does not hold the app"
        );

        let create = english("playlist-create");
        let button = harness.get_by_role_and_label(egui::accesskit::Role::Button, &create);
        assert!(
            button.accesskit_node().is_disabled(),
            "an empty name can be confirmed"
        );

        let label = english("playlist-name-label");
        let field = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, &label);
        field.focus();
        harness.run();
        harness
            .get_by_role_and_label(egui::accesskit::Role::TextInput, &label)
            .type_text("Road");
        harness.run();
        let button = harness.get_by_role_and_label(egui::accesskit::Role::Button, &create);
        assert!(
            !button.accesskit_node().is_disabled(),
            "a good name cannot be confirmed"
        );

        harness.key_press(egui::Key::Enter);
        harness.run();
        let command = Command::CreatePlaylist {
            name: "Road".to_owned(),
            first: Some(track),
        };
        assert_eq!(sent_like(harness.state(), &command), 1);
        assert!(
            harness.state().name_dialog.is_none(),
            "the dialog stayed open"
        );
        assert!(!harness.state().modal_open());
    }

    mod background {
        use super::*;

        /// The picture the fake dialog picks.
        fn picked() -> std::path::PathBuf {
            std::env::temp_dir().join(format!("aria-test-backdrop-{}.png", std::process::id()))
        }

        fn app_in(dir: &std::path::Path) -> AriaApp {
            let deps = AppDeps {
                paths: Some(AppPaths {
                    config_dir: dir.join("config"),
                    data_dir: dir.join("data"),
                    cache_dir: dir.join("cache"),
                    log_dir: dir.join("logs"),
                }),
                ..AppDeps::none()
            };
            let mut app = AriaApp::new(
                Settings::default(),
                Localizer::new(Language::En).unwrap(),
                deps,
                vec![],
            );
            app.image_picker = crate::folders::Picker::new(|| Some(picked()));
            app
        }

        fn choose(app: &mut AriaApp, ctx: &egui::Context) {
            app.pick_image(ctx, PickFor::Background);
            let deadline = Instant::now() + Duration::from_secs(5);
            let before = app.settings.background.clone();
            while app.settings.background == before && Instant::now() < deadline {
                app.collect_picked_image(ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn vinyl(name: &str) -> aria_core::settings::UserVinyl {
            aria_core::settings::UserVinyl {
                name: name.to_owned(),
                style: aria_core::settings::VinylStyle::Picture,
                colours: aria_core::settings::default_vinyl_colours(),
                picture: None,
            }
        }

        /// Waits for the dialog's answer to be collected.
        fn collect_until(app: &mut AriaApp, ctx: &egui::Context, done: impl Fn(&AriaApp) -> bool) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !done(app) && Instant::now() < deadline {
                app.collect_picked_image(ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        /// A skin with the playlist's colours, stored in a zip.
        fn skin_bytes() -> Vec<u8> {
            let text = b"[Text]\nNormal=#00FF00\nCurrent=#FFFFFF\nNormalBG=#000000\n";
            let name = b"pledit.txt";
            let mut out = Vec::new();
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend([20, 0, 0, 0, 0, 0]);
            out.extend([0; 8]);
            out.extend((text.len() as u32).to_le_bytes());
            out.extend((text.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend([0, 0]);
            out.extend(name);
            out.extend(text);
            let central_at = out.len() as u32;
            let mut central = Vec::new();
            central.extend(0x0201_4b50u32.to_le_bytes());
            central.extend([20, 0, 20, 0, 0, 0, 0, 0]);
            central.extend([0; 8]);
            central.extend((text.len() as u32).to_le_bytes());
            central.extend((text.len() as u32).to_le_bytes());
            central.extend((name.len() as u16).to_le_bytes());
            central.extend([0; 12]);
            central.extend(0u32.to_le_bytes());
            central.extend(name);
            let size = central.len() as u32;
            out.extend(central);
            out.extend(0x0605_4b50u32.to_le_bytes());
            out.extend([0, 0, 0, 0, 1, 0, 1, 0]);
            out.extend(size.to_le_bytes());
            out.extend(central_at.to_le_bytes());
            out.extend([0, 0]);
            out
        }

        #[test]
        fn a_winamp_skin_becomes_a_scheme_of_ones_own() {
            fn picked() -> std::path::PathBuf {
                std::env::temp_dir().join(format!("aria-test-Bento-{}.wsz", std::process::id()))
            }
            std::fs::write(picked(), skin_bytes()).unwrap();
            let dir = tempfile::tempdir().unwrap();
            let mut app = app_in(dir.path());
            app.skin_picker = crate::folders::Picker::new(|| Some(picked()));
            let ctx = egui::Context::default();
            app.handle_page_action(&ctx, PageAction::ImportSkin);
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.settings.user_schemes.is_empty() && Instant::now() < deadline {
                app.collect_picked_skin(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(app.settings.scheme, aria_core::settings::Scheme::Custom);
            let mine = &app.settings.user_schemes[app.settings.user_scheme];
            assert!(mine.name.starts_with("aria-test-Bento"), "{}", mine.name);
            assert_eq!(
                mine.dark.map(|c| c.bg),
                Some(aria_core::settings::Rgb { r: 0, g: 0, b: 0 })
            );
            let _ = std::fs::remove_file(picked());
        }

        #[test]
        fn a_file_that_is_not_a_skin_says_so() {
            fn picked() -> std::path::PathBuf {
                std::env::temp_dir().join(format!("aria-test-noskin-{}.wsz", std::process::id()))
            }
            std::fs::write(picked(), b"not a zip").unwrap();
            let dir = tempfile::tempdir().unwrap();
            let mut app = app_in(dir.path());
            app.skin_picker = crate::folders::Picker::new(|| Some(picked()));
            let ctx = egui::Context::default();
            app.handle_page_action(&ctx, PageAction::ImportSkin);
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.toasts.is_empty() && Instant::now() < deadline {
                app.collect_picked_skin(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(app.settings.user_schemes.is_empty());
            assert!(
                app.toasts
                    .notices()
                    .any(|notice| notice.key == "notice-skin-failed"),
                "no notice"
            );
            let _ = std::fs::remove_file(picked());
        }

        #[test]
        fn removing_the_background_removes_arias_copy() {
            fn picked() -> std::path::PathBuf {
                std::env::temp_dir().join(format!("aria-test-remove-{}.png", std::process::id()))
            }
            let dir = tempfile::tempdir().unwrap();
            image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]))
                .save(picked())
                .unwrap();
            let mut app = app_in(dir.path());
            app.image_picker = crate::folders::Picker::new(|| Some(picked()));
            let ctx = egui::Context::default();
            app.pick_image(&ctx, PickFor::Background);
            collect_until(&mut app, &ctx, |app| app.settings.background.is_some());
            let file = app.background_file().expect("a background");
            assert!(file.is_file());
            let mut settings = app.settings.clone();
            settings.background = None;
            app.update_settings(&ctx, settings);
            assert!(!file.exists(), "Aria's copy goes with it");
            let _ = std::fs::remove_file(picked());
        }

        #[test]
        fn a_second_dialog_does_not_change_what_the_first_is_for() {
            fn picked() -> std::path::PathBuf {
                std::env::temp_dir().join(format!("aria-test-second-{}.png", std::process::id()))
            }
            let dir = tempfile::tempdir().unwrap();
            image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]))
                .save(picked())
                .unwrap();
            let mut app = app_in(dir.path());
            app.image_picker = crate::folders::Picker::new(|| Some(picked()));
            let ctx = egui::Context::default();
            let mut settings = app.settings.clone();
            settings.user_vinyls = vec![vinyl("A")];
            app.update_settings(&ctx, settings);
            app.pick_image(&ctx, PickFor::Background);
            app.pick_image(&ctx, PickFor::vinyl(&app.settings, 0));
            collect_until(&mut app, &ctx, |app| app.settings.background.is_some());
            assert!(
                app.settings.background.is_some(),
                "it went where it was asked for"
            );
            assert_eq!(app.settings.user_vinyls[0].picture, None);
            let _ = std::fs::remove_file(picked());
        }

        #[test]
        fn a_vinyl_picture_finds_its_vinyl_after_another_is_deleted() {
            fn picked() -> std::path::PathBuf {
                std::env::temp_dir().join(format!("aria-test-moved-{}.png", std::process::id()))
            }
            let dir = tempfile::tempdir().unwrap();
            image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]))
                .save(picked())
                .unwrap();
            let mut app = app_in(dir.path());
            app.image_picker = crate::folders::Picker::new(|| Some(picked()));
            let ctx = egui::Context::default();
            let mut settings = app.settings.clone();
            settings.user_vinyls = vec![vinyl("A"), vinyl("B")];
            app.update_settings(&ctx, settings);
            app.pick_image(&ctx, PickFor::vinyl(&app.settings, 1));
            let mut settings = app.settings.clone();
            settings.user_vinyls.remove(0);
            app.update_settings(&ctx, settings);
            collect_until(&mut app, &ctx, |app| {
                app.settings.user_vinyls[0].picture.is_some()
            });
            assert_eq!(app.settings.user_vinyls.len(), 1);
            assert_eq!(app.settings.user_vinyls[0].name, "B");
            assert!(app.settings.user_vinyls[0].picture.is_some(), "B got it");
            let _ = std::fs::remove_file(picked());
        }

        #[test]
        fn a_vinyl_picture_is_copied_in_and_goes_with_its_vinyl() {
            use aria_core::settings::{UserVinyl, VinylFinish, VinylStyle, default_vinyl_colours};
            let dir = tempfile::tempdir().unwrap();
            // Its own file: the tests beside it run at the same time.
            fn picked() -> std::path::PathBuf {
                std::env::temp_dir().join(format!("aria-test-vinyl-{}.png", std::process::id()))
            }
            image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]))
                .save(picked())
                .unwrap();
            let mut app = app_in(dir.path());
            app.image_picker = crate::folders::Picker::new(|| Some(picked()));
            let ctx = egui::Context::default();
            let mut settings = app.settings.clone();
            settings.vinyl_finish = VinylFinish::Custom;
            settings.user_vinyls = vec![UserVinyl {
                name: "Photo".to_owned(),
                style: VinylStyle::Picture,
                colours: default_vinyl_colours(),
                picture: None,
            }];
            app.update_settings(&ctx, settings);
            app.pick_image(&ctx, PickFor::vinyl(&app.settings, 0));
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.settings.user_vinyls[0].picture.is_none() && Instant::now() < deadline {
                app.collect_picked_image(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            let file = app.vinyl_picture_file().expect("a vinyl picture");
            assert!(file.starts_with(dir.path().join("data").join("appearance")));
            assert!(file.is_file(), "copied into Aria's folder");
            assert_eq!(app.settings.background, None, "not the background");
            let mut settings = app.settings.clone();
            settings.user_vinyls.clear();
            app.update_settings(&ctx, settings);
            assert!(!file.exists(), "removed with its vinyl");
            let _ = std::fs::remove_file(picked());
        }

        #[test]
        fn a_chosen_picture_is_copied_in_and_replaces_the_last_one() {
            let dir = tempfile::tempdir().unwrap();
            image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]))
                .save(picked())
                .unwrap();
            let mut app = app_in(dir.path());
            let ctx = egui::Context::default();
            choose(&mut app, &ctx);
            let first = app.background_file().expect("a background");
            assert!(first.starts_with(dir.path().join("data").join("appearance")));
            assert!(first.is_file(), "copied into Aria's folder");
            std::thread::sleep(Duration::from_millis(3));
            choose(&mut app, &ctx);
            let second = app.background_file().expect("a background");
            assert_ne!(first, second);
            assert!(second.is_file());
            assert!(!first.exists(), "the one it replaced is gone");
            let _ = std::fs::remove_file(picked());
        }
    }

    mod visualizer {
        use super::*;
        use aria_audio::scope::Scope;

        fn tone(scope: &Scope, frames: usize) {
            for n in 0..frames {
                let value = 0.5 * (std::f32::consts::TAU * 1_000.0 * n as f32 / 48_000.0).sin();
                scope.push_frame(&[value, value]);
            }
        }

        #[test]
        fn the_bars_jump_with_the_music_and_fall_when_it_stops() {
            let scope = Scope::new();
            scope.set_rate(48_000);
            let mut viz = Visualizer::default();
            tone(&scope, 4_096);
            viz.update(&scope, 0.0);
            let loudest = viz.levels.iter().fold(0.0_f32, |a, b| a.max(*b));
            assert!(loudest > 0.8, "the tone shows: {loudest}");
            // A frame between two audio callbacks: the bars hold.
            viz.update(&scope, 0.016);
            let held = viz.levels.iter().fold(0.0_f32, |a, b| a.max(*b));
            assert!((held - loudest).abs() < 1e-6, "{held} vs {loudest}");
            // Nothing new plays: the bars fall, all the way within a second.
            let mut at = 0.016;
            for _ in 0..10 {
                at += 0.02;
                viz.update(&scope, at);
            }
            let falling = viz.levels.iter().fold(0.0_f32, |a, b| a.max(*b));
            assert!(falling < loudest && falling > 0.0, "{falling}");
            for _ in 0..60 {
                at += 0.02;
                viz.update(&scope, at);
            }
            assert!(viz.levels.iter().all(|level| *level == 0.0));
        }

        #[test]
        fn bars_from_an_earlier_song_never_show_again() {
            let scope = Scope::new();
            scope.set_rate(48_000);
            let mut viz = Visualizer::default();
            tone(&scope, 4_096);
            viz.update(&scope, 0.0);
            // The view closes for a while; nothing new plays when it opens again.
            viz.update(&scope, 30.0);
            assert!(viz.levels.iter().all(|level| *level == 0.0));
        }

        #[test]
        fn the_app_takes_the_scope_and_shows_bars_by_default() {
            let scope = Scope::new();
            let deps = AppDeps {
                scope: Some(Arc::clone(&scope)),
                ..AppDeps::none()
            };
            let app = AriaApp::new(
                Settings::default(),
                Localizer::new(Language::En).unwrap(),
                deps,
                vec![],
            );
            assert!(app.settings.visualizer);
            assert!(app.deps.scope.is_some());
        }
    }

    mod lyrics {
        use super::*;
        use aria_core::lyrics_service::{LyricsDeps, LyricsSource, LyricsState};

        /// An app whose lyrics are looked for under `dir`, with LRCLIB at an address nothing
        /// listens on, and track -1 at `dir/song.mp3` playing.
        fn app_in(dir: &std::path::Path) -> AriaApp {
            let deps = AppDeps {
                lyrics: Some(LyricsDeps {
                    base: "http://127.0.0.1:9".to_owned(),
                    version: "0.5.0".to_owned(),
                    cache_dir: Some(dir.join("cache")),
                    now: Arc::new(|| 1_000),
                }),
                ..AppDeps::none()
            };
            let settings = Settings {
                language: Some(Language::En),
                ..Settings::default()
            };
            let mut app = AriaApp::new(
                settings,
                Localizer::new(Language::En).unwrap(),
                deps,
                vec![],
            );
            let ctx = egui::Context::default();
            let mut track = opened_track(-1, "Song");
            track.path = dir.join("song.mp3");
            app.handle_event(&ctx, Event::Opened(Arc::from(vec![track])));
            app.handle_event(
                &ctx,
                Event::Player(PlayerView {
                    current: Some(aria_library::TrackId(-1)),
                    playing: true,
                    ..PlayerView::default()
                }),
            );
            app
        }

        /// Runs the lyrics until an answer is in, for at most 5 s.
        fn answer(app: &mut AriaApp) -> Option<LyricsState> {
            let ctx = egui::Context::default();
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                app.run_lyrics(&ctx);
                if let Some(state) = &app.lyrics.state {
                    return Some(state.clone());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            None
        }

        #[test]
        fn the_lyrics_button_opens_the_panel_on_them_and_the_queue_button_goes_back() {
            let dir = tempfile::tempdir().unwrap();
            let mut app = app_in(dir.path());
            let ctx = egui::Context::default();
            assert!(!app.settings.right_panel_open);
            app.toggle_lyrics(&ctx);
            assert!(app.settings.right_panel_open && app.panel_lyrics);
            app.toggle_queue(&ctx);
            assert!(
                app.settings.right_panel_open && !app.panel_lyrics,
                "back to the queue"
            );
            app.toggle_lyrics(&ctx);
            app.toggle_lyrics(&ctx);
            assert!(!app.settings.right_panel_open, "the second press closes it");
        }

        #[test]
        fn a_track_s_own_lrc_file_shows() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("song.lrc"), "[00:01.00]Own words").unwrap();
            let mut app = app_in(dir.path());
            app.toggle_lyrics(&egui::Context::default());
            let Some(LyricsState::Found(_, source)) = answer(&mut app) else {
                panic!("expected lyrics, got {:?}", app.lyrics.state);
            };
            assert_eq!(source, LyricsSource::Local);
        }

        #[test]
        fn without_own_lyrics_lrclib_is_offered_not_asked() {
            let dir = tempfile::tempdir().unwrap();
            let mut app = app_in(dir.path());
            app.toggle_lyrics(&egui::Context::default());
            assert_eq!(answer(&mut app), Some(LyricsState::NotAsked));
            // Allowing it asks again, online this time; nothing listens there, so it fails.
            app.lyrics_action(&egui::Context::default(), LyricsAction::AllowOnline);
            assert!(app.settings.lyrics_online);
            assert!(matches!(answer(&mut app), Some(LyricsState::Failed(_))));
        }

        #[test]
        fn nothing_is_looked_for_while_the_lyrics_are_hidden() {
            let dir = tempfile::tempdir().unwrap();
            let mut app = app_in(dir.path());
            app.run_lyrics(&egui::Context::default());
            assert!(app.lyrics.service.is_none());
            assert!(app.lyrics.asked.is_none());
        }

        #[test]
        fn a_click_on_a_line_seeks_there() {
            let dir = tempfile::tempdir().unwrap();
            let mut app = app_in(dir.path());
            app.lyrics_action(&egui::Context::default(), LyricsAction::Seek(12_000));
            assert_eq!(sent_like(&app, &Command::Seek(12_000)), 1);
        }
    }

    mod track_notes {
        use super::*;
        use crate::track_notify::{Notifications, ShowNote, TrackNote};
        use std::sync::Mutex;

        struct Fake(Arc<Mutex<Vec<TrackNote>>>);

        impl ShowNote for Fake {
            fn show(&mut self, note: &TrackNote) -> Result<(), String> {
                self.0.lock().unwrap().push(note.clone());
                Ok(())
            }
        }

        /// An app with tracks -1 and -2 and fake notifications, which land in the list.
        fn app_with(
            on: bool,
        ) -> (
            AriaApp,
            Arc<Mutex<Vec<TrackNote>>>,
            std::sync::mpsc::Sender<()>,
        ) {
            let shown = Arc::new(Mutex::new(Vec::new()));
            let (clicks_tx, clicks) = std::sync::mpsc::channel();
            let deps = AppDeps {
                notifications: Some(Notifications {
                    show: Box::new(Fake(Arc::clone(&shown))),
                    clicks: Some(clicks),
                }),
                ..AppDeps::none()
            };
            let settings = Settings {
                language: Some(Language::En),
                notify_track_change: on,
                ..Settings::default()
            };
            let mut app = AriaApp::new(
                settings,
                Localizer::new(Language::En).unwrap(),
                deps,
                vec![],
            );
            let ctx = egui::Context::default();
            app.handle_event(
                &ctx,
                Event::Opened(Arc::from(vec![
                    opened_track(-1, "First"),
                    opened_track(-2, "Second"),
                ])),
            );
            (app, shown, clicks_tx)
        }

        fn play(app: &mut AriaApp, id: i64) {
            let ctx = egui::Context::default();
            app.handle_event(
                &ctx,
                Event::Player(PlayerView {
                    current: Some(aria_library::TrackId(id)),
                    playing: true,
                    ..PlayerView::default()
                }),
            );
        }

        /// Plays -1, then -2, stepping the notifications at 0 s, 0.1 s and 2 s.
        fn change_track(app: &mut AriaApp) {
            let ctx = egui::Context::default();
            let t0 = Instant::now();
            play(app, -1);
            app.run_track_notes(&ctx, t0);
            play(app, -2);
            app.run_track_notes(&ctx, t0 + Duration::from_millis(100));
            app.run_track_notes(&ctx, t0 + Duration::from_secs(2));
        }

        #[test]
        fn a_new_track_in_the_background_is_shown() {
            let (mut app, shown, _clicks) = app_with(true);
            app.hidden = true;
            change_track(&mut app);
            let shown = shown.lock().unwrap();
            assert_eq!(shown.len(), 1, "{shown:?}");
            assert_eq!(shown[0].title, "Second");
        }

        #[test]
        fn nothing_is_shown_while_aria_is_in_front() {
            let (mut app, shown, _clicks) = app_with(true);
            change_track(&mut app);
            assert!(shown.lock().unwrap().is_empty());
        }

        #[test]
        fn nothing_is_shown_with_the_switch_off() {
            let (mut app, shown, _clicks) = app_with(false);
            app.hidden = true;
            change_track(&mut app);
            assert!(shown.lock().unwrap().is_empty());
        }

        #[test]
        fn nothing_is_shown_while_the_mini_player_is_open() {
            let (mut app, shown, _clicks) = app_with(true);
            app.hidden = true;
            let ctx = egui::Context::default();
            app.toggle_mini(&ctx);
            assert!(app.mini.is_open());
            change_track(&mut app);
            assert!(shown.lock().unwrap().is_empty());
        }

        #[test]
        fn spotify_is_asked_while_minimized_for_notifications_alone() {
            let (mut app, _shown, _clicks) = app_with(true);
            app.spotify.active = aria_core::event::ActivePlayer::Spotify;
            app.window_shown = Some(false);
            app.refresh_spotify_while_minimized(&egui::Context::default(), None);
            assert_eq!(
                sent_like(&app, &Command::Spotify(SpotifyRequest::Refresh)),
                1
            );
        }

        #[test]
        fn a_click_brings_the_window_back() {
            let (mut app, _shown, clicks) = app_with(true);
            app.hidden = true;
            clicks.send(()).unwrap();
            app.run_track_notes(&egui::Context::default(), Instant::now());
            assert!(!app.hidden);
        }
    }

    mod autostart {
        use super::*;
        use std::sync::Mutex;

        /// An app whose "start with the system" calls land in the returned list; `works`
        /// says whether they succeed.
        fn app_with(works: bool, on: bool) -> (AriaApp, Arc<Mutex<Vec<bool>>>) {
            let calls = Arc::new(Mutex::new(Vec::new()));
            let seen = Arc::clone(&calls);
            let deps = AppDeps {
                autostart: Some(Box::new(move |on| {
                    seen.lock().unwrap().push(on);
                    if works {
                        Ok(())
                    } else {
                        Err("no access".to_owned())
                    }
                })),
                ..AppDeps::none()
            };
            let settings = Settings {
                language: Some(Language::En),
                start_with_system: on,
                ..Settings::default()
            };
            let app = AriaApp::new(
                settings,
                Localizer::new(Language::En).unwrap(),
                deps,
                vec![],
            );
            (app, calls)
        }

        #[test]
        fn the_setting_is_applied_once_at_start_and_on_change() {
            let (mut app, calls) = app_with(true, false);
            let ctx = egui::Context::default();
            app.logic_frame(&ctx);
            app.logic_frame(&ctx);
            assert_eq!(*calls.lock().unwrap(), [false], "checked once at start");
            app.settings.start_with_system = true;
            app.logic_frame(&ctx);
            app.logic_frame(&ctx);
            assert_eq!(*calls.lock().unwrap(), [false, true]);
        }

        #[test]
        fn a_failed_change_is_tried_once_and_told() {
            let (mut app, calls) = app_with(false, true);
            let ctx = egui::Context::default();
            app.logic_frame(&ctx);
            app.logic_frame(&ctx);
            assert_eq!(*calls.lock().unwrap(), [true]);
            assert!(
                app.toasts
                    .notices()
                    .any(|notice| notice.key == "notice-autostart-failed"),
                "the user is told"
            );
        }
    }

    mod tray {
        use super::*;
        use crate::tray::{TrayBackend, TrayEvent, TrayFactory, TrayState};
        use std::sync::Mutex;

        struct Fake(Arc<Mutex<Vec<TrayState>>>);

        impl TrayBackend for Fake {
            fn update(&mut self, state: &TrayState) {
                self.0.lock().unwrap().push(state.clone());
            }
        }

        /// What the fake tray saw: every state it showed (the first at its making), how often
        /// it was made, and its event sender.
        #[derive(Clone, Default)]
        struct System {
            states: Arc<Mutex<Vec<TrayState>>>,
            made: Arc<Mutex<usize>>,
            events: Arc<Mutex<Option<std::sync::mpsc::Sender<TrayEvent>>>>,
        }

        impl System {
            fn factory(&self, works: bool) -> TrayFactory {
                let system = self.clone();
                Box::new(move |events, _ctx, state| {
                    *system.made.lock().unwrap() += 1;
                    if !works {
                        return Err("no tray here".to_owned());
                    }
                    *system.events.lock().unwrap() = Some(events);
                    system.states.lock().unwrap().push(state.clone());
                    Ok(Box::new(Fake(Arc::clone(&system.states))) as Box<dyn TrayBackend>)
                })
            }

            fn click(&self, event: TrayEvent) {
                if let Some(events) = &*self.events.lock().unwrap() {
                    events.send(event).unwrap();
                }
            }

            fn made(&self) -> usize {
                *self.made.lock().unwrap()
            }

            fn states(&self) -> Vec<TrayState> {
                self.states.lock().unwrap().clone()
            }
        }

        fn tray_app(system: &System, works: bool, minimize: bool, close: bool) -> AriaApp {
            let settings = Settings {
                language: Some(Language::En),
                minimize_to_tray: minimize,
                close_to_tray: close,
                ..Settings::default()
            };
            let deps = AppDeps {
                tray: Some(system.factory(works)),
                clock: Some(Arc::new(aria_core::PlaybackClock::default())),
                ..AppDeps::none()
            };
            let mut app = AriaApp::new(
                settings,
                Localizer::new(Language::En).unwrap(),
                deps,
                vec![],
            );
            // As with a claimed single instance: starting Aria again shows it.
            app.can_relaunch = true;
            app
        }

        /// One `logic_frame` with the main window `minimized` and, if `close`, its close
        /// button pressed. What it asked of the main window.
        fn frame(
            app: &mut AriaApp,
            ctx: &egui::Context,
            minimized: bool,
            close: bool,
        ) -> Vec<egui::ViewportCommand> {
            let mut raw = egui::RawInput::default();
            let info = egui::ViewportInfo {
                minimized: Some(minimized),
                events: if close {
                    vec![egui::ViewportEvent::Close]
                } else {
                    Vec::new()
                },
                ..egui::ViewportInfo::default()
            };
            raw.viewports.insert(egui::ViewportId::ROOT, info);
            ctx.begin_pass(raw);
            app.logic_frame(ctx);
            let mut out = ctx.end_pass();
            // No painter here to take the fonts' textures.
            out.textures_delta.clear();
            out.viewport_output
                .get(&egui::ViewportId::ROOT)
                .map(|viewport| viewport.commands.clone())
                .unwrap_or_default()
        }

        fn has(commands: &[egui::ViewportCommand], command: &egui::ViewportCommand) -> bool {
            commands.contains(command)
        }

        const HIDE: egui::ViewportCommand = egui::ViewportCommand::Visible(false);

        fn shows(commands: &[egui::ViewportCommand]) -> bool {
            let wanted = [
                egui::ViewportCommand::Visible(true),
                egui::ViewportCommand::Minimized(false),
                egui::ViewportCommand::Focus,
            ];
            commands.windows(3).any(|three| three == wanted)
        }

        /// A library track "Song" by "Ann", loaded and playing.
        fn playing_song(app: &mut AriaApp) {
            let mut track = opened_track(1, "Song");
            track.artist = Some(Arc::from("Ann"));
            track.duration_ms = 60_000;
            app.library.snapshot = Arc::new(aria_library::LibrarySnapshot {
                tracks: vec![track],
                ..aria_library::LibrarySnapshot::default()
            });
            app.player.current = Some(aria_library::TrackId(1));
            app.player.token = 7;
            app.player.duration_ms = 60_000;
            app.player.playing = true;
        }

        #[test]
        fn the_tray_is_made_once_with_the_state() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            frame(&mut app, &ctx, false, false);
            assert_eq!(system.made(), 1);
            let states = system.states();
            assert_eq!(states.len(), 1, "nothing changed, nothing sent again");
            assert_eq!(states[0].tooltip, "Aria");
            assert!(states[0].window_shown);
            assert!(!states[0].playing);
            assert_eq!(states[0].labels.show, "Show Aria");
        }

        #[test]
        fn minimize_to_tray_hides_the_window() {
            let system = System::default();
            let mut app = tray_app(&system, true, true, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            let commands = frame(&mut app, &ctx, true, false);
            assert!(has(&commands, &HIDE), "{commands:?}");
            assert!(app.hidden);
            let last = system.states().last().cloned().unwrap();
            assert!(!last.window_shown);
        }

        #[test]
        fn minimize_without_the_setting_stays_minimized() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            let commands = frame(&mut app, &ctx, true, false);
            assert!(!has(&commands, &HIDE));
            assert!(!app.hidden);
        }

        #[test]
        fn minimize_hides_once_per_minimize() {
            let system = System::default();
            let mut app = tray_app(&system, true, true, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            assert!(has(&frame(&mut app, &ctx, true, false), &HIDE));
            system.click(TrayEvent::Toggle);
            // The system has not caught up yet: the window still reads as minimized.
            let commands = frame(&mut app, &ctx, true, false);
            assert!(shows(&commands), "{commands:?}");
            assert!(!has(&commands, &HIDE), "shown again, not hidden at once");
            assert!(!app.hidden);
            frame(&mut app, &ctx, false, false);
            assert!(has(&frame(&mut app, &ctx, true, false), &HIDE));
        }

        #[test]
        fn close_to_tray_cancels_the_close_and_hides() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, true);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            let commands = frame(&mut app, &ctx, false, true);
            assert!(has(&commands, &egui::ViewportCommand::CancelClose));
            assert!(has(&commands, &HIDE));
            assert!(app.hidden);
        }

        #[test]
        fn close_without_the_setting_quits() {
            let system = System::default();
            let mut app = tray_app(&system, true, true, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            let commands = frame(&mut app, &ctx, false, true);
            assert!(!has(&commands, &egui::ViewportCommand::CancelClose));
            assert!(!has(&commands, &HIDE));
        }

        #[test]
        fn two_close_requests_both_hide() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, true);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            for _ in 0..2 {
                let commands = frame(&mut app, &ctx, false, true);
                assert!(has(&commands, &egui::ViewportCommand::CancelClose));
            }
        }

        #[test]
        fn without_a_tray_close_and_minimize_stay_as_they_are() {
            let system = System::default();
            let mut app = tray_app(&system, false, true, true);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            let commands = frame(&mut app, &ctx, true, true);
            assert!(!has(&commands, &egui::ViewportCommand::CancelClose));
            assert!(!has(&commands, &HIDE));
            assert!(!app.hidden);
            assert_eq!(system.made(), 1, "a failing tray is tried once");
        }

        #[test]
        fn toggle_hides_a_shown_window_and_shows_a_hidden_one() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            system.click(TrayEvent::Toggle);
            assert!(has(&frame(&mut app, &ctx, false, false), &HIDE));
            assert!(app.hidden);
            system.click(TrayEvent::Toggle);
            assert!(shows(&frame(&mut app, &ctx, false, false)));
            assert!(!app.hidden);
            // A minimized window is shown too, not hidden.
            frame(&mut app, &ctx, true, false);
            system.click(TrayEvent::Toggle);
            let commands = frame(&mut app, &ctx, true, false);
            assert!(shows(&commands));
            assert!(!has(&commands, &HIDE));
        }

        #[test]
        fn where_a_window_cannot_hide_close_and_minimize_stay_as_they_are() {
            // Wayland: a window cannot be hidden, only minimized.
            let system = System::default();
            let mut app = tray_app(&system, true, true, true);
            app.cannot_hide = true;
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            let commands = frame(&mut app, &ctx, true, true);
            assert!(!has(&commands, &egui::ViewportCommand::CancelClose));
            assert!(!has(&commands, &HIDE));
            assert!(!app.hidden);
        }

        #[test]
        fn without_a_way_back_nothing_hides() {
            // Linux without the single-instance claim: nothing could show a hidden Aria.
            let system = System::default();
            let mut app = tray_app(&system, true, true, true);
            app.can_relaunch = false;
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            let commands = frame(&mut app, &ctx, true, true);
            assert!(!has(&commands, &egui::ViewportCommand::CancelClose));
            assert!(!has(&commands, &HIDE));
        }

        #[test]
        fn where_a_window_cannot_hide_the_tray_minimizes_it() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, false);
            app.cannot_hide = true;
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            system.click(TrayEvent::Toggle);
            let commands = frame(&mut app, &ctx, false, false);
            assert!(has(&commands, &egui::ViewportCommand::Minimized(true)));
            assert!(!has(&commands, &HIDE));
            assert!(!app.hidden);
            system.click(TrayEvent::Toggle);
            assert!(shows(&frame(&mut app, &ctx, true, false)));
        }

        const SHOW_MINIMIZED: [egui::ViewportCommand; 2] = [
            egui::ViewportCommand::Visible(true),
            egui::ViewportCommand::Minimized(true),
        ];

        fn shows_minimized(commands: &[egui::ViewportCommand]) -> bool {
            commands.windows(2).any(|two| two == SHOW_MINIMIZED)
        }

        fn hidden_start(system: &System, works: bool) -> AriaApp {
            let mut app = tray_app(system, works, false, false);
            app.hidden = true;
            app.hide_on_start = true;
            app
        }

        #[test]
        fn a_hidden_start_waits_in_the_tray() {
            let system = System::default();
            let mut app = hidden_start(&system, true);
            let ctx = egui::Context::default();
            // eframe shows every window after its first frame: Aria hides it again.
            let commands = frame(&mut app, &ctx, false, false);
            assert!(has(&commands, &HIDE), "{commands:?}");
            assert!(!shows_minimized(&commands));
            assert!(!shows(&commands));
            assert!(app.hidden);
            assert!(
                !system.states()[0].window_shown,
                "the menu offers to show Aria"
            );
            assert!(!has(&frame(&mut app, &ctx, false, false), &HIDE), "once");
        }

        #[test]
        fn a_hidden_start_without_a_tray_shows_minimized() {
            let system = System::default();
            let mut app = hidden_start(&system, false);
            let ctx = egui::Context::default();
            assert!(shows_minimized(&frame(&mut app, &ctx, false, false)));
            assert!(!app.hidden);
            assert!(
                !shows_minimized(&frame(&mut app, &ctx, false, false)),
                "once"
            );
        }

        #[test]
        fn a_hidden_start_with_no_tray_at_all_shows_minimized() {
            let mut app = AriaApp::new(
                Settings::default(),
                Localizer::new(Language::En).unwrap(),
                AppDeps {
                    start_hidden: true,
                    ..AppDeps::none()
                },
                vec![],
            );
            assert!(app.hidden, "start_hidden starts hidden");
            let ctx = egui::Context::default();
            assert!(shows_minimized(&frame(&mut app, &ctx, false, false)));
            assert!(!app.hidden);
        }

        #[test]
        fn a_hidden_start_where_hiding_fails_shows_minimized() {
            let system = System::default();
            let mut app = hidden_start(&system, true);
            app.cannot_hide = true;
            let ctx = egui::Context::default();
            assert!(shows_minimized(&frame(&mut app, &ctx, false, false)));
            assert!(!app.hidden);
        }

        #[test]
        fn quit_from_the_tray_closes_for_real() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, true);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            system.click(TrayEvent::Toggle);
            frame(&mut app, &ctx, false, false);
            system.click(TrayEvent::Quit);
            let commands = frame(&mut app, &ctx, false, false);
            assert!(has(&commands, &egui::ViewportCommand::Close));
            let commands = frame(&mut app, &ctx, false, true);
            assert!(!has(&commands, &egui::ViewportCommand::CancelClose));
        }

        #[test]
        fn an_update_install_is_never_cancelled() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, true);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            ctx.begin_pass(egui::RawInput::default());
            app.update_event(
                &ctx,
                UpdateEvent::Install(std::path::PathBuf::from("Aria-9.9.9-setup.exe")),
            );
            ctx.end_pass().textures_delta.clear();
            let commands = frame(&mut app, &ctx, false, true);
            assert!(!has(&commands, &egui::ViewportCommand::CancelClose));
        }

        #[test]
        fn tray_play_next_previous_become_commands() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            for event in [TrayEvent::TogglePlay, TrayEvent::Next, TrayEvent::Previous] {
                system.click(event);
            }
            frame(&mut app, &ctx, false, false);
            for command in [Command::TogglePlay, Command::Next, Command::Previous] {
                assert_eq!(sent_like(&app, &command), 1, "{command:?}");
            }
        }

        #[test]
        fn a_hidden_window_counts_as_not_shown() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            system.click(TrayEvent::Toggle);
            frame(&mut app, &ctx, false, false);
            frame(&mut app, &ctx, false, false);
            assert_eq!(sent_like(&app, &Command::WindowShown(false)), 1);
        }

        #[test]
        fn the_tray_follows_the_track_and_playing() {
            let system = System::default();
            let mut app = tray_app(&system, true, false, false);
            let ctx = egui::Context::default();
            frame(&mut app, &ctx, false, false);
            playing_song(&mut app);
            frame(&mut app, &ctx, false, false);
            frame(&mut app, &ctx, false, false);
            let states = system.states();
            assert_eq!(states.len(), 2, "one change, one update");
            assert_eq!(states[1].tooltip, "Song – Ann");
            assert!(states[1].playing);
        }
    }

    mod media {
        use super::*;
        use crate::media_controls::{MediaBackend, MediaEvent, MediaFactory, NowPlaying};
        use std::sync::Mutex;

        #[derive(Clone, Debug, PartialEq)]
        enum Call {
            Metadata(Option<NowPlaying>),
            Playback(Option<bool>, u64),
        }

        struct Fake(Arc<Mutex<Vec<Call>>>);

        impl MediaBackend for Fake {
            fn metadata(&mut self, meta: Option<&NowPlaying>) {
                self.0.lock().unwrap().push(Call::Metadata(meta.cloned()));
            }
            fn playback(&mut self, playing: Option<bool>, position_ms: u64) {
                self.0
                    .lock()
                    .unwrap()
                    .push(Call::Playback(playing, position_ms));
            }
        }

        /// What the fake system saw: the calls, how often it was made, and its event sender.
        #[derive(Clone, Default)]
        struct System {
            calls: Arc<Mutex<Vec<Call>>>,
            made: Arc<Mutex<usize>>,
            events: Arc<Mutex<Option<std::sync::mpsc::Sender<MediaEvent>>>>,
        }

        impl System {
            fn factory(&self, works: bool) -> MediaFactory {
                let system = self.clone();
                Box::new(move |_hwnd, events, _ctx| {
                    *system.made.lock().unwrap() += 1;
                    if !works {
                        return Err("no media session here".to_owned());
                    }
                    *system.events.lock().unwrap() = Some(events);
                    Ok(Box::new(Fake(Arc::clone(&system.calls))) as Box<dyn MediaBackend>)
                })
            }

            fn press(&self, event: MediaEvent) {
                if let Some(events) = &*self.events.lock().unwrap() {
                    events.send(event).unwrap();
                }
            }

            fn made(&self) -> usize {
                *self.made.lock().unwrap()
            }

            fn last_metadata(&self) -> Option<Option<NowPlaying>> {
                self.calls
                    .lock()
                    .unwrap()
                    .iter()
                    .rev()
                    .find_map(|call| match call {
                        Call::Metadata(meta) => Some(meta.clone()),
                        Call::Playback(..) => None,
                    })
            }
        }

        fn media_app(system: &System, works: bool) -> AriaApp {
            let settings = Settings {
                language: Some(Language::En),
                ..Settings::default()
            };
            let deps = AppDeps {
                media: Some(system.factory(works)),
                clock: Some(Arc::new(aria_core::PlaybackClock::default())),
                ..AppDeps::none()
            };
            let mut app = AriaApp::new(
                settings,
                Localizer::new(Language::En).unwrap(),
                deps,
                vec![],
            );
            // What eframe's frame gives on Windows; tests have no window.
            app.window_handle = Some(1);
            app
        }

        /// A library track "Song" by "Ann" on "LP", loaded and playing at 1 s.
        fn playing_song(app: &mut AriaApp) {
            let mut track = opened_track(1, "Song");
            track.artist = Some(Arc::from("Ann"));
            track.album = Some(Arc::from("LP"));
            track.duration_ms = 60_000;
            app.library.snapshot = Arc::new(aria_library::LibrarySnapshot {
                tracks: vec![track],
                ..aria_library::LibrarySnapshot::default()
            });
            app.player.current = Some(aria_library::TrackId(1));
            app.player.token = 7;
            app.player.duration_ms = 60_000;
            app.player.playing = true;
            if let Some(clock) = &app.clock {
                clock.publish(aria_core::ClockReading {
                    token: 7,
                    position_ms: 1_000,
                    playing: true,
                });
            }
        }

        #[test]
        fn media_keys_become_player_commands() {
            let system = System::default();
            let mut app = media_app(&system, true);
            playing_song(&mut app);
            let ctx = egui::Context::default();
            app.logic_frame(&ctx);
            for event in [
                MediaEvent::Toggle,
                MediaEvent::Next,
                MediaEvent::Previous,
                MediaEvent::SetPosition(5_000),
            ] {
                system.press(event);
            }
            app.logic_frame(&ctx);
            for command in [
                Command::TogglePlay,
                Command::Next,
                Command::Previous,
                Command::Seek(5_000),
            ] {
                assert_eq!(sent_like(&app, &command), 1, "{command:?}");
            }
        }

        #[test]
        fn raise_shows_the_window() {
            let system = System::default();
            let app = media_app(&system, true);
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1200.0, 780.0))
                .build_ui_state(
                    |ui, app: &mut AriaApp| {
                        app.logic_frame(&ui.ctx().clone());
                        app.show(ui);
                    },
                    app,
                );
            harness.run();
            system.press(MediaEvent::Raise);
            harness.step();
            let focused = harness
                .output()
                .viewport_output
                .values()
                .flat_map(|viewport| viewport.commands.iter())
                .any(|command| matches!(command, egui::ViewportCommand::Focus));
            assert!(focused);
        }

        #[test]
        fn the_playing_track_reaches_the_system() {
            let system = System::default();
            let mut app = media_app(&system, true);
            playing_song(&mut app);
            app.logic_frame(&egui::Context::default());
            let meta = system.last_metadata().flatten().unwrap();
            assert_eq!(meta.title, "Song");
            assert_eq!(meta.artist, "Ann");
            assert_eq!(meta.album.as_deref(), Some("LP"));
            assert_eq!(meta.duration_ms, Some(60_000));
            assert_eq!(meta.cover_url, None, "no thumbnail file");
            assert!(meta.playing);
            assert_eq!(meta.position_ms, 1_000);
        }

        #[test]
        fn nothing_playing_shows_stopped() {
            let system = System::default();
            let mut app = media_app(&system, true);
            app.logic_frame(&egui::Context::default());
            assert_eq!(system.last_metadata(), Some(None));
        }

        #[test]
        fn turning_the_setting_off_drops_the_controls() {
            let system = System::default();
            let mut app = media_app(&system, true);
            playing_song(&mut app);
            let ctx = egui::Context::default();
            app.logic_frame(&ctx);
            assert_eq!(system.made(), 1);
            system.press(MediaEvent::Toggle);
            app.settings.media_controls = false;
            app.logic_frame(&ctx);
            app.logic_frame(&ctx);
            assert_eq!(sent_like(&app, &Command::TogglePlay), 0);
            assert_eq!(system.made(), 1);
            app.settings.media_controls = true;
            app.logic_frame(&ctx);
            assert_eq!(system.made(), 2);
        }

        /// The bar shows Spotify, playing "Tune" (3 min) at `progress_ms`.
        fn spotify_playing(app: &mut AriaApp, progress_ms: u64) {
            app.spotify.active = aria_core::event::ActivePlayer::Spotify;
            app.spotify.playback = Some(Arc::new(aria_core::spotify_service::SpotifyPlayback {
                state: aria_core::PlaybackState {
                    device: None,
                    item: Some(aria_core::NowItem::Track(aria_core::SpTrack {
                        uri: Some("spotify:track:t1".to_owned()),
                        name: "Tune".to_owned(),
                        artists: vec!["Bo".to_owned()],
                        album: "EP".to_owned(),
                        album_uri: None,
                        duration_ms: 180_000,
                        image: None,
                        image_large: None,
                    })),
                    progress_ms,
                    playing: true,
                    shuffle: false,
                    repeat: aria_core::RepeatState::Off,
                },
                at: Instant::now(),
            }));
        }

        fn refreshes(app: &AriaApp) -> usize {
            sent_like(app, &Command::Spotify(SpotifyRequest::Refresh))
        }

        #[test]
        fn spotify_is_asked_while_minimized() {
            let system = System::default();
            let mut app = media_app(&system, true);
            spotify_playing(&mut app, 10_000);
            app.window_shown = Some(false);
            let ctx = egui::Context::default();
            app.run_media_controls(&ctx);
            assert_eq!(refreshes(&app), 1);
            app.run_media_controls(&ctx);
            assert_eq!(refreshes(&app), 1, "not again within the period");
        }

        #[test]
        fn the_end_of_a_spotify_track_asks_for_the_next() {
            let system = System::default();
            let mut app = media_app(&system, true);
            spotify_playing(&mut app, 10_000);
            app.window_shown = Some(false);
            let ctx = egui::Context::default();
            app.run_media_controls(&ctx);
            spotify_playing(&mut app, 180_000);
            app.run_media_controls(&ctx);
            assert_eq!(refreshes(&app), 2);
            app.run_media_controls(&ctx);
            assert_eq!(refreshes(&app), 2, "once per track end");
        }

        #[test]
        fn spotify_is_not_asked_while_shown() {
            let system = System::default();
            let mut app = media_app(&system, true);
            spotify_playing(&mut app, 180_000);
            app.window_shown = Some(true);
            app.run_media_controls(&egui::Context::default());
            assert_eq!(refreshes(&app), 0);
        }

        #[test]
        fn a_failing_factory_is_tried_once() {
            let system = System::default();
            let mut app = media_app(&system, false);
            let ctx = egui::Context::default();
            for _ in 0..3 {
                app.logic_frame(&ctx);
            }
            assert_eq!(system.made(), 1);
        }
    }

    mod updates {
        use super::*;
        use aria_core::settings::UpdateChecks;
        use aria_core::update_service::{UpdateEvent, UpdateRequest, UpdateStatus};
        use egui_kittest::kittest::Queryable as _;

        fn v036() -> aria_update::Version {
            aria_update::Version::new(0, 3, 6)
        }

        fn sent_settings(app: &AriaApp) -> Vec<Settings> {
            app.sent
                .borrow()
                .iter()
                .filter_map(|command| match command {
                    Command::UpdateSettings(settings) => Some(settings.clone()),
                    _ => None,
                })
                .collect()
        }

        #[test]
        fn the_card_shows_until_answered() {
            let mut harness = dialog_harness(aria_library::Collections::default());
            let title = english("update-card-title");
            harness.get_by_label(&title);
            harness
                .get_by_role_and_label(egui::accesskit::Role::Button, &english("update-card-later"))
                .click();
            harness.run();
            let saved = sent_settings(harness.state());
            assert_eq!(
                saved.last().map(|s| s.update_checks),
                Some(UpdateChecks::Off)
            );
            assert_eq!(harness.state().settings.update_checks, UpdateChecks::Off);
            assert!(harness.query_by_label(&title).is_none());
        }

        #[test]
        fn turn_on_saves_on() {
            let mut harness = dialog_harness(aria_library::Collections::default());
            harness
                .get_by_role_and_label(egui::accesskit::Role::Button, &english("update-card-on"))
                .click();
            harness.run();
            let saved = sent_settings(harness.state());
            assert_eq!(
                saved.last().map(|s| s.update_checks),
                Some(UpdateChecks::On)
            );
            assert!(
                harness
                    .query_by_label(&english("update-card-title"))
                    .is_none()
            );
        }

        #[test]
        fn an_answered_card_stays_away() {
            let mut app = app(vec![]);
            app.settings.update_checks = UpdateChecks::Off;
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1200.0, 780.0))
                .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app);
            harness.run();
            assert!(
                harness
                    .query_by_label(&english("update-card-title"))
                    .is_none()
            );
        }

        #[test]
        fn checked_is_stored_in_settings() {
            let ctx = egui::Context::default();
            let mut app = plain_app();
            app.handle_event(&ctx, Event::Update(UpdateEvent::Checked(1_800_000_000)));
            assert_eq!(app.settings.update_checked_at, Some(1_800_000_000));
            assert_eq!(
                sent_settings(&app).last().and_then(|s| s.update_checked_at),
                Some(1_800_000_000)
            );
        }

        #[test]
        fn the_sidebar_button_appears_only_when_ready_or_available() {
            let mut harness = dialog_harness(aria_library::Collections::default());
            let restart = english("update-restart");
            assert!(harness.query_by_label(&restart).is_none());
            let ctx = harness.ctx.clone();
            harness.state_mut().handle_event(
                &ctx,
                Event::Update(UpdateEvent::Status(UpdateStatus::Downloading {
                    version: v036(),
                    percent: 10,
                })),
            );
            harness.run();
            assert!(harness.query_by_label(&restart).is_none());
            harness.state_mut().handle_event(
                &ctx,
                Event::Update(UpdateEvent::Status(UpdateStatus::Ready(v036()))),
            );
            harness.run();
            harness
                .get_by_role_and_label(egui::accesskit::Role::Button, &restart)
                .click();
            harness.run();
            assert_eq!(
                sent_like(harness.state(), &Command::Update(UpdateRequest::Install)),
                1
            );
        }

        #[test]
        fn the_sidebar_says_a_new_version_is_out() {
            let mut harness = dialog_harness(aria_library::Collections::default());
            let ctx = harness.ctx.clone();
            harness.state_mut().handle_event(
                &ctx,
                Event::Update(UpdateEvent::Status(UpdateStatus::Available {
                    version: v036(),
                    page: "https://github.com/Hixenov/Aria/releases/tag/v0.3.6".to_owned(),
                })),
            );
            harness.run();
            let mut args = aria_core::i18n::FluentArgs::new();
            args.set("version", "0.3.6");
            let label = Localizer::new(Language::En)
                .unwrap()
                .tr_args("update-available", &args)
                .into_owned();
            harness
                .get_by_role_and_label(egui::accesskit::Role::Button, &label)
                .click();
            harness.step();
            let opened: Vec<String> = harness
                .output()
                .platform_output
                .commands
                .iter()
                .filter_map(|command| match command {
                    egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(
                opened,
                ["https://github.com/Hixenov/Aria/releases/tag/v0.3.6"]
            );
        }

        #[test]
        fn install_closes_and_launches_after_shutdown() {
            let launched: Arc<std::sync::Mutex<Vec<PathBuf>>> = Arc::default();
            let mut app = app(vec![]);
            {
                let launched = Arc::clone(&launched);
                app.deps.launcher = Some(Box::new(move |path: &std::path::Path| {
                    launched
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(path.to_path_buf());
                    Ok(())
                }));
            }
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1200.0, 780.0))
                .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app);
            harness.run();
            let ctx = harness.ctx.clone();
            let installer = PathBuf::from("C:/cache/updates/Aria-0.3.6-setup.exe");
            harness
                .state_mut()
                .handle_event(&ctx, Event::Update(UpdateEvent::Install(installer.clone())));
            harness.step();
            let closes = harness
                .output()
                .viewport_output
                .values()
                .flat_map(|viewport| viewport.commands.iter())
                .filter(|command| matches!(command, egui::ViewportCommand::Close))
                .count();
            assert_eq!(closes, 1);
            assert!(
                launched.lock().unwrap().is_empty(),
                "not before Aria has shut down"
            );
            eframe::App::on_exit(harness.state_mut(), None);
            assert_eq!(*launched.lock().unwrap(), [installer]);
        }
    }

    #[test]
    fn the_spotify_name_dialog_creates_on_spotify() {
        use egui_kittest::kittest::Queryable as _;
        let mut harness = dialog_harness(aria_library::Collections::default());
        let ctx = harness.ctx.clone();
        harness.state_mut().handle_page_action(
            &ctx,
            PageAction::AskSpotifyPlaylistName {
                first: Some("spotify:track:t1".to_owned()),
            },
        );
        harness.run();
        let label = english("playlist-name-label");
        harness
            .get_by_role_and_label(egui::accesskit::Role::TextInput, &label)
            .focus();
        harness.run();
        harness
            .get_by_role_and_label(egui::accesskit::Role::TextInput, &label)
            .type_text("Mix");
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        let command = Command::Spotify(SpotifyRequest::CreatePlaylist {
            name: "Mix".to_owned(),
            first: Some("spotify:track:t1".to_owned()),
        });
        assert_eq!(sent_like(harness.state(), &command), 1);
        assert!(harness.state().name_dialog.is_none());
    }

    fn sound_view(id: i64, name: &str) -> aria_core::soundboard::SoundView {
        aria_core::soundboard::SoundView {
            id: aria_core::SoundId(id),
            name: name.into(),
            volume: 1.0,
            hotkey: None,
            missing: false,
            playing: false,
        }
    }

    #[test]
    fn rename_opens_the_name_dialog_with_the_current_name() {
        use egui_kittest::kittest::{NodeT as _, Queryable as _};
        let mut harness = dialog_harness(aria_library::Collections::default());
        let ctx = harness.ctx.clone();
        let state = SoundboardState {
            sounds: vec![sound_view(3, "Airhorn")],
        };
        harness
            .state_mut()
            .handle_event(&ctx, Event::Soundboard(Arc::new(state)));
        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskSoundName(aria_core::SoundId(3)));
        harness.run();
        assert!(harness.state().modal_open());

        let label = english("playlist-name-label");
        let field = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, &label);
        assert_eq!(field.accesskit_node().value().as_deref(), Some("Airhorn"));

        // 50 characters are the most a sound's name can have.
        let confirm = english("sound-rename");
        let field = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, &label);
        field.focus();
        harness.run();
        harness.state_mut().name_dialog =
            Some((NameFor::Sound(aria_core::SoundId(3)), "x".repeat(51)));
        harness.run();
        let button = harness.get_by_role_and_label(egui::accesskit::Role::Button, &confirm);
        assert!(button.accesskit_node().is_disabled(), "51 characters");
        harness.state_mut().name_dialog =
            Some((NameFor::Sound(aria_core::SoundId(3)), "x".repeat(50)));
        harness.run();
        let button = harness.get_by_role_and_label(egui::accesskit::Role::Button, &confirm);
        assert!(!button.accesskit_node().is_disabled(), "50 characters");
        button.click();
        harness.run();
        let command = Command::RenameSound {
            id: aria_core::SoundId(3),
            name: "x".repeat(50),
        };
        assert_eq!(sent_like(harness.state(), &command), 1);
        assert!(!harness.state().modal_open());
    }

    #[test]
    fn the_sound_actions_become_commands() {
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        let id = aria_core::SoundId(4);
        for (action, command) in [
            (PageAction::PlaySound(id), Command::PlaySound(id)),
            (PageAction::StopSounds, Command::StopSounds),
            (PageAction::RemoveSound(id), Command::RemoveSound(id)),
            (
                PageAction::SetSoundVolume { id, volume: 0.25 },
                Command::SetSoundVolume { id, volume: 0.25 },
            ),
        ] {
            app.handle_page_action(&ctx, action);
            assert_eq!(sent_like(&app, &command), 1, "{command:?}");
        }
        // The hotkey dialogs send nothing until they are confirmed, and none opens for a sound
        // the soundboard does not have.
        let before = app.sent.borrow().len();
        app.handle_page_action(&ctx, PageAction::AskSoundHotkey(id));
        app.handle_page_action(&ctx, PageAction::AskStopHotkey);
        assert_eq!(app.sent.borrow().len(), before);
    }

    #[test]
    fn the_name_dialog_closes_on_escape() {
        let mut harness = dialog_harness(aria_library::Collections::default());
        let ctx = harness.ctx.clone();
        harness.state_mut().handle_page_action(
            &ctx,
            PageAction::AskPlaylistName(NameFor::New { first: None }),
        );
        harness.run();
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(harness.state().name_dialog.is_none());
        assert!(!harness.state().modal_open());
        // The first frame tells the backend the window is shown and whether Spotify may play
        // in Aria; nothing else goes.
        assert!(
            harness.state().sent.borrow().iter().all(|c| matches!(
                c,
                Command::WindowShown(true) | Command::Spotify(SpotifyRequest::PlayInAria { .. })
            )),
            "Escape sent something"
        );
    }

    #[test]
    fn the_name_dialog_renames() {
        use egui_kittest::kittest::Queryable as _;
        let id = aria_library::PlaylistId(5);
        let collections =
            aria_library::Collections::new(vec![], vec![playlist(5, "Old name")], vec![]);
        let mut harness = dialog_harness(collections);
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskPlaylistName(NameFor::Rename(id)));
        harness.run();

        let label = english("playlist-name-label");
        let field = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, &label);
        assert_eq!(field.value().as_deref(), Some("Old name"));

        if let Some((_, text)) = &mut harness.state_mut().name_dialog {
            *text = "  New name ".to_owned();
        }
        harness.run();
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, &english("playlist-rename"))
            .click();
        harness.run();
        let command = Command::RenamePlaylist {
            id,
            name: "New name".to_owned(),
        };
        assert_eq!(sent_like(harness.state(), &command), 1);
        assert!(harness.state().name_dialog.is_none());
        assert!(!harness.state().modal_open());
    }

    #[test]
    fn space_is_ignored_with_a_modal_open() {
        let mut harness = space_harness();
        harness.state_mut().page_dialog_open = true;
        harness.key_press(egui::Key::Space);
        harness.run();
        assert_eq!(toggles_sent(&harness), 0, "Space played behind a dialog");
    }

    #[test]
    fn the_two_dialogs_hold_the_app_independently() {
        let mut harness = dialog_harness(aria_library::Collections::default());
        assert!(!harness.state().modal_open());
        let ctx = harness.ctx.clone();
        harness.state_mut().page_dialog_open = true;
        harness.state_mut().handle_page_action(
            &ctx,
            PageAction::AskPlaylistName(NameFor::New { first: None }),
        );
        harness.run();
        harness.state_mut().page_dialog_open = false;
        assert!(
            harness.state().modal_open(),
            "closing the Settings dialog released the name dialog's hold"
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(!harness.state().modal_open());
    }

    // Global hotkeys, with a fake system behind them.

    fn key(text: &str) -> Hotkey {
        text.parse()
            .unwrap_or_else(|err| panic!("{text} is a hotkey: {err}"))
    }

    fn keyed(id: i64, name: &str, hotkey: &str) -> aria_core::soundboard::SoundView {
        aria_core::soundboard::SoundView {
            hotkey: Some(key(hotkey)),
            ..sound_view(id, name)
        }
    }

    /// The app on the Soundboard page with `sounds`, over a fake system the test keeps a handle
    /// to.
    fn hotkey_harness(
        sounds: Vec<aria_core::soundboard::SoundView>,
        fake: &crate::hotkeys::fake::Fake,
    ) -> Harness<'static, AriaApp> {
        let mut app = app(vec![]);
        app.hotkeys = Hotkeys::new(Box::new(fake.clone()));
        app.hotkeys_available = true;
        let ctx = egui::Context::default();
        app.handle_event(
            &ctx,
            Event::Soundboard(Arc::new(SoundboardState { sounds })),
        );
        app.history.navigate(Route::Soundboard);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 780.0))
            .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), app);
        harness.run();
        harness
    }

    fn set_hotkey_sent(app: &AriaApp) -> Vec<Command> {
        app.sent
            .borrow()
            .iter()
            .filter(|command| matches!(command, Command::SetSoundHotkey { .. }))
            .cloned()
            .collect()
    }

    fn plays_sent(app: &AriaApp, id: i64) -> usize {
        sent_like(app, &Command::PlaySound(aria_core::SoundId(id)))
    }

    fn click(harness: &mut Harness<'_, AriaApp>, key: &str) {
        use egui_kittest::kittest::Queryable as _;
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, &english(key))
            .click();
        harness.run();
    }

    #[test]
    fn a_press_plays_its_sound_and_stop_all_stops_them() {
        let fake = crate::hotkeys::fake::Fake::default();
        let mut harness = hotkey_harness(vec![keyed(1, "Airhorn", "Ctrl+1")], &fake);
        let ctx = harness.ctx.clone();
        let mut settings = harness.state().settings.clone();
        settings.stop_sounds_hotkey = Some(key("F9"));
        harness.state_mut().update_settings(&ctx, settings);
        harness.run();
        let registered: std::collections::HashSet<Hotkey> = [key("Ctrl+1"), key("F9")].into();
        assert_eq!(fake.registered(), registered);

        fake.press(key("Ctrl+1"));
        fake.press(key("F9"));
        harness.run();
        assert_eq!(plays_sent(harness.state(), 1), 1);
        assert_eq!(sent_like(harness.state(), &Command::StopSounds), 1);
    }

    #[test]
    fn the_switch_off_unregisters_every_hotkey_and_keeps_them() {
        let fake = crate::hotkeys::fake::Fake::default();
        let mut harness = hotkey_harness(vec![keyed(1, "Airhorn", "Ctrl+1")], &fake);
        let ctx = harness.ctx.clone();
        let mut settings = harness.state().settings.clone();
        settings.global_hotkeys = false;
        harness.state_mut().update_settings(&ctx, settings.clone());
        harness.run();
        assert!(fake.registered().is_empty());
        fake.press(key("Ctrl+1"));
        harness.run();
        assert_eq!(plays_sent(harness.state(), 1), 0, "fired while off");
        assert!(
            set_hotkey_sent(harness.state()).is_empty(),
            "the hotkey was dropped"
        );

        settings.global_hotkeys = true;
        harness.state_mut().update_settings(&ctx, settings);
        harness.run();
        assert_eq!(fake.registered(), [key("Ctrl+1")].into());
    }

    #[test]
    fn a_hotkey_the_system_refuses_is_not_saved() {
        let fake = crate::hotkeys::fake::Fake::default();
        fake.take(key("Ctrl+Alt+K"));
        let mut harness = hotkey_harness(vec![sound_view(1, "Airhorn")], &fake);
        let ctx = harness.ctx.clone();
        let id = aria_core::SoundId(1);

        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskSoundHotkey(id));
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::CTRL | egui::Modifiers::ALT, egui::Key::K);
        harness.run();
        click(&mut harness, "settings-confirm");
        assert!(
            set_hotkey_sent(harness.state()).is_empty(),
            "a refused hotkey was saved"
        );
        let unavailable = harness
            .state()
            .toasts
            .notices()
            .filter(|notice| notice.key == "hotkey-unavailable")
            .count();
        assert_eq!(unavailable, 1);
        assert!(harness.state().hotkey_dialog.is_none());
        assert!(
            fake.registered().is_empty(),
            "the check left a hotkey behind"
        );

        // One the system accepts is saved, and is not left registered by the check.
        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskSoundHotkey(id));
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::CTRL | egui::Modifiers::ALT, egui::Key::J);
        harness.run();
        click(&mut harness, "settings-confirm");
        let expected = Command::SetSoundHotkey {
            id,
            hotkey: Some(key("Ctrl+Alt+J")),
        };
        assert_eq!(sent_like(harness.state(), &expected), 1);
        assert_eq!(set_hotkey_sent(harness.state()).len(), 1);
        assert!(
            fake.registered().is_empty(),
            "registered before the soundboard has it"
        );
    }

    #[test]
    fn a_hotkey_another_sound_has_is_refused_before_anything_is_sent() {
        use egui_kittest::kittest::{NodeT as _, Queryable as _};
        let fake = crate::hotkeys::fake::Fake::default();
        let sounds = vec![keyed(1, "Airhorn", "Ctrl+1"), sound_view(2, "Rimshot")];
        let mut harness = hotkey_harness(sounds, &fake);
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskSoundHotkey(aria_core::SoundId(2)));
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Num1);
        harness.run();
        harness.get_by_label(&english("hotkey-taken"));
        let label = english("settings-confirm");
        let confirm = harness.get_by_role_and_label(egui::accesskit::Role::Button, &label);
        assert!(confirm.accesskit_node().is_disabled());
        assert!(set_hotkey_sent(harness.state()).is_empty());
    }

    #[test]
    fn the_stop_all_hotkey_is_saved_in_the_settings_and_cleared_with_delete() {
        let fake = crate::hotkeys::fake::Fake::default();
        let mut harness = hotkey_harness(vec![], &fake);
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskStopHotkey);
        harness.run();
        harness.key_press(egui::Key::F9);
        harness.run();
        click(&mut harness, "settings-confirm");
        assert_eq!(harness.state().settings.stop_sounds_hotkey, Some(key("F9")));
        assert_eq!(fake.registered(), [key("F9")].into());

        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskStopHotkey);
        harness.run();
        harness.key_press(egui::Key::Delete);
        harness.run();
        assert_eq!(harness.state().settings.stop_sounds_hotkey, None);
        assert!(fake.registered().is_empty());
    }

    #[test]
    fn inactive_hotkeys_are_marked_on_their_tiles_and_counted_in_one_notice() {
        use egui_kittest::kittest::{NodeT as _, Queryable as _};
        let fake = crate::hotkeys::fake::Fake::default();
        fake.take(key("Ctrl+1"));
        fake.take(key("Ctrl+2"));
        let sounds = vec![
            keyed(1, "Airhorn", "Ctrl+1"),
            keyed(2, "Rimshot", "Ctrl+2"),
            keyed(3, "Gong", "Ctrl+3"),
        ];
        let mut harness = hotkey_harness(sounds.clone(), &fake);

        let hint = english("hotkey-inactive-hint");
        let description = |harness: &Harness<'_, AriaApp>, name: &str| {
            harness
                .get_by_role_and_label(egui::accesskit::Role::Button, name)
                .accesskit_node()
                .description()
        };
        assert_eq!(
            description(&harness, "Airhorn").as_deref(),
            Some(format!("Ctrl+1. {hint}").as_str())
        );
        assert_eq!(
            description(&harness, "Rimshot").as_deref(),
            Some(format!("Ctrl+2. {hint}").as_str())
        );
        assert_eq!(description(&harness, "Gong").as_deref(), Some("Ctrl+3"));

        let inactive = |harness: &Harness<'_, AriaApp>| -> Vec<Notice> {
            harness
                .state()
                .toasts
                .notices()
                .filter(|notice| notice.key == "hotkeys-inactive")
                .cloned()
                .collect()
        };
        let notices = inactive(&harness);
        assert_eq!(notices, [hotkeys_inactive(2)]);
        let text = Localizer::new(Language::En)
            .expect("the English locale loads")
            .tr_args(notices[0].key, &notices[0].fluent_args())
            .into_owned();
        assert!(text.starts_with("2 hotkeys don't work"), "{text}");

        // The same refusals again say nothing new.
        harness.state_mut().toasts = Toasts::new(player_bar::HEIGHT);
        let ctx = harness.ctx.clone();
        harness.state_mut().handle_event(
            &ctx,
            Event::Soundboard(Arc::new(SoundboardState { sounds })),
        );
        harness.run();
        assert!(inactive(&harness).is_empty(), "the notice was repeated");
        assert_eq!(fake.registered(), [key("Ctrl+3")].into());

        // One more refused replaces the notice on screen with one that counts three.
        harness.state_mut().notify(&ctx, hotkeys_inactive(2));
        fake.take(key("F9"));
        let mut settings = harness.state().settings.clone();
        settings.stop_sounds_hotkey = Some(key("F9"));
        harness.state_mut().update_settings(&ctx, settings);
        harness.run();
        assert_eq!(inactive(&harness), [hotkeys_inactive(3)]);
    }

    #[test]
    fn hotkeys_do_not_fire_while_the_hotkey_dialog_is_open() {
        let fake = crate::hotkeys::fake::Fake::default();
        let mut harness = hotkey_harness(vec![keyed(1, "Airhorn", "Ctrl+1")], &fake);
        let ctx = harness.ctx.clone();
        fake.press(key("Ctrl+1"));
        harness.run();
        assert_eq!(plays_sent(harness.state(), 1), 1);

        harness
            .state_mut()
            .handle_page_action(&ctx, PageAction::AskSoundHotkey(aria_core::SoundId(1)));
        harness.run();
        assert!(harness.state().modal_open());
        assert!(fake.registered().is_empty(), "registered behind the dialog");
        fake.press(key("Ctrl+1"));
        harness.run();
        assert_eq!(plays_sent(harness.state(), 1), 1, "fired behind the dialog");

        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(!harness.state().modal_open());
        assert_eq!(fake.registered(), [key("Ctrl+1")].into());
        fake.press(key("Ctrl+1"));
        harness.run();
        assert_eq!(plays_sent(harness.state(), 1), 2);
    }

    #[test]
    fn without_the_system_manager_every_hotkey_is_inactive() {
        // `AppDeps::none()` brings no manager.
        let mut app = app(vec![]);
        let ctx = egui::Context::default();
        let sounds = vec![keyed(1, "Airhorn", "Ctrl+1")];
        app.handle_event(
            &ctx,
            Event::Soundboard(Arc::new(SoundboardState { sounds })),
        );
        app.run_hotkeys(&ctx);
        assert_eq!(app.inactive_hotkeys, [key("Ctrl+1")]);
        assert!(!app.hotkeys.any_registered());
        // The notice does not blame other programs.
        let keys: Vec<&str> = app.toasts.notices().map(|notice| notice.key).collect();
        assert_eq!(keys, ["hotkeys-unavailable"]);
    }

    #[test]
    fn a_window_never_drawn_still_takes_in_events_and_syncs_its_hotkeys() {
        // Started minimized, eframe runs only `logic`: no frame is ever drawn here.
        let woke = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&woke);
        let waker: Waker = Arc::new(move || flag.store(true, Ordering::SeqCst));
        let services = BackendServices {
            spotify: None,
            update: None,
            library: None,
            output: Box::new(FakeFactory::new(OutputFormat {
                sample_rate: 48_000,
                channels: 2,
            })),
            capture: Box::new(
                FakeCapture::new(CaptureFormat {
                    sample_rate: 48_000,
                    channels: 1,
                })
                .0,
            ),
            settings: Settings::default(),
        };
        let backend = Backend::start(None, services, waker, BackendConfig::default())
            .expect("the backend starts");
        let deps = AppDeps {
            backend: Some(backend),
            ..AppDeps::none()
        };
        let settings = Settings {
            language: Some(Language::En),
            stop_sounds_hotkey: Some(key("F9")),
            ..Settings::default()
        };
        let localizer = Localizer::new(Language::En).expect("the English locale loads");
        let mut app = AriaApp::new(settings, localizer, deps, vec![]);
        let fake = crate::hotkeys::fake::Fake::default();
        app.hotkeys = Hotkeys::new(Box::new(fake.clone()));
        app.hotkeys_available = true;
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();

        eframe::App::logic(&mut app, &ctx, &mut frame);
        assert_eq!(fake.registered(), [key("F9")].into());

        // A new soundboard list: its hotkeys are registered, and fire, with nothing drawn.
        let sounds = vec![keyed(1, "Airhorn", "Ctrl+F1")];
        app.handle_event(
            &ctx,
            Event::Soundboard(Arc::new(SoundboardState { sounds })),
        );
        eframe::App::logic(&mut app, &ctx, &mut frame);
        assert_eq!(fake.registered(), [key("F9"), key("Ctrl+F1")].into());
        fake.press(key("Ctrl+F1"));
        eframe::App::logic(&mut app, &ctx, &mut frame);
        assert_eq!(plays_sent(&app, 1), 1);

        // The backend's events are taken in by `logic` too: settings it replaced (here the
        // defaults, after a reset) drop the hotkey of "Stop all".
        woke.store(false, Ordering::SeqCst);
        app.send(Command::ResetSettings);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !woke.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(woke.load(Ordering::SeqCst), "the backend did not answer");
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.settings().stop_sounds_hotkey.is_some() && Instant::now() < deadline {
            eframe::App::logic(&mut app, &ctx, &mut frame);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.settings().stop_sounds_hotkey, None);
        assert_eq!(fake.registered(), [key("Ctrl+F1")].into());
    }

    #[test]
    fn a_press_fires_while_the_window_is_hidden() {
        let fake = crate::hotkeys::fake::Fake::default();
        // One frame registers the hotkey; after that the window is minimized and eframe runs
        // only `logic`.
        let harness = hotkey_harness(vec![keyed(1, "Airhorn", "Ctrl+1")], &fake);
        let ctx = harness.ctx.clone();
        let mut app = harness.into_state();
        assert_eq!(fake.registered(), [key("Ctrl+1")].into());

        fake.press(key("Ctrl+1"));
        let mut frame = eframe::Frame::_new_kittest();
        eframe::App::logic(&mut app, &ctx, &mut frame);
        assert_eq!(plays_sent(&app, 1), 1, "the press waited for a drawn frame");
        eframe::App::logic(&mut app, &ctx, &mut frame);
        assert_eq!(plays_sent(&app, 1), 1, "a press fired twice");
    }

    mod vinyl {
        use super::*;
        use aria_core::event::ActivePlayer;
        use aria_core::settings::VinylFinish;
        use aria_core::spotify_service::SpotifyPlayback;
        use egui::accesskit::Role;
        use egui_kittest::kittest::Queryable as _;

        fn harness() -> Harness<'static, AriaApp> {
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1400.0, 900.0))
                .with_step_dt(0.1)
                .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), plain_app());
            harness.run_steps(2);
            harness
        }

        fn en(key: &str) -> String {
            Localizer::new(Language::En).unwrap().tr(key).into_owned()
        }

        fn click(harness: &mut Harness<'_, AriaApp>, label: &str) {
            harness.get_by_role_and_label(Role::Button, label).click();
            harness.run_steps(2);
        }

        fn key(harness: &mut Harness<'_, AriaApp>, key: egui::Key, modifiers: egui::Modifiers) {
            harness.key_press_modifiers(modifiers, key);
            harness.run_steps(2);
        }

        fn with_lyrics(h: &mut Harness<'_, AriaApp>) {
            use aria_core::lyrics_service::{LyricsSource, LyricsState};
            let lines = ["First line", "Second line", "Third line"]
                .iter()
                .enumerate()
                .map(|(index, text)| aria_lyrics::SyncedLine {
                    at_ms: 1_000 * (index as u64 + 1),
                    text: (*text).to_owned(),
                })
                .collect();
            h.state_mut().lyrics.state = Some(LyricsState::Found(
                aria_lyrics::Lyrics::Synced(lines),
                LyricsSource::Local,
            ));
        }

        #[test]
        fn the_full_screen_record_shows_the_lyrics_and_a_line_seeks() {
            let mut h = harness();
            with_lyrics(&mut h);
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            assert!(h.state().vinyl_open());
            assert!(h.query_by_label("Second line").is_some());
            h.get_by_label("Third line").click();
            h.run_steps(2);
            assert_eq!(sent_like(h.state(), &Command::Seek(3_000)), 1);
        }

        #[test]
        fn spotify_lyrics_in_full_screen_follow_spotify() {
            let mut h = harness();
            with_lyrics(&mut h);
            {
                let app = h.state_mut();
                app.spotify.active = aria_core::event::ActivePlayer::Spotify;
                app.spotify.playback =
                    Some(Arc::new(aria_core::spotify_service::SpotifyPlayback {
                        state: aria_core::PlaybackState {
                            device: None,
                            item: Some(aria_core::NowItem::Track(aria_core::SpTrack {
                                uri: Some("spotify:track:t1".to_owned()),
                                name: "Tune".to_owned(),
                                artists: vec!["Bo".to_owned()],
                                album: "EP".to_owned(),
                                album_uri: None,
                                duration_ms: 180_000,
                                image: None,
                                image_large: None,
                            })),
                            progress_ms: 2_500,
                            playing: false,
                            shuffle: false,
                            repeat: aria_core::RepeatState::Off,
                        },
                        at: Instant::now(),
                    }));
            }
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            // At 2.5 s the second line is lit: it is drawn in the lit font, larger than the
            // others.
            let second = h.get_by_label("Second line").rect().height();
            let third = h.get_by_label("Third line").rect().height();
            assert!(second > third, "{second} vs {third}");
        }

        #[test]
        fn the_lyrics_button_in_full_screen_hides_them() {
            let mut h = harness();
            with_lyrics(&mut h);
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            // The full-screen one is the last: the main window's bar is drawn first.
            let label = en("player-lyrics");
            let buttons: Vec<_> = h.get_all_by_role_and_label(Role::Button, &label).collect();
            let Some(button) = buttons.last() else {
                panic!("no lyrics button");
            };
            button.click();
            h.run_steps(2);
            assert!(!h.state().settings.vinyl_lyrics);
            assert!(h.query_by_label("Second line").is_none());
        }

        #[test]
        fn a_right_click_on_the_tray_opens_its_window_and_its_buttons_work() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            h.state_mut().tray_action(
                &ctx,
                crate::tray::TrayEvent::Popup {
                    click: [1800, 1060],
                    icon: [1790, 1040, 1814, 1080],
                },
                false,
            );
            h.run_steps(2);
            assert!(h.state().tray_popup.is_open());
            assert!(h.query_by_label(&en("tray-popup-nothing")).is_some());
            // The bar has a mini-player button too; the tray window is drawn last.
            let label = en("player-mini-player");
            let buttons: Vec<_> = h.get_all_by_role_and_label(Role::Button, &label).collect();
            let Some(button) = buttons.last() else {
                panic!("no mini-player button");
            };
            button.click();
            h.run_steps(2);
            assert!(h.state().mini.is_open());
            assert!(!h.state().tray_popup.is_open(), "it closes once used");
        }

        #[test]
        fn quit_in_the_tray_window_quits() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            h.state_mut().tray_action(
                &ctx,
                crate::tray::TrayEvent::Popup {
                    click: [400, 400],
                    icon: [0, 0, 0, 0],
                },
                false,
            );
            h.run_steps(2);
            click(&mut h, &en("tray-quit"));
            assert!(h.state().quitting);
            assert!(!h.state().tray_popup.is_open());
        }

        #[test]
        fn the_bar_button_opens_the_mode_and_esc_closes_it() {
            let mut h = harness();
            click(&mut h, &en("player-full-screen"));
            assert!(h.state().vinyl_open());
            assert_eq!(h.state().vinyl_requested_fullscreen(), Some(true));
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(!h.state().vinyl_open());
            assert_eq!(h.state().vinyl_requested_fullscreen(), Some(false));
        }

        #[test]
        fn closing_restores_a_windowed_window() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            assert!(h.state().vinyl_open());
            click(&mut h, &en("player-exit-full-screen"));
            assert!(!h.state().vinyl_open());
            assert_eq!(h.state().vinyl_requested_fullscreen(), Some(false));
        }

        fn report_fullscreen(h: &mut Harness<'_, AriaApp>, on: bool) {
            h.input_mut()
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .fullscreen = Some(on);
            h.run_steps(2);
        }

        #[test]
        fn a_window_restored_full_screen_is_made_windowed() {
            // A quit while the mode was open saves the window full screen; Aria has no other
            // full screen, so the next start leaves it.
            let mut h = harness();
            report_fullscreen(&mut h, true);
            assert!(!h.state().vinyl_open());
            assert_eq!(h.state().vinyl_requested_fullscreen(), Some(false));
        }

        #[test]
        fn a_window_already_full_screen_stays_so() {
            let mut h = harness();
            // Started windowed, then put in full screen by the system (macOS's green button).
            report_fullscreen(&mut h, false);
            report_fullscreen(&mut h, true);
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            assert!(!h.state().vinyl_open());
            assert_eq!(
                h.state().vinyl_requested_fullscreen(),
                Some(true),
                "no command leaves full screen"
            );
        }

        #[test]
        fn leaving_os_full_screen_closes_the_mode() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            report_fullscreen(&mut h, true);
            assert!(h.state().vinyl_open());
            report_fullscreen(&mut h, false);
            assert!(!h.state().vinyl_open());
        }

        #[test]
        fn controls_show_on_movement_and_hide_after_3_s() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            let exit = en("player-exit-full-screen");
            assert!(h.query_by_label(&exit).is_some());
            h.run_steps(40);
            assert!(h.query_by_label(&exit).is_none(), "hidden after 3 s");
            h.input_mut()
                .events
                .push(egui::Event::PointerMoved(egui::pos2(700.0, 450.0)));
            h.run_steps(5);
            assert!(h.query_by_label(&exit).is_some(), "back on movement");
        }

        #[test]
        fn esc_closes_the_panel_then_the_mode() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            click(&mut h, &en("vinyl-finish"));
            let marble = en("vinyl-finish-marble");
            assert!(h.query_by_label(&marble).is_some());
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(h.state().vinyl_open());
            assert!(h.query_by_label(&marble).is_none());
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(!h.state().vinyl_open());
        }

        #[test]
        fn choosing_a_finish_saves_it() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            click(&mut h, &en("vinyl-finish"));
            click(&mut h, &en("vinyl-finish-marble"));
            assert_eq!(h.state().settings().vinyl_finish, VinylFinish::Marble);
        }

        #[test]
        fn the_speed_slider_saves_the_speed() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            click(&mut h, &en("vinyl-finish"));
            h.get_by_role_and_label(Role::Slider, &en("vinyl-speed"))
                .set_value_accesskit(44.0);
            h.run_steps(2);
            assert_eq!(
                h.state().settings().vinyl_rpm,
                45.0,
                "snapped to the 45 mark"
            );
        }

        #[test]
        fn page_shortcuts_are_off_in_the_mode() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            key(&mut h, egui::Key::Num9, egui::Modifiers::COMMAND);
            assert_eq!(h.state().current_route(), Route::Home);
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            key(&mut h, egui::Key::Num9, egui::Modifiers::COMMAND);
            assert_eq!(h.state().current_route(), Route::Settings);
        }

        #[test]
        fn the_mode_controls_spotify_like_the_bar() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            let playback = SpotifyPlayback {
                state: aria_core::PlaybackState {
                    device: None,
                    item: Some(aria_core::NowItem::Other {
                        name: "An Episode".to_owned(),
                    }),
                    progress_ms: 0,
                    playing: true,
                    shuffle: false,
                    repeat: aria_core::RepeatState::Off,
                },
                at: std::time::Instant::now(),
            };
            h.state_mut().handle_event(
                &ctx,
                Event::Spotify(SpotifyEvent::Playback(Some(std::sync::Arc::new(playback)))),
            );
            h.state_mut()
                .handle_event(&ctx, Event::ActivePlayer(ActivePlayer::Spotify));
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            h.get_by_label("An Episode");
            click(&mut h, &en("player-pause"));
            let sent = h.state().sent.borrow();
            assert!(
                sent.iter()
                    .any(|c| matches!(c, Command::Spotify(SpotifyRequest::TogglePlay))),
                "{sent:?}"
            );
        }

        #[test]
        fn closing_the_mode_drops_the_large_cover() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            h.state_mut().handle_event(
                &ctx,
                Event::Spotify(SpotifyEvent::Cover(std::sync::Arc::new(
                    aria_core::spotify_service::Cover {
                        url: "https://i.scdn.co/large".to_owned(),
                        width: 1,
                        height: 1,
                        rgba: vec![0; 4],
                        large: true,
                    },
                ))),
            );
            assert!(h.state().covers.has_large());
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            assert!(!h.state().covers.has_large());
        }

        #[test]
        fn nothing_playing_says_so() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            h.get_by_label(&en("empty-nothing-playing"));
        }

        #[test]
        fn a_paused_record_asks_for_no_repaint() {
            let mut h = harness();
            key(&mut h, egui::Key::F11, egui::Modifiers::NONE);
            // Past the controls' fade, with nothing playing.
            h.run_steps(45);
            assert!(h.try_run().is_ok(), "the mode keeps asking for frames");
        }
    }
    mod mini {
        use super::*;
        use crate::ui::mini::{MiniAction, WindowSpot};
        use egui::accesskit::Role;
        use egui_kittest::kittest::Queryable as _;

        fn harness() -> Harness<'static, AriaApp> {
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1400.0, 900.0))
                .with_step_dt(0.1)
                .build_ui_state(|ui, app: &mut AriaApp| app.show(ui), plain_app());
            harness.run_steps(2);
            harness
        }

        fn en(key: &str) -> String {
            Localizer::new(Language::En).unwrap().tr(key).into_owned()
        }

        fn click(harness: &mut Harness<'_, AriaApp>, label: &str) {
            harness.get_by_role_and_label(Role::Button, label).click();
            harness.run_steps(2);
        }

        fn key(harness: &mut Harness<'_, AriaApp>, key: egui::Key) {
            harness.key_press_modifiers(egui::Modifiers::NONE, key);
            harness.run_steps(2);
        }

        fn minimize(h: &mut Harness<'_, AriaApp>) {
            h.input_mut()
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .minimized = Some(true);
            h.run_steps(2);
        }

        fn shown_false(h: &Harness<'_, AriaApp>) -> usize {
            h.state()
                .sent
                .borrow()
                .iter()
                .filter(|c| matches!(c, Command::WindowShown(false)))
                .count()
        }

        #[test]
        fn the_bar_button_opens_and_closes_the_mini_player() {
            let mut h = harness();
            click(&mut h, &en("player-mini-player"));
            assert!(h.state().mini_open());
            click(&mut h, &en("player-mini-player"));
            assert!(!h.state().mini_open());
        }

        #[test]
        fn the_record_and_the_mini_player_are_not_open_together() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            click(&mut h, &en("player-mini-player"));
            key(&mut h, egui::Key::F11);
            assert!(h.state().vinyl_open());
            assert!(!h.state().mini_open());
            h.state_mut().toggle_mini(&ctx);
            h.run_steps(2);
            assert!(h.state().mini_open());
            assert!(!h.state().vinyl_open());
        }

        #[test]
        fn back_to_aria_asks_for_the_main_window() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            click(&mut h, &en("player-mini-player"));
            h.state_mut().handle_mini_action(&ctx, MiniAction::ShowMain);
            assert_eq!(h.state().main_window_asked(), 1);
            assert!(h.state().mini_open());
        }

        #[test]
        fn spotify_stays_shown_while_the_mini_player_is_open() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            click(&mut h, &en("player-mini-player"));
            minimize(&mut h);
            assert_eq!(shown_false(&h), 0);
            h.state_mut().close_mini(&ctx);
            h.run_steps(2);
            assert_eq!(shown_false(&h), 1);
        }

        #[test]
        fn the_minimized_main_window_draws_only_the_mini_player() {
            let mut h = harness();
            click(&mut h, &en("player-mini-player"));
            assert!(h.query_by_label(&en("nav-settings")).is_some());
            minimize(&mut h);
            assert!(h.query_by_label(&en("nav-settings")).is_none());
            assert!(h.query_by_label(&en("empty-nothing-playing")).is_some());
        }

        #[test]
        fn a_moved_mini_player_is_saved_once_it_is_still() {
            let mut h = harness();
            click(&mut h, &en("player-mini-player"));
            let moved = WindowSpot {
                place: [40.0, 60.0],
                size: [320.0, 280.0],
            };
            h.state_mut().mini.report_window(moved);
            h.run_steps(5);
            assert_eq!(h.state().settings().mini_player.place, None);
            h.run_steps(8);
            assert_eq!(h.state().settings().mini_player.place, Some([40.0, 60.0]));
            assert_eq!(h.state().settings().mini_player.size, [320.0, 280.0]);
            let writes = h
                .state()
                .sent
                .borrow()
                .iter()
                .filter(
                    |c| matches!(c, Command::UpdateSettings(s) if s.mini_player.place.is_some()),
                )
                .count();
            assert_eq!(writes, 1);
        }

        #[test]
        fn a_saved_place_waits_for_the_window() {
            // The place is in pixels: it is not given to the window as it is made (in points of
            // whichever screen the system picks), but moved to once the window has a scale.
            let mut h = harness();
            h.state_mut().settings.mini_player.place = Some([4200.0, 300.0]);
            h.state_mut().monitors = vec![
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(3840.0, 2160.0)),
                egui::Rect::from_min_size(egui::pos2(3840.0, 0.0), egui::vec2(1920.0, 1080.0)),
            ];
            click(&mut h, &en("player-mini-player"));
            let builder = h.state().mini_builder.clone().unwrap_or_default();
            assert_eq!(builder.position, None);
            assert_eq!(h.state().mini.pending_move(), Some([4200.0, 300.0]));
        }

        #[test]
        fn a_saved_place_off_every_screen_is_not_used() {
            let mut h = harness();
            h.state_mut().settings.mini_player.place = Some([6300.0, 100.0]);
            h.state_mut().monitors = vec![
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(3840.0, 2160.0)),
                egui::Rect::from_min_size(egui::pos2(3840.0, 0.0), egui::vec2(1920.0, 1080.0)),
            ];
            click(&mut h, &en("player-mini-player"));
            assert_eq!(h.state().mini.pending_move(), None);
        }

        #[test]
        fn closing_saves_a_pending_place() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            click(&mut h, &en("player-mini-player"));
            let moved = WindowSpot {
                place: [40.0, 60.0],
                size: [300.0, 300.0],
            };
            h.state_mut().mini.report_window(moved);
            h.step();
            h.state_mut().close_mini(&ctx);
            assert_eq!(h.state().settings().mini_player.place, Some([40.0, 60.0]));
        }

        #[test]
        fn the_large_cover_stays_while_the_mini_player_is_open() {
            let mut h = harness();
            let ctx = h.ctx.clone();
            click(&mut h, &en("player-mini-player"));
            h.state_mut().handle_event(
                &ctx,
                Event::Spotify(SpotifyEvent::Cover(std::sync::Arc::new(
                    aria_core::spotify_service::Cover {
                        url: "https://i.scdn.co/large".to_owned(),
                        width: 1,
                        height: 1,
                        rgba: vec![0; 4],
                        large: true,
                    },
                ))),
            );
            h.run_steps(2);
            assert!(h.state().covers.has_large());
            click(&mut h, &en("player-mini-player"));
            assert!(!h.state().covers.has_large());
        }
    }
}
