//! The app itself: start-up, settings, backups and diagnostics.

use crate::devices::DeviceSummary;
use crate::state::{AppInfo, AppState, NavItem};
use crate::telemetry::TelemetryStatus;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn set_discord_page(state: State<'_, Arc<AppState>>, page: String) {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        *state.discord_activity.write() = crate::app::discord_presence::page_activity(&page);
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let _ = (state, page);
}

#[tauri::command]
pub fn get_app_info(state: State<'_, Arc<AppState>>) -> AppInfo {
    state.info.clone()
}

#[tauri::command]
pub fn get_windows_autostart(#[allow(unused_variables)] app: AppHandle) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch()
            .is_enabled()
            .map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    Ok(false)
}

#[tauri::command]
pub fn set_windows_autostart(
    #[allow(unused_variables)] app: AppHandle,
    #[allow(unused_variables)] enabled: bool,
) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let manager = app.autolaunch();
        if enabled {
            manager.enable()
        } else {
            manager.disable()
        }
        .map_err(|error| error.to_string())?;
        manager.is_enabled().map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    Err("Start with Windows is available on Windows.".into())
}

#[tauri::command]
pub fn get_navigation() -> Vec<NavItem> {
    vec![
        NavItem {
            id: "overview".into(),
            label: "Overview".into(),
            icon: "home".into(),
            section: None,
        },
        NavItem {
            id: "devices".into(),
            label: "Device Manager".into(),
            icon: "devices".into(),
            section: Some("hardware".into()),
        },
        NavItem {
            id: "wheelbase".into(),
            label: "Wheelbase".into(),
            icon: "wheelbase".into(),
            section: Some("hardware".into()),
        },
        NavItem {
            id: "steering-wheel".into(),
            label: "Steering Wheel".into(),
            icon: "wheel".into(),
            section: Some("hardware".into()),
        },
        NavItem {
            id: "pedals".into(),
            label: "Pedals".into(),
            icon: "pedals".into(),
            section: Some("hardware".into()),
        },
        NavItem {
            id: "shifter".into(),
            label: "Shifter".into(),
            icon: "shifter".into(),
            section: Some("hardware".into()),
        },
        NavItem {
            id: "handbrake".into(),
            label: "Handbrake".into(),
            icon: "handbrake".into(),
            section: Some("hardware".into()),
        },
        NavItem {
            id: "mapping".into(),
            label: "Button Map".into(),
            icon: "edit".into(),
            section: Some("configuration".into()),
        },
        NavItem {
            id: "share".into(),
            label: "Share Setup".into(),
            icon: "library".into(),
            section: Some("configuration".into()),
        },
        NavItem {
            id: "stalks".into(),
            label: "Indicator Stalks".into(),
            icon: "stalks".into(),
            section: Some("hardware".into()),
        },
        NavItem {
            id: "profiles".into(),
            label: "Profiles".into(),
            icon: "library".into(),
            section: Some("configuration".into()),
        },
        NavItem {
            id: "ambient".into(),
            label: "Ambient RGB".into(),
            icon: "ambient".into(),
            section: Some("lighting".into()),
        },
        NavItem {
            id: "games".into(),
            label: "Games Supported".into(),
            icon: "games".into(),
            section: Some("integrations".into()),
        },
        NavItem {
            id: "game-telemetry".into(),
            label: "Game Telemetry".into(),
            icon: "games".into(),
            section: Some("integrations".into()),
        },
        NavItem {
            id: "history".into(),
            label: "Drive History".into(),
            icon: "history".into(),
            section: Some("integrations".into()),
        },
        NavItem {
            id: "debug".into(),
            label: "Debug Console".into(),
            icon: "debug".into(),
            section: Some("footer".into()),
        },
        NavItem {
            id: "settings".into(),
            label: "Settings".into(),
            icon: "settings".into(),
            section: Some("footer".into()),
        },
    ]
}

#[derive(serde::Serialize)]
pub struct Diagnostics {
    telemetry: TelemetryStatus,
    devices: Vec<DeviceSummary>,
    running_games: Vec<String>,
    active_presets: std::collections::BTreeMap<crate::presets::Category, String>,
    wheelbase: crate::wheelbase::apply::Status,
    wheel_rgb: String,
    ambient_rgb: String,
    mapping_status: String,
    virtual_status: String,
    input_timing: crate::input::InputTiming,
    mapped_keyboard: bool,
    last_press: Option<crate::input::Press>,
    axes: Vec<crate::input::Axis>,
    stalks: String,
}

#[tauri::command]
pub fn get_diagnostics(state: State<'_, Arc<AppState>>) -> Diagnostics {
    let devices = state.devices.read().clone();
    let (running_games, active_presets) = {
        use crate::presets::Category;
        let store = state.presets.read();
        let prefs = &store.preferences;
        let builtin = crate::lighting::default_profiles();
        let active = Category::ALL
            .into_iter()
            .filter_map(|category| {
                let id = prefs.effective_for(category, &store.running_games, &devices)?;
                let name = builtin
                    .iter()
                    .chain(&prefs.custom_profiles)
                    .find(|profile| profile.id == id)
                    .map_or(id, |profile| profile.name.clone());
                Some((category, name))
            })
            .collect();
        (store.running_games.clone(), active)
    };
    let (wheel_rgb, ambient_rgb) = {
        let rgb = state.rgb.read();
        (rgb.wheel.status.clone(), rgb.ambient.status.clone())
    };
    let (mapping_status, mapped_keyboard, last_press, axes, virtual_status, input_timing) = {
        let input = state.input.read();
        let view = &input.view;
        (
            view.note.clone(),
            view.settings.enabled,
            view.last_press.clone(),
            view.axes.clone(),
            view.virtual_status.clone(),
            view.timing.clone(),
        )
    };
    crate::app::support::remember_errors(&state);
    Diagnostics {
        telemetry: state.telemetry.read().clone(),
        devices,
        running_games,
        active_presets,
        wheelbase: state.wheelbase_status.read().clone(),
        wheel_rgb,
        ambient_rgb,
        mapping_status,
        virtual_status,
        input_timing,
        mapped_keyboard,
        last_press,
        axes,
        stalks: state.stalks.read().status.clone(),
    }
}

#[tauri::command]
pub fn get_application_settings(
    state: State<'_, Arc<AppState>>,
) -> crate::account::settings_sync::Preferences {
    crate::account::settings_sync::preferences(&state.documents.join("KimDog Controller"))
}

#[tauri::command]
pub fn save_application_settings(
    state: State<'_, Arc<AppState>>,
    settings: crate::account::settings_sync::Preferences,
) -> Result<(), String> {
    crate::account::settings_sync::save_preferences(
        &state.documents.join("KimDog Controller"),
        settings,
    )
}

#[tauri::command]
pub fn get_units(state: State<'_, Arc<AppState>>) -> crate::app::units::Units {
    crate::app::units::read(&state.documents.join("KimDog Controller"))
}

#[tauri::command]
pub fn save_units(
    state: State<'_, Arc<AppState>>,
    units: crate::app::units::Units,
) -> Result<(), String> {
    crate::app::units::save(&state.documents.join("KimDog Controller"), &units)
}

#[tauri::command]
pub fn get_run_as_admin() -> bool {
    crate::app::admin::wanted()
}

#[tauri::command]
pub fn set_run_as_admin(enabled: bool) -> Result<(), String> {
    crate::app::admin::set(enabled)
}

#[tauri::command]
pub fn get_tablet_dashboards(
    state: State<'_, Arc<AppState>>,
) -> Vec<crate::app::dashboards::Dashboard> {
    crate::app::dashboards::read(&state.documents.join("KimDog Controller"))
}

#[tauri::command]
pub fn save_tablet_dashboards(
    state: State<'_, Arc<AppState>>,
    dashboards: Vec<crate::app::dashboards::Dashboard>,
) -> Result<(), String> {
    crate::app::dashboards::save(&state.documents.join("KimDog Controller"), &dashboards)
}

#[derive(serde::Serialize)]
pub struct SettingsSync {
    preferences: crate::account::settings_sync::Preferences,
    /// "synced", "signed_out" or "offline".
    status: &'static str,
}

/// Brings this PC and the account into step: whichever changed last wins.
/// The copy on this PC is always the one in use, so nothing waits on the website.
#[tauri::command]
pub async fn sync_settings(
    state: State<'_, Arc<AppState>>,
    account: State<'_, crate::account::Account>,
) -> Result<SettingsSync, String> {
    let root = state.documents.join("KimDog Controller");
    let status = match account.cloud_settings().await {
        Ok(None) => "signed_out",
        Err(_) => "offline",
        Ok(Some(cloud)) => {
            let cloud_saved = cloud["savedAt"].as_u64().unwrap_or(0);
            // Read after the wait, so a change made meanwhile is not lost.
            let local_saved = crate::account::settings_sync::saved_at(&root);
            let remote = serde_json::from_value(cloud["settings"].clone()).ok();
            match remote {
                Some(preferences) if cloud_saved > local_saved => {
                    crate::account::settings_sync::save_preferences_at(
                        &root,
                        preferences,
                        cloud_saved,
                    )?;
                    "synced"
                }
                Some(_) if cloud_saved == local_saved => "synced",
                _ => {
                    let settings =
                        serde_json::to_value(crate::account::settings_sync::preferences(&root))
                            .map_err(|error| error.to_string())?;
                    match account.save_cloud_settings(settings, local_saved).await {
                        Ok(()) => "synced",
                        Err(_) => "offline",
                    }
                }
            }
        }
    };
    if status == "synced" {
        crate::app::sync_times::mark(&root, "settings");
    }
    // Noted once this PC has been through the first run, after the account's copy
    // has been taken, so noting it never replaces that copy.
    let mut preferences = crate::account::settings_sync::preferences(&root);
    if status == "synced" && !preferences.setup_complete && state.onboarding.read().view().complete
    {
        preferences.setup_complete = true;
        let saved = crate::account::settings_sync::saved_at(&root) + 1;
        crate::account::settings_sync::save_preferences_at(&root, preferences.clone(), saved)?;
        if let Ok(settings) = serde_json::to_value(&preferences) {
            // Offline now means it goes with the next sync.
            let _ = account.save_cloud_settings(settings, saved).await;
        }
    }
    Ok(SettingsSync {
        preferences,
        status,
    })
}

#[tauri::command]
pub fn list_settings_backups(
    state: State<'_, Arc<AppState>>,
) -> crate::account::settings_sync::Inventory {
    crate::account::settings_sync::inventory(&state.documents.join("KimDog Controller"))
}

#[tauri::command]
pub fn create_settings_backup(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    crate::account::settings_sync::export(&state.documents.join("KimDog Controller"))
}

#[tauri::command]
pub fn queue_settings_restore(state: State<'_, Arc<AppState>>, name: String) -> Result<(), String> {
    crate::account::settings_sync::queue_restore(&state.documents.join("KimDog Controller"), &name)
}

#[tauri::command]
pub fn import_settings_backup(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<String, String> {
    crate::account::settings_sync::import_file(
        &state.documents.join("KimDog Controller"),
        std::path::Path::new(&path),
    )
}

#[tauri::command]
pub fn get_setup(state: State<'_, Arc<AppState>>) -> crate::app::onboarding::View {
    state.onboarding.read().view()
}

#[tauri::command]
pub fn accept_warning(
    state: State<'_, Arc<AppState>>,
    confirmed: bool,
) -> Result<crate::app::onboarding::View, String> {
    state.onboarding.write().accept(confirmed)
}

#[tauri::command]
pub fn save_update_channel(
    state: State<'_, Arc<AppState>>,
    channel: crate::app::onboarding::UpdateChannel,
) -> Result<(), String> {
    let mut onboarding = state.onboarding.write();
    onboarding.require_complete()?;
    onboarding.finish(channel)?;
    Ok(())
}

#[tauri::command]
pub fn finish_setup(
    state: State<'_, Arc<AppState>>,
    update_channel: crate::app::onboarding::UpdateChannel,
) -> Result<crate::app::onboarding::View, String> {
    state.onboarding.write().finish(update_channel)
}

#[tauri::command]
pub fn decline_warning(app: AppHandle) {
    app.exit(0);
}

#[derive(Clone, serde::Serialize)]
pub struct BootCheck {
    id: &'static str,
    status: &'static str,
    detail: String,
}

#[tauri::command]
pub async fn begin_runtime(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<BootCheck>, String> {
    use std::sync::atomic::Ordering;
    if state.info.safe_mode {
        return Err("Hardware and telemetry workers are disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    #[cfg(windows)]
    let hwnd = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map_or(0, |hwnd| hwnd.0 as isize);
    #[cfg(not(windows))]
    let hwnd = 0;
    tauri::async_runtime::spawn_blocking(move || {
        let _boot = state.boot_gate.lock();
        let mut checks = Vec::new();
        let mut record = |id, status, detail| {
            let check = BootCheck { id, status, detail };
            let _ = app.emit_to("main", "boot-check", &check);
            checks.push(check);
        };

        let settings_error = state.presets.read().error();
        if let Some(error) = settings_error {
            record("app", "attention", error);
        } else {
            record(
                "app",
                "ready",
                format!("KimDog Controller {} · settings loaded", state.info.version),
            );
        }

        let starting = !state.runtime_started.load(Ordering::Acquire);
        if starting {
            *state.devices.write() = crate::devices::scan_devices();
        }
        let devices = state.devices.read().len();
        record(
            "devices",
            if devices == 0 { "idle" } else { "ready" },
            match devices {
                0 => "No connected serial devices detected".into(),
                1 => "1 connected serial device detected".into(),
                count => format!("{count} connected serial devices detected"),
            },
        );

        if state.rgb_stop.load(Ordering::Acquire) {
            return Err("KimDog Controller is shutting down.".into());
        }
        if starting {
            state.runtime_started.store(true, Ordering::Release);
            crate::games::detection::start(&state, state.documents.clone());
            let base = state.clone();
            std::thread::spawn(move || crate::devices::settings::base_defaults_once(&base));
            crate::presets::import::start(&state);
            crate::wheelbase::apply::start(&state);
            crate::telemetry::start(&state, app.clone());
            crate::app::history::start(&state);
            #[cfg(windows)]
            crate::telemetry::install::start(&state);
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            crate::app::discord_presence::start(&state);
            crate::input::start(&state, hwnd);
            crate::lighting::start(&state);
        }
        let telemetry = state.telemetry.read();
        record(
            "engines",
            "ready",
            if telemetry.engine_ready {
                "Hardware workers started · waiting for hardware and game feeds"
            } else {
                "Hardware workers started · telemetry unavailable on this platform"
            }
            .into(),
        );

        Ok(checks)
    })
    .await
    .map_err(|error| format!("Startup could not complete: {error}"))?
}

/// Newest first, including the drive going on now.
#[tauri::command]
pub fn get_drive_history(state: State<'_, Arc<AppState>>) -> Vec<crate::app::history::Drive> {
    state.drive_history.lock().drives()
}

/// Removes one drive, or all of them.
#[tauri::command]
pub fn get_drive_trace(
    state: State<'_, Arc<AppState>>,
    started: i64,
) -> Option<crate::app::history::Trace> {
    state.drive_history.lock().trace(started)
}

#[tauri::command]
pub fn remove_drive_history(state: State<'_, Arc<AppState>>, started: Option<i64>) {
    crate::app::history::remove(&state, started);
}

/// Keeps the drive history in step with the signed-in account.
#[tauri::command]
pub async fn sync_drive_history(
    state: State<'_, Arc<AppState>>,
    account: State<'_, crate::account::Account>,
) -> Result<(), String> {
    crate::app::history::sync(&state, &account).await
}
