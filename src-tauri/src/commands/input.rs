//! Pedals, shifter, handbrake, stalks and controller mapping.

use crate::state::AppState;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn get_input(state: State<'_, Arc<AppState>>) -> crate::input::View {
    let mut view = state.input.read().view.clone();
    view.required_virtual_buttons = view.settings.required_virtual_buttons();
    view
}

#[tauri::command]
pub fn save_input(
    state: State<'_, Arc<AppState>>,
    settings: crate::input::Settings,
) -> Result<(), String> {
    state.input.write().save_mapping(settings)
}

#[tauri::command]
pub fn mirror_controller_buttons(
    state: State<'_, Arc<AppState>>,
    device_id: String,
) -> Result<usize, String> {
    state.onboarding.read().require_complete()?;
    let limit = if cfg!(windows) {
        128
    } else if cfg!(target_os = "linux") {
        56
    } else {
        return Err("Virtual controller output is unavailable on this platform.".into());
    };
    state.input.write().mirror_buttons(&device_id, limit)
}

#[derive(serde::Serialize)]
pub struct PedalView {
    settings: crate::input::VirtualPedals,
    axes: Vec<crate::input::Axis>,
    status: String,
    axis_sample_gap_ms: Option<u32>,
    timing: crate::input::InputTiming,
    trace: [Option<crate::input::PedalSample>; 3],
    alerts: Vec<crate::input::health::Alert>,
}

#[tauri::command]
pub fn get_pedals(state: State<'_, Arc<AppState>>) -> PedalView {
    let input = state.input.read();
    PedalView {
        settings: input.view.settings.virtual_pedals.clone(),
        axes: input.view.axes.clone(),
        status: input.view.virtual_status.clone(),
        axis_sample_gap_ms: input.view.axis_sample_gap_ms,
        timing: input.view.timing.clone(),
        trace: input.view.pedal_trace,
        alerts: input.view.alerts.clone(),
    }
}

#[tauri::command]
pub fn get_input_alerts(state: State<'_, Arc<AppState>>) -> Vec<crate::input::health::Alert> {
    state.input.read().view.alerts.clone()
}

#[derive(serde::Serialize)]
pub struct ShifterView {
    settings: crate::input::Shifter,
    devices: Vec<crate::input::Device>,
    last_press: Option<crate::input::Press>,
    gear: Option<usize>,
    conflict: bool,
    status: String,
}

#[derive(serde::Serialize)]
pub struct HandbrakeView {
    settings: crate::input::Handbrake,
    axes: Vec<crate::input::Axis>,
    pressed: bool,
    status: String,
}

#[tauri::command]
pub fn get_handbrake(state: State<'_, Arc<AppState>>) -> HandbrakeView {
    let input = state.input.read();
    HandbrakeView {
        settings: input.view.settings.handbrake.clone(),
        axes: input.view.axes.clone(),
        pressed: input.view.handbrake_pressed,
        status: input.view.virtual_status.clone(),
    }
}

#[tauri::command]
pub fn save_handbrake(
    state: State<'_, Arc<AppState>>,
    settings: crate::input::Handbrake,
) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    if !cfg!(any(windows, target_os = "linux")) {
        return Err("Virtual handbrake output is available on Windows and Linux.".into());
    }
    #[cfg(target_os = "linux")]
    if settings.enabled
        && settings.mode == crate::input::HandbrakeMode::Button
        && usize::from(settings.virtual_button) > crate::input::linux::OUTPUT_BUTTONS
    {
        return Err(format!(
            "Choose a handbrake output button from 1 to {}.",
            crate::input::linux::OUTPUT_BUTTONS
        ));
    }
    state.input.write().save_handbrake(settings)
}

#[tauri::command]
pub fn get_shifter(state: State<'_, Arc<AppState>>) -> ShifterView {
    let input = state.input.read();
    let view = &input.view;
    ShifterView {
        settings: view.settings.shifter.clone(),
        devices: view
            .devices
            .iter()
            .filter(|device| !device.name.to_ascii_lowercase().contains("vjoy"))
            .cloned()
            .collect(),
        last_press: view.last_press.clone(),
        gear: view.shifter_gear,
        conflict: view.shifter_conflict,
        status: view.virtual_status.clone(),
    }
}

#[tauri::command]
pub fn save_shifter(
    state: State<'_, Arc<AppState>>,
    settings: crate::input::Shifter,
) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    if !cfg!(any(windows, target_os = "linux")) {
        return Err("Virtual shifter output is available on Windows and Linux.".into());
    }
    #[cfg(target_os = "linux")]
    if settings.enabled
        && settings
            .output_buttons
            .iter()
            .any(|&button| usize::from(button) > crate::input::linux::OUTPUT_BUTTONS)
    {
        return Err(format!(
            "Choose gear output buttons from 1 to {}.",
            crate::input::linux::OUTPUT_BUTTONS
        ));
    }
    state.input.write().save_shifter(settings)
}

#[tauri::command]
pub fn save_virtual_pedals(
    state: State<'_, Arc<AppState>>,
    pedals: crate::input::VirtualPedals,
) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    if !cfg!(any(windows, target_os = "linux")) {
        return Err("Virtual pedal output is available on Windows and Linux.".into());
    }
    state.input.write().save_virtual_pedals(pedals)
}

#[derive(serde::Serialize)]
pub struct StalkView {
    settings: crate::input::stalks::Settings,
    actions: &'static [crate::input::stalks::Action],
    status: String,
    device_name: Option<String>,
    devices: Vec<crate::input::Device>,
}

#[tauri::command]
pub fn get_stalks(state: State<'_, Arc<AppState>>) -> StalkView {
    let store = state.stalks.read();
    StalkView {
        settings: store.settings.clone(),
        actions: crate::input::stalks::ACTIONS,
        status: store.status.clone(),
        device_name: store.device_name.clone(),
        devices: state.input.read().view.devices.clone(),
    }
}

#[tauri::command]
pub fn save_stalks(
    state: State<'_, Arc<AppState>>,
    settings: crate::input::stalks::Settings,
) -> Result<(), String> {
    state.stalks.write().save(settings)
}

#[tauri::command]
pub fn reset_stalks(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state
        .stalks
        .write()
        .save(crate::input::stalks::Settings::default())
}
