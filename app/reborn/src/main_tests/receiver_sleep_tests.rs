use super::receiver_holds_sleep_off;
use crate::bluetooth::{self, ReceiverState};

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
