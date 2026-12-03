mod commands;
mod devices;
mod game_config;
mod game_detection;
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
mod telemetry;
mod wheelbase;
mod wheelbase_apply;

use state::AppState;
use std::sync::{atomic::Ordering, Arc};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

fn request_shutdown(app: &tauri::AppHandle, code: i32) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    if state.rgb_stop.swap(true, Ordering::AcqRel) {
        return;
    }

    let app = app.clone();
    let _ = app.emit_to(
        "main",
        "shutdown-progress",
        "Stopping lighting and releasing hardware…",
    );
    std::thread::spawn(move || {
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
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kimdog_controller=info".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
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
            commands::save_virtual_pedals,
            commands::get_setup,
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
            let legacy = app.path().app_config_dir()?.join("active-lighting-profile");
            let documents = app
                .path()
                .document_dir()
                .or_else(|_| app.path().home_dir().map(|home| home.join("Documents")))?;
            let controller_folder = documents.join("KimDog Controller");
            if let Err(error) = settings_sync::restore_at_launch(&controller_folder) {
                tracing::error!("Could not restore settings snapshot: {error}");
            }
            let start_minimized = settings_sync::preferences(&controller_folder).start_minimized;
            let state = AppState::new(documents.clone(), legacy);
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
            app.manage(state);
            if start_minimized && can_minimize {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.minimize();
                }
            }
            tracing::info!("KimDog Controller starting (Rust Early Access)");
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building KimDog Controller")
        .run(|app, event| {
            let state = app.state::<Arc<AppState>>();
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
