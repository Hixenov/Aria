//! The library thread: the only owner of the [`Library`], and so its single writer.
//!
//! The thread opens the library, sends a first snapshot so the UI shows it at once, then scans.
//! After that it serves [`LibraryRequest`]s and reports through `on_event`.
//!
//! A scan keeps the thread busy, so requests are read in the scanner's `on_batch`, which runs at
//! least every 250 ms. What cannot wait is served there: the queue and its position are saved, the
//! queue is loaded, durations
//! are stored and a second rescan is noted. Folder changes and clearing the artwork wait for the
//! scan to end, because the scanner holds a folder's rows across `on_batch` calls.
//!
//! The soundboard's sounds live here too. Their changes are served as collections are, and the
//! files are checked for here, never on the UI or worker thread: when the sounds are sent, and
//! when the engine could not play one. Firing a sound does not come here at all.
//!
//! [`LibraryRequest::Shutdown`] reaches a running scan through a flag the handle shares with the
//! thread. The requests sent before it are still served; the changes among them are applied, but
//! no scan starts and no snapshot is built, since nobody is left to read them.
//!
//! [`LibraryError`]s are shown by kind only: a notice has a fixed text, and logs use the error's
//! `Display`, which carries no path. Its source chain does, so it is never formatted.

use std::{
    collections::{HashSet, VecDeque},
    io, mem,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use aria_library::{
    Collections, Folder, FolderId, Library, LibraryError, LibrarySnapshot, Opened, PlaylistId,
    QueueRecord, ScanProgress, ScanSummary, Sound, SoundId, TrackId, parse_m3u, playlist_name,
    write_m3u,
};
use crossbeam_channel::{Receiver, Sender, TryRecvError};

use crate::{
    backup,
    hotkey::Hotkey,
    notice::{Notice, NoticeLevel},
    runtime::{DoneGuard, join_bounded},
    soundboard::{
        self, SOUND_FAILED, SOUND_MISSING, SOUND_NAME_INVALID, SoundView, StoredSound,
        stored_hotkey,
    },
};

/// Name of the library thread.
const THREAD_NAME: &str = "aria-library";
/// The shortest time between two progress reports: at most 4 a second (spec section 4.2).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// The database was damaged, moved aside and replaced by a new one.
const RECOVERED: Notice = Notice {
    level: NoticeLevel::Warning,
    key: "library-recovered",
    args: Vec::new(),
};
/// The database comes from a newer Aria, so the library is disabled.
const NEWER: Notice = Notice {
    level: NoticeLevel::Error,
    key: "library-newer",
    args: Vec::new(),
};
/// The library cannot be used this session.
pub(crate) const UNAVAILABLE: Notice = Notice {
    level: NoticeLevel::Error,
    key: "library-unavailable",
    args: Vec::new(),
};
/// A playlist was made of an M3U file. Takes `name` and `count`.
pub const PLAYLIST_IMPORTED: &str = "playlist-imported";
/// An M3U file listed no files.
pub const PLAYLIST_IMPORT_EMPTY: &str = "playlist-import-empty";
/// A playlist was saved as an M3U8 file. Takes `name`.
pub const PLAYLIST_EXPORTED: &str = "playlist-exported";
/// A playlist file could not be read or written.
pub const PLAYLIST_FILE_FAILED: &str = "playlist-file-failed";

/// The largest playlist file read: a list of paths, so even a very long one is far smaller.
const PLAYLIST_FILE_MAX: u64 = 16 * 1024 * 1024;

/// The file at `path`, refused when it is larger than `max` bytes, without reading more.
fn read_capped(path: &Path, max: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(std::io::Error::other("the file is too large"));
    }
    Ok(bytes)
}
/// A folder inside a folder of the library was refused.
const FOLDER_NESTED: Notice = Notice {
    level: NoticeLevel::Warning,
    key: "library-folder-nested",
    args: Vec::new(),
};
/// A folder already in the library was refused.
const FOLDER_DUPLICATE: Notice = Notice {
    level: NoticeLevel::Warning,
    key: "library-folder-duplicate",
    args: Vec::new(),
};
/// A playlist name was empty or too long.
const PLAYLIST_NAME_INVALID: Notice = Notice {
    level: NoticeLevel::Warning,
    key: "playlist-name-invalid",
    args: Vec::new(),
};
/// A scan or a change the user asked for failed.
const ACTION_FAILED: Notice = Notice {
    level: NoticeLevel::Error,
    key: "library-action-failed",
    args: Vec::new(),
};

/// Where the library keeps its files.
#[derive(Clone)]
pub struct LibraryPaths {
    /// The database file.
    pub db: PathBuf,
    /// The directory of the artwork cache.
    pub artwork_dir: PathBuf,
}

/// A request to the library thread.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryRequest {
    /// Add a folder, then scan. A folder that cannot be added gives a notice.
    AddFolder(PathBuf),
    /// Remove a folder and its tracks from the library. Files on disk are not touched.
    RemoveFolder(FolderId),
    /// Scan all folders. During a scan, this queues one more.
    Rescan,
    /// Make a playlist of the M3U file at this path.
    ImportPlaylist(PathBuf),
    /// Write a playlist to an M3U8 file.
    ExportPlaylist { id: PlaylistId, to: PathBuf },
    /// Write a copy of the database to `to`, which must not exist, for the backup called `name`.
    BackUp { to: PathBuf, name: String },
    /// Delete the thumbnails. The next scan rebuilds them.
    ClearArtwork,
    /// Replace the saved queue.
    SaveQueue(QueueRecord),
    /// Replace only the current track and position of the saved queue.
    SavePosition {
        current: Option<TrackId>,
        position_ms: u64,
    },
    /// Read the saved queue. Always answered with [`LibraryEvent::QueueLoaded`], even while the
    /// library is disabled, so nobody waits for it in vain.
    LoadQueue,
    /// Store a duration learned during playback, in milliseconds. It shows in the next snapshot.
    SetDuration(TrackId, u64),
    /// Mark or unmark a favorite.
    SetFavorite { track: TrackId, favorite: bool },
    /// Make a playlist, with one track in it if given. A bad name gives a notice.
    CreatePlaylist {
        name: String,
        first: Option<TrackId>,
    },
    /// Rename a playlist. A bad name gives a notice.
    RenamePlaylist { id: PlaylistId, name: String },
    /// Delete a playlist and its entries.
    DeletePlaylist(PlaylistId),
    /// Append a track to a playlist.
    AddToPlaylist {
        playlist: PlaylistId,
        track: TrackId,
    },
    /// Remove the entry at a stored position.
    RemoveFromPlaylist { playlist: PlaylistId, position: u32 },
    /// Move the entry at stored position `from` so that it ends up at `to`.
    MoveInPlaylist {
        playlist: PlaylistId,
        from: u32,
        to: u32,
    },
    /// Delete every recorded play.
    ClearHistory,
    /// Record that a track was played now.
    RecordPlay(TrackId),
    /// Add sounds named after their files. Those past the limit give a notice.
    AddSounds(Vec<PathBuf>),
    /// Rename a sound. A bad name gives a notice.
    RenameSound { id: SoundId, name: String },
    /// Set a sound's volume.
    SetSoundVolume { id: SoundId, volume: f32 },
    /// Set or clear a sound's hotkey. One that is not allowed, used by another sound, or among
    /// `reserved` (the hotkeys of "Stop all" and of the microphone) gives a notice and changes
    /// nothing.
    SetSoundHotkey {
        id: SoundId,
        hotkey: Option<Hotkey>,
        reserved: Vec<Hotkey>,
    },
    /// Remove a sound.
    RemoveSound(SoundId),
    /// Look at a sound's file again. With `failed`, the engine could not play it, and a notice
    /// says why: the file is missing, or it could not be played. Either way the sounds go out
    /// again if the file's being there changed.
    CheckSound { id: SoundId, failed: bool },
    /// Cancel any scan and stop the thread.
    Shutdown,
}

/// What the library thread reports.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryEvent {
    /// The library as it now is.
    Snapshot(Arc<LibrarySnapshot>),
    /// Favorites, playlists and recent plays as they now are. Sent after every snapshot and after
    /// every change to them, but not while the library is disabled.
    Collections(Arc<Collections>),
    /// A scan is running, or `None` when it has ended, however it ended. Scans report at most 4
    /// times a second.
    Progress(Option<ScanProgress>),
    /// A notice to show the user.
    Notice(Notice),
    /// The answer to [`LibraryRequest::LoadQueue`]; `None` when no queue could be read.
    QueueLoaded(Option<QueueRecord>),
    /// The sounds as they now are, in their order, with `missing` checked and none playing, and
    /// the file of each. Sent once the library is open and after every change to them, but not
    /// while it is disabled.
    Sounds(Vec<StoredSound>),
}

/// Receives the thread's [`LibraryEvent`]s. It runs on the library thread and must not block.
pub type OnEvent = Box<dyn Fn(LibraryEvent) + Send>;

/// Starts the library thread. See [`LibraryService::start`].
#[derive(Debug)]
pub struct LibraryService;

impl LibraryService {
    /// Starts the thread named `aria-library`, which opens the library at `paths`.
    ///
    /// A library that cannot be opened is reported with a notice and an empty snapshot. The
    /// thread then stays up with the library disabled, ignoring requests.
    ///
    /// # Errors
    ///
    /// Fails if the thread cannot be spawned.
    pub fn start(paths: LibraryPaths, on_event: OnEvent) -> io::Result<LibraryHandle> {
        let (requests, receiver) = crossbeam_channel::unbounded();
        let (done_tx, done) = crossbeam_channel::bounded(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::clone(&cancel);
        let done_guard = DoneGuard::new(done_tx);
        let thread = thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || {
                // Bound first, so dropped last: `shutdown` hears "done" only after the database
                // has been closed, even while a panic unwinds.
                let _done = done_guard;
                run(&paths, receiver, shared, on_event);
            })?;
        Ok(LibraryHandle {
            requests,
            cancel,
            done,
            thread,
        })
    }
}

/// The way to reach the library thread.
///
/// Dropping it without calling [`shutdown`](Self::shutdown) closes the request channel. The thread
/// treats that like [`LibraryRequest::Shutdown`].
#[derive(Debug)]
pub struct LibraryHandle {
    requests: Sender<LibraryRequest>,
    cancel: Arc<AtomicBool>,
    done: Receiver<()>,
    thread: thread::JoinHandle<()>,
}

impl LibraryHandle {
    /// Queues `request` without blocking. If the thread has exited, it is silently dropped.
    ///
    /// [`LibraryRequest::Shutdown`] also cancels a running scan.
    pub fn send(&self, request: LibraryRequest) {
        let shutdown = matches!(request, LibraryRequest::Shutdown);
        // Fails only once the thread has exited, when nothing is listening.
        let _ = self.requests.send(request);
        // After the send, so a scan stopped by the flag finds the request behind it.
        if shutdown {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// A way to ask for a rescan from another thread, such as the folder watcher's.
    pub fn rescanner(&self) -> impl Fn() + Send + 'static {
        let requests = self.requests.clone();
        move || {
            // Fails only once the thread has exited, when nothing is listening.
            let _ = requests.send(LibraryRequest::Rescan);
        }
    }

    /// Sends [`LibraryRequest::Shutdown`], then waits up to `timeout` for the thread to exit.
    ///
    /// Returns `true` if it exited cleanly in time. Returns `false` if it timed out, in which case
    /// the thread is detached and left to finish on its own, or if it panicked.
    pub fn shutdown(self, timeout: Duration) -> bool {
        self.send(LibraryRequest::Shutdown);
        join_bounded(&self.done, self.thread, timeout, THREAD_NAME)
    }
}

/// The body of the thread.
fn run(
    paths: &LibraryPaths,
    requests: Receiver<LibraryRequest>,
    cancel: Arc<AtomicBool>,
    on_event: OnEvent,
) {
    match Library::open(&paths.db, &paths.artwork_dir) {
        Ok(Opened {
            mut library,
            recovered,
        }) => {
            if recovered {
                on_event(LibraryEvent::Notice(RECOVERED));
            }
            Service::new(requests, cancel, on_event).serve(&mut library);
        }
        Err(error) => {
            tracing::error!(%error, "the library cannot be opened and is disabled");
            let notice = match error {
                LibraryError::NewerSchema { .. } => NEWER,
                _ => UNAVAILABLE,
            };
            on_event(LibraryEvent::Notice(notice));
            on_event(LibraryEvent::Snapshot(Arc::default()));
            serve_disabled(&requests, &on_event);
        }
    }
}

/// Ignores requests until shutdown, answering only the one somebody may be waiting for.
fn serve_disabled(requests: &Receiver<LibraryRequest>, on_event: &OnEvent) {
    while let Ok(request) = requests.recv() {
        match request {
            LibraryRequest::LoadQueue => on_event(LibraryEvent::QueueLoaded(None)),
            LibraryRequest::Shutdown => break,
            // A click on a collection is answered, so it is never lost without a word.
            LibraryRequest::SetFavorite { .. }
            | LibraryRequest::CreatePlaylist { .. }
            | LibraryRequest::RenamePlaylist { .. }
            | LibraryRequest::DeletePlaylist(_)
            | LibraryRequest::AddToPlaylist { .. }
            | LibraryRequest::RemoveFromPlaylist { .. }
            | LibraryRequest::MoveInPlaylist { .. }
            | LibraryRequest::ClearHistory
            | LibraryRequest::AddSounds(_)
            | LibraryRequest::RenameSound { .. }
            | LibraryRequest::SetSoundVolume { .. }
            | LibraryRequest::SetSoundHotkey { .. }
            | LibraryRequest::RemoveSound(_)
            | LibraryRequest::BackUp { .. }
            | LibraryRequest::ImportPlaylist(_)
            | LibraryRequest::ExportPlaylist { .. } => on_event(LibraryEvent::Notice(UNAVAILABLE)),
            _ => {}
        }
    }
}

/// The last path component of a folder, for a notice. A root has none and is shown whole, which
/// gives away nothing personal.
fn folder_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Lets something through at most once per [`PROGRESS_INTERVAL`].
#[derive(Default)]
struct Throttle {
    last: Option<Instant>,
}

impl Throttle {
    fn ready(&mut self, now: Instant) -> bool {
        let ready = self
            .last
            .is_none_or(|last| now.duration_since(last) >= PROGRESS_INTERVAL);
        if ready {
            self.last = Some(now);
        }
        ready
    }
}

/// What a failure to read the collections leads to.
#[derive(Clone, Copy)]
enum OnReadFailure {
    /// The "action failed" notice, for a change somebody asked for.
    Notify,
    /// A line in the log only: a play nobody asked to record is not worth a notice.
    Log,
}

/// A request that must wait for a running scan to end.
enum Change {
    AddFolder(PathBuf),
    RemoveFolder(FolderId),
    ClearArtwork,
}

/// State of the thread while the library is open. The [`Library`] itself stays outside, because
/// the scanner hands it back to `on_batch`.
struct Service {
    requests: Receiver<LibraryRequest>,
    cancel: Arc<AtomicBool>,
    on_event: OnEvent,
    /// Changes received during a scan, oldest first.
    deferred: VecDeque<Change>,
    /// A scan should start once the changes above are applied.
    want_scan: bool,
    /// The running scan was cancelled to remove a folder, so the folders left are scanned again
    /// once it is gone.
    rescan_after_removal: bool,
    /// Shutdown was requested, or the handle is gone.
    stopping: bool,
    progress: Throttle,
    /// The sounds last sent as missing, so that firing one finds out whether that changed.
    missing_sounds: HashSet<SoundId>,
}

impl Service {
    fn new(requests: Receiver<LibraryRequest>, cancel: Arc<AtomicBool>, on_event: OnEvent) -> Self {
        Self {
            requests,
            cancel,
            on_event,
            deferred: VecDeque::new(),
            // The startup scan.
            want_scan: true,
            rescan_after_removal: false,
            stopping: false,
            progress: Throttle::default(),
            missing_sounds: HashSet::new(),
        }
    }

    fn serve(mut self, library: &mut Library) {
        self.send_snapshot(library);
        self.send_sounds(library);
        loop {
            while let Some(change) = self.deferred.pop_front() {
                self.apply(library, change);
            }
            if self.stopping {
                break;
            }
            if mem::take(&mut self.want_scan) {
                self.scan(library);
                continue;
            }
            match self.requests.recv() {
                Ok(request) => {
                    if let Some(change) = self.serve_now(library, request) {
                        self.apply(library, change);
                    }
                }
                Err(_) => self.stop(),
            }
        }
    }

    fn emit(&self, event: LibraryEvent) {
        (self.on_event)(event);
    }

    fn stop(&mut self) {
        self.stopping = true;
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Serves what never waits for a scan, and returns what must.
    fn serve_now(&mut self, library: &mut Library, request: LibraryRequest) -> Option<Change> {
        match request {
            LibraryRequest::SaveQueue(record) => {
                if let Err(error) = library.save_queue(&record) {
                    tracing::warn!(%error, "the queue could not be saved");
                }
            }
            LibraryRequest::SavePosition {
                current,
                position_ms,
            } => {
                if let Err(error) = library.save_position(current, position_ms) {
                    tracing::warn!(%error, "the queue position could not be saved");
                }
            }
            LibraryRequest::LoadQueue => {
                let record = library.load_queue().unwrap_or_else(|error| {
                    tracing::warn!(%error, "the saved queue could not be read");
                    None
                });
                self.emit(LibraryEvent::QueueLoaded(record));
            }
            LibraryRequest::SetDuration(id, ms) => {
                if let Err(error) = library.set_duration(id, ms) {
                    tracing::warn!(%error, "a track's duration could not be stored");
                }
            }
            LibraryRequest::SetFavorite { track, favorite } => {
                let result = library.set_favorite(track, favorite, now_secs());
                self.finish_collection_change(library, result);
            }
            LibraryRequest::CreatePlaylist { name, first } => {
                let result = library
                    .create_playlist(&name, first, now_secs())
                    .map(|_| true);
                self.finish_collection_change(library, result);
            }
            LibraryRequest::RenamePlaylist { id, name } => {
                // `false` is an unknown playlist or the name it already has: nothing changed.
                let result = library.rename_playlist(id, &name);
                self.finish_collection_change(library, result);
            }
            LibraryRequest::DeletePlaylist(id) => {
                let result = library.delete_playlist(id);
                self.finish_collection_change(library, result);
            }
            LibraryRequest::AddToPlaylist { playlist, track } => {
                let result = library.add_to_playlist(playlist, track);
                self.finish_collection_change(library, result);
            }
            LibraryRequest::RemoveFromPlaylist { playlist, position } => {
                let result = library.remove_from_playlist(playlist, position);
                self.finish_collection_change(library, result);
            }
            LibraryRequest::MoveInPlaylist { playlist, from, to } => {
                let result = library.move_in_playlist(playlist, from, to);
                self.finish_collection_change(library, result);
            }
            LibraryRequest::ClearHistory => {
                let result = library.clear_history().map(|()| true);
                self.finish_collection_change(library, result);
            }
            LibraryRequest::ImportPlaylist(file) => {
                let name = file
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .and_then(|stem| playlist_name(&stem).map(str::to_owned))
                    .unwrap_or_else(|| "Playlist".to_owned());
                let base = file.parent().map(Path::to_path_buf).unwrap_or_default();
                let notice = match read_capped(&file, PLAYLIST_FILE_MAX) {
                    Err(error) => {
                        tracing::warn!(%error, "the playlist file could not be read");
                        Notice::new(NoticeLevel::Error, PLAYLIST_FILE_FAILED)
                    }
                    Ok(bytes) => {
                        let paths = parse_m3u(&String::from_utf8_lossy(&bytes), &base);
                        if paths.is_empty() {
                            Notice::new(NoticeLevel::Warning, PLAYLIST_IMPORT_EMPTY)
                        } else {
                            let result = library
                                .import_playlist(&name, &paths, now_secs())
                                .map(|_| true);
                            let imported = result.is_ok();
                            self.finish_collection_change(library, result);
                            if !imported {
                                return None;
                            }
                            Notice::new(NoticeLevel::Info, PLAYLIST_IMPORTED)
                                .with_arg("name", name)
                                .with_arg("count", paths.len().to_string())
                        }
                    }
                };
                self.emit(LibraryEvent::Notice(notice));
            }
            LibraryRequest::ExportPlaylist { id, to } => {
                let written = library.playlist_entries(id).map(|entries| {
                    entries.map(|(name, entries)| {
                        std::fs::write(&to, write_m3u(&entries)).map(|()| name)
                    })
                });
                let notice = match written {
                    Ok(Some(Ok(name))) => {
                        Notice::new(NoticeLevel::Info, PLAYLIST_EXPORTED).with_arg("name", name)
                    }
                    Ok(None) => return None,
                    Ok(Some(Err(error))) => {
                        tracing::warn!(%error, "the playlist file could not be written");
                        Notice::new(NoticeLevel::Error, PLAYLIST_FILE_FAILED)
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the playlist could not be read for export");
                        Notice::new(NoticeLevel::Error, PLAYLIST_FILE_FAILED)
                    }
                };
                self.emit(LibraryEvent::Notice(notice));
            }
            LibraryRequest::BackUp { to, name } => {
                let notice = match library.back_up(&to) {
                    Ok(()) => {
                        Notice::new(NoticeLevel::Info, backup::BACKUP_DONE).with_arg("name", name)
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the library could not be backed up");
                        Notice::new(NoticeLevel::Error, backup::BACKUP_FAILED)
                    }
                };
                self.emit(LibraryEvent::Notice(notice));
            }
            LibraryRequest::RecordPlay(track) => match library.record_play(track, now_secs()) {
                // Nobody asked for this, so a failure to read the collections back is only logged.
                Ok(true) => self.send_collections_or(library, OnReadFailure::Log),
                Ok(false) => tracing::debug!("a play of an unknown track was not recorded"),
                // A play that cannot be recorded is not worth a notice; playback goes on.
                Err(error) => tracing::warn!(%error, "a play could not be recorded"),
            },
            LibraryRequest::AddSounds(paths) => {
                let result = library.add_sounds(&paths);
                self.finish_adding_sounds(library, paths.len(), result);
            }
            LibraryRequest::RenameSound { id, name } => {
                let result = library.rename_sound(id, &name);
                self.finish_sound_change(library, result);
            }
            LibraryRequest::SetSoundVolume { id, volume } => {
                let result = library.set_sound_volume(id, volume);
                self.finish_sound_change(library, result);
            }
            LibraryRequest::SetSoundHotkey {
                id,
                hotkey,
                reserved,
            } => {
                self.set_sound_hotkey(library, id, hotkey, reserved);
            }
            LibraryRequest::RemoveSound(id) => {
                let result = library.remove_sound(id);
                self.finish_sound_change(library, result);
            }
            LibraryRequest::CheckSound { id, failed } => self.check_sound(library, id, failed),
            LibraryRequest::Rescan => self.want_scan = true,
            LibraryRequest::Shutdown => self.stop(),
            LibraryRequest::AddFolder(path) => return Some(Change::AddFolder(path)),
            LibraryRequest::RemoveFolder(id) => return Some(Change::RemoveFolder(id)),
            LibraryRequest::ClearArtwork => return Some(Change::ClearArtwork),
        }
        None
    }

    /// Reports what a collection change did: new collections if something changed, a notice if
    /// the name was refused, nothing if it changed nothing.
    fn finish_collection_change(&self, library: &Library, result: Result<bool, LibraryError>) {
        match result {
            Ok(true) => self.send_collections(library),
            Ok(false) => tracing::debug!("a collection command changed nothing"),
            Err(LibraryError::InvalidPlaylistName) => {
                self.emit(LibraryEvent::Notice(PLAYLIST_NAME_INVALID));
            }
            Err(error) => self.report_failure(&error),
        }
    }

    /// Reports what a change to a sound did: the new sounds if something changed, a notice if the
    /// name was refused, nothing if the id is unknown. A failed change was rolled back, so the UI
    /// keeps what it shows.
    fn finish_sound_change(&mut self, library: &Library, result: Result<bool, LibraryError>) {
        match result {
            Ok(true) => self.send_sounds(library),
            Ok(false) => tracing::debug!("a soundboard command named a sound that does not exist"),
            Err(LibraryError::InvalidSoundName) => {
                self.emit(LibraryEvent::Notice(SOUND_NAME_INVALID));
            }
            Err(error) => self.report_failure(&error),
        }
    }

    /// Reports what adding `given` sounds did: the new sounds if any were added, and a notice if
    /// the limit left some out. A failed add was rolled back, so the UI keeps what it shows.
    fn finish_adding_sounds(
        &mut self,
        library: &Library,
        given: usize,
        result: Result<usize, LibraryError>,
    ) {
        match result {
            Ok(added) => {
                if added < given {
                    self.emit(LibraryEvent::Notice(soundboard::sound_limit()));
                }
                if added > 0 {
                    self.send_sounds(library);
                }
            }
            Err(error) => self.report_failure(&error),
        }
    }

    /// The sound `id` names, or `None` if there is none, which is logged. A failure to read the
    /// sounds is reported with a notice, and also gives `None`.
    fn find_sound(&self, library: &Library, id: SoundId) -> Option<(Sound, Vec<Sound>)> {
        let sounds = match library.sounds() {
            Ok(sounds) => sounds,
            Err(error) => {
                self.report_failure(&error);
                return None;
            }
        };
        let Some(sound) = sounds.iter().find(|sound| sound.id == id).cloned() else {
            tracing::debug!("a soundboard command named a sound that does not exist");
            return None;
        };
        Some((sound, sounds))
    }

    /// Gives a sound a hotkey, unless it is not allowed or already used inside Aria: by another
    /// sound, or by "Stop all" or the microphone (`reserved`).
    fn set_sound_hotkey(
        &mut self,
        library: &mut Library,
        id: SoundId,
        hotkey: Option<Hotkey>,
        reserved: Vec<Hotkey>,
    ) {
        let Some((_, sounds)) = self.find_sound(library, id) else {
            return;
        };
        if let Some(hotkey) = &hotkey {
            let others = sounds
                .iter()
                .filter(|sound| sound.id != id)
                .filter_map(|sound| stored_hotkey(sound.hotkey.as_deref()));
            let refusal = soundboard::hotkey_refusal(hotkey, others.chain(reserved));
            if let Some(notice) = refusal {
                self.emit(LibraryEvent::Notice(notice));
                return;
            }
        }
        let text = hotkey.map(|hotkey| hotkey.to_string());
        let result = library.set_sound_hotkey(id, text.as_deref());
        self.finish_sound_change(library, result);
    }

    /// Looks at a sound's file after the engine played it or failed to. For a failure (`failed`),
    /// a notice says why. If the file's being there is news, the sounds go out again, so the tile
    /// shows it.
    fn check_sound(&mut self, library: &Library, id: SoundId, failed: bool) {
        let Some((sound, _)) = self.find_sound(library, id) else {
            return;
        };
        let missing = !sound.path.is_file();
        if failed {
            let notice = if missing { SOUND_MISSING } else { SOUND_FAILED };
            self.emit(LibraryEvent::Notice(notice));
        }
        if missing != self.missing_sounds.contains(&id) {
            self.send_sounds(library);
        }
    }

    /// Reads the sounds, checks which files are missing and sends them, unless the thread is
    /// stopping. A failure to read them is reported with a notice.
    fn send_sounds(&mut self, library: &Library) {
        if self.stopping {
            return;
        }
        let sounds = match library.sounds() {
            Ok(sounds) => sounds,
            Err(error) => return self.report_failure(&error),
        };
        let stored: Vec<StoredSound> = sounds
            .into_iter()
            .map(|sound| StoredSound {
                view: SoundView {
                    id: sound.id,
                    missing: !sound.path.is_file(),
                    hotkey: stored_hotkey(sound.hotkey.as_deref()),
                    name: sound.name,
                    volume: sound.volume,
                    playing: false,
                },
                path: sound.path,
            })
            .collect();
        self.missing_sounds = stored
            .iter()
            .filter(|sound| sound.view.missing)
            .map(|sound| sound.view.id)
            .collect();
        self.emit(LibraryEvent::Sounds(stored));
    }

    fn apply(&mut self, library: &mut Library, change: Change) {
        match change {
            Change::AddFolder(path) => match library.add_folder(&path) {
                Ok(_) => {
                    tracing::debug!(path = %path.display(), "folder added");
                    self.want_scan = true;
                    self.send_snapshot(library);
                }
                Err(LibraryError::FolderInsideExisting) => {
                    self.emit(LibraryEvent::Notice(FOLDER_NESTED));
                }
                Err(LibraryError::FolderAlreadyAdded) => {
                    self.emit(LibraryEvent::Notice(FOLDER_DUPLICATE));
                }
                Err(error) => self.report_failure(&error),
            },
            Change::RemoveFolder(id) => match library.remove_folder(id) {
                Ok(()) => {
                    if mem::take(&mut self.rescan_after_removal)
                        && library.folders().is_ok_and(|folders| !folders.is_empty())
                    {
                        self.want_scan = true;
                    }
                    self.send_snapshot(library);
                }
                Err(error) => {
                    self.rescan_after_removal = false;
                    self.report_failure(&error);
                }
            },
            Change::ClearArtwork => {
                // A failure can leave some of the work done, so the snapshot goes out either way.
                if let Err(error) = library.clear_artwork() {
                    self.report_failure(&error);
                }
                self.send_snapshot(library);
            }
        }
    }

    /// Reads the requests that have arrived, without waiting for more. During a scan (`scanning`),
    /// a folder added is stored at once and walked after the scan, and a folder to remove stops
    /// the scan, so that the removal does not wait for the rest of the walk.
    fn drain(&mut self, library: &mut Library, scanning: bool) {
        while !self.stopping {
            match self.requests.try_recv() {
                Ok(request) => match self.serve_now(library, request) {
                    Some(change @ Change::AddFolder(_)) if scanning => self.apply(library, change),
                    Some(change @ Change::RemoveFolder(_)) if scanning => {
                        self.cancel.store(true, Ordering::Relaxed);
                        self.rescan_after_removal = true;
                        self.deferred.push_back(change);
                    }
                    Some(change) => self.deferred.push_back(change),
                    None => {}
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.stop(),
            }
        }
    }

    /// What a running scan does between files.
    fn on_batch(&mut self, library: &mut Library, progress: ScanProgress) {
        self.drain(library, true);
        self.report_progress(progress, Instant::now());
    }

    /// Sends `progress`, unless the last report was too recent at `now`.
    fn report_progress(&mut self, progress: ScanProgress, now: Instant) {
        if self.progress.ready(now) {
            self.emit(LibraryEvent::Progress(Some(progress)));
        }
    }

    fn scan(&mut self, library: &mut Library) {
        let before = library.folders().unwrap_or_else(|error| {
            tracing::warn!(%error, "the folders could not be read before a scan");
            Vec::new()
        });
        let cancel = Arc::clone(&self.cancel);
        let result = library.scan(&cancel, &mut |library, progress| {
            self.on_batch(library, progress);
        });
        self.emit(LibraryEvent::Progress(None));
        if self.rescan_after_removal {
            // The flag was raised for the removal, which a Shutdown arriving now still follows:
            // its request is in the channel before its flag, so the drain below finds it.
            self.cancel.store(false, Ordering::Relaxed);
        }
        // A shutdown that ended the scan is read here, so no snapshot is built for it.
        self.drain(library, false);
        match result {
            Ok(summary) => {
                self.report_scan(&summary, &before);
                if changed_anything(library, &summary, &before) {
                    self.send_snapshot(library);
                }
            }
            Err(error) => {
                self.report_failure(&error);
                // Batches written before the failure stay written.
                self.send_snapshot(library);
            }
        }
    }

    /// Turns a scan's results into notices. `before` is what was known when it began.
    fn report_scan(&self, summary: &ScanSummary, before: &[Folder]) {
        if summary.skipped > 0 {
            let notice = Notice::new(NoticeLevel::Warning, "library-scan-skipped")
                .with_arg("count", summary.skipped.to_string());
            self.emit(LibraryEvent::Notice(notice));
        }
        let newly_unavailable = before
            .iter()
            .filter(|folder| folder.available && summary.unavailable.contains(&folder.id));
        for folder in newly_unavailable {
            let notice = Notice::new(NoticeLevel::Warning, "library-folder-unavailable")
                .with_arg("folder", folder_name(&folder.path));
            self.emit(LibraryEvent::Notice(notice));
        }
    }

    /// Builds a snapshot and sends it, unless the thread is stopping.
    fn send_snapshot(&self, library: &Library) {
        if self.stopping {
            return;
        }
        match library.snapshot() {
            Ok(snapshot) => {
                self.emit(LibraryEvent::Snapshot(Arc::new(snapshot)));
                // Availability may have changed with the snapshot.
                self.send_collections(library);
            }
            Err(error) => self.report_failure(&error),
        }
    }

    /// Reads favorites, playlists and recent plays and sends them, unless the thread is stopping.
    /// A failure to read them is reported with a notice.
    fn send_collections(&self, library: &Library) {
        self.send_collections_or(library, OnReadFailure::Notify);
    }

    /// Like [`send_collections`](Self::send_collections), with `on_failure` saying what a failure
    /// to read them leads to.
    fn send_collections_or(&self, library: &Library, on_failure: OnReadFailure) {
        if self.stopping {
            return;
        }
        self.send_read_collections(library.collections(), on_failure);
    }

    fn send_read_collections(
        &self,
        read: Result<Collections, LibraryError>,
        on_failure: OnReadFailure,
    ) {
        match (read, on_failure) {
            (Ok(collections), _) => self.emit(LibraryEvent::Collections(Arc::new(collections))),
            (Err(error), OnReadFailure::Notify) => self.report_failure(&error),
            (Err(error), OnReadFailure::Log) => {
                tracing::warn!(%error, "the collections could not be read after a play");
            }
        }
    }

    fn report_failure(&self, error: &LibraryError) {
        tracing::warn!(%error, "a library action failed");
        self.emit(LibraryEvent::Notice(ACTION_FAILED));
    }
}

/// The time now, in Unix seconds.
fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

/// Whether a finished scan left the library different: its tracks, or a folder's availability.
fn changed_anything(library: &Library, summary: &ScanSummary, before: &[Folder]) -> bool {
    summary.added + summary.updated + summary.removed > 0
        || library.folders().map_or(true, |after| after != before)
}

#[cfg(test)]
mod tests {
    use std::{
        cell::Cell,
        fs,
        path::{Path, PathBuf},
        sync::{atomic::Ordering, mpsc},
        thread,
        time::{Duration, Instant},
    };

    use aria_library::{Library, SCHEMA_VERSION, TrackId};
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn a_playlist_file_too_large_is_refused_unread() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("big.m3u");
        std::fs::write(
            &file,
            "a.mp3
b.mp3
",
        )
        .unwrap();
        assert_eq!(
            read_capped(&file, 64).unwrap(),
            b"a.mp3
b.mp3
"
        );
        assert!(read_capped(&file, 5).is_err());
    }

    /// Upper bound for every wait. A whole scan fits many times over, even on a loaded machine.
    const WAIT: Duration = Duration::from_secs(60);
    /// Files in a tree that is still being scanned when `on_batch` first runs. The scanner calls
    /// it after 500 files at the latest, so files are left over, and writing those calls it once
    /// more, however slow or fast the machine is.
    const TREE: usize = 600;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../aria-audio/tests/fixtures")
            .join(name)
    }

    /// A temporary home for the database, the artwork cache and the music folders.
    struct Env {
        dir: TempDir,
    }

    impl Env {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn paths(&self) -> LibraryPaths {
            LibraryPaths {
                db: self.dir.path().join("library.db"),
                artwork_dir: self.dir.path().join("artwork"),
            }
        }

        /// A folder called `name` holding `count` copies of a small track.
        fn folder(&self, name: &str, count: usize) -> PathBuf {
            let folder = self.dir.path().join(name);
            fs::create_dir_all(&folder).unwrap();
            for n in 0..count {
                fs::copy(fixture("tone.ogg"), folder.join(format!("{n}.ogg"))).unwrap();
            }
            folder
        }

        /// A connection of the test's own, beside the service's.
        fn open(&self) -> Library {
            let paths = self.paths();
            Library::open(&paths.db, &paths.artwork_dir)
                .unwrap_or_else(|e| panic!("cannot open the library: {e}"))
                .library
        }

        /// A library with `folder` in it, closed again, for the service to scan at startup.
        fn seed(&self, folder: &Path) {
            self.open().add_folder(folder).unwrap();
        }
    }

    /// The events received so far, and the way to wait for more.
    struct Log {
        events: mpsc::Receiver<LibraryEvent>,
        seen: Vec<LibraryEvent>,
    }

    impl Log {
        fn new(events: mpsc::Receiver<LibraryEvent>) -> Self {
            Self {
                events,
                seen: Vec::new(),
            }
        }

        /// Takes events until one matches, and returns it.
        fn wait_for(&mut self, matches: impl Fn(&LibraryEvent) -> bool) -> LibraryEvent {
            let start = Instant::now();
            loop {
                let left = WAIT.saturating_sub(start.elapsed());
                let Ok(event) = self.events.recv_timeout(left) else {
                    panic!("no such event; seen: {:?}", self.seen);
                };
                self.seen.push(event.clone());
                if matches(&event) {
                    return event;
                }
            }
        }

        /// Takes what is left, once the service has stopped.
        fn finish(&mut self) {
            self.seen.extend(self.events.try_iter());
        }

        fn scan_ends(&self) -> usize {
            self.seen.iter().filter(|e| is_scan_end(e)).count()
        }

        fn snapshots(&self) -> Vec<&LibrarySnapshot> {
            self.seen
                .iter()
                .filter_map(|e| match e {
                    LibraryEvent::Snapshot(s) => Some(s.as_ref()),
                    _ => None,
                })
                .collect()
        }

        fn notices(&self, key: &str) -> Vec<&Notice> {
            self.seen
                .iter()
                .filter_map(|e| match e {
                    LibraryEvent::Notice(n) if n.key == key => Some(n),
                    _ => None,
                })
                .collect()
        }
    }

    fn is_scan_end(event: &LibraryEvent) -> bool {
        *event == LibraryEvent::Progress(None)
    }

    fn is_progress(event: &LibraryEvent) -> bool {
        matches!(event, LibraryEvent::Progress(Some(_)))
    }

    fn is_queue(event: &LibraryEvent) -> bool {
        matches!(event, LibraryEvent::QueueLoaded(_))
    }

    fn is_snapshot(event: &LibraryEvent) -> bool {
        matches!(event, LibraryEvent::Snapshot(_))
    }

    fn snapshot_with(event: &LibraryEvent, tracks: usize) -> bool {
        matches!(event, LibraryEvent::Snapshot(s) if s.tracks.len() == tracks)
    }

    fn notice_is(event: &LibraryEvent, key: &str) -> bool {
        matches!(event, LibraryEvent::Notice(n) if n.key == key)
    }

    fn recording() -> (OnEvent, Log) {
        let (tx, rx) = mpsc::channel();
        let on_event: OnEvent = Box::new(move |event| {
            let _ = tx.send(event);
        });
        (on_event, Log::new(rx))
    }

    /// Like [`recording`], but the library thread stops inside `on_event` after the first event of
    /// each kind `pause_on` lists, until the test sends on the returned channel. While it is
    /// stopped there, a scan that sent the event is provably still running.
    fn pausing(pause_on: &'static [fn(&LibraryEvent) -> bool]) -> (OnEvent, Log, mpsc::Sender<()>) {
        let (tx, rx) = mpsc::channel();
        let (release, gate) = mpsc::channel::<()>();
        let paused: Vec<Cell<bool>> = pause_on.iter().map(|_| Cell::new(false)).collect();
        let on_event: OnEvent = Box::new(move |event| {
            let pause = pause_on
                .iter()
                .zip(&paused)
                .any(|(matches, done)| matches(&event) && !done.replace(true));
            let _ = tx.send(event);
            if pause {
                let _ = gate.recv();
            }
        });
        (on_event, Log::new(rx), release)
    }

    fn record() -> QueueRecord {
        QueueRecord {
            context: vec![TrackId(7), TrackId(8)],
            original: Vec::new(),
            user: vec![TrackId(9)],
            current: Some(TrackId(8)),
            position_ms: 4_321,
            shuffle_seed: 99,
            context_index: Some(1),
        }
    }

    #[test]
    fn service_sends_snapshot_then_scans() {
        let env = Env::new();
        let music = env.folder("music", 3);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        let first = log.wait_for(|_| true);
        assert!(snapshot_with(&first, 0), "first event: {first:?}");
        handle.send(LibraryRequest::AddFolder(music));
        log.wait_for(|e| snapshot_with(e, 3));
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn service_runs_on_its_named_thread() {
        let env = Env::new();
        let (tx, rx) = mpsc::channel();
        let on_event: OnEvent = Box::new(move |_| {
            let _ = tx.send(thread::current().name().map(str::to_owned));
        });
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        assert_eq!(
            rx.recv_timeout(WAIT).unwrap().as_deref(),
            Some("aria-library")
        );
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn first_snapshot_comes_before_the_startup_scan() {
        let env = Env::new();
        let music = env.folder("music", 2);
        env.seed(&music);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        let first = log.wait_for(|_| true);
        let LibraryEvent::Snapshot(first) = first else {
            panic!("first event: {first:?}");
        };
        assert_eq!(first.folders.len(), 1, "the library shows before any scan");
        assert!(first.tracks.is_empty());
        log.wait_for(|e| snapshot_with(e, 2));
        assert_eq!(log.scan_ends(), 1, "the scan ended before its snapshot");
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn save_queue_during_scan_is_not_delayed() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress, is_queue]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();

        // Stopped inside the scan's first `on_batch`, which wrote the first tracks.
        log.wait_for(is_progress);
        handle.send(LibraryRequest::SaveQueue(record()));
        handle.send(LibraryRequest::SavePosition {
            current: Some(TrackId(8)),
            position_ms: 9_876,
        });
        handle.send(LibraryRequest::SetDuration(TrackId(1), 123_456));
        handle.send(LibraryRequest::LoadQueue);
        release.send(()).unwrap();

        // Stopped again, by the answer. No scan end has been seen, so the scan is running here,
        // and what another connection reads was written during it.
        let moved = QueueRecord {
            position_ms: 9_876,
            ..record()
        };
        let answer = log.wait_for(is_queue);
        assert_eq!(answer, LibraryEvent::QueueLoaded(Some(moved.clone())));
        assert_eq!(log.scan_ends(), 0, "the scan had already ended");
        let other = env.open();
        assert_eq!(other.load_queue().unwrap(), Some(moved.clone()));
        let snapshot = other.snapshot().unwrap();
        assert_eq!(snapshot.track(TrackId(1)).unwrap().duration_ms, 123_456);
        drop(other);
        release.send(()).unwrap();

        log.wait_for(|e| snapshot_with(e, TREE));
        assert_eq!(log.scan_ends(), 1);
        assert!(handle.shutdown(WAIT));
        assert_eq!(env.open().load_queue().unwrap(), Some(moved));
    }

    #[test]
    fn a_folder_added_during_a_scan_shows_at_once_and_is_walked_after_it() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        let more = env.folder("more", 2);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();

        log.wait_for(is_progress);
        handle.send(LibraryRequest::AddFolder(more));
        release.send(()).unwrap();

        // The folder shows while the scan it interrupted is still running.
        log.wait_for(|e| matches!(e, LibraryEvent::Snapshot(s) if s.folders.len() == 2));
        assert_eq!(log.scan_ends(), 0, "it was added during the scan");
        log.wait_for(|e| snapshot_with(e, TREE + 2));
        assert_eq!(log.scan_ends(), 2, "an added folder starts a scan");
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn a_folder_removed_during_a_scan_goes_without_waiting_for_the_walk() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_progress);
        let id = env.open().folders().unwrap()[0].id;

        handle.send(LibraryRequest::RemoveFolder(id));
        release.send(()).unwrap();

        log.wait_for(|e| matches!(e, LibraryEvent::Snapshot(s) if s.folders.is_empty()));
        assert_eq!(log.scan_ends(), 1, "the scan was cancelled, not finished");
        assert!(handle.shutdown(WAIT));
        log.finish();
        assert_eq!(log.scan_ends(), 1, "no folder is left to scan");
        assert_eq!(env.open().track_count().unwrap(), 0);
    }

    #[test]
    fn removing_a_folder_during_a_scan_rescans_the_others() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        let more = env.folder("more", 2);
        {
            let mut library = env.open();
            library.add_folder(&music).unwrap();
            library.add_folder(&more).unwrap();
        }
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_progress);
        // The first folder added is the big one.
        let id = env.open().folders().unwrap()[0].id;

        handle.send(LibraryRequest::RemoveFolder(id));
        release.send(()).unwrap();

        log.wait_for(|e| snapshot_with(e, 2));
        assert_eq!(
            log.scan_ends(),
            2,
            "the cancelled scan, then the one after the removal"
        );
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn rescans_during_a_scan_queue_one_more() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();

        log.wait_for(is_progress);
        for _ in 0..3 {
            handle.send(LibraryRequest::Rescan);
        }
        release.send(()).unwrap();

        log.wait_for(is_scan_end);
        log.wait_for(is_scan_end);
        // A third scan would start before the service reads the shutdown, and end with its event.
        assert!(handle.shutdown(WAIT));
        log.finish();
        assert_eq!(log.scan_ends(), 2);
    }

    #[test]
    fn progress_goes_out_at_most_four_times_a_second() {
        let (tx, rx) = mpsc::channel();
        let (_requests, receiver) = crossbeam_channel::unbounded();
        let on_event: OnEvent = Box::new(move |event| {
            let _ = tx.send(event);
        });
        let mut service = Service::new(receiver, Arc::default(), on_event);
        let progress = ScanProgress {
            seen: 1,
            changed: 0,
        };
        // The instants are given, so a stalled machine changes nothing here.
        let start = Instant::now();
        for ms in [0, 100, 249, 250, 499, 500] {
            service.report_progress(progress, start + Duration::from_millis(ms));
        }
        let sent: Vec<_> = rx.try_iter().collect();
        assert_eq!(sent, vec![LibraryEvent::Progress(Some(progress)); 3]);
    }

    #[test]
    fn throttle_opens_every_interval() {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        assert!(throttle.ready(start), "the first one goes out");
        assert!(!throttle.ready(start + PROGRESS_INTERVAL / 2));
        assert!(throttle.ready(start + PROGRESS_INTERVAL));
        assert!(!throttle.ready(start + PROGRESS_INTERVAL));
    }

    #[test]
    fn newer_database_disables_the_library() {
        let env = Env::new();
        let music = env.folder("music", 1);
        env.seed(&music);
        // `user_version` is the big-endian number at offset 60 of the file.
        let paths = env.paths();
        let mut bytes = fs::read(&paths.db).unwrap();
        bytes[60..64].copy_from_slice(&(SCHEMA_VERSION + 1).to_be_bytes());
        fs::write(&paths.db, &bytes).unwrap();

        let (on_event, mut log) = recording();
        let handle = LibraryService::start(paths.clone(), on_event).unwrap();
        log.wait_for(|e| notice_is(e, "library-newer"));
        log.wait_for(|e| snapshot_with(e, 0));

        handle.send(LibraryRequest::Rescan);
        handle.send(LibraryRequest::AddFolder(music));
        // Requests are served in order, so this answer comes after the two above.
        handle.send(LibraryRequest::LoadQueue);
        let answer = log.wait_for(is_queue);
        assert_eq!(answer, LibraryEvent::QueueLoaded(None));
        assert!(handle.shutdown(WAIT));
        log.finish();
        assert_eq!(log.seen.len(), 3, "events: {:?}", log.seen);
        assert_eq!(
            fs::read(&paths.db).unwrap(),
            bytes,
            "the file is left alone"
        );
    }

    #[test]
    fn a_failed_open_is_not_corruption() {
        let env = Env::new();
        let paths = env.paths();
        // A directory where the database should be cannot be opened.
        fs::create_dir(&paths.db).unwrap();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(paths.clone(), on_event).unwrap();
        log.wait_for(|e| notice_is(e, "library-unavailable"));
        log.wait_for(|e| snapshot_with(e, 0));
        assert!(handle.shutdown(WAIT));
        assert!(paths.db.is_dir());
        assert!(!env.dir.path().join("library.db.bak").exists());
    }

    #[test]
    fn a_collection_command_with_the_library_disabled_gives_the_unavailable_notice() {
        let env = Env::new();
        let paths = env.paths();
        fs::create_dir(&paths.db).unwrap();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(paths, on_event).unwrap();
        log.wait_for(|e| snapshot_with(e, 0));

        handle.send(LibraryRequest::ClearHistory);
        handle.send(LibraryRequest::RecordPlay(TrackId(1)));
        handle.send(LibraryRequest::LoadQueue);
        log.wait_for(is_queue);
        assert!(handle.shutdown(WAIT));
        log.finish();
        let notices = log.notices("library-unavailable");
        assert_eq!(notices.len(), 2, "one for the open, one for the click");
        assert_eq!(count_collections(&log), 0);
    }

    #[test]
    fn recovered_database_is_reported() {
        let env = Env::new();
        let paths = env.paths();
        fs::write(&paths.db, vec![0x5A; 8192]).unwrap();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(paths, on_event).unwrap();
        log.wait_for(|e| notice_is(e, "library-recovered"));
        log.wait_for(is_snapshot);
        assert!(handle.shutdown(WAIT));
        assert!(env.dir.path().join("library.db.bak").exists());
    }

    #[test]
    fn shutdown_cancels_a_scan() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();

        log.wait_for(is_progress);
        handle.send(LibraryRequest::Shutdown);
        // The thread is inside the scan and reads no requests, so the flag is what reaches it.
        assert!(handle.cancel.load(Ordering::SeqCst));
        release.send(()).unwrap();

        assert!(handle.shutdown(Duration::from_secs(2)));
        log.finish();
        assert_eq!(log.scan_ends(), 1, "a cancelled scan still ends");
        assert_eq!(log.snapshots().len(), 1, "no snapshot during shutdown");
        assert!(env.open().track_count().unwrap() < TREE as u64);
    }

    #[test]
    fn requests_before_shutdown_are_still_served() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        let more = env.folder("more", 1);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();

        log.wait_for(is_progress);
        handle.send(LibraryRequest::AddFolder(more));
        handle.send(LibraryRequest::SaveQueue(record()));
        handle.send(LibraryRequest::Shutdown);
        release.send(()).unwrap();

        assert!(handle.shutdown(WAIT));
        let other = env.open();
        assert_eq!(other.load_queue().unwrap(), Some(record()));
        assert_eq!(other.folders().unwrap().len(), 2);
    }

    #[test]
    fn a_dropped_handle_stops_the_thread_during_a_scan() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_progress);
        drop(handle);
        release.send(()).unwrap();
        // The thread drops `on_event` as it ends, which closes the channel. A thread still
        // waiting for requests would keep it open until this times out.
        loop {
            match log.events.recv_timeout(WAIT) {
                Ok(event) => log.seen.push(event),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("the thread did not stop"),
            }
        }
        assert_eq!(log.scan_ends(), 1);
    }

    #[test]
    fn a_cancelled_scan_sends_what_it_changed() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();

        log.wait_for(is_progress);
        // Cancelled without a shutdown.
        handle.cancel.store(true, Ordering::SeqCst);
        release.send(()).unwrap();

        let last = log.wait_for(|e| matches!(e, LibraryEvent::Snapshot(s) if !s.tracks.is_empty()));
        let LibraryEvent::Snapshot(last) = last else {
            panic!("not a snapshot: {last:?}");
        };
        assert!(last.tracks.len() < TREE);
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn a_scan_that_changed_nothing_sends_no_snapshot() {
        let env = Env::new();
        let music = env.folder("music", 2);
        env.seed(&music);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(|e| snapshot_with(e, 2));

        handle.send(LibraryRequest::Rescan);
        log.wait_for(is_scan_end);
        // A later scan only starts once the one before has sent everything it had to send.
        handle.send(LibraryRequest::Rescan);
        log.wait_for(is_scan_end);
        assert_eq!(log.snapshots().len(), 2, "events: {:?}", log.seen);
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn unreadable_files_are_counted_in_a_notice() {
        let env = Env::new();
        let music = env.folder("music", 1);
        fs::write(music.join("broken.mp3"), b"not audio").unwrap();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        handle.send(LibraryRequest::AddFolder(music));
        let notice = log.wait_for(|e| notice_is(e, "library-scan-skipped"));
        let LibraryEvent::Notice(notice) = notice else {
            panic!("not a notice: {notice:?}");
        };
        assert_eq!(notice.args, [("count", "1".to_owned())]);
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn unavailable_notice_fires_when_a_folder_becomes_unavailable() {
        let env = Env::new();
        let music = env.folder("Very Personal Music", 2);
        env.seed(&music);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(|e| snapshot_with(e, 2));
        assert!(log.notices("library-folder-unavailable").is_empty());

        fs::remove_dir_all(&music).unwrap();
        handle.send(LibraryRequest::Rescan);
        let notice = log.wait_for(|e| notice_is(e, "library-folder-unavailable"));
        let LibraryEvent::Notice(notice) = notice else {
            panic!("not a notice: {notice:?}");
        };
        assert_eq!(
            notice.args,
            [("folder", "Very Personal Music".to_owned())],
            "the last path component only"
        );
        // The folder's flag changed, and the tracks are kept.
        let last = log.wait_for(is_snapshot);
        assert!(matches!(
            last,
            LibraryEvent::Snapshot(s) if !s.folders[0].available && s.tracks.len() == 2
        ));

        // Already known: later scans stay quiet. Each scan finishes before the next one starts.
        for _ in 0..2 {
            handle.send(LibraryRequest::Rescan);
            log.wait_for(is_scan_end);
        }
        assert_eq!(log.notices("library-folder-unavailable").len(), 1);
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn a_folder_known_to_be_unavailable_is_quiet_after_a_restart() {
        let env = Env::new();
        let music = env.folder("music", 1);
        env.seed(&music);
        let mut library = env.open();
        let never = AtomicBool::new(false);
        library.scan(&never, &mut |_, _| {}).unwrap();
        fs::remove_dir_all(&music).unwrap();
        library.scan(&never, &mut |_, _| {}).unwrap();
        drop(library);

        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_scan_end);
        assert!(handle.shutdown(WAIT));
        log.finish();
        assert!(log.notices("library-folder-unavailable").is_empty());
    }

    #[test]
    fn add_folder_refusals_are_notices() {
        let env = Env::new();
        let music = env.folder("music", 1);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        handle.send(LibraryRequest::AddFolder(music.clone()));
        log.wait_for(|e| snapshot_with(e, 1));

        handle.send(LibraryRequest::AddFolder(music.clone()));
        log.wait_for(|e| notice_is(e, "library-folder-duplicate"));
        handle.send(LibraryRequest::AddFolder(music.join("inner")));
        log.wait_for(|e| notice_is(e, "library-folder-nested"));
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn remove_folder_sends_a_snapshot_and_keeps_the_files() {
        let env = Env::new();
        let music = env.folder("music", 2);
        env.seed(&music);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        let last = log.wait_for(|e| snapshot_with(e, 2));
        let LibraryEvent::Snapshot(last) = last else {
            panic!("not a snapshot: {last:?}");
        };
        handle.send(LibraryRequest::RemoveFolder(last.folders[0].id));
        log.wait_for(|e| snapshot_with(e, 0));
        assert!(handle.shutdown(WAIT));
        assert_eq!(fs::read_dir(&music).unwrap().count(), 2);
    }

    #[test]
    fn clear_artwork_sends_a_snapshot_without_artwork() {
        let env = Env::new();
        let music = env.folder("music", 0);
        fs::copy(fixture("cover.flac"), music.join("cover.flac")).unwrap();
        env.seed(&music);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(|e| {
            matches!(e, LibraryEvent::Snapshot(s) if s.tracks.len() == 1
                && s.tracks[0].artwork.is_some())
        });

        handle.send(LibraryRequest::ClearArtwork);
        log.wait_for(|e| {
            matches!(e, LibraryEvent::Snapshot(s) if s.tracks.len() == 1
                && s.tracks[0].artwork.is_none())
        });
        assert!(handle.shutdown(WAIT));
    }

    fn is_collections(event: &LibraryEvent) -> bool {
        matches!(event, LibraryEvent::Collections(_))
    }

    fn is_collections_with_recent(event: &LibraryEvent) -> bool {
        matches!(event, LibraryEvent::Collections(c) if !c.recent.is_empty())
    }

    fn collections_of(event: LibraryEvent) -> Arc<Collections> {
        match event {
            LibraryEvent::Collections(collections) => collections,
            other => panic!("not collections: {other:?}"),
        }
    }

    /// A service over a library with one scanned track, past its startup. The track's id is
    /// returned.
    fn started_with_a_track(env: &Env) -> (LibraryHandle, Log, TrackId) {
        let music = env.folder("music", 1);
        env.seed(&music);
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        let LibraryEvent::Snapshot(snapshot) = log.wait_for(|e| snapshot_with(e, 1)) else {
            panic!("not a snapshot");
        };
        let track = snapshot.tracks[0].id;
        // The collections that follow the snapshot, so the scan has nothing more to send.
        log.wait_for(is_collections);
        (handle, log, track)
    }

    fn count_collections(log: &Log) -> usize {
        log.seen.iter().filter(|e| is_collections(e)).count()
    }

    #[test]
    fn collections_follow_every_snapshot() {
        let env = Env::new();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_collections);
        assert!(handle.shutdown(WAIT));
        let kinds: Vec<bool> = log
            .seen
            .iter()
            .filter(|e| is_snapshot(e) || is_collections(e))
            .map(is_snapshot)
            .collect();
        assert_eq!(kinds, [true, false], "a snapshot, then collections");
    }

    #[test]
    fn a_favorite_is_reported_without_a_new_snapshot() {
        let env = Env::new();
        let (handle, mut log, track) = started_with_a_track(&env);
        let before = log.seen.len();

        handle.send(LibraryRequest::SetFavorite {
            track,
            favorite: true,
        });
        let event =
            log.wait_for(|e| matches!(e, LibraryEvent::Collections(c) if c.is_favorite(track)));
        assert_eq!(collections_of(event).favorites, [track]);
        assert!(handle.shutdown(WAIT));
        log.finish();
        assert!(
            log.seen[before..].iter().all(|e| !is_snapshot(e)),
            "seen: {:?}",
            &log.seen[before..]
        );
    }

    #[test]
    fn an_invalid_playlist_name_gives_a_notice_and_no_collections() {
        let env = Env::new();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_collections);
        let before = count_collections(&log);

        handle.send(LibraryRequest::CreatePlaylist {
            name: "   ".into(),
            first: None,
        });
        log.wait_for(|e| notice_is(e, "playlist-name-invalid"));
        handle.send(LibraryRequest::CreatePlaylist {
            name: "Road".into(),
            first: None,
        });
        handle.send(LibraryRequest::RenamePlaylist {
            id: PlaylistId(1),
            name: String::new(),
        });
        let event = log.wait_for(is_collections);
        assert_eq!(collections_of(event).playlists[0].name, "Road");
        handle.send(LibraryRequest::LoadQueue);
        log.wait_for(is_queue);
        assert!(handle.shutdown(WAIT));
        log.finish();
        assert_eq!(count_collections(&log), before + 1);
        let notices = log.notices("playlist-name-invalid");
        assert_eq!(notices.len(), 2);
        assert_eq!(notices[0].level, NoticeLevel::Warning);
        assert!(log.notices("library-action-failed").is_empty());
    }

    #[test]
    fn a_command_that_changes_nothing_sends_nothing() {
        let env = Env::new();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_collections);
        let before = count_collections(&log);

        handle.send(LibraryRequest::DeletePlaylist(PlaylistId(99)));
        handle.send(LibraryRequest::RenamePlaylist {
            id: PlaylistId(99),
            name: "Nope".into(),
        });
        handle.send(LibraryRequest::LoadQueue);
        log.wait_for(is_queue);
        assert!(handle.shutdown(WAIT));
        log.finish();
        assert_eq!(count_collections(&log), before);
        assert!(log.notices("library-action-failed").is_empty());
        assert!(log.notices("playlist-name-invalid").is_empty());
    }

    #[test]
    fn collection_changes_are_served_during_a_scan() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_progress);

        handle.send(LibraryRequest::SetFavorite {
            track: TrackId(1),
            favorite: true,
        });
        release.send(()).unwrap();

        let event = log
            .wait_for(|e| matches!(e, LibraryEvent::Collections(c) if c.is_favorite(TrackId(1))));
        assert_eq!(collections_of(event).favorites, [TrackId(1)]);
        assert_eq!(log.scan_ends(), 0, "it was served during the scan");
        log.wait_for(|e| snapshot_with(e, TREE));
        assert_eq!(log.scan_ends(), 1, "the scan went on to its end");
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn record_play_then_clear_history() {
        let env = Env::new();
        let (handle, mut log, track) = started_with_a_track(&env);

        handle.send(LibraryRequest::RecordPlay(track));
        let event = log.wait_for(is_collections_with_recent);
        assert_eq!(collections_of(event).recent, [track]);
        handle.send(LibraryRequest::ClearHistory);
        let event =
            log.wait_for(|e| matches!(e, LibraryEvent::Collections(c) if c.recent.is_empty()));
        assert!(collections_of(event).recent.is_empty());
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn a_failed_read_after_a_play_is_only_logged() {
        let (_requests, receiver) = crossbeam_channel::unbounded();
        let (on_event, mut log) = recording();
        let service = Service::new(receiver, Arc::default(), on_event);
        let failed = || Err(LibraryError::Io(std::io::Error::other("test read fails")));

        service.send_read_collections(failed(), OnReadFailure::Log);
        log.finish();
        assert!(log.seen.is_empty(), "{:?}", log.seen);

        // A change somebody asked for still gets its notice.
        service.send_read_collections(failed(), OnReadFailure::Notify);
        log.finish();
        assert_eq!(
            log.notices("library-action-failed").len(),
            1,
            "{:?}",
            log.seen
        );
    }

    // Soundboard.

    fn is_sounds(event: &LibraryEvent) -> bool {
        matches!(event, LibraryEvent::Sounds(_))
    }

    fn stored_of(event: LibraryEvent) -> Vec<StoredSound> {
        match event {
            LibraryEvent::Sounds(sounds) => sounds,
            other => panic!("not sounds: {other:?}"),
        }
    }

    fn sounds_of(event: LibraryEvent) -> Vec<SoundView> {
        stored_of(event)
            .into_iter()
            .map(|sound| sound.view)
            .collect()
    }

    fn count_sounds(log: &Log) -> usize {
        log.seen.iter().filter(|e| is_sounds(e)).count()
    }

    fn hotkey(text: &str) -> Hotkey {
        text.parse().unwrap()
    }

    /// A copy of a short track at `name` in the test's folder.
    fn sound_file(env: &Env, name: &str) -> PathBuf {
        let path = env.dir.path().join(name);
        fs::copy(fixture("tone.ogg"), &path).unwrap();
        path
    }

    /// A service past its startup, with no sounds yet.
    fn started_for_sounds(env: &Env) -> (LibraryHandle, Log) {
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        let first = sounds_of(log.wait_for(is_sounds));
        assert!(first.is_empty());
        (handle, log)
    }

    /// Adds `paths` and returns the sounds that come back.
    fn add(handle: &LibraryHandle, log: &mut Log, paths: Vec<PathBuf>) -> Vec<SoundView> {
        handle.send(LibraryRequest::AddSounds(paths));
        sounds_of(log.wait_for(is_sounds))
    }

    /// Waits until every request sent so far has been served, then stops the service.
    fn finish_sounds(handle: LibraryHandle, log: &mut Log) {
        handle.send(LibraryRequest::LoadQueue);
        log.wait_for(is_queue);
        assert!(handle.shutdown(WAIT));
        log.finish();
    }

    #[test]
    fn the_sounds_go_out_once_the_library_opens() {
        let env = Env::new();
        let path = sound_file(&env, "horn.ogg");
        env.open().add_sounds(&[path]).unwrap();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        let sounds = sounds_of(log.wait_for(is_sounds));
        assert_eq!(sounds.len(), 1);
        assert_eq!(sounds[0].name, "horn");
        assert!(!sounds[0].missing && !sounds[0].playing);
        finish_sounds(handle, &mut log);
        assert_eq!(count_sounds(&log), 1, "a scan does not send them again");
    }

    #[test]
    fn each_sound_command_sends_the_sounds() {
        let env = Env::new();
        let (handle, mut log) = started_for_sounds(&env);
        let sounds = add(
            &handle,
            &mut log,
            vec![sound_file(&env, "a.ogg"), sound_file(&env, "b.ogg")],
        );
        let names: Vec<&str> = sounds.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["a", "b"]);
        assert!(sounds.iter().all(|s| s.volume == 1.0 && s.hotkey.is_none()));
        let (a, b) = (sounds[0].id, sounds[1].id);

        handle.send(LibraryRequest::RenameSound {
            id: a,
            name: "  Horn ".into(),
        });
        assert_eq!(sounds_of(log.wait_for(is_sounds))[0].name, "Horn");

        handle.send(LibraryRequest::SetSoundVolume { id: b, volume: 0.3 });
        assert_eq!(sounds_of(log.wait_for(is_sounds))[1].volume, 0.3);

        handle.send(LibraryRequest::SetSoundHotkey {
            id: a,
            hotkey: Some(hotkey("Ctrl+F1")),
            reserved: Vec::new(),
        });
        let sounds = sounds_of(log.wait_for(is_sounds));
        assert_eq!(sounds[0].hotkey, Some(hotkey("Ctrl+F1")));
        let stored = env.open().sounds().unwrap();
        assert_eq!(
            stored[0].hotkey.as_deref(),
            Some("Ctrl+F1"),
            "stored as text"
        );

        handle.send(LibraryRequest::SetSoundHotkey {
            id: a,
            hotkey: None,
            reserved: Vec::new(),
        });
        assert_eq!(sounds_of(log.wait_for(is_sounds))[0].hotkey, None);

        handle.send(LibraryRequest::RemoveSound(a));
        let sounds = sounds_of(log.wait_for(is_sounds));
        assert_eq!(sounds.len(), 1);
        assert_eq!(sounds[0].id, b);
        finish_sounds(handle, &mut log);
        assert!(log.notices("library-action-failed").is_empty());
    }

    #[test]
    fn an_invalid_name_changes_nothing_and_gives_a_notice() {
        let env = Env::new();
        let (handle, mut log) = started_for_sounds(&env);
        let id = add(&handle, &mut log, vec![sound_file(&env, "a.ogg")])[0].id;
        let before = count_sounds(&log);

        for name in ["   ".to_owned(), "x".repeat(51)] {
            handle.send(LibraryRequest::RenameSound { id, name });
        }
        finish_sounds(handle, &mut log);
        assert_eq!(count_sounds(&log), before);
        let notices = log.notices("sound-name-invalid");
        assert_eq!(notices.len(), 2);
        assert_eq!(notices[0].level, NoticeLevel::Warning);
        assert_eq!(env.open().sounds().unwrap()[0].name, "a");
    }

    #[test]
    fn adding_past_the_limit_gives_a_notice() {
        let env = Env::new();
        let path = sound_file(&env, "a.ogg");
        let (handle, mut log) = started_for_sounds(&env);
        let sounds = add(&handle, &mut log, vec![path.clone(); 99]);
        assert_eq!(sounds.len(), 99);
        assert!(log.notices("sound-limit").is_empty());

        let sounds = add(&handle, &mut log, vec![path.clone(); 3]);
        assert_eq!(sounds.len(), 100);
        let notices = log.notices("sound-limit");
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].args, [("max", "100".to_owned())]);

        let before = count_sounds(&log);
        handle.send(LibraryRequest::AddSounds(vec![path]));
        finish_sounds(handle, &mut log);
        assert_eq!(count_sounds(&log), before, "nothing was added");
        assert_eq!(log.notices("sound-limit").len(), 2);
    }

    #[test]
    fn a_hotkey_used_by_another_sound_is_refused() {
        let env = Env::new();
        let (handle, mut log) = started_for_sounds(&env);
        let paths = vec![sound_file(&env, "a.ogg"), sound_file(&env, "b.ogg")];
        let sounds = add(&handle, &mut log, paths);
        let (a, b) = (sounds[0].id, sounds[1].id);
        let set = |id, text: &str| LibraryRequest::SetSoundHotkey {
            id,
            hotkey: Some(hotkey(text)),
            reserved: Vec::new(),
        };
        handle.send(set(a, "Ctrl+F1"));
        log.wait_for(is_sounds);
        let before = count_sounds(&log);

        handle.send(set(b, "Ctrl+F1"));
        log.wait_for(|e| notice_is(e, "hotkey-taken"));
        // A sound may be given the hotkey it already has.
        handle.send(set(a, "Ctrl+F1"));
        log.wait_for(is_sounds);
        finish_sounds(handle, &mut log);
        assert_eq!(count_sounds(&log), before + 1);
        assert_eq!(log.notices("hotkey-taken").len(), 1);
        assert_eq!(env.open().sounds().unwrap()[1].hotkey, None);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_hotkey_aria_uses_itself_is_refused() {
        let env = Env::new();
        let (handle, mut log) = started_for_sounds(&env);
        let id = add(&handle, &mut log, vec![sound_file(&env, "a.ogg")])[0].id;
        let before = count_sounds(&log);
        for text in ["Ctrl+1", "Ctrl+0", "Ctrl+Alt+R"] {
            handle.send(LibraryRequest::SetSoundHotkey {
                id,
                hotkey: Some(hotkey(text)),
                reserved: Vec::new(),
            });
        }
        finish_sounds(handle, &mut log);
        assert_eq!(count_sounds(&log), before);
        assert_eq!(log.notices("hotkey-taken").len(), 3);
        assert_eq!(env.open().sounds().unwrap()[0].hotkey, None);
    }

    #[test]
    fn a_hotkey_equal_to_stop_all_is_refused() {
        let env = Env::new();
        let (handle, mut log) = started_for_sounds(&env);
        let id = add(&handle, &mut log, vec![sound_file(&env, "a.ogg")])[0].id;
        let before = count_sounds(&log);
        handle.send(LibraryRequest::SetSoundHotkey {
            id,
            hotkey: Some(hotkey("Ctrl+Alt+S")),
            reserved: vec![hotkey("Ctrl+Alt+S")],
        });
        log.wait_for(|e| notice_is(e, "hotkey-taken"));
        finish_sounds(handle, &mut log);
        assert_eq!(count_sounds(&log), before);
        assert_eq!(env.open().sounds().unwrap()[0].hotkey, None);
    }

    #[test]
    fn a_hotkey_that_is_not_allowed_is_refused() {
        let env = Env::new();
        let (handle, mut log) = started_for_sounds(&env);
        let id = add(&handle, &mut log, vec![sound_file(&env, "a.ogg")])[0].id;
        let before = count_sounds(&log);
        for text in ["A", "Shift+A", "5"] {
            handle.send(LibraryRequest::SetSoundHotkey {
                id,
                hotkey: Some(hotkey(text)),
                reserved: Vec::new(),
            });
        }
        finish_sounds(handle, &mut log);
        assert_eq!(count_sounds(&log), before);
        assert_eq!(log.notices("hotkey-not-allowed").len(), 3);
        assert_eq!(env.open().sounds().unwrap()[0].hotkey, None);
    }

    #[test]
    fn a_stored_hotkey_that_cannot_be_read_is_shown_as_none() {
        let env = Env::new();
        {
            let mut library = env.open();
            library
                .add_sounds(&[
                    sound_file(&env, "a.ogg"),
                    sound_file(&env, "b.ogg"),
                    sound_file(&env, "c.ogg"),
                ])
                .unwrap();
            let ids: Vec<SoundId> = library.sounds().unwrap().iter().map(|s| s.id).collect();
            library.set_sound_hotkey(ids[0], Some("Hyper+Q")).unwrap();
            library.set_sound_hotkey(ids[1], Some("")).unwrap();
            // Read, but a plain typing key, so never registered.
            library.set_sound_hotkey(ids[2], Some("Shift+A")).unwrap();
        }
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        let sounds = sounds_of(log.wait_for(is_sounds));
        assert!(sounds.iter().all(|s| s.hotkey.is_none()), "{sounds:?}");
        finish_sounds(handle, &mut log);
        assert!(log.notices("library-action-failed").is_empty());
    }

    #[test]
    fn the_sounds_carry_their_files_and_volumes() {
        let env = Env::new();
        let path = sound_file(&env, "a.ogg");
        let (handle, mut log) = started_for_sounds(&env);
        let id = add(&handle, &mut log, vec![path.clone()])[0].id;
        handle.send(LibraryRequest::SetSoundVolume { id, volume: 0.4 });
        let stored = stored_of(log.wait_for(is_sounds));
        assert_eq!(stored[0].path, path);
        assert_eq!(stored[0].view.volume, 0.4);
        finish_sounds(handle, &mut log);
    }

    #[test]
    fn a_failed_sound_is_told_apart_as_missing_or_unplayable() {
        let env = Env::new();
        let gone = env.dir.path().join("gone.ogg");
        let broken = env.dir.path().join("broken.ogg");
        fs::write(&broken, b"not audio").unwrap();
        let (handle, mut log) = started_for_sounds(&env);
        let sounds = add(&handle, &mut log, vec![gone.clone(), broken.clone()]);
        assert!(sounds[0].missing && !sounds[1].missing);
        let (gone_id, broken_id) = (sounds[0].id, sounds[1].id);
        let failed = |id| LibraryRequest::CheckSound { id, failed: true };
        let before = count_sounds(&log);

        handle.send(failed(gone_id));
        log.wait_for(|e| notice_is(e, "sound-missing"));
        handle.send(failed(broken_id));
        log.wait_for(|e| notice_is(e, "sound-failed"));
        handle.send(LibraryRequest::LoadQueue);
        log.wait_for(is_queue);
        assert_eq!(count_sounds(&log), before, "nothing changed that shows");

        // A file that went after the sounds were sent is found out, and shows.
        fs::remove_file(&broken).unwrap();
        handle.send(failed(broken_id));
        assert!(sounds_of(log.wait_for(is_sounds))[1].missing);
        assert_eq!(log.notices("sound-missing").len(), 2);

        // One that came back and played is checked without a notice, and shows again.
        fs::copy(fixture("tone.ogg"), &gone).unwrap();
        handle.send(LibraryRequest::CheckSound {
            id: gone_id,
            failed: false,
        });
        assert!(!sounds_of(log.wait_for(is_sounds))[0].missing);
        finish_sounds(handle, &mut log);
        assert_eq!(log.notices("sound-missing").len(), 2);
        assert_eq!(log.notices("sound-failed").len(), 1);
    }

    #[test]
    fn a_database_error_during_a_sound_command_gives_a_notice_and_no_list() {
        let env = Env::new();
        let library = env.open();
        let (_requests, receiver) = crossbeam_channel::unbounded();
        let (on_event, mut log) = recording();
        let mut service = Service::new(receiver, Arc::default(), on_event);
        let failed = || LibraryError::Io(std::io::Error::other("test write fails"));

        service.finish_sound_change(&library, Err(failed()));
        service.finish_adding_sounds(&library, 2, Err(failed()));
        log.finish();
        assert_eq!(
            log.notices("library-action-failed").len(),
            2,
            "{:?}",
            log.seen
        );
        assert_eq!(count_sounds(&log), 0, "the UI keeps what it shows");
        assert!(log.notices("sound-limit").is_empty());
    }

    #[test]
    fn an_unknown_id_changes_nothing() {
        let env = Env::new();
        let (handle, mut log) = started_for_sounds(&env);
        add(&handle, &mut log, vec![sound_file(&env, "a.ogg")]);
        let before = log.seen.len();
        let unknown = SoundId(99);
        for request in [
            LibraryRequest::RenameSound {
                id: unknown,
                name: "Horn".into(),
            },
            LibraryRequest::SetSoundVolume {
                id: unknown,
                volume: 0.5,
            },
            LibraryRequest::SetSoundHotkey {
                id: unknown,
                hotkey: Some(hotkey("Ctrl+F1")),
                reserved: Vec::new(),
            },
            LibraryRequest::RemoveSound(unknown),
            LibraryRequest::CheckSound {
                id: unknown,
                failed: true,
            },
        ] {
            handle.send(request);
        }
        finish_sounds(handle, &mut log);
        let after: Vec<_> = log.seen[before..].iter().filter(|e| !is_queue(e)).collect();
        assert!(after.is_empty(), "{after:?}");
        assert_eq!(env.open().sounds().unwrap().len(), 1);
    }

    #[test]
    fn sound_commands_with_the_library_disabled_give_the_unavailable_notice() {
        let env = Env::new();
        let paths = env.paths();
        fs::create_dir(&paths.db).unwrap();
        let (on_event, mut log) = recording();
        let handle = LibraryService::start(paths, on_event).unwrap();
        log.wait_for(|e| snapshot_with(e, 0));

        let id = SoundId(1);
        for request in [
            LibraryRequest::AddSounds(vec![PathBuf::from("a.ogg")]),
            LibraryRequest::RenameSound {
                id,
                name: "Horn".into(),
            },
            LibraryRequest::SetSoundVolume { id, volume: 0.5 },
            LibraryRequest::SetSoundHotkey {
                id,
                hotkey: None,
                reserved: Vec::new(),
            },
            LibraryRequest::RemoveSound(id),
            // Nobody clicked this one, so it is not answered.
            LibraryRequest::CheckSound { id, failed: true },
        ] {
            handle.send(request);
        }
        finish_sounds(handle, &mut log);
        assert_eq!(
            log.notices("library-unavailable").len(),
            6,
            "the open, then 5"
        );
        assert_eq!(count_sounds(&log), 0);
    }

    #[test]
    fn sound_commands_are_served_during_a_scan() {
        let env = Env::new();
        let music = env.folder("music", TREE);
        env.seed(&music);
        let path = sound_file(&env, "a.ogg");
        let (on_event, mut log, release) = pausing(&[is_progress]);
        let handle = LibraryService::start(env.paths(), on_event).unwrap();
        log.wait_for(is_progress);

        handle.send(LibraryRequest::AddSounds(vec![path]));
        release.send(()).unwrap();
        let sounds = log.wait_for(|e| matches!(e, LibraryEvent::Sounds(s) if s.len() == 1));
        assert_eq!(sounds_of(sounds).len(), 1);
        assert_eq!(log.scan_ends(), 0, "it was served during the scan");
        assert!(handle.shutdown(WAIT));
    }

    #[test]
    fn folder_names_are_the_last_component() {
        assert_eq!(folder_name(Path::new("some/where/Music")), "Music");
        assert_eq!(folder_name(Path::new("some/where/Music/")), "Music");
        // A drive root has no last name; what there is names no person.
        assert_eq!(folder_name(Path::new("/")), "/");
    }
}
