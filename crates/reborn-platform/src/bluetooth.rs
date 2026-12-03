//! Bluetooth as the platform's radio daemon (`y2-radiod`) runs it. The daemon alone talks to BlueZ and
//! BlueALSA: it powers the adapter, connects, reconnects, pairs, picks codecs and recovers. This module
//! sends it what the owner wants ([`Command`] → `y2p_contract::radiod::Request`) and turns every state
//! it publishes into one [`Status`]: the player's only copy of what Bluetooth is doing.
#![forbid(unsafe_code)]
use reborn_core::{platform::Fact, BluetoothPcm, CodecPreference, RadioScan};
use reborn_observability::{HealthState, Level, Observer};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::PathBuf,
    sync::{
        mpsc::{sync_channel, Receiver, SendError, SyncSender, TryRecvError, TrySendError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use y2p_contract::radiod::{self, Link, Message, Request};

/// The longest name the radio daemon takes for the player, in bytes (#217).
pub const NAME_MAX_BYTES: usize = radiod::NAME_MAX_BYTES;

use crate::radiod::{ask, send, SOCKET};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Device {
    pub path: String,
    pub name: String,
    pub address: String,
    pub paired: bool,
    #[serde(default)]
    pub bonded: bool,
    #[serde(default)]
    pub trusted: bool,
    pub connected: bool,
    pub audio: bool,
    /// The headphones' own volume (AVRCP absolute volume, 0..=127), only
    /// when they report one: BlueZ's A2DP transport `Volume` (Y2Reborn #22).
    #[serde(default)]
    pub volume: Option<u8>,
    /// That transport's object, where a new volume is set.
    #[serde(default)]
    pub transport: Option<String>,
    /// Connected, but the daemon is still setting up its stream (codec, A2DP): not playable yet.
    #[serde(default)]
    pub settling: bool,
    /// Connects by itself when it comes back (Y2Reborn #78).
    #[serde(default)]
    pub auto_connect: bool,
    /// It sends A2DP audio (a phone: the Receiver Mode peer).
    #[serde(default)]
    pub sender: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BluetoothMode {
    #[default]
    Source,
    Receiver,
}

impl BluetoothMode {
    pub fn label(&self) -> &'static str {
        match self {
            BluetoothMode::Source => "Source",
            BluetoothMode::Receiver => "Receiver",
        }
    }
}

/// The phone's media player (AVRCP) as the daemon published it: the track the phone plays,
/// where it is, and whether it plays. The position is as of the observation; the player
/// extrapolates between them.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Media {
    /// The app that plays ("Spotify"), when the phone says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// "playing", "paused", "stopped", "forward-seek", "reverse-seek".
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// The track's length in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_of_tracks: Option<u32>,
    /// The phone's cover-art OBEX server's port, when the daemon's own `bluetoothd -E` argv
    /// exposes it. Diagnostics; the daemon does the pulling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obex_port: Option<u16>,
    /// The current track's cover-art handle, when the phone sends one (only while the
    /// daemon's cover-art client is connected; the handle names the image, not the track).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub img_handle: Option<String>,
    /// The artwork the daemon pulled for the current handle, when it has one: the cached
    /// JPEG file the player decodes. No network fetch is ever involved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork: Option<Artwork>,
}

impl Media {
    /// Whether the phone is playing (the seek states count as playing: audio moves).
    pub fn playing(&self) -> bool {
        matches!(
            self.status.as_str(),
            "playing" | "forward-seek" | "reverse-seek"
        )
    }
}

/// One cover-art image the daemon pulled over the Bluetooth link (BIP GetLinkedThumbnail:
/// the AVRCP cover-art feature's mandated 200×200 JPEG) and cached for the player to read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artwork {
    /// The handle the image was pulled for.
    pub handle: String,
    /// The cached JPEG file's path.
    pub path: String,
    /// The image's size in bytes.
    pub bytes: u32,
}

/// Receiver Mode as the daemon holds it (its plan §3.3): the connected phone,
/// its capture stream, the adapter's visibility and the phone's media player (AVRCP), when it
/// has one. Absent in Source Mode.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReceiverState {
    pub discoverable: bool,
    pub pairable: bool,
    #[serde(default)]
    pub connected: Option<String>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub pcm: Option<String>,
    pub streaming: bool,
    pub generation: u64,
    /// The phone's media player, when it exposes one (audio never depends on it).
    #[serde(default)]
    pub media: Option<Media>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Status {
    pub available: bool,
    pub powered: bool,
    pub discovering: bool,
    pub bluealsa: bool,
    /// The radio's role (an older daemon: source).
    #[serde(default)]
    pub mode: BluetoothMode,
    /// Receiver Mode's state; none in Source Mode.
    #[serde(default)]
    pub receiver: Option<ReceiverState>,
    pub pcms: Vec<BluetoothPcm>,
    #[serde(default)]
    pub codec_policy: Option<crate::codecs::Session>,
    pub devices: Vec<Device>,
    pub pending: Option<Pairing>,
    /// The daemon's last failure, in the owner's words (cleared by the next request).
    pub error: Option<String>,
    #[serde(default)]
    pub scan: RadioScan,
    /// A device the daemon is connecting (device path).
    #[serde(default)]
    pub waiting: Option<String>,
    /// The daemon's service state ("ready", "starting", "recovering", "failed", "quiesced").
    #[serde(default)]
    pub service: String,
    /// The name other devices list the player by; none from a platform without renaming (#217).
    #[serde(default)]
    pub name: Option<String>,
}

impl Status {
    pub fn playback_pcm(&self, address: &str) -> Result<BluetoothPcm, String> {
        if self.mode != BluetoothMode::Source {
            // The radio plays no source stream in Receiver Mode (the phone sends instead).
            return Err("Receiver Mode is on".into());
        }
        let device = self
            .devices
            .iter()
            .find(|d| d.address.eq_ignore_ascii_case(address) && d.connected && d.audio)
            .ok_or("connected A2DP peer required")?;
        if !self.bluealsa {
            return Err("BlueALSA unavailable".into());
        }
        if device.settling {
            return Err("Bluetooth headphones are still connecting".into());
        }
        self.pcms
            .iter()
            .find(|pcm| pcm.is_a2dp_playback_for(&device.path))
            .cloned()
            .ok_or("BlueALSA playback PCM not ready; retry after connection completes".into())
    }

    /// The phone's capture PCM (Receiver Mode): what the bridge records.
    /// Mirrors `playback_pcm` — the connected peer, BlueALSA up, the capture
    /// stream present and identified by its generation.
    pub fn capture_pcm(&self, address: &str) -> Result<BluetoothPcm, String> {
        let receiver = self.receiver.as_ref().ok_or("Receiver Mode is not on")?;
        let device = self
            .devices
            .iter()
            .find(|d| d.address.eq_ignore_ascii_case(address) && d.connected && d.sender)
            .ok_or("connected phone required")?;
        if !self.bluealsa {
            return Err("BlueALSA unavailable".into());
        }
        let pcm = self
            .pcms
            .iter()
            .find(|pcm| pcm.is_a2dp_capture_for(&device.path))
            .cloned()
            .ok_or("BlueALSA capture PCM not ready; retry after the phone starts")?;
        if pcm.transport_generation == 0 {
            return Err("capture PCM has no observed transport epoch".into());
        }
        if receiver.generation != 0 && receiver.generation != pcm.transport_generation {
            return Err("capture PCM changed; a new bridge follows it".into());
        }
        Ok(pcm)
    }

    /// The codec actually negotiated for `path`'s playback transport.
    pub fn active_codec(&self, path: &str) -> Option<String> {
        self.pcms
            .iter()
            .find(|pcm| pcm.is_a2dp_playback_for(path))
            .and_then(|pcm| pcm.codec.clone())
            .filter(|c| !c.is_empty())
    }

    /// Codec preferences worth offering for the connected peer: only codecs
    /// the current policy enables *and* the peer can use. A single usable
    /// codec means there is nothing to choose and the row is hidden.
    pub fn codec_choices(&self) -> Vec<CodecPreference> {
        let Some(policy) = &self.codec_policy else {
            return vec![];
        };
        let usable = |name: &str| {
            policy.eligibility.get(name).is_some_and(|e| {
                e.runtime_enabled
                    && e.mutually_usable
                    && (e.auto_eligible || e.experimental_eligible || name == "SBC")
            })
        };
        let mut choices: Vec<_> = [
            ("SBC", CodecPreference::Sbc),
            ("AAC", CodecPreference::Aac),
            ("aptX", CodecPreference::Aptx),
            ("aptX-HD", CodecPreference::AptxHd),
            ("LDAC", CodecPreference::Ldac),
        ]
        .into_iter()
        .filter(|(name, _)| usable(name))
        .map(|(_, preference)| preference)
        .collect();
        if choices.len() < 2 {
            return vec![];
        }
        if policy
            .eligibility
            .values()
            .any(|e| e.auto_eligible || e.experimental_eligible)
        {
            choices.insert(0, CodecPreference::Auto);
        }
        choices
    }

    /// Transport observations for Diagnostics → Bluetooth.
    pub fn diagnostic_facts(&self) -> Vec<Fact> {
        let yes = |b: bool| if b { "Yes" } else { "No" };
        let mut facts = vec![
            Fact::new("Adapter", yes(self.available)),
            Fact::new("Powered", yes(self.powered)),
            Fact::new("Audio service", yes(self.bluealsa)),
            Fact::new("Radio daemon", self.service.clone()),
            Fact::new("Mode", self.mode.label()),
        ];
        if let Some(receiver) = &self.receiver {
            facts.push(Fact::new(
                "Receiver visible",
                if receiver.discoverable {
                    if receiver.pairable {
                        "discoverable · pairable"
                    } else {
                        "discoverable"
                    }
                } else {
                    "hidden"
                },
            ));
            if let Some(address) = &receiver.connected {
                let name = self
                    .devices
                    .iter()
                    .find(|d| d.address.eq_ignore_ascii_case(address))
                    .map(|d| d.name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| address.clone());
                facts.push(Fact::new(
                    "Phone",
                    format!(
                        "{name} · {} · {}",
                        receiver.codec.as_deref().unwrap_or("no codec"),
                        if receiver.streaming {
                            "streaming"
                        } else {
                            "connected"
                        }
                    ),
                ));
            }
            if let Some(media) = &receiver.media {
                facts.push(Fact::new(
                    "AVRCP",
                    format!(
                        "{} · {}",
                        media.status,
                        media.title.as_deref().unwrap_or("no track")
                    ),
                ));
            } else {
                facts.push(Fact::new("AVRCP", "no media player"));
            }
        }
        for d in self.devices.iter().filter(|d| d.paired || d.connected) {
            facts.push(Fact::new(
                d.name.clone(),
                format!(
                    "paired {} · bonded {} · trusted {} · connected {}",
                    yes(d.paired),
                    yes(d.bonded),
                    yes(d.trusted),
                    yes(d.connected)
                ),
            ));
        }
        for pcm in &self.pcms {
            facts.push(Fact::new(
                "Active codec",
                pcm.codec.clone().unwrap_or_else(|| "Not reported".into()),
            ));
            facts.push(Fact::new(
                "PCM",
                format!(
                    "{} · {} Hz · {} ch · {}",
                    pcm.negotiated_format()
                        .map(|f| f.as_str().to_owned())
                        .unwrap_or_else(|e| e),
                    pcm.rate
                        .map(|r| r.to_string())
                        .unwrap_or_else(|| "?".into()),
                    pcm.channels
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "?".into()),
                    if pcm.running == Some(true) {
                        "running"
                    } else {
                        "idle"
                    }
                ),
            ));
            facts.push(Fact::new(
                "Transport generation",
                pcm.transport_generation.to_string(),
            ));
        }
        if let Some(policy) = &self.codec_policy {
            facts.push(Fact::new("Codec preference", policy.preference.label()));
            facts.push(Fact::new("Codec negotiation", policy.state.clone()));
            if let Some(reason) = &policy.reason {
                facts.push(Fact::new("Codec reason", reason.clone()));
            }
        }
        facts
    }

    pub fn playback_rate(&self, address: &str) -> Result<u32, String> {
        let pcm = self.playback_pcm(address)?;
        if pcm.channels != Some(2) {
            return Err("Bluetooth PCM must negotiate stereo for Baseline 01".into());
        }
        pcm.negotiated_rate()
    }

    fn address_of(&self, path: &str) -> Option<String> {
        self.devices
            .iter()
            .find(|d| d.path == path)
            .map(|d| d.address.clone())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pairing {
    pub device: String,
    pub display: String,
}

#[derive(Clone, Debug)]
pub enum Command {
    Power(bool),
    /// On or off for now, the owner's switch untouched (an unused radio while dark, power plan
    /// 2026-12, 3c).
    IdlePower(bool),
    Scan(bool),
    Pair(String),
    Connect(String),
    Disconnect(String),
    Forget(String),
    Confirm(bool),
    Refresh,
    Codec {
        address: String,
        preference: reborn_core::CodecPreference,
    },
    /// The headphones' own volume (0..=127) for the device at this path.
    Volume {
        device: String,
        volume: u8,
    },
    /// Whether the device at this path connects by itself (Y2Reborn #78).
    AutoConnect {
        device: String,
        on: bool,
    },
    /// The name other devices list the player by; empty: the standard name (#217).
    Name(String),
    /// The radio's role (Receiver Mode's switch; the daemon keeps it).
    Mode(BluetoothMode),
    /// Receiver Mode: show the player to phones, or hide it.
    ReceiverPairing(bool),
    /// A transport command for the connected phone (AVRCP).
    Media(reborn_core::MediaAction),
    Stop,
}

/// The bounded command queue, waking the client thread at once.
#[derive(Clone)]
pub struct CommandSender {
    queue: SyncSender<Command>,
    wake: Arc<UnixStream>,
}

impl CommandSender {
    pub fn send(&self, command: Command) -> Result<(), SendError<Command>> {
        self.queue.send(command)?;
        self.notify();
        Ok(())
    }
    pub fn try_send(&self, command: Command) -> Result<(), TrySendError<Command>> {
        self.queue.try_send(command)?;
        self.notify();
        Ok(())
    }
    fn notify(&self) {
        // At most sixteen queued commands; a nonblocking byte never delays UI.
        let _ = (&*self.wake).write(&[1]);
    }
}

pub struct Bluetooth {
    pub commands: CommandSender,
    pub events: Receiver<Status>,
}

impl Bluetooth {
    pub fn spawn(log: Observer) -> std::io::Result<Self> {
        Self::spawn_inner(log, None)
    }

    /// As `spawn`, and every published status writes a byte to `wake`: the UI waits seconds while
    /// the screen is dark, and a headset that connected must be known before its own Play button.
    pub fn spawn_notified(log: Observer, wake: UnixStream) -> std::io::Result<Self> {
        wake.set_nonblocking(true)?;
        Self::spawn_inner(log, Some(Arc::new(wake)))
    }

    fn spawn_inner(log: Observer, wake: Option<Arc<UnixStream>>) -> std::io::Result<Self> {
        let (tx, rx) = sync_channel(16);
        let (wake_sender, wake_receiver) = UnixStream::pair()?;
        wake_sender.set_nonblocking(true)?;
        wake_receiver.set_nonblocking(true)?;
        let (states, events) = sync_channel(4);
        let client = Client {
            log,
            socket: SOCKET.into(),
            commands: rx,
            wake_receiver,
            states,
            ui_wake: wake,
            last: Status::default(),
            waiting: Vec::new(),
            unsent: None,
        };
        thread::Builder::new()
            .name("bluetooth".into())
            .spawn(move || client.run())?;
        Ok(Self {
            commands: CommandSender {
                queue: tx,
                wake: Arc::new(wake_sender),
            },
            events,
        })
    }
}

/// The thread between the player and the daemon.
struct Client {
    log: Observer,
    socket: PathBuf,
    commands: Receiver<Command>,
    wake_receiver: UnixStream,
    states: SyncSender<Status>,
    ui_wake: Option<Arc<UnixStream>>,
    /// The last state, to find a device's address by its path.
    last: Status,
    /// Requests made while the daemon was away (sent when it is back; each is a wish, not a step).
    waiting: Vec<Request>,
    /// A state the main loop's queue had no room for (the newest replaces it).
    unsent: Option<Status>,
}

impl Client {
    fn run(mut self) {
        let mut announced = false;
        loop {
            match self.session(&mut announced) {
                Session::Stop => return,
                Session::Lost => {
                    if announced {
                        self.log.emit(
                            Level::Warn,
                            "bluetooth",
                            "radio_daemon_lost",
                            "The radio daemon went away; reconnecting",
                            None,
                            json!({}),
                        );
                        announced = false;
                    }
                    self.log.health_set(
                        "bluetooth",
                        HealthState::Unavailable,
                        false,
                        "radio daemon unavailable",
                    );
                    if self.idle(Duration::from_secs(1)) {
                        return;
                    }
                }
            }
        }
    }

    /// One connection to the daemon: subscribe, then pass states up and requests down.
    fn session(&mut self, announced: &mut bool) -> Session {
        let Ok(stream) = UnixStream::connect(&self.socket) else {
            return Session::Lost;
        };
        let Ok(reader) = stream.try_clone() else {
            return Session::Lost;
        };
        let _ = reader.set_nonblocking(true);
        let mut writer = stream;
        let _ = writer.set_write_timeout(Some(Duration::from_secs(1)));
        if send(&mut writer, &Request::Subscribe).is_err() {
            return Session::Lost;
        }
        for request in std::mem::take(&mut self.waiting) {
            let _ = send(&mut writer, &request);
        }
        if !*announced {
            self.log.emit(
                Level::Info,
                "bluetooth",
                "radio_daemon_connected",
                "Connected to the radio daemon",
                None,
                json!({}),
            );
            *announced = true;
        }
        let mut lines = BufReader::new(reader);
        loop {
            if self.read(&mut lines).is_err() {
                return Session::Lost;
            }
            self.flush_state();
            match self.drain_commands(&mut writer) {
                Drained::Stop => return Session::Stop,
                Drained::Lost => return Session::Lost,
                Drained::Done => {}
            }
            let wait = if self.unsent.is_some() {
                Duration::from_millis(50)
            } else {
                Duration::from_secs(60)
            };
            let fd = lines.get_ref().as_raw_fd();
            let wake = self.wake_receiver.as_raw_fd();
            let _ = crate::native::bluetooth_wait(fd, true, false, wake, wait);
            while (&self.wake_receiver)
                .read(&mut [0u8; 64])
                .is_ok_and(|n| n > 0)
            {}
        }
    }

    /// Every complete line the daemon sent.
    fn read(&mut self, lines: &mut BufReader<UnixStream>) -> Result<(), ()> {
        loop {
            let mut line = String::new();
            match lines.read_line(&mut line) {
                Ok(0) => return Err(()),
                Ok(_) if !line.ends_with('\n') => return Err(()),
                Ok(_) => self.message(&line),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(()),
                Err(_) => return Err(()),
            }
        }
    }

    fn message(&mut self, line: &str) {
        match serde_json::from_str::<Message>(line) {
            Ok(Message::State(state)) => {
                let status = status_from(&state.bluetooth);
                let health = match state.bluetooth.service {
                    radiod::Service::Failed => HealthState::Failed,
                    radiod::Service::Recovering | radiod::Service::Starting => {
                        HealthState::Degraded
                    }
                    _ => HealthState::Ok,
                };
                self.log
                    .health_set("bluetooth", health, false, &status.service);
                self.last = status.clone();
                self.unsent = Some(status);
            }
            Ok(Message::Reply(reply)) if !reply.ok => self.log.emit(
                Level::Warn,
                "bluetooth",
                "request_refused",
                reply.reason.as_deref().unwrap_or("refused"),
                None,
                json!({}),
            ),
            Ok(Message::Reply(_)) => {}
            Err(_) => self.log.emit(
                Level::Warn,
                "bluetooth",
                "radio_daemon_message_unreadable",
                "A message from the radio daemon could not be read",
                None,
                json!({}),
            ),
        }
    }

    /// Hand the newest state to the main loop (kept for the next pass when its queue is full).
    fn flush_state(&mut self) {
        let Some(status) = self.unsent.take() else {
            return;
        };
        match self.states.try_send(status) {
            Ok(()) => {
                if let Some(wake) = &self.ui_wake {
                    let _ = (&**wake).write(&[1]);
                }
            }
            Err(TrySendError::Full(status)) => self.unsent = Some(status),
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    fn drain_commands(&mut self, writer: &mut UnixStream) -> Drained {
        loop {
            let command = match self.commands.try_recv() {
                Ok(command) => command,
                Err(TryRecvError::Empty) => return Drained::Done,
                Err(TryRecvError::Disconnected) => return Drained::Stop,
            };
            if matches!(command, Command::Stop) {
                return Drained::Stop;
            }
            let Some(request) = self.request(command) else {
                continue;
            };
            if send(writer, &request).is_err() {
                self.waiting.push(request);
                return Drained::Lost;
            }
        }
    }

    /// Wait without a daemon: commands are kept for the next connection. True when told to stop.
    fn idle(&mut self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            let left = until.saturating_duration_since(Instant::now());
            match self.commands.recv_timeout(left) {
                Ok(Command::Stop) => return true,
                Ok(command) => {
                    if let Some(request) = self.request(command) {
                        if self.waiting.len() < 16 {
                            self.waiting.push(request);
                        }
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return true,
            }
        }
        false
    }

    /// The daemon's request for a player command (devices by address, not BlueZ path).
    fn request(&self, command: Command) -> Option<Request> {
        let address = |path: &str| self.last.address_of(path);
        Some(match command {
            Command::Power(on) => Request::BluetoothPower { on, persist: true },
            Command::IdlePower(on) => Request::BluetoothPower { on, persist: false },
            Command::Scan(on) => Request::Scan { on },
            Command::Pair(path) => Request::Pair {
                address: address(&path)?,
            },
            Command::Connect(path) => Request::Connect {
                address: address(&path)?,
            },
            Command::Disconnect(path) => Request::Disconnect {
                address: address(&path)?,
            },
            Command::Forget(path) => Request::Forget {
                address: address(&path)?,
            },
            Command::Confirm(accept) => Request::Confirm { accept },
            Command::Codec { preference, .. } => Request::CodecPreference {
                preference: preference.label().into(),
            },
            Command::Volume { device, volume } => Request::Volume {
                address: address(&device)?,
                volume,
            },
            Command::AutoConnect { device, on } => Request::AutoConnect {
                address: address(&device)?,
                on,
            },
            Command::Name(name) => Request::DeviceName { name },
            Command::Mode(mode) => Request::Mode {
                mode: match mode {
                    BluetoothMode::Source => radiod::Mode::Source,
                    BluetoothMode::Receiver => radiod::Mode::Receiver,
                },
                persist: true,
            },
            Command::ReceiverPairing(on) => Request::ReceiverPairing { on },
            Command::Media(action) => Request::MediaControl {
                action: match action {
                    reborn_core::MediaAction::Play => radiod::MediaAction::Play,
                    reborn_core::MediaAction::Pause => radiod::MediaAction::Pause,
                    reborn_core::MediaAction::Toggle => radiod::MediaAction::Toggle,
                    reborn_core::MediaAction::Next => radiod::MediaAction::Next,
                    reborn_core::MediaAction::Previous => radiod::MediaAction::Previous,
                },
            },
            Command::Refresh | Command::Stop => return None,
        })
    }
}

enum Session {
    Lost,
    Stop,
}

enum Drained {
    Done,
    Lost,
    Stop,
}

/// The daemon's Bluetooth state as the player's [`Status`].
fn status_from(state: &radiod::Bluetooth) -> Status {
    let devices: Vec<Device> = state
        .devices
        .iter()
        .map(|d| Device {
            path: d.path.clone(),
            name: d.name.clone(),
            address: d.address.clone(),
            paired: d.paired,
            bonded: d.bonded,
            trusted: d.trusted,
            connected: d.connected,
            audio: d.audio,
            sender: d.sender,
            volume: d.volume,
            transport: d.transport.clone(),
            settling: d.connected && d.audio && d.link != Link::Ready,
            auto_connect: d.auto_connect,
        })
        .collect();
    let waiting = state
        .devices
        .iter()
        .find(|d| {
            matches!(d.link, Link::Connecting | Link::Pairing)
                || (d.link == Link::Settling && d.audio)
                || (d.link == Link::Waiting && !d.connected)
        })
        .map(|d| d.path.clone());
    Status {
        available: state.available,
        powered: state.powered,
        discovering: state.discovering,
        bluealsa: state.bluealsa,
        mode: match state.mode {
            radiod::Mode::Source => BluetoothMode::Source,
            radiod::Mode::Receiver => BluetoothMode::Receiver,
        },
        receiver: state.receiver.as_ref().map(|r| ReceiverState {
            discoverable: r.discoverable,
            pairable: r.pairable,
            connected: r.connected.clone(),
            codec: r.codec.clone(),
            pcm: r.pcm.clone(),
            streaming: r.streaming,
            generation: r.generation,
            media: r.media.as_ref().map(|m| Media {
                name: m.name.clone(),
                status: m.status.clone(),
                position_ms: m.position_ms,
                title: m.title.clone(),
                artist: m.artist.clone(),
                album: m.album.clone(),
                duration_ms: m.duration_ms,
                track_number: m.track_number,
                number_of_tracks: m.number_of_tracks,
                obex_port: m.obex_port,
                img_handle: m.img_handle.clone(),
                artwork: m.artwork.as_ref().map(|a| Artwork {
                    handle: a.handle.clone(),
                    path: a.path.clone(),
                    bytes: a.bytes,
                }),
            }),
        }),
        pcms: state.pcms.iter().map(pcm_from).collect(),
        codec_policy: state
            .codec
            .as_ref()
            .map(crate::codecs::Session::from_daemon),
        devices,
        pending: state.pairing.as_ref().map(|p| Pairing {
            device: p.device.clone(),
            display: p.display.clone(),
        }),
        error: state.failure.as_ref().map(|f| f.message.clone()),
        scan: match &state.scan {
            radiod::Scan::Idle => RadioScan::Idle,
            radiod::Scan::Scanning => RadioScan::Scanning,
            radiod::Scan::Complete { found } => RadioScan::Complete { found: *found },
            radiod::Scan::Failed { message } => RadioScan::Failed {
                message: message.clone(),
            },
        },
        waiting,
        service: format!("{:?}", state.service).to_ascii_lowercase(),
        name: state.name.clone(),
    }
}

fn pcm_from(pcm: &radiod::Pcm) -> BluetoothPcm {
    BluetoothPcm {
        object: pcm.object.clone(),
        device: pcm.device.clone(),
        transport: pcm.transport.clone(),
        mode: pcm.mode.clone(),
        codec: pcm.codec.clone(),
        format: pcm.format,
        rate: pcm.rate,
        channels: pcm.channels,
        running: pcm.running,
        transport_generation: pcm.generation,
    }
}

/// The player holds a stream to these headphones open: the radio daemon changes no codec meanwhile
/// (told on creation, released on drop).
pub struct StreamLease {
    address: String,
}

impl Drop for StreamLease {
    fn drop(&mut self) {
        let _ = crate::radiod::ask_within(
            &Request::Stream {
                address: std::mem::take(&mut self.address),
                open: false,
            },
            Duration::from_secs(1),
        );
    }
}

/// Before the BlueALSA stream for `address` opens. Refused while the daemon is still changing that
/// headset's codec; without a daemon (never on a player) nothing is held.
pub fn playback_pcm_lease(address: &str) -> Result<Option<StreamLease>, String> {
    let request = Request::Stream {
        address: address.to_owned(),
        open: true,
    };
    match crate::radiod::ask_within(&request, Duration::from_secs(1)) {
        Ok(Message::Reply(reply)) if reply.ok => Ok(Some(StreamLease {
            address: address.to_owned(),
        })),
        Ok(Message::Reply(_)) => Err("Bluetooth headphones are still connecting".into()),
        Ok(Message::State(_)) | Err(_) => Ok(None),
    }
}

fn current() -> Result<radiod::Bluetooth, String> {
    match ask(&Request::State)? {
        Message::State(state) => Ok(state.bluetooth),
        Message::Reply(reply) => Err(reply.reason.unwrap_or_else(|| "refused".into())),
    }
}

pub fn service_test() -> Result<serde_json::Value, String> {
    let s = current()?;
    Ok(
        json!({"passed":s.available,"adapter":s.available,"bluealsa":s.bluealsa,
        "connected":s.devices.iter().filter(|d|d.connected).count(),
        "service":format!("{:?}", s.service).to_ascii_lowercase()}),
    )
}

pub fn scan_test(seconds: u64) -> Result<serde_json::Value, String> {
    if !(1..=15).contains(&seconds) {
        return Err("scan duration 1..15 seconds".into());
    }
    ask(&Request::Scan { on: true })?;
    thread::sleep(Duration::from_secs(seconds));
    let state = current();
    let _ = ask(&Request::Scan { on: false });
    Ok(json!({"passed":true,"count":state?.devices.len()}))
}

#[cfg(test)]
#[path = "bluetooth_tests.rs"]
mod tests;
