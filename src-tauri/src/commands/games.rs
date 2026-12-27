//! Running games, their settings and telemetry.

use crate::state::AppState;
use crate::telemetry::TelemetryStatus;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn get_running_games(state: State<'_, Arc<AppState>>) -> Vec<String> {
    state.presets.read().running_games.clone()
}

#[derive(serde::Serialize)]
pub struct LiveGameTelemetry {
    schema_version: u32,
    has_more_telemetry: bool,
    metadata: std::collections::BTreeMap<String, String>,
    source_sequence: Option<String>,
    native_channels: Vec<crate::telemetry::NativeChannel>,
    active_game: Option<String>,
    connected: bool,
    feed_state: crate::telemetry::FeedState,
    note: String,
    rpm: Option<u32>,
    speed_kmh: Option<f32>,
    gear: Option<i8>,
    max_rpm: Option<u32>,
    inputs: crate::telemetry::DriverInputs,
    extra: std::collections::BTreeMap<String, f32>,
    left: bool,
    right: bool,
    turns: Option<(bool, bool)>,
    selectors: [Option<bool>; 2],
    truck_lights: Option<u8>,
    truck_wipers: Option<bool>,
}

#[tauri::command]
pub fn get_live_game_telemetry(
    state: State<'_, Arc<AppState>>,
    include_native: Option<bool>,
    include_details: Option<bool>,
) -> LiveGameTelemetry {
    let live = state.telemetry.read();
    let include_details = include_details == Some(true);
    LiveGameTelemetry {
        schema_version: 1,
        has_more_telemetry: !live.native_channels.is_empty()
            || !live.metadata.is_empty()
            || live
                .extra
                .keys()
                .any(|key| !is_summary_telemetry_channel(key)),
        metadata: if include_details {
            live.metadata.clone()
        } else {
            Default::default()
        },
        source_sequence: live.source_sequence.map(|value| value.to_string()),
        native_channels: if include_native == Some(true) || include_details {
            live.native_channels.clone()
        } else {
            Vec::new()
        },
        active_game: live.active_game.clone(),
        connected: live.connected,
        feed_state: live.feed_state,
        note: live.note.clone(),
        rpm: live.rpm,
        speed_kmh: live.speed_kmh,
        gear: live.gear,
        max_rpm: live.max_rpm,
        inputs: live.inputs,
        extra: if include_details {
            live.extra.clone()
        } else {
            live.extra
                .iter()
                .filter(|(key, _)| is_summary_telemetry_channel(key))
                .map(|(key, value)| (key.clone(), *value))
                .collect()
        },
        left: live.left,
        right: live.right,
        turns: live.turns,
        selectors: live.selectors,
        truck_lights: live.truck_lights,
        truck_wipers: live.truck_wipers,
    }
}

pub(super) fn is_summary_telemetry_channel(key: &str) -> bool {
    let label = key.split(" (").next().unwrap_or(key);
    matches!(
        label,
        "Stage time"
            | "Session time"
            | "Last stage time"
            | "First sector time"
            | "Second sector time"
            | "Sector index"
            | "Stage distance"
            | "Stage length"
            | "Current lap time"
            | "Last lap time"
            | "Best lap time"
            | "Last sector time"
            | "Session time remaining"
            | "Laps completed"
            | "Race position"
            | "Route time"
            | "Route distance"
    )
}

#[tauri::command]
pub fn get_active_game_preset(state: State<'_, Arc<AppState>>) -> String {
    let devices = state.devices.read();
    let store = state.presets.read();
    let id = store
        .preferences
        .effective_profile(&store.running_games, &devices);
    let profile = store
        .preferences
        .profiles()
        .find(|profile| profile.id == id);
    profile.map_or(id, |profile| profile.name)
}

#[tauri::command]
pub fn get_telemetry_status(state: State<'_, Arc<AppState>>) -> TelemetryStatus {
    state.telemetry.read().clone()
}

#[tauri::command]
pub fn get_game_config(
    state: State<'_, Arc<AppState>>,
) -> Result<crate::games::config::GameConfigView, String> {
    let mut config = crate::games::config::read(&state.documents)?;
    // Listed once, as Assetto Corsa.
    config
        .games
        .retain(|game| game.name.trim() != crate::games::config::CONTENT_MANAGER_NAME);
    Ok(config)
}

#[derive(serde::Serialize)]
pub struct TelemetryForwards {
    entries: Vec<String>,
    programs: Vec<crate::telemetry::forward::Program>,
}

#[tauri::command]
pub fn get_telemetry_forwards(state: State<'_, Arc<AppState>>, game: String) -> TelemetryForwards {
    TelemetryForwards {
        entries: crate::telemetry::forward::list(&state.documents, &game),
        programs: crate::telemetry::forward::programs(&game),
    }
}

#[tauri::command]
pub fn set_telemetry_forwards(
    state: State<'_, Arc<AppState>>,
    game: String,
    entries: Vec<String>,
) -> Result<Vec<String>, String> {
    crate::telemetry::forward::save(&state.documents, &game, entries)
}

#[tauri::command]
pub fn set_follow_game(state: State<'_, Arc<AppState>>, enabled: bool) -> Result<(), String> {
    state.presets.write().change(|preferences| {
        preferences.follow_game = enabled;
        Ok(())
    })
}

#[tauri::command]
pub async fn install_game_telemetry(
    state: State<'_, Arc<AppState>>,
    game: String,
    directory: Option<String>,
) -> Result<std::path::PathBuf, String> {
    let title = crate::telemetry::supported_games()
        .into_iter()
        .find(|item| item.id == game)
        .ok_or("Unknown game.")?
        .name;
    if state.presets.read().running_games.contains(&title) {
        return Err("Close the game before installing its telemetry feed.".into());
    }
    let documents = state.documents.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let config = crate::games::config::read(&documents)?;
        let running = crate::games::detection::running_games(
            &mut sysinfo::System::new(),
            config
                .games
                .into_iter()
                .filter(|game| game.name.trim() == title)
                .collect(),
            Some(&documents),
        );
        if !running.is_empty() {
            return Err("Close the game before installing its telemetry feed.".into());
        }
        crate::telemetry::install::install(&game, &documents, directory.as_deref())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Fetches the game list on the CDN and adds any new games. Returns how many.
#[tauri::command]
pub async fn update_game_list(state: State<'_, Arc<AppState>>) -> Result<usize, String> {
    let bytes = crate::app::artwork::download("data/GameConfigInfo.xml")
        .await
        .ok_or("The game list could not be fetched.")?;
    let xml = String::from_utf8(bytes).map_err(|_| "The game list is not text.")?;
    crate::games::config::add_games(&state.documents, &xml)
}

/// The keys each truck game is set to, and where they were read from.
#[tauri::command]
pub fn get_game_keys() -> Vec<crate::games::game_keys::GameKeys> {
    crate::games::game_keys::status()
}

/// Asks for a game's folder, for when it cannot be found by itself.
#[tauri::command]
pub async fn choose_game_folder(app: tauri::AppHandle, game: String) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(folder) = app.dialog().file().blocking_pick_folder() else {
        return Ok(());
    };
    let folder = folder.into_path().map_err(|error| error.to_string())?;
    crate::games::game_keys::choose_folder(&game, Some(folder))
}

#[tauri::command]
pub fn forget_game_folder(game: String) -> Result<(), String> {
    crate::games::game_keys::choose_folder(&game, None)
}

/// Follows one profile's keys for a truck game.
#[tauri::command]
pub fn choose_game_profile(game: String, profile: String) -> Result<(), String> {
    crate::games::game_keys::choose_profile(&game, profile)
}

#[tauri::command]
pub fn get_profile_picture(game: String, profile: String) -> Option<String> {
    crate::games::game_keys::picture(&game, &profile)
}
