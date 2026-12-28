//! Tells KimDog Studios this copy is open, once a minute: a random number for the
//! copy, the version, the game being played, the racing gear connected, how the
//! wheel lights are doing and, when signed in, the account.

use crate::{
    account::Account,
    devices::{details, DeviceKind},
    state::AppState,
};
use std::{path::Path, sync::Arc, time::Duration};

const EVERY: Duration = Duration::from_secs(60);

/// The number this copy goes by, made the first time and kept.
fn install_id(path: &Path) -> String {
    if let Some(kept) = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| uuid::Uuid::parse_str(text.trim()).ok())
    {
        return kept.to_string();
    }
    let made = uuid::Uuid::new_v4().to_string();
    if let Err(error) = std::fs::write(path, &made) {
        tracing::warn!("Could not keep this copy's number: {error}");
    }
    made
}

/// Names, hardware codes and USB model numbers of the connected gear. Serial
/// numbers and ports stay on this PC.
fn gear(state: &AppState) -> Vec<serde_json::Value> {
    let devices = crate::commands::with_rim(state, state.devices.read().clone());
    devices
        .iter()
        .filter(|device| !matches!(device.kind, DeviceKind::SerialPort | DeviceKind::Other))
        .take(20)
        .map(|device| {
            let found = details::details(state, &devices, &device.id);
            serde_json::json!({
                "name": device.name.chars().take(80).collect::<String>(),
                "kind": device.kind,
                "connected": device.connected,
                "hardware": found.as_ref().and_then(|found| found.hardware_code()),
                "usb": found
                    .as_ref()
                    .and_then(|found| found.usb_ids())
                    .map(|(vendor, product)| format!("{vendor:04x}:{product:04x}")),
            })
        })
        .collect()
}

pub fn start(path: std::path::PathBuf, state: Arc<AppState>, account: Account) {
    tauri::async_runtime::spawn(async move {
        let id = install_id(&path);
        // Long enough for the gear to have been found.
        tokio::time::sleep(Duration::from_secs(15)).await;
        loop {
            let game = state.presets.read().running_games.first().cloned();
            let lights = state.rgb.read().wheel.status.clone();
            account
                .check_in(serde_json::json!({
                    "installId": id,
                    "version": env!("CARGO_PKG_VERSION"),
                    "game": game,
                    "devices": gear(&state),
                    "lights": lights,
                }))
                .await;
            tokio::time::sleep(EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_keeps_its_number() {
        let path = std::env::temp_dir().join(format!("kmd-install-{}", uuid::Uuid::new_v4()));
        let first = install_id(&path);
        assert_eq!(install_id(&path), first);
        let _ = std::fs::remove_file(path);
    }
}
