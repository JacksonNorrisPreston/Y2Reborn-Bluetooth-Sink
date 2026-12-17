//! Wi-Fi and Bluetooth scans, devices and forgetting.
use crate::*;

impl Runtime {
    /// One command to the Wi-Fi worker.
    pub(crate) fn send_wifi(&self, command: wifi::Command) -> Result<(), String> {
        self.wifi
            .as_ref()
            .ok_or("Wi-Fi unavailable")?
            .commands
            .try_send(command)
            .map_err(|_| "Wi-Fi busy".into())
    }

    /// `Effect::WifiScan`.
    pub(crate) fn on_wifi_scan(&mut self) -> Result<(), String> {
        if self.ui.wifi.scan.active() {
            return Ok(());
        }
        self.send_wifi(wifi::Command::Scan)?;
        self.ui.wifi.scan = reborn_core::RadioScan::Starting;
        self.ui.wifi.problem = None;
        self.wifi_state.scan = reborn_core::RadioScan::Starting;
        Ok(())
    }

    /// `Effect::BluetoothScan`.
    pub(crate) fn on_bluetooth_scan(&mut self) -> Result<(), String> {
        if self.ui.bluetooth.scan.active() {
            return Ok(());
        }
        self.bluetooth
            .as_ref()
            .ok_or("Bluetooth unavailable")?
            .commands
            .try_send(bluetooth::Command::Scan(true))
            .map_err(|_| "Bluetooth busy")?;
        self.ui.bluetooth.scan = reborn_core::RadioScan::Starting;
        self.ui.bluetooth.problem = None;
        self.bt_state.scan = reborn_core::RadioScan::Starting;
        Ok(())
    }

    /// `Effect::BluetoothDevice`.
    pub(crate) fn on_bluetooth_device(
        &mut self,
        path: String,
        operation: String,
    ) -> Result<(), String> {
        if operation == "output" {
            let address = self
                .bt_state
                .devices
                .iter()
                .find(|d| d.path == path)
                .ok_or("device not found")?
                .address
                .clone();
            self.switch(AudioOutput::Bluetooth(address))?;
        } else {
            let cmd = match operation.as_str() {
                "pair" => bluetooth::Command::Pair(path),
                "connect" => bluetooth::Command::Connect(path),
                "disconnect" => bluetooth::Command::Disconnect(path),
                "forget" => bluetooth::Command::Forget(path),
                "auto_on" | "auto_off" => bluetooth::Command::AutoConnect {
                    device: path,
                    on: operation == "auto_on",
                },
                _ => return Err("unsupported Bluetooth action".into()),
            };
            self.bluetooth
                .as_ref()
                .ok_or("Bluetooth unavailable")?
                .commands
                .try_send(cmd)
                .map_err(|_| "Bluetooth busy")?;
        }
        Ok(())
    }

    /// `Effect::ForgetAllWifi`.
    pub(crate) fn on_forget_all_wifi(&mut self) -> Result<(), String> {
        let worker = self.wifi.as_ref().ok_or("Wi-Fi unavailable")?;
        let ids: Vec<u32> = self
            .wifi_state
            .saved
            .iter()
            .filter_map(|n| n.saved_id)
            .collect();
        let queued = ids
            .iter()
            .filter(|id| {
                worker
                    .commands
                    .try_send(wifi::Command::Forget(**id))
                    .is_ok()
            })
            .count();
        self.ui.flash(if queued == ids.len() {
            "Wi-Fi networks forgotten"
        } else {
            "Some networks are still saved. Try again."
        });
        Ok(())
    }

    /// `Effect::BluetoothReceiver`: the mode switch. Turning it on stops local playback first
    /// (the mode is explicit; the owner's music comes back paused when it is turned off).
    /// Turning it off ends the bridge; the radio pages the preferred headset again.
    pub(crate) fn on_bluetooth_receiver(&mut self) -> Result<(), String> {
        let on = !crate::receiver_mode_selected(self.receiver_mode_request, self.bt_state.mode);
        if on {
            // The receiver engine opens the wired DAC the moment the phone streams: release
            // local playback's sink first (a held pause kept it open and answered the engine
            // with ALSA -16 until the hold limit, device report 2026-12-17).
            if let Err(error) = self.stop_local_for_receiver() {
                self.log.emit(
                    Level::Warn,
                    "receiver",
                    "jack_release_slow",
                    "Local audio did not close before Receiver Mode",
                    None,
                    json!({"error": error}),
                );
            }
        }
        let mode = if on {
            bluetooth::BluetoothMode::Receiver
        } else {
            bluetooth::BluetoothMode::Source
        };
        self.bluetooth
            .as_ref()
            .ok_or("Bluetooth unavailable")?
            .commands
            .try_send(bluetooth::Command::Mode(mode))
            .map_err(|_| "Bluetooth busy")?;
        self.receiver_mode_request = Some(mode);
        if !on {
            // End the bridge and its wired sink now: the next local Play must find the jack
            // free, not wait out the daemon's mode status round trip.
            self.receiver_stop();
        }
        self.ui.flash(if on {
            "Bluetooth receiver is on"
        } else {
            "Bluetooth receiver is off"
        });
        Ok(())
    }

    /// `Effect::BluetoothReceiverVisible`: show the player to phones again, or hide it.
    pub(crate) fn on_bluetooth_receiver_visible(&mut self) -> Result<(), String> {
        let on = !self
            .bt_state
            .receiver
            .as_ref()
            .is_some_and(|r| r.discoverable);
        self.bluetooth
            .as_ref()
            .ok_or("Bluetooth unavailable")?
            .commands
            .try_send(bluetooth::Command::ReceiverPairing(on))
            .map_err(|_| "Bluetooth busy")?;
        self.ui.flash(if on {
            "This player is visible to phones"
        } else {
            "This player is hidden from phones"
        });
        Ok(())
    }

    /// `Effect::ForgetAllBluetooth`.
    pub(crate) fn on_forget_all_bluetooth(&mut self) -> Result<(), String> {
        let worker = self.bluetooth.as_ref().ok_or("Bluetooth unavailable")?;
        let paths: Vec<String> = self
            .bt_state
            .devices
            .iter()
            .filter(|d| d.paired)
            .map(|d| d.path.clone())
            .collect();
        let queued = paths
            .iter()
            .filter(|path| {
                worker
                    .commands
                    .try_send(bluetooth::Command::Forget((*path).clone()))
                    .is_ok()
            })
            .count();
        self.ui.flash(if queued == paths.len() {
            "Bluetooth pairings removed"
        } else {
            "Some pairings remain. Try again."
        });
        Ok(())
    }
}
