//! The receiver engine (Bluetooth Receiver Mode, phase 2): the phone's A2DP
//! stream from BlueALSA's capture PCM, through the equalizer profile, to the
//! wired output — with the clock drift between the phone and the DAC's crystal
//! absorbed by an elastic ring and libswresample's ratio compensation.
//!
//! The engine is one thread with two factories (a capture and a wired sink):
//! the runtime decides *when* a phone's stream should play (the platform's
//! observation: mode, the connected phone, its capture PCM, the generation)
//! and owns the player's other rules (local playback stopped, the volume
//! wheel); this module only bridges the one stream it was given, and reports
//! what happened. A new generation is never reused: the runtime spawns a new
//! engine.
// SPDX-License-Identifier: GPL-2.0-only
use reborn_core::{BluetoothPcm, PcmFormat};
use reborn_media::{DspConfig, PcmProcessor};
use reborn_observability::{Level, Observer};
use serde_json::json;
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{AlsaCapture, AudioSink, WIRED_RATE};

/// The capture side the engine reads. The trait exists so the ring, the drift
/// control and the pause rules can be tested against a scripted phone on the
/// host; `AlsaCapture` is the only product implementation. Implementations
/// need not be `Send`: the factory that builds one runs on the engine's own
/// thread, and the stream never leaves it.
pub trait CaptureStream {
    /// Read up to one buffer of frames; the buffer is whole frames of
    /// `format()`. Ok(0): nothing to read yet (a paused phone).
    fn read(&mut self, out: &mut [u8]) -> Result<usize, String>;
    /// Wait until data may have arrived, or `ms` passed: whether to look.
    fn wait(&self, ms: u32) -> bool;
    /// The capture's rate and sample format (the phone's negotiated stream).
    fn rate(&self) -> u32;
    fn format(&self) -> PcmFormat;
    /// Frames the phone is ahead of the reader (its buffered lead).
    fn buffered(&self) -> usize;
}

impl CaptureStream for AlsaCapture {
    fn read(&mut self, out: &mut [u8]) -> Result<usize, String> {
        AlsaCapture::read(self, out)
    }
    fn wait(&self, ms: u32) -> bool {
        AlsaCapture::wait(self, ms)
    }
    fn rate(&self) -> u32 {
        AlsaCapture::rate(self)
    }
    fn format(&self) -> PcmFormat {
        AlsaCapture::format(self)
    }
    fn buffered(&self) -> usize {
        AlsaCapture::delay(self)
    }
}

/// One wired output the engine may open. Called when the phone's first data
/// arrives (not while merely connected), and again after a pause released it;
/// the factory's own retry covers a busy open (the player's playback may still
/// be closing its sink).
pub type SinkFactory = Box<dyn FnMut() -> Result<Box<dyn AudioSink>, String> + Send>;

/// One capture PCM, opened from the current observation.
pub type CaptureFactory = Box<dyn FnMut() -> Result<Box<dyn CaptureStream>, String> + Send>;

/// What happened to the stream. Errors are typed and each has one recovery
/// path, as the plan requires; `Ended` is always last.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The capture PCM is open; the phone has not started its stream.
    Waiting,
    /// The phone's audio reached the wired output.
    Streaming,
    /// The phone went quiet (a pause) and the grace ended: the wired output
    /// is released, the capture stays open for the resume.
    Paused,
    /// The phone's stream went away (it disconnected, or its transport
    /// ended). The engine retries the capture while the runtime watches the
    /// connection.
    CaptureLost(String),
    /// The wired output could not be opened, or failed while playing.
    WiredFailed(String),
    /// The drift metric: the ratio now applied, in parts per million, and
    /// what it cost so far.
    Drift {
        ppm: i64,
        underruns: u64,
        drops: u64,
    },
    /// The engine ended (stopped, or an error it cannot recover from). No
    /// event follows.
    Ended,
}

/// The engine's timings, as the plan sets them (its §5.4/§5.5). One struct so
/// the host tests can run the same logic in milliseconds instead of seconds.
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// The ring's target fill (the elastic buffer's working point).
    pub target: Duration,
    /// Below this the phone is treated as paused.
    pub low: Duration,
    /// Above this the oldest whole periods are dropped (the ring's bound).
    pub high: Duration,
    /// How often the drift is measured and compensated.
    pub drift_check: Duration,
    /// The largest ratio adjustment, in parts per million either way.
    pub max_ppm: i64,
    /// How much the ratio may move per check (a step must be inaudible).
    pub slew_ppm: i64,
    /// The gain from a fill error to the wanted ratio, ppm per millisecond.
    pub ppm_per_ms: i64,
    /// How long a paused phone keeps the wired output.
    pub pause_grace: Duration,
    /// The drift metric's period.
    pub metric: Duration,
    /// The wait between passes while nothing changes.
    pub idle: Duration,
    /// The least time between two attempts on a failed wired open.
    pub wired_retry: Duration,
}

impl Default for Tuning {
    fn default() -> Tuning {
        Tuning {
            target: Duration::from_millis(100),
            low: Duration::from_millis(40),
            high: Duration::from_millis(180),
            drift_check: Duration::from_millis(250),
            max_ppm: 5000,
            slew_ppm: 250,
            ppm_per_ms: 80,
            pause_grace: Duration::from_secs(3),
            metric: Duration::from_secs(10),
            idle: Duration::from_millis(20),
            wired_retry: Duration::from_millis(500),
        }
    }
}

/// The one stream to bridge: the phone, its observed capture PCM (with the
/// generation the runtime decided on) and the equalizer profile. The profile's
/// volume must be 100 — the wheel governs the DAC's own Master — and its EQ
/// and preamp are what local playback would hear.
pub struct ReceiverSpec {
    pub address: String,
    pub pcm: BluetoothPcm,
    pub dsp: DspConfig,
    pub log: Observer,
    pub correlation: u64,
    pub tuning: Tuning,
}

/// The profile a receiver runs: a profile's EQ and preamp, no software volume
/// (the wheel is the DAC's Master) and none of what a PCM stream cannot have.
pub fn receiver_dsp(profile: &DspConfig) -> DspConfig {
    DspConfig {
        eq_enabled: profile.eq_enabled,
        eq_bands: profile.eq_bands.clone(),
        preamp_db: profile.preamp_db,
        ..DspConfig::with_volume(100)
    }
}

/// A running engine: stop it (the runtime drops it on a generation change, a
/// disconnect or leaving Receiver Mode). The thread ends on its own when the
/// phone's stream goes away for good. The wheel's volume is not here: the
/// factory's wired sink carries it (the DAC-volume wrapper), following the
/// live volume and balance at every write.
pub struct ReceiverHandle {
    stopped: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl ReceiverHandle {
    /// Bridge one phone stream. The capture and the wired output come from
    /// the factories (retried on their own failures); the events tell the
    /// runtime what became of it.
    pub fn spawn(
        spec: ReceiverSpec,
        capture: CaptureFactory,
        sink: SinkFactory,
    ) -> (ReceiverHandle, Receiver<Event>) {
        let (sent, events) = channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = stopped.clone();
        let join = thread::Builder::new()
            .name("reborn-receiver".into())
            .spawn(move || run(spec, &flag, sent, capture, sink))
            .expect("receiver thread");
        (
            ReceiverHandle {
                stopped,
                join: Some(join),
            },
            events,
        )
    }

    fn stop(&mut self) {
        self.stopped.store(true, Ordering::Release);
    }
}

impl Drop for ReceiverHandle {
    fn drop(&mut self) {
        self.stop();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Frames of `rate` per `duration` (whole frames only, rounded down).
fn frames(rate: u32, of: Duration) -> usize {
    rate as usize * of.as_millis() as usize / 1000
}

fn run(
    spec: ReceiverSpec,
    stopped: &AtomicBool,
    events: Sender<Event>,
    mut capture: CaptureFactory,
    mut sink: SinkFactory,
) {
    let ReceiverSpec {
        address,
        pcm,
        dsp,
        log,
        correlation,
        tuning,
    } = spec;
    let ended = |event: Event| {
        log.emit(
            Level::Warn,
            "receiver",
            "ended",
            "the receiver engine ended",
            Some(correlation),
            json!({"event": format!("{event:?}")}),
        );
        let _ = events.send(event);
        let _ = events.send(Event::Ended);
    };

    // `None` while the capture is lost: BlueALSA allows one client per PCM, so
    // the handle that saw the error must be closed before the retry opens the
    // phone's PCM again (an idle phone keeps it DISCONNECTED, and a live slot
    // answers every reopen with EBUSY for as long as this handle lives).
    let opened = match capture() {
        Ok(stream) => stream,
        Err(error) => {
            log.emit(
                Level::Error,
                "receiver",
                "receiver_pcm_open",
                &error,
                Some(correlation),
                json!({"address": address, "error": error}),
            );
            return ended(Event::CaptureLost(error));
        }
    };
    let (rate, format) = (opened.rate(), opened.format());
    let mut stream: Option<Box<dyn CaptureStream>> = Some(opened);
    let in_frame = format.bytes_per_frame();
    log.emit(
        Level::Info,
        "receiver",
        "started",
        "the phone's stream is bridged to the wired output",
        Some(correlation),
        json!({"address": address, "rate": rate, "format": format.as_str(),
               "generation": pcm.transport_generation}),
    );
    let _ = events.send(Event::Waiting);

    // The elastic ring, in input frames (the phone's clock): it absorbs the
    // drift the compensation then works off.
    let mut ring: VecDeque<u8> = VecDeque::new();
    let target = frames(rate, tuning.target);
    let low = frames(rate, tuning.low);
    let high = frames(rate, tuning.high);

    let mut wired: Option<Box<dyn AudioSink>> = None;
    // The processor and its output-domain buffers, built when the wired sink
    // opens from ITS actual format and rate: the DAC may fall back from the
    // preferred S32_LE to S16_LE (the wired path is 16-bit on this player),
    // and the processor's output must match what the sink writes. A pause
    // releases the sink; the resume rebuilds these for the new one.
    let mut processor: Option<PcmProcessor> = None;
    let mut out_frame = 0usize;
    let mut out_buf: Vec<u8> = Vec::new();
    let mut wired_retry_at = Instant::now();
    let mut wired_error: Option<String> = None;
    let mut last_data = Instant::now();
    let mut last_check = Instant::now();
    let mut last_metric = Instant::now();
    let mut ppm: i64 = 0;
    let (mut underruns, mut drops) = (0u64, 0u64);
    // The truth the drift metric carries: everything read from the phone and
    // everything written to the DAC, cumulative, so a session's real input and
    // output rates can be computed from two metrics.
    let (mut read_frames, mut written_frames) = (0u64, 0u64);
    let mut capture_buf = vec![0u8; 2048 * in_frame];
    let mut carry: Vec<u8> = Vec::new();
    // The capture retry's backoff: 200 ms, 500 ms, 1 s, then 2 s repeating
    // (the plan's §5.2: the phone stays connected while this runs).
    let mut capture_backoff = 0u32;
    let mut capture_retry_at = None;
    let mut capture_lost: Option<String> = None;

    loop {
        if stopped.load(Ordering::Acquire) {
            return ended(Event::Ended);
        }

        // A lost capture waits for the phone's next Start with the backoff;
        // the stream itself may have come back (a new generation is the
        // runtime's to rebuild, so reopening here is the same stream).
        if capture_lost.is_some() && capture_retry_at.is_none_or(|at| Instant::now() >= at) {
            match capture() {
                Ok(next) => {
                    stream = Some(next);
                    capture_lost = None;
                    capture_backoff = 0;
                }
                Err(_) => {
                    capture_backoff = capture_backoff.saturating_add(1).min(4);
                    let wait = [200, 500, 1000, 2000, 2000][capture_backoff as usize - 1];
                    capture_retry_at = Some(Instant::now() + Duration::from_millis(wait));
                }
            }
        }

        // 1. Whatever the phone sent arrives in the ring — at most to its high
        // water: past that the overflow step would drop it again, and the
        // loop must come back to the top (the stop flag lives there), so a
        // capture that always has data cannot keep it.
        if capture_lost.is_none() {
            let mut lost: Option<String> = None;
            if let Some(stream) = stream.as_mut() {
                while ring.len() < high * in_frame {
                    match stream.read(&mut capture_buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            last_data = Instant::now();
                            read_frames += n as u64;
                            ring.extend(&capture_buf[..n * in_frame]);
                        }
                        Err(error) => {
                            lost = Some(error);
                            break;
                        }
                    }
                }
            }
            if let Some(error) = lost {
                // The handle is closed BEFORE the retry, never kept: BlueALSA's
                // one-client slot is what made the old reopen answer EBUSY for
                // the rest of the session (a 20-cycle pause test, 2026-12-03).
                stream = None;
                capture_lost = Some(error.clone());
                capture_retry_at = None;
                log.emit(
                    Level::Info,
                    "receiver",
                    "receiver_capture_lost",
                    "the phone paused; waiting for its next start",
                    Some(correlation),
                    json!({"error": error}),
                );
                let _ = events.send(Event::CaptureLost(error));
            }
        }
        // The phone cannot be paused longer than its own buffer: a ring above
        // the high water drops the oldest whole input periods (1024 frames,
        // the capture's own period), never random frames — the drop is one
        // clean hole, not a scatter.
        let period = 1024 * in_frame;
        let over = ring.len().saturating_sub(high * in_frame);
        if over > 0 {
            let drop = over.div_ceil(period) * period;
            let whole = ring.drain(..drop.min(ring.len())).count();
            drops += (whole / in_frame) as u64;
            log.emit(
                Level::Warn,
                "receiver",
                "receiver_overflow",
                "the phone ran ahead; the oldest periods were dropped",
                Some(correlation),
                json!({"dropped_frames": whole / in_frame}),
            );
        }

        // 2. The wired output opens when the phone actually plays (a ring
        // past the low water), not while it is merely connected: the jack is
        // the player's to give.
        if wired.is_none() && ring.len() >= low * in_frame && Instant::now() >= wired_retry_at {
            match sink() {
                Ok(opened) => {
                    // The processor's output is what THIS sink writes: the
                    // wired DAC may have fallen back from the preferred
                    // 32-bit to its 16-bit path (the playback's plan allows
                    // the same), and a processor that disagrees with the
                    // sink's frame size corrupts the stream.
                    let params = opened.parameters();
                    let out_format = match params.format {
                        PcmFormat::S16LE | PcmFormat::S24LE | PcmFormat::S32LE => params.format,
                    };
                    match PcmProcessor::new(rate, format, params.rate, out_format, &dsp) {
                        Ok(built) => {
                            out_frame = out_format.bytes_per_frame();
                            out_buf = vec![0u8; 4096 * out_frame];
                            processor = Some(built);
                            wired = Some(opened);
                            wired_error = None;
                            let _ = events.send(Event::Streaming);
                        }
                        Err(error) => {
                            wired_retry_at = Instant::now() + tuning.wired_retry;
                            log.emit(
                                Level::Error,
                                "receiver",
                                "receiver_processor",
                                &error,
                                Some(correlation),
                                json!({"error": error, "out_format": out_format.as_str(),
                                       "out_rate": params.rate}),
                            );
                            let _ = events.send(Event::WiredFailed(error));
                        }
                    }
                }
                Err(error) => {
                    wired_retry_at = Instant::now() + tuning.wired_retry;
                    // Retry quietly while the same refusal repeats: a busy device is retried
                    // every tuning.wired_retry until it opens (the runtime now releases local
                    // playback first, plan §5.5), and one visible report is enough instead of
                    // an error and UI flash every pass (device report 2026-12-17).
                    if wired_error.as_deref() != Some(error.as_str()) {
                        log.emit(
                            Level::Error,
                            "receiver",
                            "receiver_wired_open",
                            &error,
                            Some(correlation),
                            json!({"error": error}),
                        );
                        let _ = events.send(Event::WiredFailed(error.clone()));
                        wired_error = Some(error);
                    }
                    // The phone keeps streaming into the ring; the next pass
                    // tries the wired output again.
                }
            }
        }

        // 3. The stream flows: the ring drains into the processor (only while
        // the output is not backed up), whose equalized and resampled frames
        // go to the wired output until it is full.
        if let (Some(sink), Some(processor)) = (wired.as_mut(), processor.as_mut()) {
            if carry.is_empty() && !ring.is_empty() {
                let take = (2048 * in_frame).min(ring.len());
                let chunk: Vec<u8> = ring.drain(..take).collect();
                if let Err(error) = processor.push(&chunk) {
                    return ended(Event::WiredFailed(error));
                }
            }
            loop {
                match processor.pull(&mut out_buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        carry.extend_from_slice(&out_buf[..n * out_frame]);
                        if carry.len() >= 2048 * out_frame {
                            break;
                        }
                    }
                    Err(error) => return ended(Event::WiredFailed(error)),
                }
            }
            if !carry.is_empty() {
                // The write returns whole frames OF THE SINK'S FORMAT — the
                // same frame size the processor outputs and carry holds.
                match sink.write(&carry) {
                    Ok(written) => {
                        written_frames += written as u64;
                        carry.drain(..written * out_frame);
                    }
                    Err(error) => return ended(Event::WiredFailed(error)),
                }
            }
        }

        // 4. A quiet phone: silence keeps the wired output fed through the
        // grace, then the output is released (the capture stays open for the
        // resume; the phone's stream must not end because we went quiet).
        if ring.is_empty() && carry.is_empty() && wired.is_some() {
            if last_data.elapsed() > tuning.pause_grace {
                wired = None;
                if let Some(processor) = processor.as_mut() {
                    let _ = processor.flush();
                }
                processor = None;
                wired_error = None;
                log.emit(
                    Level::Info,
                    "receiver",
                    "receiver_paused",
                    "the phone paused; the wired output is released",
                    Some(correlation),
                    json!({}),
                );
                let _ = events.send(Event::Paused);
            } else if let Some(sink) = wired.as_mut() {
                if sink.queued().unwrap_or_default() < 2048 {
                    let silence = vec![0u8; 1024 * out_frame];
                    if sink.write(&silence).is_ok() {
                        underruns += 1;
                    }
                }
            }
        }

        // 5. The drift control: the ring's fill against its target becomes a
        // ratio correction, applied over the next second of output. The DAC's
        // consumption is the invariant (it takes its rate whatever we do), so
        // the ratio decides how much input that consumption needs: a LOW ring
        // means the phone is behind and the output must produce MORE frames
        // per input (stretch, feed the DAC from less); a HIGH ring means the
        // phone is ahead and the output must produce FEWER (squeeze, spend the
        // surplus). FFmpeg's compensation counts its delta the other way (a
        // negative delta produces fewer output frames — pinned by a host test),
        // so the correction is the error's NEGATION. The player's stutter
        // (2026-12-02) was this sign inverted: a low ring slowed the output,
        // starved the DAC by exactly the compensation and never refilled —
        // the ratio pinned at the clamp while the underruns climbed.
        if processor.is_some() && last_check.elapsed() >= tuning.drift_check {
            last_check = Instant::now();
            let fill = (ring.len() / in_frame) as i64;
            let error_ms = (fill - target as i64) * 1000 / rate.max(1) as i64;
            let wanted = (-(error_ms) * tuning.ppm_per_ms).clamp(-tuning.max_ppm, tuning.max_ppm);
            let step = (wanted - ppm).clamp(-tuning.slew_ppm, tuning.slew_ppm);
            ppm += step;
            let out_rate = wired
                .as_ref()
                .map(|sink| sink.parameters().rate)
                .unwrap_or(WIRED_RATE);
            let distance = frames(out_rate, Duration::from_secs(1)) as u32;
            let delta = (ppm * distance as i64 / 1_000_000) as i32;
            if let Some(error) = processor
                .as_mut()
                .and_then(|p| p.compensate(delta, distance).err())
            {
                log.emit(
                    Level::Warn,
                    "receiver",
                    "receiver_compensate_failed",
                    "the drift correction was not applied",
                    Some(correlation),
                    json!({"error": error, "ppm": ppm}),
                );
            }
        }
        if last_metric.elapsed() >= tuning.metric {
            last_metric = Instant::now();
            log.emit(
                Level::Info,
                "receiver",
                "receiver_drift",
                "the phone's clock against the DAC's",
                Some(correlation),
                json!({"ppm": ppm, "underruns": underruns, "drops": drops,
                       "ring_ms": (ring.len() / in_frame) * 1000 / rate.max(1) as usize,
                       "read_frames": read_frames, "written_frames": written_frames,
                       "queued_frames": wired.as_ref().and_then(|s| s.queued()).unwrap_or(0)}),
            );
            let _ = events.send(Event::Drift {
                ppm,
                underruns,
                drops,
            });
        }

        // 6. Nothing to do: wait for the phone, or for the next pass (the
        // wired side needs feeding every few periods).
        if carry.is_empty() && ring.len() < low * in_frame {
            match stream.as_ref() {
                Some(stream) => {
                    let _ = stream.wait(tuning.idle.as_millis() as u32);
                }
                // Lost: no handle to wait on; the retry's backoff paces the loop.
                None => thread::sleep(tuning.idle),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reborn_observability::Observer;
    use std::sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Mutex,
    };

    /// The engine's timings compressed so a scenario runs in wall time: the
    /// same logic, milliseconds instead of seconds.
    fn tuning() -> Tuning {
        Tuning {
            target: Duration::from_millis(20),
            low: Duration::from_millis(8),
            high: Duration::from_millis(36),
            drift_check: Duration::from_millis(5),
            max_ppm: 5000,
            slew_ppm: 500,
            ppm_per_ms: 80,
            pause_grace: Duration::from_millis(40),
            metric: Duration::from_millis(60),
            idle: Duration::from_millis(1),
            wired_retry: Duration::from_millis(5),
        }
    }

    fn log() -> Observer {
        static LOG: std::sync::OnceLock<Observer> = std::sync::OnceLock::new();
        LOG.get_or_init(|| {
            let directory =
                std::env::temp_dir().join(format!("reborn-receiver-{}", std::process::id()));
            std::fs::create_dir_all(&directory).unwrap();
            Observer::new(&directory).unwrap()
        })
        .clone()
    }

    fn spec() -> ReceiverSpec {
        ReceiverSpec {
            address: "12:34:56:78:90:AB".into(),
            pcm: BluetoothPcm {
                object: "/org/bluealsa/hci0/dev_12_34_56_78_90_AB/a2dpsnk/source".into(),
                device: "/org/bluez/hci0/dev_12_34_56_78_90_AB".into(),
                transport: "A2DP-sink".into(),
                mode: "source".into(),
                codec: Some("SBC".into()),
                format: Some(0x8210),
                rate: Some(44_100),
                channels: Some(2),
                transport_generation: 7,
                ..Default::default()
            },
            dsp: DspConfig::with_volume(100),
            log: log(),
            correlation: 42,
            tuning: tuning(),
        }
    }

    /// A scripted phone: `script` says how many frames exist to read now, or
    /// errors the capture away.
    struct FakeCapture {
        rate: u32,
        script: Box<dyn Fn() -> Result<usize, String> + Send>,
    }

    impl CaptureStream for FakeCapture {
        fn read(&mut self, out: &mut [u8]) -> Result<usize, String> {
            let frames = (self.script)()?.min(out.len() / 4);
            for byte in out[..frames * 4].iter_mut() {
                *byte = 1;
            }
            Ok(frames)
        }
        fn wait(&self, _ms: u32) -> bool {
            std::thread::sleep(Duration::from_millis(1));
            true
        }
        fn rate(&self) -> u32 {
            self.rate
        }
        fn format(&self) -> PcmFormat {
            PcmFormat::S16LE
        }
        fn buffered(&self) -> usize {
            0
        }
    }

    /// The wired output: either an infinite appetite (everything written is
    /// gone at once) or the DAC's real-time one (frames are accepted only as
    /// the wall clock allows), for the drift scenario.
    struct FakeSink {
        started: Instant,
        accepted: AtomicU64,
        realtime: bool,
        written: AtomicU64,
        silence: AtomicU64,
        gains: Mutex<Vec<(i32, i32)>>,
        fail: AtomicBool,
    }

    impl FakeSink {
        fn new(realtime: bool) -> FakeSink {
            FakeSink {
                started: Instant::now(),
                accepted: AtomicU64::new(0),
                realtime,
                written: AtomicU64::new(0),
                silence: AtomicU64::new(0),
                gains: Mutex::new(Vec::new()),
                fail: AtomicBool::new(false),
            }
        }
    }

    impl AudioSink for FakeSink {
        fn parameters(&self) -> crate::Parameters {
            // The wired sink's shape as the engine reads it at open: the
            // rate and format the processor must output.
            crate::Parameters {
                rate: crate::WIRED_RATE,
                format: PcmFormat::S32LE,
                ..crate::Parameters::default()
            }
        }
        fn write(&mut self, pcm: &[u8]) -> Result<usize, String> {
            if self.fail.load(Ordering::Relaxed) {
                return Err("wired went away".into());
            }
            let frames = pcm.len() / 8;
            let take = if self.realtime {
                let allowed =
                    (self.started.elapsed().as_secs_f64() * f64::from(crate::WIRED_RATE)) as u64;
                allowed.saturating_sub(self.accepted.load(Ordering::Relaxed))
            } else {
                u64::try_from(frames).unwrap_or(u64::MAX)
            };
            let take = take.min(frames as u64) as usize;
            if take > 0 && pcm[..take * 8].iter().all(|b| *b == 0) {
                self.silence.fetch_add(take as u64, Ordering::Relaxed);
            }
            self.accepted.fetch_add(take as u64, Ordering::Relaxed);
            self.written.fetch_add(take as u64, Ordering::Relaxed);
            Ok(take)
        }
        fn discard(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn delay(&self) -> u64 {
            0
        }
        fn queued(&self) -> Option<u64> {
            Some(0)
        }
        fn set_hardware_gain(&mut self, left_cdb: i32, right_cdb: i32) -> Result<bool, String> {
            self.gains
                .lock()
                .expect("gains")
                .push((left_cdb, right_cdb));
            Ok(true)
        }
    }

    fn collect(events: &Receiver<Event>, within: Duration) -> Vec<Event> {
        let end = Instant::now() + within;
        let mut seen = Vec::new();
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match events.recv_timeout(left) {
                Ok(event) => seen.push(event),
                Err(_) => break,
            }
        }
        seen
    }

    #[test]
    fn a_phone_stream_flows_opens_the_output_and_pauses() {
        // A generous window: under the full suite's parallel load the engine
        // thread may start late, and the scenario must not depend on that.
        let streaming_for = Duration::from_millis(250);
        let started = Instant::now();
        let capture = move || {
            Ok(Box::new(FakeCapture {
                rate: 44_100,
                script: Box::new(move || {
                    let frames = if Instant::now() < started + streaming_for {
                        2048
                    } else {
                        0
                    };
                    Ok(frames)
                }),
            }) as Box<dyn CaptureStream>)
        };
        let sink = Arc::new(Mutex::new(FakeSink::new(false)));
        let sink_view = sink.clone();
        let factory = move || Ok(Box::new(FakeSinkView(sink_view.clone())) as Box<dyn AudioSink>);
        let (handle, events) = ReceiverHandle::spawn(spec(), Box::new(capture), Box::new(factory));
        let seen = collect(&events, Duration::from_millis(450));
        assert!(seen.contains(&Event::Waiting), "{seen:?}");
        assert!(seen.contains(&Event::Streaming), "{seen:?}");
        assert!(seen.contains(&Event::Paused), "{seen:?}");
        assert!(
            sink.lock().expect("sink").written.load(Ordering::Relaxed) > 0,
            "audio reached the sink"
        );
        drop(handle);
        let tail = collect(&events, Duration::from_millis(300));
        assert_eq!(tail.last(), Some(&Event::Ended), "{tail:?}");
        // The engine sends no gain of its own: the volume travels with the
        // factory's sink (the DAC-volume wrapper), which the fake records —
        // an engine-side push would now be a bug, not the wheel.
        assert!(
            sink.lock()
                .expect("sink")
                .gains
                .lock()
                .expect("gains")
                .is_empty(),
            "the engine must not touch the Master: the sink's wrapper owns it"
        );
    }

    #[test]
    fn a_busy_wired_open_is_retried_and_reported_once() {
        let started = Instant::now();
        let capture = move || {
            Ok(Box::new(FakeCapture {
                rate: 44_100,
                script: Box::new(move || {
                    Ok(if Instant::now() < started + Duration::from_millis(200) {
                        2048
                    } else {
                        0
                    })
                }),
            }) as Box<dyn CaptureStream>)
        };
        let attempts = Arc::new(AtomicUsize::new(0));
        let sink = Arc::new(Mutex::new(FakeSink::new(false)));
        let factory = {
            let attempts = attempts.clone();
            let sink = sink.clone();
            move || {
                if attempts.fetch_add(1, Ordering::AcqRel) < 2 {
                    return Err("ALSA -16: Device or resource busy".into());
                }
                Ok(Box::new(FakeSinkView(sink.clone())) as Box<dyn AudioSink>)
            }
        };
        let (_handle, events) = ReceiverHandle::spawn(spec(), Box::new(capture), Box::new(factory));
        let seen = collect(&events, Duration::from_millis(280));
        let failures = seen
            .iter()
            .filter(|event| matches!(event, Event::WiredFailed(_)))
            .count();
        assert_eq!(
            failures, 1,
            "one report per refusal, not every retry: {seen:?}"
        );
        assert!(
            seen.contains(&Event::Streaming),
            "the busy open opened: {seen:?}"
        );
        assert!(
            attempts.load(Ordering::Acquire) >= 3,
            "the busy open was retried"
        );
        assert!(
            sink.lock().expect("sink").written.load(Ordering::Relaxed) > 0,
            "audio reached the sink"
        );
    }

    /// A view of the shared fake for the factory (the engine owns the sink).
    struct FakeSinkView(Arc<Mutex<FakeSink>>);

    impl AudioSink for FakeSinkView {
        fn parameters(&self) -> crate::Parameters {
            self.0.lock().expect("sink").parameters()
        }
        fn write(&mut self, pcm: &[u8]) -> Result<usize, String> {
            self.0.lock().expect("sink").write(pcm)
        }
        fn discard(&mut self) -> Result<(), String> {
            self.0.lock().expect("sink").discard()
        }
        fn delay(&self) -> u64 {
            self.0.lock().expect("sink").delay()
        }
        fn queued(&self) -> Option<u64> {
            self.0.lock().expect("sink").queued()
        }
        fn set_hardware_gain(&mut self, left: i32, right: i32) -> Result<bool, String> {
            self.0.lock().expect("sink").set_hardware_gain(left, right)
        }
    }

    #[test]
    fn a_lost_capture_is_reopened_and_the_stream_continues() {
        // The first capture streams, then its PCM goes away; the reopened one
        // streams on.
        let started = Instant::now();
        let first = Arc::new(AtomicBool::new(true));
        let capture = move || {
            if first.swap(false, Ordering::Relaxed) {
                let started = started;
                Ok(Box::new(FakeCapture {
                    rate: 44_100,
                    script: Box::new(move || {
                        if Instant::now() < started + Duration::from_millis(30) {
                            Ok(2048)
                        } else {
                            Err("the PCM went away".into())
                        }
                    }),
                }) as Box<dyn CaptureStream>)
            } else {
                Ok(Box::new(FakeCapture {
                    rate: 44_100,
                    script: Box::new(|| Ok(2048)),
                }) as Box<dyn CaptureStream>)
            }
        };
        let sink = Arc::new(Mutex::new(FakeSink::new(false)));
        let factory = move || {
            let sink = sink.clone();
            Ok(Box::new(FakeSinkView(sink)) as Box<dyn AudioSink>)
        };
        let (_handle, events) = ReceiverHandle::spawn(spec(), Box::new(capture), Box::new(factory));
        let seen = collect(&events, Duration::from_millis(250));
        assert!(
            seen.iter().any(|e| matches!(e, Event::CaptureLost(_))),
            "the loss was reported: {seen:?}"
        );
        assert!(
            seen.contains(&Event::Streaming),
            "the reopened capture streams: {seen:?}"
        );
    }

    /// One BlueALSA PCM client slot: a second open while the first handle lives
    /// is refused with EBUSY, exactly as the daemon answers (one client per
    /// PCM). The slot frees only when the handle drops — not when a read sees
    /// the transport go idle.
    struct OneClientCapture {
        slot: Arc<AtomicBool>,
        script: Box<dyn Fn() -> Result<usize, String> + Send>,
    }

    impl Drop for OneClientCapture {
        fn drop(&mut self) {
            self.slot.store(false, Ordering::SeqCst);
        }
    }

    impl CaptureStream for OneClientCapture {
        fn read(&mut self, out: &mut [u8]) -> Result<usize, String> {
            let frames = (self.script)()?.min(out.len() / 4);
            for byte in out[..frames * 4].iter_mut() {
                *byte = 1;
            }
            Ok(frames)
        }
        fn wait(&self, _ms: u32) -> bool {
            std::thread::sleep(Duration::from_millis(1));
            true
        }
        fn rate(&self) -> u32 {
            44_100
        }
        fn format(&self) -> PcmFormat {
            PcmFormat::S16LE
        }
        fn buffered(&self) -> usize {
            0
        }
    }

    #[test]
    fn a_lost_capture_is_closed_before_the_reopen() {
        // The phone pauses: BlueALSA ends the client's PCM (ENODEV) but the
        // handle keeps the daemon's one-client slot. Unless the engine closes
        // it first, every reopen answers EBUSY and the receiver never returns
        // (measured on the player, 20 pause cycles, 2026-12-03).
        let started = Instant::now();
        let slot = Arc::new(AtomicBool::new(false));
        let opens = Arc::new(AtomicU64::new(0));
        let first = Arc::new(AtomicBool::new(true));
        let capture = {
            let slot = slot.clone();
            let opens = opens.clone();
            let first = first.clone();
            move || {
                if slot.swap(true, Ordering::SeqCst) {
                    return Err("ALSA -16: Device or resource busy".into());
                }
                opens.fetch_add(1, Ordering::SeqCst);
                let script: Box<dyn Fn() -> Result<usize, String> + Send> =
                    if first.swap(false, Ordering::SeqCst) {
                        Box::new(move || {
                            if started.elapsed() < Duration::from_millis(40) {
                                Ok(2048)
                            } else {
                                Err("ALSA -19: No such device".into())
                            }
                        })
                    } else {
                        Box::new(|| Ok(2048))
                    };
                Ok(Box::new(OneClientCapture {
                    slot: slot.clone(),
                    script,
                }) as Box<dyn CaptureStream>)
            }
        };
        let sink = Arc::new(Mutex::new(FakeSink::new(false)));
        let factory = {
            let sink = sink.clone();
            move || Ok(Box::new(FakeSinkView(sink.clone())) as Box<dyn AudioSink>)
        };
        let (_handle, events) = ReceiverHandle::spawn(spec(), Box::new(capture), Box::new(factory));
        let seen = collect(&events, Duration::from_millis(400));
        assert!(
            seen.iter().any(|e| matches!(e, Event::CaptureLost(_))),
            "the pause was reported: {seen:?}"
        );
        assert_eq!(
            opens.load(Ordering::SeqCst),
            2,
            "the dead handle was closed and the PCM reopened: {seen:?}"
        );
        assert!(
            seen.contains(&Event::Streaming),
            "the reopened capture streams: {seen:?}"
        );
    }

    #[test]
    fn a_bursting_phone_drops_whole_periods_and_reports_the_drift() {
        // The phone sends far more than the ring's high water at once.
        let started = Instant::now();
        let capture = move || {
            Ok(Box::new(FakeCapture {
                rate: 44_100,
                script: Box::new(move || {
                    let frames = if Instant::now() < started + Duration::from_millis(150) {
                        16_384
                    } else {
                        0
                    };
                    Ok(frames)
                }),
            }) as Box<dyn CaptureStream>)
        };
        let sink = Arc::new(Mutex::new(FakeSink::new(false)));
        let factory = move || {
            let sink = sink.clone();
            Ok(Box::new(FakeSinkView(sink)) as Box<dyn AudioSink>)
        };
        let (_handle, events) = ReceiverHandle::spawn(spec(), Box::new(capture), Box::new(factory));
        let seen = collect(&events, Duration::from_millis(250));
        let drift = seen
            .iter()
            .filter_map(|e| match e {
                Event::Drift { drops, .. } => Some(*drops),
                _ => None,
            })
            .max();
        assert!(
            drift.unwrap_or_default() > 0,
            "periods were dropped: {seen:?}"
        );
    }

    #[test]
    fn a_phone_faster_than_the_dac_is_compensated() {
        // The phone produces 20 % more than the DAC (a realtime sink) drains;
        // the ring grows past its target and the compensation squeezes: the
        // output produces fewer frames per input (a negative ppm), spending
        // the surplus instead of dropping it.
        let started = Instant::now();
        let sent = Arc::new(AtomicU64::new(0));
        let sent_view = sent.clone();
        let capture = move || {
            let sent = sent_view.clone();
            Ok(Box::new(FakeCapture {
                rate: 44_100,
                script: Box::new(move || {
                    let produced = (Instant::now().duration_since(started).as_secs_f64()
                        * 1.2
                        * f64::from(44_100)) as u64;
                    Ok(produced.saturating_sub(sent.swap(produced, Ordering::Relaxed)) as usize)
                }),
            }) as Box<dyn CaptureStream>)
        };
        let sink = Arc::new(Mutex::new(FakeSink::new(true)));
        let factory = move || {
            let sink = sink.clone();
            Ok(Box::new(FakeSinkView(sink)) as Box<dyn AudioSink>)
        };
        let (_handle, events) = ReceiverHandle::spawn(spec(), Box::new(capture), Box::new(factory));
        let seen = collect(&events, Duration::from_millis(600));
        let ppm = seen
            .iter()
            .filter_map(|e| match e {
                Event::Drift { ppm, .. } => Some(*ppm),
                _ => None,
            })
            .min();
        assert!(
            ppm.unwrap_or_default() < -100,
            "the ratio squeezed: {seen:?}"
        );
    }

    #[test]
    fn a_phone_behind_the_dac_stretches_and_never_pins_the_ratio() {
        // The stutter (2026-12-02): the phone delivers 1 % under the DAC's
        // drain. The ring sits below its target, so the output must STRETCH —
        // produce more frames per input (a positive ppm) — to keep the DAC fed
        // from the slower stream. The inverted sign pinned the ratio at the
        // negative clamp and starved the sink by its own compensation.
        let started = Instant::now();
        let sent = Arc::new(AtomicU64::new(0));
        let sent_view = sent.clone();
        let capture = move || {
            let sent = sent_view.clone();
            Ok(Box::new(FakeCapture {
                rate: 44_100,
                script: Box::new(move || {
                    let produced = (Instant::now().duration_since(started).as_secs_f64()
                        * 0.99
                        * f64::from(44_100)) as u64;
                    Ok(produced.saturating_sub(sent.swap(produced, Ordering::Relaxed)) as usize)
                }),
            }) as Box<dyn CaptureStream>)
        };
        let sink = Arc::new(Mutex::new(FakeSink::new(true)));
        let factory = move || {
            let sink = sink.clone();
            Ok(Box::new(FakeSinkView(sink)) as Box<dyn AudioSink>)
        };
        let (_handle, events) = ReceiverHandle::spawn(spec(), Box::new(capture), Box::new(factory));
        let seen = collect(&events, Duration::from_millis(600));
        let ppm = seen
            .iter()
            .filter_map(|e| match e {
                Event::Drift { ppm, .. } => Some(*ppm),
                _ => None,
            })
            .max();
        assert!(
            ppm.unwrap_or_default() > 100,
            "the ratio stretched: {seen:?}"
        );
    }
}
