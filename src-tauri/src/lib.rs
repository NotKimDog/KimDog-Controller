mod commands;
mod devices;
mod game_config;
mod game_detection;
mod input;
mod lighting;
mod migration;
mod moza_presets;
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
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kimdog_controller=info".into()),
        )
        .init();

    tauri::Builder::default()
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
            commands::learn_input,
            commands::get_rgb,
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
            game_detection::start(&state, documents);
            preset_import::start(&state);
            wheelbase_apply::start(&state);
            telemetry::start(&state);
            #[cfg(windows)]
            let hwnd = app
                .get_webview_window("main")
                .and_then(|window| window.hwnd().ok())
                .map_or(0, |hwnd| hwnd.0 as isize);
            #[cfg(not(windows))]
            let hwnd = 0;
            input::start(&state, hwnd);
            rgb::start(&state);
            app.manage(state);
            if start_minimized {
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
            if let tauri::RunEvent::Exit = event {
                use std::sync::atomic::Ordering;
                let state = app.state::<Arc<AppState>>();
                state.rgb_stop.store(true, Ordering::Release);
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
                while !state.rgb_restored.load(Ordering::Acquire)
                    && std::time::Instant::now() < deadline
                {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }
        });
}
