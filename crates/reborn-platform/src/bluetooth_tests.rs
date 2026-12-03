//! The player's view of the radio daemon: playable only when ready, one status from each state, and
//! requests that name devices by address.
use super::*;

fn connected() -> Status {
    Status {
        bluealsa: true,
        devices: vec![Device {
            path: "/org/bluez/hci0/dev_12_34_56_78_90_AB".into(),
            address: "12:34:56:78:90:AB".into(),
            connected: true,
            audio: true,
            ..Default::default()
        }],
        pcms: vec![BluetoothPcm {
            device: "/org/bluez/hci0/dev_12_34_56_78_90_AB".into(),
            transport: "A2DP-source".into(),
            mode: "sink".into(),
            format: Some(0x8210),
            rate: Some(44100),
            channels: Some(2),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn selects_negotiated_rate_for_exact_peer_and_direction() {
    let mut s = connected();
    assert_eq!(s.playback_rate("12:34:56:78:90:ab").unwrap(), 44100);
    s.pcms[0].rate = Some(48000);
    assert_eq!(s.playback_rate("12:34:56:78:90:AB").unwrap(), 48000);
    s.pcms[0].device = "/org/bluez/hci0/dev_other".into();
    assert!(s.playback_rate("12:34:56:78:90:AB").is_err());
    s = connected();
    s.pcms[0].mode = "source".into();
    assert!(s.playback_rate("12:34:56:78:90:AB").is_err());
    s = connected();
    s.pcms[0].transport = "HFP-AG".into();
    assert!(s.playback_rate("12:34:56:78:90:AB").is_err());
}

#[test]
fn unavailable_settling_and_unsupported_pcm_never_play() {
    for (rate, channels) in [(Some(96000), Some(2)), (Some(44100), Some(1))] {
        let mut s = connected();
        s.pcms[0].rate = rate;
        s.pcms[0].channels = channels;
        assert!(s.playback_rate("12:34:56:78:90:AB").is_err());
    }
    let mut s = connected();
    s.pcms.clear();
    assert!(s.playback_rate("12:34:56:78:90:AB").is_err());
    s = connected();
    s.devices[0].connected = false;
    assert!(s.playback_rate("12:34:56:78:90:AB").is_err());
    s = connected();
    s.devices[0].settling = true;
    assert_eq!(
        s.playback_pcm("12:34:56:78:90:AB").err().as_deref(),
        Some("Bluetooth headphones are still connecting")
    );
}

#[test]
fn bluealsa_pcm_format_is_typed_and_unknown_is_not_sbc() {
    let mut s = connected();
    assert_eq!(
        s.pcms[0].negotiated_format().unwrap(),
        reborn_core::PcmFormat::S16LE
    );
    s.pcms[0].format = Some(0x8418);
    assert_eq!(
        s.pcms[0].negotiated_format().unwrap(),
        reborn_core::PcmFormat::S24LE
    );
    s.pcms[0].format = None;
    assert!(s.pcms[0].negotiated_format().is_err());
}

fn observer() -> Observer {
    let dir = std::env::temp_dir().join(format!(
        "reborn-bt-client-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    Observer::new(&dir).unwrap()
}

fn daemon_state() -> radiod::Bluetooth {
    radiod::Bluetooth {
        service: radiod::Service::Ready,
        available: true,
        powered: true,
        bluealsa: true,
        devices: vec![radiod::Device {
            path: "/org/bluez/hci0/dev_12_34_56_78_90_AB".into(),
            address: "12:34:56:78:90:AB".into(),
            name: "Buds".into(),
            paired: true,
            bonded: true,
            trusted: true,
            connected: true,
            audio: true,
            sender: false,
            link: Link::Settling,
            auto_connect: true,
            volume: Some(64),
            transport: Some("/org/bluez/hci0/dev_12_34_56_78_90_AB/fd0".into()),
            ended: None,
        }],
        pcms: vec![radiod::Pcm {
            object: "/org/bluealsa/hci0/dev_12_34_56_78_90_AB/a2dpsrc/sink".into(),
            device: "/org/bluez/hci0/dev_12_34_56_78_90_AB".into(),
            transport: "A2DP-source".into(),
            mode: "sink".into(),
            codec: Some("AAC".into()),
            format: Some(0x8210),
            rate: Some(44_100),
            channels: Some(2),
            running: Some(false),
            generation: 7,
        }],
        failure: Some(radiod::Failure {
            reason: "connect_failed".into(),
            message: "Couldn't connect to Buds. Make sure they're on and nearby.".into(),
            address: None,
            sequence: 3,
        }),
        ..Default::default()
    }
}

#[test]
fn the_daemons_state_becomes_one_status_and_settling_headphones_wait() {
    let mut state = daemon_state();
    let status = status_from(&state);
    assert!(status.devices[0].settling);
    assert_eq!(
        status.waiting.as_deref(),
        Some(state.devices[0].path.as_str())
    );
    assert!(status.playback_pcm("12:34:56:78:90:AB").is_err());
    assert_eq!(status.pcms[0].transport_generation, 7);
    assert_eq!(status.devices[0].volume, Some(64));
    assert_eq!(
        status.error.as_deref(),
        Some("Couldn't connect to Buds. Make sure they're on and nearby.")
    );
    state.devices[0].link = Link::Ready;
    let ready = status_from(&state);
    assert!(!ready.devices[0].settling && ready.waiting.is_none());
    assert_eq!(ready.playback_rate("12:34:56:78:90:AB").unwrap(), 44_100);
    assert_eq!(ready.service, "ready");
    assert_eq!(ready.name, None, "a daemon without renaming");
    state.name = Some("Kitchen Y2".into());
    assert_eq!(status_from(&state).name.as_deref(), Some("Kitchen Y2"));
}

#[test]
fn commands_name_devices_by_address_and_codecs_by_label() {
    let (_tx, commands) = sync_channel(1);
    let (states, _rx) = sync_channel(1);
    let (_a, wake_receiver) = UnixStream::pair().unwrap();
    let mut client = Client {
        log: observer(),
        socket: "/nonexistent".into(),
        commands,
        wake_receiver,
        states,
        ui_wake: None,
        last: Status::default(),
        waiting: Vec::new(),
        unsent: None,
    };
    client.last = status_from(&daemon_state());
    let path = "/org/bluez/hci0/dev_12_34_56_78_90_AB".to_string();
    assert_eq!(
        client.request(Command::Connect(path.clone())),
        Some(Request::Connect {
            address: "12:34:56:78:90:AB".into()
        })
    );
    assert_eq!(
        client.request(Command::Volume {
            device: path,
            volume: 90
        }),
        Some(Request::Volume {
            address: "12:34:56:78:90:AB".into(),
            volume: 90
        })
    );
    assert_eq!(client.request(Command::Connect("/unknown".into())), None);
    assert_eq!(
        client.request(Command::Codec {
            address: String::new(),
            preference: CodecPreference::AptxHd
        }),
        Some(Request::CodecPreference {
            preference: "aptX-HD".into()
        })
    );
    assert_eq!(
        client.request(Command::Power(false)),
        Some(Request::BluetoothPower {
            on: false,
            persist: true
        })
    );
    assert_eq!(
        client.request(Command::Name("Kitchen Y2".into())),
        Some(Request::DeviceName {
            name: "Kitchen Y2".into()
        })
    );
}

#[test]
fn a_receiver_state_with_its_media_player_becomes_one_status() {
    let mut state = daemon_state();
    state.mode = radiod::Mode::Receiver;
    state.devices[0].audio = false;
    state.devices[0].sender = true;
    state.devices[0].name = "Pixel 8".into();
    state.devices[0].link = Link::Ready;
    state.codec = None;
    state.receiver = Some(radiod::Receiver {
        discoverable: true,
        pairable: true,
        connected: Some("12:34:56:78:90:AB".into()),
        codec: Some("SBC".into()),
        pcm: Some("/org/bluealsa/hci0/dev_12_34_56_78_90_AB/a2dpsnk/source".into()),
        streaming: true,
        generation: 7,
        media: Some(radiod::Media {
            name: Some("Spotify".into()),
            status: "playing".into(),
            position_ms: Some(21_674),
            title: Some("house".into()),
            artist: Some("Fisher".into()),
            album: Some("1999".into()),
            duration_ms: Some(246_398),
            track_number: Some(3),
            number_of_tracks: Some(12),
            obex_port: Some(4097),
            img_handle: Some("0000032".into()),
            artwork: Some(radiod::Artwork {
                handle: "0000032".into(),
                path: "/run/y2/coverart/0000032.jpg".into(),
                bytes: 48_701,
            }),
        }),
    });
    let status = status_from(&state);
    assert_eq!(status.mode, BluetoothMode::Receiver);
    let receiver = status.receiver.clone().expect("receiver state");
    assert_eq!(receiver.connected.as_deref(), Some("12:34:56:78:90:AB"));
    assert!(receiver.streaming);
    assert_eq!(receiver.generation, 7);
    let media = receiver.media.expect("the phone's media");
    assert_eq!(media.name.as_deref(), Some("Spotify"));
    assert_eq!(media.status, "playing");
    assert!(media.playing());
    assert_eq!(media.position_ms, Some(21_674));
    assert_eq!(media.title.as_deref(), Some("house"));
    assert_eq!(media.artist.as_deref(), Some("Fisher"));
    assert_eq!(media.album.as_deref(), Some("1999"));
    assert_eq!(media.duration_ms, Some(246_398));
    assert_eq!(media.track_number, Some(3));
    assert_eq!(media.number_of_tracks, Some(12));
    // The cover art the daemon pulled over Bluetooth: the observations and the cached file.
    assert_eq!(media.obex_port, Some(4097));
    assert_eq!(media.img_handle.as_deref(), Some("0000032"));
    let artwork = media.artwork.expect("the pulled artwork");
    assert_eq!(artwork.handle, "0000032");
    assert_eq!(artwork.path, "/run/y2/coverart/0000032.jpg");
    assert_eq!(artwork.bytes, 48_701);
    // An older daemon publishes none of the cover-art fields: the rest still arrives.
    state.receiver.as_mut().expect("state").media = state
        .receiver
        .as_ref()
        .and_then(|r| r.media.clone())
        .map(|m| radiod::Media {
            name: m.name,
            status: m.status,
            position_ms: m.position_ms,
            title: m.title,
            artist: m.artist,
            album: m.album,
            duration_ms: m.duration_ms,
            track_number: m.track_number,
            number_of_tracks: m.number_of_tracks,
            obex_port: None,
            img_handle: None,
            artwork: None,
        });
    let bare_media = status_from(&state)
        .receiver
        .and_then(|r| r.media)
        .expect("the media is still there");
    assert_eq!(bare_media.obex_port, None);
    assert_eq!(bare_media.img_handle, None);
    assert_eq!(bare_media.artwork, None);
    // The radio plays no source stream in Receiver Mode, whatever PCMs are listed.
    assert_eq!(
        status.playback_pcm("12:34:56:78:90:AB").err().as_deref(),
        Some("Receiver Mode is on")
    );
    // Diagnostics carry the role, the phone and AVRCP.
    let facts = status.diagnostic_facts();
    let fact = |label: &str| facts.iter().find(|f| f.label == label).cloned();
    assert_eq!(
        fact("Mode").map(|f| f.value),
        Some("Receiver".into()),
        "{facts:?}"
    );
    assert_eq!(
        fact("Phone").map(|f| f.value),
        Some("Pixel 8 · SBC · streaming".into())
    );
    assert_eq!(
        fact("AVRCP").map(|f| f.value),
        Some("playing · house".into())
    );
    // A phone without a media player is a fact, not an error.
    state.receiver.as_mut().expect("state").media = None;
    let bare = status_from(&state);
    assert!(bare.receiver.as_ref().expect("state").media.is_none());
    let facts = bare.diagnostic_facts();
    assert_eq!(
        facts
            .iter()
            .find(|f| f.label == "AVRCP")
            .map(|f| f.value.clone()),
        Some("no media player".into())
    );
}

#[test]
fn receiver_commands_map_to_their_requests() {
    let (_tx, commands) = sync_channel(1);
    let (states, _rx) = sync_channel(1);
    let (_a, wake_receiver) = UnixStream::pair().unwrap();
    let client = Client {
        log: observer(),
        socket: "/nonexistent".into(),
        commands,
        wake_receiver,
        states,
        ui_wake: None,
        last: Status::default(),
        waiting: Vec::new(),
        unsent: None,
    };
    assert_eq!(
        client.request(Command::Mode(BluetoothMode::Receiver)),
        Some(Request::Mode {
            mode: radiod::Mode::Receiver,
            persist: true
        })
    );
    assert_eq!(
        client.request(Command::Mode(BluetoothMode::Source)),
        Some(Request::Mode {
            mode: radiod::Mode::Source,
            persist: true
        })
    );
    assert_eq!(
        client.request(Command::ReceiverPairing(false)),
        Some(Request::ReceiverPairing { on: false })
    );
    for (action, request) in [
        (
            reborn_core::MediaAction::Toggle,
            radiod::MediaAction::Toggle,
        ),
        (reborn_core::MediaAction::Next, radiod::MediaAction::Next),
        (
            reborn_core::MediaAction::Previous,
            radiod::MediaAction::Previous,
        ),
        (reborn_core::MediaAction::Play, radiod::MediaAction::Play),
        (reborn_core::MediaAction::Pause, radiod::MediaAction::Pause),
    ] {
        assert_eq!(
            client.request(Command::Media(action)),
            Some(Request::MediaControl { action: request })
        );
    }
}

#[test]
fn a_daemon_that_is_away_keeps_the_owners_requests_for_later() {
    let (tx, commands) = sync_channel(4);
    let (states, _rx) = sync_channel(1);
    let (_a, wake_receiver) = UnixStream::pair().unwrap();
    let mut client = Client {
        log: observer(),
        socket: "/nonexistent/radiod.sock".into(),
        commands,
        wake_receiver,
        states,
        ui_wake: None,
        last: Status::default(),
        waiting: Vec::new(),
        unsent: None,
    };
    tx.send(Command::Power(true)).unwrap();
    assert!(!client.idle(Duration::from_millis(50)));
    assert_eq!(
        client.waiting,
        [Request::BluetoothPower {
            on: true,
            persist: true
        }]
    );
    tx.send(Command::Stop).unwrap();
    assert!(client.idle(Duration::from_millis(50)));
}

#[test]
fn codec_rows_only_offer_policy_enabled_codecs_the_peer_supports() {
    use crate::codecs::{Capability, Inventory, Session};
    let mut inventory = Inventory {
        schema: 1,
        ..Default::default()
    };
    for (name, approved) in [("SBC", true), ("AAC", false), ("LDAC", false)] {
        inventory.codecs.insert(
            name.into(),
            Capability {
                compiled_locally: true,
                distribution_approved: approved,
                platform_qualified: approved,
                owner_private_experiment: !approved,
            },
        );
    }
    let sbc = vec!["SBC".to_string()];
    let all = vec!["SBC".into(), "AAC".into(), "LDAC".into()];
    let mut status = Status {
        codec_policy: Some(Session::new(
            1,
            CodecPreference::Sbc,
            &inventory,
            &sbc,
            &sbc,
        )),
        ..Default::default()
    };
    assert!(status.codec_choices().is_empty(), "SBC only: no dead row");
    status.codec_policy = Some(Session::new(
        1,
        CodecPreference::Sbc,
        &inventory,
        &sbc,
        &all,
    ));
    assert!(status.codec_choices().is_empty());
    status.codec_policy = Some(Session::new_experimental(
        1,
        CodecPreference::Sbc,
        &inventory,
        &all,
        &["SBC".into(), "AAC".into()],
        true,
    ));
    assert_eq!(
        status.codec_choices(),
        vec![
            CodecPreference::Auto,
            CodecPreference::Sbc,
            CodecPreference::Aac
        ]
    );
}
