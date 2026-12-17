use super::receiver_holds_sleep_off;
use crate::bluetooth::{self, BluetoothMode, ReceiverState};
use crate::receiver_mode_selected;

/// Receiver Mode with a phone connected: the receiver state the daemon publishes.
fn receiver_status(connected: bool, streaming: bool) -> bluetooth::Status {
    bluetooth::Status {
        mode: bluetooth::BluetoothMode::Receiver,
        receiver: Some(ReceiverState {
            discoverable: true,
            pairable: true,
            connected: connected.then(|| "12:34:56:78:90:AB".into()),
            codec: connected.then(|| "SBC".into()),
            pcm: connected
                .then(|| "/org/bluealsa/hci0/dev_12_34_56_78_90_AB/a2dpsnk/source".into()),
            streaming,
            generation: 7,
            media: None,
        }),
        ..bluetooth::Status::default()
    }
}

#[test]
fn a_connected_or_streaming_phone_holds_sleep_off() {
    // A phone that connected but paused its stream still holds: the phone expects the link.
    assert!(receiver_holds_sleep_off(&receiver_status(true, false)));
    assert!(receiver_holds_sleep_off(&receiver_status(true, true)));
    // Receiver Mode waiting for a phone, or the phone gone, sleeps as usual.
    assert!(!receiver_holds_sleep_off(&receiver_status(false, false)));
    // Source Mode never holds through the receiver: its own rules apply.
    let mut source = receiver_status(true, true);
    source.mode = bluetooth::BluetoothMode::Source;
    source.receiver = None;
    assert!(!receiver_holds_sleep_off(&source));
    assert!(!receiver_holds_sleep_off(&bluetooth::Status::default()));
}

#[test]
fn a_mode_request_wins_over_a_stale_status_while_switching() {
    // Leaving Receiver Mode: the daemon still reports the old mode for a moment, but local
    // playback must already be allowed once the bridge is stopped (the 2026-12-17 report).
    assert!(!receiver_mode_selected(
        Some(BluetoothMode::Source),
        BluetoothMode::Receiver
    ));
    // Entering it: local playback stays refused before the daemon confirms the switch.
    assert!(receiver_mode_selected(
        Some(BluetoothMode::Receiver),
        BluetoothMode::Source
    ));
    // No request in flight: the published status decides.
    assert!(receiver_mode_selected(None, BluetoothMode::Receiver));
    assert!(!receiver_mode_selected(None, BluetoothMode::Source));
}
