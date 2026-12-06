//! What the whole app costs: that it draws nothing while nothing happens, and how long it takes
//! to make a frame with a library of 50,000 tracks, a playlist of 10,000 and 5,000 favorites.
//! Timings only mean something in a release build, so those run by hand:
//!
//! ```text
//! cargo test --release -p aria-app --test perf -- --ignored --nocapture
//! ```

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use aria_app::app::{AppDeps, AriaApp};
use aria_core::{
    chat::MicState,
    event::Event,
    i18n::Localizer,
    playback_service::{PlayerView, SleepState},
    player::queue::UpNext,
    settings::{Language, Settings},
};
use aria_library::{
    Album, Artist, Collections, Folder, FolderId, LibrarySnapshot, Playlist, PlaylistId,
    PlaylistItem, Track, TrackId,
};
use eframe::egui;

const TRACKS: usize = 50_000;
const SIZE: egui::Vec2 = egui::vec2(1600.0, 900.0);
/// A 60 Hz screen shows a frame this long.
const FRAME: Duration = Duration::from_micros(16_667);

fn id(i: usize) -> TrackId {
    TrackId(i64::try_from(i).unwrap_or(i64::MAX - 1) + 1)
}

fn library() -> LibrarySnapshot {
    let artists: Vec<Arc<str>> = (0..500).map(|i| format!("Artist {i}").into()).collect();
    let albums: Vec<Arc<str>> = (0..5_000).map(|i| format!("Album {i}").into()).collect();
    let tracks: Vec<Track> = (0..TRACKS)
        .map(|i| Track {
            id: id(i),
            folder: FolderId(1),
            path: format!("music/{i}.flac").into(),
            title: format!("Song {}", (i * 7_919) % TRACKS),
            artist: Some(Arc::clone(&artists[i / 10 % 500])),
            album: Some(Arc::clone(&albums[i / 10])),
            album_artist: None,
            track_no: None,
            disc_no: None,
            year: None,
            genre: None,
            duration_ms: 200_000,
            sample_rate: 44_100,
            channels: 2,
            bits_per_sample: 16,
            codec: Arc::from("flac"),
            artwork: None,
            added_at: 0,
        })
        .collect();
    LibrarySnapshot {
        albums: (0..5_000)
            .map(|a| Album {
                title: Some(Arc::clone(&albums[a])),
                artist: Some(Arc::clone(&artists[a % 500])),
                year: None,
                tracks: (0..10).map(|t| id(a * 10 + t)).collect(),
                artwork: None,
            })
            .collect(),
        artists: (0..500)
            .map(|a| Artist {
                name: Some(Arc::clone(&artists[a])),
                tracks: (0..TRACKS).filter(|i| i / 10 % 500 == a).map(id).collect(),
            })
            .collect(),
        tracks,
        folders: vec![Folder {
            id: FolderId(1),
            path: "music".into(),
            available: true,
        }],
    }
}

fn collections() -> Collections {
    let items = (0..10_000u32)
        .map(|position| PlaylistItem {
            position,
            track: TrackId(i64::from(position) * 5 + 1),
        })
        .collect();
    let playlist = Playlist {
        id: PlaylistId(1),
        name: "Long".to_owned(),
        items,
        unavailable: 0,
    };
    Collections::new(
        (0..5_000).map(|i| id(i * 10)).collect(),
        vec![playlist],
        (0..20).map(id).collect(),
    )
}

/// The pages of your own music, and Settings, with the keys that open them.
const PAGES: [(&str, egui::Key); 6] = [
    ("Home", egui::Key::Num1),
    ("Liked Songs", egui::Key::Num4),
    ("Playlists", egui::Key::Num5),
    ("Local Music", egui::Key::Num8),
    ("Settings", egui::Key::Num9),
    ("Soundboard", egui::Key::Num0),
];

struct Rig {
    ctx: egui::Context,
    app: AriaApp,
    time: f64,
    /// When the last frame asked for the next one. [`Duration::MAX`]: not until something
    /// happens.
    next: Duration,
}

/// The app over a large library, with a track loaded.
fn rig(playing: bool) -> Rig {
    let settings = Settings {
        language: Some(Language::En),
        right_panel_open: true,
        ..Settings::default()
    };
    let tr = Localizer::new(Language::En).unwrap_or_else(|err| panic!("English locale: {err}"));
    let ctx = egui::Context::default();
    let mut app = AriaApp::new(settings, tr, AppDeps::none(), vec![]);
    app.handle_event(&ctx, Event::LibraryUpdated(Arc::new(library())));
    app.handle_event(&ctx, Event::Collections(Arc::new(collections())));
    app.handle_event(
        &ctx,
        Event::Player(PlayerView {
            current: Some(id(0)),
            token: 1,
            playing,
            duration_ms: 200_000,
            upcoming: (1..500)
                .map(|i| UpNext {
                    track: id(i),
                    from_user: false,
                })
                .collect(),
            output: None,
            format: None,
            volume_locked: false,
            microphone: MicState::Off,
            microphone_name: None,
            sleep: SleepState::Off,
        }),
    );
    Rig {
        ctx,
        app,
        time: 0.0,
        next: Duration::ZERO,
    }
}

impl Rig {
    /// Makes a frame, as eframe does: logic, interface, then the shapes to triangles.
    fn frame(&mut self, events: Vec<egui::Event>) -> Duration {
        self.time += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events,
            ..egui::RawInput::default()
        };
        let start = Instant::now();
        let (ctx, app) = (&self.ctx, &mut self.app);
        let mut output = ctx.run_ui(input, |ui| {
            app.logic_frame(ctx);
            app.show(ui);
        });
        std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
        let took = start.elapsed();
        // There is no graphics card to give them to.
        output.textures_delta.clear();
        self.next = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |root| root.repaint_delay);
        took
    }

    fn key(&mut self, key: egui::Key, modifiers: egui::Modifiers) -> Duration {
        self.frame(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }])
    }

    /// The median and the slowest of `n` frames while the mouse moves over the page.
    fn steady(&mut self, n: usize) -> (Duration, Duration) {
        let mut took: Vec<Duration> = (0..n)
            .map(|i| {
                let y = 200.0 + (i % 50) as f32 * 8.0;
                self.frame(vec![egui::Event::PointerMoved(egui::pos2(700.0, y))])
            })
            .collect();
        took.sort();
        (took[n / 2], took[n - 1])
    }
}

#[test]
fn a_paused_aria_draws_no_frames_by_itself() {
    let mut rig = rig(false);
    for (name, key) in PAGES {
        rig.key(key, egui::Modifiers::COMMAND);
        // Two seconds: every fade, and the bar's settling, have ended.
        for _ in 0..120 {
            rig.frame(vec![]);
        }
        assert_eq!(rig.next, Duration::MAX, "{name} asks for frames");
    }
    rig.key(egui::Key::F11, egui::Modifiers::NONE);
    // The controls fade after 3 seconds.
    for _ in 0..600 {
        rig.frame(vec![]);
    }
    assert_eq!(rig.next, Duration::MAX, "the still record asks for frames");
}

#[test]
fn a_playing_aria_draws_a_few_frames_a_second_and_the_record_every_one() {
    let mut rig = rig(true);
    for _ in 0..120 {
        rig.frame(vec![]);
    }
    assert!(rig.next >= Duration::from_millis(100), "{:?}", rig.next);
    rig.key(egui::Key::F11, egui::Modifiers::NONE);
    rig.frame(vec![]);
    assert_eq!(rig.next, Duration::ZERO, "the record turns smoothly");
}

#[test]
#[ignore = "timing run: cargo test --release -p aria-app --test perf -- --ignored --nocapture"]
fn frames_with_a_large_library() {
    let mut rig = rig(true);
    rig.steady(30);
    let mut slow = Vec::new();
    let full_screen = ("Full screen", egui::Key::F11);
    for (name, key) in PAGES.into_iter().chain([full_screen]) {
        let modifiers = if key == egui::Key::F11 {
            egui::Modifiers::NONE
        } else {
            egui::Modifiers::COMMAND
        };
        let first = rig.key(key, modifiers) + rig.frame(vec![]);
        let (median, worst) = rig.steady(200);
        println!("{name:12} opens {first:>10.1?}  frame {median:>9.1?}  slowest {worst:>9.1?}");
        if median > FRAME / 2 {
            slow.push(name);
        }
    }
    assert_eq!(rig.next, Duration::ZERO, "the record is open and turning");
    if !cfg!(debug_assertions) {
        assert!(slow.is_empty(), "over half a 60 Hz frame: {slow:?}");
    }
}
