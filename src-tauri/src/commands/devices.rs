//! Attached devices, their pictures and on-device settings.

use crate::devices::{self, DeviceSummary};
use crate::state::AppState;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn pedals_only_bases() -> Vec<String> {
    devices::pedal_bases::ids()
}

#[tauri::command]
pub fn set_pedals_only(
    state: State<'_, Arc<AppState>>,
    id: String,
    pedals_only: bool,
) -> Result<(), String> {
    devices::pedal_bases::set(&id, pedals_only)?;
    *state.devices.write() = devices::scan_devices();
    // What was asked through one base may not belong to the other.
    *state.wheel_rim.write() = None;
    state.base_accessories.write().clear();
    Ok(())
}

#[tauri::command]
pub fn list_devices(state: State<'_, Arc<AppState>>) -> Vec<DeviceSummary> {
    with_rim(&state, state.devices.read().clone())
}

/// Adds the steering wheel, which has no USB port of its own.
pub(crate) fn with_rim(state: &AppState, mut devices: Vec<DeviceSummary>) -> Vec<DeviceSummary> {
    let base = devices.iter().any(|device| {
        device.kind == devices::DeviceKind::Wheelbase
            && device.connected
            && device.manufacturer == "MOZA"
    });
    if let Some(rim) = state.wheel_rim.read().as_ref().filter(|_| base) {
        devices.push(DeviceSummary {
            id: "wheel:rim".into(),
            name: if rim == crate::lighting::watch::UNNAMED {
                "MOZA Wheel".into()
            } else {
                let hardware = state.firmware.read().get("17/hw").cloned();
                let shown = devices::moza::rim_name(rim, hardware.as_deref());
                format!("MOZA {shown} Wheel")
            },
            kind: devices::DeviceKind::Wheel,
            connected: true,
            manufacturer: "MOZA".into(),
            model: rim.clone(),
            firmware: None,
            port: None,
        });
    }
    if base {
        for (index, identity) in state.base_accessories.read().iter().enumerate() {
            let (name, kind) = match identity.as_str() {
                "HB" => ("MOZA HBP Handbrake".into(), devices::DeviceKind::Handbrake),
                "H Shifter" => ("MOZA HGP Shifter".into(), devices::DeviceKind::Shifter),
                "S Shifter" => ("MOZA SGP Shifter".into(), devices::DeviceKind::Shifter),
                other => (format!("MOZA {other}"), devices::DeviceKind::Other),
            };
            devices.push(DeviceSummary {
                id: format!("base:{index}"),
                name,
                kind,
                connected: true,
                manufacturer: "MOZA".into(),
                model: identity.clone(),
                firmware: None,
                port: None,
            });
        }
    }
    devices.extend(state.input.read().racing.iter().cloned());
    devices::pedal_bases::apply(&mut devices);
    let firmware = state.firmware.read();
    for device in &mut devices {
        device.firmware =
            devices::firmware::code_key(device).and_then(|key| firmware.get(key).cloned());
    }
    drop(firmware);
    devices
}

#[tauri::command]
pub fn get_device_details(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Option<devices::details::Details> {
    let found = with_rim(&state, state.devices.read().clone());
    devices::details::details(&state, &found, &id)
}

#[derive(serde::Serialize)]
pub struct BaseStatus {
    mcu: Option<f32>,
    mosfet: Option<f32>,
    motor: Option<f32>,
    error: Option<u16>,
    /// Game spring, damper, inertia and friction: whether the game is using each.
    effects: [bool; 4],
}

/// The base's latest temperatures, or nothing while it is not being heard.
#[tauri::command]
pub fn get_base_health(state: State<'_, Arc<AppState>>) -> Option<BaseStatus> {
    let health = state.base_health.read();
    health.at.filter(|at| at.elapsed().as_secs() < 5)?;
    let [mcu, mosfet, motor] = health.temperatures;
    Some(BaseStatus {
        mcu,
        mosfet,
        motor,
        error: health.error,
        effects: health.effects,
    })
}

#[tauri::command]
pub fn get_device_inputs(
    state: State<'_, Arc<AppState>>,
    controller: String,
) -> Option<devices::details::Inputs> {
    devices::details::inputs(&state, &controller)
}

/// While Pit House runs it holds MOZA's serial ports, so KimDog cannot use them.
#[tauri::command]
pub async fn pit_house_open() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| {
        crate::wheelbase::apply::pit_house_running(&mut sysinfo::System::new())
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn scan_devices(state: State<'_, Arc<AppState>>) -> Result<Vec<DeviceSummary>, String> {
    if state.info.safe_mode {
        return Err("Device scanning is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_warning()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let devices = devices::scan_devices();
        *state.devices.write() = devices.clone();
        crate::devices::settings::base_defaults_once(&state);
        with_rim(&state, devices)
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_device_art(
    name: String,
) -> Result<Option<crate::devices::moza::pithouse::Art>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::devices::moza::pithouse::art(&name))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_device_pictures(
    names: Vec<String>,
) -> Result<std::collections::HashMap<String, crate::devices::moza::pithouse::Picture>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::devices::moza::pithouse::pictures(&names))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_wheel_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<crate::lighting::wheel_settings::Wheel, String> {
    if state.info.safe_mode {
        return Err("Hardware is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::lighting::wheel_settings::load(&state))
        .await
        .map_err(|error| error.to_string())?
}

/// The wheels to choose from, while the one on the base will not say which it is.
#[tauri::command]
pub fn get_wheel_choices(state: State<'_, Arc<AppState>>) -> Vec<&'static str> {
    if state
        .wheel_nameless
        .load(std::sync::atomic::Ordering::Acquire)
    {
        crate::lighting::watch::CHOICES.to_vec()
    } else {
        Vec::new()
    }
}

#[tauri::command]
pub fn set_wheel_model(state: State<'_, Arc<AppState>>, model: String) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    crate::lighting::watch::pick(&state, &model)
}

#[tauri::command]
pub async fn set_wheel_setting(
    state: State<'_, Arc<AppState>>,
    key: String,
    value: u32,
) -> Result<(), String> {
    if state.info.safe_mode {
        return Err("Hardware is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::lighting::wheel_settings::save(&state, &key, value)
    })
    .await
    .map_err(|error| error.to_string())?
}
