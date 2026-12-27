//! The name a MOZA base advertises over Bluetooth, worked out over USB so it
//! can be shown on a PC with no Bluetooth of its own.
//!
//! The base calls itself after its model and the CRC32 of its chip ID, as in
//! "MOZA R12-1A2B3C4D".

use super::protocol::response_device;
use crate::{devices::DeviceKind, state::AppState, wheelbase::apply::with_port};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tauri::State;

const BASE: u8 = 0x13;
const CHIP_ID: u8 = 6;
const ANSWER_WITHIN: Duration = Duration::from_millis(400);

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

fn name(model: &str, chip_id: &[u8]) -> String {
    let model = model.strip_suffix(" Base").unwrap_or(model);
    format!("{model}-{:08X}", crc32(chip_id))
}

fn read(state: &AppState, id: &str) -> Result<String, String> {
    let (model, port) = state
        .devices
        .read()
        .iter()
        .find(|device| {
            device.id == id
                && device.connected
                && device.kind == DeviceKind::Wheelbase
                && device.manufacturer.eq_ignore_ascii_case("MOZA")
        })
        .and_then(|device| Some((device.name.clone(), device.port.clone()?)))
        .ok_or("That wheel base is no longer connected.")?;
    with_port(state, &port, |session| {
        let failed = |error: std::io::Error| error.to_string();
        session.send(CHIP_ID, BASE, &[0], &[]).map_err(failed)?;
        let asked = Instant::now();
        while asked.elapsed() < ANSWER_WITHIN {
            let reply = session
                .pending()
                .map_err(failed)?
                .into_iter()
                .find(|reply| {
                    reply.group == CHIP_ID | 0x80 && reply.device == response_device(BASE)
                });
            // Chip IDs are twelve bytes; anything else is not one.
            if let Some(reply) = reply.filter(|reply| reply.payload.len() == 12) {
                return Ok(name(&model, &reply.payload));
            }
            thread::sleep(Duration::from_millis(10));
        }
        Err("The wheel base did not say what it is called.".into())
    })
}

#[tauri::command]
pub async fn get_base_bluetooth_name(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<String, String> {
    if state.info.safe_mode {
        return Err("Device settings are unavailable in Safe Mode.".into());
    }
    state.onboarding.read().require_warning()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || read(&state, &id))
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_the_model_and_a_checksum_of_the_chip() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(name("MOZA R12 Base", b"123456789"), "MOZA R12-CBF43926");
    }
}
