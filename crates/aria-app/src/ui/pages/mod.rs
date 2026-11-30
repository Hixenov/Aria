//! The page shown in the central panel, one per [`Route`].

mod albums;
mod artists;
mod home;
mod library;
mod liked;
mod local_music;
mod playlists;
mod search;
mod settings;
mod soundboard;
mod spotify_lists;
#[cfg(test)]
mod test_support;

use aria_core::{
    DeviceInfo,
    hotkey::Hotkey,
    i18n::Localizer,
    settings::Settings,
    soundboard::SoundboardState,
    spotify_service::SpotifyRequest,
    update_service::{UpdateRequest, UpdateStatus},
};
use aria_library::{Collections, FolderId, PlaylistId, SoundId, TrackId};
use eframe::egui::Ui;

pub use self::local_music::{LibraryView, Scope, SortKey, Tab, TrackView};
pub use self::settings::show_every_category;

use crate::{
    artwork::ArtworkTextures,
    nav::Route,
    spotify::{RemoteCovers, SpotifyUi},
    ui::theme::Palette,
};

/// What a page reads, and where it leaves requests for the app.
pub struct PageCtx<'a> {
    /// Localized text.
    pub tr: &'a Localizer,
    /// Colors for the active theme.
    pub palette: Palette,
    /// The current settings.
    pub settings: &'a Settings,
    /// Whether Aria's directories are known, so they can be opened.
    pub paths_available: bool,
    /// Whether this platform has the exclusive output. Where it is off, its switch is disabled.
    pub exclusive_supported: bool,
    /// Whether the page has its modal dialog open. The app ignores navigation and panel
    /// shortcuts while it is set.
    pub modal_open: &'a mut bool,
    /// Requests for the app, handled after the page is drawn.
    pub out: &'a mut Vec<PageAction>,
    /// The library as the backend last reported it.
    pub library: &'a LibraryView,
    /// Favorites, playlists and recent plays as the backend last reported them. They can name
    /// tracks `library` does not know yet, or no longer.
    pub collections: &'a Collections,
    /// The sounds as the backend last reported them. Empty until it answers.
    pub soundboard: &'a SoundboardState,
    /// The hotkeys the system refused to register, which do not work now.
    pub inactive_hotkeys: &'a [Hotkey],
    /// The output devices as the backend last listed them. Empty until it answers.
    pub devices: &'a [DeviceInfo],
    /// The microphones as the backend last listed them. Empty until it answers.
    pub input_devices: &'a [DeviceInfo],
    /// Cover textures, when the thumbnails' folder is known. Without it, covers show as
    /// placeholders.
    pub artwork: Option<&'a mut ArtworkTextures>,
    /// Spotify, as the backend last reported it.
    pub spotify: &'a SpotifyUi,
    /// Spotify's covers.
    pub covers: &'a mut RemoteCovers,
    /// Where the update checker stands.
    pub update: &'a UpdateStatus,
}

/// A request from a page to the app.
#[derive(Clone, Debug, PartialEq)]
pub enum PageAction {
    /// Choose a picture for the background (since 0.5.7).
    ChooseBackground,
    /// Choose a picture for the chosen vinyl of the user's own (since 0.5.7).
    ChooseVinylPicture,
    /// Make a scheme of the user's own from a Winamp skin's colours (since 0.5.9).
    ImportSkin,
    /// For the update checker: check now, or install what was downloaded.
    Update(UpdateRequest),
    /// Apply and save these settings.
    UpdateSettings(Settings),
    /// A request for Spotify. For a sign-in the app fills in the page the browser shows.
    Spotify(SpotifyRequest),
    /// Ask for the name of a new Spotify playlist, which starts with the track `first`.
    AskSpotifyPlaylistName { first: Option<String> },
    /// Restore the default settings.
    ResetSettings,
    /// Open the settings folder in the file manager.
    OpenConfigDir,
    /// Open the log folder in the file manager.
    OpenLogDir,
    /// Make `ids`, in this order, the list being played, and start the one at `start`.
    PlayContext {
        /// The tracks, as the page shows them.
        ids: Vec<TrackId>,
        /// The index in `ids` of the track to start.
        start: usize,
    },
    /// Play a track right after the current one.
    PlayNext(TrackId),
    /// Put a track at the end of the queue.
    AddToQueue(TrackId),
    /// Ask the user for a folder to add to the library.
    PickFolder,
    /// Ask for an M3U file to make a playlist of.
    ImportPlaylist,
    /// Ask where to save this playlist as an M3U8 file.
    ExportPlaylist { id: PlaylistId, name: String },
    /// Ask for the folder to put a backup of the library and the settings in.
    PickBackupFolder,
    /// Ask for the folder of a backup to restore.
    PickRestoreFolder,
    /// Take a folder out of the library. Its files are left alone.
    RemoveFolder(FolderId),
    /// Scan the library's folders again.
    Rescan,
    /// Delete the saved artwork thumbnails.
    ClearArtwork,
    /// Mark or unmark a track as a favorite.
    SetFavorite {
        /// The track.
        track: TrackId,
        /// Whether it is now a favorite.
        favorite: bool,
    },
    /// Append a track to a playlist.
    AddToPlaylist {
        /// The playlist.
        playlist: PlaylistId,
        /// The track.
        track: TrackId,
    },
    /// Remove the entry at this stored position of a playlist.
    RemoveFromPlaylist {
        /// The playlist.
        playlist: PlaylistId,
        /// The entry's stored position.
        position: u32,
    },
    /// Move an entry of a playlist from one stored position to another.
    MoveInPlaylist {
        /// The playlist.
        playlist: PlaylistId,
        /// The entry's stored position now.
        from: u32,
        /// Its stored position afterwards.
        to: u32,
    },
    /// Delete a playlist. Its tracks stay in the library.
    DeletePlaylist(PlaylistId),
    /// Forget every recorded play.
    ClearHistory,
    /// Open the name dialog. Confirming it sends CreatePlaylist or RenamePlaylist.
    AskPlaylistName(NameFor),
    /// Ask the user for sound files to add to the soundboard.
    AddSounds,
    /// Open the name dialog. Confirming it sends RenameSound.
    AskSoundName(SoundId),
    /// Set a sound's volume, `0.0..=1.0`. Sent when the user lets go of the slider.
    SetSoundVolume {
        /// The sound.
        id: SoundId,
        /// Its new volume.
        volume: f32,
    },
    /// Take a sound off the soundboard. Its file is left alone.
    RemoveSound(SoundId),
    /// Play a sound from its start.
    PlaySound(SoundId),
    /// Stop every sound. The music goes on.
    StopSounds,
    /// Ask for a new hotkey for this sound.
    AskSoundHotkey(SoundId),
    /// Ask for a new hotkey for "Stop all".
    AskStopHotkey,
    /// Ask for a new hotkey that turns the microphone on and off.
    AskMicHotkey,
}

/// What the playlist name dialog is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameFor {
    /// A new playlist, starting with `first` if given.
    New {
        /// The track the playlist starts with.
        first: Option<TrackId>,
    },
    /// A new name for this playlist.
    Rename(PlaylistId),
    /// A new name for this sound.
    Sound(SoundId),
    /// A new Spotify playlist (its first track is kept by the app).
    SpotifyPlaylist,
}

/// Draws the page for `route`.
pub fn show(route: Route, ui: &mut Ui, ctx: &mut PageCtx<'_>) {
    match route {
        Route::Home => home::show(ui, ctx),
        Route::Search => search::show(ui, ctx),
        Route::Library => library::show(ui, ctx),
        Route::Liked => liked::show(ui, ctx),
        Route::Playlists => playlists::show(ui, ctx),
        Route::Albums => albums::show(ui, ctx),
        Route::Artists => artists::show(ui, ctx),
        Route::LocalMusic => local_music::show(ui, ctx),
        Route::Soundboard => soundboard::show(ui, ctx),
        Route::Settings => settings::show(ui, ctx),
    }
}
