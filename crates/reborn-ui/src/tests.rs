//! Product-surface, navigation, focus and wheel-context tests for Product UI v2.
use super::*;
use reborn_core::{
    platform::{
        BatteryState, ChargingState, DiagnosticSection, Fact, LowBattery, PlatformSnapshot, SdCard,
        StorageState, UpdatePhase, UpdateProblem, UpdateState, UsbTransfer, VolumeSpace,
        VolumeState, WifiProblem,
    },
    AppModel, DateField, Effect, PlaybackState, Source,
};
use reborn_graphics::{Quad, Tex};
use std::path::PathBuf;

fn library() -> Vec<Track> {
    (0..9)
        .map(|i| Track {
            id: i,
            source_id: "internal".into(),
            title: format!("Song {i}"),
            artist: "Élodie · Μουσική · Музыка · 音楽".into(),
            album: format!("Album {}", i / 3),
            album_artist: "Élodie · Μουσική · Музыка · 音楽".into(),
            path: format!("/data/music/album{}/song{i}.flac", i / 3).into(),
            filename: format!("song{i}.flac"),
            duration_ms: 200_000,
            codec: "flac".into(),
            sample_rate: 44_100,
            online: true,
            ..Default::default()
        })
        .collect()
}

fn snapshot() -> PlatformSnapshot {
    let space = VolumeSpace {
        state: VolumeState::Ready,
        free_bytes: Some(3_200_000_000),
        total_bytes: Some(6_400_000_000),
    };
    PlatformSnapshot {
        observed: true,
        storage: StorageState {
            internal: space,
            sd: SdCard::Absent,
        },
        usb: UsbTransfer::Disconnected,
        update: UpdateState {
            phase: UpdatePhase::UpToDate,
            can_check: true,
            ..Default::default()
        },
        enabled: vec!["ota".into()],
        diagnostics: vec![DiagnosticSection {
            id: "usb",
            title: "USB",
            facts: vec![Fact::new("Address", "10.42.0.1:22")],
        }],
        ..Default::default()
    }
}

fn app(screen: Screen) -> AppModel {
    let mut m = AppModel {
        screen,
        ..Default::default()
    };
    m.library.tracks = library();
    m.replace_queue(library(), 0).unwrap();
    m.sources = vec![Source {
        id: "internal".into(),
        kind: reborn_core::MediaSource::Internal,
        root: "/data/music".into(),
        online: true,
        mount: "internal".into(),
        mount_id: None,
    }];
    m.platform.snapshot = snapshot();
    m.platform.battery = BatteryState {
        percent: Some(72),
        estimated: true,
        charging: ChargingState::Charging,
        cable: true,
        level: LowBattery::Normal,
    };
    m.platform.brightness_available = true;
    m
}

fn radios() -> Ui {
    Ui {
        wifi: radio_wifi(),
        bluetooth: radio_bluetooth(),
        ..Default::default()
    }
}

fn radio_wifi() -> WifiView {
    WifiView {
        available: true,
        powered: true,
        status: WifiStatus::Connected("Home".into()),
        networks: vec![
            NetworkView {
                ssid: "Home".into(),
                bars: 3,
                security: reborn_core::platform::NetworkSecurity::Password,
                saved_id: Some(7),
                visible: true,
            },
            NetworkView {
                ssid: "Café".into(),
                bars: 2,
                security: reborn_core::platform::NetworkSecurity::Password,
                saved_id: None,
                visible: true,
            },
        ],
        ..Default::default()
    }
}

fn radio_bluetooth() -> BluetoothView {
    BluetoothView {
        available: true,
        powered: true,
        devices: vec![BluetoothDeviceView {
            path: "/bt/a".into(),
            address: "AA".into(),
            name: "AirPods Pro".into(),
            paired: true,
            bonded: true,
            connected: true,
            audio_ready: true,
            codec: Some("SBC".into()),
            connecting: false,
            auto_connect: true,
        }],
        ..Default::default()
    }
}

/// Bluetooth > Sound Quality (Settings v2: the codec rows left the service menu).
fn sound_quality() -> AppModel {
    let mut m = app(Screen::Bluetooth);
    m.navigation.filter = pages::BT_CODECS.into();
    m
}

fn select_key(ui: &mut Ui, m: &mut AppModel, key: &str) -> Effect {
    let tracks = std::mem::take(&mut m.library.tracks);
    let rows = ui.rows(m, &tracks);
    m.library.tracks = tracks;
    m.navigation.focus = rows
        .iter()
        .position(|r| r.key == key)
        .unwrap_or_else(|| panic!("{key} not on {:?}: {rows:?}", m.screen));
    ui.model_action(m, Action::Select)
}

/// Settings > System > Software Update.
fn software_update() -> AppModel {
    let mut m = app(Screen::Update);
    m.navigation.filter = pages::SOFTWARE_UPDATE.into();
    m
}

/// The characters a frame draws, recovered from the glyph cells it samples.
pub(crate) fn drawn_text(quads: &[reborn_graphics::Quad]) -> String {
    use reborn_graphics::Tex;
    let faces = [
        text::Face::R11,
        text::Face::R13,
        text::Face::R15,
        text::Face::R17,
        text::Face::L23,
        text::Face::L44,
        text::Face::S10,
        text::Face::S13,
        text::Face::S15,
        text::Face::S17,
        text::Face::S20,
        text::Face::S25,
        text::Face::S28,
        text::Face::S36,
    ];
    let mut cells = std::collections::HashMap::new();
    for face in faces {
        let set = face.set();
        for (ch, x, y, _) in set.glyphs {
            cells.insert((set.page, *x, *y), char::from_u32(*ch).unwrap());
        }
    }
    for (ch, x, y, _) in fontdata::FALLBACK {
        cells.insert((2, *x, *y), char::from_u32(*ch).unwrap());
    }
    quads
        .iter()
        .filter_map(|q| match q.tex {
            Tex::Font(page) => cells.get(&(page, q.src[0], q.src[1])).copied(),
            _ => None,
        })
        .collect()
}

/// Every word a normal user could read on a screen, modal included.
fn visible_text(ui: &Ui, m: &AppModel) -> String {
    let tracks = &m.library.tracks;
    let mut text = String::new();
    let page = pages::page(ui, m, tracks);
    if let Some(h) = &page.hero {
        text += &format!("{} {} ", h.title, h.body);
    }
    for (label, value) in &page.facts {
        text += &format!("{label} {value} ");
    }
    if let Some(s) = &page.status {
        text += s;
    }
    for row in ui.rows(m, tracks) {
        text += &format!(" {} {} ", row.label, row.secondary);
    }
    if m.navigation.modal.is_some() {
        let (title, body) = ui.modal_copy(m);
        text += &format!(" {title} {body} ");
        for row in ui.modal_rows_public(m, tracks) {
            text += &format!(" {} {} ", row.label, row.secondary);
        }
    }
    text
}

const NORMAL_SCREENS: [Screen; 34] = [
    Screen::Home,
    Screen::Music,
    Screen::Albums,
    Screen::Artists,
    Screen::Tracks,
    Screen::Folders,
    Screen::NowPlaying,
    Screen::Queue,
    Screen::TrackInfo,
    Screen::Settings,
    Screen::Wifi,
    Screen::Bluetooth,
    Screen::PcTransfer,
    Screen::SettingsAudio,
    Screen::Equalizer,
    Screen::SettingsPlayback,
    Screen::Crossfade,
    Screen::ScreenTimeout,
    Screen::Output,
    Screen::HeadphoneLevel,
    Screen::DacFilter,
    Screen::ErrorReports,
    Screen::SettingsLibrary,
    Screen::SettingsDisplay,
    Screen::DateTime,
    Screen::SettingsSystem,
    Screen::Battery,
    Screen::Sleep,
    Screen::Storage,
    Screen::Update,
    Screen::About,
    Screen::Radio,
    Screen::RadioStations,
    Screen::RadioCategories,
];

const ENGINEERING: [&str; 30] = [
    "Unavailable",
    "Not available",
    "Not implemented",
    "Coming soon",
    "BlueZ",
    "BlueALSA",
    "PCM",
    "ALSA",
    "kernel",
    "Kernel",
    "mmcblk",
    "UUID",
    "SFTP",
    "SSH",
    "10.42",
    "DMA",
    "cpufreq",
    "CIRQ",
    "SPM",
    "D-Bus",
    "supplicant",
    "manifest",
    "Ed25519",
    "signing",
    "schema",
    "y2-platform",
    "Platform",
    "qualif",
    "readiness",
    "DHCP",
];

#[test]
fn music_holds_the_library_lists_and_back_returns_through_it() {
    let mut ui = radios();
    let mut m = app(Screen::Home);
    let tracks = m.library.tracks.clone();
    m.navigation.focus = 1;
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Music);
    let rows = ui.rows(&m, &tracks);
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "artists",
            "albums",
            "tracks",
            "genres",
            "folders",
            "list:recent:added",
            "list:recent:played",
            "list:most:played"
        ]
    );
    assert!(rows[0].secondary.ends_with("artists") || rows[0].secondary.ends_with("artist"));
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Artists);
    ui.action(&mut m, &tracks, Action::Back);
    assert_eq!(m.screen, Screen::Music);
    ui.action(&mut m, &tracks, Action::Back);
    assert_eq!(m.screen, Screen::Home);
    assert_eq!(m.navigation.focus, 1);
}

#[test]
fn pinned_music_lists_stand_after_music_on_home() {
    let ui = radios();
    let mut m = app(Screen::Home);
    m.settings.pin_home("genres", true);
    m.settings.pin_home("albums", true);
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        labels,
        [
            "Now Playing",
            "Music",
            "Albums",
            "Genres",
            "Playlists",
            "Radio",
            "Search",
            "Settings"
        ]
    );
    // Every state of Home draws with one focus target, eleven rows included.
    for key in ["artists", "tracks", "folders"] {
        m.settings.pin_home(key, true);
    }
    m.navigation.focus = 10;
    let quads = ui.draw(&m, &m.library.tracks, false);
    assert_eq!(crate::focus_target_count(&quads), 1);
}

#[test]
fn home_menu_switches_pin_and_unpin_from_library() {
    let mut ui = radios();
    let mut m = app(Screen::SettingsLibrary);
    let tracks = m.library.tracks.clone();
    let rows = ui.rows(&m, &tracks);
    m.navigation.focus = rows.iter().position(|r| r.key == "home_menu").unwrap();
    assert_eq!(rows[m.navigation.focus].secondary, "Standard");
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::HomeMenu);
    // Every place Home can show, in Home's order (#52, #55): Music,
    // Audiobooks (Beta 8.19), Videos, the Music lists, Playlists, Radio, Search.
    let rows = ui.rows(&m, &tracks);
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "home_show:music",
            "home_audiobooks",
            "home_show:videos",
            "home_pin:artists",
            "home_pin:albums",
            "home_pin:tracks",
            "home_pin:genres",
            "home_pin:folders",
            "home_show:playlists",
            "home_show:radio",
            "home_show:search"
        ]
    );
    assert_eq!(rows[1].kind, crate::RowKind::Toggle(true));
    assert_eq!(rows[2].kind, crate::RowKind::Toggle(true), "Videos");
    assert_eq!(rows[3].kind, crate::RowKind::Toggle(false));
    assert_eq!(rows[9].kind, crate::RowKind::Toggle(true));
    m.navigation.focus = 3;
    assert_eq!(
        ui.action(&mut m, &tracks, Action::Select),
        Effect::SetHomePin("artists".into(), true)
    );
    m.settings.pin_home("artists", true);
    assert_eq!(ui.rows(&m, &tracks)[3].kind, crate::RowKind::Toggle(true));
    assert_eq!(
        ui.action(&mut m, &tracks, Action::Select),
        Effect::SetHomePin("artists".into(), false)
    );
    m.navigation.focus = 9;
    assert_eq!(
        ui.action(&mut m, &tracks, Action::Select),
        Effect::SetHomeShown("radio".into(), false)
    );
    m.settings.show_on_home("radio", false);
    assert_eq!(ui.rows(&m, &tracks)[9].kind, crate::RowKind::Toggle(false));
    assert_eq!(
        ui.action(&mut m, &tracks, Action::Select),
        Effect::SetHomeShown("radio".into(), true)
    );
}

#[test]
fn home_places_can_be_hidden_but_now_playing_and_settings_stay() {
    let ui = radios();
    let mut m = app(Screen::Home);
    let tracks = m.library.tracks.clone();
    let keys =
        |m: &AppModel| -> Vec<String> { ui.rows(m, &tracks).into_iter().map(|r| r.key).collect() };
    let summary = |m: &mut AppModel| {
        let screen = std::mem::replace(&mut m.screen, Screen::SettingsLibrary);
        let rows = ui.rows(m, &tracks);
        m.screen = screen;
        rows.into_iter()
            .find(|r| r.key == "home_menu")
            .unwrap()
            .secondary
    };
    assert_eq!(summary(&mut m), "Standard");
    for key in [
        "music",
        "playlists",
        "radio",
        "search",
        "now_playing",
        "settings",
    ] {
        m.settings.show_on_home(key, false);
    }
    assert_eq!(keys(&m), ["now_playing", "settings"]);
    assert_eq!(summary(&mut m), "4 hidden");
    // Pinned lists still stand on Home without Music.
    m.settings.pin_home("albums", true);
    assert_eq!(keys(&m), ["now_playing", "albums", "settings"]);
    assert_eq!(summary(&mut m), "1 added, 4 hidden");
    let quads = ui.draw(&m, &tracks, false);
    assert_eq!(crate::focus_target_count(&quads), 1);
    // Playlists and Search taken off Home are kept at hand in Music.
    m.settings.show_on_home("music", true);
    m.settings.show_on_home("radio", true);
    m.settings.pin_home("albums", false);
    assert_eq!(keys(&m), ["now_playing", "music", "radio", "settings"]);
    assert_eq!(summary(&mut m), "Playlists, Search hidden");
    m.screen = Screen::Music;
    assert_eq!(
        keys(&m),
        [
            "artists",
            "albums",
            "tracks",
            "genres",
            "folders",
            "list:recent:added",
            "list:recent:played",
            "list:most:played",
            "playlists",
            "search"
        ]
    );
    // Reset Settings shows everything again (defaults have nothing hidden).
    m.settings = reborn_core::Settings::default();
    m.screen = Screen::Home;
    assert_eq!(
        keys(&m),
        [
            "now_playing",
            "music",
            "playlists",
            "radio",
            "search",
            "settings"
        ]
    );
}

#[test]
fn back_to_home_after_a_home_menu_change_keeps_the_place_focused() {
    let mut ui = radios();
    let mut m = app(Screen::Home);
    let tracks = m.library.tracks.clone();
    let home = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &tracks).into_iter().map(|r| r.key).collect()
    };
    select_key(&mut ui, &mut m, "settings");
    select_key(&mut ui, &mut m, "library");
    select_key(&mut ui, &mut m, "home_menu");
    // Hide Radio, pin Albums and Songs: Settings moves from 5 to 6.
    for (key, effect) in [
        (
            "home_show:radio",
            Effect::SetHomeShown("radio".into(), false),
        ),
        ("home_pin:albums", Effect::SetHomePin("albums".into(), true)),
        ("home_pin:tracks", Effect::SetHomePin("tracks".into(), true)),
    ] {
        assert_eq!(select_key(&mut ui, &mut m, key), effect);
        match effect {
            Effect::SetHomeShown(k, on) => m.settings.show_on_home(&k, on),
            Effect::SetHomePin(k, on) => m.settings.pin_home(&k, on),
            _ => unreachable!(),
        }
    }
    for _ in 0..3 {
        ui.action(&mut m, &tracks, Action::Back);
    }
    assert_eq!(m.screen, Screen::Home);
    assert_eq!(home(&ui, &m)[m.navigation.focus], "settings");
    assert_eq!(home(&ui, &m).len(), 7);
}

/// The library plus "Momo", three 60-s parts in a Hörbücher folder.
fn with_book(m: &mut AppModel) {
    for n in 1..=3u32 {
        let mut t = m.library.tracks[0].clone();
        t.id = 100 + n as i64;
        t.title = format!("Teil {n}");
        t.album = "Momo".into();
        t.artist = "Michael Ende".into();
        t.album_artist = "Michael Ende".into();
        t.track = n;
        t.duration_ms = 60_000;
        t.filename = format!("0{n}.mp3");
        t.size = 1000 + n as u64;
        t.path = format!("/data/music/Hörbücher/Momo/0{n}.mp3").into();
        t.book = reborn_core::books::is_book(&t);
        m.library.tracks.push(t);
    }
}

#[test]
fn audiobooks_stand_on_home_once_there_is_a_book_and_can_be_switched_off() {
    let mut ui = radios();
    let mut m = app(Screen::Home);
    let keys = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &m.library.tracks)
            .into_iter()
            .map(|r| r.key)
            .collect()
    };
    assert!(
        !keys(&ui, &m).contains(&"audiobooks".to_string()),
        "no book, no entry"
    );
    with_book(&mut m);
    ui.invalidate_catalog();
    assert_eq!(keys(&ui, &m)[..3], ["now_playing", "music", "audiobooks"]);
    m.screen = Screen::HomeMenu;
    assert_eq!(
        select_key(&mut ui, &mut m, "home_audiobooks"),
        Effect::SetAudiobooksOnHome(false)
    );
    m.settings.audiobooks_on_home = false;
    m.screen = Screen::Home;
    assert!(!keys(&ui, &m).contains(&"audiobooks".to_string()));
}

#[test]
fn the_home_menu_says_when_an_empty_shelf_keeps_a_place_off_home() {
    let ui = radios();
    let mut m = app(Screen::HomeMenu);
    let note = |m: &AppModel, key: &str| -> String {
        ui.rows(m, &m.library.tracks)
            .into_iter()
            .find(|r| r.key == key)
            .map(|r| r.secondary)
            .unwrap()
    };
    // Y2Reborn #195: switched on, yet absent from Home with no book and no film.
    assert_eq!(note(&m, "home_audiobooks"), "No books yet");
    assert_eq!(note(&m, "home_show:videos"), "No videos yet");
    with_book(&mut m);
    assert_eq!(note(&m, "home_audiobooks"), "", "a book: Home shows it");
    assert_eq!(note(&m, "home_show:videos"), "No videos yet");
}

#[test]
fn home_looks_for_books_and_films_once_per_library_and_when_a_card_goes() {
    // Home is drawn about 29 times a second while a song plays. Whether Audiobooks and Videos
    // stand on it read the whole library on every one of those frames.
    let ui = radios();
    let mut m = app(Screen::Home);
    with_book(&mut m);
    m.library.tracks[0].codec = "h264/aac".into();
    let mut tracks = m.library.tracks.clone();
    let shelves = |tracks: &[Track]| -> [bool; 2] {
        let rows = ui.rows(&m, tracks);
        ["audiobooks", "videos"].map(|key| rows.iter().any(|r| r.key == key))
    };
    assert_eq!(shelves(&tracks), [true, true]);
    // The library changed where it lies (the app never does that: it publishes a new one).
    // The next frame still shows what was found, so it did not read the library again.
    for t in &mut tracks {
        t.online = false;
    }
    assert_eq!(shelves(&tracks), [true, true], "read once per library");
    // A card taken out: the app publishes the library again and says so
    // (`invalidate_catalog`). The very next frame leaves out what the card held.
    ui.invalidate_catalog();
    assert_eq!(shelves(&tracks), [false, false]);
    // The card back: a new library, looked at again without being told.
    let back = m.library.tracks.clone();
    assert_eq!(shelves(&back), [true, true]);
}

#[test]
fn the_book_list_and_page_follow_progress_and_start_books() {
    use reborn_core::books::{books, Shelf};
    let mut ui = radios();
    let mut m = app(Screen::Audiobooks);
    with_book(&mut m);
    let tracks = m.library.tracks.clone();
    let row = |ui: &Ui, m: &AppModel| ui.rows(m, &tracks)[0].clone();
    let fresh = row(&ui, &m);
    assert_eq!(fresh.label, "Momo");
    assert_eq!(fresh.secondary, "Michael Ende · 3 min");
    assert!(fresh.art.is_none(), "no cover in the fixture");
    // Opening the book asks for its chapter marks.
    let key = fresh.key.strip_prefix("book:").unwrap().to_owned();
    assert_eq!(
        select_key(&mut ui, &mut m, &fresh.key),
        Effect::LoadChapters(key.clone())
    );
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Book, key.as_str())
    );
    let page: Vec<String> = ui.rows(&m, &tracks).into_iter().map(|r| r.label).collect();
    assert_eq!(
        page,
        ["Play", "Teil 1", "Teil 2", "Teil 3"],
        "a new book: Play only"
    );
    // Halfway through part two.
    let book = books(&tracks).remove(0);
    let mut shelf = Shelf::default();
    shelf.record(&book, &tracks, 1, 30_000, 1.0, 1);
    m.library.shelf = shelf;
    let page: Vec<String> = ui.rows(&m, &tracks).into_iter().map(|r| r.label).collect();
    assert_eq!(page[..2], ["Continue", "Start Over"]);
    assert_eq!(
        select_key(&mut ui, &mut m, "chapter:2"),
        Effect::PlayBook(key.clone(), reborn_core::BookStart::Chapter(2))
    );
    assert_eq!(m.screen, Screen::NowPlaying);
    m.screen = Screen::Audiobooks;
    assert_eq!(row(&ui, &m).secondary, "Chapter 2 of 3 · 50 %");
    // The hold menu.
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::ContextMenu);
    let menu: Vec<String> = ui
        .modal_rows_public(&m, &tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        menu,
        [
            "Continue",
            "Start Over",
            "Mark as Finished",
            "Forget Progress"
        ]
    );
    m.navigation.modal_focus = 2;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetBookFinished(key.clone(), true)
    );
    m.library.shelf.set_finished(&book, &tracks, true, 2);
    assert_eq!(row(&ui, &m).secondary, "Finished");
    // Search finds it by author.
    m.screen = Screen::Search;
    m.navigation.filter = "ende".into();
    ui.invalidate_catalog();
    let found = ui.rows(&m, &tracks);
    assert!(
        found
            .iter()
            .any(|r| r.key == format!("book:{key}") && r.secondary == "Michael Ende"),
        "{found:?}"
    );
}

/// Y2Reborn #27: the Audiobooks rows are kept between frames; the playing book's place still
/// moves with the sound, and a long list scrolls fast like the library's.
#[test]
fn the_book_list_is_kept_and_the_playing_book_follows_the_sound() {
    use reborn_core::books::{books, Listening};
    let mut ui = radios();
    let mut m = app(Screen::Audiobooks);
    with_book(&mut m);
    let tracks = m.library.tracks.clone();
    let book = books(&tracks).remove(0);
    let first = ui.rows(&m, &tracks);
    assert_eq!(ui.rows(&m, &tracks), first, "the same rows again");
    assert_eq!(ui.row_count(&m, &tracks), 1);
    // Playing part two: the row follows the position without a new library or progress.
    m.replace_queue(book.parts.iter().map(|&i| tracks[i].clone()).collect(), 1)
        .unwrap();
    m.book = Some(Listening::new(&book, &tracks, 1.0));
    m.position_ms = 15_000;
    let quarter = ui.rows(&m, &tracks)[0].secondary.clone();
    m.position_ms = 45_000;
    let three_quarters = ui.rows(&m, &tracks)[0].secondary.clone();
    assert_eq!(quarter, "Chapter 2 of 3 · 41 %");
    assert_eq!(three_quarters, "Chapter 2 of 3 · 58 %");
    // A fast turn moves several books at once.
    m.book = None;
    for n in 0..40u32 {
        let mut t = tracks[tracks.len() - 1].clone();
        t.id = 1000 + i64::from(n);
        t.album = format!("Book {n:02}");
        t.path = format!("/data/music/Hörbücher/Book {n:02}/01.mp3").into();
        m.library.tracks.push(t);
    }
    let tracks = m.library.tracks.clone();
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::WheelClockwise(8));
    assert!(
        m.navigation.focus > 1,
        "accelerated: {}",
        m.navigation.focus
    );
    assert_eq!(ui.row_count(&m, &tracks), 41);
}

/// A book's page works out where the listener is once a frame and makes rows only for the
/// chapters in view; it shows a new, a playing and a finished book as before.
#[test]
fn a_books_page_shows_where_the_listener_is() {
    use reborn_core::books::{books, Listening};
    let ui = radios();
    let mut m = app(Screen::Book);
    with_book(&mut m);
    let tracks = m.library.tracks.clone();
    let book = books(&tracks).remove(0);
    m.navigation.filter = book.key.clone();
    let shows = |m: &AppModel, expected: &[&str], absent: &str| {
        let text = drawn_text(&ui.draw(m, &tracks, false));
        for line in expected {
            assert!(text.contains(line), "{line}: {text}");
        }
        assert!(!text.contains(absent), "{absent}: {text}");
    };
    shows(
        &m,
        &["Play", "3 min · 3 chapters", "Teil 1", "Teil 3"],
        "Start Over",
    );
    // Halfway through part two, playing.
    let parts: Vec<Track> = book.parts.iter().map(|&i| tracks[i].clone()).collect();
    m.replace_queue(parts, 1).unwrap();
    m.book = Some(Listening::new(&book, &tracks, 1.0));
    m.position_ms = 30_000;
    shows(
        &m,
        &[
            "Continue",
            "Start Over",
            "Chapter 2 of 3 · 50 % · 1 min left",
            "Teil 2",
        ],
        "Play",
    );
    // The playing book's chapters are read where they are, not copied for each look.
    let listening = crate::views_books::listening(&m, &tracks, &book);
    assert!(matches!(listening, std::borrow::Cow::Borrowed(_)));
    // Finished, and no longer playing.
    m.book = None;
    m.library.shelf.set_finished(&book, &tracks, true, 2);
    shows(&m, &["Play", "Start Over", "Finished"], "Continue");
}

#[test]
fn now_playing_names_the_songs_place_in_the_queue() {
    // Y2Reborn #188: Reborn's own Now Playing shows "3 of 12" as skins do.
    let ui = radios();
    let mut m = app(Screen::NowPlaying);
    let tracks = m.library.tracks.clone();
    let songs: Vec<Track> = tracks
        .iter()
        .filter(|t| t.is_music())
        .take(3)
        .cloned()
        .collect();
    m.replace_queue(songs, 1).unwrap();
    assert_eq!(
        crate::views_playing::queue_place(&m).as_deref(),
        Some("2 of 3")
    );
    assert!(drawn_text(&ui.draw(&m, &tracks, false)).contains("2 of 3"));
    // One song alone has no place to name.
    let one: Vec<Track> = tracks
        .iter()
        .filter(|t| t.is_music())
        .take(1)
        .cloned()
        .collect();
    m.replace_queue(one, 0).unwrap();
    assert_eq!(crate::views_playing::queue_place(&m), None);
}

#[test]
fn chapter_buttons_step_chapters_in_a_book_and_songs_elsewhere() {
    use reborn_core::books::{books, Listening};
    use reborn_core::buttons::Command;
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    let tracks = m.library.tracks.clone();
    // A song: the next or previous song.
    assert_eq!(
        ui.run_command(&mut m, &tracks, Command::NextChapter),
        Effect::NextTrack
    );
    assert_eq!(
        ui.run_command(&mut m, &tracks, Command::PreviousChapter),
        Effect::PreviousTrack
    );
    // Y2Reborn #177: a book, 30 s into its second part: one chapter each way.
    with_book(&mut m);
    let tracks = m.library.tracks.clone();
    let book = books(&tracks).remove(0);
    let parts: Vec<Track> = book.parts.iter().map(|&i| tracks[i].clone()).collect();
    m.replace_queue(parts, 1).unwrap();
    m.book = Some(Listening::new(&book, &tracks, 1.0));
    m.position_ms = 30_000;
    let chapter = |n| Effect::PlayBook(book.key.clone(), reborn_core::BookStart::Chapter(n));
    assert_eq!(
        ui.run_command(&mut m, &tracks, Command::NextChapter),
        chapter(2)
    );
    assert_eq!(
        ui.run_command(&mut m, &tracks, Command::PreviousChapter),
        chapter(1)
    );
    assert!(Command::OFFERED.contains(&Command::NextChapter));
    assert!(
        Command::NextChapter.in_the_dark(),
        "an audiobook in the pocket"
    );
}

#[test]
fn now_playing_shows_the_chapter_the_book_and_what_is_left() {
    use reborn_core::books::{books, Listening};
    let ui = radios();
    let mut m = app(Screen::NowPlaying);
    with_book(&mut m);
    let tracks = m.library.tracks.clone();
    let book = books(&tracks).remove(0);
    let parts: Vec<Track> = book.parts.iter().map(|&i| tracks[i].clone()).collect();
    m.replace_queue(parts, 1).unwrap();
    m.book = Some(Listening::new(&book, &tracks, 1.0));
    m.position_ms = 30_000;
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    for expected in [
        "Teil 2",
        "Momo",
        "Michael Ende",
        "50 % · 1 min left",
        "0:30",
        "-0:30",
    ] {
        assert!(text.contains(expected), "{expected}: {text}");
    }
    // Its hold menu offers the chapters, not shuffle or repeat.
    let mut ui = ui;
    ui.model_action(&mut m, Action::ContextMenu);
    let menu: Vec<String> = ui
        .modal_rows_public(&m, &tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        menu,
        [
            "Chapters",
            "Previous Chapter",
            "Next Chapter",
            "Speed",
            "Sleep Timer",
            "Up Next"
        ]
    );
    // Previous/Next Chapter (Y2Linux #103): 30 s in, Previous restarts this part's chapter and
    // Next goes to the following one, at any distance.
    let chapter = |n| Effect::PlayBook(book.key.clone(), reborn_core::BookStart::Chapter(n));
    m.navigation.modal_focus = 1;
    assert_eq!(ui.model_action(&mut m, Action::Select), chapter(1));
    m.navigation.modal_focus = 2;
    assert_eq!(ui.model_action(&mut m, Action::Select), chapter(2));
    m.navigation.modal_focus = 3;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::BookSpeed));
    assert_eq!(ui.speed_draft, Some(100));
    // Wheel adjusts in 0.05× steps without restarting playback until Select.
    for _ in 0..13 {
        assert_eq!(
            ui.model_action(&mut m, Action::WheelClockwise(1)),
            Effect::None
        );
    }
    assert_eq!(ui.speed_draft, Some(165));
    let slider_text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(slider_text.contains("Playback Speed"), "{slider_text}");
    assert!(slider_text.contains("1.65×"), "{slider_text}");
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetBookSpeed(165)
    );
    assert_eq!(m.navigation.modal, None);
    assert_eq!(ui.speed_draft, None);
    m.book.as_mut().unwrap().speed = 1.65;
    ui.model_action(&mut m, Action::ContextMenu);
    let rows = ui.modal_rows_public(&m, &tracks);
    assert_eq!(rows[3].secondary, "1.65×");
    // Clamps to 0.5×..=2× and Back cancels without emitting SetBookSpeed.
    m.navigation.modal_focus = 3;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::BookSpeed));
    for _ in 0..20 {
        assert_eq!(
            ui.model_action(&mut m, Action::WheelClockwise(1)),
            Effect::None
        );
    }
    assert_eq!(ui.speed_draft, Some(200));
    for _ in 0..40 {
        assert_eq!(
            ui.model_action(&mut m, Action::WheelCounterClockwise(1)),
            Effect::None
        );
    }
    assert_eq!(ui.speed_draft, Some(50));
    assert_eq!(ui.model_action(&mut m, Action::Back), Effect::None);
    assert_eq!(m.navigation.modal, None);
    assert_eq!(ui.speed_draft, None);
}

#[test]
fn the_sleep_timer_is_picked_with_the_wheel_and_shows_on_now_playing() {
    use reborn_core::SleepChoice;
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    let tracks = m.library.tracks.clone();
    ui.model_action(&mut m, Action::ContextMenu);
    let rows = ui.modal_rows_public(&m, &tracks);
    let at = rows.iter().position(|r| r.key == "sleep_timer").unwrap();
    assert_eq!(rows[at].secondary, "Off");
    // #29: Select opens the lengths, on 30 min while the timer is off.
    m.navigation.modal_focus = at;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::SleepTimer));
    let picker: Vec<String> = ui
        .modal_rows_public(&m, &tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        picker,
        [
            "Off",
            "End of Song",
            "End of Queue",
            "5 min",
            "10 min",
            "15 min",
            "20 min",
            "30 min",
            "45 min",
            "1 h",
            "1 h 15 min",
            "1 h 30 min",
            "2 h",
            "2 h 30 min",
            "3 h"
        ]
    );
    assert_eq!(picker[m.navigation.modal_focus], "30 min");
    // Y2Reborn #175: End of Queue is a choice of its own.
    let focus = m.navigation.modal_focus;
    m.navigation.modal_focus = 2;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetSleepTimer(SleepChoice::EndOfQueue)
    );
    ui.model_action(&mut m, Action::ContextMenu);
    m.navigation.modal_focus = at;
    ui.model_action(&mut m, Action::Select);
    m.navigation.modal_focus = focus;
    // The wheel stops at the ends; Select starts the length chosen.
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetSleepTimer(SleepChoice::Minutes(45))
    );
    assert_eq!(m.navigation.modal, None);
    // Running: the picker opens on it and says how long it has left.
    m.sleep_timer = Some(reborn_core::SleepTimer {
        choice: SleepChoice::Minutes(45),
        until: Some(Instant::now() + Duration::from_secs(14 * 60 + 30)),
        item: m.sleep_item(),
    });
    ui.model_action(&mut m, Action::ContextMenu);
    assert_eq!(ui.modal_rows_public(&m, &tracks)[at].secondary, "15 min");
    m.navigation.modal_focus = at;
    ui.model_action(&mut m, Action::Select);
    let rows = ui.modal_rows_public(&m, &tracks);
    assert_eq!(rows[m.navigation.modal_focus].label, "45 min");
    assert_eq!(rows[m.navigation.modal_focus].secondary, "15 min left");
    // Back leaves it running.
    assert_eq!(ui.model_action(&mut m, Action::Back), Effect::None);
    assert_eq!(m.navigation.modal, None);
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(text.contains("Sleeps in 15 min"), "{text}");
    m.sleep_timer = Some(reborn_core::SleepTimer {
        choice: SleepChoice::EndOfItem,
        until: None,
        item: m.sleep_item(),
    });
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(text.contains("Sleeps after song"), "{text}");
    assert_eq!(
        crate::sleep_choice_label(SleepChoice::Minutes(150), false),
        "2 h 30 min"
    );
    assert_eq!(
        crate::sleep_choice_label(SleepChoice::EndOfItem, true),
        "End of Chapter"
    );
    // Long times read in hours on Now Playing too, not "120 min".
    m.sleep_timer = Some(reborn_core::SleepTimer {
        choice: SleepChoice::Minutes(120),
        until: Some(Instant::now() + Duration::from_secs(119 * 60 + 30)),
        item: m.sleep_item(),
    });
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(text.contains("Sleeps in 2 h"), "{text}");
    assert_eq!(crate::minutes_label(119), "1 h 59 min");
}

#[test]
fn times_from_an_hour_on_show_hours() {
    assert_eq!(components::time(61_000), "1:01");
    assert_eq!(components::time(3_600_000 + 62_000), "1:01:02");
}

#[test]
fn audiobooks_stay_out_of_the_music_lists_counts_and_search() {
    let ui = radios();
    let mut m = app(Screen::Tracks);
    let mut book = m.library.tracks[0].clone();
    book.id = 100;
    book.title = "Kapitel Eins".into();
    book.album = "Momo".into();
    book.artist = "Michael Ende".into();
    book.album_artist = "Michael Ende".into();
    book.path = "/data/music/Hörbücher/Momo/01.mp3".into();
    book.book = reborn_core::books::is_book(&book);
    assert!(book.book);
    m.library.tracks.push(book);
    ui.invalidate_catalog();
    let tracks = m.library.tracks.clone();
    let text = |ui: &Ui, m: &AppModel| {
        ui.rows(m, &tracks)
            .iter()
            .map(|r| format!("{} {}", r.label, r.secondary))
            .collect::<Vec<_>>()
            .join("\n")
    };
    for screen in [
        Screen::Tracks,
        Screen::Albums,
        Screen::Artists,
        Screen::Folders,
    ] {
        m.screen = screen;
        ui.invalidate_catalog();
        let shown = text(&ui, &m);
        assert!(
            !shown.contains("Momo") && !shown.contains("Kapitel"),
            "{screen:?}: {shown}"
        );
        assert!(
            !shown.contains("Michael Ende") && !shown.contains("Hörbücher"),
            "{screen:?}"
        );
    }
    m.screen = Screen::Music;
    assert!(text(&ui, &m).contains("9 songs"), "{}", text(&ui, &m));
    m.screen = Screen::Search;
    m.navigation.filter = "Momo".into();
    ui.invalidate_catalog();
    assert!(!text(&ui, &m).contains("Kapitel"));
    // Books are not scrobbled.
    assert!(reborn_core::scrobble::play_of(&tracks[9]).is_none());
}

#[test]
fn root_is_a_small_music_player_menu() {
    let ui = radios();
    let m = app(Screen::Home);
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        labels,
        [
            "Now Playing",
            "Music",
            "Playlists",
            "Radio",
            "Search",
            "Settings"
        ]
    );
    // Power, Quick Settings and diagnostics have no place on Home.
    assert!(!ui
        .rows(&m, &m.library.tracks)
        .iter()
        .any(|r| r.key.contains("power")));
}

#[test]
fn normal_screens_never_show_engineering_terms_or_generic_unavailable() {
    let mut cases = vec![];
    for screen in NORMAL_SCREENS.into_iter().chain([Screen::Maintenance]) {
        cases.push((screen, radios(), app(screen)));
    }
    // Problem, absent and off states as well.
    let mut off = radios();
    off.wifi.powered = false;
    off.bluetooth.powered = false;
    cases.push((Screen::Wifi, off.clone_view(), app(Screen::Wifi)));
    cases.push((Screen::Bluetooth, off, app(Screen::Bluetooth)));
    let mut failed = radios();
    failed.wifi.problem = Some(WifiProblem::NoAddress);
    cases.push((Screen::Wifi, failed, app(Screen::Wifi)));
    let mut starting = Ui::default();
    starting.wifi.available = false;
    cases.push((Screen::Wifi, starting, app(Screen::Wifi)));
    let mut stale = software_update();
    stale.platform.snapshot = PlatformSnapshot::default();
    cases.push((Screen::Update, radios(), stale));
    let mut problem = software_update();
    problem.platform.snapshot.update.phase = UpdatePhase::Failed(UpdateProblem::NoUpdateSource);
    cases.push((Screen::Update, radios(), problem));
    let mut confirm = app(Screen::Home);
    confirm.navigation.modal = Some(Modal::Confirm(reborn_core::ConfirmAction::PowerOff));
    cases.push((Screen::Home, radios(), confirm));
    let mut missing_song = app(Screen::TrackInfo);
    missing_song.navigation.filter = "999".into();
    missing_song.queue.clear();
    cases.push((Screen::TrackInfo, radios(), missing_song));
    for (screen, ui, m) in cases {
        let mut text = visible_text(&ui, &m);
        if is_empty_catalog(&ui, &m) {
            text += &super::views_library::empty_catalog_copy(&m);
        }
        for term in ENGINEERING {
            assert!(!text.contains(term), "{screen:?} shows {term:?}: {text}");
        }
    }
}

fn is_empty_catalog(ui: &Ui, m: &AppModel) -> bool {
    matches!(
        m.screen,
        Screen::Albums | Screen::Artists | Screen::Tracks | Screen::Folders | Screen::Queue
    ) && ui.row_count(m, &m.library.tracks) == 0
}

impl Ui {
    fn clone_view(&self) -> Ui {
        Ui {
            wifi: self.wifi.clone(),
            bluetooth: self.bluetooth.clone(),
            ..Default::default()
        }
    }
}

#[test]
fn empty_library_states_name_the_problem_without_generic_unavailable() {
    for setup in [
        |m: &mut AppModel| m.sources.clear(),
        |m: &mut AppModel| m.library.scanning = true,
        |m: &mut AppModel| m.library.error = Some("x".into()),
        |_: &mut AppModel| {},
    ] {
        let mut m = app(Screen::Albums);
        m.library.tracks.clear();
        setup(&mut m);
        let copy = super::views_library::empty_catalog_copy(&m);
        for term in ENGINEERING {
            assert!(!copy.contains(term), "{copy}");
        }
    }
}

#[test]
fn diagnostics_is_the_only_technical_subtree_and_lives_under_system() {
    let mut ui = radios();
    let mut m = app(Screen::Settings);
    // Settings > System > About (9.2.10: the version left About & Updates).
    select_key(&mut ui, &mut m, "update");
    assert_eq!(m.screen, Screen::Update);
    select_key(&mut ui, &mut m, "about");
    assert_eq!(m.screen, Screen::About);
    // Only a deliberate run of taps on the version opens the service menu.
    for _ in 0..6 {
        select_key(&mut ui, &mut m, "version");
        assert_eq!(m.screen, Screen::About);
    }
    select_key(&mut ui, &mut m, "version");
    assert_eq!(m.screen, Screen::SettingsSystem);
    select_key(&mut ui, &mut m, "diagnostics");
    assert_eq!(m.screen, Screen::Diagnostics);
    select_key(&mut ui, &mut m, "diag:usb");
    assert_eq!(m.screen, Screen::DiagnosticSection);
    let text = visible_text(&ui, &m);
    assert!(
        text.contains("10.42.0.1"),
        "technical facts stay available here"
    );
    // Not reachable from root or Settings directly.
    for screen in [Screen::Home, Screen::Settings] {
        let m = app(screen);
        assert!(!ui
            .rows(&m, &m.library.tracks)
            .iter()
            .any(|r| r.key == "diagnostics"));
    }
}

#[test]
fn the_service_menu_opens_software_update_and_shows_the_short_version() {
    let mut ui = radios();
    let mut m = app(Screen::SettingsSystem);
    let rows = ui.rows(&m, &m.library.tracks);
    let label = |label: &str| rows.iter().position(|r| r.label == label).unwrap();
    let about = rows[label("About")].secondary.clone();
    m.navigation.focus = label("Software Update");
    ui.model_action(&mut m, Action::Select);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Update, pages::SOFTWARE_UPDATE)
    );
    assert_eq!(about, pages::short_version(reborn_core::VERSION));
}

#[test]
fn storage_offers_the_computer_page_only_while_a_cable_is_in() {
    let ui = radios();
    let mut m = app(Screen::Storage);
    m.platform.snapshot.observed = true;
    let has = |m: &AppModel| {
        ui.rows(m, &m.library.tracks)
            .iter()
            .any(|r| r.key == "pc_transfer")
    };
    m.platform.snapshot.usb = UsbTransfer::Disconnected;
    assert!(!has(&m));
    m.platform.snapshot.usb = UsbTransfer::Ready;
    assert!(has(&m));
}

#[test]
fn every_normal_route_is_reachable_and_back_restores_parent_focus() {
    let mut ui = radios();
    let mut seen = std::collections::BTreeSet::new();
    let mut frontier = vec![(Screen::Home, String::new())];
    while let Some((screen, filter)) = frontier.pop() {
        if !seen.insert(format!("{screen:?}{filter}")) || seen.len() > 200 {
            continue;
        }
        let mut m = app(screen);
        m.navigation.filter = filter.clone();
        let rows = ui.rows(&m, &m.library.tracks);
        for (i, row) in rows.iter().enumerate() {
            if !row.enabled || route(&row.key).is_none() && !row.key.starts_with("diag:") {
                continue;
            }
            let mut child = app(screen);
            child.navigation.filter = filter.clone();
            child.navigation.focus = i;
            ui.model_action(&mut child, Action::Select);
            assert_ne!(child.screen, screen, "{:?} → {}", screen, row.key);
            frontier.push((child.screen, child.navigation.filter.clone()));
            ui.model_action(&mut child, Action::Back);
            assert_eq!(child.screen, screen, "Back from {}", row.key);
            assert_eq!(
                child.navigation.focus, i,
                "focus restored after {}",
                row.key
            );
        }
    }
    // Everything a listener uses is reachable from Home by rows alone; the
    // service pages, the queue (from Now Playing) and song info (from a
    // sheet) are not part of the walk.
    for screen in [
        Screen::Home,
        Screen::Albums,
        Screen::Artists,
        Screen::Tracks,
        Screen::Folders,
        Screen::NowPlaying,
        Screen::Settings,
        Screen::Wifi,
        Screen::Bluetooth,
        Screen::SettingsAudio,
        Screen::Equalizer,
        Screen::Crossfade,
        Screen::SettingsDisplay,
        Screen::ScreenTimeout,
        Screen::Storage,
        Screen::Update,
    ] {
        assert!(
            seen.iter().any(|s| s.starts_with(&format!("{screen:?}"))),
            "{screen:?} unreachable"
        );
    }
}

#[test]
fn album_back_returns_to_the_same_album_offset_and_focus() {
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    ui.model_action(&mut m, Action::WheelClockwise(1));
    let (focus, scroll) = (m.navigation.focus, m.navigation.scroll);
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Album);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::Albums);
    assert_eq!((m.navigation.focus, m.navigation.scroll), (focus, scroll));
}

#[test]
fn every_interactive_screen_draws_exactly_one_focus() {
    let ui = radios();
    // Storage holds rows only with a cable in or its setup waiting (9.2.10).
    let static_pages = [Screen::TrackInfo, Screen::Storage];
    for screen in NORMAL_SCREENS.into_iter().chain([
        Screen::Maintenance,
        Screen::Diagnostics,
        Screen::DiagnosticSection,
    ]) {
        let mut m = app(screen);
        if screen == Screen::DiagnosticSection {
            m.navigation.filter = "usb".into();
        }
        let tracks = std::mem::take(&mut m.library.tracks);
        ui.normalize(&mut m, &tracks);
        m.library.tracks = tracks;
        let quads = ui.draw(&m, &m.library.tracks, false);
        let expected = usize::from(!static_pages.contains(&screen));
        assert_eq!(focus_target_count(&quads), expected, "{screen:?}");
        for q in &quads {
            assert!(q.x.is_finite() && q.y.is_finite() && q.w >= 0. && q.h >= 0.);
            if let reborn_graphics::Tex::Font(page) = q.tex {
                let [x, y, w, h] = q.src.map(usize::from);
                assert!(x + w <= 1024 && y + h <= fontdata::PAGE_HEIGHTS[usize::from(page)]);
            }
        }
    }
}

#[test]
fn modals_trap_focus_and_show_one_focus_over_the_screen() {
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    // Ends hold here; wrap_around_continues_menus_at_the_other_end covers wrapping.
    m.settings.wrap_around = WrapAround::Off;
    ui.model_action(&mut m, Action::ContextMenu);
    assert_eq!(m.navigation.modal, Some(Modal::ContextMenu));
    for _ in 0..20 {
        ui.model_action(&mut m, Action::WheelClockwise(4));
    }
    let rows = ui.modal_rows_public(&m, &m.library.tracks);
    assert_eq!(m.navigation.modal_focus, rows.len() - 1);
    assert_eq!(m.navigation.focus, 0, "background focus untouched");
    assert_eq!(
        focus_target_count(&ui.draw(&m, &m.library.tracks, false)),
        1
    );
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.navigation.modal, None);
    assert_eq!(m.screen, Screen::Tracks);
}

#[test]
fn power_hold_opens_the_quick_menu_and_holding_on_still_turns_off() {
    // Y2Linux #85: holding Power opens the Quick Menu; release keeps it open.
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    assert_eq!(ui.model_action(&mut m, Action::PowerHold), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::QuickMenu));
    assert_eq!(
        ui.power_hold_progress(),
        None,
        "no ring while the menu is new"
    );
    assert!(drawn_text(&ui.draw(&m, &m.library.tracks, false)).contains("Quick Menu"));
    // Held on past QUICK_MENU_HOLD: the ring over the menu, then off, once.
    ui.power_hold = Some(Instant::now() - POWER_HOLD / 3);
    let quads = ui.draw(&m, &m.library.tracks, false);
    assert!(drawn_text(&quads).contains("Hold to Turn Off"));
    assert_eq!(
        ui.power_hold_complete(),
        None,
        "not before the ring is full"
    );
    ui.power_hold = Some(Instant::now() - POWER_HOLD);
    assert_eq!(ui.power_hold_complete(), Some(Effect::PowerOff));
    assert_eq!(ui.power_hold_complete(), None);
    // Released early: the clock stops, the menu stays.
    ui.model_action(&mut m, Action::PowerHold);
    ui.model_action(&mut m, Action::PowerHoldCancel);
    assert_eq!(ui.power_hold_progress(), None);
    assert_eq!(m.navigation.modal, Some(Modal::QuickMenu));
    // A short press closes it instead of sleeping.
    assert_eq!(ui.model_action(&mut m, Action::PowerShort), Effect::None);
    assert_eq!(m.navigation.modal, None);
    // Over the keyboard no menu: the ring starts at once, as before.
    let mut m = app(Screen::Wifi);
    ui.open_wifi_keyboard("Home".into(), "", false);
    ui.model_action(&mut m, Action::PowerHold);
    assert_eq!(m.navigation.modal, None);
    ui.power_hold = ui.power_hold.map(|ring| ring - Duration::from_millis(10));
    assert!(ui.power_hold_progress().is_some());
}

#[test]
fn the_quick_menu_switches_radios_sets_brightness_and_turns_off() {
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    m.platform.brightness_available = true;
    m.settings.brightness = 60;
    ui.model_action(&mut m, Action::PowerHold);
    let rows = ui.modal_rows(&m, &[]);
    let row = |key: &str| rows.iter().find(|r| r.key == key).unwrap().clone();
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "quick:wifi",
            "quick:bluetooth",
            "quick:brightness",
            "quick:sleep",
            "quick:restart",
            "quick:power_off"
        ]
    );
    assert_eq!(m.navigation.modal_focus, 2, "it opens on Brightness");
    assert_eq!(row("quick:brightness").secondary, "60%");
    assert_eq!(row("quick:wifi").secondary, "Home");
    assert_eq!(row("quick:bluetooth").secondary, "AirPods Pro");
    assert_eq!(row("quick:sleep").secondary, "Off");
    // The switches keep the menu open.
    let select = |ui: &mut Ui, m: &mut AppModel, index: usize| {
        m.navigation.modal_focus = index;
        ui.model_action(m, Action::Select)
    };
    assert_eq!(select(&mut ui, &mut m, 0), Effect::WifiPower);
    assert_eq!(select(&mut ui, &mut m, 1), Effect::BluetoothPower);
    assert_eq!(m.navigation.modal, Some(Modal::QuickMenu));
    // Brightness: Select, turn the wheel, Select again; the menu stays.
    assert_eq!(select(&mut ui, &mut m, 2), Effect::None);
    assert!(ui.modal_copy(&m).1.contains("Turn the wheel"));
    let step = reborn_core::BRIGHTNESS_STEP;
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(1)),
        Effect::SetBrightness(60 + step)
    );
    assert_eq!(
        m.navigation.modal_focus, 2,
        "the wheel set the level, not the focus"
    );
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::QuickMenu));
    assert!(ui.modal_copy(&m).1.is_empty() || ui.modal_copy(&m).1.starts_with("Battery"));
    // The sleep timer opens its picker.
    assert_eq!(select(&mut ui, &mut m, 3), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::SleepTimer));
    // While an update installs, Restart and Power Off wait.
    ui.model_action(&mut m, Action::Back);
    m.platform.busy = Some(PlatformTask::UpdateStage(None));
    ui.model_action(&mut m, Action::PowerHold);
    let rows = ui.modal_rows(&m, &[]);
    assert!(rows
        .iter()
        .filter(|r| r.key.starts_with("quick:p") || r.key == "quick:restart")
        .all(|r| !r.enabled));
    m.platform.busy = None;
    assert_eq!(select(&mut ui, &mut m, 5), Effect::PowerOff);
    assert_eq!(m.navigation.modal, None);
}

#[test]
fn the_quick_menu_sleep_timer_opens_on_the_timer_set() {
    use reborn_core::SleepChoice;
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    let open = |ui: &mut Ui, m: &mut AppModel| {
        ui.model_action(m, Action::PowerHold);
        m.navigation.modal_focus = ui
            .modal_rows(m, &[])
            .iter()
            .position(|r| r.key == "quick:sleep")
            .unwrap();
        ui.model_action(m, Action::Select);
        assert_eq!(m.navigation.modal, Some(Modal::SleepTimer));
    };
    // Off: on 30 min, as from Now Playing's menu.
    open(&mut ui, &mut m);
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetSleepTimer(SleepChoice::Minutes(30))
    );
    // Running: a quick Select keeps it instead of turning it off.
    m.sleep_timer = Some(reborn_core::SleepTimer {
        choice: SleepChoice::Minutes(45),
        until: Some(Instant::now() + Duration::from_secs(20 * 60)),
        item: m.sleep_item(),
    });
    open(&mut ui, &mut m);
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetSleepTimer(SleepChoice::Minutes(45))
    );
}

#[test]
fn settings_switches_toggle_in_place() {
    let mut ui = radios();
    let mut m = app(Screen::Wifi);
    assert_eq!(select_key(&mut ui, &mut m, "wifi_power"), Effect::WifiPower);
    assert_eq!(m.navigation.modal, None);
    let mut m = app(Screen::Bluetooth);
    assert_eq!(
        select_key(&mut ui, &mut m, "bt_power"),
        Effect::BluetoothPower
    );
    // Sound > Playback (9.2.10).
    let mut m = app(Screen::SettingsPlayback);
    assert_eq!(
        select_key(&mut ui, &mut m, "gapless"),
        Effect::SetGapless(false)
    );
    let mut m = app(Screen::SettingsAudio);
    assert_eq!(
        select_key(&mut ui, &mut m, "replay_gain"),
        Effect::SetReplayGain(reborn_core::ReplayGainMode::Track)
    );
    m.platform.brightness_available = false;
    let m = app(Screen::SettingsDisplay);
    assert!(ui
        .rows(&m, &m.library.tracks)
        .iter()
        .any(|r| r.key == "screen_timeout"));
}

#[test]
fn time_zone_opens_at_the_chosen_zone_and_the_status_bar_shows_its_time() {
    let mut ui = radios();
    // 2026-10-12 09:41 UTC.
    ui.clock_fixed = Some(1_791_798_060);
    // System > Date & Time (Settings v2: the time zone is part of the clock).
    let mut m = app(Screen::DateTime);
    let row = |ui: &Ui, m: &AppModel| {
        ui.rows(m, &m.library.tracks)
            .into_iter()
            .find(|r| r.key == "time_zone")
            .unwrap()
    };
    // Never chosen: found over Wi-Fi (Beta 7.1).
    assert_eq!(row(&ui, &m).secondary, "Automatic");
    let draw = ui.draw(&m, &m.library.tracks, false);
    assert!(drawn_text(&draw).contains("09:41"));

    m.settings.time_zone = "Asia/Tokyo".into();
    m.settings.time_zone_auto = Some(false);
    assert_eq!(row(&ui, &m).secondary, "Tokyo");
    select_key(&mut ui, &mut m, "time_zone");
    assert_eq!(m.screen, Screen::TimeZone);
    let rows = ui.rows(&m, &m.library.tracks);
    let focused = &rows[m.navigation.focus];
    assert_eq!(focused.key, "tz_country:JP");
    assert_eq!(focused.kind, RowKind::Check(true));
    assert_eq!(focused.secondary, "UTC+9");
    assert_eq!(
        select_key(&mut ui, &mut m, "tz_auto"),
        Effect::SetTimeZoneAuto(true)
    );
    // A country of one zone sets it; one of several opens its cities.
    assert_eq!(
        select_key(&mut ui, &mut m, "tz_country:CH"),
        Effect::SetTimeZone("Europe/Zurich".into())
    );
    // Berlin and Büsingen keep the same time: Germany needs no city.
    assert_eq!(
        select_key(&mut ui, &mut m, "tz_country:DE"),
        Effect::SetTimeZone("Europe/Berlin".into())
    );
    select_key(&mut ui, &mut m, "tz_country:US");
    assert_eq!(m.screen, Screen::TimeZone);
    assert!(drawn_text(&ui.draw(&m, &m.library.tracks, false)).contains("United States"));
    assert_eq!(
        select_key(&mut ui, &mut m, "tz_set:America/Chicago"),
        Effect::SetTimeZone("America/Chicago".into())
    );
    m.settings.time_zone = "America/Chicago".into();
    let draw = ui.draw(&m, &m.library.tracks, false);
    assert!(drawn_text(&draw).contains("4:41"), "12-hour, daylight time");
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::TimeZone);
    assert!(m.navigation.filter.is_empty(), "back to the countries");
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::DateTime);
}

#[test]
fn date_and_time_are_set_by_hand_from_system() {
    // #53: a player that never had Wi-Fi.
    let mut ui = radios();
    // 2026-10-12 09:41 UTC, 11:41 in Berlin.
    ui.clock_fixed = Some(1_791_798_060);
    let mut m = app(Screen::Update);
    m.settings.time_zone = "Europe/Berlin".into();
    m.settings.time_zone_auto = Some(false);
    m.platform.snapshot.info.build_epoch = Some(1_791_000_000);
    let row = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .find(|r| r.key == "date_time")
        .unwrap();
    assert_eq!(row.secondary, "12 Oct 2026, 11:41");
    select_key(&mut ui, &mut m, "date_time");
    assert_eq!(m.screen, Screen::DateTime);
    let draw = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(
        draw.contains("Date & Time") && draw.contains("October"),
        "{draw}"
    );
    // A field opens its picker at the current value; the wheel steps it.
    select_key(&mut ui, &mut m, "date_field:hour");
    assert_eq!(m.navigation.modal, Some(Modal::DateField(DateField::Hour)));
    assert_eq!(m.navigation.modal_focus, 11);
    for _ in 0..3 {
        ui.model_action(&mut m, Action::WheelClockwise(1));
    }
    // Time: the hour, then the minute.
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(
        m.navigation.modal,
        Some(Modal::DateField(DateField::Minute))
    );
    assert_eq!(m.navigation.modal_focus, 41);
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.navigation.modal, None);
    // Back leaves a picker without a change.
    select_key(&mut ui, &mut m, "date_field:day");
    ui.model_action(&mut m, Action::WheelClockwise(1));
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::DateTime);
    let values: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.secondary)
        .collect();
    // Settings v2: the time zone is the page's first row.
    assert_eq!(values, ["Berlin", "2026", "October", "12", "14:40", ""]);
    // Busy with another task: nothing is sent.
    m.platform.busy = Some(PlatformTask::Refresh);
    assert_eq!(select_key(&mut ui, &mut m, "date_set"), Effect::None);
    assert_eq!(m.screen, Screen::DateTime);
    m.platform.busy = None;
    // 14:40 in Berlin (summer time) is 12:40 UTC; back on System.
    assert_eq!(
        select_key(&mut ui, &mut m, "date_set"),
        Effect::Platform(PlatformTask::SetClock(1_791_763_200 + 12 * 3600 + 40 * 60))
    );
    assert_eq!(m.screen, Screen::Update);
    // Before the build date: refused here already.
    select_key(&mut ui, &mut m, "date_time");
    select_key(&mut ui, &mut m, "date_field:month");
    m.navigation.modal_focus = 0;
    ui.model_action(&mut m, Action::Select);
    assert_eq!(select_key(&mut ui, &mut m, "date_set"), Effect::None);
    assert_eq!(ui.notice, "Choose a later date.");
}

#[test]
fn sound_pickers_set_exact_values_and_show_the_current_one() {
    let mut ui = radios();
    let mut m = app(Screen::Crossfade);
    m.settings.crossfade_ms = 4_000;
    let rows = ui.rows(&m, &m.library.tracks);
    let checked: Vec<_> = rows
        .iter()
        .filter(|r| r.kind == RowKind::Check(true))
        .map(|r| r.label.as_str())
        .collect();
    assert_eq!(checked, ["4 seconds"]);
    assert_eq!(
        select_key(&mut ui, &mut m, "crossfade_set:12000"),
        Effect::SetCrossfade(12_000)
    );
    let mut m = app(Screen::ScreenTimeout);
    assert_eq!(
        select_key(&mut ui, &mut m, "timeout_set:0"),
        Effect::SetScreenTimeout(0)
    );
    let mut m = app(Screen::Equalizer);
    assert_eq!(
        select_key(&mut ui, &mut m, "eq_preset:bass"),
        Effect::SetEqPreset([6, 4, 0, 0, 0])
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "eq_preset:flat"),
        Effect::SetEqPreset([0; 5])
    );
    // The preset in use is recognised from the stored gains.
    m.settings.eq_enabled = true;
    m.settings.eq_bands = reborn_core::flat_eq_bands();
    m.settings.eq_bands[0].gain_db = 6.;
    m.settings.eq_bands[1].gain_db = 4.;
    assert_eq!(pages::eq_preset_name(&m), "Bass Boost");
    m.settings.eq_bands[2].gain_db = 1.;
    assert_eq!(pages::eq_preset_name(&m), "Custom");
}

#[test]
fn headphone_level_and_dac_filter_pickers_show_and_set_the_choice() {
    let mut ui = radios();
    // Sound fits about one screen: the jack's settings sit on the Output page.
    let mut m = app(Screen::SettingsAudio);
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 5);
    assert_eq!(select_key(&mut ui, &mut m, "output_page"), Effect::None);
    assert_eq!(m.screen, Screen::Output);
    let rows = ui.rows(&m, &m.library.tracks);
    let row = |label: &str| rows.iter().find(|r| r.label == label).unwrap().clone();
    assert_eq!(row("Headphone Jack").kind, RowKind::Check(true));
    // #28: the jack output's speaker, on by default; its name when it plays.
    assert_eq!(row("Speaker").kind, RowKind::Toggle(true));
    assert_eq!(pages::output_name(&ui, &m), "Headphone Jack");
    m.speaker_active = true;
    assert_eq!(pages::output_name(&ui, &m), "Speaker");
    m.speaker_active = false;
    assert_eq!(
        select_key(&mut ui, &mut m, "speaker"),
        Effect::SetSpeaker(false)
    );
    assert_eq!(row("Headphone Level").secondary, "Low");
    assert_eq!(row("DAC Filter").secondary, "Fast");
    assert_eq!(
        select_key(&mut ui, &mut m, "output_set:wired"),
        Effect::Output(AudioOutput::Wired)
    );
    let mut m = app(Screen::HeadphoneLevel);
    m.settings.hp_level = reborn_core::HpLevel::Medium;
    let checked: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .filter(|r| r.kind == RowKind::Check(true))
        .map(|r| r.label)
        .collect();
    assert_eq!(checked, ["Medium"]);
    assert_eq!(
        select_key(&mut ui, &mut m, "hp_level_set:high"),
        Effect::SetHpLevel(reborn_core::HpLevel::High)
    );
    let mut m = app(Screen::DacFilter);
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(labels.len(), 5);
    assert_eq!(
        select_key(&mut ui, &mut m, "dac_filter_set:slow_phase"),
        Effect::SetDacFilter(reborn_core::DacFilter::SlowPhaseCompensated)
    );
}

#[test]
fn the_equalizer_title_names_the_output_it_changes() {
    use reborn_core::EqOutput;
    let mut m = app(Screen::Equalizer);
    let title = |m: &AppModel| crate::screens::screen_title(m);
    // An older session, before any output played.
    assert_eq!(title(&m), "Equalizer");
    m.settings.eq_output = Some(EqOutput::Speaker);
    assert_eq!(title(&m), "Equalizer · Speaker");
    m.settings.eq_output = Some(EqOutput::Jack);
    assert_eq!(title(&m), "Equalizer · Headphone Jack");
    m.settings.eq_output = Some(EqOutput::Bluetooth {
        address: "AA:BB:CC:DD:EE:FF".into(),
        name: "WH-1000XM4".into(),
    });
    assert_eq!(title(&m), "Equalizer · WH-1000XM4");
    // Custom and Headphone Profile are the same screen: the same title.
    m.navigation.filter = "custom".into();
    assert_eq!(title(&m), "Equalizer · WH-1000XM4");
    m.settings.eq_output = Some(EqOutput::Bluetooth {
        address: "AA:BB:CC:DD:EE:FF".into(),
        name: String::new(),
    });
    assert_eq!(title(&m), "Equalizer · Bluetooth");
}

#[test]
fn headphone_profiles_are_listed_imported_and_shown_instead_of_presets() {
    let mut ui = radios();
    let mut m = app(Screen::Equalizer);
    assert_eq!(
        select_key(&mut ui, &mut m, "eq_profile"),
        Effect::ScanEqProfiles
    );
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Equalizer, "profile")
    );
    ui.eq_profiles = vec![
        reborn_core::eq::ProfileFile {
            name: "HD 650".into(),
            path: "/m/EQ/HD 650 ParametricEQ.txt".into(),
        },
        reborn_core::eq::ProfileFile {
            name: "Aria".into(),
            path: "/m/EQ/Aria.txt".into(),
        },
    ];
    assert_eq!(
        select_key(&mut ui, &mut m, "eq_profile_file:1"),
        Effect::ImportEqProfile("/m/EQ/Aria.txt".into())
    );
    // Playing a profile: checked in the list, named on Sound, presets clear.
    let profile =
        reborn_core::eq::parse("HD 650", "Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\n").unwrap();
    m.settings.eq_profile = Some(profile);
    m.settings.eq_profile_on = true;
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[0].kind, RowKind::Check(true));
    assert_eq!(rows[1].kind, RowKind::Check(false));
    assert_eq!(pages::eq_summary(&m), "HD 650");
    // Its file removed: still listed as saved.
    ui.eq_profiles.clear();
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(
        (rows[0].label.as_str(), rows[0].secondary.as_str()),
        ("HD 650", "Saved")
    );
    m.navigation.filter.clear();
    let rows = ui.rows(&m, &m.library.tracks);
    let checked: Vec<_> = rows
        .iter()
        .filter(|r| r.kind == RowKind::Check(true))
        .map(|r| r.label.as_str())
        .collect();
    assert_eq!(checked, ["Headphone Profile"]);
    m.settings.eq_profile_on = false;
    assert_eq!(pages::eq_summary(&m), "Flat");
}

#[test]
fn wheel_one_detent_is_one_step_outside_long_library_lists() {
    let mut ui = radios();
    // Settings, queue, modal and short lists ignore acceleration. (Up Next
    // steps over its "Next from" heading.)
    for screen in [Screen::Settings, Screen::Queue, Screen::Tracks] {
        let mut m = app(screen);
        ui.model_action(&mut m, Action::WheelClockwise(4));
        let one = if screen == Screen::Queue { 2 } else { 1 };
        assert_eq!(m.navigation.focus, one, "{screen:?}");
        ui.model_action(&mut m, Action::WheelCounterClockwise(3));
        assert_eq!(m.navigation.focus, 0, "{screen:?}");
    }
    let mut m = app(Screen::Tracks);
    m.navigation.modal = Some(Modal::ContextMenu);
    m.navigation.context_key = Some("track:0".into());
    ui.model_action(&mut m, Action::WheelClockwise(4));
    assert_eq!(m.navigation.modal_focus, 1);
    // Long library lists accept the input layer's sustained-rotation steps.
    let tracks: Vec<_> = (0..500)
        .map(|i| Track {
            id: i,
            title: format!("T{i:03}"),
            online: true,
            ..Default::default()
        })
        .collect();
    let mut m = app(Screen::Tracks);
    m.library.tracks = tracks;
    ui.invalidate_catalog();
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 1, "isolated detent");
    ui.model_action(&mut m, Action::WheelClockwise(4));
    assert_eq!(m.navigation.focus, 5, "sustained rotation");
}

#[test]
fn settings_has_eight_places_and_each_setting_has_one_home() {
    // Settings v2 (docs/ui/REBORN-SETTINGS-V2-PLAN.md): Customize is gone; the buttons and the
    // wheel are a place, the look sits with the screen, Battery is a place, and Home Menu and
    // Browsing are part of Library. Three or more choices open a picker; a line under every
    // page says what the setting in focus does.
    let mut ui = radios();
    let mut m = app(Screen::Settings);
    let tracks = m.library.tracks.clone();
    let keys = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &tracks).into_iter().map(|r| r.key).collect()
    };
    let labels = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &tracks).into_iter().map(|r| r.label).collect()
    };
    let row = |ui: &Ui, m: &AppModel, key: &str| {
        ui.rows(m, &tracks)
            .into_iter()
            .find(|r| r.key == key)
            .unwrap()
    };
    let hint = |ui: &Ui, m: &AppModel| pages::page(ui, m, &tracks).status.unwrap_or_default();
    assert_eq!(
        labels(&ui, &m),
        [
            "Bluetooth",
            "Wi-Fi",
            "Sound",
            "Display & Skin",
            "Buttons & Wheel",
            "Library",
            "Battery",
            "System"
        ]
    );
    m.navigation.focus = 7;
    let text = visible_text(&ui, &m);
    assert!(
        text.contains("Bluetooth") && text.contains("System"),
        "all on one screen: {text}"
    );
    assert!(
        text.contains("Updates, the player's name"),
        "the line: {text}"
    );

    // Display & Skin: the screen and its look.
    select_key(&mut ui, &mut m, "display");
    assert_eq!(
        keys(&ui, &m),
        ["brightness", "screen_timeout", "theme", "smooth_scrolling"]
    );
    m.navigation.focus = 3;
    assert!(hint(&ui, &m).starts_with("Lists glide"));
    ui.model_action(&mut m, Action::Back);

    // Library: Home Menu and Browsing first.
    select_key(&mut ui, &mut m, "library");
    assert_eq!(
        keys(&ui, &m)[..2],
        ["home_menu".to_owned(), "customize:browsing".to_owned()]
    );
    assert!(hint(&ui, &m).starts_with("Which places Home shows"));
    select_key(&mut ui, &mut m, "customize:browsing");
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Customize, "browsing")
    );
    assert_eq!(
        labels(&ui, &m),
        [
            "Cover Flow",
            "Sort Albums",
            "Artist's Albums",
            "Artists List",
            "Audiobook Series",
            "FM Radio"
        ]
    );
    assert_eq!(
        crate::screens::screen_title(&m),
        "Library › Browsing",
        "where it is"
    );
    assert_eq!(row(&ui, &m, "album_view").kind, RowKind::Toggle(true));
    assert_eq!(
        select_key(&mut ui, &mut m, "album_view"),
        Effect::SetAlbumView(reborn_core::AlbumView::Grid)
    );
    assert_eq!(row(&ui, &m, "album_order").secondary, "By Title");
    assert_eq!(
        select_key(&mut ui, &mut m, "album_order"),
        Effect::SetAlbumOrder(reborn_core::AlbumOrder::Artist)
    );
    assert!(hint(&ui, &m).contains("each artist's albums together"));
    assert_eq!(row(&ui, &m, "artists_list").secondary, "All Artists");
    assert_eq!(
        select_key(&mut ui, &mut m, "artists_list"),
        Effect::SetArtistsList(reborn_core::ArtistsList::AlbumArtists)
    );
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::SettingsLibrary);
    assert_eq!(
        m.navigation.focus, 1,
        "Back returns to the row it came from"
    );
    ui.model_action(&mut m, Action::Back);

    // Buttons & Wheel: how the player answers your hands.
    select_key(&mut ui, &mut m, "customize");
    assert_eq!(
        labels(&ui, &m),
        [
            "Buttons",
            "Hold Time",
            "Fast Scrolling",
            "Wheel Click",
            "Haptics",
            "Lists Wrap Around"
        ]
    );
    assert_eq!(crate::screens::screen_title(&m), "Buttons & Wheel");
    // #67, #77: a switch, Off by default.
    assert_eq!(row(&ui, &m, "wheel_click").kind, RowKind::Toggle(false));
    assert_eq!(
        select_key(&mut ui, &mut m, "wheel_click"),
        Effect::SetWheelClick(reborn_core::WheelClick::On)
    );
    // #28: Off by default.
    assert_eq!(row(&ui, &m, "choose:haptics").secondary, "Off");
    select_key(&mut ui, &mut m, "choose:haptics");
    assert_eq!(
        select_key(&mut ui, &mut m, "set:haptics:1"),
        Effect::SetHaptics(reborn_core::Haptics::Light)
    );
    ui.model_action(&mut m, Action::Back);
    // #256, #171: Fast Scrolling, two slider cards and a switch; the wheel moves a card live.
    assert_eq!(row(&ui, &m, "customize:fast_scrolling").secondary, "Normal");
    select_key(&mut ui, &mut m, "customize:fast_scrolling");
    assert_eq!(
        crate::screens::screen_title(&m),
        "Buttons & Wheel › Fast Scrolling"
    );
    assert_eq!(
        labels(&ui, &m),
        ["Letters Start", "Letters Stay", "Letters in Album Views"]
    );
    assert_eq!(row(&ui, &m, "letters_stay").secondary, "0.7 s");
    m.navigation.focus = 1;
    assert!(hint(&ui, &m).contains("letter stays"));
    ui.model_action(&mut m, Action::Select);
    for _ in 0..2 {
        // The runtime applies the effect; the card follows the saved setting.
        let Effect::SetFastScroll(f) = ui.model_action(&mut m, Action::WheelClockwise(1)) else {
            panic!("the card follows the wheel")
        };
        m.settings.fast_scroll = f;
    }
    assert_eq!(row(&ui, &m, "letters_stay").secondary, "0.9 s");
    assert_eq!(
        m.navigation.focus, 1,
        "the wheel moved the card, not the focus"
    );
    ui.model_action(&mut m, Action::Select);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        m.navigation.focus, 2,
        "after Select the wheel moves the focus again"
    );
    ui.model_action(&mut m, Action::Back);
    assert_eq!(
        row(&ui, &m, "customize:fast_scrolling").secondary,
        "Changed"
    );
    // Three choices: a picker that opens on the current one and explains it.
    assert_eq!(row(&ui, &m, "choose:wrap_around").secondary, "Menus Only");
    select_key(&mut ui, &mut m, "choose:wrap_around");
    assert_eq!(m.navigation.filter, "choose:wrap_around");
    assert_eq!(m.navigation.focus, 1);
    assert_eq!(labels(&ui, &m), ["Off", "Menus Only", "Everywhere"]);
    assert_eq!(row(&ui, &m, "set:wrap_around:1").kind, RowKind::Check(true));
    assert!(hint(&ui, &m).contains("library stops at its ends"));
    assert_eq!(
        select_key(&mut ui, &mut m, "set:wrap_around:2"),
        Effect::SetWrapAround(WrapAround::Everywhere)
    );
    assert_eq!(
        crate::screens::screen_title(&m),
        "Buttons & Wheel › Lists Wrap Around"
    );
    // Beside the status icons the path doesn't fit: the title stays.
    let drawn = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(drawn.contains("Lists Wrap Around"), "its title: {drawn}");
    ui.model_action(&mut m, Action::Back);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Customize, "")
    );
    select_key(&mut ui, &mut m, "customize:buttons");
    assert_eq!(
        labels(&ui, &m),
        ["Layout", "In Menus", "On Now Playing", "Screen Off"]
    );
    assert_eq!(
        row(&ui, &m, "customize:buttons:layouts").secondary,
        "Reborn Default"
    );
    // A session saved on the older Wheel & Buttons page opens Buttons.
    m.navigation.filter = "wheel".into();
    assert_eq!(labels(&ui, &m)[0], "Layout");

    // Battery: the charge and Battery Saver.
    let mut m = app(Screen::Settings);
    select_key(&mut ui, &mut m, "battery");
    assert_eq!(keys(&ui, &m), ["battery_saver"]);
    select_key(&mut ui, &mut m, "battery_saver");
    assert_eq!(crate::screens::screen_title(&m), "Battery › Battery Saver");

    // System: the player's name is here, the time zone is part of Date & Time.
    let mut m = app(Screen::Settings);
    ui.bluetooth.name = Some("Car Player".into());
    select_key(&mut ui, &mut m, "update");
    assert_eq!(
        keys(&ui, &m),
        [
            "software_update",
            "device_name",
            "date_time",
            "maintenance",
            "about"
        ]
    );
}

fn labels(ui: &Ui, m: &AppModel) -> Vec<String> {
    ui.rows(m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect()
}
fn row(ui: &Ui, m: &AppModel, key: &str) -> Item {
    ui.rows(m, &m.library.tracks)
        .into_iter()
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}
fn hint(ui: &Ui, m: &AppModel) -> String {
    pages::page(ui, m, &m.library.tracks)
        .status
        .unwrap_or_default()
}

/// Customize > Buttons (Beta 9.3.29): a button changed on its face page stays a draft until Save;
/// Save checks it, walks the menus with it and puts it on trial; Keep keeps it, Undo (or the
/// clock) brings back the layout before.
#[test]
fn a_changed_button_is_saved_on_trial_and_kept_or_undone() {
    use reborn_core::buttons::{ButtonSettings, Command, Control, Gesture, Layer};
    let mut ui = radios();
    let mut m = app(Screen::Customize);
    m.navigation.filter = "buttons".into();
    select_key(&mut ui, &mut m, "customize:buttons:menus");
    assert_eq!(
        labels(&ui, &m).len(),
        9,
        "one row per button and wheel direction"
    );
    assert!(
        ui.button_context(&m).protected,
        "the button pages answer as Reborn Default"
    );
    // Pressing Next on the face picks Next instead of skipping a song.
    assert_eq!(ui.model_action(&mut m, Action::NextTrack), Effect::None);
    assert_eq!(m.navigation.focus, 1);
    let drawn = drawn_text(&ui.draw(&m, &m.library.tracks.clone(), false));
    assert!(
        drawn.contains("Select to change") && drawn.contains("Fast Forward"),
        "{drawn}"
    );
    // Next, press → Shuffle On/Off.
    select_key(&mut ui, &mut m, "customize:buttons:menus:next");
    assert_eq!(labels(&ui, &m), ["Press", "Hold"]);
    select_key(&mut ui, &mut m, "customize:buttons:menus:next:press");
    assert_eq!(
        row(&ui, &m, "btn_set:menus:next:press:next").kind,
        RowKind::Check(true)
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "btn_set:menus:next:press:shuffle"),
        Effect::None
    );
    assert_eq!(
        m.navigation.filter, "buttons:menus:next",
        "back on the button's page"
    );
    assert!(labels(&ui, &m).contains(&"Back to Reborn Default".to_string()));
    ui.model_action(&mut m, Action::Back);
    ui.model_action(&mut m, Action::Back);
    assert_eq!(
        row(&ui, &m, "customize:buttons:layouts").secondary,
        "Reborn Default · Edited"
    );
    assert_eq!(
        row(&ui, &m, "customize:buttons:menus").secondary,
        "1 button changed"
    );
    // Nothing applies before Save.
    assert_eq!(m.settings.buttons, ButtonSettings::default());
    let Effect::SetButtons(saved) = select_key(&mut ui, &mut m, "btn_save") else {
        panic!("Save stores the layout");
    };
    assert_eq!(
        m.navigation.modal,
        Some(Modal::Confirm(reborn_core::ConfirmAction::KeepButtons))
    );
    assert_eq!(saved.active_name(), "My Buttons");
    assert_eq!(
        saved
            .layout()
            .resolve(Layer::Menus, Control::Next, Gesture::Press),
        Command::Shuffle
    );
    m.settings.buttons = *saved.clone();
    assert!(
        !ui.button_context(&m).protected,
        "the sheet answers with the new buttons"
    );
    let sheet: Vec<String> = ui
        .modal_rows_public(&m, &[])
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(sheet, ["Undo", "Keep"]);
    // Undo: the layout before.
    m.navigation.modal_focus = 0;
    let Effect::SetButtons(back) = ui.model_action(&mut m, Action::Select) else {
        panic!("Undo restores");
    };
    assert_eq!(*back, ButtonSettings::default());
    m.settings.buttons = *back;
    // Again, and Keep.
    select_key(&mut ui, &mut m, "customize:buttons:menus");
    select_key(&mut ui, &mut m, "customize:buttons:menus:next");
    select_key(&mut ui, &mut m, "customize:buttons:menus:next:press");
    select_key(&mut ui, &mut m, "btn_set:menus:next:press:shuffle");
    ui.model_action(&mut m, Action::Back);
    ui.model_action(&mut m, Action::Back);
    let Effect::SetButtons(saved) = select_key(&mut ui, &mut m, "btn_save") else {
        panic!("saved");
    };
    m.settings.buttons = *saved;
    m.navigation.modal_focus = 1;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert!(m.navigation.modal.is_none());
    assert!(ui
        .buttons_trial_expired(&mut m, Instant::now() + Duration::from_secs(60))
        .is_none());
    // A third save left alone: the clock brings the layout before back.
    select_key(&mut ui, &mut m, "customize:buttons:screen_off");
    select_key(&mut ui, &mut m, "customize:buttons:screen_off:select");
    select_key(&mut ui, &mut m, "customize:buttons:screen_off:select:press");
    // The dark offers only what is safe in a pocket.
    assert!(!labels(&ui, &m).contains(&"Open Settings".to_string()));
    select_key(
        &mut ui,
        &mut m,
        "btn_set:screen_off:select:press:play_pause",
    );
    ui.model_action(&mut m, Action::Back);
    ui.model_action(&mut m, Action::Back);
    let before = m.settings.buttons.clone();
    let Effect::SetButtons(saved) = select_key(&mut ui, &mut m, "btn_save") else {
        panic!("saved");
    };
    assert_eq!(
        saved.own.len(),
        1,
        "the own layout in use was updated, not copied"
    );
    m.settings.buttons = *saved;
    assert!(
        ui.buttons_trial_expired(&mut m, Instant::now()).is_none(),
        "not yet"
    );
    let restored = ui.buttons_trial_expired(&mut m, Instant::now() + crate::buttons_page::TRIAL);
    assert_eq!(restored, Some(before));
    assert!(m.navigation.modal.is_none());
}

#[test]
fn a_layout_that_locks_people_out_is_not_saved() {
    let mut ui = radios();
    let mut m = app(Screen::Customize);
    m.navigation.filter = "buttons".into();
    // Back loses both its press and its hold: nothing would go back in the menus.
    for gesture in ["press", "hold"] {
        select_key(&mut ui, &mut m, "customize:buttons:menus");
        select_key(&mut ui, &mut m, "customize:buttons:menus:back");
        select_key(
            &mut ui,
            &mut m,
            &format!("customize:buttons:menus:back:{gesture}"),
        );
        select_key(
            &mut ui,
            &mut m,
            &format!("btn_set:menus:back:{gesture}:nothing"),
        );
        ui.model_action(&mut m, Action::Back);
        ui.model_action(&mut m, Action::Back);
    }
    assert_eq!(select_key(&mut ui, &mut m, "btn_save"), Effect::None);
    assert!(m.navigation.modal.is_none());
    assert!(
        hint(&ui, &m).contains("Nothing goes back"),
        "{}",
        hint(&ui, &m)
    );
    // Discard: the draft is gone.
    select_key(&mut ui, &mut m, "btn_discard");
    assert!(!labels(&ui, &m).contains(&"Save Changes".to_string()));
}

#[test]
fn the_save_walk_reaches_buttons_and_home_with_any_usable_layout() {
    use reborn_core::buttons::{built_in, Command, Control, Gesture, Layer, Layout};
    for (id, _, _, layout) in built_in() {
        assert_eq!(crate::buttons_page::walk(&layout), Ok(()), "{id}");
    }
    // Navigation moved to other buttons entirely: the wheel is the volume, the four buttons
    // scroll, select and go back.
    let mut moved = Layout::default();
    let changes = [
        (Control::WheelForward, Command::VolumeUp),
        (Control::WheelBack, Command::VolumeDown),
        (Control::Next, Command::ScrollForward),
        (Control::Previous, Command::ScrollBack),
        (Control::Select, Command::PlayPause),
        (Control::PlayPause, Command::Select),
    ];
    for (control, command) in changes {
        moved.set(Layer::Menus, control, Gesture::Press, Some(command));
    }
    assert_eq!(moved.check(), Ok(()));
    assert_eq!(crate::buttons_page::walk(&moved), Ok(()));
}

#[test]
fn the_quick_menu_and_the_start_up_escape_bring_back_reborn_default() {
    use reborn_core::buttons::{Command, REBORN_DEFAULT};
    let mut ui = radios();
    let mut m = app(Screen::Home);
    m.settings.buttons.active = "pocket".into();
    m.navigation.modal = Some(Modal::QuickMenu);
    assert!(
        ui.button_context(&m).protected,
        "the Quick Menu answers as Reborn Default"
    );
    let rows = ui.quick_menu_rows(&m);
    let at = rows
        .iter()
        .position(|r| r.key == "quick:buttons")
        .expect("a Buttons tile");
    assert_eq!(
        (rows[at].label.as_str(), rows[at].secondary.as_str()),
        ("Buttons", "Use Default")
    );
    m.navigation.modal_focus = at;
    let Effect::SetButtons(back) = ui.model_action(&mut m, Action::Select) else {
        panic!("Reborn Default");
    };
    assert_eq!(back.active, REBORN_DEFAULT);
    m.settings.buttons = *back;
    assert!(!ui
        .quick_menu_rows(&m)
        .iter()
        .any(|r| r.key == "quick:buttons"));
    // Back held at start: the router asks for Reborn Default, also in the dark.
    m.settings.buttons.active = "pocket".into();
    m.navigation.modal = None;
    m.screen_off = true;
    let Effect::SetButtons(back) = ui.model_action(&mut m, Action::Command(Command::RebornDefault))
    else {
        panic!("Reborn Default");
    };
    assert_eq!(back.active, REBORN_DEFAULT);
}

#[test]
fn layout_commands_act_and_the_now_playing_wheel_follows_the_layout() {
    use reborn_core::buttons::{Command, Control, Gesture, Layer};
    let mut ui = radios();
    let mut m = app(Screen::Home);
    assert_eq!(
        ui.model_action(&mut m, Action::Command(Command::OpenSettings)),
        Effect::None
    );
    assert_eq!(m.screen, Screen::Settings);
    assert_eq!(
        ui.model_action(&mut m, Action::Command(Command::Shuffle)),
        Effect::SetShuffle(reborn_core::ShuffleMode::Songs)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::Command(Command::SleepTimer)),
        Effect::SetSleepTimer(reborn_core::SleepChoice::Minutes(15))
    );
    // In the dark only what is safe in a pocket acts.
    m.screen_off = true;
    assert_eq!(
        ui.model_action(&mut m, Action::Command(Command::OpenMusic)),
        Effect::None
    );
    assert_eq!(m.screen, Screen::Settings);
    m.screen_off = false;
    // Now Playing: the wheel is what the layout says (an injected wheel action too).
    let mut np = app(Screen::NowPlaying);
    assert_eq!(ui.button_context(&np).layer, Layer::NowPlaying);
    assert_eq!(
        ui.model_action(&mut np, Action::WheelClockwise(1)),
        Effect::AdjustVolume(2)
    );
    let mut layout = np.settings.buttons.layout();
    layout.set(
        Layer::NowPlaying,
        Control::WheelForward,
        Gesture::Press,
        Some(Command::SeekForward),
    );
    np.settings.buttons.save(layout);
    assert_eq!(
        ui.model_action(&mut np, Action::WheelClockwise(1)),
        Effect::Seek(1)
    );
}

#[test]
fn wrap_around_continues_menus_at_the_other_end() {
    let mut ui = radios();
    let mut m = app(Screen::Settings);
    let tracks = m.library.tracks.clone();
    let last = ui.rows(&m, &tracks).len() - 1;
    // Menus (the default): Settings wraps both ways.
    assert_eq!(m.settings.wrap_around, WrapAround::Menus);
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, last, "before the first: the last");
    ui.model_action(&mut m, Action::NavigateDown);
    assert_eq!(m.navigation.focus, 0, "past the last: the first");
    // A context menu too.
    let mut menu = app(Screen::Tracks);
    menu.navigation.modal = Some(Modal::ContextMenu);
    menu.navigation.context_key = Some("track:0".into());
    ui.model_action(&mut menu, Action::NavigateUp);
    assert!(menu.navigation.modal_focus > 0, "context menu wrapped");
    // Library lists keep their ends unless Everywhere.
    let mut songs = app(Screen::Tracks);
    ui.model_action(&mut songs, Action::NavigateUp);
    assert_eq!(songs.navigation.focus, 0);
    songs.settings.wrap_around = WrapAround::Everywhere;
    ui.model_action(&mut songs, Action::NavigateUp);
    assert!(songs.navigation.focus > 0, "Everywhere wraps the songs");
    // Off: every list stops.
    m.settings.wrap_around = WrapAround::Off;
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::NavigateUp);
    assert_eq!(m.navigation.focus, 0);
    m.navigation.focus = last;
    ui.model_action(&mut m, Action::NavigateDown);
    assert_eq!(m.navigation.focus, last);
}

#[test]
fn a_fast_spin_stops_at_the_end_of_a_long_list_before_wrapping() {
    let mut ui = radios();
    let tracks: Vec<_> = (0..500)
        .map(|i| Track {
            id: i,
            title: format!("T{i:03}"),
            online: true,
            ..Default::default()
        })
        .collect();
    let mut m = app(Screen::Tracks);
    m.library.tracks = tracks;
    m.settings.wrap_around = WrapAround::Everywhere;
    ui.invalidate_catalog();
    m.navigation.focus = 497;
    ui.model_action(&mut m, Action::WheelClockwise(8));
    assert_eq!(m.navigation.focus, 501, "the spin stops at the end");
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 501, "still turning: it stays");
    ui.model_action(&mut m, Action::WheelClockwise(3));
    assert_eq!(m.navigation.focus, 501, "an accelerated step never wraps");
    // The wheel rested at the end: one more detent goes to the top.
    ui.last_step = Some(Instant::now() - WRAP_REST);
    ui.letter_step_at = None; // rested longer than the letter pace too
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 0);
    assert_eq!(m.navigation.scroll, 0, "the top is in view");
    ui.last_step = Some(Instant::now() - WRAP_REST);
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 501);
    let visible = ui.visible_count(&m, &m.library.tracks.clone());
    assert_eq!(m.navigation.scroll, 502 - visible, "the end is in view");
}

#[test]
fn the_wheel_is_the_volume_on_the_receivers_now_playing() {
    // No local track in Receiver Mode: the phone's stream is what Now Playing
    // shows, and the wheel is the volume there too — not a scroll of an empty
    // page (the phase-4 ear row: the wheel did nothing on the phone's stream).
    let mut ui = radios();
    ui.bluetooth = receiver_bluetooth();
    let mut m = AppModel {
        screen: Screen::NowPlaying,
        ..Default::default()
    };
    assert!(m.current().is_none(), "the receiver has no local track");
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(4)),
        Effect::AdjustVolume(2)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::WheelCounterClockwise(1)),
        Effect::AdjustVolume(-2)
    );
}

#[test]
fn now_playing_wheel_is_a_fixed_volume_step_and_select_opens_options() {
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(4)),
        Effect::AdjustVolume(2)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::WheelCounterClockwise(1)),
        Effect::AdjustVolume(-2)
    );
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::ContextMenu));
    let labels: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(labels[0], "Up Next");
    assert!(labels.contains(&"Go to Album".to_owned()));
    assert!(!labels
        .iter()
        .any(|l| l.contains("info") || l.contains("Info")));
    // In the options sheet the wheel moves the sheet, not the volume.
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(1)),
        Effect::None
    );
    assert_eq!(m.navigation.modal_focus, 1);
}

#[test]
fn password_keyboard_types_with_buttons_and_never_draws_the_password() {
    let mut ui = radios();
    let mut m = app(Screen::Wifi);
    select_key(&mut ui, &mut m, "ssid:Café");
    assert!(ui.keyboard.is_some());
    // The wheel does nothing on the keyboard; Next moves, Select types.
    ui.model_action(&mut m, Action::WheelClockwise(4));
    ui.model_action(&mut m, Action::NavigateRight);
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "w");
    // Too short for WPA: Done stays on the keyboard.
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert!(ui.keyboard.is_some());
    ui.keyboard.as_mut().unwrap().text = "secretpass".into();
    let draw = ui.draw(&m, &m.library.tracks, false);
    assert!(!drawn_text(&draw).contains("secretpass"));
    assert!(drawn_text(&draw).contains("••••••••••"));
    assert_eq!(focus_target_count(&draw), 1);
    // Playback buttons never reach the keyboard as playback (router), and
    // holding Select joins.
    assert_eq!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::WifiConnect {
            ssid: "Café".into(),
            password: "secretpass".into(),
            hidden: false
        }
    );
    assert!(ui.keyboard.is_none());
    // Holding Back cancels a new entry.
    select_key(&mut ui, &mut m, "ssid:Café");
    assert_eq!(ui.model_action(&mut m, Action::Home), Effect::None);
    assert!(ui.keyboard.is_none());
    assert_eq!(m.screen, Screen::Wifi, "cancel stays on the Wi-Fi page");
}

#[test]
fn other_network_joins_a_hidden_network_by_its_name() {
    // Y2Reborn #61: a network that is not broadcast never showed in the list.
    use crate::keyboard::Purpose;
    let mut ui = radios();
    let mut m = app(Screen::Wifi);
    assert!(ui.rows(&m, &[]).iter().any(|r| r.key == "wifi_other"));
    select_key(&mut ui, &mut m, "wifi_other");
    assert_eq!(ui.keyboard.as_ref().unwrap().purpose, Purpose::WifiName);
    ui.keyboard.as_mut().unwrap().text = "Attic".into();
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert_eq!(
        ui.keyboard.as_ref().unwrap().purpose,
        Purpose::WifiPassword {
            ssid: "Attic".into(),
            hidden: true
        }
    );
    // Too short is refused; empty joins an open hidden network.
    ui.keyboard.as_mut().unwrap().text = "short".into();
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert!(ui.keyboard.is_some());
    ui.keyboard.as_mut().unwrap().text.clear();
    assert_eq!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::WifiConnect {
            ssid: "Attic".into(),
            password: String::new(),
            hidden: true
        }
    );
}

#[test]
fn system_names_the_player_and_renames_it_with_the_keyboard() {
    // #217: two players in one car both showed as "Y2Linux". Settings v2: on System itself.
    use crate::keyboard::Purpose;
    let mut ui = radios();
    let mut m = app(Screen::Update);
    // A platform that does not tell the name (older than renaming) shows no row.
    assert!(!labels(&ui, &m).iter().any(|l| l == "Name"));
    ui.bluetooth.name = Some("Y2Linux".into());
    assert_eq!(
        labels(&ui, &m)[..2],
        ["Software Update".to_owned(), "Name".to_owned()]
    );
    assert_eq!(row(&ui, &m, "device_name").secondary, "Y2Linux");
    select_key(&mut ui, &mut m, "device_name");
    let k = ui.keyboard.as_ref().expect("the keyboard opens");
    assert_eq!(
        (&k.purpose, k.text.as_str()),
        (&Purpose::DeviceName, "Y2Linux")
    );
    // Hold Select is Done: the trimmed name goes to the radio daemon.
    ui.keyboard.as_mut().unwrap().text = " Kitchen Y2 ".into();
    assert_eq!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::BluetoothName("Kitchen Y2".into())
    );
    assert!(ui.keyboard.is_none());
    // Empty asks for the standard name back.
    select_key(&mut ui, &mut m, "device_name");
    ui.keyboard.as_mut().unwrap().text.clear();
    assert_eq!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::BluetoothName(String::new())
    );
}

#[test]
fn a_name_too_long_for_the_radio_daemon_stays_on_the_keyboard() {
    let mut ui = radios();
    ui.bluetooth.name = Some("Y2Linux".into());
    let mut m = app(Screen::Update);
    select_key(&mut ui, &mut m, "device_name");
    // Typed keys stop at 32 bytes; text set another way is still checked on Done.
    ui.keyboard.as_mut().unwrap().text = "é".repeat(17);
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert!(ui.keyboard.is_some(), "kept for a shorter name");
}

#[test]
fn a_search_says_which_name_a_car_finds() {
    let mut ui = radios();
    ui.bluetooth.scan = reborn_core::RadioScan::Scanning;
    let m = app(Screen::Bluetooth);
    assert!(hint(&ui, &m).contains("as “Y2Linux” for 2 minutes"));
    ui.bluetooth.name = Some("Kitchen Y2".into());
    assert!(hint(&ui, &m).contains("as “Kitchen Y2” for 2 minutes"));
}

#[test]
fn a_network_name_keeps_its_leading_and_trailing_spaces() {
    // A name is any 32 bytes; "Attic " and "Attic" are two networks.
    use crate::keyboard::Purpose;
    let mut ui = radios();
    let mut m = app(Screen::Wifi);
    select_key(&mut ui, &mut m, "wifi_other");
    ui.keyboard.as_mut().unwrap().text = " Attic ".into();
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert_eq!(
        ui.keyboard.as_ref().unwrap().purpose,
        Purpose::WifiPassword {
            ssid: " Attic ".into(),
            hidden: true
        }
    );
    // Only blanks is no name.
    ui.keyboard = None;
    select_key(&mut ui, &mut m, "wifi_other");
    ui.keyboard.as_mut().unwrap().text = "   ".into();
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert_eq!(ui.keyboard.as_ref().unwrap().purpose, Purpose::WifiName);
}

#[test]
fn a_wrong_wifi_password_reopens_the_keyboard_with_it_and_says_so() {
    // Y2Reborn #20: one wrong letter, 15 tries; the player showed
    // "Connecting…" then "Saved" and never said the password was wrong.
    use crate::{WifiJoin, WifiJoinOutcome};
    let mut ui = radios();
    let mut m = app(Screen::Wifi);
    select_key(&mut ui, &mut m, "ssid:Café");
    ui.keyboard.as_mut().unwrap().text = "secretpasz".into();
    assert!(matches!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::WifiConnect { .. }
    ));
    let join = |outcome, attempt| WifiJoin {
        attempt,
        ssid: "Café".into(),
        outcome,
    };
    ui.wifi.join = Some(join(WifiJoinOutcome::Checking, 1));
    ui.wifi_join_changed();
    assert!(visible_text(&ui, &m).contains("Checking password…"));
    ui.wifi.join = Some(join(WifiJoinOutcome::WrongPassword, 1));
    ui.wifi_join_changed();
    let k = ui.keyboard.as_ref().expect("keyboard again");
    assert_eq!(k.text, "secretpasz");
    assert!(k.note.contains("Wrong password"));
    assert!(
        matches!(&k.purpose, crate::keyboard::Purpose::WifiPassword { ssid, .. } if ssid == "Café")
    );
    // Said once: the same outcome again does nothing.
    ui.keyboard = None;
    ui.wifi_join_changed();
    assert!(ui.keyboard.is_none());
    // Fixed letter: joined.
    ui.wifi.join = Some(join(WifiJoinOutcome::Joined, 2));
    ui.wifi_join_changed();
    assert!(ui.notice.contains("Connected to Café"));
    // A saved network whose password stopped working: Wrong password on its
    // row, and selecting it asks for the new one instead of trying it again.
    ui.wifi.status = WifiStatus::Disconnected;
    ui.wifi.problem = Some(reborn_core::platform::WifiProblem::WrongPassword);
    ui.wifi.problem_network = Some("Home".into());
    assert!(visible_text(&ui, &m).contains("Wrong password"));
    assert!(visible_text(&ui, &m).contains("Check the password"));
    assert_eq!(select_key(&mut ui, &mut m, "saved:7"), Effect::None);
    assert!(matches!(&ui.keyboard.as_ref().unwrap().purpose,
        crate::keyboard::Purpose::WifiPassword { ssid, .. } if ssid == "Home"));
    ui.keyboard = None;
    // Change Password is in the saved network's menu.
    ui.wifi.problem = None;
    ui.wifi.problem_network = None;
    let rows = ui.rows(&m, &[]);
    m.navigation.focus = rows.iter().position(|r| r.key == "saved:7").unwrap();
    ui.model_action(&mut m, Action::ContextMenu);
    let menu = ui.modal_rows_public(&m, &[]);
    let at = menu
        .iter()
        .position(|r| r.key == "wifi_change_password")
        .expect("Change Password");
    m.navigation.modal_focus = at;
    ui.model_action(&mut m, Action::Select);
    assert!(matches!(&ui.keyboard.as_ref().unwrap().purpose,
        crate::keyboard::Purpose::WifiPassword { ssid, .. } if ssid == "Home"));
}

#[test]
fn library_search_counts_while_typing_and_lists_artists_albums_songs() {
    let mut ui = Ui::default();
    let mut m = app(Screen::Home);
    m.library.tracks[4].title = "Beat It".into();
    m.library.tracks[4].artist = "Michael Jackson".into();
    // The playlists are searched too: they are read if they were not yet.
    assert!(matches!(
        select_key(&mut ui, &mut m, "search"),
        Effect::Playlist(_)
    ));
    {
        let k = ui.keyboard.as_mut().unwrap();
        k.text = "bea".into();
        // Delete one and type it again to trigger the live count.
        k.row = 2;
        k.col = 8;
    }
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "be");
    {
        let k = ui.keyboard.as_mut().unwrap();
        k.row = 1;
        k.col = 0; // a
    }
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.keyboard.as_ref().unwrap().note, "1 song");
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert!(ui.keyboard.is_none());
    assert_eq!(m.screen, Screen::Search);
    assert_eq!(m.navigation.filter, "bea");
    let rows = ui.rows(&m, &m.library.tracks.clone());
    assert_eq!(rows[0].key, "search_edit");
    assert_eq!(rows[1].key, "heading:songs");
    assert_eq!(rows[2].key, "track:4");
    assert!(rows[2].secondary.starts_with("Michael Jackson · "));
    // The focus is on it; Select plays the song.
    assert_eq!(m.navigation.focus, 2);
    assert!(matches!(
        ui.model_action(&mut m, Action::Select),
        Effect::PlayCollection { selected: 4, .. } | Effect::Play(4)
    ));
    // Search finds artists and albums too, and Edit Search reopens with the text.
    m.screen = Screen::Search;
    m.navigation.filter = "album 1".into();
    m.navigation.focus = 0;
    let rows = ui.rows(&m, &m.library.tracks.clone());
    assert!(rows.iter().any(|r| r.key.starts_with("album:")), "{rows:?}");
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "album 1");
}

#[test]
fn screen_off_ignores_navigation_but_keeps_transport_and_volume() {
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    m.screen_off = true;
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(1)),
        Effect::None
    );
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(m.navigation.focus, 0);
    assert_eq!(
        ui.model_action(&mut m, Action::PlayPause),
        Effect::TogglePlayback
    );
    assert_eq!(
        ui.model_action(&mut m, Action::VolumeUp),
        Effect::AdjustVolume(2)
    );
}

#[test]
fn a_network_the_player_cannot_join_says_why() {
    // Y2Linux #91: a gym's WPA3 network only said "Unsupported security".
    use reborn_core::platform::UnsupportedSecurity as Why;
    let mut ui = radios();
    let network = |ssid: &str, why| NetworkView {
        ssid: ssid.into(),
        bars: 2,
        security: reborn_core::platform::NetworkSecurity::Unsupported(why),
        saved_id: None,
        visible: true,
    };
    ui.wifi.networks = vec![
        network("Gym Guest", Why::Wpa3),
        network("Office", Why::Login),
        network("Old Router", Why::Wep),
        network("Odd", Why::Other),
    ];
    let m = app(Screen::Wifi);
    let page = pages::page(&ui, &m, &m.library.tracks);
    let detail = |ssid: &str| {
        let row = page.rows.iter().find(|r| r.label == ssid).unwrap();
        assert!(!row.enabled, "{ssid} cannot be chosen");
        row.secondary.clone()
    };
    assert_eq!(detail("Gym Guest"), "WPA3 only · Not supported");
    assert_eq!(detail("Office"), "Needs a login · Not supported");
    assert_eq!(detail("Old Router"), "WEP · Not supported");
    assert_eq!(detail("Odd"), "Unsupported security");
}

#[test]
fn wifi_off_absent_and_failed_states_offer_one_useful_action() {
    let mut ui = radios();
    ui.wifi.powered = false;
    let m = app(Screen::Wifi);
    let page = pages::page(&ui, &m, &m.library.tracks);
    assert_eq!(page.hero.unwrap().title, "Wi-Fi Is Off");
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].key, "wifi_power");

    let mut ui = radios();
    ui.wifi.problem = Some(WifiProblem::WrongPassword);
    let page = pages::page(&ui, &m, &m.library.tracks);
    assert!(page.status.unwrap().contains("Check the password"));
    assert_eq!(page.rows[1].secondary, "Couldn't Connect");

    for (problem, words) in [
        (WifiProblem::NoAddress, "couldn't get a network address"),
        (WifiProblem::NoInternetNames, "name lookup"),
        (WifiProblem::NetworkNotFound, "Network not found"),
    ] {
        ui.wifi.problem = Some(problem);
        assert!(pages::wifi_status_line(&ui).unwrap().contains(words));
    }
}

#[test]
fn bluetooth_codec_row_only_appears_with_a_real_choice() {
    let mut ui = radios();
    let mut m = app(Screen::Bluetooth);
    select_key(&mut ui, &mut m, "bt_device:/bt/a");
    let labels: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert!(!labels.contains(&"Codec".to_owned()));
    assert!(labels.contains(&"Use for Audio".to_owned()));

    ui.bluetooth.codec_choices = vec![CodecPreference::Sbc, CodecPreference::Aac];
    let rows = ui.modal_rows_public(&m, &m.library.tracks);
    m.navigation.modal_focus = rows.iter().position(|r| r.label == "Codec").unwrap();
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.navigation.modal, Some(Modal::CodecPicker));
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetCodecPreference(CodecPreference::Aac)
    );
}

/// Receiver Mode as the player shows it: a phone connected and streaming, with its media player.
fn receiver(phone: Option<&str>) -> ReceiverView {
    let media = phone.is_some().then(|| ReceiverMedia {
        app: "Spotify".into(),
        status: "playing".into(),
        position_ms: 21_674,
        duration_ms: 246_398,
        title: "Fake Song 2".into(),
        artist: "Fake Artist".into(),
        album: "Fake Album".into(),
        artwork: None,
    });
    ReceiverView {
        phone: phone.map(str::to_owned),
        phone_address: phone.map(|_| "12:34:56:78:90:AB".into()),
        phone_path: phone.map(|_| "/org/bluez/hci0/dev_12_34_56_78_90_AB".into()),
        codec: phone.map(|_| "SBC".into()),
        streaming: phone.is_some(),
        visible: true,
        media,
    }
}

/// The Bluetooth page with Receiver Mode on and a phone connected.
fn receiver_bluetooth() -> BluetoothView {
    let mut view = radio_bluetooth();
    view.receiver = Some(receiver(Some("Pixel 8")));
    view
}

#[test]
fn the_bluetooth_page_summarises_the_receiver_and_hides_the_source_rows() {
    let mut ui = radios();
    ui.bluetooth = receiver_bluetooth();
    let mut m = app(Screen::Bluetooth);
    // Receiver Mode: the radio is not a source, so the device list, the search
    // and Sound Quality hide; the switch and the receiver's own row stay.
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[1].label, "Bluetooth Receiver");
    assert_eq!(rows[1].secondary, "Streaming: Pixel 8");
    // Selecting the row opens the receiver's own page, not a toggle.
    assert_eq!(m.navigation.filter, "");
    assert_eq!(
        select_key(&mut ui, &mut m, "bt_receiver"),
        Effect::None,
        "the row navigates"
    );
    assert_eq!(m.navigation.filter, pages::BT_RECEIVER);
    // Back on the Bluetooth page: waiting, with no phone yet, the same row says so.
    m.navigation.filter = String::new();
    ui.bluetooth.receiver = Some(receiver(None));
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[1].secondary, "Waiting for a phone");
}

#[test]
fn the_receiver_page_switches_the_mode_the_visibility_and_the_phone() {
    let mut ui = radios();
    ui.bluetooth = receiver_bluetooth();
    let mut m = app(Screen::Bluetooth);
    m.navigation.filter = pages::BT_RECEIVER.into();
    let rows = ui.rows(&m, &m.library.tracks);
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "receiver_mode",
            "receiver_visible",
            "receiver_phone",
            "receiver_disconnect",
            "receiver_media"
        ]
    );
    assert_eq!(rows[0].secondary, "On");
    assert_eq!(rows[1].secondary, "Y2Linux");
    assert_eq!(rows[2].label, "Pixel 8");
    assert_eq!(rows[2].secondary, "SBC · Streaming");
    assert_eq!(rows[4].secondary, "Fake Song 2 · Fake Artist");
    assert_eq!(
        select_key(&mut ui, &mut m, "receiver_mode"),
        Effect::BluetoothReceiver
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "receiver_visible"),
        Effect::BluetoothReceiverVisible
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "receiver_disconnect"),
        Effect::BluetoothDevice {
            path: "/org/bluez/hci0/dev_12_34_56_78_90_AB".into(),
            operation: "disconnect".into()
        }
    );
    // The phone row and the media row are facts, not buttons.
    assert_eq!(select_key(&mut ui, &mut m, "receiver_phone"), Effect::None);
    assert_eq!(select_key(&mut ui, &mut m, "receiver_media"), Effect::None);
    // Off: the page is the switch alone.
    ui.bluetooth.receiver = None;
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].secondary, "Off");
}

#[test]
fn receiver_now_playing_shows_the_phones_track_without_a_local_one() {
    let mut ui = radios();
    ui.bluetooth = receiver_bluetooth();
    let mut m = app(Screen::NowPlaying);
    m.queue.clear();
    assert!(m.current().is_none(), "no local track");
    let quads = ui.draw(&m, &m.library.tracks, false);
    let text = drawn_text(&quads);
    assert!(text.contains("Fake Song 2"), "{text}");
    assert!(text.contains("Fake Artist"), "{text}");
    assert!(text.contains("Bluetooth Receiver"), "{text}");
    assert!(text.contains("SBC"), "{text}");
    // A phone without a media player still has its Now Playing: the phone, and no track info.
    ui.bluetooth.receiver = Some(ReceiverView {
        phone: Some("Pixel 8".into()),
        phone_address: Some("12:34:56:78:90:AB".into()),
        phone_path: Some("/org/bluez/hci0/dev_12_34_56_78_90_AB".into()),
        codec: Some("SBC".into()),
        streaming: true,
        visible: true,
        media: None,
    });
    let quads = ui.draw(&m, &m.library.tracks, false);
    let text = drawn_text(&quads);
    assert!(text.contains("Playing from Pixel"), "{text}");
    assert!(text.contains("No track info"), "{text}");
}

#[test]
fn the_receivers_now_playing_wears_the_pulled_cover_art() {
    // Phase 5: the daemon pulled the phone's album JPEG over Bluetooth and the player decoded
    // it — the pane shows it where a local cover is. While it is pulled (or when the phone
    // serves none) the phone's initials keep the place, never a stale album.
    let mut ui = radios();
    ui.bluetooth = receiver_bluetooth();
    let mut m = app(Screen::NowPlaying);
    m.queue.clear();
    let cover = |quads: &[Quad]| {
        quads
            .iter()
            .any(|q| q.tex == Tex::Art && q.x == 26. && q.y == 46. && q.w == 176.)
    };
    let before = ui.draw(&m, &m.library.tracks, false);
    assert!(
        !cover(&before),
        "no art before the decode: the initials keep the place"
    );
    ui.show_receiver_art(true);
    let after = ui.draw(&m, &m.library.tracks, false);
    assert!(cover(&after), "the decoded art fills the cover's place");
    ui.show_receiver_art(false);
    let cleared = ui.draw(&m, &m.library.tracks, false);
    assert!(
        !cover(&cleared),
        "the art goes with the handle it was pulled for"
    );
}

#[test]
fn a_connected_phone_owns_the_transport_buttons() {
    let mut ui = radios();
    ui.bluetooth = receiver_bluetooth();
    let mut m = app(Screen::NowPlaying);
    // Toggle from the phone's playing status, one command per held step.
    assert_eq!(
        ui.model_action(&mut m, Action::PlayPause),
        Effect::BluetoothMedia(reborn_core::MediaAction::Toggle)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::NextTrack),
        Effect::BluetoothMedia(reborn_core::MediaAction::Next)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::PreviousTrack),
        Effect::BluetoothMedia(reborn_core::MediaAction::Previous)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::SeekForward),
        Effect::BluetoothMedia(reborn_core::MediaAction::Next)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::SeekBackward),
        Effect::BluetoothMedia(reborn_core::MediaAction::Previous)
    );
    // The volume stays the wired output's own.
    assert_eq!(
        ui.model_action(&mut m, Action::VolumeUp),
        Effect::AdjustVolume(2)
    );
    // No phone: the transport is the local player's again.
    ui.bluetooth.receiver = Some(receiver(None));
    assert_eq!(
        ui.model_action(&mut m, Action::PlayPause),
        Effect::TogglePlayback
    );
    // Source Mode: nothing changes for the local player.
    ui.bluetooth.receiver = None;
    assert_eq!(
        ui.model_action(&mut m, Action::NextTrack),
        Effect::NextTrack
    );
}

#[test]
fn a_saved_device_can_stop_connecting_by_itself() {
    // Y2Reborn #78: a TV that is always on should stay paired without taking the audio.
    let mut ui = radios();
    let mut m = app(Screen::Bluetooth);
    select_key(&mut ui, &mut m, "bt_device:/bt/a");
    let rows = ui.modal_rows_public(&m, &m.library.tracks);
    let row = rows
        .iter()
        .position(|r| r.label == "Connect Automatically")
        .expect("row");
    assert_eq!(rows[row].secondary, "On");
    m.navigation.modal_focus = row;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::BluetoothDevice {
            path: "/bt/a".into(),
            operation: "auto_off".into()
        }
    );
}

#[test]
fn bluetooth_device_states_and_select_actions() {
    let mut ui = radios();
    ui.bluetooth.devices.push(BluetoothDeviceView {
        path: "/bt/new".into(),
        name: "New Speaker".into(),
        ..Default::default()
    });
    ui.bluetooth.devices.push(BluetoothDeviceView {
        path: "/bt/waiting".into(),
        name: "Soundbar".into(),
        paired: true,
        bonded: true,
        connecting: true,
        auto_connect: true,
        ..Default::default()
    });
    let mut m = app(Screen::Bluetooth);
    m.output = AudioOutput::Bluetooth("AA".into());
    let rows = ui.rows(&m, &m.library.tracks);
    // The receiver row sits under the radio's own switch; the devices follow it.
    assert_eq!(rows[1].label, "Bluetooth Receiver");
    assert_eq!(rows[1].secondary, "Off");
    // State only; the codec is on Sound > Output (UI v4).
    assert_eq!(rows[2].secondary, "Connected");
    // A Connect waiting for the automatic reconnect is not shown as idle.
    assert_eq!(rows[3].secondary, "Connecting…");
    assert_eq!(rows[4].secondary, "Not paired");
    assert_eq!(
        select_key(&mut ui, &mut m, "bt_device:/bt/new"),
        Effect::BluetoothDevice {
            path: "/bt/new".into(),
            operation: "pair".into()
        }
    );
}

#[test]
fn maintenance_actions_are_confirmed_and_explain_consequences() {
    let mut ui = radios();
    for (key, effect) in [
        ("confirm:reset_settings", Effect::ResetSettings),
        ("confirm:forget_wifi", Effect::ForgetAllWifi),
        ("confirm:forget_bluetooth", Effect::ForgetAllBluetooth),
        ("confirm:rebuild_library", Effect::RebuildLibrary),
        ("confirm:clear_cache", Effect::ClearCache),
    ] {
        let mut m = app(Screen::Maintenance);
        assert_eq!(select_key(&mut ui, &mut m, key), Effect::None);
        let (title, body) = ui.modal_copy(&m);
        assert!(title.ends_with('?') && body.len() > 20, "{key}");
        assert_eq!(m.navigation.modal_focus, 0);
        ui.model_action(&mut m, Action::WheelClockwise(1));
        assert_eq!(ui.model_action(&mut m, Action::Select), effect, "{key}");
    }
}

#[test]
fn update_page_follows_typed_state_and_capability() {
    let mut ui = radios();
    let mut m = software_update();
    assert_eq!(
        select_key(&mut ui, &mut m, "task:update_check"),
        Effect::Platform(PlatformTask::UpdateCheck)
    );
    // One step (Beta 7.1): Update Now downloads, checks and installs.
    m.platform.snapshot.update = UpdateState {
        phase: UpdatePhase::Available {
            version: "1.0.0-beta.8".into(),
        },
        can_download: true,
        offered_sequence: Some(19900),
        ..Default::default()
    };
    m.platform.battery.charging = reborn_core::platform::ChargingState::OnBattery;
    m.platform.battery.percent = Some(30);
    assert_eq!(select_key(&mut ui, &mut m, "update_now"), Effect::None);
    assert!(
        !ui.update_run,
        "too little charge: asked before the download"
    );
    m.platform.battery.percent = Some(80);
    assert_eq!(
        select_key(&mut ui, &mut m, "update_now"),
        // Only the release the page showed (Y2Reborn #192).
        Effect::Platform(PlatformTask::UpdateStage(Some(19900)))
    );
    assert!(ui.update_run);
    // The update owns the screen; Select is Cancel while it downloads.
    m.platform.busy = Some(PlatformTask::UpdateStage(None));
    assert_eq!(ui.model_action(&mut m, Action::Back), Effect::None);
    assert_eq!(ui.model_action(&mut m, Action::Home), Effect::None);
    assert_eq!(m.screen, Screen::Update);
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::CancelDownload
    );
    let shown = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(
        shown.contains("Downloading") && shown.contains("Cancel"),
        "{shown}"
    );
    m.platform.download = Some(reborn_core::platform::DownloadLive {
        verifying: true,
        ..Default::default()
    });
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert!(!drawn_text(&ui.draw(&m, &m.library.tracks, false)).contains("Cancel"));
    // Install Now, for a package downloaded earlier, needs no confirmation.
    ui.update_run = false;
    m.platform.busy = None;
    m.platform.download = None;
    m.platform.snapshot.update = UpdateState {
        phase: UpdatePhase::ReadyToInstall,
        can_install: true,
        can_cancel: true,
        ..Default::default()
    };
    assert_eq!(
        select_key(&mut ui, &mut m, "update_install"),
        Effect::Platform(PlatformTask::UpdateApply)
    );
    // While installing, only wake and volume are accepted.
    m.platform.busy = Some(PlatformTask::UpdateApply);
    assert_eq!(ui.model_action(&mut m, Action::Back), Effect::None);
    assert_eq!(m.screen, Screen::Update);
    // Without the capability there is no dead check button.
    let mut m = software_update();
    m.platform.snapshot.enabled.clear();
    let page = pages::page(&ui, &m, &m.library.tracks);
    assert!(!page
        .rows
        .iter()
        .any(|r| r.key.starts_with("task:update") || r.key.starts_with("update_")));
    assert!(page.hero.unwrap().title.contains("Computer"));
}

#[test]
fn full_system_update_wording_and_versions() {
    let ui = radios();
    let mut m = software_update();
    m.platform.snapshot.update = UpdateState {
        phase: UpdatePhase::ReadyToInstall,
        can_install: true,
        ..Default::default()
    };
    let page = pages::page(&ui, &m, &m.library.tracks);
    assert!(page.hero.unwrap().body.contains("restarts"));
    // The page names the version downloaded (Y2Reborn #192).
    m.platform.snapshot.update.queued_version = Some("1.0.0-beta.9.3.43".into());
    let page = pages::page(&ui, &m, &m.library.tracks);
    let body = page.hero.unwrap().body;
    assert!(
        body.contains("Version 1.0 Beta 9.3.43 is downloaded"),
        "{body}"
    );
    // One step (Beta 7.1): no second confirmation.
    assert!(page
        .rows
        .iter()
        .any(|r| r.label == "Install Now" && r.key == "update_install"));
    m.platform.snapshot.update.phase = UpdatePhase::Failed(UpdateProblem::NotEnoughSpace);
    m.platform.snapshot.update.space_needed_mb = Some(281);
    let page = pages::page(&ui, &m, &m.library.tracks);
    assert!(page.hero.unwrap().body.contains("281 MB"));
    m.platform.snapshot.update.phase = UpdatePhase::Restoring;
    let page = pages::page(&ui, &m, &m.library.tracks);
    assert!(page.hero.unwrap().title.contains("Previous"));
    m.platform.snapshot.update.phase = UpdatePhase::Failed(UpdateProblem::NeedsCharge);
    let page = pages::page(&ui, &m, &m.library.tracks);
    assert!(page.hero.unwrap().title.contains("Charger"));
    // Y2Linux 49: Wi-Fi and Bluetooth say how to supply the radio firmware.
    for (screen, title) in [
        (Screen::Wifi, "Wi-Fi Needs"),
        (Screen::Bluetooth, "Bluetooth Needs"),
    ] {
        let mut f = app(screen);
        f.platform.snapshot.radio_firmware = reborn_core::platform::RadioFirmware::Missing;
        let hero = pages::page(&ui, &f, &f.library.tracks).hero.unwrap();
        assert!(
            hero.title.starts_with(title) && hero.body.contains("system.img"),
            "{}",
            hero.title
        );
        f.platform.snapshot.radio_firmware = reborn_core::platform::RadioFirmware::Ready;
        assert!(!pages::page(&ui, &f, &f.library.tracks)
            .hero
            .is_some_and(|h| h.title.contains("Firmware")));
    }
    // OTA-48: the live record wins while the download task runs.
    m.platform.busy = Some(reborn_core::PlatformTask::UpdateStage(None));
    m.platform.download = Some(reborn_core::platform::DownloadLive {
        verifying: true,
        bytes_done: 1,
        bytes_total: 1,
        check_percent: Some(63),
        ..Default::default()
    });
    assert!(pages::page(&ui, &m, &m.library.tracks)
        .hero
        .unwrap()
        .title
        .ends_with("63%"));
    assert_eq!(pages::update_summary(&m), "Checking · 63%");
    m.platform.busy = None;
    m.platform.download = None;
    m.platform.snapshot.update.phase = UpdatePhase::Downloading;
    // Before the first live record (the platform writes it from the first bytes on).
    assert_eq!(
        pages::page(&ui, &m, &m.library.tracks).hero.unwrap().title,
        "Downloading Update…"
    );
    assert_eq!(pages::update_summary(&m), "Downloading…");
    assert_eq!(
        pages::short_version("1.0.0-platform-v1-power-final-candidate.35"),
        "1.0.0 (35)"
    );
    assert_eq!(pages::short_version("1.0.0-beta.1"), "1.0 Beta 1");
    assert_eq!(pages::short_version("1.0.0-beta.4"), "1.0 Beta 4");
    assert_eq!(pages::short_version("1.0.0-beta.6.3"), "1.0 Beta 6.3");
    assert_eq!(pages::short_version("1.0.0"), "1.0");
    assert_eq!(pages::short_version("1.2.1"), "1.2.1");
    assert_eq!(pages::short_version("1.2"), "1.2");
}

#[test]
fn shutdown_locks_navigation_but_keeps_volume() {
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    m.platform.shutting_down = Some(reborn_core::platform::ShutdownIntent {
        id: "x".into(),
        restart: false,
        low_battery: false,
    });
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(ui.model_action(&mut m, Action::PowerHold), Effect::None);
    assert!(
        ui.power_hold.is_none(),
        "no turn-off hold while shutting down"
    );
    assert_eq!(
        ui.model_action(&mut m, Action::VolumeDown),
        Effect::AdjustVolume(-2)
    );
}

#[test]
fn empty_library_and_queue_offer_one_recovery_action() {
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    m.library.tracks.clear();
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::ScanLibrary);
    let draw = ui.draw(&m, &[], false);
    assert_eq!(focus_target_count(&draw), 1);
    m.library.scanning = true;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    let mut m = app(Screen::Queue);
    m.queue.clear();
    m.queue_entry_ids.clear();
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Home);
}

#[test]
fn select_on_an_empty_list_scans_only_where_it_offers_to() {
    let mut ui = radios();
    // Nothing played yet: no button, and nothing a scan would find.
    let mut m = app(Screen::Tracks);
    m.navigation.filter = crate::play_options::RECENTLY_PLAYED.into();
    assert_eq!(ui.rows(&m, &m.library.tracks).len(), 0);
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    // No storage to read: no button either.
    let mut m = app(Screen::Albums);
    m.library.tracks.clear();
    let sources = std::mem::take(&mut m.sources);
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    // A scan that did not finish offers Scan for Music again.
    m.sources = sources;
    m.library.error = Some("x".into());
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::ScanLibrary);
}

#[test]
fn filtered_track_context_actions_stay_on_the_selected_track() {
    let mut tracks = library();
    tracks[0].album = "Other".into();
    for (screen, filter, row) in [
        (
            Screen::Album,
            "album:Élodie · Μουσική · Музыка · 音楽\u{1f}Album 0",
            3,
        ),
        (Screen::Tracks, "", 4),
    ] {
        for (menu, expected) in [(0, Effect::PlayNext(2)), (1, Effect::AddToQueue(2))] {
            let mut ui = radios();
            let mut m = app(screen);
            m.library.tracks = tracks.clone();
            m.navigation.filter = filter.into();
            m.navigation.focus = row;
            ui.model_action(&mut m, Action::ContextMenu);
            assert_eq!(m.navigation.modal, Some(Modal::ContextMenu), "{screen:?}");
            m.navigation.modal_focus = menu;
            assert_eq!(
                ui.model_action(&mut m, Action::Select),
                expected,
                "{screen:?}"
            );
        }
    }
}

#[test]
fn queue_context_follows_its_occurrence_and_closes_when_it_vanishes() {
    let mut ui = radios();
    let mut m = app(Screen::Queue);
    // Up Next: the song playing, the "Next from" heading, then queue index
    // 1 onwards: row 4 is queue index 3.
    m.navigation.focus = 4;
    ui.model_action(&mut m, Action::ContextMenu);
    let id = m.navigation.context_key.clone().unwrap();
    m.queue.swap(3, 4);
    m.queue_entry_ids.swap(3, 4);
    // Play Next, Add to Queue, Move, Remove from Queue: the entry where it is now.
    m.navigation.modal_focus = 3;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::QueueRemove(4)
    );
    m.navigation.modal = Some(Modal::ContextMenu);
    m.navigation.context_key = Some(id);
    m.queue.truncate(2);
    m.queue_entry_ids.truncate(2);
    ui.normalize(&mut m, &[]);
    assert_eq!(m.navigation.modal, None);
}

#[test]
fn long_and_unicode_text_is_bounded_on_every_surface() {
    let mut ui = radios();
    let long = "Ein sehr langer Titel — 夜の静けさ — Северный свет — ".repeat(8);
    ui.wifi.networks[1].ssid = long.clone();
    ui.bluetooth.devices[0].name = long.clone();
    for screen in [
        Screen::NowPlaying,
        Screen::Wifi,
        Screen::Bluetooth,
        Screen::Tracks,
    ] {
        let mut m = app(screen);
        m.queue[0].title = long.clone();
        m.queue[0].artist = long.clone();
        m.queue[0].album = long.clone();
        m.library.tracks[0].title = long.clone();
        for q in ui.draw(&m, &m.library.tracks, false) {
            if matches!(q.tex, reborn_graphics::Tex::Font(_)) {
                assert!(
                    q.x + q.w <= 482.,
                    "{screen:?} glyph beyond the panel at {}",
                    q.x
                );
            }
        }
    }
}

/// The Storage fixture: nine 100 MB songs inside, and on the card four 10 GB hour-long songs, a
/// two-part book (4 GB, 10 h) and a film (3.4 GB); the card holds 84 GB of its 128 GB.
fn storage_with_a_card() -> AppModel {
    let mut m = app(Screen::Storage);
    for t in &mut m.library.tracks {
        t.size = 100_000_000;
    }
    let sd = |path: &str, size: u64, ms: u64, codec: &str, book: bool| Track {
        source_id: "sd".into(),
        path: path.into(),
        filename: path.rsplit('/').next().unwrap_or_default().into(),
        size,
        duration_ms: ms,
        codec: codec.into(),
        book,
        online: true,
        ..Default::default()
    };
    for i in 0..4 {
        m.library.tracks.push(sd(
            &format!("/media/sd/Music/A/B/{i}.flac"),
            10_000_000_000,
            3_600_000,
            "flac",
            false,
        ));
    }
    for part in 1..=2 {
        m.library.tracks.push(sd(
            &format!("/media/sd/Audiobooks/Dune/{part}.mp3"),
            2_000_000_000,
            18_000_000,
            "mp3",
            true,
        ));
    }
    m.library.tracks.push(sd(
        "/media/sd/Videos/film.mp4",
        3_400_000_000,
        5_000_000,
        "h264/aac",
        false,
    ));
    m.sources.push(Source {
        id: "sd".into(),
        kind: reborn_core::MediaSource::SdCard("card".into()),
        root: "/media/sd".into(),
        online: true,
        mount: "sd".into(),
        mount_id: None,
    });
    m.platform.snapshot.storage.sd = SdCard::Ready(VolumeSpace {
        state: VolumeState::Ready,
        free_bytes: Some(44_000_000_000),
        total_bytes: Some(128_000_000_000),
    });
    m
}

#[test]
fn storage_splits_each_volume_by_what_fills_it() {
    let ui = radios();
    let mut m = storage_with_a_card();
    let tracks = m.library.tracks.clone();
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    for expected in [
        // The card: music, the book, the film, and the rest of the 84 GB used.
        "44.0 GB free",
        "40.0 GB",
        "4 songs · 4 h",
        "4.0 GB",
        "1 book · 10 h",
        "Audiobooks",
        "3.4 GB",
        "1 video",
        "36.6 GB",
        "84.0 GB used of 128 GB",
        // Inside: nine songs, nothing else but the rest of its 3.2 GB.
        "900 MB",
        "9 songs · 30 min",
        "2.3 GB",
        "3.2 GB used of 6.4 GB",
    ] {
        assert!(
            text.contains(expected),
            "{expected:?} missing from {text:?}"
        );
    }
    assert_eq!(
        text.matches("Audiobooks").count(),
        1,
        "only the card has books"
    );
    // A removed card takes its kinds off the screen with it.
    m.platform.snapshot.storage.sd = SdCard::Absent;
    m.sources[1].online = false;
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(text.contains("No SD card") && !text.contains("Audiobooks"));
}

#[test]
fn storage_with_both_volumes_and_two_actions_stays_on_the_screen() {
    let ui = radios();
    let mut m = storage_with_a_card();
    m.platform.snapshot.usb = UsbTransfer::Ready;
    m.platform.snapshot.storage.sd = SdCard::ReadOnly(VolumeSpace {
        state: VolumeState::Ready,
        free_bytes: Some(44_000_000_000),
        total_bytes: Some(128_000_000_000),
    });
    let tracks = m.library.tracks.clone();
    let quads = ui.draw(&m, &tracks, false);
    let text = drawn_text(&quads);
    assert!(text.contains("From a Computer") && text.contains("Repair SD Card"));
    let bottom = quads.iter().map(|q| q.y + q.h).fold(0., f32::max);
    assert!(bottom <= crate::theme::HEIGHT, "drawn to {bottom}");
}

#[test]
fn storage_with_three_or_four_actions_shows_the_focused_one_on_the_screen() {
    use reborn_core::platform::InternalSetup;
    let ui = radios();
    let mut m = storage_with_a_card();
    m.platform.snapshot.usb = UsbTransfer::Ready;
    m.platform.snapshot.storage.sd = SdCard::ReadOnly(VolumeSpace {
        state: VolumeState::Ready,
        free_bytes: Some(44_000_000_000),
        total_bytes: Some(128_000_000_000),
    });
    // A platform with the SD drive always lists its switch: a third action.
    m.platform.snapshot.sd_disk = Some(false);
    let tracks = m.library.tracks.clone();
    let waiting = InternalSetup::Waiting {
        files: 12,
        bytes: 3_000_000_000,
    };
    // Three actions; four with the old storage waiting; the same with a warning above them.
    for (setup, state, count) in [
        (InternalSetup::NotNeeded, VolumeState::Ready, 3),
        (waiting, VolumeState::Ready, 4),
        (InternalSetup::NotNeeded, VolumeState::AlmostFull, 3),
        (waiting, VolumeState::AlmostFull, 4),
    ] {
        m.platform.snapshot.internal_setup = setup;
        m.platform.snapshot.storage.internal.state = state;
        let labels: Vec<String> = ui.rows(&m, &tracks).into_iter().map(|r| r.label).collect();
        assert_eq!(labels.len(), count, "{labels:?}");
        for (focus, label) in labels.iter().enumerate() {
            m.navigation.focus = focus;
            let quads = ui.draw(&m, &tracks, false);
            let bottom = quads.iter().map(|q| q.y + q.h).fold(0., f32::max);
            let at = format!("{state:?} {count} actions, focus on {label:?}");
            assert!(bottom <= crate::theme::HEIGHT, "{at}: drawn to {bottom}");
            assert!(
                drawn_text(&quads).contains(label.as_str()),
                "{at}: not drawn"
            );
        }
    }
}

#[test]
fn storage_draws_its_warning_and_what_it_is_still_checking() {
    let ui = radios();
    let mut m = storage_with_a_card();
    let tracks = m.library.tracks.clone();
    let drawn = |m: &AppModel| drawn_text(&ui.draw(m, &tracks, false));
    for (state, title, body) in [
        (
            VolumeState::AlmostFull,
            "Storage Almost Full",
            "Remove some music",
        ),
        (
            VolumeState::LowSpace,
            "Storage Running Low",
            "when convenient",
        ),
        (
            VolumeState::ReadOnly,
            "Storage Problem",
            "Internal storage can't be written",
        ),
        (
            VolumeState::Error,
            "Storage Problem",
            "Internal storage can't be written",
        ),
    ] {
        m.platform.snapshot.storage.internal.state = state;
        let text = drawn(&m);
        assert!(
            text.contains(title) && text.contains(body),
            "{state:?}: {text}"
        );
        // The volumes stay on the page under it.
        assert!(text.contains("Internal Storage") && text.contains("40.0 GB"));
    }
    m.platform.snapshot.storage.internal.state = VolumeState::Ready;
    // An SD card the platform has not reported yet is being checked, not missing.
    m.platform.snapshot.storage.sd = SdCard::Unknown;
    let text = drawn(&m);
    assert!(
        text.contains("Checking") && !text.contains("No SD card"),
        "{text}"
    );
    // Before the platform's first answer nothing is known of either volume.
    m.platform.snapshot.observed = false;
    let text = drawn(&m);
    assert!(
        text.contains("Checking Storage") && !text.contains("No SD card"),
        "{text}"
    );
}

#[test]
fn storage_battery_and_pc_transfer_present_user_states() {
    let ui = radios();
    let mut m = app(Screen::Storage);
    let text = visible_text(&ui, &m);
    assert!(text.contains("3.2 GB free of 6.4 GB") && text.contains("No SD card"));
    m.platform.snapshot.storage.internal.state = VolumeState::AlmostFull;
    assert!(visible_text(&ui, &m).contains("Storage Almost Full"));
    m.platform.snapshot.storage.sd = SdCard::Error;
    assert!(visible_text(&ui, &m).contains("SD card error"));
    // Issue #44: a card refused by its check says so, not "No SD card".
    m.platform.snapshot.storage.sd = SdCard::NeedsRepair;
    let text = visible_text(&ui, &m);
    assert!(text.contains("Check it on a computer") && !text.contains("No SD card"));
    // Lent to the computer as a USB stick: there, not missing.
    m.platform.snapshot.storage.sd = SdCard::OnComputer;
    let text = visible_text(&ui, &m);
    assert!(text.contains("On the computer · Eject it there") && !text.contains("No SD card"));
    let drawn = drawn_text(&ui.draw(&m, &m.library.tracks.clone(), false));
    assert!(
        drawn.contains("On the computer") && !drawn.contains("No SD card"),
        "{drawn}"
    );

    let mut m = app(Screen::Battery);
    m.platform.battery.level = LowBattery::Critical;
    assert!(visible_text(&ui, &m).contains("Battery Critically Low"));

    let mut m = app(Screen::PcTransfer);
    assert!(visible_text(&ui, &m).contains("Connect Y2 to a computer"));
    m.platform.snapshot.usb = UsbTransfer::Ready;
    assert!(visible_text(&ui, &m).contains("USB File Transfer"));
    m.platform.snapshot.usb = UsbTransfer::Copying;
    assert!(visible_text(&ui, &m).contains("Keep the cable connected"));
    m.platform.snapshot.usb = UsbTransfer::Developer;
    assert!(visible_text(&ui, &m).contains("Advanced USB Transfer"));
    m.platform.snapshot.usb = UsbTransfer::Error;
    assert!(visible_text(&ui, &m).contains("Reconnect the USB cable"));
}

#[test]
fn boot_and_shutdown_frames_are_dark_and_end_black() {
    let boot = boot_screen(0., "Starting system");
    assert_eq!(boot[0].color, theme::color::BG);
    assert_eq!(focus_target_count(&boot), 0);
    let ui_frame = radios().draw(&app(Screen::Home), &library(), false);
    for low in [false, true] {
        let plan = shutdown_plan(low);
        for frame in 0..plan.frames {
            let quads = shutdown_frame(&ui_frame, frame, closing_label(false, low), plan);
            assert!(quads
                .iter()
                .all(|q| q.color & 0xFF != 0 || q.tex != reborn_graphics::Tex::Solid));
        }
    }
    let plan = shutdown_plan(false);
    let last = shutdown_frame(
        &ui_frame,
        plan.frames - 1,
        closing_label(false, false),
        plan,
    );
    assert!(
        drawn_text(&last).is_empty(),
        "the last frames carry no text"
    );
    assert_eq!(black_frame()[0].color, theme::color::BLACK);
    let halfway = boot_transition(ui_frame, 0.5);
    assert!(drawn_text(&halfway).contains("reborn"));
}

#[test]
fn only_preferences_and_session_survive_serialization() {
    let mut m = app(Screen::Albums);
    m.settings.brightness = 40;
    m.platform.busy = Some(PlatformTask::Health);
    let path = std::env::temp_dir().join(format!("reborn-ui-v2-{}.json", std::process::id()));
    m.checkpoint(&path).unwrap();
    let restored = AppModel::restore(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(restored.screen, Screen::Home);
    assert_eq!(restored.settings.brightness, 40);
    assert!(restored.platform.busy.is_none());
    assert_eq!(restored.playback, PlaybackState::Paused);
    let _ = PathBuf::new();
}

#[test]
fn custom_equalizer_edits_one_db_per_detent_and_only_applies_on_select() {
    let mut ui = radios();
    let mut m = app(Screen::Equalizer);
    // Presets first, then Custom (the five bands) and Headphone Profile.
    assert_eq!(ui.rows(&m, &m.library.tracks).len(), 6);
    select_key(&mut ui, &mut m, "eq_custom");
    assert_eq!(m.navigation.filter, "custom");
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 6);
    m.navigation.focus = 0;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::EqBand(0)));
    assert_eq!(m.navigation.modal_focus, 12);
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(8)),
        Effect::None
    );
    assert_eq!(m.navigation.modal_focus, 13);
    assert_eq!(
        ui.model_action(&mut m, Action::WheelCounterClockwise(8)),
        Effect::None
    );
    assert_eq!(m.navigation.modal_focus, 12);
    assert!(
        m.settings.eq_bands.is_empty(),
        "preview must not alter DSP or persisted state"
    );
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::SetEqBandGain {
            index: 0,
            gain_db: 0
        }
    );
    assert_eq!(m.navigation.modal, None);
    ui.model_action(&mut m, Action::Select);
    for _ in 0..40 {
        ui.model_action(&mut m, Action::WheelClockwise(5));
    }
    assert_eq!(m.navigation.modal_focus, 24);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        m.navigation.modal_focus, 24,
        "a dB scale never wraps around"
    );
    let quads = ui.draw(&m, &m.library.tracks, false);
    assert_eq!(focus_target_count(&quads), 1);
    for q in quads
        .iter()
        .filter(|q| matches!(q.tex, reborn_graphics::Tex::Font(_)))
    {
        assert!(q.y >= 0. && q.y + q.h <= 360., "EQ sheet overflow: {q:?}");
    }
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.navigation.modal, None);
    assert!(m.settings.eq_bands.is_empty());
}

#[test]
fn sleep_and_screen_off_are_distinct_product_actions_with_recoverable_refusal() {
    use reborn_core::platform::{SleepPhase, SleepProblem};
    let mut ui = radios();
    let mut m = app(Screen::Sleep);
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Platform(PlatformTask::SleepRequest)
    );
    m.platform.snapshot.sleep.phase = SleepPhase::SleepRefused;
    for (problem, wording) in [
        (SleepProblem::QualificationPending, "turned off the screen"),
        (SleepProblem::ChargerActive, "charger disconnected"),
        (SleepProblem::PlaybackActive, "Pause music"),
        (SleepProblem::ReceiverActive, "phone is connected"),
    ] {
        m.platform.snapshot.sleep.problem = Some(problem);
        assert!(visible_text(&ui, &m).contains(wording));
    }
    m.navigation.focus = 1;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::ScreenSleep);
    m.platform.snapshot.sleep.phase = SleepPhase::RestoreFailed;
    assert!(visible_text(&ui, &m).contains("Wake Needs Attention"));
    assert!(ui
        .rows(&m, &m.library.tracks)
        .iter()
        .any(|r| r.key == "confirm:power_off"));
}

#[test]
fn diagnostic_export_is_distinct_from_private_backup_and_soc_is_labelled() {
    let mut ui = radios();
    let mut m = app(Screen::Diagnostics);
    let rows = ui.rows(&m, &m.library.tracks);
    let index = rows
        .iter()
        .position(|r| r.key == "task:diagnostics_export")
        .unwrap();
    assert!(rows[index].secondary.contains("Redacted"));
    assert!(rows
        .iter()
        .any(|r| r.key == "task:export" && r.secondary.contains("Private")));
    m.navigation.focus = index;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Platform(PlatformTask::DiagnosticsExport)
    );
    ui.show_operation_result(&mut m);
    assert_eq!(m.screen, Screen::DiagnosticSection);
    assert_eq!(m.navigation.filter, "result");
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::Diagnostics);
    assert_eq!(m.navigation.focus, index);
    m.screen = Screen::Battery;
    assert!(visible_text(&ui, &m).contains("Estimated Charge"));
    m.platform.battery.estimated = false;
    assert!(!visible_text(&ui, &m).contains("Estimated"));
}

#[test]
fn ldac_controls_need_real_runtime_support_and_preference_is_not_actual() {
    use reborn_core::platform::{BluetoothQuality, LdacQuality};
    let mut ui = radios();
    let mut m = sound_quality();
    m.settings.codec_preference = CodecPreference::Ldac;
    ui.bluetooth.codec_choices = vec![CodecPreference::Sbc, CodecPreference::Ldac];
    assert!(!ui
        .rows(&m, &m.library.tracks)
        .iter()
        .any(|r| r.key == "ldac_quality"));
    m.platform.snapshot.bluetooth_quality = BluetoothQuality {
        ldac_supported: true,
        abr_supported: true,
        requested_quality: Some(LdacQuality::High),
        effective_quality: Some(LdacQuality::Standard),
        requested_abr: Some(true),
        effective_abr: Some(false),
        pending_restart: true,
        ..Default::default()
    };
    let rows = ui.rows(&m, &m.library.tracks);
    assert!(rows
        .iter()
        .any(|r| r.key == "codec_preference" && r.secondary == "LDAC"));
    m.navigation.focus = rows.iter().position(|r| r.key == "ldac_quality").unwrap();
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Platform(PlatformTask::LdacQuality(LdacQuality::Mobile))
    );
    m.navigation.focus = rows.iter().position(|r| r.key == "ldac_abr").unwrap();
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Platform(PlatformTask::LdacAbr(false))
    );
}

#[test]
fn aac_headphones_get_quality_and_auto_rate_rows() {
    use reborn_core::platform::{AacQuality, BluetoothQuality};
    let mut ui = radios();
    let mut m = sound_quality();
    ui.bluetooth.codec_choices = vec![CodecPreference::Sbc, CodecPreference::Aac];
    // No rows until the platform reports AAC settings.
    assert!(!ui
        .rows(&m, &m.library.tracks)
        .iter()
        .any(|r| r.key == "aac_quality" || r.key == "aac_abr"));
    m.platform.snapshot.bluetooth_quality = BluetoothQuality {
        aac_supported: true,
        requested_aac: Some(AacQuality::High),
        aac_abr_supported: true,
        requested_aac_abr: Some(true),
        ..Default::default()
    };
    let rows = ui.rows(&m, &m.library.tracks);
    assert!(rows
        .iter()
        .any(|r| r.key == "aac_quality" && r.secondary == "High · up to 256 kbps"));
    assert!(!rows.iter().any(|r| r.key == "ldac_quality"));
    assert_eq!(
        select_key(&mut ui, &mut m, "aac_quality"),
        Effect::Platform(PlatformTask::AacQuality(AacQuality::Standard))
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "aac_abr"),
        Effect::Platform(PlatformTask::AacAbr(false))
    );
}

#[test]
fn sbc_only_peer_gets_auto_rate_and_no_quality_row() {
    use reborn_core::platform::BluetoothQuality;
    let mut ui = radios();
    let mut m = sound_quality();
    ui.bluetooth.codec_choices.clear();
    ui.bluetooth.sbc_quality_available = true;
    m.platform.snapshot.bluetooth_quality = BluetoothQuality::default();
    // SBC XQ is gone (Y2Reborn #123): no picker, no quality row.
    assert!(!ui
        .rows(&m, &m.library.tracks)
        .iter()
        .any(|r| r.key == "codec_preference" || r.key == "sbc_quality"));
    // Y2Linux #99: SBC's auto rate, once the platform reports it.
    assert!(!ui
        .rows(&m, &m.library.tracks)
        .iter()
        .any(|r| r.key == "sbc_abr"));
    m.platform.snapshot.bluetooth_quality.sbc_abr_supported = true;
    m.platform.snapshot.bluetooth_quality.requested_sbc_abr = Some(false);
    let rows = ui.rows(&m, &m.library.tracks);
    assert!(
        rows.iter()
            .any(|r| r.key == "sbc_abr" && r.secondary == "Off"),
        "{rows:?}"
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "sbc_abr"),
        Effect::Platform(PlatformTask::SbcAbr(true))
    );
}

#[test]
fn wheel_keeps_selection_visible_at_both_ends_of_realistic_library_sizes() {
    for count in [10, 100, 1_000, 10_000] {
        let mut ui = Ui::default();
        let mut m = app(Screen::Tracks);
        m.library.tracks = (0..count)
            .map(|i| Track {
                id: i as i64,
                title: format!("{i:05} — 夜の静けさ — long title"),
                source_id: "internal".into(),
                path: format!("/data/music/{i}.flac").into(),
                filename: format!("{i}.flac"),
                online: true,
                ..Default::default()
            })
            .collect();
        let visible = screens::visible_rows_for(Screen::Tracks);
        for _ in 0..(count / 4 + 12) {
            ui.model_action(&mut m, Action::WheelClockwise(4));
            // Play All and Shuffle All above the songs.
            assert!(m.navigation.focus < count + 2);
            assert!(m.navigation.focus >= m.navigation.scroll);
            assert!(m.navigation.focus < m.navigation.scroll + visible);
        }
        // Short lists deliberately ignore acceleration: finish with slow detents.
        for _ in 0..count.min(40) {
            ui.model_action(&mut m, Action::WheelClockwise(1));
        }
        assert_eq!(m.navigation.focus, count + 1);
        assert_eq!(
            focus_target_count(&ui.draw(&m, &m.library.tracks, false)),
            1
        );
        let before = m.navigation.focus;
        // Once the fast-scroll letter is gone (#30: it lingers 700 ms).
        ui.fast_scroll_until = None;
        ui.model_action(&mut m, Action::WheelCounterClockwise(1));
        assert_eq!(
            m.navigation.focus,
            before - 1,
            "first reversed detent is precise"
        );
        for _ in 0..count {
            // Each step at least the letter pace after the last (LETTER_PACE).
            ui.letter_step_at = None;
            ui.model_action(&mut m, Action::WheelCounterClockwise(4));
        }
        assert_eq!((m.navigation.focus, m.navigation.scroll), (0, 0));
        assert_eq!(
            focus_target_count(&ui.draw(&m, &m.library.tracks, false)),
            1
        );
    }
}

#[test]
fn power_short_sleeps_when_paused_and_blanks_during_playback() {
    let mut ui = radios();
    let mut m = app(Screen::Home);
    m.playback = reborn_core::PlaybackState::Paused;
    assert_eq!(
        ui.model_action(&mut m, Action::PowerShort),
        Effect::Platform(PlatformTask::SleepRequest)
    );
    assert_eq!(
        m.screen,
        Screen::Home,
        "a wake returns where the person was"
    );
    for state in [
        reborn_core::PlaybackState::Playing,
        reborn_core::PlaybackState::Buffering,
    ] {
        m.playback = state;
        assert_eq!(
            ui.model_action(&mut m, Action::PowerShort),
            Effect::ScreenSleep
        );
    }
    ui.model_action(&mut m, Action::PowerHold);
    assert_eq!(
        m.navigation.modal,
        Some(Modal::QuickMenu),
        "a hold opens the Quick Menu (Y2Linux #85)"
    );
    assert!(ui.power_hold.is_some());
}

#[test]
fn now_playing_shows_icons_only_for_options_that_differ_from_the_default_and_never_a_volume_number()
{
    use reborn_graphics::Tex;
    let ui = radios();
    let mut m = app(Screen::NowPlaying);
    m.settings.volume = 77;
    m.settings.gapless_enabled = false;
    let icons = |m: &AppModel| -> usize {
        ui.draw(m, &m.library.tracks, false)
            .iter()
            .filter(|q| {
                q.tex == Tex::Mask
                    && [
                        maskdata::SHUFFLE,
                        maskdata::REPEAT,
                        maskdata::REPEAT_ONE,
                        maskdata::GAPLESS,
                        maskdata::EQ,
                        maskdata::NORM,
                    ]
                    .contains(&q.src)
            })
            .count()
    };
    assert_eq!(icons(&m), 0, "all options off: no icons");
    m.settings.shuffle = true;
    m.settings.repeat = RepeatMode::Track;
    assert_eq!(icons(&m), 2);
    // Gapless is on by default: no icon for it.
    m.settings.gapless_enabled = true;
    m.settings.eq_enabled = true;
    m.settings.replay_gain = reborn_core::ReplayGainMode::Track;
    assert_eq!(icons(&m), 4);
    let text = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(
        !text.contains("77") && !text.to_lowercase().contains("vol"),
        "{text}"
    );
}

#[test]
fn now_playing_shows_the_eq_icon_while_a_headphone_profile_plays() {
    let ui = radios();
    let mut m = app(Screen::NowPlaying);
    let eq = |m: &AppModel| {
        ui.draw(m, &m.library.tracks, false)
            .iter()
            .filter(|q| q.tex == reborn_graphics::Tex::Mask && q.src == maskdata::EQ)
            .count()
    };
    assert_eq!(eq(&m), 0);
    // An imported profile is on with the five bands off; playback filters the sound by it.
    let profile = "Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\n";
    m.settings.eq_profile = Some(reborn_core::eq::parse("HD 650", profile).unwrap());
    m.settings.eq_profile_on = true;
    assert!(!m.settings.eq_enabled && m.settings.active_eq().is_some());
    assert_eq!(eq(&m), 1);
}

#[test]
fn volume_is_a_bare_line_that_fades_and_carries_no_text() {
    use reborn_graphics::Tex;
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    m.settings.volume = 64;
    let plain = ui.draw(&m, &m.library.tracks, false).len();
    ui.show_volume();
    assert!(ui.volume_visibility() > 0.99);
    let shown = ui.draw(&m, &m.library.tracks, false);
    assert!(shown.len() > plain, "the line is drawn on any screen");
    assert!(!drawn_text(&shown).contains("64"));
    // The line is thin, near the right edge, and rises with the volume.
    let line: Vec<_> = shown
        .iter()
        .filter(|q| q.tex == Tex::Solid && q.w <= 4. && q.x > 440. && q.h > 20.)
        .collect();
    assert!(!line.is_empty());
    ui.volume_until = Some(Instant::now() - Duration::from_millis(1));
    assert_eq!(ui.volume_visibility(), 0.);
    assert!(ui.expire_notice());
    assert_eq!(ui.draw(&m, &m.library.tracks, false).len(), plain);
}

#[test]
fn covers_are_requested_while_missing_and_drawn_once_resident() {
    use reborn_graphics::Tex;
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    for t in &mut m.library.tracks {
        t.artwork = true;
    }
    let tracks = m.library.tracks.clone();
    let quads = ui.draw(&m, &tracks, false);
    assert!(!quads.iter().any(|q| matches!(q.tex, Tex::Thumb(_))));
    let wanted = ui.take_wanted_thumbs();
    assert!(!wanted.is_empty() && wanted.len() <= 64);
    let keys: Vec<u64> = tracks.iter().map(art_key).collect();
    assert!(wanted
        .iter()
        .all(|(key, index)| keys.contains(key) && *index < tracks.len()));
    // Tracks of one album share one cover.
    assert_eq!(art_key(&tracks[0]), art_key(&tracks[1]));
    assert_ne!(art_key(&tracks[0]), art_key(&tracks[3]));
    // Songs without an album, even of one folder and artist, keep their own (#43).
    let loose = |name: &str| Track {
        path: format!("/music/Singles/{name}.mp3").into(),
        artist: "Artist".into(),
        album_artist: "Artist".into(),
        ..Default::default()
    };
    assert_ne!(art_key(&loose("One")), art_key(&loose("Two")));
    assert_eq!(art_key(&loose("One")), art_key(&loose("One")));
    ui.set_resident_thumbs(keys);
    let quads = ui.draw(&m, &tracks, false);
    assert!(quads.iter().any(|q| matches!(q.tex, Tex::Thumb(_))));
    assert!(ui.take_wanted_thumbs().is_empty());
}

#[test]
fn the_artist_page_asks_for_the_covers_beside_the_three_it_shows() {
    let tracks: Vec<Track> = (0..12)
        .map(|n| Track {
            id: n,
            source_id: "internal".into(),
            path: format!("/data/music/Album {n}/1.flac").into(),
            title: format!("Song {n}"),
            artist: "Band".into(),
            album: format!("Album {n}"),
            album_artist: "Band".into(),
            duration_ms: 180_000,
            online: true,
            artwork: true,
            year: 2000 + n as u16,
            ..Default::default()
        })
        .collect();
    let key = |album: usize| art_key(&tracks[album]);
    let wanted = |ui: &Ui, m: &AppModel| {
        ui.draw(m, &tracks, false);
        ui.take_wanted_thumbs()
            .into_iter()
            .map(|(key, _)| key)
            .collect::<Vec<_>>()
    };
    let mut ui = radios();
    let mut m = app(Screen::Artist);
    m.navigation.filter = "artist:Band".into();
    // Focus on the first album: it and the two after it are shown, three more are asked for.
    m.navigation.focus = 2;
    assert_eq!(
        wanted(&ui, &m),
        (0..=5).map(key).collect::<Vec<_>>(),
        "shown covers first, then the ones the wheel reaches next"
    );
    // Further along, what is resident is not asked for again; the ones ahead are.
    ui.set_resident_thumbs((0..=5).map(key));
    m.navigation.focus = 7;
    assert_eq!(wanted(&ui, &m), (6..=10).map(key).collect::<Vec<_>>());
    ui.set_resident_thumbs((0..12).map(key));
    assert!(wanted(&ui, &m).is_empty());
}

#[test]
fn album_page_plays_and_shuffles_and_artist_page_lists_albums() {
    let mut ui = radios();
    let mut m = app(Screen::Album);
    m.navigation.filter = "album:Élodie · Μουσική · Музыка · 音楽\u{1f}Album 0".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[0].key, "play:collection");
    assert_eq!(rows[1].key, "shuffle:collection");
    assert!(matches!(
        select_key(&mut ui, &mut m, "shuffle:collection"),
        Effect::PlayCollection {
            shuffle: ShuffleMode::Songs,
            ..
        }
    ));
    let mut m = app(Screen::Artist);
    m.navigation.filter = "artist:Élodie · Μουσική · Музыка · 音楽".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[0].key, "play:collection");
    assert_eq!(rows[1].key, "shuffle:collection", "#245");
    let albums: Vec<_> = rows.iter().skip(2).collect();
    assert_eq!(albums.len(), 3, "one row per album, not per song");
    assert!(albums
        .iter()
        .all(|r| r.key.starts_with("album:") && r.art.is_some()));
    m.navigation.focus = 2;
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Album);
}

#[test]
fn controls_keep_one_accent_while_the_cover_colour_follows_the_song() {
    let mut ui = radios();
    assert_eq!(ui.accent(), theme::color::ACCENT);
    assert_eq!(ui.cover_accent(), theme::color::ACCENT);
    ui.accent = 0xFF965AFF;
    assert_eq!(ui.accent(), theme::color::ACCENT);
    assert_eq!(ui.cover_accent(), 0xFF965AFF);
}

#[test]
fn a_computer_connecting_shows_a_message_and_the_usb_symbol_but_never_blocks() {
    // Beta 7.3: no screen covers the player while a computer has the drives.
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    let tracks = m.library.tracks.clone();
    m.platform.snapshot.usb = UsbTransfer::Disconnected;
    ui.observe(&m);
    assert!(
        !ui.take_connect_tick(),
        "no tick for the state seen at start"
    );
    // The status bar's symbol (right side, visible); a message's own icon
    // sits in its pill in the middle, and the bar gives way under it.
    let usb_symbol = |q: &[reborn_graphics::Quad]| {
        q.iter()
            .any(|q| q.src == maskdata::USB && q.x > 300. && q.color & 0xFF != 0)
    };
    assert!(!usb_symbol(&ui.draw(&m, &tracks, false)));
    m.platform.snapshot.usb = UsbTransfer::Ready;
    ui.observe(&m);
    let frame = ui.draw(&m, &tracks, false);
    assert!(drawn_text(&frame).contains("Connected to a computer"));
    assert!(!usb_symbol(&frame), "the bar gives way to the message");
    // #28: one haptic tick with the message, taken once.
    assert!(ui.take_connect_tick());
    assert!(!ui.take_connect_tick());
    ui.observe(&m);
    assert!(!ui.take_connect_tick(), "still connected: no second tick");
    ui.notice.clear();
    assert!(usb_symbol(&ui.draw(&m, &tracks, false)));
    // Everything keeps working: the wheel moves, Back goes back.
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 1);
    let mut m2 = app(Screen::Home);
    m2.platform.snapshot.usb = UsbTransfer::Ready;
    ui.observe(&m2);
    m2.navigation.focus = 1;
    ui.model_action(&mut m2, Action::Select);
    assert_eq!(m2.screen, Screen::Music);
    // Copying says so; the symbol stays while the cable is in.
    m.platform.snapshot.usb = UsbTransfer::Copying;
    ui.observe(&m);
    let frame = ui.draw(&m, &tracks, false);
    assert!(drawn_text(&frame).contains("Copying files"));
    assert!(!ui.take_connect_tick(), "the same computer: no second tick");
    ui.notice.clear();
    assert!(usb_symbol(&ui.draw(&m, &tracks, false)));
    m.platform.snapshot.usb = UsbTransfer::Disconnected;
    ui.observe(&m);
    assert!(!usb_symbol(&ui.draw(&m, &tracks, false)));
    assert!(!ui.take_connect_tick(), "no tick when the cable leaves");
    // A computer that starts copying at once connected: one tick.
    m.platform.snapshot.usb = UsbTransfer::Copying;
    ui.observe(&m);
    assert!(ui.take_connect_tick());
}

#[test]
fn low_battery_raises_one_dialog_per_level_and_ok_acknowledges_it() {
    let mut ui = radios();
    let mut m = app(Screen::Home);
    ui.observe(&m);
    assert_eq!(ui.alert, None);
    m.platform.battery.level = LowBattery::Low;
    ui.observe(&m);
    assert_eq!(ui.alert, Some(Alert::BatteryLow));
    assert_eq!(
        focus_target_count(&ui.draw(&m, &m.library.tracks, false)),
        1
    );
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(ui.alert, None);
    ui.observe(&m);
    assert_eq!(ui.alert, None, "not raised again at the same level");
    m.platform.battery.level = LowBattery::Critical;
    ui.observe(&m);
    assert_eq!(
        ui.alert,
        Some(Alert::BatteryLow),
        "a worse level warns again"
    );
    ui.model_action(&mut m, Action::Back);
    m.platform.battery.level = LowBattery::Normal;
    ui.observe(&m);
    m.platform.battery.level = LowBattery::Low;
    ui.observe(&m);
    assert_eq!(ui.alert, Some(Alert::BatteryLow), "recharged and low again");
}

/// Y2Reborn #238: the critical banner stays only until its alert is dismissed (and while the
/// player shuts down); afterwards each lower percentage shows it briefly, so it no longer hides
/// the song's progress from 10 % down to 5 %.
#[test]
fn the_critical_battery_banner_leaves_once_its_alert_is_dismissed() {
    let mut ui = radios();
    let mut m = app(Screen::Home);
    m.platform.battery.percent = Some(9);
    m.platform.battery.level = LowBattery::Critical;
    ui.observe(&m);
    assert_eq!(ui.alert, Some(Alert::BatteryLow));
    assert_eq!(ui.battery_banner(&m).as_deref(), Some("Battery low · 9%"));
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.battery_banner(&m), None, "dismissed: the banner goes");
    ui.observe(&m);
    assert!(ui.notice.is_empty(), "nothing new at the same percentage");
    m.platform.battery.percent = Some(8);
    assert!(ui.observe(&m), "a lower percentage redraws");
    assert_eq!(ui.notice, "Battery low · 8%", "and shows briefly");
    assert!(ui.notice_until.is_some());
    m.platform.battery.level = LowBattery::ShuttingDown;
    assert_eq!(
        ui.battery_banner(&m).as_deref(),
        Some("Battery low · 8%"),
        "shutting down: it stays"
    );
}

#[test]
fn bluetooth_pairing_shows_progress_and_a_failure_offers_try_again() {
    let mut ui = radios();
    ui.bluetooth.devices.push(BluetoothDeviceView {
        path: "/bt/new".into(),
        address: "NN".into(),
        name: "New Speaker".into(),
        ..Default::default()
    });
    let mut m = app(Screen::Bluetooth);
    assert_eq!(
        select_key(&mut ui, &mut m, "bt_device:/bt/new"),
        Effect::BluetoothDevice {
            path: "/bt/new".into(),
            operation: "pair".into()
        }
    );
    assert_eq!(ui.bluetooth_busy(), Some(("New Speaker", "pair")));
    assert!(drawn_text(&ui.draw(&m, &m.library.tracks, false)).contains("Pairing with New Speaker"));
    ui.observe(&m);
    assert!(ui.alert.is_none(), "still waiting");
    // The request fails.
    ui.bluetooth.problem = Some("Couldn't complete that.".into());
    ui.bt_busy.as_mut().unwrap().3 = Instant::now() - Duration::from_secs(2);
    ui.observe(&m);
    assert!(matches!(ui.alert, Some(Alert::BluetoothFailed { .. })));
    assert!(ui.bluetooth_busy().is_none());
    assert!(drawn_text(&ui.draw(&m, &m.library.tracks, false)).contains("Couldn't Connect"));
    // Cancel is the first button; Try again repeats the same operation.
    assert_eq!(ui.alert_focus(), 1);
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert!(ui.alert.is_none());
    ui.alert = Some(Alert::BluetoothFailed {
        path: "/bt/new".into(),
        name: "New Speaker".into(),
        operation: "pair".into(),
    });
    ui.alert_focus = 1;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::BluetoothDevice {
            path: "/bt/new".into(),
            operation: "pair".into()
        }
    );
    assert_eq!(ui.bluetooth_busy(), Some(("New Speaker", "pair")));
}

#[test]
fn update_download_and_scanning_show_a_sweeping_ring_without_a_made_up_percentage() {
    let mut ui = radios();
    ui.spin_fixed = Some(0.3);
    let mut m = software_update();
    m.platform.snapshot.update.phase = UpdatePhase::Downloading;
    ui.observe(&m);
    let text = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(ui.animating(), "its frame shows the sweep");
    assert!(
        text.contains("Downloading Update") && text.contains("Connecting") && !text.contains('%'),
        "{text}"
    );
    // OTA-48: with the platform's live record, real numbers.
    m.platform.busy = Some(reborn_core::PlatformTask::UpdateStage(None));
    m.platform.download = Some(reborn_core::platform::DownloadLive {
        verifying: false,
        release: Some("1.0.0-beta.9.3.43".into()),
        bytes_done: 23_400_000,
        bytes_total: 58_700_000,
        speed_bytes_per_s: Some(3_250_000),
        seconds_left: Some(11),
        check_percent: None,
    });
    ui.observe(&m);
    assert!(ui.animating());
    let text = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    for want in [
        "39%",
        "23.4 of 58.7 MB",
        "3.2 MB/s",
        "About 10 seconds left",
        // Y2Reborn #192: the release downloading is named.
        "Downloading 1.0 Beta 9.3.43",
        // Beta 7.6: the step tracker instead of "STEP 1 OF 3".
        "Download",
        "Check",
        "Install",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
    let mut m = app(Screen::Albums);
    m.library.tracks.clear();
    m.library.scanning = true;
    ui.observe(&m);
    assert!(ui.animating());
    assert!(drawn_text(&ui.draw(&m, &[], false)).contains("Finding Your Music"));
    m.library.scanning = false;
    m.platform.snapshot.update.phase = UpdatePhase::UpToDate;
    ui.observe(&m);
    ui.volume_until = None;
    assert!(!ui.animating());
}

#[test]
fn a_scan_keeps_drawing_only_a_screen_that_shows_its_spinner() {
    // A scan after power-on can run for minutes. Home and the lists, with no spinner on them,
    // were drawn about 29 times a second all along; now only a frame with a ring asks for the
    // next one.
    let mut ui = radios();
    ui.clock_fixed = Some(1_791_798_060);
    let mut m = app(Screen::Home);
    ui.observe(&m);
    m.library.scanning = true;
    assert!(ui.observe(&m), "the scan starting is drawn");
    ui.draw(&m, &m.library.tracks, false);
    assert!(!ui.observe(&m), "nothing new to draw");
    assert!(!ui.animating(), "nothing on Home turns");
    // The empty library's page shows the scan's ring: it turns while the scan runs.
    m.screen = Screen::Albums;
    m.library.tracks.clear();
    ui.draw(&m, &[], false);
    assert!(!ui.observe(&m));
    assert!(ui.animating(), "the ring turns");
    m.library.scanning = false;
    assert!(ui.observe(&m), "the scan ending is drawn");
    assert!(!ui.animating());
}

#[test]
fn crossfade_gets_its_own_option_icon() {
    let ui = radios();
    let mut m = app(Screen::NowPlaying);
    m.settings.gapless_enabled = false;
    let count = |m: &AppModel| {
        ui.draw(m, &m.library.tracks, false)
            .iter()
            .filter(|q| q.src == maskdata::CROSSFADE)
            .count()
    };
    assert_eq!(count(&m), 0);
    m.settings.crossfade_ms = 6_000;
    assert_eq!(count(&m), 1);
}

#[test]
fn genres_open_their_albums_then_all_songs_or_one_album() {
    let ui = Ui::default();
    let mut m = app(Screen::Genres);
    // Albums 0 and 1 are Jazz, album 2 has no genre tag.
    for t in m.library.tracks.iter_mut() {
        t.genre = if t.id < 6 {
            "Jazz".into()
        } else {
            String::new()
        };
    }
    let tracks = m.library.tracks.clone();
    let genres = ui.rows(&m, &tracks);
    assert_eq!(
        genres.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(),
        ["Jazz", "No Genre"]
    );
    assert_eq!(genres[0].secondary, "2 albums · 6 songs");
    assert_eq!(genres[1].key, "genre:");
    assert_eq!(ui.library_counts(&m, &tracks)[3], 2);
    // Jazz -> its albums, headed by All Songs.
    let mut ui = ui;
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Albums, "genre:Jazz")
    );
    assert_eq!(screens::screen_title(&m), "Jazz");
    let albums = ui.rows(&m, &tracks);
    assert_eq!(
        albums.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(),
        ["All Songs", "Shuffle All", "Album 0", "Album 1"]
    );
    assert_eq!(albums[0].secondary, "6 songs");
    // All Songs -> the genre's six songs.
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Tracks, "genre:Jazz")
    );
    // Play All and Shuffle All, then the six songs.
    assert_eq!(ui.row_count(&m, &tracks), 8);
    // Back, then one album -> its page.
    ui.action(&mut m, &tracks, Action::Back);
    m.navigation.focus = 3;
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Album);
    // Opened from the genre: that genre's songs of it (#50).
    assert!(m.navigation.filter.ends_with("Album 1\u{1f}genre:Jazz"));
    // Back, then Shuffle -> the genre's six songs, shuffled.
    ui.action(&mut m, &tracks, Action::Back);
    m.navigation.focus = 1;
    match ui.action(&mut m, &tracks, Action::Select) {
        Effect::PlayCollection {
            members, shuffle, ..
        } => {
            assert_eq!(shuffle, ShuffleMode::Songs);
            assert_eq!(members.len(), 6);
            assert!(members.iter().all(|&i| tracks[i].genre == "Jazz"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn home_with_genres_fits_the_screen() {
    let ui = radios();
    let m = app(Screen::Home);
    for focus in 0..7 {
        let mut m = m.clone();
        m.navigation.focus = focus;
        let quads = ui.draw(&m, &m.library.tracks, false);
        // Every menu label ends above the bottom edge.
        assert!(
            quads
                .iter()
                .all(|q| q.y + q.h <= crate::theme::HEIGHT + 0.5),
            "focus {focus}"
        );
    }
}

/// Home with every Music list pinned: eleven places, more than a window shows.
fn full_home() -> AppModel {
    let mut m = app(Screen::Home);
    for key in ["artists", "albums", "tracks", "genres", "folders"] {
        m.settings.pin_home(key, true);
    }
    m
}

/// Home's menu column: the marker and the labels, not the cover card or the rail.
fn home_menu_quads(quads: &[reborn_graphics::Quad]) -> Vec<&reborn_graphics::Quad> {
    quads
        .iter()
        .filter(|q| q.x < 260. && q.y >= 50. && q.color & 0xFF != 0)
        .collect()
}

#[test]
fn home_rows_keep_their_places_when_another_is_chosen() {
    let ui = radios();
    for m in [app(Screen::Home), full_home()] {
        // Inside the first window nothing scrolls: only the two rows that change
        // their look may differ, however many places Home shows.
        for focus in 0..5 {
            let outside = |f: usize| -> Vec<_> {
                let mut m = m.clone();
                m.navigation.focus = f;
                let quads = ui.draw(&m, &m.library.tracks, false);
                home_menu_quads(&quads)
                    .into_iter()
                    .filter(|q| {
                        let row = ((q.y - 50.) / 44.).floor() as usize;
                        q.x > 30. && row != focus && row != focus + 1
                    })
                    .map(|q| (q.x, q.y, q.w, q.h, q.color))
                    .collect()
            };
            assert_eq!(outside(focus), outside(focus + 1), "focus {focus}");
        }
    }
}

#[test]
fn home_with_many_places_scrolls_and_its_marker_fits_its_row() {
    let ui = radios();
    let m = full_home();
    assert_eq!(ui.rows(&m, &m.library.tracks).len(), 11);
    for focus in 0..11 {
        let mut m = m.clone();
        m.navigation.focus = focus;
        let quads = ui.draw(&m, &m.library.tracks, false);
        assert!(quads.iter().all(|q| q.y + q.h <= 360.5), "focus {focus}");
        assert_eq!(crate::focus_target_count(&quads), 1, "focus {focus}");
        // The window follows the focus; the chosen row stands in its slot.
        let slot = 50. + (focus - (focus + 1).saturating_sub(6).min(focus)) as f32 * 44.;
        let marker: Vec<_> = quads
            .iter()
            .filter(|q| q.x >= 25.5 && q.x + q.w <= 30.5 && q.y >= 50.)
            .collect();
        let top = marker.iter().map(|q| q.y).fold(f32::MAX, f32::min);
        let bottom = marker.iter().map(|q| q.y + q.h).fold(f32::MIN, f32::max);
        assert!(
            top >= slot && bottom <= slot + 44.,
            "{focus}: {top}..{bottom}"
        );
        // The label (bright, at x 42) stands in the slot too, so the row does not grow.
        let label: Vec<_> = home_menu_quads(&quads)
            .into_iter()
            .filter(|q| q.x >= 40. && q.color == crate::theme::color::TEXT)
            .collect();
        assert!(!label.is_empty());
        assert!(label.iter().all(|q| q.y >= slot && q.y + q.h <= slot + 44.));
    }
    // No scroll bar: a list that goes on shows the next row, half faded out,
    // under the window's last. A list that ends (or fits) shows nothing there.
    let edge = 50. + 6. * 44.;
    let below = |m: &AppModel| {
        let quads = ui.draw(m, &m.library.tracks, false);
        assert!(quads
            .iter()
            .all(|q| q.x != crate::theme::WIDTH - 14. || q.y < 50.));
        let label = |q: &&reborn_graphics::Quad| q.x >= 40. && q.x < 260. && q.y >= edge;
        let veil = |q: &&reborn_graphics::Quad| q.x == 0. && q.y >= edge - 0.5 && q.w > 200.;
        (
            quads.iter().filter(label).count(),
            quads.iter().filter(veil).count(),
        )
    };
    let (text, veil) = below(&m);
    assert!(text > 0 && veil > 0, "{text} {veil}");
    let mut end = m.clone();
    end.navigation.focus = 10;
    assert_eq!(below(&end), (0, 0), "the last window has nothing below");
    let few = app(Screen::Home);
    assert!(ui.rows(&few, &few.library.tracks).len() <= 6);
    assert_eq!(below(&few), (0, 0));
}

#[test]
fn back_on_home_returns_to_its_top_and_stays_there() {
    let mut ui = radios();
    let mut m = full_home();
    // Far down a scrolled menu: Back goes to the first place, window and all.
    m.navigation.focus = 9;
    m.navigation.scroll = 4;
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::Home);
    assert_eq!((m.navigation.focus, m.navigation.scroll), (0, 0));
    // At the top already, Back changes nothing.
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::Home);
    assert_eq!((m.navigation.focus, m.navigation.scroll), (0, 0));
    // Coming back from a place still returns to where it was (not the top).
    m.navigation.focus = 3;
    ui.model_action(&mut m, Action::Select);
    assert_ne!(m.screen, Screen::Home);
    ui.model_action(&mut m, Action::Back);
    assert_eq!((m.screen, m.navigation.focus), (Screen::Home, 3));
}

#[test]
fn home_glides_the_marker_and_grows_the_label_in_place() {
    let mut ui = Ui {
        ui_motion: true,
        ..radios()
    };
    let mut m = app(Screen::Home);
    let tracks = m.library.tracks.clone();
    // Frames as the player draws them: a value eases a step per frame.
    let settle = |ui: &Ui, m: &AppModel| {
        for _ in 0..40 {
            ui.draw(m, &m.library.tracks, false);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        ui.draw(m, &m.library.tracks, false);
    };
    ui.draw(&m, &tracks, false);
    settle(&ui, &m);
    assert!(!ui.gliding(), "nothing moves at rest");
    let rest = ui.draw(&m, &tracks, false);
    // At rest the frame is the one without UI motion.
    let still = Ui {
        ui_motion: false,
        ..radios()
    };
    let plain = still.draw(&m, &tracks, false);
    let key = |q: &&reborn_graphics::Quad| (q.x, q.y, q.w, q.h, q.color);
    assert_eq!(
        home_menu_quads(&rest).iter().map(key).collect::<Vec<_>>(),
        home_menu_quads(&plain).iter().map(key).collect::<Vec<_>>()
    );

    let marker_y = |quads: &[reborn_graphics::Quad]| {
        quads
            .iter()
            .filter(|q| q.x >= 25.5 && q.x + q.w <= 30.5 && q.y >= 50.)
            .map(|q| q.y)
            .fold(f32::MAX, f32::min)
    };
    let before = marker_y(&rest);
    ui.model_action(&mut m, Action::NavigateDown);
    ui.draw(&m, &tracks, false);
    std::thread::sleep(std::time::Duration::from_millis(30));
    let during = ui.draw(&m, &tracks, false);
    assert!(ui.gliding());
    let at = marker_y(&during);
    assert!(at > before && at < before + 44., "{before} → {at}");
    // Both looks of the row being chosen show, each partly faded.
    let faded = home_menu_quads(&during)
        .into_iter()
        .filter(|q| q.x >= 40. && (q.y - 94.) >= 0. && (q.y - 94.) < 44. && q.color & 0xFF < 0xFF)
        .count();
    assert!(faded > 0, "the label grows in place");
    settle(&ui, &m);
    assert!(!ui.gliding());

    // Fewer places while rows were growing (a Home Menu edit) is no trouble.
    let mut many = full_home();
    many.navigation.focus = 10;
    ui.draw(&many, &tracks, false);
    let mut few = app(Screen::Home);
    few.navigation.focus = 5;
    ui.draw(&few, &tracks, false);
}

#[test]
fn albums_use_cover_flow_by_default_and_the_grid_by_setting() {
    let mut ui = radios();
    ui.motion_fixed = true;
    let mut m = app(Screen::Albums);
    let tracks = m.library.tracks.clone();
    let flow = ui.draw(&m, &tracks, false);
    // Cover Flow draws its covers as warped quads; the grid draws none.
    assert!(flow.iter().filter(|q| q.warp.is_some()).count() >= 2);
    assert_eq!(crate::focus_target_count(&flow), 1);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    let grid = ui.draw(&m, &tracks, false);
    assert!(grid.iter().all(|q| q.warp.is_none()));
    // The setting is a switch in Settings > Customize > Browsing.
    let mut m = app(Screen::Customize);
    m.navigation.filter = crate::customize::BROWSING.into();
    let rows = ui.rows(&m, &tracks);
    m.navigation.focus = rows.iter().position(|r| r.key == "album_view").unwrap();
    assert_eq!(rows[m.navigation.focus].label, "Cover Flow");
    assert_eq!(rows[m.navigation.focus].kind, RowKind::Toggle(true));
    assert_eq!(
        ui.action(&mut m, &tracks, Action::Select),
        Effect::SetAlbumView(reborn_core::AlbumView::Grid)
    );
}

#[test]
fn cover_flow_shows_where_you_are_in_its_title() {
    // Y2Reborn #70: "n of m" under the album took the room bigger text needed.
    let ui = radios();
    let mut m = app(Screen::Albums);
    let count = ui.row_count(&m, &m.library.tracks);
    m.navigation.focus = 1;
    let text = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(text.contains(&format!("Albums · 2 of {count}")), "{text}");
    assert_eq!(text.matches(&format!("2 of {count}")).count(), 1, "{text}");
}

#[test]
fn cover_flow_glides_opens_with_a_flight_and_asks_for_the_sharp_cover_at_rest() {
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    let tracks = m.library.tracks.clone();
    ui.draw(&m, &tracks, false); // first frame anchors the row at focus 0
    m.navigation.focus = 2;
    ui.draw(&m, &tracks, false);
    assert!(ui.animating(), "the row glides toward the new focus");
    // While gliding nothing asks for the full-resolution cover.
    assert!(ui.take_cover_request().is_none());
    // Select flies the centre cover into the album page.
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Album);
    assert!(ui.animating());
    let page = ui.draw(&m, &tracks, false);
    assert!(
        page.iter().any(|q| q.warp.is_some()),
        "the cover is in flight"
    );
    // Frozen motion: no glide, no flight; the cover is wanted once at rest.
    let mut ui = radios();
    ui.motion_fixed = true;
    let m = app(Screen::Albums);
    ui.draw(&m, &tracks, false);
    std::thread::sleep(std::time::Duration::from_millis(130));
    ui.draw(&m, &tracks, false);
    let (key, index) = ui
        .take_cover_request()
        .expect("centre cover requested at rest");
    assert_eq!(key, crate::art_key(&tracks[index]));
    ui.collection_art.set(Some(key));
    ui.draw(&m, &tracks, false);
    assert!(ui.take_cover_request().is_none(), "never asked twice");
    assert!(ui
        .draw(&m, &tracks, false)
        .iter()
        .any(|q| q.tex == reborn_graphics::Tex::CollectionArt));
}

/// Draw frames until Cover Flow's glide has come to rest.
fn settle_cover_flow(ui: &Ui, m: &AppModel, tracks: &[Track]) {
    for _ in 0..8 {
        ui.draw(m, tracks, false);
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    ui.draw(m, tracks, false);
    assert!(!ui.gliding(), "the row came to rest");
}

#[test]
fn cover_flow_opens_on_the_first_album_after_a_visit_elsewhere() {
    let mut ui = radios();
    ui.ui_motion = true;
    let mut m = app(Screen::Albums);
    let tracks = m.library.tracks.clone();
    ui.draw(&m, &tracks, false);
    m.navigation.focus = 2;
    settle_cover_flow(&ui, &m, &tracks);
    assert_eq!(ui.flow.borrow().pos, 2.);
    // Leave Albums and open it again: Select on Albums starts at the first album.
    let mut m = app(Screen::Home);
    ui.draw(&m, &tracks, false);
    Ui::go(&mut m, Screen::Albums, "");
    assert_eq!(m.navigation.focus, 0);
    ui.draw(&m, &tracks, false);
    assert_eq!(
        ui.flow.borrow().pos,
        0.,
        "the row stands on the first album at once"
    );
    // (The screen's own 200 ms slide in is not the row gliding.)
    assert!(
        !ui.flow.borrow().moving(),
        "it does not glide back from where it was left"
    );
}

#[test]
fn cover_flow_keeps_the_album_you_return_to_from_its_page() {
    let mut ui = radios();
    ui.ui_motion = true;
    let mut m = app(Screen::Albums);
    let tracks = m.library.tracks.clone();
    ui.draw(&m, &tracks, false);
    m.navigation.focus = 2;
    settle_cover_flow(&ui, &m, &tracks);
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Album);
    ui.draw(&m, &tracks, false);
    ui.action(&mut m, &tracks, Action::Back);
    assert_eq!((m.screen, m.navigation.focus), (Screen::Albums, 2));
    ui.draw(&m, &tracks, false);
    assert_eq!(ui.flow.borrow().pos, 2., "the row stands where it was left");
}

#[test]
fn cover_flow_survives_a_list_that_shrinks_under_the_gliding_row() {
    // The row's position is stamped by screen and filter only, so a library that loses albums
    // (an SD card pulled, a rescan) leaves it far past the new end. That used to underflow.
    let ui = radios();
    let mut m = app(Screen::Albums);
    let tracks: Vec<Track> = (0..12)
        .map(|i| Track {
            id: i,
            source_id: "internal".into(),
            title: format!("Song {i}"),
            album: format!("Album {i}"),
            path: format!("/data/music/album{i}/song.flac").into(),
            filename: "song.flac".into(),
            duration_ms: 200_000,
            codec: "flac".into(),
            sample_rate: 44_100,
            online: true,
            ..Default::default()
        })
        .collect();
    m.library.tracks = tracks.clone();
    m.navigation.focus = 11;
    ui.draw(&m, &tracks, false); // anchors the row at the last album
    let fewer = &tracks[..2];
    m.library.tracks = fewer.to_vec();
    let quads = ui.draw(&m, fewer, false);
    assert!(
        quads.iter().filter(|q| q.warp.is_some()).count() >= 2,
        "the remaining covers are still drawn"
    );
}

#[test]
fn cover_flow_names_the_artist_without_the_year_its_detail_line_shows() {
    // Y2Reborn #73: "corook · 2023" over "2023 · 1 song · 3 min" showed the year twice.
    let mut ui = radios();
    ui.motion_fixed = true;
    let mut m = app(Screen::Albums);
    for t in &mut m.library.tracks {
        t.year = 1979;
    }
    let tracks = m.library.tracks.clone();
    let row = ui.row_at(&m, &tracks, 0).unwrap();
    assert!(
        row.secondary.ends_with(" · 1979"),
        "the album list keeps it: {}",
        row.secondary
    );
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert_eq!(text.matches("1979").count(), 1, "{text}");
}

#[test]
fn cover_flow_text_rides_under_its_cover_while_the_row_glides() {
    // Y2Reborn #71: the album's text moves with its cover instead of standing still.
    let title_x = |quads: &[reborn_graphics::Quad]| {
        let glyphs: Vec<_> = quads
            .iter()
            .filter(|q| {
                matches!(q.tex, reborn_graphics::Tex::Font(_)) && (258. ..284.).contains(&q.y)
            })
            .collect();
        glyphs.iter().map(|q| q.x + q.w / 2.).sum::<f32>() / glyphs.len() as f32
    };
    let ui = radios();
    let mut m = app(Screen::Albums);
    let tracks = m.library.tracks.clone();
    ui.draw(&m, &tracks, false);
    m.navigation.focus = 1;
    let gliding = title_x(&ui.draw(&m, &tracks, false));
    assert!(
        gliding > 300.,
        "the new album's text comes in with its cover: {gliding}"
    );
    let mut ui = radios();
    ui.motion_fixed = true;
    let resting = title_x(&ui.draw(&m, &tracks, false));
    assert!(
        (resting - 240.).abs() < 12.,
        "at rest in the middle: {resting}"
    );
}

#[test]
fn album_detail_shows_short_albums_in_seconds_and_follows_the_library() {
    let ui = radios();
    let m = app(Screen::Albums);
    let mut tracks = library();
    let key = album_filter(&tracks[0]);
    assert_eq!(ui.album_detail(&m, &tracks, &key), "3 songs · 10 min");
    for t in &mut tracks {
        t.duration_ms = 14_000;
    }
    // A different library (a rescan) is never answered from the old line.
    let short: Vec<Track> = tracks.clone();
    assert_eq!(ui.album_detail(&m, &short, &key), "3 songs · 0:42");
    assert_eq!(ui.album_detail(&m, &short[..1], &key), "1 song · 0:14");
}

/// A genre's albums are named with that genre's songs (#50), counted once for the genre: its
/// grid and Cover Flow ask for each album they pass.
#[test]
fn a_genres_album_lines_are_counted_once_per_genre() {
    let ui = radios();
    let mut m = app(Screen::Albums);
    for (t, genre) in m
        .library
        .tracks
        .iter_mut()
        .zip(["Jazz", "Jazz", "Rock", "Jazz"])
    {
        t.genre = genre.into();
    }
    let tracks = m.library.tracks.clone();
    let key = |i: usize, genre: &str| format!("{}\u{1f}genre:{genre}", album_filter(&tracks[i]));
    let (jazz_0, jazz_1, rock_0) = (key(0, "Jazz"), key(3, "Jazz"), key(2, "Rock"));
    for (key, line) in [
        (&jazz_0, "2 songs · 6 min"),
        (&jazz_1, "1 song · 3 min"),
        (&rock_0, "1 song · 3 min"),
    ] {
        assert_eq!(ui.album_detail(&m, &tracks, key), line, "{key}");
        assert_eq!(views_library::album_detail(&m, &tracks, key), line, "{key}");
    }
    // Jazz again: a mark in its kept totals shows on its next album.
    ui.album_detail(&m, &tracks, &jazz_0);
    if let Some((_, _, totals)) = ui.genre_totals.borrow_mut().as_mut() {
        for total in totals.values_mut() {
            total.songs = 99;
        }
    }
    assert_eq!(ui.album_detail(&m, &tracks, &jazz_1), "99 songs · 3 min");
    // Another genre, and a new library, are counted again.
    assert_eq!(ui.album_detail(&m, &tracks, &rock_0), "1 song · 3 min");
    assert_eq!(
        ui.album_detail(&m, &tracks.clone(), &jazz_1),
        "1 song · 3 min"
    );
}

/// A counted song changes Recently Played and Most Played only: an album's page keeps its rows
/// (every counted song made each open list again, Songs a copy of all of its rows).
#[test]
fn a_counted_song_refreshes_only_the_lists_made_from_plays() {
    let ui = radios();
    let mut m = app(Screen::Album);
    let tracks = m.library.tracks.clone();
    m.navigation.filter = album_filter(&tracks[0]);
    assert!(ui.rows(&m, &tracks).iter().any(|r| r.key == "track:0"));
    // A mark in the kept rows: a page made again loses it.
    ui.catalog.borrow_mut().rows = vec![catalog::Row::Item(Item::new("Kept", "kept"))].into();
    m.play_stats.record(&tracks[0]);
    let keys: Vec<String> = ui.rows(&m, &tracks).into_iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        ["kept"],
        "a counted song leaves an album's page as it was"
    );
    // Recently Played follows each counted song.
    m.screen = Screen::Tracks;
    m.navigation.filter = crate::play_options::RECENTLY_PLAYED.into();
    let songs = |m: &AppModel| -> Vec<String> {
        let rows = ui.rows(m, &tracks).into_iter().map(|r| r.key);
        rows.filter(|k| k.starts_with("track:")).collect()
    };
    assert_eq!(songs(&m), ["track:0"]);
    m.play_stats.record(&tracks[1]);
    assert_eq!(songs(&m), ["track:1", "track:0"]);
}

/// Songs opened again shows the rows kept for the library, not a copy of them (120 000 rows on a
/// full card, copied on every open).
#[test]
fn a_whole_library_list_opened_again_shares_its_kept_rows() {
    let ui = radios();
    let mut m = app(Screen::Tracks);
    let tracks = m.library.tracks.clone();
    let first = ui.rows(&m, &tracks);
    let kept = ui.catalog.borrow().rows.as_ptr();
    m.screen = Screen::Albums;
    ui.rows(&m, &tracks);
    m.screen = Screen::Tracks;
    assert_eq!(ui.rows(&m, &tracks), first);
    let shown = ui.catalog.borrow().rows.as_ptr();
    assert_eq!(shown, kept, "the same rows, not a copy");
}

#[test]
fn only_cover_flow_motion_asks_for_the_panel_rate() {
    let ui = radios();
    let mut m = app(Screen::Albums);
    let tracks = m.library.tracks.clone();
    ui.draw(&m, &tracks, false);
    assert!(!ui.gliding());
    m.navigation.focus = 2;
    ui.draw(&m, &tracks, false);
    assert!(ui.gliding() && ui.animating());
}

#[test]
fn library_lists_sort_a_to_z_ignoring_case_accents_and_a_leading_article() {
    let ui = Ui::default();
    let mut m = app(Screen::Artists);
    let named = [
        (
            "Such Great Heights",
            "The Postal Service",
            "Give Up",
            "Indie",
        ),
        ("The Wall", "Pink Floyd", "The Wall", "rock"),
        (
            "Bohemian Rhapsody",
            "Queen",
            "A Night at the Opera",
            "Rock & Roll",
        ),
        (
            "Can I Kick It?",
            "A Tribe Called Quest",
            "People's Instinctive Travels",
            "Hip Hop",
        ),
        ("Bloodbuzz Ohio", "the National", "High Violet", "Indie"),
        ("Été", "Émilie Simon", "Végétal", "Électronique"),
        (
            "1979",
            "The Smashing Pumpkins",
            "Mellon Collie",
            "The Blues",
        ),
        (
            "an end has a start",
            "Editors",
            "An End Has a Start",
            "Alternative",
        ),
    ];
    m.library.tracks = named
        .iter()
        .enumerate()
        .map(|(i, (title, artist, album, genre))| Track {
            id: i as i64,
            title: (*title).into(),
            artist: (*artist).into(),
            album: (*album).into(),
            album_artist: (*artist).into(),
            genre: (*genre).into(),
            online: true,
            ..Default::default()
        })
        .collect();
    let tracks = m.library.tracks.clone();
    let mut labels = |screen: Screen| {
        m.screen = screen;
        ui.rows(&m, &tracks)
            .into_iter()
            .map(|r| r.label)
            .collect::<Vec<_>>()
    };
    // Artists skip a leading "The" but keep "A" (A Tribe Called Quest).
    assert_eq!(
        labels(Screen::Artists),
        [
            "A Tribe Called Quest",
            "Editors",
            "Émilie Simon",
            "the National",
            "Pink Floyd",
            "The Postal Service",
            "Queen",
            "The Smashing Pumpkins",
        ]
    );
    // Albums, songs and genres skip "The", "A" and "An".
    assert_eq!(
        labels(Screen::Albums),
        [
            "An End Has a Start",
            "Give Up",
            "High Violet",
            "Mellon Collie",
            "A Night at the Opera",
            "People's Instinctive Travels",
            "Végétal",
            "The Wall",
        ]
    );
    assert_eq!(
        labels(Screen::Tracks),
        [
            "Play All",
            "Shuffle All",
            "1979",
            "Bloodbuzz Ohio",
            "Bohemian Rhapsody",
            "Can I Kick It?",
            "an end has a start",
            "Été",
            "Such Great Heights",
            "The Wall",
        ]
    );
    assert_eq!(
        labels(Screen::Genres),
        [
            "Alternative",
            "The Blues",
            "Électronique",
            "Hip Hop",
            "Indie",
            "rock",
            "Rock & Roll",
        ]
    );
    // The fast-scroll letter follows the order.
    assert_eq!(initial("The Postal Service", Screen::Artists), 'P');
    assert_eq!(initial("A Tribe Called Quest", Screen::Artists), 'A');
    assert_eq!(initial("Émilie Simon", Screen::Artists), 'E');
    assert_eq!(initial("A Night at the Opera", Screen::Albums), 'N');
    assert_eq!(initial("1979", Screen::Tracks), '#');
}

#[test]
fn the_album_grid_of_a_genre_is_titled_with_the_genre() {
    let ui = radios();
    let mut m = app(Screen::Albums);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    for t in m.library.tracks.iter_mut() {
        t.genre = "Jazz".into();
    }
    let tracks = m.library.tracks.clone();
    assert!(drawn_text(&ui.draw(&m, &tracks, false)).contains("Albums"));
    m.navigation.filter = "genre:Jazz".into();
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(text.contains("Jazz") && !text.contains("Albums"), "{text}");
}

#[test]
fn a_genres_all_songs_tiles_carry_no_album_line_of_the_whole_library() {
    let ui = radios();
    let mut m = app(Screen::Albums);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    m.navigation.filter = "genre:Jazz".into();
    for t in m.library.tracks.iter_mut().take(3) {
        t.genre = "Jazz".into();
    }
    let tracks = m.library.tracks.clone();
    // All Songs and Shuffle All: the genre's three songs, not the library's nine.
    for focus in [0, 1] {
        m.navigation.focus = focus;
        let text = drawn_text(&ui.draw(&m, &tracks, false));
        assert!(
            !text.contains("9 songs") && !text.contains("30 min"),
            "{text}"
        );
    }
    // An album keeps its line.
    m.navigation.focus = 2;
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(text.contains("3 songs · 10 min"), "{text}");
}

fn station(name: &str, uuid: &str) -> reborn_core::RadioStation {
    reborn_core::RadioStation {
        uuid: uuid.into(),
        name: name.into(),
        url: format!("http://{name}.example/stream")
            .to_ascii_lowercase()
            .replace(' ', ""),
        country: "Germany".into(),
        codec: "MP3".into(),
        bitrate: 128,
        tags: "jazz".into(),
        ..Default::default()
    }
}

#[test]
fn radio_menu_lists_own_and_directory_sources_and_explains_wifi() {
    use reborn_core::RadioRequest;
    let mut ui = radios();
    let mut m = app(Screen::Home);
    assert_eq!(select_key(&mut ui, &mut m, "radio"), Effect::None);
    assert_eq!(m.screen, Screen::Radio);
    // Offline: a first row leads to Wi-Fi; favorites and own lists stay.
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[0].key, "radio_wifi");
    assert_eq!(rows[0].label, "Connect to Wi-Fi");
    ui.radio.online = true;
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        labels,
        [
            "Favorites",
            "Popular",
            "Countries",
            "Genres",
            "Search",
            "My Stations"
        ]
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "radio_popular"),
        Effect::Radio(RadioRequest::Popular)
    );
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::RadioStations, "Popular")
    );
    assert!(ui.radio.loading);
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.hero.map(|h| h.title), Some("Loading Stations…".into()));
}

fn fm(khz: u32) -> reborn_core::RadioStation {
    reborn_core::RadioStation {
        name: format!("FM {}.{} MHz", khz / 1000, khz % 1000 / 100),
        url: format!("fm:{khz}"),
        ..Default::default()
    }
}

#[test]
fn wifi_share_is_a_page_of_library_that_stops_with_back() {
    let mut ui = radios();
    let mut m = app(Screen::SettingsLibrary);
    let keys = |ui: &Ui, m: &AppModel| -> Vec<String> {
        let rows = ui.rows(m, &m.library.tracks);
        rows.into_iter().map(|r| r.key).collect()
    };
    assert_eq!(
        keys(&ui, &m),
        [
            "home_menu",
            "customize:browsing",
            "scan_library",
            "storage",
            "wifi_share",
            "lastfm"
        ]
    );
    assert_eq!(select_key(&mut ui, &mut m, "wifi_share"), Effect::None);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::SettingsLibrary, crate::SHARE)
    );
    assert_eq!(crate::screens::screen_title(&m), "Library › Wi-Fi Share");
    // Without Wi-Fi the page leads there; with it, it waits for the server, then shows the address.
    ui.wifi.status = WifiStatus::Disconnected;
    assert_eq!(keys(&ui, &m), ["radio_wifi"]);
    ui.wifi.status = WifiStatus::Connected("Home".into());
    assert!(keys(&ui, &m).is_empty());
    ui.share.address = "http://192.168.1.23".into();
    ui.share.code = "482913".into();
    ui.share.received = 2;
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.hero.expect("address").title, "http://192.168.1.23");
    assert_eq!(page.rows[0].secondary, "2 files received");
    // Stop Sharing is Back: the runtime stops the server when the page is left.
    assert_eq!(select_key(&mut ui, &mut m, "share_stop"), Effect::None);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::SettingsLibrary, "")
    );
}

#[test]
fn radio_offers_fm_and_internet_where_the_player_has_fm() {
    use crate::FmView;
    let mut ui = radios();
    ui.radio.online = true;
    let mut m = app(Screen::Radio);
    let keys = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &m.library.tracks)
            .into_iter()
            .map(|r| r.key)
            .collect()
    };
    // No tuner, or FM switched off in Customize: Radio is the internet stations' menu itself.
    assert!(!keys(&ui, &m).contains(&"radio_fm".to_owned()));
    assert_eq!(keys(&ui, &m)[0], "radio_favorites");
    for (view, detail) in [
        (FmView::NeedsFirmware, "Needs the tuner firmware"),
        (FmView::NotScanned, "Search for stations"),
        (FmView::Scanning { progress: 40 }, "Searching… 40%"),
        (FmView::Ready { stations: 3 }, "3 stations"),
        (FmView::Ready { stations: 0 }, "No stations found"),
    ] {
        ui.radio.fm = view;
        let rows = ui.rows(&m, &m.library.tracks);
        let row = rows.iter().find(|r| r.key == "radio_fm").expect("FM row");
        assert_eq!(row.label, "FM Radio");
        assert_eq!(row.secondary, detail);
        // With FM, Radio is the choice between its two kinds and nothing else.
        assert_eq!(keys(&ui, &m), ["radio_fm", "radio_internet"]);
    }
    // FM needs no internet: offline, Wi-Fi is asked for below Internet Radio only.
    ui.radio.online = false;
    assert_eq!(keys(&ui, &m), ["radio_fm", "radio_internet"]);
    assert_eq!(select_key(&mut ui, &mut m, "radio_internet"), Effect::None);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Radio, crate::RADIO_INTERNET)
    );
    assert_eq!(crate::screens::screen_title(&m), "Internet Radio");
    assert_eq!(keys(&ui, &m)[..2], ["radio_wifi", "radio_favorites"]);
    assert!(!keys(&ui, &m).contains(&"radio_fm".to_owned()));
    // Back is Radio's choice again.
    let tracks = m.library.tracks.clone();
    ui.action(&mut m, &tracks, Action::Back);
    assert_eq!(keys(&ui, &m), ["radio_fm", "radio_internet"]);
    // The switch in Customize, and the row on the page of a search that found nothing.
    select_key(&mut ui, &mut m, "radio_fm");
    ui.radio.set_stations_in_order(vec![]);
    ui.radio.loading = false;
    assert_eq!(
        select_key(&mut ui, &mut m, "radio_fm_hide"),
        Effect::Radio(reborn_core::RadioRequest::FmShow(false))
    );
    m.screen = Screen::Customize;
    m.navigation.filter = "browsing".into();
    assert!(m.settings.fm_radio);
    assert_eq!(
        select_key(&mut ui, &mut m, "fm_radio"),
        Effect::Radio(reborn_core::RadioRequest::FmShow(false))
    );
}

#[test]
fn fm_list_search_and_empty_pages() {
    use crate::FmView;
    use reborn_core::RadioRequest;
    let mut ui = radios();
    ui.radio.online = true;
    ui.radio.fm = FmView::NotScanned;
    let mut m = app(Screen::Radio);
    assert_eq!(
        select_key(&mut ui, &mut m, "radio_fm"),
        Effect::Radio(RadioRequest::Fm)
    );
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::RadioStations, "FM Radio")
    );
    // The app answers with no stations yet: one action, the antenna hint.
    ui.radio.set_stations_in_order(vec![]);
    ui.radio.loading = false;
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    let hero = page.hero.expect("empty page");
    assert_eq!(hero.title, "No FM Stations Yet");
    assert!(hero.body.contains("antenna"));
    assert_eq!(
        page.rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(),
        ["radio_fm_scan"]
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "radio_fm_scan"),
        Effect::Radio(RadioRequest::FmScan)
    );
    assert_eq!(ui.radio.fm, FmView::Scanning { progress: 0 });
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert!(page
        .hero
        .expect("searching")
        .title
        .starts_with("Searching for Stations"));
    assert_eq!(page.rows[0].key, "radio_fm_cancel");
    assert_eq!(
        select_key(&mut ui, &mut m, "radio_fm_cancel"),
        Effect::Radio(RadioRequest::FmCancel)
    );
    // A search in this session that found nothing: say so, offer it again.
    ui.radio.fm = FmView::Ready { stations: 0 };
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.hero.expect("none found").title, "No FM Stations Found");
    assert_eq!(page.rows[0].label, "Search Again");
    // Stations found: kept in frequency order, then Search Again.
    ui.radio.fm = FmView::Ready { stations: 3 };
    ui.radio
        .set_stations_in_order(vec![fm(87_600), fm(98_100), fm(104_000)]);
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert!(page.hero.is_none());
    let labels: Vec<_> = page.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(
        labels,
        ["FM 87.6 MHz", "FM 98.1 MHz", "FM 104.0 MHz", "Search Again"]
    );
    assert_eq!(page.rows[1].secondary, "");
    ui.radio.favorites = vec![fm(98_100).key().to_owned()];
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.rows[1].secondary, "Favorite");
    // Choosing a station plays it like any radio station.
    m.navigation.focus = 1;
    assert_eq!(
        select_key(&mut ui, &mut m, "station:1"),
        Effect::Radio(RadioRequest::Play(1))
    );
    assert_eq!(m.screen, Screen::NowPlaying);
    // Without the tuner files: what to copy, no station rows.
    ui.radio.fm = FmView::NeedsFirmware;
    m.screen = Screen::RadioStations;
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(
        page.hero.expect("firmware").title,
        "FM Needs the Tuner Firmware"
    );
    assert!(fm(98_100).is_fm() && !station("x", "1").is_fm());
}

#[test]
fn radio_lists_sort_a_to_z_and_the_song_splits_into_title_and_artist() {
    let mut ui = radios();
    ui.radio.set_stations(vec![
        station("the zebra fm", "z"),
        station("Älpler Radio", "a"),
        station("BBC Radio 1", "b"),
    ]);
    let names: Vec<_> = ui.radio.stations.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Älpler Radio", "BBC Radio 1", "the zebra fm"]);
    assert_eq!(ui.radio.ranked, 0);
    // A country's list: its most listened stations first, then A to Z.
    ui.radio.set_stations_ranked(
        vec![
            station("Zeta", "1"),
            station("Mitte", "2"),
            station("delta", "3"),
            station("Alpha", "4"),
        ],
        2,
    );
    let names: Vec<_> = ui.radio.stations.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Zeta", "Mitte", "Alpha", "delta"]);
    assert_eq!(ui.radio.ranked, 2);
    ui.radio.genres = true;
    ui.radio.set_categories(vec![
        crate::RadioCategory {
            id: "pop".into(),
            name: "pop".into(),
            stations: 5,
        },
        crate::RadioCategory {
            id: "hip hop".into(),
            name: "hip hop".into(),
            stations: 5,
        },
    ]);
    let names: Vec<_> = ui
        .radio
        .categories
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Hip Hop", "Pop"]);
    assert_eq!(
        ui.radio.categories[0].id, "hip hop",
        "the directory still gets its tag"
    );
    ui.radio.set_song(Some("Ahmad Jamal - Poinciana"));
    assert_eq!(
        ui.radio.song,
        Some(("Poinciana".into(), "Ahmad Jamal".into()))
    );
    ui.radio.set_song(Some("News at nine"));
    assert_eq!(ui.radio.song, Some(("News at nine".into(), String::new())));
}

#[test]
fn station_info_shows_a_station_and_plays_or_saves_it() {
    use reborn_core::RadioRequest;
    let mut ui = radios();
    ui.radio.online = true;
    let mut m = app(Screen::RadioStations);
    ui.radio.set_stations(vec![station("Jazz One", "a-1")]);
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::ContextMenu);
    m.navigation.modal_focus = 2;
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::RadioInfo);
    assert_eq!(ui.radio.info.as_ref().map(|s| s.uuid.as_str()), Some("a-1"));
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(labels, ["Play", "Add to Favorites"]);
    m.navigation.focus = 1;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Radio(RadioRequest::ToggleFavoriteStation(Box::new(station(
            "Jazz One", "a-1"
        ))))
    );
    m.navigation.focus = 0;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Radio(RadioRequest::PlayStation(Box::new(station(
            "Jazz One", "a-1"
        ))))
    );
    assert_eq!(m.screen, Screen::NowPlaying);
    // Drawn: the facts the directory has, never an empty label.
    let mut m = app(Screen::RadioInfo);
    let mut s = station("Jazz One", "a-1");
    s.language = "german,english".into();
    ui.radio.info = Some(s);
    let text = drawn_text(&ui.draw(&m, &m.library.tracks.clone(), false));
    assert!(
        text.contains("German, English") && text.contains("Jazz One"),
        "{text}"
    );
    m.screen = Screen::Radio;
}

#[test]
fn radio_stations_play_mark_favorites_and_offer_options() {
    use reborn_core::RadioRequest;
    let mut ui = radios();
    ui.radio.online = true;
    let mut m = app(Screen::RadioStations);
    ui.radio.stations = vec![station("Jazz One", "a-1"), station("Rock Two", "b-2")];
    ui.radio.favorites = vec!["b-2".into()];
    let rows = ui.rows(&m, &m.library.tracks);
    // Country and genre only; codec and bitrate are on Station Info.
    assert_eq!(rows[0].secondary, "Germany · Jazz");
    assert_eq!(rows[1].secondary, "Favorite · Germany · Jazz");
    // Hold: options for that station.
    m.navigation.focus = 1;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(options, ["Play", "Remove from Favorites", "Station Info"]);
    m.navigation.modal_focus = 1;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Radio(RadioRequest::ToggleFavorite(1))
    );
    // Select plays it and shows Now Playing.
    assert_eq!(
        select_key(&mut ui, &mut m, "station:0"),
        Effect::Radio(RadioRequest::Play(0))
    );
    assert_eq!(m.screen, Screen::NowPlaying);
}

#[test]
fn radio_countries_and_genres_open_their_station_lists() {
    use reborn_core::RadioRequest;
    let mut ui = radios();
    ui.radio.online = true;
    let mut m = app(Screen::Radio);
    assert_eq!(
        select_key(&mut ui, &mut m, "radio_countries"),
        Effect::Radio(RadioRequest::Countries)
    );
    assert_eq!(m.screen, Screen::RadioCategories);
    ui.radio.loading = false;
    ui.radio.categories = vec![crate::RadioCategory {
        id: "AT".into(),
        name: "Austria".into(),
        stations: 420,
    }];
    assert_eq!(ui.rows(&m, &m.library.tracks)[0].secondary, "420 stations");
    assert_eq!(
        select_key(&mut ui, &mut m, "category:0"),
        Effect::Radio(RadioRequest::Country {
            code: "AT".into(),
            name: "Austria".into()
        })
    );
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::RadioStations, "Austria")
    );
    // A failed request offers to try again with the same request.
    ui.radio.loading = false;
    ui.radio.error = Some("The server didn't answer.".into());
    assert_eq!(
        select_key(&mut ui, &mut m, "radio_retry"),
        Effect::Radio(RadioRequest::Country {
            code: "AT".into(),
            name: "Austria".into()
        })
    );
}

#[test]
fn a_country_or_genre_counts_its_stations_as_reborns_own_list_does() {
    // A skin shows the rows' detail line: "1 station", and thousands set apart, not "1 stations".
    let mut ui = radios();
    ui.radio.online = true;
    let m = app(Screen::RadioCategories);
    let category = |name: &str, stations: u32| crate::RadioCategory {
        id: name.into(),
        name: name.into(),
        stations,
    };
    ui.radio.categories = vec![category("Andorra", 1), category("Germany", 4210)];
    let details: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.secondary)
        .collect();
    assert_eq!(details, ["1 station", "4\u{a0}210 stations"]);
}

#[test]
fn the_search_page_previews_while_typing_and_folds_the_keys_into_its_results() {
    let mut ui = Ui::default();
    let mut m = app(Screen::Home);
    m.library.tracks[4].title = "Beat It".into();
    m.library.tracks[4].artist = "Michael Jackson".into();
    let tracks = m.library.tracks.clone();
    select_key(&mut ui, &mut m, "search");
    // The search page, with the keys over it.
    assert_eq!(m.screen, Screen::Search);
    assert_eq!(m.navigation.stack.last(), Some(&Screen::Home));
    assert!(ui.search_preview(&m, &tracks, 3).is_empty());
    // b, e: the song shows above the keys while typing.
    for a in [
        Action::NavigateDown,
        Action::NavigateDown,
        Action::NavigateRight,
        Action::NavigateRight,
        Action::NavigateRight,
        Action::NavigateRight,
        Action::NavigateRight,
        Action::Select,
    ] {
        ui.model_action(&mut m, a);
    }
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "b");
    {
        let k = ui.keyboard.as_mut().unwrap();
        k.row = 0;
        k.col = 2;
    }
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "be");
    assert_eq!(m.navigation.filter, "be");
    let preview = ui.search_preview(&m, &tracks, 3);
    assert_eq!(preview[0].key, "track:4");
    assert_eq!(preview[0].secondary, "Song · Michael Jackson");
    assert_eq!(ui.keyboard.as_ref().unwrap().found, 1);
    // Up from the top row: the keys fold away, the first result has the focus.
    ui.model_action(&mut m, Action::NavigateUp);
    assert!(ui.keyboard.is_none());
    assert_eq!(m.screen, Screen::Search);
    let rows = ui.rows(&m, &tracks);
    assert_eq!(rows[m.navigation.focus].key, "track:4");
    assert!(matches!(
        ui.model_action(&mut m, Action::Select),
        Effect::PlayCollection { selected: 4, .. } | Effect::Play(4)
    ));
    // An artist opens its page; Back returns to the search as it was left.
    let mut m = app(Screen::Home);
    select_key(&mut ui, &mut m, "search");
    ui.keyboard.as_mut().unwrap().text = "Élo".into();
    ui.keyboard.as_mut().unwrap().row = 2;
    ui.keyboard.as_mut().unwrap().col = 8; // Delete, then type "o" again
    ui.model_action(&mut m, Action::Select);
    {
        let k = ui.keyboard.as_mut().unwrap();
        k.row = 0;
        k.col = 8;
    }
    ui.model_action(&mut m, Action::Select);
    assert!(ui.search_preview(&m, &tracks, 3)[0]
        .key
        .starts_with("artist:"));
    // The wheel folds the keys away too.
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert!(ui.keyboard.is_none());
    let focus = m.navigation.focus;
    assert!(ui.rows(&m, &tracks)[focus].key.starts_with("artist:"));
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Artist);
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::Search);
    assert_eq!(m.navigation.filter, "Élo");
    assert_eq!(m.navigation.focus, focus);
    // Up to the field (over the heading) and Select: the keys come back with
    // the text.
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 0, "headings are not stops");
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "Élo");
    {
        let k = ui.keyboard.as_mut().unwrap();
        k.row = 2;
        k.col = 8;
    }
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.navigation.filter, "Él");
    // Back goes up one level (#44): Back from the keys is the Up arrow (the
    // router's mapping), so the top row folds into the results; Back from
    // the results comes back to typing, with the text.
    ui.keyboard.as_mut().unwrap().row = 0;
    ui.model_action(&mut m, Action::Back);
    assert!(ui.keyboard.is_none());
    assert_eq!(m.screen, Screen::Search);
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::Search);
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "Él");
    assert_eq!(
        ui.keyboard.as_ref().unwrap().row,
        0,
        "the keys rise on their top row"
    );
    // #51: Cancel leaves the search, text typed or not, to the screen the
    // search was opened from, its row in focus (not into the results).
    {
        let k = ui.keyboard.as_mut().unwrap();
        k.row = 3;
        k.col = 3;
        assert_eq!(k.focused(), keyboard::Key::Cancel);
    }
    ui.model_action(&mut m, Action::Select);
    assert!(ui.keyboard.is_none());
    assert_eq!(m.screen, Screen::Home);
    assert_eq!(ui.rows(&m, &tracks)[m.navigation.focus].key, "search");
    // A search left is not offered again: the next one starts empty; the
    // held Back (Home on the keys) leaves it to where it was opened from.
    select_key(&mut ui, &mut m, "search");
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "");
    ui.keyboard.as_mut().unwrap().text = "be".into();
    ui.search_typed(&mut m, &tracks);
    ui.model_action(&mut m, Action::Home);
    assert!(ui.keyboard.is_none());
    assert_eq!(m.screen, Screen::Home);
    assert_eq!(ui.rows(&m, &tracks)[m.navigation.focus].key, "search");
}

#[test]
fn the_search_page_lists_each_kind_under_a_heading_with_play_all() {
    let mut ui = Ui::default();
    let mut m = app(Screen::Search);
    let tracks = m.library.tracks.clone();
    m.navigation.filter = "album".into();
    let rows = ui.rows(&m, &tracks);
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys[0], "search_edit");
    assert_eq!(keys[1], "heading:albums");
    assert!(!rows[1].enabled);
    let songs = keys.iter().position(|k| *k == "heading:songs").unwrap();
    assert_eq!(keys[songs + 1], "search_play_all");
    // Nine songs: the first four, then See All for the rest (#44).
    assert_eq!(rows[songs + 1].secondary, "9 songs");
    assert_eq!(rows.last().unwrap().key, "search_all:songs");
    assert_eq!(rows.last().unwrap().label, "See All 9 Songs");
    let shown: Vec<usize> = rows[songs + 2..rows.len() - 1]
        .iter()
        .map(|r| r.key["track:".len()..].parse().unwrap())
        .collect();
    assert_eq!(shown.len(), crate::catalog::SECTION_PREVIEW);
    assert!(rows[0].secondary.ends_with("songs"), "{:?}", rows[0]);
    // Play All plays every song found, in the page's order.
    m.navigation.focus = songs + 1;
    match ui.model_action(&mut m, Action::Select) {
        Effect::PlayCollection {
            members, shuffle, ..
        } => {
            assert_eq!(shuffle, ShuffleMode::Off);
            assert_eq!(members.len(), 9);
            assert_eq!(members[..shown.len()], shown[..]);
        }
        other => panic!("{other:?}"),
    }
    // A picked song plays alone, named after the search (Y2Reborn #79).
    m.screen = Screen::Search;
    m.navigation.filter = "album".into();
    m.navigation.focus = songs + 3;
    match ui.model_action(&mut m, Action::Select) {
        Effect::PlayCollection {
            selected,
            members,
            source,
            ..
        } => {
            assert_eq!((selected, members), (shown[1], vec![shown[1]]));
            assert_eq!(source, "Search “album”");
        }
        other => panic!("{other:?}"),
    }
    // A long page scrolls so the focus stays in view under its heading.
    m.screen = Screen::Search;
    m.navigation.filter = "a".into();
    m.navigation.focus = 0;
    m.navigation.scroll = 0;
    let count = ui.row_count(&m, &tracks);
    for _ in 0..count {
        ui.model_action(&mut m, Action::WheelClockwise(1));
        let row = &ui.rows(&m, &tracks)[m.navigation.focus];
        assert!(row.enabled, "{row:?}");
    }
    assert_eq!(m.navigation.focus, count - 1);
    assert!(m.navigation.scroll > 0);
    // Nothing found: the field, and the page says so.
    m.navigation.filter = "zzq".into();
    assert_eq!(ui.row_count(&m, &tracks), 1);
    assert_eq!(ui.search_summary(&m, &tracks), ("No matches".into(), 0));
}

#[test]
fn station_search_uses_the_keyboard_and_remembers_the_last_search() {
    use reborn_core::RadioRequest;
    let mut ui = radios();
    ui.radio.online = true;
    let mut m = app(Screen::Radio);
    assert_eq!(select_key(&mut ui, &mut m, "radio_search"), Effect::None);
    assert!(ui.keyboard.is_some());
    // One letter is not enough.
    ui.model_action(&mut m, Action::NavigateDown);
    ui.model_action(&mut m, Action::Select); // "a"
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert!(ui.keyboard.is_some());
    ui.model_action(&mut m, Action::NavigateDown);
    ui.model_action(&mut m, Action::NavigateRight);
    ui.model_action(&mut m, Action::NavigateRight);
    ui.model_action(&mut m, Action::NavigateRight);
    ui.model_action(&mut m, Action::Select); // "c" (z x c)
    assert_eq!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::Radio(RadioRequest::Search("ac".into()))
    );
    assert!(ui.keyboard.is_none());
    assert_eq!(m.screen, Screen::RadioStations);
    assert!(ui.radio.loading);
    // Reopened, the keyboard starts from the last search.
    m.screen = Screen::Radio;
    select_key(&mut ui, &mut m, "radio_search");
    assert_eq!(ui.keyboard.as_ref().unwrap().text, "ac");
}

#[test]
fn now_playing_radio_offers_favorite_and_stop_only() {
    use reborn_core::RadioRequest;
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    m.replace_queue(vec![Track::radio(&station("Jazz One", "a-1"))], 0)
        .unwrap();
    ui.model_action(&mut m, Action::Select);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(options, ["Add to Favorites", "Stop Radio"]);
    m.navigation.modal_focus = 0;
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Radio(RadioRequest::ToggleFavoriteCurrent)
    );
}

fn playlist(path: &str, locations: &[&str]) -> reborn_core::playlist::Playlist {
    reborn_core::playlist::Playlist {
        path: path.into(),
        name: std::path::Path::new(path)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        entries: locations
            .iter()
            .map(|l| reborn_core::playlist::PlaylistEntry {
                location: (*l).into(),
                ..Default::default()
            })
            .collect(),
        stamp: (1, 1),
        ..Default::default()
    }
}

fn playlists_app() -> (Ui, AppModel) {
    let mut ui = Ui::default();
    let mut m = app(Screen::Playlists);
    m.settings.music_directory = "/data/music".into();
    ui.playlists.set_lists(vec![
        playlist(
            "/data/music/Playlists/Road Trip.m3u8",
            &[
                "../album0/song1.flac",
                r"C:\PC\Music\album1\song4.flac",
                "../gone/Lost Song.mp3",
                "../album0/song2.flac",
            ],
        ),
        playlist(
            "/data/music/Playlists/Favorites.m3u8",
            &["../album2/song7.flac"],
        ),
        playlist("/data/music/Mixes/another.m3u", &[]),
    ]);
    (ui, m)
}

#[test]
fn playlists_section_lists_favorites_first_then_a_to_z_and_opens_a_playlist() {
    let (mut ui, mut m) = playlists_app();
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks.clone())
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        labels,
        ["New Playlist", "Favorites", "another", "Road Trip"]
    );
    select_key(&mut ui, &mut m, "playlist:2");
    assert_eq!(m.screen, Screen::Playlist);
    let rows = ui.rows(&m, &m.library.tracks.clone());
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "pl_play",
            "pl_shuffle",
            "pl_entry:0",
            "pl_entry:1",
            "pl_entry:2",
            "pl_entry:3"
        ]
    );
    assert_eq!(rows[2].art, Some(1), "relative path");
    assert_eq!(rows[3].art, Some(4), "a Windows path from a computer");
    assert_eq!(rows[4].label, "Lost Song");
    assert_eq!(rows[4].secondary, "Not on the player");
    // Play: the songs it has, in order; the missing one is skipped.
    assert_eq!(
        select_key(&mut ui, &mut m, "pl_play"),
        Effect::PlayCollection {
            selected: 1,
            members: vec![1, 4, 2],
            shuffle: ShuffleMode::Off,
            source: "Road Trip".into(),
            origin: Some(reborn_core::QueueOrigin {
                screen: Screen::Playlist,
                filter: "/data/music/Playlists/Road Trip.m3u8".into(),
            }),
        }
    );
    m.screen = Screen::Playlist;
    m.navigation.filter = "/data/music/Playlists/Road Trip.m3u8".into();
    assert_eq!(
        select_key(&mut ui, &mut m, "pl_entry:2"),
        Effect::None,
        "missing: a notice"
    );
}

#[test]
fn songs_are_removed_and_moved_in_their_playlist_by_place() {
    use reborn_core::{playlist::PlaylistEdit, PlaylistRequest};
    let (mut ui, mut m) = playlists_app();
    m.screen = Screen::Playlist;
    m.navigation.filter = "/data/music/Playlists/Road Trip.m3u8".into();
    let path = std::path::PathBuf::from(&m.navigation.filter);
    // Hold Select on the third song: Remove from Playlist removes that entry.
    m.navigation.focus = 4;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert!(options.contains(&"ple_move".to_owned()) && options.contains(&"ple_remove".to_owned()));
    m.navigation.modal_focus = options.iter().position(|k| k == "ple_remove").unwrap();
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Playlist(Box::new(PlaylistRequest::Edit {
            path: path.clone(),
            edit: PlaylistEdit::Remove {
                index: 2,
                location: "../gone/Lost Song.mp3".into()
            },
            create: false,
        }))
    );
    // Move the first song two places down with the wheel; Select drops it.
    m.navigation.focus = 2;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = options.iter().position(|k| k == "ple_move").unwrap();
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.playlists.moving, Some((path.clone(), 0, 0)));
    ui.model_action(&mut m, Action::WheelClockwise(1));
    ui.model_action(&mut m, Action::WheelClockwise(1));
    let keys: Vec<_> = ui
        .rows(&m, &m.library.tracks.clone())
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(
        &keys[2..],
        ["pl_entry:1", "pl_entry:2", "pl_entry:0", "pl_entry:3"]
    );
    assert_eq!(m.navigation.focus, 4, "the moving song keeps the focus");
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Playlist(Box::new(PlaylistRequest::Edit {
            path: path.clone(),
            edit: PlaylistEdit::Move {
                from: 0,
                to: 2,
                location: "../album0/song1.flac".into()
            },
            create: false,
        }))
    );
    assert_eq!(ui.playlists.moving, None);
    // Back while moving puts it back without a change.
    ui.playlists.moving = Some((path, 1, 3));
    assert_eq!(ui.model_action(&mut m, Action::Back), Effect::None);
    assert_eq!((ui.playlists.moving, m.screen), (None, Screen::Playlist));
}

/// Hold Select on the song in row `focus` of the playlist on screen and choose Move.
fn start_song_move(ui: &mut Ui, m: &mut AppModel, focus: usize) {
    m.navigation.focus = focus;
    ui.model_action(m, Action::ContextMenu);
    let options: Vec<_> = (ui.modal_rows_public(m, &m.library.tracks).into_iter())
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = options.iter().position(|k| k == "ple_move").unwrap();
    ui.model_action(m, Action::Select);
    assert!(ui.playlists.moving.is_some());
}

/// A song move belongs to its playlist's page. Leaving it with a held Play/Pause and Home from
/// Now Playing ended nothing, and on a shorter playlist the wheel and Select then took the
/// song's place in the old one and panicked.
#[test]
fn a_song_move_ends_when_now_playing_and_home_leave_its_playlist() {
    let (mut ui, mut m) = playlists_app();
    select_key(&mut ui, &mut m, "playlist:2");
    assert_eq!(m.navigation.filter, "/data/music/Playlists/Road Trip.m3u8");
    // Road Trip's last song starts moving.
    start_song_move(&mut ui, &mut m, 5);
    ui.model_action(&mut m, Action::ShowNowPlaying);
    assert_eq!(m.screen, Screen::NowPlaying);
    ui.model_action(&mut m, Action::Home);
    select_key(&mut ui, &mut m, "playlists");
    // Favorites holds one song.
    select_key(&mut ui, &mut m, "playlist:0");
    assert_eq!(m.navigation.filter, "/data/music/Playlists/Favorites.m3u8");
    ui.model_action(&mut m, Action::WheelClockwise(1));
    let effect = ui.model_action(&mut m, Action::Select);
    assert!(!matches!(effect, Effect::Playlist(_)), "{effect:?}");
    assert!(ui.playlists.moving.is_none());
}

/// A button's command leaves the page too, and on a longer playlist the move kept rewrote that
/// playlist's file with one of its own songs moved.
#[test]
fn a_song_move_ends_when_a_button_leaves_its_playlist() {
    let (mut ui, mut m) = playlists_app();
    let mix = "/data/music/Playlists/Mix.m3u8";
    let songs = [
        "../album0/song0.flac",
        "../album0/song1.flac",
        "../album0/song2.flac",
        "../album1/song3.flac",
        "../album1/song4.flac",
        "../album1/song5.flac",
    ];
    ui.playlists.replace(playlist(mix, &songs));
    let open = |ui: &mut Ui, m: &mut AppModel, path: &str| {
        let i = (ui.playlists.lists.iter())
            .position(|p| p.path == std::path::Path::new(path))
            .unwrap();
        select_key(ui, m, &format!("playlist:{i}"));
        assert_eq!(
            (m.screen, m.navigation.filter.as_str()),
            (Screen::Playlist, path)
        );
    };
    open(&mut ui, &mut m, "/data/music/Playlists/Road Trip.m3u8");
    start_song_move(&mut ui, &mut m, 5);
    let command = reborn_core::buttons::Command::OpenPlaylists;
    ui.model_action(&mut m, Action::Command(command));
    assert_eq!(m.screen, Screen::Playlists);
    open(&mut ui, &mut m, mix);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    let tracks = m.library.tracks.clone();
    let moving = ui
        .rows(&m, &tracks)
        .into_iter()
        .find(|r| r.secondary == "Moving");
    let effect = ui.model_action(&mut m, Action::Select);
    assert!(!matches!(effect, Effect::Playlist(_)), "{effect:?}");
    assert_eq!(moving, None, "no song of Mix is moving");
}

/// The file read again without the moving song (copied over from a computer) ends the move;
/// Select took the song's old place and panicked.
#[test]
fn a_song_move_ends_when_its_file_is_read_again_without_the_song() {
    let (mut ui, mut m) = playlists_app();
    let road = "/data/music/Playlists/Road Trip.m3u8";
    select_key(&mut ui, &mut m, "playlist:2");
    start_song_move(&mut ui, &mut m, 5);
    ui.playlists.replace(playlist(
        road,
        &["../album0/song1.flac", "../album0/song2.flac"],
    ));
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    let effect = ui.model_action(&mut m, Action::Select);
    assert!(!matches!(effect, Effect::Playlist(_)), "{effect:?}");
    assert!(ui.playlists.moving.is_none());
}

/// Each detent of a song move carries the song through the rows already built (every row of
/// the playlist was built again for each detent), and the rows are the ones a fresh build gives.
#[test]
fn a_moving_song_is_carried_through_the_rows_already_built() {
    let (mut ui, mut m) = playlists_app();
    select_key(&mut ui, &mut m, "playlist:2");
    // The rows lent out: the same buffer while nothing builds them again. The actions lend
    // them for the same library, `m.library.tracks`.
    let lent =
        |ui: &Ui, m: &AppModel| ui.with_playlist_rows(m, &m.library.tracks, |rows| rows.as_ptr());
    start_song_move(&mut ui, &mut m, 2);
    let mut built = lent(&ui, &m);
    for action in [
        Action::WheelClockwise(1),
        Action::WheelClockwise(1),
        Action::WheelClockwise(5),
        Action::WheelCounterClockwise(1),
        Action::WheelCounterClockwise(9),
        Action::WheelClockwise(2),
    ] {
        ui.model_action(&mut m, action);
        assert_eq!(
            lent(&ui, &m),
            built,
            "{action:?}: the rows were built again"
        );
        let carried = ui.rows(&m, &m.library.tracks);
        ui.playlist_rows_cache.replace(None);
        assert_eq!(ui.rows(&m, &m.library.tracks), carried, "{action:?}");
        built = lent(&ui, &m);
    }
    let keys: Vec<_> = (ui.rows(&m, &m.library.tracks).into_iter())
        .map(|r| r.key)
        .collect();
    assert_eq!(
        &keys[2..],
        ["pl_entry:1", "pl_entry:2", "pl_entry:0", "pl_entry:3"]
    );
}

/// A scan that ends while a new playlist's name is typed publishes the library again, and a
/// file added before the chosen songs moves their places by one. The playlist was made of the
/// songs now at the old places.
#[test]
fn a_new_playlist_keeps_its_songs_when_the_library_changes_while_naming_it() {
    use reborn_core::PlaylistRequest;
    let scanned = || {
        let mut tracks = library();
        let new = Track {
            id: 100,
            title: "New Song".into(),
            path: "/data/music/album0/new.flac".into(),
            filename: "new.flac".into(),
            ..tracks[0].clone()
        };
        tracks.insert(0, new);
        tracks
    };
    let name = |ui: &mut Ui, m: &mut AppModel| {
        assert!(ui.keyboard.is_some());
        m.library.tracks = scanned();
        ui.keyboard.as_mut().unwrap().text = "Late Night".into();
        ui.model_action(m, Action::ContextMenu)
    };
    let create = |tracks: Vec<usize>| {
        Effect::Playlist(Box::new(PlaylistRequest::Create {
            name: "Late Night".into(),
            tracks,
        }))
    };
    // New Playlist… in the picker, for songs 5 and 7.
    let (mut ui, mut m) = playlists_app();
    m.screen = Screen::Tracks;
    m.navigation.filter.clear();
    ui.open_picker(&mut m, vec![5, 7]);
    m.navigation.modal_focus = 0;
    ui.model_action(&mut m, Action::Select);
    let picked = name(&mut ui, &mut m);
    // Save Up Next as Playlist…: the queue is songs 0 to 8.
    let (mut ui, mut m) = playlists_app();
    m.screen = Screen::Queue;
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = (ui.modal_rows_public(&m, &m.library.tracks).into_iter())
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = options.iter().position(|k| k == "save_queue").unwrap();
    ui.model_action(&mut m, Action::Select);
    let saved = name(&mut ui, &mut m);
    assert_eq!(
        (picked, saved),
        (create(vec![6, 8]), create((1..10).collect()))
    );
}

#[test]
fn add_to_playlist_from_a_song_new_playlist_and_the_favorites_heart() {
    use reborn_core::{playlist::PlaylistEdit, PlaylistRequest};
    let (mut ui, mut m) = playlists_app();
    m.screen = Screen::Tracks;
    m.navigation.filter.clear();
    let tracks = m.library.tracks.clone();
    let row = ui
        .rows(&m, &tracks)
        .iter()
        .position(|r| r.key == "track:5")
        .unwrap();
    m.navigation.focus = row;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert!(options.contains(&"fav_toggle".to_owned()));
    m.navigation.modal_focus = options.iter().position(|k| k == "add_playlist").unwrap();
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.navigation.modal, Some(reborn_core::Modal::PlaylistPicker));
    let picks: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        picks,
        ["New Playlist…", "Favorites", "another", "Road Trip"]
    );
    m.navigation.modal_focus = 3;
    let effect = ui.model_action(&mut m, Action::Select);
    assert_eq!(
        effect,
        Effect::Playlist(Box::new(PlaylistRequest::Edit {
            path: "/data/music/Playlists/Road Trip.m3u8".into(),
            edit: PlaylistEdit::Append(vec![reborn_core::playlist::PlaylistEntry {
                location: "../album1/song5.flac".into(),
                info: Some(format!(
                    "#EXTINF:200,{} - Song 5",
                    m.library.tracks[5].artist
                )),
                extra: vec![],
            }]),
            create: true,
        }))
    );
    // The picker now offers Road Trip first (used last).
    ui.open_picker(&mut m, vec![5]);
    let picks: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(picks[1], "Road Trip");
    // New Playlist…: name it on the keyboard; the song goes in.
    m.navigation.modal_focus = 0;
    ui.model_action(&mut m, Action::Select);
    assert!(ui.keyboard.is_some());
    ui.keyboard.as_mut().unwrap().text = "Late Night".into();
    assert_eq!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::Playlist(Box::new(PlaylistRequest::Create {
            name: "Late Night".into(),
            tracks: vec![5]
        }))
    );
    // The heart: song 7 is a favorite (removed), song 5 is not (added).
    assert!(ui.is_favorite_track(&m, &tracks, 7));
    assert_eq!(
        ui.toggle_favorite_track(&m, &tracks, 7),
        Effect::Playlist(Box::new(PlaylistRequest::Edit {
            path: "/data/music/Playlists/Favorites.m3u8".into(),
            edit: PlaylistEdit::RemoveLocations(vec!["../album2/song7.flac".into()]),
            create: true,
        }))
    );
    assert!(matches!(
        ui.toggle_favorite_track(&m, &tracks, 5),
        Effect::Playlist(request) if matches!(*request, PlaylistRequest::Edit { edit: PlaylistEdit::Append(_), .. })
    ));
}

#[test]
fn now_playing_knows_the_song_playing_by_its_id_and_its_source() {
    use reborn_core::{playlist::PlaylistEdit, PlaylistRequest};
    // The heart, a skin's `favorite` and the rows of the menu ask on every Now Playing frame
    // where the song playing stands in the library: one answer, kept per song and library.
    // The same id under another source (a card read under an earlier id) is another song,
    // for the menu's heart too.
    let (mut ui, mut m) = playlists_app();
    let mut other = m.library.tracks[7].clone();
    other.source_id = "sd-old".into();
    other.path = "/media/sd/album2/song7.flac".into();
    other.online = false;
    m.library.tracks.insert(0, other);
    let queue = vec![m.library.tracks[8].clone(), m.library.tracks[6].clone()];
    m.replace_queue(queue, 0).unwrap();
    m.screen = Screen::NowPlaying;
    let mut tracks = m.library.tracks.clone();
    let heart = |ui: &Ui, m: &AppModel, tracks: &[Track]| {
        ui.draw(m, tracks, false)
            .iter()
            .any(|q| q.color == 0xFF5A7AFF)
    };
    assert!(heart(&ui, &m, &tracks), "song 7 is in Favorites");
    // The menu's heart says so, and takes this song out, not the other copy.
    ui.action(&mut m, &tracks, Action::Select);
    let rows = ui.modal_rows_public(&m, &tracks);
    m.navigation.modal_focus = rows.iter().position(|r| r.key == "fav_toggle").unwrap();
    assert_eq!(
        rows[m.navigation.modal_focus].label,
        "Remove from Favorites"
    );
    assert_eq!(
        ui.action(&mut m, &tracks, Action::Select),
        Effect::Playlist(Box::new(PlaylistRequest::Edit {
            path: "/data/music/Playlists/Favorites.m3u8".into(),
            edit: PlaylistEdit::RemoveLocations(vec!["../album2/song7.flac".into()]),
            create: true,
        }))
    );
    m.queue_position = 1;
    assert!(
        !heart(&ui, &m, &tracks),
        "the next song is not in Favorites"
    );
    // The library changed where it lies (the app never does that: it publishes a new one).
    // The frame keeps the place it found, so it did not search the library again.
    m.queue_position = 0;
    assert!(heart(&ui, &m, &tracks));
    tracks[8].id = 99;
    assert!(
        heart(&ui, &m, &tracks),
        "searched once per song and library"
    );
    ui.invalidate_catalog();
    assert!(!heart(&ui, &m, &tracks));
    // A library published again in another order: the song is found where it now stands.
    let moved: Vec<Track> = m.library.tracks.iter().rev().cloned().collect();
    assert!(heart(&ui, &m, &moved));
}

#[test]
fn deleting_a_playlist_asks_first_and_favorites_cannot_be_deleted() {
    use reborn_core::PlaylistRequest;
    let (mut ui, mut m) = playlists_app();
    // Favorites (row 1): no Rename, no Delete.
    m.navigation.focus = 1;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        options,
        [
            "Play",
            "Shuffle",
            "Shuffle Albums",
            "Play Next",
            "Add to Queue",
            "Sort",
            "Duplicate",
            "Clear Playlist",
            "Move"
        ]
    );
    ui.model_action(&mut m, Action::Back);
    m.navigation.focus = 3;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = options.iter().position(|k| k == "pl_delete").unwrap();
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(
        m.navigation.modal,
        Some(reborn_core::Modal::Confirm(
            reborn_core::ConfirmAction::DeletePlaylist
        ))
    );
    let confirm: Vec<_> = ui
        .modal_rows_public(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = confirm.iter().position(|k| k != "cancel").unwrap();
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Playlist(Box::new(PlaylistRequest::Delete(
            "/data/music/Playlists/Road Trip.m3u8".into()
        )))
    );
}

/// Y2Linux #106: a song already in a playlist is not added again; #103: Clear Playlist asks first
/// and empties it, Favorites too.
#[test]
fn songs_in_a_playlist_are_not_added_twice_and_a_playlist_can_be_cleared() {
    use reborn_core::{playlist::PlaylistEdit, PlaylistRequest};
    let (mut ui, mut m) = playlists_app();
    let tracks = m.library.tracks.clone();
    let road = "/data/music/Playlists/Road Trip.m3u8";
    let pick = |ui: &mut Ui, m: &mut AppModel, songs: Vec<usize>| {
        ui.open_picker(m, songs);
        ui.picker_action(m, &tracks, &format!("pick:{road}"))
    };
    // Song 1 is in Road Trip, song 5 is not: only song 5 goes in.
    match pick(&mut ui, &mut m, vec![1, 5, 5]) {
        Effect::Playlist(request) => match *request {
            PlaylistRequest::Edit {
                edit: PlaylistEdit::Append(entries),
                ..
            } => assert_eq!(entries.len(), 1),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
    assert_eq!(ui.notice, "1 added to Road Trip, 2 already in it");
    assert_eq!(pick(&mut ui, &mut m, vec![1]), Effect::None);
    assert_eq!(ui.notice, "Already in Road Trip");
    // Clear Playlist on Favorites: the question, then the edit.
    m.navigation.focus = 1;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = (ui.modal_rows_public(&m, &tracks).into_iter())
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = options.iter().position(|k| k == "pl_clear").unwrap();
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(
        m.navigation.modal,
        Some(reborn_core::Modal::Confirm(
            reborn_core::ConfirmAction::ClearPlaylist
        ))
    );
    let confirm: Vec<_> = (ui.modal_rows_public(&m, &tracks).into_iter())
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = confirm.iter().position(|k| k != "cancel").unwrap();
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Playlist(Box::new(PlaylistRequest::Edit {
            path: "/data/music/Playlists/Favorites.m3u8".into(),
            edit: PlaylistEdit::Clear,
            create: false,
        }))
    );
    // The edit empties the file's list.
    let mut cleared = playlist(road, &["../album0/song1.flac"]);
    cleared.apply(&PlaylistEdit::Clear).unwrap();
    assert!(cleared.entries.is_empty());
}

/// Timings for a 20 000-entry playlist on a 20 000-song library
/// (`cargo test -p reborn-ui --release -- --ignored --nocapture playlist_speed`).
#[test]
#[ignore]
fn playlist_speed_on_a_large_playlist() {
    use std::time::Instant;
    let tracks: Vec<Track> = (0..20_000)
        .map(|i| Track {
            id: i,
            title: format!("Song {i}"),
            artist: format!("Artist {}", i % 400),
            album: format!("Album {}", i / 10),
            path: format!(
                "/data/music/Artist {}/Album {}/{i:05} Song.flac",
                i % 400,
                i / 10
            )
            .into(),
            duration_ms: 200_000,
            online: true,
            ..Default::default()
        })
        .collect();
    let locations: Vec<String> = (0..20_000)
        .map(|i| match i % 3 {
            0 => format!("../Artist {}/Album {}/{i:05} Song.flac", i % 400, i / 10),
            1 => format!(
                r"C:\Users\me\Music\Artist {}\Album {}\{i:05} Song.flac",
                i % 400,
                i / 10
            ),
            _ => format!("../Gone/{i} Missing.mp3"),
        })
        .collect();
    let refs: Vec<&str> = locations.iter().map(String::as_str).collect();
    let mut ui = Ui::default();
    let mut m = app(Screen::Playlist);
    m.library.tracks = tracks;
    m.settings.music_directory = "/data/music".into();
    m.navigation.filter = "/data/music/Playlists/Big.m3u8".into();
    ui.playlists
        .set_lists(vec![playlist("/data/music/Playlists/Big.m3u8", &refs)]);
    let tracks = m.library.tracks.clone();
    let started = Instant::now();
    let count = ui.row_count(&m, &tracks);
    eprintln!(
        "first open (match + rows): {:?} for {count} rows",
        started.elapsed()
    );
    let started = Instant::now();
    for _ in 0..10 {
        let _ = ui.row_count(&m, &tracks);
        let _ = ui.visible_rows(&m, &tracks, 5_000, 6);
    }
    eprintln!("a frame's lookups after that: {:?}", started.elapsed() / 10);
    let resolved = ui.resolved(&tracks, &ui.playlists.lists[0].clone());
    assert_eq!(resolved.iter().filter(|r| r.is_some()).count(), 13_334);
}

#[test]
fn smooth_scrolling_off_hides_the_rows_kept_for_the_glide() {
    // Y2Reborn #248: with Smooth Scrolling off, the row above and the row below a scrolled list
    // showed over the title bar and the status line.
    let visible = |motion: bool| {
        let ui = Ui {
            ui_motion: motion,
            ..radios()
        };
        let mut m = app(Screen::Tracks);
        m.settings.smooth_scrolling = false;
        let tracks = m.library.tracks.clone();
        m.navigation.focus = tracks.len() - 2;
        ui.draw(&m, &tracks, false);
        std::thread::sleep(std::time::Duration::from_millis(250));
        ui.draw(&m, &tracks, false);
        let mut quads: Vec<(i32, i32, u32)> = ui
            .draw(&m, &tracks, false)
            .iter()
            .filter(|q| q.color & 0xFF != 0)
            .map(|q| (q.x as i32, q.y as i32, q.color))
            .collect();
        quads.sort_unstable();
        quads
    };
    assert_eq!(
        visible(true),
        visible(false),
        "the same picture as without UI motion"
    );
}

#[test]
fn motion_waves_while_playing_slides_screens_and_glides_focus() {
    // Beta 7.2 UI motion, as the player runs it.
    let mut ui = Ui {
        ui_motion: true,
        ..radios()
    };
    let mut m = app(Screen::NowPlaying);
    let warped = |q: &[reborn_graphics::Quad]| q.iter().filter(|q| q.warp.is_some()).count();
    m.playback = reborn_core::PlaybackState::Playing;
    m.position_ms = 60_000;
    let frame = ui.draw(&m, &m.library.tracks, false);
    assert!(warped(&frame) > 20, "the played part waves");
    // Y2Reborn #197: the wave redraws at the calm rate, not the panel's full rate.
    ui.draw(&m, &m.library.tracks, false);
    std::thread::sleep(std::time::Duration::from_millis(700));
    ui.draw(&m, &m.library.tracks, false);
    assert!(
        ui.animating() && !ui.gliding(),
        "the wave keeps drawing, at the calm rate"
    );
    // …without the Interactive CPU lease: its frames fit the lowest clock.
    ui.draw(&m, &m.library.tracks, false);
    assert!(!ui.responding(), "the wave alone takes no CPU boost");
    m.playback = reborn_core::PlaybackState::Paused;
    // Paused: the wave settles flat and the frame rate drops back.
    for _ in 0..60 {
        ui.draw(&m, &m.library.tracks, false);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let flat = ui.draw(&m, &m.library.tracks, false);
    let ys: Vec<f32> = flat
        .iter()
        .filter_map(|q| q.warp.map(|w| w.corners[0][1]))
        .collect();
    let spread =
        ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread < 1.5, "flat when paused: {spread}");

    // A list: the extra rows stay hidden at rest; the focus glides.
    let mut m = app(Screen::Tracks);
    let tracks = m.library.tracks.clone();
    m.navigation.focus = 2;
    ui.draw(&m, &tracks, false);
    // Coming from Now Playing, the list slides in first.
    assert!(ui.gliding());
    std::thread::sleep(std::time::Duration::from_millis(220));
    ui.draw(&m, &tracks, false);
    ui.draw(&m, &tracks, false);
    assert!(!ui.gliding(), "nothing moves at rest");
    let rest = ui.draw(&m, &tracks, false);
    // The rows drawn to scroll in are invisible at rest.
    assert!(rest
        .iter()
        .filter(|q| q.color & 0xFF != 0)
        .all(|q| q.y < 360. && q.y + q.h > 0.));
    let focus_y = |q: &[reborn_graphics::Quad]| q.iter().find(|q| q.focus_target).unwrap().y;
    let before = focus_y(&ui.draw(&m, &tracks, false));
    ui.model_action(&mut m, Action::NavigateDown);
    let during = focus_y(&ui.draw(&m, &tracks, false));
    assert!(
        during >= before && during < before + 53.,
        "{before} → {during}"
    );
    assert!(ui.gliding());

    // A new screen slides in over the last one; one focus target only.
    let mut m = app(Screen::Home);
    ui.draw(&m, &tracks, false);
    m.navigation.focus = 1;
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Music);
    let sliding = ui.draw(&m, &tracks, false);
    assert_eq!(crate::focus_target_count(&sliding), 1);
    assert!(ui.gliding(), "the slide runs at the full frame rate");
    std::thread::sleep(std::time::Duration::from_millis(220));
    ui.draw(&m, &tracks, false);
    let rested = ui.draw(&m, &tracks, false);
    assert!(!ui.gliding() && crate::focus_target_count(&rested) == 1);
}

#[test]
fn the_screen_kept_for_a_slide_reuses_its_buffer() {
    // The last frame is kept for a slide on every redraw, while the screen changes only now and
    // then: Now Playing's 500-800 quads were copied into a new buffer 29 times a second.
    let ui = Ui {
        ui_motion: true,
        ..radios()
    };
    let m = app(Screen::Tracks);
    let quad = reborn_graphics::Quad::rect(0., 0., 1., 1., theme::color::TEXT);
    ui.slide_screens(&m, vec![quad.clone(); 100]);
    assert_eq!(ui.slide_screens(&m, vec![quad; 10]).len(), 10);
    let seen = ui.seen.borrow();
    let kept = &seen.as_ref().unwrap().3;
    assert_eq!(kept.len(), 10, "the last frame is kept");
    assert!(
        kept.capacity() >= 100,
        "in the same buffer: {}",
        kept.capacity()
    );
}

#[test]
fn the_shown_position_runs_on_for_a_track_without_a_length() {
    // A stream has no duration (0): the position moved on from the last
    // report was clamped to 1 ms, so the elapsed time sat at 0:00.
    let ui = Ui {
        ui_motion: true,
        ..radios()
    };
    let mut m = app(Screen::NowPlaying);
    let reported_a_second_ago = Some((60_000, Instant::now() - Duration::from_secs(1)));
    for (length, floor, ceiling) in [(0, 60_900, u64::MAX), (60_400, 60_400, 60_400)] {
        let mut track = m.queue[0].clone();
        track.duration_ms = length;
        m.replace_queue(vec![track], 0).unwrap();
        m.playback = reborn_core::PlaybackState::Playing;
        m.position_ms = 60_000;
        ui.position_seen.set(reported_a_second_ago);
        let shown = ui.shown_position(&m);
        assert!(
            (floor..=ceiling).contains(&shown),
            "length {length}: shown {shown}"
        );
    }
}

#[test]
fn a_long_wheel_jump_glides_only_its_last_row() {
    let ui = Ui {
        ui_motion: true,
        ..radios()
    };
    let mut m = app(Screen::Tracks);
    let tracks = m.library.tracks.clone();
    ui.draw(&m, &tracks, false);
    m.navigation.focus = tracks.len() - 1;
    ui.normalize(&mut m, &tracks);
    let frame = ui.draw(&m, &tracks, false);
    // The focused (last) row is on screen at once, not a long slide away.
    let focus = frame.iter().find(|q| q.focus_target).unwrap();
    assert!(focus.y > 0. && focus.y < 360., "{}", focus.y);
}

#[test]
fn the_update_download_draws_at_the_full_frame_rate_without_the_cpu_boost() {
    // Beta 7.6: the download drew at the spinners' calm rate (≤ 29 fps).
    let mut ui = Ui {
        ui_motion: true,
        ..radios()
    };
    let mut m = app(Screen::Settings);
    m.platform.busy = Some(reborn_core::PlatformTask::UpdateStage(None));
    ui.observe(&m);
    assert!(!ui.gliding(), "a download behind another screen stays calm");
    m.screen = Screen::Update;
    ui.observe(&m);
    assert!(ui.gliding(), "the visible download runs at the full rate");
    assert!(!ui.responding(), "and leaves the CPU clock to the download");
    m.screen_off = true;
    ui.observe(&m);
    assert!(!ui.gliding(), "nothing draws with the screen off");
    m.screen_off = false;
    m.platform.busy = None;
    ui.observe(&m);
    assert!(!ui.gliding(), "done: back to rest");
}

#[test]
fn the_download_percentage_counts_with_the_bar() {
    let ui = Ui {
        ui_motion: true,
        ..radios()
    };
    let mut m = software_update();
    m.platform.busy = Some(reborn_core::PlatformTask::UpdateStage(None));
    let live = |done| reborn_core::platform::DownloadLive {
        verifying: false,
        release: None,
        bytes_done: done,
        bytes_total: 100_000_000,
        speed_bytes_per_s: Some(3_000_000),
        seconds_left: Some(20),
        check_percent: None,
    };
    m.platform.download = Some(live(10_000_000));
    // The bar starts empty and glides; the number follows it, not the report.
    let first = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(!first.contains("10%"), "{first}");
    for _ in 0..80 {
        ui.draw(&m, &m.library.tracks, false);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let caught_up = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(caught_up.contains("10%"), "{caught_up}");
}

#[test]
fn lastfm_settings_follow_the_account_and_the_sign_in() {
    use crate::LastFmView;
    use reborn_core::LastFmRequest;
    let mut ui = radios();
    // Settings > Library (9.2.10).
    let mut m = app(Screen::SettingsLibrary);
    let row = |ui: &Ui, m: &AppModel| {
        ui.rows(m, &m.library.tracks)
            .into_iter()
            .find(|r| r.key == "lastfm")
            .expect("Last.fm row")
    };
    assert_eq!(row(&ui, &m).secondary, "Off");
    m.settings.scrobble_log = true;
    assert_eq!(row(&ui, &m).secondary, "Log file");
    // Library: Home Menu, Browsing, Scan for Music, Storage, Wi-Fi Share and Last.fm.
    assert_eq!(ui.rows(&m, &m.library.tracks).len(), 6);
    assert_eq!(select_key(&mut ui, &mut m, "lastfm"), Effect::None);
    assert_eq!(m.screen, Screen::LastFm);
    // A build without the app key: the log still works.
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.hero.expect("no key").title, "Last.fm Isn't Available");
    assert_eq!(page.rows[0].key, "scrobble_log");
    assert_eq!(
        select_key(&mut ui, &mut m, "scrobble_log"),
        Effect::SetScrobbleLog(false)
    );
    // Not signed in: phone first, password second, the log.
    ui.lastfm = LastFmView {
        available: true,
        ..Default::default()
    };
    let keys: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(keys, ["lastfm_connect", "lastfm_password", "scrobble_log"]);
    ui.lastfm.waiting = 2;
    assert_eq!(
        ui.rows(&m, &m.library.tracks)[0].secondary,
        "2 plays waiting",
        "a session Last.fm ended keeps its plays for the next sign-in"
    );
    ui.lastfm.waiting = 0;
    assert_eq!(
        select_key(&mut ui, &mut m, "lastfm_connect"),
        Effect::LastFm(LastFmRequest::Connect)
    );
    // Signing in: the code page with Cancel; the QR code is drawn.
    ui.lastfm.approval = Some(format!(
        "https://www.last.fm/api/auth/?api_key={}&token={}",
        "a".repeat(32),
        "b".repeat(32)
    ));
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.hero.expect("code").title, "Scan to Sign In");
    assert_eq!(
        select_key(&mut ui, &mut m, "lastfm_cancel"),
        Effect::LastFm(LastFmRequest::Cancel)
    );
    let draw = ui.draw(&m, &m.library.tracks, true);
    assert!(drawn_text(&draw).contains("Allow Y2Reborn"));
    // Signed in: the account, its switches, what waits, Disconnect.
    ui.lastfm = LastFmView {
        available: true,
        user: Some("luca".into()),
        waiting: 3,
        ..Default::default()
    };
    let rows = ui.rows(&m, &m.library.tracks);
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "lastfm_account",
            "lastfm_scrobble",
            "lastfm_now_playing",
            "lastfm_send",
            "scrobble_log",
            "lastfm_disconnect"
        ]
    );
    assert_eq!(rows[0].secondary, "luca");
    assert_eq!(rows[3].secondary, "3 plays waiting");
    assert_eq!(
        select_key(&mut ui, &mut m, "lastfm_scrobble"),
        Effect::SetLastFmScrobble(false)
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "lastfm_now_playing"),
        Effect::SetLastFmNowPlaying(false)
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "lastfm_send"),
        Effect::LastFm(LastFmRequest::SendNow)
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "lastfm_disconnect"),
        Effect::LastFm(LastFmRequest::Disconnect)
    );
    m.screen = Screen::SettingsLibrary;
    assert_eq!(row(&ui, &m).secondary, "luca");
}

#[test]
fn lastfm_password_sign_in_never_shows_or_prints_the_password() {
    use crate::LastFmView;
    use reborn_core::LastFmRequest;
    let mut ui = radios();
    ui.lastfm = LastFmView {
        available: true,
        ..Default::default()
    };
    let mut m = app(Screen::LastFm);
    assert_eq!(select_key(&mut ui, &mut m, "lastfm_password"), Effect::None);
    ui.keyboard.as_mut().unwrap().text = "luca".into();
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert!(matches!(
        ui.keyboard.as_ref().map(|k| &k.purpose),
        Some(crate::keyboard::Purpose::LastFmPassword { .. })
    ));
    ui.keyboard.as_mut().unwrap().text = "hunter22".into();
    let draw = ui.draw(&m, &m.library.tracks, false);
    assert!(!drawn_text(&draw).contains("hunter22"));
    let effect = ui.model_action(&mut m, Action::ContextMenu);
    assert_eq!(
        effect,
        Effect::LastFm(LastFmRequest::Login {
            username: "luca".into(),
            password: "hunter22".into()
        })
    );
    assert!(!format!("{effect:?}").contains("hunter22"));
    assert!(ui.keyboard.is_none());
}

#[test]
fn the_sd_card_as_a_usb_drive_is_a_switch_on_storage_where_the_platform_has_it() {
    use reborn_core::platform::SdCard;
    let mut ui = radios();
    let mut m = app(Screen::Storage);
    let toggle = |ui: &Ui, m: &AppModel| {
        ui.rows(m, &[])
            .into_iter()
            .find(|r| r.key == "sd_disk")
            .map(|r| (r.label, r.kind))
    };
    assert_eq!(toggle(&ui, &m), None, "a platform without the drive");
    m.platform.snapshot.sd_disk = Some(false);
    assert_eq!(
        toggle(&ui, &m),
        Some(("SD Card as a USB Stick".into(), RowKind::Toggle(false)))
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "sd_disk"),
        Effect::Platform(PlatformTask::SdDisk(true))
    );
    m.platform.snapshot.sd_disk = Some(true);
    assert_eq!(
        select_key(&mut ui, &mut m, "sd_disk"),
        Effect::Platform(PlatformTask::SdDisk(false))
    );
    // While the computer has it, Storage says where it is.
    m.platform.snapshot.storage.sd = SdCard::OnComputer;
    assert!(visible_text(&ui, &m).contains("On the computer"));
}

#[test]
fn internal_storage_setup_is_offered_only_for_a_waiting_old_library_and_confirmed_red() {
    use reborn_core::platform::{InternalSetup, SetupWait};
    let mut ui = radios();
    let mut m = app(Screen::Storage);
    assert!(!ui
        .rows(&m, &[])
        .iter()
        .any(|r| r.key == "confirm:internal_setup"));
    m.platform.snapshot.internal_setup = InternalSetup::Pending(SetupWait::Restart);
    assert!(visible_text(&ui, &m).contains("Restart to finish setting up"));
    // Report 20261019-153610: restarting on a low battery never sets it up.
    m.platform.snapshot.internal_setup = InternalSetup::Pending(SetupWait::Battery);
    assert!(visible_text(&ui, &m).contains("Connect a charger and restart"));
    m.platform.snapshot.internal_setup = InternalSetup::Waiting {
        files: 1234,
        bytes: 3_100_000_000,
    };
    let row = ui
        .rows(&m, &[])
        .into_iter()
        .find(|r| r.key == "confirm:internal_setup")
        .expect("Set Up Internal Storage row");
    assert!(row.label.contains("Set Up Internal Storage"));
    assert!(visible_text(&ui, &m).contains("1234 old files"));
    assert_eq!(
        select_key(&mut ui, &mut m, "confirm:internal_setup"),
        Effect::None
    );
    let (title, body) = ui.modal_copy(&m);
    assert_eq!(title, "Set Up Internal Storage?");
    assert!(body.contains("erased") && body.contains("Old Storage") && body.contains("restarts"));
    assert!(crate::confirm_is_danger(ConfirmAction::Platform(
        PlatformTask::InternalStorageSetup
    )));
    assert!(!crate::confirm_is_danger(ConfirmAction::Platform(
        PlatformTask::StorageBenchmark
    )));
    // Cancel has the focus; Set Up Now runs the platform task.
    assert_eq!(m.navigation.modal_focus, 0);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Platform(PlatformTask::InternalStorageSetup)
    );
    // A stale question cannot erase anything once the platform no longer waits.
    m.navigation.modal = Some(Modal::Confirm(ConfirmAction::Platform(
        PlatformTask::InternalStorageSetup,
    )));
    m.platform.snapshot.internal_setup = InternalSetup::NotNeeded;
    assert!(!ui.modal_rows_public(&m, &[])[1].enabled);
}

#[test]
fn a_card_with_errors_plays_and_offers_a_confirmed_repair() {
    use reborn_core::platform::{SdCard, VolumeSpace};
    let mut ui = Ui::default();
    let mut m = app(Screen::Storage);
    m.platform.snapshot.observed = true;
    m.platform.snapshot.storage.sd = SdCard::Ready(VolumeSpace::default());
    assert!(!ui
        .rows(&m, &[])
        .iter()
        .any(|r| r.key == "confirm:sd_repair"));
    m.platform.snapshot.storage.sd = SdCard::ReadOnly(VolumeSpace::default());
    assert!(visible_text(&ui, &m).contains("Has errors · Playing only"));
    let row = ui
        .rows(&m, &[])
        .into_iter()
        .find(|r| r.key == "confirm:sd_repair")
        .expect("Repair SD Card row");
    assert_eq!(row.label, "Repair SD Card");
    assert_eq!(
        select_key(&mut ui, &mut m, "confirm:sd_repair"),
        Effect::None
    );
    let (title, body) = ui.modal_copy(&m);
    assert_eq!(title, "Repair SD Card?");
    assert!(body.contains("shortened or removed") && body.contains("30 %"));
    assert!(crate::confirm_is_danger(ConfirmAction::Platform(
        PlatformTask::SdRepair
    )));
    // Cancel has the focus; Repair runs the platform task.
    assert_eq!(m.navigation.modal_focus, 0);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Platform(PlatformTask::SdRepair)
    );
    // A stale question cannot run once the card is fine (or gone).
    m.navigation.modal = Some(Modal::Confirm(ConfirmAction::Platform(
        PlatformTask::SdRepair,
    )));
    m.platform.snapshot.storage.sd = SdCard::Ready(VolumeSpace::default());
    assert!(!ui.modal_rows_public(&m, &[])[1].enabled);
    // A refused card (ext4 with errors) and an unfinished check are repairable too.
    m.navigation.modal = None;
    m.platform.snapshot.storage.sd = SdCard::Unchecked(VolumeSpace::default());
    assert!(visible_text(&ui, &m).contains("Not checked"));
    assert!(ui
        .rows(&m, &[])
        .iter()
        .any(|r| r.key == "confirm:sd_repair"));
}

#[test]
fn radio_firmware_page_names_the_right_place_and_a_space_refusal() {
    use reborn_core::platform::RadioFirmware;
    let ui = radios();
    let mut m = app(Screen::Wifi);
    m.platform.snapshot.radio_firmware = RadioFirmware::Missing;
    assert!(visible_text(&ui, &m).contains("Firmware drive"));
    m.platform.snapshot.firmware_in_internal = true;
    assert!(visible_text(&ui, &m).contains("Firmware folder on Internal Storage"));
    m.platform.snapshot.firmware_no_space = true;
    let text = visible_text(&ui, &m);
    assert!(text.contains("Not Enough Space") && text.contains("SD card"));
}

#[test]
fn holding_select_on_the_install_id_shows_it_large() {
    // Y2Linux #153: the ID in the row is small; holding Select shows it alone, large.
    use reborn_core::platform::ReportState;
    let mut ui = radios();
    let mut m = app(Screen::ErrorReports);
    m.platform.snapshot.observed = true;
    m.platform.snapshot.reports = Some(ReportState {
        enabled: Some(true),
        install_id: Some("da2c48ea-218a-40c6-b0fc-144cbff777de".into()),
        upload: true,
        ..Default::default()
    });
    let rows = ui.rows(&m, &m.library.tracks);
    m.navigation.focus = rows.iter().position(|r| r.label == "Install ID").unwrap();
    ui.model_action(&mut m, Action::ContextMenu);
    assert_eq!(m.screen, Screen::ValueDetail);
    assert!(ui.showing_install_id(&m));
    assert_eq!(m.navigation.modal, None, "no new-ID question");
    let text = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(
        text.contains("DA2C48EA") && text.contains("report a problem"),
        "{text}"
    );
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::ErrorReports);
    assert!(!ui.showing_install_id(&m));
}

#[test]
fn error_reports_page_switches_sends_and_names_the_last_report() {
    use reborn_core::platform::{ReportLast, ReportState};
    let mut ui = radios();
    // About & Updates names the state; an older platform has no row.
    let mut m = app(Screen::Update);
    m.platform.snapshot.observed = true;
    let labels = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &m.library.tracks)
            .into_iter()
            .map(|r| r.label)
            .collect()
    };
    assert!(!labels(&ui, &m).contains(&"Error Reports".to_owned()));
    m.platform.snapshot.reports = Some(ReportState {
        upload: true,
        ..Default::default()
    });
    let row = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .find(|r| r.label == "Error Reports")
        .unwrap();
    assert_eq!(row.secondary, "Not Set");
    assert_eq!(select_key(&mut ui, &mut m, "error_reports"), Effect::None);
    assert_eq!(m.screen, Screen::ErrorReports);
    // Off: the switch turns it on; nothing can be sent yet; no ID shown.
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[0].kind, RowKind::Toggle(false));
    assert!(
        !rows
            .iter()
            .find(|r| r.key == "report_send")
            .unwrap()
            .enabled
    );
    assert!(!rows.iter().any(|r| r.label == "Install ID"));
    assert!(visible_text(&ui, &m).contains("nothing is collected or sent"));
    assert_eq!(
        select_key(&mut ui, &mut m, "report_toggle"),
        Effect::Platform(PlatformTask::ReportEnable(true))
    );
    // On, with a queued report.
    m.platform.snapshot.reports = Some(ReportState {
        enabled: Some(true),
        install_id: Some("da2c48ea-218a-40c6-b0fc-144cbff777de".into()),
        queued: 1,
        last: Some(ReportLast {
            trigger: "reborn_crash".into(),
            state: "queued".into(),
            ..Default::default()
        }),
        upload: true,
        destinations: Vec::new(),
    });
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[0].kind, RowKind::Toggle(true));
    assert_eq!(
        rows.iter()
            .find(|r| r.label == "Install ID")
            .unwrap()
            .secondary,
        "DA2C48EA"
    );
    assert!(visible_text(&ui, &m).contains("player app crash"));
    assert_eq!(
        select_key(&mut ui, &mut m, "report_toggle"),
        Effect::Platform(PlatformTask::ReportEnable(false))
    );
    assert_eq!(select_key(&mut ui, &mut m, "report_info"), Effect::None);
    let text = visible_text(&ui, &m);
    assert!(
        text.contains("Never your music") && text.contains("kept 180 days") && !text.contains('…')
    );
    m.navigation.filter.clear();
    // A new ID is confirmed first.
    assert_eq!(
        select_key(&mut ui, &mut m, "confirm:report_new_id"),
        Effect::None
    );
    assert_eq!(
        m.navigation.modal,
        Some(Modal::Confirm(ConfirmAction::Platform(
            PlatformTask::ReportNewId
        )))
    );
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        ui.model_action(&mut m, Action::Select),
        Effect::Platform(PlatformTask::ReportNewId)
    );
    // Send Report Now: at once, no topic (every report holds everything); the
    // page shows the progress, with nothing to press meanwhile.
    assert_eq!(
        select_key(&mut ui, &mut m, "report_send"),
        Effect::Platform(PlatformTask::ReportSend)
    );
    assert_eq!(m.screen, Screen::ErrorReports);
    m.platform.busy = Some(PlatformTask::ReportSend);
    assert!(visible_text(&ui, &m).contains("Preparing the Report"));
    assert!(ui.rows(&m, &m.library.tracks).is_empty());
    m.platform.busy = None;
    // What became of the last report, in the uploader's words.
    for (state, text) in [
        ("sent", "Last report (sent by you) sent."),
        ("failed", "Last report (sent by you) couldn't be sent yet."),
        ("dropped", "Last report (sent by you) couldn't be sent."),
    ] {
        if let Some(r) = m.platform.snapshot.reports.as_mut() {
            r.queued = 0;
            r.last = Some(ReportLast {
                trigger: "manual".into(),
                state: state.into(),
                ..Default::default()
            });
        }
        assert!(visible_text(&ui, &m).contains(text), "{state}");
    }
}

#[test]
fn without_an_uploader_reports_are_saved_to_the_chosen_storage() {
    use reborn_core::platform::{ReportDestination, ReportLast, ReportState};
    let mut ui = radios();
    let mut m = app(Screen::Update);
    m.platform.snapshot.observed = true;
    m.platform.snapshot.reports = Some(ReportState {
        destinations: vec![ReportDestination::Internal, ReportDestination::Sd],
        ..Default::default()
    });
    // No upload: no On/Off on About & Updates, no switch, no Send Report Now.
    let row = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .find(|r| r.label == "Error Reports")
        .unwrap();
    assert_eq!(row.secondary, "");
    assert_eq!(select_key(&mut ui, &mut m, "error_reports"), Effect::None);
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(labels, ["Save Report", "What Is Saved"]);
    assert!(visible_text(&ui, &m).contains("for you to send"));
    assert_eq!(select_key(&mut ui, &mut m, "report_info"), Effect::None);
    let text = visible_text(&ui, &m);
    assert!(text.contains("Attach the file") && !text.contains("Wi-Fi, kept"));
    ui.model_action(&mut m, Action::Back);
    // Save Report: where (no topic: a saved report has everything), then back
    // on the page itself.
    assert_eq!(select_key(&mut ui, &mut m, "report_save"), Effect::None);
    let labels: Vec<_> = ui
        .rows(&m, &m.library.tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(labels, ["Internal Storage", "SD Card"]);
    assert_eq!(
        crate::screens::screen_title(&m),
        "Error Reports › Save Report"
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "report_dest:sd"),
        Effect::Platform(PlatformTask::ReportSave(ReportDestination::Sd))
    );
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::ErrorReports, "")
    );
    m.platform.busy = Some(PlatformTask::ReportSave(ReportDestination::Sd));
    assert!(visible_text(&ui, &m).contains("Preparing the Report"));
    m.platform.busy = None;
    m.platform.snapshot.reports = Some(ReportState {
        destinations: vec![ReportDestination::Internal],
        last: Some(ReportLast {
            trigger: "manual".into(),
            state: "saved".into(),
            destination: Some(ReportDestination::Sd),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(visible_text(&ui, &m).contains("saved to SD Card"));
    // Back leaves the page for About & Updates, not the pickers.
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::Update);
    // Nothing writable: the picker says so.
    m.platform.snapshot.reports = Some(ReportState::default());
    assert_eq!(select_key(&mut ui, &mut m, "error_reports"), Effect::None);
    assert_eq!(select_key(&mut ui, &mut m, "report_save"), Effect::None);
    assert!(visible_text(&ui, &m).contains("No Storage Available"));
}

#[test]
fn the_error_report_question_records_no_as_well_as_yes() {
    let mut ui = radios();
    for (step, expected) in [(0, false), (1, true)] {
        let mut m = app(Screen::Home);
        m.navigation.modal = Some(Modal::Confirm(ConfirmAction::ReportsQuestion));
        m.navigation.modal_focus = 0;
        let rows = ui.modal_rows_public(&m, &[]);
        let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["No Thanks", "Send Reports"]);
        assert!(ui.modal_copy(&m).0.contains("Help Improve Y2Linux"));
        for _ in 0..step {
            ui.model_action(&mut m, Action::WheelClockwise(1));
        }
        assert_eq!(
            ui.model_action(&mut m, Action::Select),
            Effect::Platform(PlatformTask::ReportEnable(expected))
        );
        assert_eq!(m.navigation.modal, None);
    }
}

#[test]
fn the_loud_volume_warning_defaults_to_cancel_and_allows_on_confirm() {
    let mut ui = radios();
    for (step, expected) in [(0, Effect::None), (1, Effect::AllowLoudVolume)] {
        let mut m = app(Screen::Home);
        m.navigation.modal = Some(Modal::Confirm(ConfirmAction::LoudVolume));
        m.navigation.modal_focus = 0;
        let rows = ui.modal_rows_public(&m, &[]);
        let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Cancel", "Raise Volume"]);
        assert!(ui.modal_copy(&m).1.contains("damage your hearing"));
        for _ in 0..step {
            ui.model_action(&mut m, Action::WheelClockwise(1));
        }
        assert_eq!(ui.model_action(&mut m, Action::Select), expected);
        assert_eq!(m.navigation.modal, None);
    }
}

#[test]
fn a_running_report_shows_its_steps_percent_and_what_happens() {
    use reborn_core::platform::{ReportDestination, ReportLive, ReportState, ReportStep};
    let mut ui = radios();
    ui.motion_fixed = true;
    let mut m = app(Screen::ErrorReports);
    m.platform.snapshot.observed = true;
    m.platform.snapshot.reports = Some(ReportState {
        enabled: Some(true),
        upload: true,
        destinations: vec![ReportDestination::Sd],
        ..Default::default()
    });
    let drawn = |m: &AppModel| drawn_text(&ui.draw(m, &m.library.tracks, false));
    // Before the platform's first record.
    m.platform.busy = Some(PlatformTask::ReportSend);
    let text = drawn(&m);
    assert!(text.contains("Starting") && text.contains("Collect") && text.contains("Send"));
    let live = |step, percent, bytes: Option<(u64, u64)>| ReportLive {
        step,
        percent,
        seconds_left: Some(14),
        bytes_done: bytes.map(|b| b.0),
        bytes_total: bytes.map(|b| b.1),
    };
    m.platform.report = Some(live(ReportStep::Clean, 47., None));
    let text = drawn(&m);
    assert!(text.contains("Removing Personal Details") && text.contains("47%"));
    assert!(text.contains("About 15 seconds left"));
    m.platform.report = Some(live(ReportStep::Finish, 91., Some((260_000, 503_213))));
    let text = drawn(&m);
    assert!(text.contains("Sending the Report") && text.contains("260 of 504 KB"));
    // Saving: the last step is Save and names the storage.
    m.platform.busy = Some(PlatformTask::ReportSave(ReportDestination::Sd));
    m.platform.report = Some(live(ReportStep::Finish, 88., None));
    let text = drawn(&m);
    assert!(
        text.contains("Saving to SD Card") && text.contains("Save") && !text.contains("Sending")
    );
    // Done: the page is back.
    m.platform.busy = None;
    m.platform.report = None;
    assert!(drawn(&m).contains("Send Report Now"));
}

#[test]
fn cjk_titles_draw_from_the_runtime_glyph_page_or_show_the_replacement() {
    use reborn_graphics::Tex;
    let mut m = app(Screen::NowPlaying);
    for t in m.library.tracks.iter_mut() {
        t.title = "残酷な天使のテーゼ".into();
        t.artist = "아이유".into();
    }
    m.replace_queue(m.library.tracks.clone(), 0).unwrap();
    let ui = Ui::default();
    let quads = ui.draw(&m, &m.library.tracks, true);
    let runtime: Vec<_> = quads.iter().filter(|q| q.tex == Tex::Glyphs).collect();
    if glyph_cache::available() {
        assert!(runtime.len() >= 12, "{} runtime glyphs", runtime.len());
        assert!(runtime.iter().all(|q| {
            let [x, y, w, h] = q.src.map(usize::from);
            w > 0
                && h > 0
                && x + w <= reborn_graphics::GLYPH_PAGE
                && y + h <= reborn_graphics::GLYPH_PAGE
        }));
        assert!(!drawn_text(&quads).contains('\u{FFFD}'));
        // Drawn again, every glyph is a cache hit at the same place.
        let again = ui.draw(&m, &m.library.tracks, true);
        let srcs = |q: &[reborn_graphics::Quad]| {
            q.iter()
                .filter(|q| q.tex == Tex::Glyphs)
                .map(|q| q.src)
                .collect::<Vec<_>>()
        };
        assert_eq!(srcs(&again), srcs(&quads));
    } else {
        assert!(runtime.is_empty());
        assert!(drawn_text(&quads).contains('\u{FFFD}'));
    }
}

#[test]
fn music_queues_skip_audiobooks_and_songs_play_in_list_order() {
    // Y2Linux #58: audiobook parts never join a music queue; Y2Reborn #21:
    // a song picked on Songs is followed by the row below it.
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    for (i, t) in m.library.tracks.iter_mut().enumerate() {
        t.title = format!("Song {}", 8 - i);
        t.genre = "Jazz".into();
        t.book = i >= 6;
    }
    let rows = ui.rows(&m, &m.library.tracks);
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "play:collection",
            "shuffle:collection",
            "track:5",
            "track:4",
            "track:3",
            "track:2",
            "track:1",
            "track:0"
        ]
    );
    match select_key(&mut ui, &mut m, "track:3") {
        Effect::PlayCollection {
            selected, members, ..
        } => {
            assert_eq!(selected, 3);
            assert_eq!(members, [5, 4, 3, 2, 1, 0]);
        }
        other => panic!("{other:?}"),
    }
    let mut m = app(Screen::Albums);
    for (i, t) in m.library.tracks.iter_mut().enumerate() {
        t.genre = "Jazz".into();
        t.book = i >= 6;
    }
    m.navigation.filter = "genre:Jazz".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows[0].secondary, "6 songs");
    match select_key(&mut ui, &mut m, "shuffle:collection") {
        Effect::PlayCollection {
            members, shuffle, ..
        } => {
            assert_eq!(shuffle, ShuffleMode::Songs);
            assert_eq!(members, [0, 1, 2, 3, 4, 5]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_long_message_takes_two_lines_instead_of_being_cut() {
    // Y2Linux #55 (recovery screen) had the same fault in Reborn's toasts.
    let mut ui = radios();
    let m = app(Screen::Tracks);
    ui.flash("Couldn't reach the update server. Try again in a moment.");
    let text = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(text.contains("Couldn") && text.contains("moment.") && !text.contains('…'));
}

#[test]
fn balance_opens_on_the_current_side_and_sets_it() {
    // A hearing difference between the ears: Settings > Sound > Balance.
    let mut ui = radios();
    let mut m = app(Screen::SettingsAudio);
    let rows = ui.rows(&m, &m.library.tracks);
    let row = rows.iter().find(|r| r.key == "balance").unwrap();
    assert_eq!(row.secondary, "Center");
    assert_eq!(select_key(&mut ui, &mut m, "balance"), Effect::None);
    assert_eq!(m.screen, Screen::Balance);
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 21);
    assert_eq!(rows[0].label, "Left +10 dB");
    assert_eq!(rows[m.navigation.focus].label, "Center");
    assert_eq!(rows[20].label, "Right +10 dB");
    assert_eq!(
        select_key(&mut ui, &mut m, "balance_set:-1"),
        Effect::SetBalance(-1)
    );
    m.settings.balance = -1;
    m.screen = Screen::SettingsAudio;
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(
        rows.iter().find(|r| r.key == "balance").unwrap().secondary,
        "Left +1 dB"
    );
}

#[test]
fn a_collaboration_album_shows_once_under_each_of_its_artists() {
    // Y2Reborn #38 / Y2Linux #40: "Calvin Harris;Kelis" and "feat." tags
    // were artists of their own, each listing the album again.
    let collaboration = |screen| {
        let mut m = app(screen);
        for (t, artist) in m.library.tracks.iter_mut().zip([
            "Calvin Harris;Frank Ocean",
            "Calvin Harris feat. Kelis",
            "Calvin Harris",
        ]) {
            t.artist = artist.into();
            t.album = "Funk Wav Bounces".into();
            t.album_artist = "Calvin Harris".into();
        }
        m
    };
    let ui = radios();
    let m = collaboration(Screen::Artists);
    let rows = ui.rows(&m, &m.library.tracks);
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "artist:Calvin Harris",
            "artist:Élodie · Μουσική · Музыка · 音楽",
            "artist:Frank Ocean",
            "artist:Kelis"
        ]
    );
    assert_eq!(rows[0].secondary, "1 album");
    let mut m = collaboration(Screen::Artist);
    m.navigation.filter = "artist:Calvin Harris".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 3, "Play, Shuffle and the album once");
    assert!(rows[0].secondary.starts_with("3 songs"));
    assert_eq!(rows[2].key, "album:Calvin Harris\u{1f}Funk Wav Bounces");
    m.navigation.filter = "artist:Kelis".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 3);
    assert!(rows[0].secondary.starts_with("1 song ·"));
    // Search finds the guest as an artist; Go to Artist opens the first name.
    let found = ui
        .catalog
        .borrow_mut()
        .index
        .search(&m.library.tracks, "kel");
    assert_eq!(found.artists, vec![("Kelis".to_owned(), 1, 1)]);
    assert_eq!(artist_filter(&m.library.tracks[1]), "artist:Calvin Harris");
}

#[test]
fn joined_genres_split_and_joined_artists_read_with_commas() {
    // Y2Linux #40: "Jazz;R&B" was a genre of its own, and song rows showed
    // "Lauryn Hill;Mary J. Blige" as tagged.
    let tagged = |screen| {
        let mut m = app(screen);
        for (t, genre) in m.library.tracks.iter_mut().zip(["Jazz;R&B", "Jazz", "R&B"]) {
            t.genre = genre.into();
        }
        m.library.tracks[0].artist = "Lauryn Hill;Mary J. Blige".into();
        m
    };
    let ui = radios();
    let m = tagged(Screen::Genres);
    let rows = ui.rows(&m, &m.library.tracks);
    let jazz = rows.iter().find(|r| r.key == "genre:Jazz").unwrap();
    assert!(jazz.secondary.ends_with("2 songs"), "{}", jazz.secondary);
    assert!(rows.iter().any(|r| r.key == "genre:R&B"));
    assert!(!rows.iter().any(|r| r.key.contains(';')));
    let mut m = tagged(Screen::Tracks);
    m.navigation.filter = "genre:R&B".into();
    let rows = ui.rows(&m, &m.library.tracks);
    let song = rows.iter().find(|r| r.key == "track:0").unwrap();
    assert_eq!(song.secondary, "Lauryn Hill, Mary J. Blige");
    assert!(rows.iter().any(|r| r.key == "track:2"));
    assert!(!rows.iter().any(|r| r.key == "track:1"));
}

#[test]
fn a_song_tagged_pop_slash_rock_is_in_pop_and_in_rock() {
    // Y2Reborn #124: Picard's "Pop/Rock" was a genre of its own.
    let tagged = |screen| {
        let mut m = app(screen);
        for (t, genre) in m.library.tracks.iter_mut().zip(["Pop/Rock", "Pop", "Rock"]) {
            t.genre = genre.into();
        }
        m
    };
    let ui = radios();
    let m = tagged(Screen::Genres);
    let rows = ui.rows(&m, &m.library.tracks);
    let pop = rows.iter().find(|r| r.key == "genre:Pop").unwrap();
    assert!(pop.secondary.ends_with("2 songs"), "{}", pop.secondary);
    assert!(rows.iter().any(|r| r.key == "genre:Rock"));
    assert!(!rows.iter().any(|r| r.key.contains('/')));
    let mut m = tagged(Screen::Tracks);
    m.navigation.filter = "genre:Rock".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert!(rows.iter().any(|r| r.key == "track:0"));
    assert!(rows.iter().any(|r| r.key == "track:2"));
    assert!(!rows.iter().any(|r| r.key == "track:1"));
    // A place saved before the split still shows its songs.
    m.navigation.filter = "genre:Pop/Rock".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert!(rows.iter().any(|r| r.key == "track:0"));
}

/// The search page rebuilt per keystroke on a 20 000-song library
/// (`cargo test -p reborn-ui --release -- --ignored --nocapture search_page_speed`).
#[test]
#[ignore]
fn search_page_speed_on_a_large_library() {
    let mut ui = Ui::default();
    let tracks = crate::search::speed::large_library();
    let mut m = app(Screen::Home);
    m.library.tracks = tracks.clone();
    select_key(&mut ui, &mut m, "search");
    // The index is built when the search opens (here for this copy).
    ui.search_typed(&mut m, &tracks);
    let mut worst = std::time::Duration::ZERO;
    for text in [
        "t", "th", "the", "the ", "the l", "the li", "the l", "the", "t",
    ] {
        ui.keyboard.as_mut().unwrap().text = text.to_owned();
        let started = std::time::Instant::now();
        ui.search_typed(&mut m, &tracks);
        let searched = started.elapsed();
        let frame = ui.draw(&m, &tracks, false);
        let took = started.elapsed();
        worst = worst.max(took);
        eprintln!(
            "{text:>8}: search {searched:>10?}, with frame {took:>10?}: {} rows, {} quads",
            ui.row_count(&m, &tracks),
            frame.len()
        );
    }
    eprintln!("worst keystroke (search + frame): {worst:?}");
}

/// Open the menu on the focused row and choose `menu_key` in it.
fn menu_select(ui: &mut Ui, m: &mut AppModel, menu_key: &str) -> Effect {
    ui.model_action(m, Action::ContextMenu);
    let tracks = m.library.tracks.clone();
    let rows = ui.modal_rows_public(m, &tracks);
    m.navigation.modal_focus = rows
        .iter()
        .position(|r| r.key == menu_key)
        .unwrap_or_else(|| panic!("{menu_key} not in {rows:?}"));
    ui.model_action(m, Action::Select)
}

#[test]
fn up_next_opens_on_the_song_playing_with_history_above_and_its_parts_named() {
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    let tracks = m.library.tracks.clone();
    m.step(1);
    m.step(1); // Song 2 plays
    m.note_played(&tracks[0]);
    m.note_played(&tracks[1]);
    m.queue_source = "Album 0".into();
    m.queue_last(vec![tracks[7].clone()]).unwrap();
    // Now Playing's menu names the song that comes next: yours first.
    ui.model_action(&mut m, Action::Select);
    let rows = ui.modal_rows_public(&m, &tracks);
    let up_next = rows.iter().position(|r| r.key == "show_queue").unwrap();
    assert_eq!(rows[up_next].secondary, "Song 7");
    m.navigation.modal_focus = up_next;
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Queue);
    let rows = ui.rows(&m, &tracks);
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys[..7],
        [
            "heading:history",
            "hist:0",
            "hist:1",
            "queue:3",
            "heading:queue",
            "queue:10",
            "heading:source"
        ]
    );
    assert_eq!(rows[6].label, "Next from Album 0");
    assert_eq!(rows[6].secondary, "6");
    assert_eq!(m.navigation.focus, 3, "it opens on the song playing");
    // Down skips the heading: your song.
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 5);
    // A song from the history plays now.
    m.navigation.focus = 1;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::PlayNow(0));
    assert_eq!(m.screen, Screen::NowPlaying);
}

/// Save Up Next as Playlist names each queued song by its place in the library, in the queue's
/// order (found in the index Up Next keeps, not by a pass over the library for each song).
#[test]
fn up_next_saved_as_a_playlist_holds_its_songs_in_order() {
    use reborn_core::PlaylistRequest;
    let mut ui = radios();
    let mut m = app(Screen::Queue);
    let tracks = m.library.tracks.clone();
    let queue = [4, 2, 7].map(|i| tracks[i].clone()).to_vec();
    m.replace_queue(queue, 0).unwrap();
    m.navigation.focus = 0;
    assert_eq!(menu_select(&mut ui, &mut m, "save_queue"), Effect::None);
    ui.keyboard.as_mut().unwrap().text = "Road Trip".into();
    assert_eq!(
        ui.model_action(&mut m, Action::ContextMenu),
        Effect::Playlist(Box::new(PlaylistRequest::Create {
            name: "Road Trip".into(),
            tracks: vec![4, 2, 7]
        }))
    );
}

#[test]
fn a_button_set_to_up_next_opens_it_on_the_song_playing() {
    use reborn_core::buttons::Command;
    let mut ui = radios();
    let mut m = app(Screen::Home);
    let tracks = m.library.tracks.clone();
    m.step(1);
    m.step(1); // Song 2 plays
    m.note_played(&tracks[0]);
    m.note_played(&tracks[1]);
    assert_eq!(
        ui.model_action(&mut m, Action::Command(Command::Queue)),
        Effect::None
    );
    assert_eq!(m.screen, Screen::Queue);
    // The history heading, the two songs played, then the song playing.
    let rows = ui.rows(&m, &tracks);
    assert_eq!(rows[m.navigation.focus].label, "Song 2");
    assert_eq!(m.navigation.focus, 3);
}

#[test]
fn up_from_the_first_song_under_a_heading_wraps_when_lists_wrap_everywhere() {
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    let tracks = m.library.tracks.clone();
    m.step(1);
    m.step(1);
    m.note_played(&tracks[0]);
    m.note_played(&tracks[1]);
    m.screen = Screen::Queue;
    m.settings.wrap_around = WrapAround::Everywhere;
    ui.normalize(&mut m, &tracks);
    let rows = ui.rows(&m, &tracks);
    assert_eq!(rows[0].key, "heading:history", "row 0 is a heading");
    let last = rows.len() - 1;
    // The first song is row 1: Up wraps to the end, as it does from row 0 of a
    // list with no heading.
    m.navigation.focus = 1;
    ui.model_action(&mut m, Action::NavigateUp);
    assert_eq!(m.navigation.focus, last, "Up from the first song wraps");
    // And Down from the end comes back to it.
    ui.model_action(&mut m, Action::NavigateDown);
    assert_eq!(m.navigation.focus, 1, "Down from the end skips the heading");
    // With wrapping off it holds.
    m.settings.wrap_around = WrapAround::Off;
    ui.model_action(&mut m, Action::NavigateUp);
    assert_eq!(m.navigation.focus, 1, "Off: the end holds");
}

#[test]
fn a_moved_song_follows_the_wheel_until_select_puts_it_down() {
    let mut ui = radios();
    let mut m = app(Screen::Queue);
    let tracks = m.library.tracks.clone();
    // The song playing, the source's heading, then queue index 1 at row 2.
    m.navigation.focus = 2;
    assert_eq!(menu_select(&mut ui, &mut m, "queue_move"), Effect::None);
    assert_eq!(ui.list_title(&m), "Moving");
    let id = m.queue_entry_ids[1];
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(3)),
        Effect::QueueMove { index: 1, delta: 1 },
        "one place per detent"
    );
    // The player moves it; the focus follows it there.
    assert!(m.move_entry(id, false));
    ui.normalize(&mut m, &tracks);
    assert_eq!(m.navigation.focus, 3);
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(ui.list_title(&m), "Up Next");
    // Down again is an ordinary step now.
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 4);
}

#[test]
fn up_next_keeps_the_focused_song_when_rows_move_under_it() {
    let mut ui = radios();
    let mut m = app(Screen::Queue);
    let tracks = m.library.tracks.clone();
    let key = |ui: &Ui, m: &AppModel| ui.rows(m, &tracks)[m.navigation.focus].key.clone();
    // The song playing, the source's heading, then its songs: the second one.
    m.navigation.focus = 3;
    ui.normalize(&mut m, &tracks);
    let second = key(&ui, &m);
    // Play Next puts it under a new Queue heading; the old row is now the
    // source's heading, which used to send the focus to the top (#32).
    let id = m.queue_entry_ids[2];
    assert_eq!(m.entries_next(&[id]), 1);
    ui.normalize(&mut m, &tracks);
    assert_eq!(key(&ui, &m), second);
    assert_eq!(m.navigation.focus, 2);
    // The song ends: the focus stays on it, now the song playing.
    m.step(1);
    ui.normalize(&mut m, &tracks);
    assert_eq!(key(&ui, &m), second);
    // The wheel moves the focus as before.
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_ne!(key(&ui, &m), second);
    // A removed song leaves the focus nearby, not at the top.
    let at = m.navigation.focus;
    let gone = Ui::entry_of(&m, &key(&ui, &m)).unwrap();
    m.remove_entries(&[gone]);
    ui.normalize(&mut m, &tracks);
    assert!(
        m.navigation.focus + 1 >= at,
        "{} from {at}",
        m.navigation.focus
    );
}

#[test]
fn select_songs_chooses_rows_then_acts_on_them_together() {
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    m.navigation.focus = 4;
    assert_eq!(menu_select(&mut ui, &mut m, "select_songs"), Effect::None);
    // Up one and choose it too; Select toggles, it never plays.
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert_eq!(ui.list_title(&m), "2 Selected");
    let first = ui.rows(&m, &m.library.tracks.clone())[3].key.clone();
    let second = ui.rows(&m, &m.library.tracks.clone())[4].key.clone();
    let index = |k: &str| k.strip_prefix("track:").unwrap().parse::<usize>().unwrap();
    // Hold Select: what to do with them, in the list's order.
    assert_eq!(
        menu_select(&mut ui, &mut m, "sel_queue"),
        Effect::AddToQueueCollection(vec![index(&first), index(&second)])
    );
    assert!(ui.selection.is_none(), "done after acting");
    // Back ends choosing without leaving the list.
    menu_select(&mut ui, &mut m, "select_songs");
    ui.model_action(&mut m, Action::Back);
    assert!(ui.selection.is_none());
    assert_eq!(m.screen, Screen::Tracks);
    // Up Next: two songs removed together, the song playing never chosen.
    let mut m = app(Screen::Queue);
    m.navigation.focus = 2;
    menu_select(&mut ui, &mut m, "select_songs");
    ui.model_action(&mut m, Action::WheelClockwise(1));
    ui.model_action(&mut m, Action::Select);
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::Select);
    assert_eq!(ui.list_title(&m), "2 Selected");
    assert_eq!(
        menu_select(&mut ui, &mut m, "sel_remove"),
        Effect::QueueRemoveEntries(vec![m.queue_entry_ids[1], m.queue_entry_ids[2]])
    );
}

#[test]
fn albums_artists_genres_and_search_results_queue_as_a_whole() {
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    let tracks = m.library.tracks.clone();
    let rows = ui.rows(&m, &tracks);
    m.navigation.focus = 1;
    let album = rows[1].key.clone();
    let members: Vec<usize> = (0..9)
        .filter(|&i| tracks[i].album == rows[1].label)
        .collect();
    assert_eq!(members.len(), 3);
    ui.model_action(&mut m, Action::ContextMenu);
    let menu: Vec<String> = ui
        .modal_rows_public(&m, &tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert_eq!(
        menu,
        [
            "Play",
            "Shuffle",
            "Play Next",
            "Add to Queue",
            "Add to Playlist…"
        ]
    );
    m.navigation.modal = None;
    assert_eq!(
        menu_select(&mut ui, &mut m, "group_next"),
        Effect::PlayNextCollection(members.clone()),
        "{album}"
    );
    m.navigation.focus = 1;
    assert_eq!(
        menu_select(&mut ui, &mut m, "group_play"),
        Effect::PlayCollection {
            selected: members[0],
            members,
            shuffle: ShuffleMode::Off,
            source: rows[1].label.clone(),
            origin: Some(reborn_core::QueueOrigin {
                screen: Screen::Album,
                filter: rows[1].key.clone(),
            }),
        }
    );
    // The search's Play All row: its songs, named after the search.
    let mut m = app(Screen::Search);
    m.navigation.filter = "song".into();
    let rows = ui.rows(&m, &tracks);
    m.navigation.focus = rows
        .iter()
        .position(|r| r.key == "search_play_all")
        .unwrap();
    match menu_select(&mut ui, &mut m, "group_shuffle") {
        Effect::PlayCollection {
            members,
            shuffle,
            source,
            ..
        } => {
            assert_eq!(members.len(), 9);
            assert_eq!(shuffle, ShuffleMode::Songs);
            assert_eq!(source, "Search “song”");
        }
        other => panic!("{other:?}"),
    }
}

/// The search's Play All menu for `filter`: its title and song count.
fn search_play_all_subject(ui: &Ui, m: &mut AppModel, filter: &str) -> (String, String) {
    m.navigation.filter = filter.into();
    ui.menu_subject(m, &m.library.tracks, catalog::SEARCH_PLAY_ALL)
        .unwrap()
}

#[test]
fn the_search_play_all_menu_counts_this_search_not_the_last() {
    let ui = radios();
    let mut m = app(Screen::Search);
    m.library.tracks[0].title = "Rain".into();
    m.library.tracks[1].title = "Rain Again".into();
    let song = search_play_all_subject(&ui, &mut m, "song");
    assert_eq!(song.1, "7 songs");
    let rain = search_play_all_subject(&ui, &mut m, "rain");
    assert_eq!(rain.1, "2 songs");
}

#[test]
fn the_search_play_all_menu_on_see_all_is_named_after_what_was_typed() {
    let ui = radios();
    let mut m = app(Screen::Search);
    let (title, _) = search_play_all_subject(&ui, &mut m, "song\u{1f}songs");
    assert_eq!(title, "Search “song”");
}

/// A menu's labels; the menu closes again.
fn menu_labels(ui: &mut Ui, m: &mut AppModel) -> Vec<String> {
    ui.model_action(m, Action::ContextMenu);
    let tracks = m.library.tracks.clone();
    let labels = ui
        .modal_rows_public(m, &tracks)
        .into_iter()
        .map(|r| r.label)
        .collect();
    ui.model_action(m, Action::Back);
    labels
}

/// What the runtime does with a PlayCollection, for the menus after it.
fn played(m: &mut AppModel, effect: Effect) {
    let Effect::PlayCollection {
        selected,
        members,
        source,
        origin,
        ..
    } = effect
    else {
        panic!("{effect:?}");
    };
    let songs: Vec<Track> = members
        .iter()
        .map(|&i| m.library.tracks[i].clone())
        .collect();
    let at = members.iter().position(|&i| i == selected).unwrap();
    m.replace_queue(songs, at).unwrap();
    m.set_source(source, None);
    m.queue_origin = origin;
}

fn now_playing_go_rows(ui: &mut Ui, m: &mut AppModel) -> Vec<(String, String)> {
    m.screen = Screen::NowPlaying;
    m.navigation.history.clear();
    m.navigation.stack.clear();
    ui.model_action(m, Action::ContextMenu);
    let tracks = m.library.tracks.clone();
    let rows = ui.modal_rows_public(m, &tracks);
    ui.model_action(m, Action::Back);
    assert_eq!(rows.len(), 9, "{rows:?}");
    rows.into_iter()
        .filter(|r| r.label.starts_with("Go to"))
        .map(|r| (r.label, r.key))
        .collect()
}

#[test]
fn now_playing_goes_back_to_the_playlist_it_was_played_from() {
    // Y2Reborn #25, #60: Go to Album becomes Go to Playlist.
    let (mut ui, mut m) = playlists_app();
    let tracks = m.library.tracks.clone();
    select_key(&mut ui, &mut m, "playlist:2");
    let effect = select_key(&mut ui, &mut m, "pl_entry:3");
    played(&mut m, effect);
    assert_eq!(m.current().unwrap().id, 2);
    assert_eq!(
        now_playing_go_rows(&mut ui, &mut m),
        [
            ("Go to Playlist".to_string(), "go_source".to_string()),
            ("Go to Artist".to_string(), "go_artist".to_string()),
        ]
    );
    assert_eq!(menu_select(&mut ui, &mut m, "go_source"), Effect::None);
    assert_eq!(m.screen, Screen::Playlist);
    assert_eq!(m.navigation.filter, "/data/music/Playlists/Road Trip.m3u8");
    let focused = ui.row_at(&m, &tracks, m.navigation.focus).unwrap();
    assert_eq!(focused.key, "pl_entry:3", "the song playing is focused");
    // Back returns to Now Playing, as from Go to Album.
    ui.model_action(&mut m, Action::Back);
    assert_eq!(m.screen, Screen::NowPlaying);
    // A song you queued did not come from the playlist: Go to Album.
    m.queue_next(vec![tracks[7].clone()]).unwrap();
    m.step(1);
    assert_eq!(
        now_playing_go_rows(&mut ui, &mut m)[0],
        ("Go to Album".to_string(), "go_album".to_string())
    );
    // A deleted playlist is no place to go to.
    m.step(-1);
    ui.playlists.set_lists(vec![]);
    ui.playlists.loaded = true;
    assert_eq!(now_playing_go_rows(&mut ui, &mut m)[0].0, "Go to Album");
}

#[test]
fn now_playing_names_each_place_music_is_played_from() {
    let mut ui = radios();
    // Songs: the whole list, the song playing focused.
    let mut m = app(Screen::Tracks);
    let tracks = m.library.tracks.clone();
    let effect = select_key(&mut ui, &mut m, "track:5");
    played(&mut m, effect);
    assert_eq!(now_playing_go_rows(&mut ui, &mut m)[0].0, "Go to Songs");
    menu_select(&mut ui, &mut m, "go_source");
    assert_eq!(m.screen, Screen::Tracks);
    assert_eq!(
        ui.row_at(&m, &tracks, m.navigation.focus).unwrap().key,
        "track:5"
    );
    // A search: its results again, the song focused.
    let mut m = app(Screen::Search);
    m.navigation.filter = "song".into();
    let song = ui
        .rows(&m, &tracks)
        .into_iter()
        .filter(|r| r.key.starts_with("track:"))
        .nth(1)
        .unwrap()
        .key;
    let effect = select_key(&mut ui, &mut m, &song);
    played(&mut m, effect);
    assert_eq!(now_playing_go_rows(&mut ui, &mut m)[0].0, "Go to Search");
    menu_select(&mut ui, &mut m, "go_source");
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Search, "song")
    );
    assert_eq!(
        ui.row_at(&m, &tracks, m.navigation.focus).unwrap().key,
        song
    );
    // An artist's page: Go to Artist goes back there, Go to Album stays.
    let mut m = app(Screen::Artist);
    m.navigation.filter = "artist:Élodie · Μουσική · Музыка · 音楽".into();
    let effect = select_key(&mut ui, &mut m, "play:collection");
    played(&mut m, effect);
    assert_eq!(
        now_playing_go_rows(&mut ui, &mut m),
        [
            ("Go to Album".to_string(), "go_album".to_string()),
            ("Go to Artist".to_string(), "go_source".to_string()),
        ]
    );
    // A folder.
    let (mut ui, mut m) = folder_app("folder:/data/music/Hardcore/Clubland 28");
    let tracks = m.library.tracks.clone();
    let two = at(&tracks, "2 - Bea - Two.mp3");
    let effect = select_key(&mut ui, &mut m, &format!("track:{two}"));
    played(&mut m, effect);
    assert_eq!(now_playing_go_rows(&mut ui, &mut m)[0].0, "Go to Folder");
    menu_select(&mut ui, &mut m, "go_source");
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Folders, "folder:/data/music/Hardcore/Clubland 28")
    );
    assert_eq!(
        ui.row_at(&m, &tracks, m.navigation.focus).unwrap().key,
        format!("track:{two}")
    );
    // A genre played from its row; a session from before 8.43 has none.
    let mut ui = radios();
    let mut m = app(Screen::Genres);
    m.navigation.focus = 0;
    let key = ui.row_at(&m, &m.library.tracks, 0).unwrap().key;
    assert!(key.starts_with("genre:"), "{key}");
    let effect = menu_select(&mut ui, &mut m, "group_play");
    played(&mut m, effect);
    assert_eq!(now_playing_go_rows(&mut ui, &mut m)[0].0, "Go to Genre");
    m.queue_origin = None;
    assert_eq!(now_playing_go_rows(&mut ui, &mut m)[0].0, "Go to Album");
}

#[test]
fn every_menu_lists_its_shared_actions_in_one_order() {
    // 8.36: play it, queue it, what this place changes, keep it, go to it,
    // then many songs at once; the same everywhere.
    const ORDER: [&str; 13] = [
        "Play",
        "Shuffle",
        "Shuffle Albums",
        "Play Next",
        "Add to Queue",
        "Move",
        "Remove from Queue",
        "Remove from Playlist",
        "Add to Favorites",
        "Add to Playlist…",
        "Go to Album",
        "Go to Artist",
        "Select Songs…",
    ];
    let in_order = |menu: &[String], place: &str| {
        let ranks: Vec<usize> = menu
            .iter()
            .filter_map(|l| ORDER.iter().position(|o| o == l))
            .collect();
        assert!(ranks.windows(2).all(|w| w[0] < w[1]), "{place}: {menu:?}");
    };
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    m.navigation.focus = 3;
    let songs = menu_labels(&mut ui, &mut m);
    assert_eq!(
        songs,
        [
            "Play Next",
            "Add to Queue",
            "Add to Favorites",
            "Add to Playlist…",
            "Go to Album",
            "Go to Artist",
            "Select Songs…"
        ]
    );
    // Up Next: a song to come, then the song playing.
    let mut m = app(Screen::Queue);
    m.navigation.focus = 3;
    let coming = menu_labels(&mut ui, &mut m);
    assert_eq!(
        coming,
        [
            "Play Next",
            "Add to Queue",
            "Move",
            "Remove from Queue",
            "Add to Playlist…",
            "Go to Album",
            "Go to Artist",
            "Select Songs…"
        ]
    );
    m.navigation.focus = 0;
    let playing = menu_labels(&mut ui, &mut m);
    assert_eq!(
        playing,
        [
            "Add to Playlist…",
            "Go to Album",
            "Go to Artist",
            "Save Up Next as Playlist…",
            "Clear Up Next"
        ]
    );
    // Now Playing leaves the whole list to Up Next.
    let mut m = app(Screen::NowPlaying);
    let now = menu_labels(&mut ui, &mut m);
    assert_eq!(now.len(), 9, "{now:?}");
    assert!(!now.iter().any(|l| l.contains("as Playlist")));
    // An album, a playlist and a playlist's song.
    let mut m = app(Screen::Albums);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    let album = menu_labels(&mut ui, &mut m);
    assert_eq!(album[..2], ["Play", "Shuffle"]);
    let (mut pui, mut pm) = playlists_app();
    pm.navigation.focus = 3;
    let playlist = menu_labels(&mut pui, &mut pm);
    assert_eq!(
        playlist[..5],
        [
            "Play",
            "Shuffle",
            "Shuffle Albums",
            "Play Next",
            "Add to Queue"
        ]
    );
    for (menu, place) in [
        (&songs, "songs"),
        (&coming, "up next"),
        (&playing, "playing"),
        (&now, "now playing"),
        (&album, "album"),
        (&playlist, "playlist"),
    ] {
        in_order(menu, place);
    }
}

#[test]
fn up_next_adds_to_your_queue_as_every_other_list_does() {
    let mut ui = radios();
    let mut m = app(Screen::Queue);
    // The song playing, the source's heading, then queue index 1 at row 2.
    m.navigation.focus = 3;
    let id = m.queue_entry_ids[2];
    assert_eq!(
        menu_select(&mut ui, &mut m, "queue_last"),
        Effect::QueueEntriesLast(vec![id])
    );
    // Chosen songs too.
    let mut m = app(Screen::Queue);
    m.navigation.focus = 2;
    menu_select(&mut ui, &mut m, "select_songs");
    ui.model_action(&mut m, Action::WheelClockwise(1));
    ui.model_action(&mut m, Action::Select);
    assert_eq!(
        menu_select(&mut ui, &mut m, "sel_queue"),
        Effect::QueueEntriesLast(vec![m.queue_entry_ids[1], m.queue_entry_ids[2]])
    );
    // Your only queued song can go neither first nor last: neither is offered.
    let mut m = app(Screen::Queue);
    let tracks = m.library.tracks.clone();
    m.entries_next(&[m.queue_entry_ids[4]]);
    ui.normalize(&mut m, &tracks);
    m.navigation.focus = 2;
    let menu = menu_labels(&mut ui, &mut m);
    assert_eq!(menu[0], "Move", "{menu:?}");
}

#[test]
fn the_now_playing_wheel_seeks_when_customize_says_so() {
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    assert!(matches!(
        ui.model_action(&mut m, Action::WheelClockwise(1)),
        Effect::AdjustVolume(_)
    ));
    m.settings.buttons.active = "wheel_seeks".into();
    // As holding Previous/Next: one step a detent, the player sizes it.
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(3)),
        Effect::Seek(1)
    );
    assert_eq!(
        ui.model_action(&mut m, Action::WheelCounterClockwise(1)),
        Effect::Seek(-1)
    );
    // A station has no place to move to: the wheel stays the volume.
    m.queue[0].source_id = reborn_core::RADIO_SOURCE.into();
    assert!(matches!(
        ui.model_action(&mut m, Action::WheelClockwise(1)),
        Effect::AdjustVolume(_)
    ));
}

#[test]
fn artists_can_list_album_artists_only() {
    // Y2Linux #41: a compilation is one artist, guests are not listed.
    let tagged = |screen| {
        let mut m = app(screen);
        m.library.tracks[1].artist = "Élodie · Μουσική · Музыка · 音楽 feat. Kelis".into();
        m.library.tracks[2].album_artist = String::new();
        m.library.tracks[2].artist = "Solo".into();
        for (t, artist) in m.library.tracks[6..].iter_mut().zip(["A", "B", "C"]) {
            t.album_artist = "Various Artists".into();
            t.artist = artist.into();
        }
        m
    };
    let ui = radios();
    let keys = |m: &AppModel| -> Vec<String> {
        ui.rows(m, &m.library.tracks)
            .into_iter()
            .map(|r| r.key)
            .collect()
    };
    let mut m = tagged(Screen::Artists);
    assert!(keys(&m).contains(&"artist:Kelis".to_owned()));
    assert!(keys(&m).contains(&"artist:B".to_owned()));
    m.settings.artists_list = reborn_core::ArtistsList::AlbumArtists;
    assert_eq!(
        keys(&m),
        [
            "albumartist:Élodie · Μουσική · Музыка · 音楽",
            "albumartist:Solo",
            "albumartist:Various Artists"
        ]
    );
    assert_eq!(ui.library_counts(&m, &m.library.tracks)[0], 3);
    // Its page: Play, Shuffle, then the compilation once.
    let mut m = tagged(Screen::Artist);
    m.navigation.filter = "albumartist:Various Artists".into();
    let rows = ui.rows(&m, &m.library.tracks);
    assert_eq!(rows.len(), 3);
    assert!(rows[0].secondary.starts_with("3 songs"));
    assert_eq!(source_label(&m), "Various Artists");
}

#[test]
fn an_album_opened_from_a_genre_shows_that_genres_songs_and_offers_the_rest() {
    // Y2Linux #50: songs 1-2 of the album are Jazz, song 3 is Rock.
    let tagged = |screen| {
        let mut m = app(screen);
        for (t, genre) in m.library.tracks.iter_mut().zip(["Jazz", "Jazz", "Rock"]) {
            t.genre = genre.into();
        }
        m
    };
    let mut ui = radios();
    let mut m = tagged(Screen::Albums);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    m.navigation.filter = "genre:Jazz".into();
    let tracks = m.library.tracks.clone();
    let rows = ui.rows(&m, &tracks);
    let at = rows.iter().position(|r| r.label == "Album 0").unwrap();
    // What the row plays is what it opens: the genre's two songs.
    m.navigation.focus = at;
    match menu_select(&mut ui, &mut m, "group_play") {
        Effect::PlayCollection { members, .. } => assert_eq!(members, [0, 1]),
        other => panic!("{other:?}"),
    }
    let mut m = tagged(Screen::Albums);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    m.navigation.filter = "genre:Jazz".into();
    m.navigation.focus = at;
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Album);
    let rows = ui.rows(&m, &tracks);
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Play All",
            "Shuffle All",
            "Song 0",
            "Song 1",
            "Show All 3 Songs"
        ]
    );
    assert!(rows[0].secondary.starts_with("Jazz · 2 of 3 songs"));
    assert_eq!(source_label(&m), "Album 0");
    // The last row opens the whole album.
    m.navigation.focus = 4;
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Album);
    let rows = ui.rows(&m, &tracks);
    assert_eq!(rows.len(), 5, "Play, Shuffle and its three songs");
    assert!(!rows.iter().any(|r| r.label.starts_with("Show All")));
    ui.action(&mut m, &tracks, Action::Back);
    assert!(m.navigation.filter.ends_with("genre:Jazz"));
}

/// "Die drei ???": three episodes in a Hörspiele folder, each its own book (Y2Linux #144).
fn with_series(m: &mut AppModel) {
    for (n, episode) in [
        "010 Der Fluch",
        "002 Der Super-Papagei",
        "001 Der Phantomsee",
    ]
    .into_iter()
    .enumerate()
    {
        let mut t = m.library.tracks[0].clone();
        t.id = 200 + n as i64;
        t.title = "Teil 1".into();
        t.album = episode.into();
        t.album_artist = "Europa".into();
        t.duration_ms = 60_000;
        t.filename = "01.mp3".into();
        t.path = format!("/data/music/Hörspiele/Die drei ???/{episode}/01.mp3").into();
        t.book = reborn_core::books::is_book(&t);
        m.library.tracks.push(t);
    }
}

#[test]
fn a_series_is_one_row_that_opens_its_books_in_order() {
    use reborn_core::books::{books, Shelf};
    let mut ui = radios();
    let mut m = app(Screen::Audiobooks);
    with_book(&mut m);
    with_series(&mut m);
    let tracks = m.library.tracks.clone();
    let labels = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &tracks).into_iter().map(|r| r.label).collect()
    };
    assert_eq!(labels(&ui, &m), ["Die drei ???", "Momo"], "new: A to Z");
    let series = ui.rows(&m, &tracks)[0].clone();
    assert_eq!(series.secondary, "3 books · Europa");
    // The series row has no hold menu.
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::ContextMenu);
    assert_eq!(m.navigation.modal, None);
    m.navigation.focus = 0;
    assert_eq!(select_key(&mut ui, &mut m, &series.key), Effect::None);
    assert_eq!(m.screen, Screen::Audiobooks);
    assert_eq!(crate::screens::screen_title(&m), "Die drei ???");
    assert_eq!(
        labels(&ui, &m),
        [
            "001 Der Phantomsee",
            "002 Der Super-Papagei",
            "010 Der Fluch"
        ]
    );
    m.navigation.focus = 1;
    let episode = ui.rows(&m, &tracks)[1].key.clone();
    select_key(&mut ui, &mut m, &episode);
    assert_eq!(m.screen, Screen::Book);
    ui.action(&mut m, &tracks, Action::Back);
    assert_eq!(
        (m.screen, m.navigation.focus),
        (Screen::Audiobooks, 1),
        "back in the series"
    );
    ui.action(&mut m, &tracks, Action::Back);
    assert_eq!(
        labels(&ui, &m),
        ["Die drei ???", "Momo"],
        "back on Audiobooks"
    );
    // Momo started: books in progress come first.
    let momo = books(&tracks)
        .into_iter()
        .find(|b| b.title == "Momo")
        .unwrap();
    let mut shelf = Shelf::default();
    shelf.record(&momo, &tracks, 0, 30_000, 1.0, 1);
    m.library.shelf = shelf;
    assert_eq!(labels(&ui, &m), ["Momo", "Die drei ???"]);
    // Customize > Browsing > Audiobook Series off: every book on its own.
    m.screen = Screen::Customize;
    m.navigation.filter = "browsing".into();
    assert_eq!(
        select_key(&mut ui, &mut m, "audiobook_series"),
        Effect::SetAudiobookSeries(false)
    );
    m.settings.audiobook_series = false;
    m.screen = Screen::Audiobooks;
    m.navigation.filter.clear();
    assert_eq!(
        labels(&ui, &m),
        [
            "Momo",
            "001 Der Phantomsee",
            "002 Der Super-Papagei",
            "010 Der Fluch"
        ]
    );
}

#[test]
fn audiobooks_use_cover_flow_with_albums() {
    let ui = radios();
    let mut m = app(Screen::Audiobooks);
    with_book(&mut m);
    for t in m.library.tracks.iter_mut().filter(|t| t.book) {
        t.artwork = true;
    }
    let tracks = m.library.tracks.clone();
    let flow = ui.draw(&m, &tracks, false);
    assert!(flow.iter().filter(|q| q.warp.is_some()).count() >= 2);
    assert_eq!(crate::focus_target_count(&flow), 1);
    // Its lines: the title and its progress; songs and length are an album's.
    let text = drawn_text(&flow);
    assert!(text.contains("Momo"), "{text}");
    assert!(!text.contains("songs ·"), "{text}");
    // A series is a cover too, and opens a Cover Flow of its books (Y2Reborn #185).
    with_series(&mut m);
    let tracks = m.library.tracks.clone();
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(text.contains("Die drei ???"), "{text}");
    m.navigation.filter = ui.rows(&m, &tracks)[0].key.clone();
    let inside = ui.draw(&m, &tracks, false);
    assert!(inside.iter().filter(|q| q.warp.is_some()).count() >= 2);
    assert!(drawn_text(&inside).contains("001 Der Phantomsee"));
    m.settings.album_view = reborn_core::AlbumView::Grid;
    let list = ui.draw(&m, &tracks, false);
    assert!(list.iter().all(|q| q.warp.is_none()));
}

#[test]
fn see_all_shows_one_kind_of_result_and_back_returns_to_all_of_them() {
    // Y2Reborn #44: long results need no scrolling past kinds not wanted.
    let mut ui = Ui::default();
    let mut m = app(Screen::Search);
    let tracks = m.library.tracks.clone();
    m.navigation.filter = "song".into();
    ui.normalize(&mut m, &tracks);
    let rows = ui.rows(&m, &tracks);
    let see_all = rows
        .iter()
        .position(|r| r.key == "search_all:songs")
        .unwrap();
    m.navigation.focus = see_all;
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Search);
    assert_eq!(screens::screen_title(&m), "Songs");
    let rows = ui.rows(&m, &tracks);
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    // No field, the heading, Play All, all nine songs; no See All.
    assert_eq!(keys[..2], ["heading:songs", "search_play_all"]);
    assert_eq!(rows.len(), 2 + 9);
    assert!(!keys.iter().any(|k| k.starts_with("search_all:")));
    // A song here plays alone too; Play All above it plays all nine (#79).
    m.navigation.focus = 5;
    match ui.model_action(&mut m, Action::Select) {
        Effect::PlayCollection { members, .. } => assert_eq!(members.len(), 1),
        other => panic!("{other:?}"),
    }
    // Back: all the results again, not the keys.
    m.screen = Screen::Search;
    m.navigation.filter = "song".into();
    m.navigation.focus = see_all;
    ui.model_action(&mut m, Action::Select);
    ui.model_action(&mut m, Action::Back);
    assert!(ui.keyboard.is_none());
    assert_eq!(m.navigation.filter, "song");
    assert_eq!(m.navigation.focus, see_all);
}

#[test]
fn playlists_are_found_by_name_and_open_or_play_from_the_results() {
    let (mut ui, mut m) = playlists_app();
    let tracks = m.library.tracks.clone();
    m.screen = Screen::Search;
    m.navigation.filter = "road".into();
    let rows = ui.rows(&m, &tracks);
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys[1], "heading:playlists");
    let at = keys
        .iter()
        .position(|k| k.starts_with("playlist:"))
        .unwrap();
    assert_eq!(rows[at].label, "Road Trip");
    assert!(
        rows[0].secondary.contains("1 playlist"),
        "{}",
        rows[0].secondary
    );
    // Hold Select: the playlist's own menu.
    m.navigation.focus = at;
    let menu = menu_labels(&mut ui, &mut m);
    assert_eq!(
        menu[..5],
        [
            "Play",
            "Shuffle",
            "Shuffle Albums",
            "Play Next",
            "Add to Queue"
        ]
    );
    // Select opens it; Back returns to the results.
    ui.model_action(&mut m, Action::Select);
    assert_eq!(m.screen, Screen::Playlist);
    assert!(m.navigation.filter.ends_with("Road Trip.m3u8"));
    ui.model_action(&mut m, Action::Back);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::Search, "road")
    );
}

#[test]
fn the_search_preview_calls_a_playlist_a_playlist() {
    let (ui, mut m) = playlists_app();
    let tracks = m.library.tracks.clone();
    m.screen = Screen::Search;
    m.navigation.filter = "road".into();
    let preview = ui.search_preview(&m, &tracks, 3);
    let road = preview
        .iter()
        .find(|r| r.key.starts_with("playlist:"))
        .unwrap();
    assert!(
        road.secondary.starts_with("Playlist · "),
        "{}",
        road.secondary
    );
}

#[test]
fn a_playlist_page_keeps_the_focused_song_on_screen() {
    // Owner on the device: the focus went below the screen in a short playlist.
    let (mut ui, mut m) = playlists_app();
    let songs: Vec<String> = (0..9)
        .map(|i| format!("../album{}/song{i}.flac", i / 3))
        .collect();
    let songs: Vec<&str> = songs.iter().map(String::as_str).collect();
    ui.playlists
        .set_lists(vec![playlist("/data/music/Playlists/Nine.m3u8", &songs)]);
    let tracks = m.library.tracks.clone();
    select_key(&mut ui, &mut m, "playlist:0");
    assert_eq!(m.screen, Screen::Playlist);
    for step in 0..12 {
        let focus = m.navigation.focus;
        let row = ui.rows(&m, &tracks)[focus].clone();
        if row.key.starts_with("pl_entry:") {
            let text = drawn_text(&ui.draw(&m, &tracks, false));
            assert!(
                text.contains(&row.label),
                "step {step}: {} not drawn",
                row.label
            );
        }
        ui.model_action(&mut m, Action::WheelClockwise(1));
    }
    // It stops on the last song.
    assert_eq!(m.navigation.focus, ui.row_count(&m, &tracks) - 1);
}

#[test]
fn a_page_header_stays_and_its_list_scrolls_one_row_at_a_time() {
    use components::{header_list_first, header_list_y, PAGE_LIST_TOP, PAGE_ROW};
    // Play and Shuffle in the header, then twenty songs.
    let (lead, count) = (2, 22);
    let mut scroll = 0;
    let mut last = 0;
    let walk: Vec<usize> = (0..count).chain((0..count).rev()).collect();
    for focus in walk {
        scroll = header_list_first(focus, lead, count, scroll);
        if focus >= lead {
            let y = header_list_y(focus, lead, scroll);
            assert!(
                y >= PAGE_LIST_TOP && y + PAGE_ROW <= crate::theme::HEIGHT,
                "focus {focus}: {y}"
            );
        }
        // One row a step at most, as every list.
        assert!(scroll.abs_diff(last) <= 1, "focus {focus}");
        last = scroll;
    }
    assert_eq!(scroll, 0, "back at the top");
    // Play or Shuffle focused: the list stays where it is.
    assert_eq!(header_list_first(1, lead, count, 7), 7);
    // A short page never scrolls.
    for focus in 0..5 {
        assert_eq!(header_list_first(focus, 2, 5, 0), 0);
    }
}

#[test]
fn settings_pages_keep_their_rows_until_the_focus_reaches_an_edge() {
    // As every list (8.37): a window of 5 over 10 rows, down and back up.
    let ui = radios();
    let m = app(Screen::Customize);
    let down: Vec<usize> = (0..10).map(|f| ui.group_window(&m, f, 5, 10)).collect();
    assert_eq!(down, [0, 0, 0, 0, 0, 1, 2, 3, 4, 5]);
    let up: Vec<usize> = (0..10)
        .rev()
        .map(|f| ui.group_window(&m, f, 5, 10))
        .collect();
    assert_eq!(up, [5, 5, 5, 5, 5, 4, 3, 2, 1, 0]);
}

/// A genre folder as the Reddit report (2026-10-26) keeps it: loose songs
/// named "Title - Artist", album folders, a compilation without an album
/// artist; in library order (artist first), as the database hands it over.
fn folder_library() -> Vec<Track> {
    let song = |path: &str, title: &str, artist: &str, album: &str, track: u32| Track {
        source_id: "internal".into(),
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        track,
        path: format!("/data/music/Hardcore/{path}").into(),
        filename: path.rsplit('/').next().unwrap().into(),
        duration_ms: 200_000,
        online: true,
        ..Default::default()
    };
    let mut tracks = vec![
        song(
            "Skydivin' - Darren Styles.mp3",
            "Skydiving",
            "Darren Styles",
            "",
            0,
        ),
        song("abc - Zed.mp3", "Zzz", "Aaa", "", 0),
        song(
            "Clubland 28/10 - Xan - Ten.mp3",
            "Ten",
            "Xan",
            "Clubland 28",
            10,
        ),
        song(
            "Clubland 28/2 - Bea - Two.mp3",
            "Two",
            "Bea",
            "Clubland 28",
            2,
        ),
        song(
            "Clubland 28/01 - Zoe - One.mp3",
            "One",
            "Zoe",
            "Clubland 28",
            1,
        ),
        song("zeta/01 - z.mp3", "z", "Darren Styles", "Zeta", 1),
        song("Alpha/01 - a.mp3", "a", "Yves", "Alpha", 1),
    ];
    tracks.sort_by(|a, b| (&a.artist, &a.album).cmp(&(&b.artist, &b.album)));
    for (i, t) in tracks.iter_mut().enumerate() {
        t.id = i as i64;
    }
    tracks
}

fn folder_app(filter: &str) -> (Ui, AppModel) {
    let mut m = app(Screen::Folders);
    m.library.tracks = folder_library();
    m.navigation.filter = filter.into();
    (Ui::default(), m)
}

fn at(tracks: &[Track], file: &str) -> usize {
    tracks.iter().position(|t| t.filename == file).unwrap()
}

#[test]
fn a_folder_lists_its_folders_then_its_songs_by_file_name() {
    let (mut ui, mut m) = folder_app("folder:/data/music/Hardcore");
    let tracks = m.library.tracks.clone();
    let rows = ui.rows(&m, &tracks);
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    // Not by artist: the loose song shows its file name where the file
    // manager has it, not "Skydiving" among Darren Styles' songs.
    assert_eq!(
        labels,
        [
            "Shuffle All",
            "Alpha",
            "Clubland 28",
            "zeta",
            "abc - Zed",
            "Skydivin' - Darren Styles"
        ]
    );
    assert_eq!(
        rows[2].secondary, "3 songs",
        "counted when the folder opened"
    );
    assert_eq!(rows[5].secondary, "Darren Styles");
    // The compilation by its numbered files, numbers as numbers.
    select_key(&mut ui, &mut m, "folder:/data/music/Hardcore/Clubland 28");
    let rows = ui.rows(&m, &tracks);
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Shuffle All",
            "01 - Zoe - One",
            "2 - Bea - Two",
            "10 - Xan - Ten"
        ]
    );
    // A song plays the folder in that order: Next is the row below.
    let (one, two, ten) = (
        at(&tracks, "01 - Zoe - One.mp3"),
        at(&tracks, "2 - Bea - Two.mp3"),
        at(&tracks, "10 - Xan - Ten.mp3"),
    );
    assert_eq!(
        select_key(&mut ui, &mut m, &format!("track:{two}")),
        Effect::PlayCollection {
            selected: two,
            members: vec![one, two, ten],
            shuffle: ShuffleMode::Off,
            source: "Clubland 28".into(),
            origin: Some(reborn_core::QueueOrigin {
                screen: Screen::Folders,
                filter: "folder:/data/music/Hardcore/Clubland 28".into(),
            }),
        }
    );
    // A loose song plays the folder's own songs, not its albums too.
    let (mut ui, mut m) = folder_app("folder:/data/music/Hardcore");
    let sky = at(&tracks, "Skydivin' - Darren Styles.mp3");
    let Effect::PlayCollection { members, .. } =
        select_key(&mut ui, &mut m, &format!("track:{sky}"))
    else {
        panic!("a song plays");
    };
    assert_eq!(members, [at(&tracks, "abc - Zed.mp3"), sky]);
}

#[test]
fn playing_a_folder_follows_folders_order_and_offers_shuffle_albums() {
    let (mut ui, mut m) = folder_app("folder:/data/music");
    let tracks = m.library.tracks.clone();
    assert_eq!(ui.rows(&m, &tracks)[1].label, "Hardcore");
    // A storage is named for what it is, not its mount folder.
    assert_eq!(crate::screens::screen_title(&m), "Internal Storage");
    // Its Shuffle row mixes everything in its folders.
    let Effect::PlayCollection {
        members, shuffle, ..
    } = select_key(&mut ui, &mut m, "shuffle:collection")
    else {
        panic!("the folder shuffles");
    };
    assert_eq!((shuffle, members.len()), (ShuffleMode::Songs, 7));
    let (mut ui, mut m) = folder_app("folder:/data/music");
    m.navigation.focus = 1;
    let menu = menu_labels(&mut ui, &mut m);
    assert_eq!(menu[..3], ["Play", "Shuffle", "Shuffle Albums"]);
    let Effect::PlayCollection {
        members, shuffle, ..
    } = menu_select(&mut ui, &mut m, "group_play")
    else {
        panic!("the folder plays");
    };
    assert_eq!(shuffle, ShuffleMode::Off);
    let files: Vec<&str> = members
        .iter()
        .map(|&i| tracks[i].filename.as_str())
        .collect();
    assert_eq!(
        files,
        [
            "01 - a.mp3",
            "01 - Zoe - One.mp3",
            "2 - Bea - Two.mp3",
            "10 - Xan - Ten.mp3",
            "01 - z.mp3",
            "abc - Zed.mp3",
            "Skydivin' - Darren Styles.mp3",
        ]
    );
    let (mut ui, mut m) = folder_app("folder:/data/music");
    m.navigation.focus = 1;
    assert!(matches!(
        menu_select(&mut ui, &mut m, "group_shuffle_albums"),
        Effect::PlayCollection {
            shuffle: ShuffleMode::Albums,
            ..
        }
    ));
    // One album has nothing to mix.
    let mut m = app(Screen::Albums);
    m.settings.album_view = reborn_core::AlbumView::Grid;
    let album = menu_labels(&mut Ui::default(), &mut m);
    assert!(!album.contains(&"Shuffle Albums".to_string()), "{album:?}");
}

#[test]
fn shuffle_steps_through_off_songs_and_albums() {
    let mut ui = radios();
    let mut m = app(Screen::NowPlaying);
    for (now, next) in [
        (ShuffleMode::Off, ShuffleMode::Songs),
        (ShuffleMode::Songs, ShuffleMode::Albums),
        (ShuffleMode::Albums, ShuffleMode::Off),
    ] {
        m.settings.set_shuffle_mode(now);
        ui.model_action(&mut m, Action::ContextMenu);
        let rows = ui.modal_rows_public(&m, &m.library.tracks.clone());
        let row = rows
            .iter()
            .find(|r| r.key == "toggle_shuffle")
            .unwrap_or_else(|| panic!("{rows:?}"));
        assert_eq!(row.secondary, now.label());
        ui.model_action(&mut m, Action::Back);
        assert_eq!(
            menu_select(&mut ui, &mut m, "toggle_shuffle"),
            Effect::SetShuffle(next)
        );
        if m.navigation.modal.is_some() {
            ui.model_action(&mut m, Action::Back);
        }
        assert_eq!(m.screen, Screen::NowPlaying);
    }
    // Older sessions stored only `shuffle`: on is Songs.
    let old: reborn_core::Settings = serde_json::from_value({
        let mut v = serde_json::to_value(reborn_core::Settings::default()).unwrap();
        v["shuffle"] = true.into();
        v.as_object_mut().unwrap().remove("shuffle_albums");
        v
    })
    .unwrap();
    assert_eq!(old.shuffle_mode(), ShuffleMode::Songs);
}

#[test]
fn a_playlist_sorts_its_page_and_plays_in_that_order() {
    let (mut ui, mut m) = playlists_app();
    select_key(&mut ui, &mut m, "playlist:2");
    let path = PathBuf::from("/data/music/Playlists/Road Trip.m3u8");
    let tracks = m.library.tracks.clone();
    // Hold Select on a song: Sort steps the order on, the menu stays open.
    m.navigation.focus = 2;
    assert_eq!(
        menu_select(&mut ui, &mut m, "ple_sort"),
        Effect::SetPlaylistSort(path.clone(), reborn_core::PlaylistSort::Album)
    );
    assert_eq!(m.navigation.modal, Some(Modal::ContextMenu));
    ui.model_action(&mut m, Action::Back);
    // By title: Song 1, Song 2, Song 4, the missing song last.
    m.settings
        .set_playlist_sort(&path, reborn_core::PlaylistSort::Title);
    let labels: Vec<String> = ui.rows(&m, &tracks).into_iter().map(|r| r.label).collect();
    assert_eq!(labels[2..], ["Song 1", "Song 2", "Song 4", "Lost Song"]);
    assert_eq!(
        select_key(&mut ui, &mut m, "pl_play"),
        Effect::PlayCollection {
            selected: 1,
            members: vec![1, 2, 4],
            shuffle: ShuffleMode::Off,
            source: "Road Trip".into(),
            origin: Some(reborn_core::QueueOrigin {
                screen: Screen::Playlist,
                filter: "/data/music/Playlists/Road Trip.m3u8".into(),
            }),
        }
    );
    ui.model_action(&mut m, Action::Back);
    // Moving a song only means something in the file's order.
    m.navigation.focus = 2;
    let menu = menu_labels(&mut ui, &mut m);
    assert!(!menu.contains(&"Move".to_string()), "{menu:?}");
    assert!(menu.contains(&"Sort".to_string()));
    // Holding Play or Shuffle gives the playlist's own menu.
    m.navigation.focus = 0;
    let menu = menu_labels(&mut ui, &mut m);
    assert_eq!(menu[..3], ["Play", "Shuffle", "Shuffle Albums"]);
    assert!(matches!(
        menu_select(&mut ui, &mut m, "pl_shuffle_albums"),
        Effect::PlayCollection {
            shuffle: ShuffleMode::Albums,
            ..
        }
    ));
    // Playlist Order again: the file's order, and Move is back.
    m.settings
        .set_playlist_sort(&path, reborn_core::PlaylistSort::Playlist);
    assert!(
        m.settings.playlist_sort.is_empty(),
        "nothing kept for the default"
    );
}

#[test]
#[ignore]
fn profile_folder_group_120k() {
    let mut tracks = vec![];
    for g in 0..12 {
        for a in 0..90 {
            for al in 0..10 {
                for n in 0..11 {
                    tracks.push(Track {
                        id: tracks.len() as i64,
                        source_id: "sd".into(),
                        title: format!("t{n}"),
                        artist: format!("Artist {a}"),
                        album: format!("Album {al}"),
                        track: n,
                        path: format!("/media/sd/Y2Bench120k/Genre {g}/Artist {a}/Album {al} (1999)/{n:02} - Title {n}.mp3").into(),
                        filename: format!("{n:02} - Title {n}.mp3"),
                        online: true,
                        ..Default::default()
                    });
                }
            }
        }
    }
    let ui = Ui::default();
    let m = app(Screen::Folders);
    let key = "folder:/media/sd";
    let t = std::time::Instant::now();
    let members = ui.group_members(&m, &tracks, key);
    eprintln!("group_members {} in {:?}", members.len(), t.elapsed());
    let t = std::time::Instant::now();
    let all: Vec<usize> = (0..tracks.len())
        .filter(|&i| crate::track_matches(&tracks[i], key))
        .collect();
    eprintln!("track_matches pass {} in {:?}", all.len(), t.elapsed());
    let t = std::time::Instant::now();
    let order = ui.group_members(&m, &tracks, key);
    eprintln!(
        "group_members again (index built) {} in {:?}",
        order.len(),
        t.elapsed()
    );
    let t = std::time::Instant::now();
    let subject = ui.menu_subject(&m, &tracks, key);
    eprintln!("menu_subject {subject:?} in {:?}", t.elapsed());
    let refs: Vec<&Track> = order.iter().map(|&i| &tracks[i]).collect();
    let t = std::time::Instant::now();
    let shuffled = reborn_core::queue::album_shuffle(&refs, None, 7);
    eprintln!("album_shuffle {} in {:?}", shuffled.len(), t.elapsed());
    let mut m = app(Screen::Folders);
    m.library.tracks = tracks.clone();
    m.navigation.filter = "folder:/media/sd/Y2Bench120k".into();
    let t = std::time::Instant::now();
    let n = ui.rows(&m, &tracks).len();
    eprintln!("folders rows {n} in {:?}", t.elapsed());
    m.navigation.filter = "folder:/media/sd/Y2Bench120k/Genre 3".into();
    let t = std::time::Instant::now();
    let n = ui.rows(&m, &tracks).len();
    eprintln!("genre folder rows {n} in {:?}", t.elapsed());
    let mut m = app(Screen::Tracks);
    m.library.tracks = tracks.clone();
    for pass in 0..2 {
        m.screen = Screen::Tracks;
        let t = std::time::Instant::now();
        let n = ui.rows(&m, &tracks).len();
        eprintln!("songs rows {n} pass {pass} in {:?}", t.elapsed());
        m.screen = Screen::Artists;
        let t = std::time::Instant::now();
        let n = ui.rows(&m, &tracks).len();
        eprintln!("artists rows {n} pass {pass} in {:?}", t.elapsed());
    }
    let key = crate::album_filter(&tracks[500]);
    let t = std::time::Instant::now();
    let a = ui.album_detail(&m, &tracks, &key);
    let b = ui.album_detail(&m, &tracks, &crate::album_filter(&tracks[900]));
    eprintln!("album_detail {a} / {b} in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let _ = ui.album_detail(&m, &tracks, &crate::album_filter(&tracks[1900]));
    eprintln!("album_detail next album in {:?}", t.elapsed());
    let mut index = crate::search::Index::default();
    let t = std::time::Instant::now();
    let found = index.search(&tracks, "a");
    eprintln!(
        "search index + 'a' ({} songs) in {:?}",
        found.songs.len(),
        t.elapsed()
    );
    let mut ui = Ui::default();
    let mut m = app(Screen::Home);
    m.library.tracks = tracks.clone();
    let lib = m.library.tracks.clone();
    m.library.tracks = vec![];
    while ui.prewarm(&m, &lib) {}
    let rows = ui.rows(&m, &lib);
    m.navigation.focus = rows.iter().position(|r| r.key == "search").unwrap();
    let t = std::time::Instant::now();
    m.library.tracks = lib;
    ui.model_action(&mut m, Action::Select);
    eprintln!("search opened after prewarm in {:?}", t.elapsed());
    eprintln!("screen {:?} keyboard {}", m.screen, ui.keyboard.is_some());
    let fresh = Ui::default();
    let list = playlist(
        "/media/sd/Mix.m3u8",
        &["Y2Bench120k/Genre 1/Artist 1/Album 1 (1999)/01 - Title 1.mp3"],
    );
    let t = std::time::Instant::now();
    let facts = fresh.facts(&m.library.tracks, &list);
    eprintln!(
        "playlist matched ({:?}) in {:?}",
        facts.resolved,
        t.elapsed()
    );
    for pass in 0..3 {
        let t = std::time::Instant::now();
        let quads = ui.draw(&m, &m.library.tracks, false);
        eprintln!(
            "search draw {pass}: {} quads in {:?}",
            quads.len(),
            t.elapsed()
        );
    }
}

#[test]
fn lists_made_ahead_match_lists_made_on_opening_and_leave_the_screen_alone() {
    let (mut ui, mut m) = folder_app("folder:/data/music/Hardcore/Clubland 28");
    let tracks = m.library.tracks.clone();
    let labels = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &tracks).into_iter().map(|r| r.label).collect()
    };
    let shown = labels(&ui, &m);
    let mut pieces = 0;
    while ui.prewarm(&m, &tracks) {
        pieces += 1;
        assert!(pieces < 20);
    }
    // The last piece waits for the playlists to be read.
    assert_eq!(pieces, 8);
    ui.playlists.set_lists(vec![]);
    assert!(ui.prewarm(&m, &tracks));
    assert!(!ui.prewarm(&m, &tracks), "done once per library");
    assert_eq!(labels(&ui, &m), shown, "the folder on screen is unchanged");
    for screen in [
        Screen::Tracks,
        Screen::Artists,
        Screen::Albums,
        Screen::Genres,
    ] {
        m.screen = screen;
        m.navigation.filter.clear();
        let fresh = Ui::default();
        assert_eq!(labels(&ui, &m), labels(&fresh, &m), "{screen:?}");
    }
}

/// Daft Punk's Discovery as #45 has it (only "Too Long" carries Album
/// Artist), and a compilation without Album Artist, as the library loads them.
fn discovery_library() -> Vec<Track> {
    let song = |folder: &str, title: &str, artist: &str, album: &str, album_artist: &str| Track {
        source_id: "internal".into(),
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        album_artist: album_artist.into(),
        path: format!("/data/music/{folder}/{title}.flac").into(),
        filename: format!("{title}.flac"),
        duration_ms: 200_000,
        online: true,
        ..Default::default()
    };
    let mut tracks = vec![
        song("Discovery", "One More Time", "Daft Punk", "Discovery", ""),
        song("Discovery", "Aerodynamic", "Daft Punk", "Discovery", ""),
        song(
            "Discovery",
            "Too Long",
            "Daft Punk",
            "Discovery",
            "Daft Punk",
        ),
        song("Homework", "Da Funk", "Daft Punk", "Homework", "daft punk"),
        song(
            "Homework",
            "Around the World",
            "Daft Punk",
            "Homework",
            "Daft Punk",
        ),
        song(
            "Homework",
            "Revolution 909",
            "Daft Punk",
            "Homework",
            "Daft Punk",
        ),
        song("Now 50", "Song A", "Artist One", "Now 50", ""),
        song("Now 50", "Song B", "Artist Two", "Now 50", ""),
        song("Now 50", "Song C", "Daft Punk", "Now 50", ""),
    ];
    for (i, t) in tracks.iter_mut().enumerate() {
        t.id = i as i64;
    }
    reborn_core::albums::unify_album_artists(&mut tracks);
    tracks
}

#[test]
fn an_album_with_and_without_album_artist_is_listed_once() {
    // Y2Reborn #45, #46: one Discovery, one Homework; the compilation stays
    // one album, not one per song.
    let mut ui = radios();
    let mut m = app(Screen::Albums);
    m.library.tracks = discovery_library();
    ui.invalidate_catalog();
    let tracks = m.library.tracks.clone();
    let labels = |ui: &Ui, m: &AppModel| -> Vec<(String, String)> {
        ui.rows(m, &tracks)
            .into_iter()
            .filter(|r| r.key.starts_with("album:"))
            .map(|r| (r.label, r.secondary))
            .collect()
    };
    assert_eq!(
        labels(&ui, &m),
        [
            ("Discovery".into(), "Daft Punk".into()),
            ("Homework".into(), "Daft Punk".into()),
            ("Now 50".into(), "Various Artists".into()),
        ]
    );
    // The artist page lists each of its albums once (#46).
    m.screen = Screen::Artist;
    m.navigation.filter = "artist:Daft Punk".into();
    let albums: Vec<String> = labels(&ui, &m).into_iter().map(|(l, _)| l).collect();
    assert_eq!(albums, ["Discovery", "Homework", "Now 50"]);
    // The album opens with all of its songs.
    m.screen = Screen::Albums;
    m.navigation.filter.clear();
    select_key(&mut ui, &mut m, "album:Daft Punk\u{1f}Discovery");
    assert_eq!(m.screen, Screen::Album);
    let songs = ui
        .rows(&m, &tracks)
        .into_iter()
        .filter(|r| r.key.starts_with("track:"))
        .count();
    assert_eq!(songs, 3);
    // Music counts three albums.
    m.screen = Screen::Music;
    let music = ui.rows(&m, &tracks);
    let albums = music.iter().find(|r| r.key == "albums").unwrap();
    assert_eq!(albums.secondary, "3 albums");
}

#[test]
fn albums_order_by_title_or_by_artist_and_the_letter_follows() {
    // Y2Reborn #56: Customize > Browsing > Sort Albums; Cover Flow shows the same rows.
    let mut ui = radios();
    let mut m = app(Screen::Customize);
    m.navigation.filter = crate::customize::BROWSING.into();
    let tracks = m.library.tracks.clone();
    let row = ui
        .rows(&m, &tracks)
        .into_iter()
        .find(|r| r.key == "album_order")
        .unwrap();
    assert_eq!(
        (row.label.as_str(), row.secondary.as_str()),
        ("Sort Albums", "By Title")
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "album_order"),
        Effect::SetAlbumOrder(reborn_core::AlbumOrder::Artist)
    );
    m.settings.album_order = reborn_core::AlbumOrder::Artist;
    assert_eq!(
        select_key(&mut ui, &mut m, "album_order"),
        Effect::SetAlbumOrder(reborn_core::AlbumOrder::Title)
    );
    let album = |title: &str, artist: &str, album_artist: &str| Track {
        source_id: "internal".into(),
        title: format!("{title} 1"),
        artist: artist.into(),
        album: title.into(),
        album_artist: album_artist.into(),
        path: format!("/data/music/{title}/1.flac").into(),
        online: true,
        ..Default::default()
    };
    m.library.tracks = vec![
        album("Zebra", "ABBA", "ABBA"),
        album("Alpha", "The Zombies", "The Zombies"),
        album("Middle", "Beatles", "Beatles"),
        album("Arrival", "ABBA", "ABBA"),
        // No album artist: listed (and ordered) under its song's artist.
        album("Now", "Moby", ""),
    ];
    let tracks = m.library.tracks.clone();
    m.screen = Screen::Albums;
    m.settings.album_order = reborn_core::AlbumOrder::Title;
    ui.invalidate_catalog();
    let labels = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &tracks).into_iter().map(|r| r.label).collect()
    };
    assert_eq!(
        labels(&ui, &m),
        ["Alpha", "Arrival", "Middle", "Now", "Zebra"]
    );
    assert_eq!(ui.row_letter(&m, &tracks, 4), Some('Z'));
    // By artist ("The" skipped), then title; the letter is the artist's.
    m.settings.album_order = reborn_core::AlbumOrder::Artist;
    assert_eq!(
        labels(&ui, &m),
        ["Arrival", "Zebra", "Middle", "Now", "Alpha"]
    );
    let letters: Vec<_> = (0..5)
        .filter_map(|i| ui.row_letter(&m, &tracks, i))
        .collect();
    assert_eq!(letters, ['A', 'A', 'B', 'M', 'Z']);
    // Cover Flow and the grid share the order.
    for view in [
        reborn_core::AlbumView::CoverFlow,
        reborn_core::AlbumView::Grid,
    ] {
        m.settings.album_view = view;
        m.navigation.focus = 1;
        assert_eq!(ui.row_at(&m, &tracks, 1).unwrap().label, "Zebra");
    }
    // Old settings files read Title.
    let old: reborn_core::Settings = serde_json::from_value(serde_json::json!({
        "volume": 35, "screen_timeout_seconds": 60, "music_directory": "/data/music"
    }))
    .unwrap();
    assert_eq!(old.album_order, reborn_core::AlbumOrder::Title);
}

/// 60 songs, ten under each of A to F, as Songs lists them.
fn lettered_library() -> Vec<Track> {
    (0..60)
        .map(|i| Track {
            id: i,
            source_id: "internal".into(),
            title: format!("{}{}", (b'A' + (i / 10) as u8) as char, i % 10),
            genre: "Rock".into(),
            path: format!("/data/music/{i}.flac").into(),
            online: true,
            ..Default::default()
        })
        .collect()
}

#[test]
fn fast_scrolling_steps_by_letter_and_lingers() {
    // Y2Reborn #30: once the letter shows, each detent goes to the next or
    // previous letter; 700 ms after the last detent rows step again.
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    m.library.tracks = lettered_library();
    ui.invalidate_catalog();
    let tracks = m.library.tracks.clone();
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 1, "a slow detent is one row");
    assert!(ui.fast_scroll_until.is_none());
    ui.model_action(&mut m, Action::WheelClockwise(2));
    assert_eq!(
        m.navigation.focus, 3,
        "quick: rows, no letter (Y2Linux #64)"
    );
    assert!(ui.fast_scroll_until.is_none());
    // A real spin (3 steps) shows it; 4 steps was out of reach (#64, 9.2.2).
    ui.model_action(&mut m, Action::WheelClockwise(3));
    assert_eq!(m.navigation.focus, 6, "spin: rows, and the letter shows");
    assert!(ui.fast_scroll_until.is_some());
    assert_eq!(ui.row_letter(&m, &tracks, 6), Some('A'));
    // Letter mode: one letter per detent at a turning pace.
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(
        m.navigation.focus, 12,
        "B (Play All and Shuffle All above the songs)"
    );
    // Reborn #91: a letter's first row is at the top, forwards as backwards.
    assert_eq!(m.navigation.scroll, 12, "B at the top");
    // Y2Linux #64: a fast spin's next detent (31 ms later) keeps B and the letter up; a whole
    // spin no longer crosses the alphabet.
    ui.model_action(&mut m, Action::WheelClockwise(4));
    assert_eq!(m.navigation.focus, 12, "too soon after B: still B");
    assert!(ui.fast_scroll_until.unwrap() > Instant::now());
    let (at, forward) = ui.letter_step_at.unwrap();
    ui.letter_step_at = Some((at - Duration::from_millis(150), forward));
    ui.model_action(&mut m, Action::WheelClockwise(4));
    assert_eq!(m.navigation.focus, 22, "C");
    assert_eq!(m.navigation.scroll, 22, "C at the top");
    // Turning back stays by letter: the letter before.
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 12, "back to B");
    assert_eq!(m.navigation.scroll, 12, "B at the top");
    // From inside a letter, back goes to its first row, then the one before.
    m.navigation.focus = 17;
    ui.letter_step_at = None; // turned at a turning pace
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 12);
    ui.letter_step_at = None; // turned at a turning pace
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 2, "A");
    ui.letter_step_at = None; // turned at a turning pace
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 0, "Play All, above the letters");
    ui.letter_step_at = None; // turned at a turning pace
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 0, "stays at the top");
    // After the last letter: its last row, where the list stops.
    m.navigation.focus = 54;
    ui.letter_step_at = None;
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 61, "no letter after F");
    ui.letter_step_at = None;
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 61);
    // Each detent kept the letter up; once it lingered out, rows again.
    assert!(ui.fast_scroll_until.unwrap() > Instant::now());
    ui.fast_scroll_until = Some(Instant::now() - Duration::from_millis(1));
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(m.navigation.focus, 60, "one row after the linger");
}

#[test]
fn fast_scrolling_settings_set_the_linger_and_albums_without_letters() {
    // Y2Reborn #256: Letters Stay sets how long the letter lingers.
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    m.library.tracks = lettered_library();
    m.settings.fast_scroll.letters_stay_ms = 1_500;
    ui.invalidate_catalog();
    let before = Instant::now();
    ui.model_action(&mut m, Action::WheelClockwise(3));
    let lingers = ui.fast_scroll_until.unwrap() - before;
    assert!(lingers >= Duration::from_millis(1_500) && lingers < Duration::from_millis(1_700));

    // #171: Letters in Album Views off: a spin through Albums moves two albums, no letter.
    let mut m = app(Screen::Albums);
    m.library.tracks = lettered_library()
        .into_iter()
        .map(|t| Track {
            album: format!("{} album", t.title),
            ..t
        })
        .collect();
    m.settings.fast_scroll.album_views = false;
    ui.fast_scroll_until = None;
    ui.invalidate_catalog();
    let tracks = m.library.tracks.clone();
    let start = m.navigation.focus;
    ui.model_action(&mut m, Action::WheelClockwise(4));
    assert_eq!(m.navigation.focus, start + 2, "two albums at most");
    assert_eq!(ui.row_letter(&m, &tracks, m.navigation.focus), None);
    // Y2Reborn #288: no bubble either, which showed the album title's letter.
    assert!(ui.fast_scroll_until.is_none(), "no letter bubble");
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, start + 3, "then a row, not a letter");
    // On, as it came: the same spin brings the letters.
    m.settings.fast_scroll.album_views = true;
    ui.fast_scroll_until = None;
    let start = m.navigation.focus;
    ui.model_action(&mut m, Action::WheelClockwise(4));
    assert_eq!(m.navigation.focus, start + 4);
    assert!(ui.row_letter(&m, &tracks, m.navigation.focus).is_some());
}

#[test]
fn lists_without_letters_keep_their_row_steps() {
    // A genre's songs keep the library's order: no letters to step by.
    let mut ui = radios();
    let mut m = app(Screen::Tracks);
    m.library.tracks = lettered_library();
    m.navigation.filter = "genre:Rock".into();
    ui.invalidate_catalog();
    let tracks = m.library.tracks.clone();
    ui.model_action(&mut m, Action::WheelClockwise(4));
    assert_eq!(m.navigation.focus, 4);
    assert!(ui.fast_scroll_until.is_some());
    assert_eq!(ui.row_letter(&m, &tracks, 4), None);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 5, "a row, not a letter");
    // Settings never accelerate nor jump.
    let mut m = app(Screen::Settings);
    ui.fast_scroll_until = Some(Instant::now() + Duration::from_secs(1));
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 1);
}

#[test]
fn the_wheel_adjusts_brightness_in_five_percent_steps_after_select() {
    // Y2Linux #74: Select on the card cycled 20 % steps from 20 %.
    let mut ui = radios();
    let mut m = app(Screen::SettingsDisplay);
    m.settings.brightness = 80;
    m.navigation.focus = 0;
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::None);
    assert!(ui.adjusting_brightness);
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(3)),
        Effect::SetBrightness(85),
        "one step per detent, even a fast one"
    );
    m.settings.brightness = 100;
    assert_eq!(
        ui.model_action(&mut m, Action::WheelClockwise(1)),
        Effect::SetBrightness(100)
    );
    m.settings.brightness = 5;
    assert_eq!(
        ui.model_action(&mut m, Action::WheelCounterClockwise(1)),
        Effect::SetBrightness(5),
        "5 % is the dimmest"
    );
    // Back ends adjusting and stays on Display; the wheel moves the focus again.
    assert_eq!(ui.model_action(&mut m, Action::Back), Effect::None);
    assert_eq!(m.screen, Screen::SettingsDisplay);
    assert!(!ui.adjusting_brightness);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(m.navigation.focus, 1);
}

#[test]
fn an_artists_albums_go_oldest_first_and_name_their_year() {
    // Y2Reborn #66 (Y2Linux #68): albums under an artist were A to Z without a year.
    let song = |album: &str, artist: &str, year: u16, n: i64| Track {
        id: n,
        source_id: "internal".into(),
        path: format!("/data/music/{album}/{n}.flac").into(),
        title: format!("Song {n}"),
        artist: artist.into(),
        album: album.into(),
        album_artist: artist.into(),
        duration_ms: 180_000,
        online: true,
        year,
        ..Default::default()
    };
    let tracks = vec![
        song("Zenith", "Band", 1979, 1),
        song("Zenith", "Band", 1981, 2),
        song("Alpha", "Band", 2001, 3),
        song("Middle", "Band", 0, 4),
        song("Other", "Act", 1990, 5),
    ];
    let ui = radios();
    let mut m = app(Screen::Artist);
    m.navigation.filter = "artist:Band".into();
    let rows = ui.rows(&m, &tracks);
    let albums: Vec<_> = rows
        .iter()
        .skip(2)
        .map(|r| (r.label.as_str(), r.secondary.as_str()))
        .collect();
    assert_eq!(
        albums,
        [
            ("Zenith", "Band · 1979"),
            ("Alpha", "Band · 2001"),
            ("Middle", "Band")
        ],
        "oldest first (an album's earliest song), unknown last"
    );
    let zenith = crate::album_filter(&tracks[0]);
    assert_eq!(
        ui.album_detail(&m, &tracks, &zenith),
        "1979 · 2 songs · 6 min"
    );
    // Album Order by artist: each artist's albums by year too.
    let mut m = app(Screen::Albums);
    m.settings.album_order = reborn_core::AlbumOrder::Artist;
    let order: Vec<_> = ui
        .rows(&m, &tracks)
        .iter()
        .map(|r| r.label.clone())
        .collect();
    assert_eq!(order, ["Other", "Zenith", "Alpha", "Middle"]);
    // Y2Reborn #75: Customize > Browsing > Artist's Albums, newest first or A to Z, on the
    // artist's page and within each artist of Albums by artist; no year stays last by year.
    let labels = |m: &AppModel| -> Vec<String> {
        ui.rows(m, &tracks)
            .iter()
            .map(|r| r.label.clone())
            .collect()
    };
    let mut page = app(Screen::Artist);
    page.navigation.filter = "artist:Band".into();
    for (order, artist, albums) in [
        (
            reborn_core::ArtistAlbums::NewestFirst,
            ["Alpha", "Zenith", "Middle"],
            ["Other", "Alpha", "Zenith", "Middle"],
        ),
        (
            reborn_core::ArtistAlbums::Title,
            ["Alpha", "Middle", "Zenith"],
            ["Other", "Alpha", "Middle", "Zenith"],
        ),
    ] {
        page.settings.artist_albums = order;
        m.settings.artist_albums = order;
        assert_eq!(labels(&page)[2..], artist, "{order:?}");
        assert_eq!(labels(&m), albums, "{order:?}");
    }
    // The picker: three choices, Oldest First by default.
    let mut ui = radios();
    let mut m = app(Screen::Customize);
    m.navigation.filter = "browsing".into();
    let row = ui
        .rows(&m, &tracks)
        .into_iter()
        .find(|r| r.key == "choose:artist_albums")
        .unwrap();
    assert_eq!(row.secondary, "Oldest First");
    select_key(&mut ui, &mut m, "choose:artist_albums");
    let choices: Vec<_> = ui.rows(&m, &tracks).into_iter().map(|r| r.label).collect();
    assert_eq!(choices, ["Oldest First", "Newest First", "A to Z"]);
    assert_eq!(
        select_key(&mut ui, &mut m, "set:artist_albums:1"),
        Effect::SetArtistAlbums(reborn_core::ArtistAlbums::NewestFirst)
    );
}

#[test]
#[ignore]
fn profile_albums_150k() {
    // Y2Reborn #66: the album lists with years on a 150 000-song library (host timing).
    let mut tracks = vec![];
    for a in 0..1500 {
        for al in 0..10 {
            for n in 0..10 {
                tracks.push(Track {
                    id: tracks.len() as i64,
                    source_id: "internal".into(),
                    title: format!("t{n}"),
                    artist: format!("Artist {a}"),
                    album: format!("Album {al}"),
                    album_artist: format!("Artist {a}"),
                    track: n,
                    path: format!("/data/music/{a}/{al}/{n}.mp3").into(),
                    online: true,
                    year: 1960 + ((a * 7 + al * 3) % 60) as u16,
                    ..Default::default()
                });
            }
        }
    }
    let ui = Ui::default();
    let mut m = app(Screen::Albums);
    m.settings.album_order = reborn_core::AlbumOrder::Artist;
    let t = std::time::Instant::now();
    let n = ui.rows(&m, &tracks).len();
    eprintln!("albums by artist {n} rows in {:?}", t.elapsed());
    let mut m = app(Screen::Artist);
    m.navigation.filter = "artist:Artist 700".into();
    let t = std::time::Instant::now();
    let n = ui.rows(&m, &tracks).len();
    eprintln!("artist page {n} rows in {:?}", t.elapsed());
    let key = crate::album_filter(&tracks[70_000]);
    let t = std::time::Instant::now();
    let line = ui.album_detail(&m, &tracks, &key);
    eprintln!(
        "album line {line:?} (counts all albums once) in {:?}",
        t.elapsed()
    );
}

#[test]
fn home_menu_moves_a_place_and_home_follows_its_order() {
    // Y2Reborn #53: hold Select on a place in Customize > Home Menu, turn, press.
    let mut ui = radios();
    let mut m = app(Screen::HomeMenu);
    let keys = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &[]).into_iter().map(|r| r.key).collect()
    };
    assert_eq!(keys(&ui, &m)[0], "home_show:music");
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::ContextMenu);
    assert!(
        m.navigation.modal.is_none(),
        "no menu: the place is carried"
    );
    for _ in 0..10 {
        ui.model_action(&mut m, Action::WheelClockwise(1));
    }
    assert_eq!(
        keys(&ui, &m)[10],
        "home_show:music",
        "drawn at its new place"
    );
    assert_eq!(m.navigation.focus, 10);
    let Effect::SetHomeOrder(order) = ui.model_action(&mut m, Action::Select) else {
        panic!("Select places it");
    };
    assert_eq!(order.last().map(String::as_str), Some("music"));
    m.settings.home_order = order;
    let home: Vec<_> = crate::pages::home_rows(&m.settings, (false, false))
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(
        home,
        [
            "now_playing",
            "playlists",
            "radio",
            "search",
            "music",
            "settings"
        ]
    );
    // Back leaves a carried place where it was.
    m.navigation.focus = 0;
    ui.model_action(&mut m, Action::ContextMenu);
    ui.model_action(&mut m, Action::WheelClockwise(1));
    assert_eq!(ui.model_action(&mut m, Action::Back), Effect::None);
    assert_eq!(m.screen, Screen::HomeMenu);
    assert_eq!(keys(&ui, &m)[0], "home_audiobooks");
}

#[test]
fn a_playlist_moves_to_another_place_in_the_playlists_list() {
    // Y2Reborn #33: playlists were Favorites first, then A to Z, always.
    let (mut ui, mut m) = playlists_app();
    let names = |ui: &Ui, m: &AppModel| -> Vec<String> {
        ui.rows(m, &[])
            .into_iter()
            .skip(1)
            .map(|r| r.label)
            .collect()
    };
    assert_eq!(names(&ui, &m), ["Favorites", "another", "Road Trip"]);
    m.navigation.focus = 3;
    ui.model_action(&mut m, Action::ContextMenu);
    let options: Vec<_> = ui
        .modal_rows_public(&m, &[])
        .into_iter()
        .map(|r| r.key)
        .collect();
    m.navigation.modal_focus = options.iter().position(|k| k == "pl_move").unwrap();
    ui.model_action(&mut m, Action::Select);
    ui.model_action(&mut m, Action::WheelCounterClockwise(1));
    assert_eq!(names(&ui, &m), ["Favorites", "Road Trip", "another"]);
    let Effect::SetPlaylistOrder(order) = ui.model_action(&mut m, Action::Select) else {
        panic!("Select places it");
    };
    assert_eq!(
        order,
        [
            "/data/music/Playlists/Favorites.m3u8",
            "/data/music/Playlists/Road Trip.m3u8",
            "/data/music/Mixes/another.m3u"
        ]
    );
    m.settings.playlist_order = order;
    assert_eq!(names(&ui, &m), ["Favorites", "Road Trip", "another"]);
}

/// Y2Reborn #74: with Playlists and Search off Home, Music has ten lists; turning down reaches
/// the last, which scrolls into view as in every list (it stayed below the screen).
#[test]
fn music_scrolls_its_lists_into_view() {
    let mut ui = radios();
    ui.motion_fixed = true;
    let mut m = app(Screen::Music);
    m.settings.show_on_home("playlists", false);
    m.settings.show_on_home("search", false);
    let tracks = m.library.tracks.clone();
    assert_eq!(ui.rows(&m, &tracks).len(), 10);
    for _ in 0..9 {
        ui.model_action(&mut m, Action::WheelClockwise(1));
    }
    assert_eq!(m.navigation.focus, 9);
    let quads = ui.draw(&m, &tracks, false);
    let text = drawn_text(&quads);
    assert!(
        text.contains("Search") && !text.contains("Artists"),
        "{text}"
    );
    let focus = quads
        .iter()
        .position(|q| q.color == components::FOCUS_FILL)
        .unwrap();
    assert!(
        quads[focus].y + quads[focus].h <= 360.,
        "the focus row is on the screen"
    );
}

/// #74: a long settings list (Balance, 21 rows) scrolls on the screen as the Skin list does: six
/// rows down to the bottom edge, the last reached by the wheel.
#[test]
fn a_long_settings_list_scrolls_on_the_screen() {
    let mut ui = radios();
    ui.motion_fixed = true;
    let mut m = app(Screen::Balance);
    let tracks = m.library.tracks.clone();
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(
        text.contains("Left +5 dB") && !text.contains("Left +4 dB"),
        "six rows fit: {text}"
    );
    let rows = ui.rows(&m, &tracks).len();
    for _ in 1..rows {
        ui.model_action(&mut m, Action::WheelClockwise(1));
    }
    let text = drawn_text(&ui.draw(&m, &tracks, false));
    assert!(
        text.contains("Right +10 dB") && !text.contains("Left +10 dB"),
        "{text}"
    );
}

/// Y2Linux #73: the status bar shows Wi-Fi and Bluetooth only while connected; a radio that is only
/// on draws nothing there (it was dim, and read as connected).
#[test]
fn the_status_bar_shows_the_radios_only_while_connected() {
    let mut ui = radios();
    let m = app(Screen::Settings);
    // The icons drawn in the status bar: mask quads in its band, left of the battery.
    let icons = |ui: &Ui| {
        ui.draw(&m, &m.library.tracks, false)
            .iter()
            .filter(|q| q.tex == reborn_graphics::Tex::Mask && q.y < 34. && q.x > 300.)
            .count()
    };
    // Off, with the last Wi-Fi status still "connected": no icon either.
    ui.wifi.powered = false;
    ui.wifi.status = WifiStatus::Connected("Home Wi-Fi".into());
    ui.bluetooth.powered = false;
    let off = icons(&ui);
    ui.wifi.powered = true;
    ui.wifi.status = WifiStatus::Disconnected;
    ui.bluetooth.powered = true;
    for d in &mut ui.bluetooth.devices {
        d.connected = false;
    }
    assert_eq!(icons(&ui), off, "on but not connected: as if off");
    ui.wifi.status = WifiStatus::Connected("Home Wi-Fi".into());
    assert!(icons(&ui) > off, "connected Wi-Fi shows");
}

#[test]
fn settings_count_the_songs_they_are_given() {
    // Each frame takes the library out of the model while normalize runs: Settings and
    // Settings > Library counted that empty list, so the count cache flipped every frame
    // and the draw counted the whole library again.
    let ui = Ui::default();
    for screen in [Screen::Settings, Screen::SettingsLibrary] {
        let mut m = app(screen);
        let tracks = std::mem::take(&mut m.library.tracks);
        let page = pages::page(&ui, &m, &tracks);
        assert!(
            page.rows.iter().any(|row| row.secondary == "9 songs"),
            "{screen:?}: {:?}",
            page.rows
        );
    }
}

#[test]
fn library_settings_say_which_audio_the_scan_left_out() {
    use reborn_core::ScanSummary;
    let ui = radios();
    let mut m = app(Screen::SettingsLibrary);
    // Nothing left out (or no scan yet): the line says what the row in focus does.
    assert_eq!(
        crate::pages::page(&ui, &m, &m.library.tracks.clone()).status,
        crate::settings_help::hint("home_menu").map(str::to_owned)
    );
    m.library.last_scan = Some(ScanSummary {
        discovered: 89,
        unplayable: [("wma".into(), 40), ("dsf".into(), 2), ("dff".into(), 1)].into(),
        ..Default::default()
    });
    let note = "43 files can't be played here (WMA, DSD), so they aren't in your library.";
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.status.as_deref(), Some(note));
    let drawn = drawn_text(&ui.draw(&m, &m.library.tracks, false));
    assert!(drawn.contains("can't be played here"), "{drawn}");
    // While a scan runs the old count is not shown.
    m.library.scanning = true;
    assert_eq!(
        crate::pages::page(&ui, &m, &m.library.tracks.clone()).status,
        crate::settings_help::hint("home_menu").map(str::to_owned)
    );
    // One file, and more than three types.
    let one = [("mpc".to_owned(), 1)].into();
    assert_eq!(
        crate::components::unplayable_note(&one).as_deref(),
        Some("1 file can't be played here (MPC), so it isn't in your library.")
    );
    let many = [("wma", 5), ("mpc", 4), ("tta", 3), ("ac3", 1)]
        .map(|(k, n)| (k.to_owned(), n))
        .into();
    assert_eq!(
        crate::components::unplayable_note(&many).as_deref(),
        Some("13 files can't be played here (WMA, MPC, TTA, …), so they aren't in your library.")
    );
    // Y2Linux #84: a file that could not be read (a 118-hour audiobook) is named too.
    let scan = ScanSummary {
        unreadable: 1,
        unplayable: one,
        ..Default::default()
    };
    assert_eq!(
        crate::components::left_out_note(&scan).as_deref(),
        Some(
            "1 file can't be played here (MPC), so it isn't in your library. 1 more couldn't be \
             read."
        )
    );
    let unreadable_only = ScanSummary {
        unreadable: 2,
        ..Default::default()
    };
    assert!(crate::components::left_out_note(&unreadable_only)
        .is_some_and(|note| note.starts_with("2 files couldn't be read")));
    assert_eq!(
        crate::components::left_out_note(&ScanSummary::default()),
        None
    );
    // The longest notes fit Settings' two hint lines.
    for scan in [
        ScanSummary {
            unreadable: 12_345,
            unplayable: many.clone(),
            ..Default::default()
        },
        ScanSummary {
            unreadable: 12_345,
            ..Default::default()
        },
    ] {
        let note = crate::components::left_out_note(&scan).unwrap();
        let lines = crate::screens::wrap_lines(&note, 420., crate::text::Face::R11, 3);
        assert!(lines.len() <= 2, "{lines:?}");
    }
}

#[test]
fn without_wifi_the_update_page_leads_to_wifi_instead_of_waiting() {
    // Y2Reborn #96: Check for Updates and Update Now waited ~30 s for the server with Wi-Fi off.
    let mut ui = radios();
    let mut m = software_update();
    let keys = |ui: &Ui, m: &AppModel| -> Vec<String> {
        crate::pages::page(ui, m, &[])
            .rows
            .into_iter()
            .map(|r| r.key)
            .collect()
    };
    assert!(ui.online());
    assert_eq!(
        keys(&ui, &m),
        [
            "task:update_check",
            "update_notifications",
            "whats_new",
            "whats_new_after_update"
        ]
    );
    ui.wifi.status = WifiStatus::Disconnected;
    assert_eq!(
        keys(&ui, &m),
        [
            "wifi",
            "update_notifications",
            "whats_new",
            "whats_new_after_update"
        ]
    );
    assert_eq!(select_key(&mut ui, &mut m, "wifi"), Effect::None);
    assert_eq!(m.screen, Screen::Wifi);
    let mut m = software_update();
    m.platform.snapshot.update = UpdateState {
        phase: UpdatePhase::Available {
            version: "1.0.0-beta.9".into(),
        },
        can_download: true,
        ..Default::default()
    };
    assert_eq!(
        keys(&ui, &m),
        [
            "wifi",
            "update_notifications",
            "whats_new",
            "whats_new_after_update"
        ]
    );
    ui.wifi.status = WifiStatus::Connected("Home".into());
    assert_eq!(
        keys(&ui, &m),
        [
            "update_now",
            "update_notifications",
            "whats_new",
            "whats_new_after_update"
        ]
    );
}

#[test]
fn update_notifications_are_a_toggle_on_software_update_and_start_off() {
    // Y2Reborn #97: opt in, so the player never nags unasked.
    let mut ui = radios();
    let mut m = software_update();
    assert!(!m.settings.update_notifications);
    let toggle = |ui: &Ui, m: &AppModel| {
        crate::pages::page(ui, m, &[])
            .rows
            .into_iter()
            .find(|r| r.key == "update_notifications")
            .map(|r| (r.label, r.kind))
    };
    assert_eq!(
        toggle(&ui, &m),
        Some(("Update Notifications".into(), RowKind::Toggle(false)))
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "update_notifications"),
        Effect::SetUpdateNotices(true)
    );
    m.settings.update_notifications = true;
    assert_eq!(
        toggle(&ui, &m),
        Some(("Update Notifications".into(), RowKind::Toggle(true)))
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "update_notifications"),
        Effect::SetUpdateNotices(false)
    );
    // Not while a check runs: that page has nothing to choose.
    m.platform.busy = Some(PlatformTask::UpdateCheck);
    assert_eq!(toggle(&ui, &m), None);
}

#[test]
fn holding_select_on_a_quick_menu_tile_opens_its_settings() {
    // Y2Reborn #101: hold Wi-Fi or Bluetooth to choose a network or a device, as on a phone.
    let mut ui = radios();
    let open = |ui: &mut Ui, m: &mut AppModel, key: &str| {
        ui.model_action(m, Action::PowerHold);
        ui.model_action(m, Action::PowerHoldCancel);
        let rows = ui.quick_menu_rows(m);
        m.navigation.modal_focus = rows.iter().position(|r| r.key == key).unwrap();
    };
    for (key, screen) in [
        ("quick:wifi", Screen::Wifi),
        ("quick:bluetooth", Screen::Bluetooth),
        ("quick:brightness", Screen::SettingsDisplay),
    ] {
        let mut m = app(Screen::NowPlaying);
        open(&mut ui, &mut m, key);
        assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
        assert_eq!(
            (m.navigation.modal.clone(), m.screen),
            (None, screen),
            "{key}"
        );
        ui.model_action(&mut m, Action::Back);
        assert_eq!(m.screen, Screen::NowPlaying, "{key}: Back returns");
    }
    // Rows without a page do nothing; a plain Select still switches.
    let mut m = app(Screen::NowPlaying);
    open(&mut ui, &mut m, "quick:restart");
    assert_eq!(ui.model_action(&mut m, Action::ContextMenu), Effect::None);
    assert_eq!(m.navigation.modal, Some(Modal::QuickMenu));
    open(&mut ui, &mut m, "quick:wifi");
    assert_eq!(ui.model_action(&mut m, Action::Select), Effect::WifiPower);
}

#[test]
fn films_have_their_own_place_and_never_stand_among_the_songs() {
    let mut ui = radios();
    let mut m = app(Screen::Home);
    assert!(
        !ui.rows(&m, &m.library.tracks)
            .iter()
            .any(|r| r.key == "videos"),
        "no films, no Videos on Home"
    );
    m.library.tracks[0].codec = "h264/aac".into();
    m.library.tracks[0].title = "Holiday".into();
    m.library.tracks[0].duration_ms = 125_000;
    let tracks = m.library.tracks.clone();
    assert!(tracks[0].is_video() && !tracks[0].is_music());
    let home = ui.rows(&m, &tracks);
    m.navigation.focus = home.iter().position(|r| r.key == "videos").unwrap();
    ui.action(&mut m, &tracks, Action::Select);
    assert_eq!(m.screen, Screen::Videos);
    let rows = ui.rows(&m, &tracks);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].label.as_str(), rows[0].key.as_str()),
        ("Holiday", "track:0")
    );
    assert_eq!(rows[0].secondary, "2 min");
    // Select plays the film at once and shows it, with the other films as
    // its collection in the list's order: Next is the film below (#128).
    // A second film comes with a new library, as a scan publishes it.
    let mut tracks = tracks.clone();
    tracks[2].codec = "h264/aac".into();
    tracks[2].title = "Arrival".into();
    m.library.tracks = tracks.clone();
    let rows = ui.rows(&m, &tracks);
    let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["track:2", "track:0"]);
    m.navigation.focus = 1;
    match ui.action(&mut m, &tracks, Action::Select) {
        Effect::PlayCollection {
            selected, members, ..
        } => assert_eq!((selected, members), (0, vec![2, 0])),
        other => panic!("a film plays with the Videos list: {other:?}"),
    }
    assert_eq!(m.screen, Screen::NowPlaying);
    // Songs does not list it.
    let mut songs = app(Screen::Tracks);
    songs.library.tracks = tracks.clone();
    assert!(!ui.rows(&songs, &tracks).iter().any(|r| r.key == "track:0"));
}

/// The Videos list is made once per library: each count and window of a frame read it, and
/// making it sorts every film by title.
#[test]
fn the_videos_list_is_kept_until_the_library_changes() {
    let ui = radios();
    let mut m = app(Screen::Videos);
    for t in &mut m.library.tracks[..2] {
        t.codec = "h264/aac".into();
    }
    let tracks = m.library.tracks.clone();
    assert_eq!(ui.row_count(&m, &tracks), 2);
    // A mark in the kept rows: rows made again would lose it.
    if let Some((_, rows)) = ui.video_rows.borrow_mut().as_mut() {
        rows[0].label = "Kept".into();
    }
    let label = |rows: Vec<Item>| rows.first().map(|r| r.label.clone());
    assert_eq!(
        label(ui.visible_rows(&m, &tracks, 0, 2)).as_deref(),
        Some("Kept")
    );
    assert_eq!(
        ui.row_at(&m, &tracks, 0).map(|r| r.label).as_deref(),
        Some("Kept")
    );
    assert_eq!(label(ui.rows(&m, &tracks)).as_deref(), Some("Kept"));
    // A new library: its own rows.
    let tracks = tracks.clone();
    assert_eq!(label(ui.rows(&m, &tracks)).as_deref(), Some("Song 0"));
    assert_eq!(ui.row_count(&m, &tracks), 2);
}

#[test]
fn a_song_opened_again_after_a_seek_keeps_its_quality_tag() {
    use crate::views_playing::{quality_label, starting};
    let track = library().remove(0);
    let mut m = app(Screen::NowPlaying);
    m.playback = PlaybackState::Buffering;
    assert!(starting(&m), "a song being opened says Starting…");
    // The same song again after a seek: no orange note over `LOSSLESS · 44.1 kHz`.
    m.reopening = true;
    assert!(!starting(&m));
    assert!(quality_label(&track).is_some_and(|label| label.starts_with("LOSSLESS")));
    m.playback = PlaybackState::Playing;
    assert!(!starting(&m));
}

#[test]
fn battery_saver_is_a_picker_of_battery() {
    // Settings v2: Battery Saver lives on Battery (the picker keeps its Display filter, so a
    // session saved there reads in older versions).
    let mut ui = radios();
    let mut m = app(Screen::Battery);
    let keys = |ui: &Ui, m: &AppModel| -> Vec<String> {
        let rows = ui.rows(m, &m.library.tracks);
        rows.into_iter().map(|r| r.key).collect()
    };
    assert_eq!(keys(&ui, &m), ["battery_saver"]);
    assert_eq!(select_key(&mut ui, &mut m, "battery_saver"), Effect::None);
    assert_eq!(
        (m.screen, m.navigation.filter.as_str()),
        (Screen::SettingsDisplay, crate::BATTERY_SAVER)
    );
    assert_eq!(crate::screens::screen_title(&m), "Battery › Battery Saver");
    assert_eq!(
        keys(&ui, &m),
        ["saver_set:off", "saver_set:automatic", "saver_set:on"]
    );
    assert_eq!(
        select_key(&mut ui, &mut m, "saver_set:on"),
        Effect::SetBatterySaver(reborn_core::BatterySaver::On)
    );
    // At 15 % that has turned itself on says so on Battery.
    m.screen = Screen::Battery;
    m.navigation.filter.clear();
    m.platform.battery.percent = Some(12);
    m.platform.battery.charging = reborn_core::platform::ChargingState::OnBattery;
    m.platform.battery.cable = false;
    let page = crate::pages::page(&ui, &m, &m.library.tracks.clone());
    assert_eq!(page.rows[0].secondary, "On now");
}

/// Y2Reborn #284: a library list opened again, forward too, returns to the row it was left at;
/// Settings starts at its top.
#[test]
fn library_lists_remember_their_row_going_forward_too() {
    let mut m = AppModel::default();
    Ui::go(&mut m, Screen::Artists, "");
    m.navigation.focus = 37;
    m.navigation.scroll = 30;
    Ui::back(&mut m);
    assert_eq!(m.screen, Screen::Home);
    Ui::go(&mut m, Screen::Artists, "");
    assert_eq!((m.navigation.focus, m.navigation.scroll), (37, 30), "back at the artist left");
    // Home's own button keeps it too.
    m.navigation.focus = 12;
    Ui::home(&mut m);
    Ui::go(&mut m, Screen::Artists, "");
    assert_eq!(m.navigation.focus, 12);
    // Each artist's page keeps its own row; a new one starts at the top.
    Ui::go(&mut m, Screen::Artist, "artist:A");
    m.navigation.focus = 3;
    Ui::back(&mut m);
    Ui::go(&mut m, Screen::Artist, "artist:B");
    assert_eq!(m.navigation.focus, 0, "another artist starts at the top");
    Ui::back(&mut m);
    Ui::go(&mut m, Screen::Artist, "artist:A");
    assert_eq!(m.navigation.focus, 3);
    // Settings is not a library list.
    Ui::home(&mut m);
    Ui::go(&mut m, Screen::Settings, "");
    m.navigation.focus = 4;
    Ui::back(&mut m);
    Ui::go(&mut m, Screen::Settings, "");
    assert_eq!(m.navigation.focus, 0);
}

/// Y2Linux #178: Add to / Remove from Favorites carry a heart in every menu, other rows none.
#[test]
fn favorites_rows_carry_a_heart() {
    use crate::canvas::Icon;
    use crate::components::favorite_icon;
    assert_eq!(favorite_icon("fav_toggle", "Add to Favorites"), Some(Icon::Heart));
    assert_eq!(
        favorite_icon("fav_toggle", "Remove from Favorites"),
        Some(Icon::HeartOn)
    );
    assert_eq!(favorite_icon("radio_favorite", "Add to Favorites"), Some(Icon::Heart));
    assert_eq!(favorite_icon("play_next", "Play Next"), None);
}
