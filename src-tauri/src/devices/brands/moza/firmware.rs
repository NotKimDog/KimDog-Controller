//! Firmware codes, as each MOZA device reports them.
//!
//! Gear on the base is asked by `rgb::watch`, which holds the base's port.
//! This reads the ones with a port of their own, once each.

use crate::{
    devices::{DeviceKind, DeviceSummary},
    state::AppState,
    wheelbase::apply::Session,
};
use std::{collections::HashMap, sync::Arc, time::Duration};

/// The address a device answers to on its own port.
const OWN_PORT: u8 = 0x12;
const TRIES: u8 = 3;

/// "\x01RS21-P00-MC M\0\0" becomes "RS21-P00-MC M".
pub(crate) fn decode(payload: &[u8]) -> Option<String> {
    let text = payload.strip_prefix(&[1]).unwrap_or(payload);
    if text.len() > 32
        || !text
            .iter()
            .all(|byte| *byte == 0 || (32..=126).contains(byte))
    {
        return None;
    }
    let text = String::from_utf8_lossy(text);
    let text = text.trim_matches(['\0', ' ']);
    (!text.is_empty()).then(|| text.to_owned())
}

/// Where a MOZA device's codes are kept: by its address on the base, or by the
/// port of its own. The hardware code is under the same key with "/hw".
pub(crate) fn code_key(device: &DeviceSummary) -> Option<&str> {
    if device.manufacturer != "MOZA" {
        return None;
    }
    match (&device.kind, device.model.as_str()) {
        (DeviceKind::Wheelbase, _) => Some("13"),
        (DeviceKind::Wheel, _) if device.port.is_none() => Some("17"),
        (_, "H Shifter" | "S Shifter") if device.port.is_none() => Some("1a"),
        (_, "HB") if device.port.is_none() => Some("1b"),
        _ => device.port.as_deref(),
    }
}

/// The firmware code, then the hardware code.
fn read(port: &str) -> Option<(String, Option<String>)> {
    let mut port = serialport::new(port, 115_200)
        .timeout(Duration::from_millis(50))
        .open()
        .ok()?;
    port.write_data_terminal_ready(true).ok()?;
    let mut session = Session::new(port);
    let firmware = decode(&session.query(15, OWN_PORT, &[1], &[], &[]).ok()?)?;
    let hardware = session.query(8, OWN_PORT, &[1], &[], &[]).ok();
    Some((firmware, hardware.and_then(|reply| decode(&reply))))
}

pub fn start(state: &Arc<AppState>) {
    let state = Arc::downgrade(state);
    crate::spawn_named("firmware", move || {
        let mut tried = HashMap::<String, u8>::new();
        while let Some(app) = state.upgrade() {
            let ports: Vec<String> = app
                .devices
                .read()
                .iter()
                .filter(|device| {
                    device.connected
                        && device.manufacturer == "MOZA"
                        && device.kind != DeviceKind::Wheelbase
                })
                .filter_map(|device| device.port.clone())
                .collect();
            // Unplugged gear is read again when it comes back.
            tried.retain(|port, _| ports.contains(port));
            app.firmware.write().retain(|key, _| {
                let port = key.trim_end_matches("/hw");
                !port.starts_with("COM") || ports.iter().any(|found| found == port)
            });
            for port in ports {
                if app.firmware.read().contains_key(&port) {
                    continue;
                }
                let count = tried.entry(port.clone()).or_default();
                if *count >= TRIES {
                    continue;
                }
                *count += 1;
                let found = {
                    let _guard = app.serial_gate.lock();
                    read(&port)
                };
                if let Some((firmware, hardware)) = found {
                    let mut codes = app.firmware.write();
                    if let Some(hardware) = hardware {
                        codes.insert(format!("{port}/hw"), hardware);
                    }
                    codes.insert(port, firmware);
                }
            }
            drop(app);
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_code_out_of_the_reply() {
        assert_eq!(
            decode(b"\x01RS21-P00-MC M\0\0\0").as_deref(),
            Some("RS21-P00-MC M")
        );
        assert_eq!(decode(b"\x01\0\0"), None);
        assert_eq!(decode(&[1, 0xff, 2]), None);
    }
}
