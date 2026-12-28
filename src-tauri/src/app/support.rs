use crate::state::AppState;
use serde::Serialize;
use std::{collections::VecDeque, sync::Arc};
use tauri::State;

#[derive(Clone, PartialEq, Eq, Serialize)]
struct Issue {
    subsystem: &'static str,
    kind: &'static str,
}

#[derive(Default)]
pub struct History {
    active: Vec<Issue>,
    recent: VecDeque<Issue>,
}

fn classify(status: &str) -> Option<&'static str> {
    let status = status.to_ascii_lowercase();
    if status.contains("denied") || status.contains("rejected") || status.contains("permission") {
        Some("access_denied")
    } else if status.contains("timeout") || status.contains("timed out") {
        Some("timeout")
    } else if status.contains("lost") || status.contains("disconnected") {
        Some("connection_lost")
    } else if status.contains("failed")
        || status.contains("unavailable")
        || status.contains("could not")
    {
        Some("unavailable")
    } else {
        None
    }
}

pub fn remember_errors(state: &AppState) {
    let wheelbase = state.wheelbase_status.read().message.clone();
    let input = state.input.read();
    let mapping = input.view.note.clone();
    let virtual_output = input.view.virtual_status.clone();
    drop(input);
    let telemetry = state.telemetry.read().note.clone();
    let rgb = state.rgb.read();
    let active: Vec<_> = [
        ("wheelbase", wheelbase.as_str()),
        ("wheel_rgb", rgb.wheel.status.as_str()),
        ("ambient_rgb", rgb.ambient.status.as_str()),
        ("input", mapping.as_str()),
        ("virtual_output", virtual_output.as_str()),
        ("telemetry", telemetry.as_str()),
    ]
    .into_iter()
    .filter_map(|(subsystem, status)| classify(status).map(|kind| Issue { subsystem, kind }))
    .collect();
    drop(rgb);

    let mut history = state.support_history.lock();
    for issue in &active {
        if !history.active.contains(issue) {
            history.recent.push_back(issue.clone());
            if history.recent.len() > 30 {
                history.recent.pop_front();
            }
        }
    }
    history.active = active;
}

#[tauri::command]
pub fn export_diagnostics(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    remember_errors(&state);
    let connected: Vec<_> = state.devices.read().iter().filter(|device| device.connected).map(|device| {
        serde_json::json!({
            "kind": device.kind,
            "vendor": if device.manufacturer.eq_ignore_ascii_case("MOZA") { "MOZA" } else { "Other" },
        })
    }).collect();
    let input = state.input.read();
    let controller_count = input.view.devices.len();
    let axis_gap_ms = input.view.axis_sample_gap_ms;
    let (direct_input_ms, vjoy_ms) = (input.view.timing.direct_input_ms, input.view.timing.vjoy_ms);
    drop(input);
    let report = serde_json::json!({
        "schema": 1,
        "created_at": chrono::Utc::now().to_rfc3339(),
        "app": { "version": state.info.version, "platform": state.info.platform },
        "serial_devices": connected,
        "controller_count": controller_count,
        "last_axis_sample_gap_ms": axis_gap_ms,
        "last_slow_direct_input_ms": direct_input_ms,
        "last_slow_vjoy_ms": vjoy_ms,
        "telemetry_state": state.telemetry.read().feed_state,
        "recent_issues": state.support_history.lock().recent,
        "freezes": crate::app::steps::recent(),
    });
    let folder = state
        .documents
        .join("KimDog Controller")
        .join("Diagnostics");
    let name = format!(
        "diagnostics-{}.json",
        chrono::Utc::now().format("%Y%m%d-%H%M%S-%3f")
    );
    let data = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
    crate::presets::atomic_save(&folder.join(&name), &data).map_err(|error| error.to_string())?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_error_text_reduces_to_safe_category() {
        assert_eq!(
            classify(r"Could not open C:\Users\example\private.ini: Access is denied"),
            Some("access_denied")
        );
        assert_eq!(classify("Wheel RGB · standby"), None);
    }
}
