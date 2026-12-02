//! What every setting does, in words (Settings v2, docs/ui/REBORN-SETTINGS-V2-PLAN.md): the one
//! line under a settings page for the row in focus (`hint`), the longer text that holding Select
//! on a row shows (`more`) and the way back to how the player came (`restore`). A new settings row
//! gets its entry here in the same change; `tests::every_settings_row_is_explained` fails without.
use crate::Ui;
use reborn_core::{AppModel, Effect, Screen, Settings};

/// One setting's words: its key (a `*` at the end matches every key that starts so), the line
/// under its page and what holding Select shows.
struct Help {
    key: &'static str,
    hint: &'static str,
    more: &'static str,
}

const fn help(key: &'static str, hint: &'static str, more: &'static str) -> Help {
    Help { key, hint, more }
}

/// Every settings row, place by place. Hints fit two lines under a page (one on the root).
const HELP: &[Help] = &[
    // ------------------------------------------------------------------ the root
    help(
        "bluetooth",
        "Headphones, speakers and cars: pair, connect and choose their sound.",
        "",
    ),
    help(
        "wifi",
        "The network for updates, radio, Wi-Fi Share, Last.fm and the clock.",
        "",
    ),
    help(
        "audio",
        "The equalizer, the volume, what plays between songs and where.",
        "",
    ),
    help(
        "display",
        "Brightness, when the screen turns off, the skin and list motion.",
        "",
    ),
    help(
        "customize",
        "What the buttons do, the hold time, wheel clicks and vibration.",
        "",
    ),
    help(
        "library",
        "Home, how lists are sorted, storage, Wi-Fi Share and Last.fm.",
        "",
    ),
    help(
        "battery",
        "How full the battery is, and Battery Saver for longer listening.",
        "",
    ),
    help(
        "update",
        "Updates, the player's name, the clock, reports, resets and About.",
        "",
    ),
    // ------------------------------------------------------------------ Bluetooth
    help(
        "bt_codecs",
        "How music is sent to Bluetooth headphones and speakers.",
        "Bluetooth sends music in a codec: SBC works with everything, AAC suits AirPods and \
         iPhones' headphones, LDAC suits Sony headphones. Auto picks the best one both sides \
         support, and is the right choice for most people.",
    ),
    help(
        "bt_receiver",
        "Receiver Mode: the mode's page and its switch.",
        "",
    ),
    help(
        "receiver_mode",
        "Let a phone play its music to this player.",
        "Bluetooth Receiver turns the player into a Bluetooth speaker: a phone connects from its \
         own Bluetooth menu and its music plays through the headphone jack, with your volume, \
         balance and EQ. Local playback stops while it is on and comes back paused when it is \
         turned off.",
    ),
    help(
        "receiver_visible",
        "Whether phones that don't know the player can find and pair with it.",
        "While Receiver Mode is on the player stays visible to phones, so you can connect at any \
         time. Hide it to stay out of other people's Bluetooth lists; phones already paired \
         still connect.",
    ),
    help("receiver_phone", "The phone connected to the player.", ""),
    help(
        "receiver_disconnect",
        "End the phone's connection; it can connect again whenever it wants.",
        "",
    ),
    help(
        "receiver_media",
        "The track the phone is playing, when it says.",
        "",
    ),
    help(
        "codec_preference",
        "Which codec to use. Auto picks the best one the headphones support.",
        "Auto lets the player and the headphones agree on the best codec they share. Choose a \
         codec yourself only if one sounds better to you or a device misbehaves with the \
         automatic choice. A change applies when nothing plays; the headphones reconnect once.",
    ),
    help(
        "sbc_abr",
        "Lowers the quality by itself when the connection weakens, so music doesn't cut out.",
        "",
    ),
    help(
        "aac_abr",
        "Lowers the quality by itself when the connection weakens, so music doesn't cut out.",
        "",
    ),
    help(
        "ldac_abr",
        "Lowers the quality by itself when the connection weakens, so music doesn't cut out.",
        "",
    ),
    help(
        "aac_quality",
        "High sounds better but needs a stronger connection and uses more battery.",
        "High encodes the music with more effort and at up to 320 kbit/s. That keeps the processor \
         busier, so the battery drains faster and the player gets warmer. Standard is the default.",
    ),
    help(
        "ldac_quality",
        "Higher sounds better but needs a stronger connection. Keep the player close.",
        "LDAC's highest quality needs the headphones close and little Wi-Fi around. If the music \
         cuts out, choose a lower quality or turn Auto Rate on.",
    ),
    // ------------------------------------------------------------------ Sound
    help(
        "equalizer",
        "Shape the sound with a preset, your own bands or a headphone profile.",
        "The equalizer makes some frequencies louder or quieter: more bass, clearer voices, \
         less harsh treble. A headphone profile corrects a known model of headphones. The \
         speaker, the headphone jack and each Bluetooth device keep an equalizer of their own, \
         and the player switches by itself.",
    ),
    help(
        "replay_gain",
        "Plays every song about equally loud, so quiet albums need no turning up.",
        "Many music files carry how loud they were mastered (ReplayGain). With this on, the \
         player evens those differences out, so a quiet old album and a loud new one play at \
         about the same volume. Files without that information play as they are.",
    ),
    help(
        "balance",
        "Moves the sound towards the left or the right ear.",
        "Balance makes one side quieter, for hearing that differs between the ears or \
         headphones that are louder on one side. The centre plays both sides equally.",
    ),
    help(
        "playback",
        "What happens between songs: no gap, or a crossfade.",
        "",
    ),
    help(
        "output_page",
        "Where music plays: headphone jack, speaker or Bluetooth, and the jack's settings.",
        "",
    ),
    help(
        "gapless",
        "No pause between songs that run into each other, as on live albums.",
        "Some albums are recorded as one stream: live concerts, DJ mixes, classical works. \
         Gapless Playback plays one song straight into the next without the short silence \
         between files.",
    ),
    help(
        "crossfade",
        "The end of a song fades into the start of the next one.",
        "Crossfade overlaps songs: the end of one fades out while the next fades in, as on the \
         radio. It suits playlists of single songs; on albums that run into each other, \
         Gapless Playback is the better choice.",
    ),
    help(
        "output_set:wired",
        "Music plays from the headphone jack, or the speaker while nothing is plugged in.",
        "",
    ),
    help("output_set:*", "Music plays on this Bluetooth device.", ""),
    help(
        "speaker",
        "Plays on the built-in speaker while no headphones are plugged in.",
        "With this on, music plays from the player's own speaker when nothing is in the \
         headphone jack. Off, the player stays silent until headphones are plugged in.",
    ),
    help(
        "hp_level",
        "How strongly the jack drives your headphones. Higher suits big headphones.",
        "Low suits earphones and in-ear monitors, Medium most headphones, High large or \
         hard-to-drive headphones. The volume adjusts with it, so the music stays as loud; a \
         higher level only gives more room at the top.",
    ),
    help(
        "dac_filter",
        "A small difference in the treble from the player's DAC chip.",
        "The DAC filter shapes the very top of the treble. The differences are small and many \
         people hear none. Fast is the usual choice; Slow sounds a little softer; NOS leaves \
         the filter out.",
    ),
    // ------------------------------------------------------------------ Display & Skin
    help(
        "brightness",
        "Select, then turn the wheel to set it. Select again to keep it.",
        "",
    ),
    help(
        "screen_timeout",
        "How long the screen stays on after your last button press.",
        "The screen turns off after this long without a button press; the music plays on. A \
         short time saves battery. Never keeps the screen on and drains the battery faster.",
    ),
    help(
        "theme",
        "How Reborn looks: its own dark or light look, or an installed skin.",
        "Reborn and Reborn Light are the player's own looks. Skins change everything you see, \
         from Home to Now Playing; the player comes with several, and more can be copied into \
         the Skins folder on Internal Storage.",
    ),
    help(
        "smooth_scrolling",
        "Lists glide from row to row, in skins too. Off: rows jump.",
        "With Smooth Scrolling, rows slide when a list scrolls, which is easier to follow. Off, \
         lists jump a row at a time, which some people find calmer and faster.",
    ),
    // ------------------------------------------------------------------ Battery
    help(
        "battery_saver",
        "Dims the screen, turns it off sooner and stops animations. Music isn't affected.",
        "Battery Saver caps the brightness at 30 %, turns the screen off after 15 seconds and \
         stops the animations. Your own brightness and screen settings come back when it ends. \
         At 15 % turns it on by itself when the battery runs low.",
    ),
    // ------------------------------------------------------------------ Buttons & Wheel
    help(
        "customize:buttons",
        "What each button does in menus, on Now Playing and with the screen off.",
        "Choose a ready-made layout or change single buttons. Changes stay a draft until you \
         save them, and a new layout must be confirmed with the new buttons, so you can always \
         get back.",
    ),
    help(
        "customize:buttons:hold",
        "How long you hold a button before its hold action starts.",
        "",
    ),
    help(
        "wheel_click",
        "A soft tick on each wheel step while no music plays.",
        "Wheel Click plays a quiet tick for each step of the wheel, as on a classic iPod. It \
         stays silent while music plays, so it never sounds over your songs.",
    ),
    help(
        "choose:haptics",
        "A short buzz on each button press.",
        "Haptics lets the player buzz briefly when you press a button, so you feel each press. \
         It costs a little battery.",
    ),
    help(
        "choose:wrap_around",
        "Whether a list goes on at the top after its last row.",
        "With wrap around, turning past the last row of a list goes back to the first. Menus \
         Only does it in Home, Music and Settings; the library's long lists stop at their ends.",
    ),
    help(
        "customize:fast_scrolling",
        "When a fast spin steps through long lists by letter, and for how long.",
        "",
    ),
    help(
        "letters_start",
        "How fast you spin before a long list steps by letter. Easier: a gentle spin.",
        "Spin the wheel quickly in Songs, Artists, Albums or Folders and the list steps a letter \
         at a time. Easier brings the letters with a gentler, shorter spin; Harder needs a \
         quicker, longer one, so a quick turn still moves row by row.",
    ),
    help(
        "letters_stay",
        "How long the letter stays after you stop. Turning back meanwhile goes by letter.",
        "While the letter shows, each step of the wheel goes to the next or the previous letter, \
         so you can turn back when you went past the one you wanted. Longer gives you more time \
         to turn back; shorter returns to rows sooner.",
    ),
    help(
        "letters_album_views",
        "Whether Albums and Cover Flow step by letter on a fast spin.",
        "Off, Albums and Cover Flow never jump by letter: a fast spin moves two albums at a time, \
         so you can browse by the covers. The other long lists keep their letters.",
    ),
    // ------------------------------------------------------------------ Library
    help(
        "home_menu",
        "Which places Home shows, and in which order.",
        "",
    ),
    help(
        "customize:browsing",
        "How albums, artists and audiobooks are listed and sorted.",
        "",
    ),
    help(
        "album_view",
        "Albums and audiobooks as covers sliding past, or as a list.",
        "Cover Flow shows albums as covers you turn through with the wheel. Off, Albums is a \
         list with small covers, which is quicker in a large library.",
    ),
    help(
        "album_order",
        "Albums A to Z by title, or each artist's albums together.",
        "",
    ),
    help(
        "choose:artist_albums",
        "How an artist's albums are ordered, on their page and in Albums by artist.",
        "",
    ),
    help(
        "artists_list",
        "Everyone who sings on a song, or only each album's artist.",
        "All Artists lists everyone named on a song, guests included. Album Artists lists only \
         the artist each album belongs to, which keeps a large library shorter.",
    ),
    help(
        "audiobook_series",
        "A series as one row that opens its books, in series order.",
        "",
    ),
    help(
        "fm_radio",
        "Whether Radio offers FM. Turn it off on a player that receives no FM.",
        "",
    ),
    help(
        "scan_library",
        "Reads all your music again. Usually not needed: new files are found by themselves.",
        "The player looks for new and changed music by itself after a computer or Wi-Fi Share \
         has copied files. Scan for Music reads every folder again, for when something is \
         missing; in a large library it takes a few minutes.",
    ),
    help(
        "storage",
        "How full Internal Storage and the SD card are, and the SD card's tools.",
        "",
    ),
    help(
        "wifi_share",
        "Copy music from a phone or computer over Wi-Fi, without a cable.",
        "",
    ),
    help(
        "lastfm",
        "Send what you listen to to your Last.fm profile.",
        "",
    ),
    // ------------------------------------------------------------------ System
    help(
        "software_update",
        "Look for a new version of Y2Linux and install it over Wi-Fi.",
        "",
    ),
    help(
        "device_name",
        "The name cars, phones and headphones show for this player.",
        "",
    ),
    help(
        "date_time",
        "The time zone and the clock. With Wi-Fi the time sets itself.",
        "",
    ),
    help("time_zone", "Where you are, for the clock.", ""),
    help(
        "error_reports",
        "Send the player's logs to the developer when something goes wrong.",
        "",
    ),
    help(
        "maintenance",
        "Reset settings, forget networks or pairings, rebuild the library or clear the cache.",
        "",
    ),
    help(
        "about",
        "The version, the player's details and the licenses.",
        "",
    ),
    help(
        "confirm:reset_settings",
        "Every Reborn setting goes back to how it came. Music and playlists stay.",
        "",
    ),
    help(
        "confirm:forget_wifi",
        "Removes the saved networks and their passwords.",
        "",
    ),
    help(
        "confirm:forget_bluetooth",
        "Removes every pairing. Pair your headphones again afterwards.",
        "",
    ),
    help(
        "confirm:rebuild_library",
        "Forgets the library and reads every music file again. Takes a while.",
        "",
    ),
    help(
        "confirm:clear_cache",
        "Removes saved copies of covers. They come back as you browse.",
        "",
    ),
    help(
        "version",
        "The version of Reborn, the player's software.",
        "",
    ),
    help(
        "value:Licenses*",
        "The licenses of Reborn and the system's parts.",
        "",
    ),
];

/// The screens whose rows are settings: their focused row's hint goes under the page.
pub(crate) fn explained(m: &AppModel) -> bool {
    match m.screen {
        Screen::Settings
        | Screen::SettingsAudio
        | Screen::SettingsPlayback
        | Screen::Output
        | Screen::SettingsDisplay
        | Screen::Battery
        | Screen::Customize
        | Screen::SettingsLibrary
        | Screen::Maintenance
        | Screen::About => true,
        Screen::Bluetooth => !m.navigation.filter.is_empty(),
        Screen::Update => m.navigation.filter.is_empty(),
        _ => false,
    }
}

fn find(key: &str) -> Option<&'static Help> {
    HELP.iter().find(|h| match h.key.strip_suffix('*') {
        Some(prefix) => key.starts_with(prefix),
        None => h.key == key,
    })
}

/// The line under a settings page for the row `key`.
pub(crate) fn hint(key: &str) -> Option<&'static str> {
    find(key).map(|h| h.hint)
}

/// What holding Select on the row `key` explains: the longer text, or the hint when that says it
/// all, and the setting's default (`None` for rows that are no setting of their own).
/// The Install ID row's key on Error Reports (selecting it asks for a new ID).
const INSTALL_ID_ROW: &str = "confirm:report_new_id";
/// The "more about" marker of the large Install ID page.
const INSTALL_ID: &str = "install_id";

pub(crate) fn more(key: &str) -> Option<String> {
    let help = find(key)?;
    let default = default_label(key);
    // Nothing to add to the line under the page (a place, a link): no page of its own.
    if help.more.is_empty() && default.is_none() {
        return None;
    }
    let text = if help.more.is_empty() {
        help.hint
    } else {
        help.more
    };
    Some(match default {
        Some(default) => format!("{text} Out of the box: {default}."),
        None => text.to_owned(),
    })
}

/// How the setting behind `key` came, in words.
fn default_label(key: &str) -> Option<String> {
    let d = &Settings::default();
    let on_off = |on: bool| if on { "On" } else { "Off" }.to_owned();
    Some(match key {
        "replay_gain" => on_off(d.replay_gain != reborn_core::ReplayGainMode::Off),
        "gapless" => on_off(d.gapless_enabled),
        "crossfade" => crate::crossfade_label(d.crossfade_ms).to_owned(),
        "balance" => crate::pages::balance_label(d.balance),
        "speaker" => on_off(d.speaker),
        "hp_level" => d.hp_level.label().to_owned(),
        "dac_filter" => d.dac_filter.label().to_owned(),
        "screen_timeout" => crate::timeout_label(d.screen_timeout_seconds).to_owned(),
        "theme" => "Reborn".to_owned(),
        "smooth_scrolling" => on_off(d.smooth_scrolling),
        "letters_start" => d.fast_scroll.start_label(),
        "letters_stay" => d.fast_scroll.stay_label(),
        "letters_album_views" => on_off(d.fast_scroll.album_views),
        "battery_saver" => d.battery_saver.label().to_owned(),
        "wheel_click" => on_off(d.wheel_click == reborn_core::WheelClick::On),
        "album_view" => on_off(d.album_view == reborn_core::AlbumView::CoverFlow),
        "audiobook_series" => on_off(d.audiobook_series),
        "fm_radio" => on_off(d.fm_radio),
        "album_order"
        | "artists_list"
        | "choose:haptics"
        | "choose:wrap_around"
        | "choose:artist_albums" => crate::customize::default_name(key)?.to_owned(),
        _ => return None,
    })
}

/// The effect that puts the setting behind `key` back to how it came, while it is not.
pub(crate) fn restore(m: &AppModel, key: &str) -> Option<Effect> {
    let (s, d) = (&m.settings, &Settings::default());
    let differs = |same: bool| (!same).then_some(());
    Some(match key {
        "replay_gain" => {
            differs(s.replay_gain == d.replay_gain)?;
            Effect::SetReplayGain(d.replay_gain)
        }
        "gapless" => {
            differs(s.gapless_enabled == d.gapless_enabled)?;
            Effect::SetGapless(d.gapless_enabled)
        }
        "crossfade" => {
            differs(s.crossfade_ms == d.crossfade_ms)?;
            Effect::SetCrossfade(d.crossfade_ms)
        }
        "balance" => {
            differs(s.balance == d.balance)?;
            Effect::SetBalance(d.balance)
        }
        "speaker" => {
            differs(s.speaker == d.speaker)?;
            Effect::SetSpeaker(d.speaker)
        }
        "hp_level" => {
            differs(s.hp_level == d.hp_level)?;
            Effect::SetHpLevel(d.hp_level)
        }
        "dac_filter" => {
            differs(s.dac_filter == d.dac_filter)?;
            Effect::SetDacFilter(d.dac_filter)
        }
        "screen_timeout" => {
            differs(s.screen_timeout_seconds == d.screen_timeout_seconds)?;
            Effect::SetScreenTimeout(d.screen_timeout_seconds)
        }
        "theme" => {
            differs(s.theme == d.theme)?;
            Effect::SetTheme(d.theme.clone())
        }
        "smooth_scrolling" => {
            differs(s.smooth_scrolling == d.smooth_scrolling)?;
            Effect::SetSmoothScrolling(d.smooth_scrolling)
        }
        "battery_saver" => {
            differs(s.battery_saver == d.battery_saver)?;
            Effect::SetBatterySaver(d.battery_saver)
        }
        "letters_start" => {
            differs(s.fast_scroll.level() == d.fast_scroll.level())?;
            Effect::SetFastScroll(s.fast_scroll.with_level(d.fast_scroll.level()))
        }
        "letters_stay" => {
            differs(s.fast_scroll.letters_stay_ms == d.fast_scroll.letters_stay_ms)?;
            Effect::SetFastScroll(reborn_core::FastScroll {
                letters_stay_ms: d.fast_scroll.letters_stay_ms,
                ..s.fast_scroll
            })
        }
        "letters_album_views" => {
            differs(s.fast_scroll.album_views == d.fast_scroll.album_views)?;
            Effect::SetFastScroll(reborn_core::FastScroll {
                album_views: d.fast_scroll.album_views,
                ..s.fast_scroll
            })
        }
        "wheel_click" => {
            differs(s.wheel_click == d.wheel_click)?;
            Effect::SetWheelClick(d.wheel_click)
        }
        "choose:haptics" => {
            differs(s.haptics == d.haptics)?;
            Effect::SetHaptics(d.haptics)
        }
        "choose:wrap_around" => {
            differs(s.wrap_around == d.wrap_around)?;
            Effect::SetWrapAround(d.wrap_around)
        }
        "choose:artist_albums" => {
            differs(s.artist_albums == d.artist_albums)?;
            Effect::SetArtistAlbums(d.artist_albums)
        }
        "album_view" => {
            differs(s.album_view == d.album_view)?;
            Effect::SetAlbumView(d.album_view)
        }
        "album_order" => {
            differs(s.album_order == d.album_order)?;
            Effect::SetAlbumOrder(d.album_order)
        }
        "artists_list" => {
            differs(s.artists_list == d.artists_list)?;
            Effect::SetArtistsList(d.artists_list)
        }
        "audiobook_series" => {
            differs(s.audiobook_series == d.audiobook_series)?;
            Effect::SetAudiobookSeries(d.audiobook_series)
        }
        "fm_radio" => {
            differs(s.fm_radio == d.fm_radio)?;
            Effect::Radio(reborn_core::RadioRequest::FmShow(d.fm_radio))
        }
        _ => return None,
    })
}

impl Ui {
    /// Hold Select on a settings row: a page of what it does, with Restore Default while the
    /// setting differs from how it came. `false`: the row has no such page.
    pub(crate) fn open_more(&mut self, m: &mut AppModel, label: &str, key: &str) -> bool {
        if !explained(m) {
            return false;
        }
        let Some(text) = more(key) else {
            return false;
        };
        self.more_about = Some(key.to_owned());
        Self::go(m, Screen::ValueDetail, format!("{label}\u{1f}{text}"));
        true
    }

    /// Holding Select on Error Reports' Install ID shows the ID large, to read it out or copy it
    /// into an issue without straining (Y2Linux #153).
    pub(crate) fn open_install_id(&mut self, m: &mut AppModel, key: &str, id: &str) -> bool {
        if key != INSTALL_ID_ROW || id.is_empty() {
            return false;
        }
        self.more_about = Some(INSTALL_ID.to_owned());
        Self::go(m, Screen::ValueDetail, format!("Install ID\u{1f}{id}"));
        true
    }

    /// Whether the open detail page is the large Install ID.
    pub(crate) fn showing_install_id(&self, m: &AppModel) -> bool {
        m.screen == Screen::ValueDetail && self.more_about.as_deref() == Some(INSTALL_ID)
    }

    /// The setting the open "more about" page explains, when it can still be restored.
    pub(crate) fn restorable(&self, m: &AppModel) -> Option<Effect> {
        if m.screen != Screen::ValueDetail {
            return None;
        }
        restore(m, self.more_about.as_deref()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{self, Face};
    use reborn_core::{Action, CodecPreference};

    /// Every settings page with every row in focus, on a player with headphones, a name and
    /// codec choices: each row's line exists and fits.
    #[test]
    fn every_settings_row_is_explained() {
        let mut ui = Ui::default();
        ui.bluetooth.name = Some("Y2Linux".into());
        ui.bluetooth.codec_choices = vec![CodecPreference::Sbc, CodecPreference::Aac];
        let mut m = AppModel::default();
        m.platform.brightness_available = true;
        let pages: &[(Screen, &str)] = &[
            (Screen::Settings, ""),
            (Screen::SettingsAudio, ""),
            (Screen::SettingsPlayback, ""),
            (Screen::Output, ""),
            (Screen::SettingsDisplay, ""),
            (Screen::Battery, ""),
            (Screen::Customize, ""),
            (Screen::Customize, crate::customize::BROWSING),
            (Screen::Customize, crate::fast_scrolling::FAST_SCROLLING),
            (Screen::Customize, crate::buttons_page::BUTTONS),
            (Screen::SettingsLibrary, ""),
            (Screen::Update, ""),
            (Screen::Maintenance, ""),
            (Screen::About, ""),
            (Screen::Bluetooth, crate::pages::BT_CODECS),
            (Screen::Bluetooth, crate::pages::BT_RECEIVER),
        ];
        for &(screen, filter) in pages {
            m.screen = screen;
            m.navigation.filter = filter.into();
            m.navigation.focus = 0;
            let rows = crate::pages::page(&ui, &m, &[]).rows;
            assert!(!rows.is_empty(), "{screen:?} {filter}");
            assert!(
                rows.len() <= if screen == Screen::Settings { 8 } else { 6 },
                "{screen:?} {filter}: a page holds at most six rows"
            );
            for (focus, row) in rows.iter().enumerate() {
                m.navigation.focus = focus;
                let line = crate::pages::page(&ui, &m, &[])
                    .status
                    .unwrap_or_else(|| panic!("{screen:?} {filter}: {} has no line", row.label));
                if screen == Screen::Settings {
                    assert!(text::width(Face::R11, &line) <= 440., "one line: {line}");
                } else {
                    assert!(
                        text::wrap(Face::R11, &line, 420., 3).len() <= 2,
                        "two lines: {line}"
                    );
                }
            }
        }
    }

    /// The longer texts fit their page above its buttons.
    #[test]
    fn every_longer_text_fits_its_page() {
        for help in HELP {
            let Some(text) = more(help.key.trim_end_matches('*')) else {
                continue;
            };
            assert!(
                text::wrap(Face::R15, &text, 432., 9).len() <= 8,
                "{}: {text}",
                help.key
            );
            assert!(text.ends_with('.'), "{}", help.key);
        }
    }

    /// Hold Select on a setting: what it does and how it came; Restore Default while it differs.
    #[test]
    fn holding_select_explains_a_setting_and_restores_its_default() {
        let mut ui = Ui::default();
        let mut m = AppModel {
            screen: Screen::SettingsDisplay,
            ..Default::default()
        };
        m.settings.smooth_scrolling = false;
        let rows = ui.rows(&m, &[]);
        m.navigation.focus = rows
            .iter()
            .position(|r| r.key == "smooth_scrolling")
            .unwrap();
        ui.action(&mut m, &[], Action::ContextMenu);
        assert_eq!(m.screen, Screen::ValueDetail);
        let (title, body) = m.navigation.filter.split_once('\u{1f}').unwrap();
        assert_eq!(title, "Smooth Scrolling");
        assert_eq!(crate::screens::screen_title(&m), "Display & Skin");
        assert!(body.ends_with("Out of the box: On."), "{body}");
        let keys: Vec<String> = ui.rows(&m, &[]).into_iter().map(|r| r.key).collect();
        assert_eq!(keys, ["more_restore", "back"]);
        m.navigation.focus = 0;
        assert_eq!(
            ui.action(&mut m, &[], Action::Select),
            Effect::SetSmoothScrolling(true)
        );
        assert_eq!(m.screen, Screen::SettingsDisplay, "back on its page");
        assert_eq!(
            rows[m.navigation.focus].key, "smooth_scrolling",
            "on its row"
        );
        // As it came: only Back.
        m.settings.smooth_scrolling = true;
        ui.action(&mut m, &[], Action::ContextMenu);
        let keys: Vec<String> = ui.rows(&m, &[]).into_iter().map(|r| r.key).collect();
        assert_eq!(keys, ["back"]);
        // A place on the root has no page of its own words: hold does what it did.
        let mut m = AppModel {
            screen: Screen::Settings,
            ..Default::default()
        };
        ui.action(&mut m, &[], Action::ContextMenu);
        assert_eq!(m.screen, Screen::Settings);
    }
}
