//! The receiver engine's lifetime (Bluetooth Receiver Mode, phase 2): the
//! platform's observation decides when a phone's stream is bridged to the
//! wired output, and the engine's events become flashes and log entries. The
//! owner's rules around it — local playback stopped, the wheel on the DAC —
//! are the plan's §5.5; the mode switch itself is a `Command::Mode` the UI (a
//! later phase) or `rebornctl` sends.
use crate::*;
use reborn_audio::{Event, ReceiverHandle, ReceiverSpec};
use reborn_core::AudioOutput;

/// The receiver's DSP: the EQ the owner chose — a profile with its preamp, or
/// the bands — and no software volume (the wheel is the DAC's Master through
/// the sink's wrapper). Built when the bridge starts; a change while the phone
/// streams restarts the bridge (`reload_dsp`), as a local reload restarts its
/// track.
fn receiver_dsp(eq: &Option<(f32, Vec<reborn_core::EqBand>)>) -> reborn_media::DspConfig {
    reborn_audio::receiver_dsp(&reborn_media::DspConfig {
        eq_enabled: eq.is_some(),
        preamp_db: eq.as_ref().map_or(0.0, |(preamp, _)| *preamp),
        eq_bands: eq.clone().map(|(_, bands)| bands).unwrap_or_default(),
        ..reborn_media::DspConfig::with_volume(100)
    })
}

impl Runtime {
    /// Follow the Bluetooth status: a phone streaming in Receiver Mode gets a
    /// bridge; the end of its stream (a disconnect, a mode change, a new
    /// generation) ends it. Called from the Bluetooth status handler, after
    /// `bt_state` was updated.
    pub(crate) fn receiver_follow_status(&mut self) {
        let status = &self.bt_state;
        // While leaving Receiver Mode the published status can still be the old one until the
        // daemon answers: do not restart the bridge the owner just switched off.
        let wanted = crate::receiver_mode_selected(self.receiver_mode_request, status.mode)
            .then(|| {
                status.receiver.as_ref().and_then(|receiver| {
                    let address = receiver.connected.as_deref()?;
                    let pcm = status.capture_pcm(address).ok()?;
                    Some((address.to_owned(), pcm))
                })
            })
            .flatten();
        match (self.receiver.is_some(), wanted) {
            (true, Some((address, pcm))) => {
                // The engine's stream is its generation: a changed stream (a
                // reconnect, a codec change, a BlueALSA restart) is a new
                // engine, never a reused one.
                if pcm.transport_generation != self.receiver_generation
                    || !address.eq_ignore_ascii_case(&self.receiver_address)
                {
                    self.receiver_stop();
                    self.receiver_start(address, pcm);
                }
            }
            (true, None) => self.receiver_stop(),
            (false, Some((address, pcm))) => self.receiver_start(address, pcm),
            (false, None) => {}
        }
    }

    /// Bridge one phone stream: local playback stops (the owner's mode switch
    /// is explicit; the engine's wired open waits out the sink's release),
    /// and the engine owns the jack until its stream ends.
    fn receiver_start(&mut self, address: String, pcm: reborn_core::BluetoothPcm) {
        // One owner of the wired DAC (plan §5.5): local playback gives the jack up with a
        // bounded, acknowledged release before the engine may open it. A held pause kept the
        // device open and made the engine's open fail ALSA -16 until the hold limit.
        let _ = self.stop_local_for_receiver();
        let eq = self.model.settings.active_eq();
        let dsp = receiver_dsp(&eq);
        let spec = ReceiverSpec {
            address: address.clone(),
            pcm: pcm.clone(),
            dsp,
            log: self.log.clone(),
            correlation: self.log.correlation(),
            tuning: reborn_audio::Tuning::default(),
        };
        let correlation = self.log.correlation();
        let (capture_log, sink_log) = (self.log.clone(), self.log.clone());
        let capture_pcm = pcm.clone();
        let capture_address = address.clone();
        let capture: reborn_audio::CaptureFactory = Box::new(move || {
            reborn_audio::AlsaCapture::open(
                &capture_pcm,
                &capture_address,
                capture_log.clone(),
                correlation,
            )
            .map(|capture| Box::new(capture) as Box<dyn reborn_audio::CaptureStream>)
        });
        // The wheel on the phone's stream: the wired sink gets the same
        // DAC-volume wrapper as local playback, sharing the live volume and
        // balance the wheel (and the balance setting) move — the Master
        // follows them at every write. Before this the bridge's volume was
        // pinned at the DAC's own level and the wheel did nothing on the
        // phone's stream (the phase-4 ear row, 2026-12-03).
        let wheel_volume = self.playback.volume.clone();
        let wheel_balance = self.playback.balance.clone();
        let sink: reborn_audio::SinkFactory = Box::new(move || {
            let sink =
                reborn_audio::AlsaSink::open(&AudioOutput::Wired, sink_log.clone(), correlation)?;
            Ok(crate::playback::dac_volume::engage(
                Box::new(sink),
                &wheel_volume,
                &wheel_balance,
                &sink_log,
                correlation,
            ))
        });
        let (handle, events) = ReceiverHandle::spawn(spec, capture, sink);
        self.receiver = Some(handle);
        self.receiver_events = Some(events);
        self.receiver_generation = pcm.transport_generation;
        self.receiver_address = address;
        self.log.emit(
            Level::Info,
            "receiver",
            "bridge_started",
            "the phone's stream is bridged to the wired output",
            None,
            json!({"generation": pcm.transport_generation, "codec": pcm.codec}),
        );
        self.ui.flash("Bluetooth receiver is playing");
        self.dirty.mark_render();
    }

    /// End the bridge (the stream ended, the mode changed, or a new
    /// generation replaces it).
    pub(crate) fn receiver_stop(&mut self) {
        if self.receiver.take().is_none() {
            return;
        }
        self.receiver_events = None;
        self.receiver_generation = 0;
        self.receiver_address.clear();
        self.ui.receiver_streaming = false;
        self.log.emit(
            Level::Info,
            "receiver",
            "bridge_ended",
            "the phone's stream ended",
            None,
            json!({}),
        );
        self.ui.flash("Bluetooth receiver stopped");
        self.dirty.mark_render();
    }

    /// The engine's events: what the owner should know (a capture lost, the
    /// wired output failing) as flashes; the drift metric only logs. `Ended`
    /// clears the handle: a self-ended engine (its stream went away) must not
    /// block the next status snapshot from spawning a fresh one.
    pub(crate) fn receiver_tick(&mut self) {
        let Some(events) = &self.receiver_events else {
            return;
        };
        let mut flash: Option<String> = None;
        let mut ended = false;
        while let Ok(event) = events.try_recv() {
            match event {
                Event::Streaming => {
                    self.ui.receiver_streaming = true;
                    self.dirty.mark_render();
                }
                Event::Paused | Event::Waiting => {
                    self.ui.receiver_streaming = false;
                    self.dirty.mark_render();
                }
                // A pause ends the capture PCM inside BlueALSA (the plan's
                // §5.2 normal pause path), so it is not the owner's alarm: the
                // engine reopens it for the resume. A real disconnect is the
                // bridge stopping above, which flashes on its own.
                Event::CaptureLost(_) => {
                    self.ui.receiver_streaming = false;
                    self.dirty.mark_render();
                }
                Event::WiredFailed(error) => {
                    flash = Some(format!("Headphone output error: {error}"));
                }
                Event::Drift { .. } => {}
                Event::Ended => ended = true,
            }
        }
        if ended {
            self.receiver = None;
            self.receiver_events = None;
            self.receiver_generation = 0;
            self.receiver_address.clear();
        }
        if let Some(text) = flash {
            self.ui.flash(text);
            self.dirty.mark_render();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::receiver_dsp;
    use reborn_core::EqBand;

    #[test]
    fn the_receivers_dsp_carries_the_eq_and_never_a_software_volume() {
        // A profile (or bands) with its preamp is what the bridge hears; the
        // wheel's volume is the DAC's Master through the sink's wrapper, so
        // the DSP stays at 100 — an EQ change while receiving restarts the
        // bridge to pick this up (the phase-4 ear row: the wheel did nothing
        // and the bassboost never reached the running stream).
        let bands = vec![EqBand::default()];
        let with = receiver_dsp(&Some((-6.0, bands.clone())));
        assert!(with.eq_enabled);
        assert_eq!(with.preamp_db, -6.0);
        assert_eq!(with.eq_bands, bands);
        assert_eq!(with.volume, 100, "the DAC owns the volume");
        let flat = receiver_dsp(&None);
        assert!(!flat.eq_enabled);
        assert!(flat.eq_bands.is_empty());
        assert_eq!(flat.volume, 100);
    }
}
