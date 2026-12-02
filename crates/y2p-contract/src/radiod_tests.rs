// SPDX-License-Identifier: MIT
use super::*;
use serde_json::json;

#[test]
fn a_rename_is_one_line_with_its_name() {
    let request = Request::DeviceName {
        name: "Kitchen Y2".into(),
    };
    let line = serde_json::to_value(&request).unwrap_or_default();
    assert_eq!(line, json!({"op": "device_name", "name": "Kitchen Y2"}));
    let back: Result<Request, _> = serde_json::from_value(line);
    assert_eq!(back.ok(), Some(request));
}

#[test]
fn a_state_without_the_name_still_reads() {
    // What a daemon from before the rename sends (and what one sends without an adapter).
    let mut written = serde_json::to_value(Bluetooth::default()).unwrap_or_default();
    assert!(written.get("name").is_none(), "no name, no key");
    written["name"] = json!("Kitchen Y2");
    let named: Result<Bluetooth, _> = serde_json::from_value(written);
    assert_eq!(
        named.ok().and_then(|b| b.name).as_deref(),
        Some("Kitchen Y2")
    );
}

#[test]
fn a_mode_switch_is_one_line_with_its_role() {
    let request = Request::Mode {
        mode: Mode::Receiver,
        persist: true,
    };
    let line = serde_json::to_value(&request).unwrap_or_default();
    assert_eq!(
        line,
        json!({"op": "mode", "mode": "receiver", "persist": true})
    );
    let back: Result<Request, _> = serde_json::from_value(line);
    assert_eq!(back.ok(), Some(request));
}

#[test]
fn receiver_pairing_and_media_commands_are_one_line() {
    let shown = Request::ReceiverPairing { on: true };
    let line = serde_json::to_value(&shown).unwrap_or_default();
    assert_eq!(line, json!({"op": "receiver_pairing", "on": true}));
    let next = Request::MediaControl {
        action: MediaAction::Next,
    };
    let line = serde_json::to_value(&next).unwrap_or_default();
    assert_eq!(line, json!({"op": "media_control", "action": "next"}));
    let both = format!(
        "{}\n{}\n",
        json!({"op": "receiver_pairing", "on": false}),
        json!({"op": "media_control", "action": "toggle"})
    );
    let back: Result<Vec<Request>, _> = serde_json::Deserializer::from_str(&both)
        .into_iter()
        .collect();
    assert_eq!(
        back.ok(),
        Some(vec![
            Request::ReceiverPairing { on: false },
            Request::MediaControl {
                action: MediaAction::Toggle
            }
        ])
    );
}

#[test]
fn a_state_without_a_mode_reads_as_source() {
    // What a daemon from before Receiver Mode sends.
    let mut written = serde_json::to_value(Bluetooth::default()).unwrap_or_default();
    assert!(written.get("receiver").is_none(), "source has no receiver");
    written
        .as_object_mut()
        .expect("state")
        .retain(|key, _| key != "mode");
    let read: Result<Bluetooth, _> = serde_json::from_value(written);
    let read = read.ok();
    assert_eq!(read.clone().map(|b| b.mode), Some(Mode::Source));
    assert!(read.and_then(|b| b.receiver).is_none());
}

#[test]
fn a_device_without_the_sender_flag_reads() {
    let mut written = serde_json::to_value(Device::default()).unwrap_or_default();
    written
        .as_object_mut()
        .expect("device")
        .retain(|key, _| key != "sender");
    let read: Result<Device, _> = serde_json::from_value(written);
    assert!(!read.expect("device").sender);
}

#[test]
fn a_receiver_state_round_trips() {
    let state = Bluetooth {
        mode: Mode::Receiver,
        receiver: Some(Receiver {
            discoverable: true,
            pairable: true,
            connected: Some("12:34:56:78:90:AB".into()),
            codec: Some("SBC".into()),
            pcm: Some("/org/bluealsa/hci0/dev_12_34_56_78_90_AB/a2dpsnk/source".into()),
            streaming: true,
            generation: 7,
            media: Some(Media {
                name: Some("Spotify".into()),
                status: "playing".into(),
                position_ms: Some(21_674),
                title: Some("house".into()),
                duration_ms: Some(246_398),
                track_number: Some(1),
                number_of_tracks: Some(1),
                obex_port: Some(4097),
                img_handle: Some("0000032".into()),
                artwork: Some(Artwork {
                    handle: "0000032".into(),
                    path: "/run/y2/coverart/0000032.jpg".into(),
                    bytes: 48_701,
                }),
                ..Media::default()
            }),
        }),
        ..Bluetooth::default()
    };
    let line = serde_json::to_string(&state).expect("state");
    let back: Result<Bluetooth, _> = serde_json::from_str(&line);
    assert_eq!(back.ok(), Some(state));
}

#[test]
fn an_old_daemons_media_has_no_cover_art_and_hides_none_of_the_rest() {
    // A pre-phase-5 daemon publishes none of the cover-art fields: they all default away
    // while the rest of the media state still arrives.
    let old = r#"{"name":"Spotify","status":"playing","position_ms":100,"title":"house"}"#;
    let media: Media = serde_json::from_str(old).expect("old media");
    assert_eq!(media.title.as_deref(), Some("house"));
    assert_eq!(media.obex_port, None);
    assert_eq!(media.img_handle, None);
    assert_eq!(media.artwork, None);
    // A minimal media state (status is the one mandatory field) keeps every cover-art
    // field absent: an older daemon's shape decodes into the same type.
    let bare: Media = serde_json::from_str(r#"{"status":"stopped"}"#).expect("bare media");
    assert_eq!(bare.status, "stopped");
    assert_eq!(bare.artwork, None);
    assert_eq!(bare.obex_port, None);
    assert_eq!(bare.img_handle, None);
}
