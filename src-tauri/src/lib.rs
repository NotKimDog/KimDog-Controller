mod account;
mod commands;
mod devices;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod discord_presence;
mod game_config;
mod game_detection;
mod game_installations;
mod input;
mod lighting;
mod migration;
mod moza_presets;
mod onboarding;
mod preset_compatibility;
mod preset_import;
mod presets;
mod rgb;
mod settings_sync;
mod stalks;
mod state;
mod support;
mod telemetry;
mod updates;
mod wheelbase;
mod wheelbase_apply;

use state::AppState;
use std::sync::{atomic::Ordering, Arc};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

fn request_shutdown(app: &tauri::AppHandle, code: i32) {
    let _ = request_shutdown_with_update(app, code, None);
}

fn request_shutdown_with_update(
    app: &tauri::AppHandle,
    code: i32,
    update: Option<updates::Downloaded>,
) -> Result<(), String> {
    let state = app.state::<Arc<AppState>>().inner().clone();
    if state.rgb_stop.swap(true, Ordering::AcqRel) {
        return Err("KimDog Controller is already shutting down.".into());
    }

    let app = app.clone();
    let _ = app.emit_to(
        "main",
        "shutdown-progress",
        "Stopping lighting and releasing hardware…",
    );
    std::thread::spawn(move || {
        if state.runtime_started.load(Ordering::Acquire) {
            let devices = state.devices.read().clone();
            let mut store = state.presets.write();
            let games = store.running_games.clone();
            let mut remembered = store.preferences.clone();
            remembered.remember_active(&games, &devices);
            if remembered.manual_profile != store.preferences.manual_profile
                || remembered.manual_by_category != store.preferences.manual_by_category
            {
                if let Err(error) = store.change(|prefs| {
                    prefs.manual_profile = remembered.manual_profile;
                    prefs.manual_by_category = remembered.manual_by_category;
                    Ok(())
                }) {
                    tracing::warn!("Could not remember active presets: {error}");
                }
            }
        }
        let started = Instant::now();
        let boot = state.boot_gate.try_lock_for(Duration::from_secs(1));
        let workers_started = boot.is_none() || state.runtime_started.load(Ordering::Acquire);
        drop(boot);
        let released = || {
            !workers_started
                || (state.rgb_restored.load(Ordering::Acquire)
                    && state.ambient_stopped.load(Ordering::Acquire)
                    && state.input_stopped.load(Ordering::Acquire)
                    && state.wheelbase_stopped.load(Ordering::Acquire))
        };
        while !released() && started.elapsed() < Duration::from_secs(4) {
            std::thread::sleep(Duration::from_millis(25));
        }
        if let Some(update) = update {
            let result = if released() {
                updates::ensure_no_game(&state.documents).and_then(|()| update.install())
            } else {
                Err("Hardware cleanup timed out. The update was skipped.".into())
            };
            if let Err(error) = result {
                use tauri_plugin_dialog::DialogExt;
                tracing::warn!("Could not install update: {error}");
                app.dialog()
                    .message(error)
                    .title("Update skipped")
                    .blocking_show();
            }
        }
        let message = if released() {
            "Hardware connections released. Closing KimDog Controller…"
        } else {
            tracing::warn!("Timed out waiting for hardware shutdown");
            "Hardware cleanup timed out. Closing KimDog Controller…"
        };
        let _ = app.emit_to("main", "shutdown-progress", message);
        std::thread::sleep(Duration::from_millis(350));
        state.shutdown_complete.store(true, Ordering::Release);
        app.exit(code);
    });
    Ok(())
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    let show = MenuItem::with_id(
        app,
        "tray-show",
        "Show KimDog Controller",
        true,
        None::<&str>,
    )?;
    let hide = MenuItem::with_id(app, "tray-hide", "Hide to tray", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &hide, &quit])?;
    let mut tray = TrayIconBuilder::with_id("kimdog-controller")
        .menu(&menu)
        .tooltip("KimDog Controller")
        .show_menu_on_left_click(cfg!(target_os = "linux"))
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray-show" => show_main(app),
            "tray-hide" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kimdog_controller=info".into()),
        )
        .init();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main(app)
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(updates::Staging::default());
    #[cfg(windows)]
    let builder = builder
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_notification::init());

    builder
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::set_discord_page,
            account::account_profile,
            account::start_account_sign_in,
            account::poll_account_sign_in,
            account::sign_out_account,
            commands::get_lights_paused,
            commands::set_lights_paused,
            commands::get_windows_autostart,
            commands::set_windows_autostart,
            support::export_diagnostics,
            commands::get_navigation,
            commands::list_devices,
            commands::scan_devices,
            commands::get_lighting_status,
            commands::list_lighting_profiles,
            commands::set_active_profile,
            commands::set_wheel_leds_active,
            commands::preview_led_frame,
            commands::preview_solid_colour,
            commands::set_wheel_colour_preview,
            commands::get_telemetry_status,
            commands::install_game_telemetry,
            commands::get_game_config,
            commands::get_running_games,
            game_installations::scan_installed_games,
            game_installations::launch_installed_game,
            game_installations::pick_game_path,
            game_installations::clear_game_path,
            commands::get_live_game_telemetry,
            commands::get_active_game_preset,
            commands::get_input,
            commands::get_application_settings,
            commands::save_application_settings,
            commands::list_settings_backups,
            commands::create_settings_backup,
            commands::queue_settings_restore,
            commands::import_settings_backup,
            commands::get_stalks,
            commands::save_stalks,
            commands::reset_stalks,
            commands::save_input,
            commands::mirror_controller_buttons,
            commands::get_pedals,
            commands::get_handbrake,
            commands::save_handbrake,
            commands::get_shifter,
            commands::save_shifter,
            commands::save_virtual_pedals,
            commands::get_setup,
            commands::save_update_channel,
            updates::select_update,
            updates::signed_updates_enabled,
            updates::download_update,
            updates::install_update,
            commands::accept_warning,
            commands::finish_setup,
            commands::begin_runtime,
            commands::decline_warning,
            commands::get_rgb,
            commands::get_diagnostics,
            commands::list_rgb_profiles,
            commands::save_rgb_profile,
            commands::save_rgb,
            commands::preview_rgb,
            commands::get_presets,
            commands::get_wheelbase_settings,
            commands::get_wheelbase_apply_status,
            commands::save_wheelbase_settings,
            commands::save_ambient_preset,
            commands::set_follow_game,
            commands::save_preset,
            commands::delete_preset,
            commands::list_moza_bases,
            commands::get_moza_lighting_defaults,
            commands::import_moza_preset,
        ])
        .setup(|app| {
            if updates::signed_updates_enabled(app.handle().clone()) {
                app.handle()
                    .plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            let legacy = app.path().app_config_dir()?.join("active-lighting-profile");
            let documents = app
                .path()
                .document_dir()
                .or_else(|_| app.path().home_dir().map(|home| home.join("Documents")))?;
            let controller_folder = documents.join("KimDog Controller");
            let safe_mode = std::env::args_os().any(|arg| arg == "--safe-mode");
            if !safe_mode {
                if let Err(error) = settings_sync::restore_at_launch(&controller_folder) {
                    tracing::error!("Could not restore settings snapshot: {error}");
                }
            }
            let start_minimized = settings_sync::preferences(&controller_folder).start_minimized;
            let state = AppState::new(documents.clone(), legacy, safe_mode);
            for category in presets::Category::ALL {
                let folder = state.preset_folder.join(category.folder());
                if let Err(error) = std::fs::create_dir_all(folder) {
                    tracing::warn!("preset folder unavailable: {error}");
                }
            }
            if let Err(error) = game_config::ensure(&documents) {
                tracing::warn!("game configuration setup failed: {error}");
            }
            let can_minimize = state.onboarding.read().view().complete;
            let info = &state.info;
            let title = if safe_mode {
                format!("{} - Safe Mode", info.name)
            } else {
                format!("{} · {} · v{}", info.name, info.platform, info.version)
            };
            app.manage(state);
            app.manage(account::Account::new(
                app.path().app_local_data_dir()?.join("account.dpapi"),
            )?);
            if let Err(error) = setup_tray(app.handle()) {
                tracing::warn!("System tray unavailable: {error}");
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title(&title);
                #[cfg(any(windows, target_os = "linux"))]
                if let Err(error) = window.set_decorations(false) {
                    tracing::warn!("Could not activate custom window chrome: {error}");
                }
                if start_minimized && can_minimize && !safe_mode {
                    let _ = window.minimize();
                }
            }
            tracing::info!("KimDog Controller starting (Rust Early Access)");
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building KimDog Controller")
        .run(|app, event| {
            let Some(state) = app.try_state::<Arc<AppState>>() else {
                return;
            };
            if state.shutdown_complete.load(Ordering::Acquire) {
                return;
            }
            match event {
                RunEvent::WindowEvent {
                    label,
                    event: WindowEvent::CloseRequested { api, .. },
                    ..
                } if label == "main" => {
                    let _boot = state.boot_gate.try_lock();
                    if state.runtime_started.load(Ordering::Acquire) || _boot.is_none() {
                        api.prevent_close();
                        request_shutdown(app, 0);
                    } else {
                        state.rgb_stop.store(true, Ordering::Release);
                    }
                }
                RunEvent::ExitRequested { api, code, .. } => {
                    if state.runtime_started.load(Ordering::Acquire) {
                        api.prevent_exit();
                        request_shutdown(app, code.unwrap_or(0));
                    }
                }
                _ => {}
            }
        });
}
