mod account;
mod app;
mod commands;
mod devices;
mod games;
mod input;
mod lighting;
mod presets;
mod state;
mod telemetry;
mod web_server;
mod wheelbase;

use state::AppState;
use std::sync::{atomic::Ordering, Arc};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

/// A thread with a name, so that one using the processor can be told from the rest.
pub(crate) fn spawn_named<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> std::thread::JoinHandle<T> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(work)
        .expect("Windows could not start a thread")
}

/// Set when the app should open again once it has shut down.
static RESTART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Closes cleanly, handing the hardware back, then opens again.
#[tauri::command]
fn restart_app(app: tauri::AppHandle) {
    RESTART.store(true, Ordering::Release);
    request_shutdown(&app, 0);
}

/// What has been let go of so far, for the shutting down screen.
#[derive(Clone, Default, PartialEq, serde::Serialize)]
struct ShutdownProgress {
    settings: bool,
    lighting: bool,
    ambient: bool,
    input: bool,
    base: bool,
    /// The waiting is over, whether or not everything answered.
    finished: bool,
}

fn request_shutdown(app: &tauri::AppHandle, code: i32) {
    let _ = request_shutdown_with_update(app, code, None);
}

fn request_shutdown_with_update(
    app: &tauri::AppHandle,
    code: i32,
    update: Option<app::updates::Downloaded>,
) -> Result<(), String> {
    let state = app.state::<Arc<AppState>>().inner().clone();
    if state.rgb_stop.swap(true, Ordering::AcqRel) {
        return Err("KimDog Controller is already shutting down.".into());
    }

    let app = app.clone();
    let _ = app.emit_to("main", "shutdown-progress", ShutdownProgress::default());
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
        let progress = |finished| {
            let done = |flag: &std::sync::atomic::AtomicBool| {
                !workers_started || flag.load(Ordering::Acquire)
            };
            ShutdownProgress {
                settings: true,
                lighting: done(&state.rgb_restored),
                ambient: done(&state.ambient_stopped),
                input: done(&state.input_stopped),
                base: done(&state.wheelbase_stopped),
                finished,
            }
        };
        let released = || {
            let now = progress(false);
            now.lighting && now.ambient && now.input && now.base
        };
        let mut shown = ShutdownProgress::default();
        loop {
            let now = progress(false);
            if now != shown {
                let _ = app.emit_to("main", "shutdown-progress", now.clone());
                shown = now;
            }
            if released() || started.elapsed() >= Duration::from_secs(4) {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        if let Some(update) = update {
            let result = if released() {
                app::updates::ensure_no_game(&state.documents).and_then(|()| update.install())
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
        if !released() {
            tracing::warn!("Timed out waiting for hardware shutdown");
        }
        let _ = app.emit_to("main", "shutdown-progress", progress(true));
        // Long enough to read, unless there is no window on screen to read it from.
        let visible = app
            .get_webview_window("main")
            .is_some_and(|window| window.is_visible().unwrap_or(false));
        std::thread::sleep(Duration::from_millis(if visible { 800 } else { 50 }));
        state.shutdown_complete.store(true, Ordering::Release);
        if RESTART.load(Ordering::Acquire) {
            app.request_restart();
        } else {
            app.exit(code);
        }
    });
    Ok(())
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // Coming back from the tray starts on Home; a window that was only
        // behind others or minimised stays where it was.
        if matches!(window.is_visible(), Ok(false)) {
            let _ = app.emit_to("main", "open-home", ());
        }
        let _ = app.emit_to("main", "window-hidden", false);
        // Restore before showing: a shown, still minimised window would go
        // straight back to the tray.
        let _ = window.unminimize();
        let _ = window.show();
        app::window::bring_into_view(&window);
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
                    let _ = app.emit_to("main", "window-hidden", true);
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
    // Before the single-instance check, which would otherwise turn the new copy away.
    #[cfg(windows)]
    if app::admin::relaunch_if_wanted() {
        return;
    }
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
        .register_asynchronous_uri_scheme_protocol("art", |context, request, responder| {
            let handle = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder.respond(app::artwork::serve(&handle, request.uri().path()).await);
            });
        })
        .manage(app::updates::Staging::default());
    #[cfg(windows)]
    let builder = builder
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_notification::init());

    builder
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::set_discord_page,
            account::account_profile,
            web_server::control::get_device_control,
            web_server::control::get_pairing_qr,
            web_server::control::remove_control_device,
            web_server::control::set_device_control,
            web_server::control::forget_control_devices,
            account::start_account_sign_in,
            account::poll_account_sign_in,
            account::sign_out_account,
            presets::import::restore_presets,
            input::haptics::get_haptics,
            devices::wheels::get_wheel_controls,
            devices::wheels::set_wheel_control,
            devices::wheels::test_rev_lights,
            input::haptics::set_haptics,
            input::haptics::test_haptic,
            account::share::get_share_info,
            account::share::list_shareable_presets,
            account::share::export_setup,
            account::share::open_setup,
            account::share::save_setup_online,
            account::share::open_shared_setup,
            account::share::apply_setup,
            commands::get_lights_paused,
            commands::set_lights_paused,
            commands::get_windows_autostart,
            commands::set_windows_autostart,
            app::support::export_diagnostics,
            commands::get_navigation,
            commands::get_drive_history,
            commands::get_drive_trace,
            commands::remove_drive_history,
            commands::sync_drive_history,
            commands::list_devices,
            commands::pedals_only_bases,
            commands::set_pedals_only,
            commands::get_device_details,
            commands::get_device_inputs,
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
            commands::update_game_list,
            commands::get_running_games,
            games::installations::scan_installed_games,
            games::installations::launch_installed_game,
            games::installations::pick_game_path,
            games::installations::clear_game_path,
            commands::get_live_game_telemetry,
            commands::get_active_game_preset,
            commands::get_input,
            commands::get_application_settings,
            commands::save_application_settings,
            commands::get_units,
            commands::save_units,
            commands::get_run_as_admin,
            commands::set_run_as_admin,
            commands::get_game_keys,
            commands::choose_game_folder,
            commands::choose_game_profile,
            commands::get_profile_picture,
            commands::forget_game_folder,
            commands::get_tablet_dashboards,
            commands::save_tablet_dashboards,
            commands::list_settings_backups,
            commands::sync_settings,
            account::cloud_sync::cloud_sync,
            app::services::check_services,
            commands::create_settings_backup,
            commands::queue_settings_restore,
            commands::import_settings_backup,
            commands::get_stalks,
            commands::save_stalks,
            commands::reset_stalks,
            commands::save_input,
            commands::mirror_controller_buttons,
            commands::get_pedals,
            commands::get_input_alerts,
            commands::get_handbrake,
            commands::save_handbrake,
            commands::get_shifter,
            commands::save_shifter,
            commands::save_virtual_pedals,
            commands::get_setup,
            commands::save_update_channel,
            app::updates::select_update,
            app::updates::signed_updates_enabled,
            app::updates::download_update,
            app::updates::install_update,
            commands::accept_warning,
            commands::finish_setup,
            commands::begin_runtime,
            commands::decline_warning,
            commands::get_rgb,
            commands::get_wheel_buttons,
            commands::save_wheel_buttons,
            commands::get_diagnostics,
            commands::list_rgb_profiles,
            commands::save_rgb_profile,
            commands::save_rgb,
            commands::show_on_lights,
            commands::get_room_lights,
            commands::get_portable_devices,
            commands::get_peripherals,
            commands::get_visitors,
            commands::get_dashboard_address,
            commands::name_room_light,
            commands::move_room_light,
            commands::identify_room_light,
            commands::get_rgb_bridge,
            commands::set_rgb_bridge,
            commands::find_rgb_bridge,
            commands::scan_rgb_bridge,
            commands::use_rgb_bridge_light,
            commands::preview_rgb,
            commands::preview_buttons,
            commands::test_button_rpm,
            commands::show_on_wheel,
            commands::preview_effect_buttons,
            commands::get_device_pictures,
            commands::get_device_art,
            commands::get_wheel_settings,
            commands::get_wheel_choices,
            commands::set_wheel_model,
            commands::set_wheel_setting,
            commands::driving,
            commands::get_rgb_options,
            commands::get_presets,
            commands::get_wheelbase_settings,
            commands::get_wheelbase_apply_status,
            commands::save_wheelbase_settings,
            commands::rename_preset,
            wheelbase::apply::center_wheelbase,
            wheelbase::apply::restart_wheelbase,
            wheelbase::apply::set_wheelbase_live,
            wheelbase::apply::read_wheelbase_live,
            commands::get_base_health,
            commands::pit_house_open,
            app::crashes::crash_report,
            app::requirements::check_requirements,
            app::requirements::install_vjoy,
            app::requirements::remove_old_vjoy,
            app::requirements::set_up_vjoy_device,
            app::requirements::restart_windows,
            restart_app,
            devices::bluetooth::get_base_bluetooth_name,
            devices::settings::read_device_settings,
            devices::settings::write_device_setting,
            devices::settings::calibrate_device,
            devices::settings::preview_startup_tune,
            app::themes::get_themes,
            app::themes::save_themes,
            commands::save_ambient_preset,
            commands::set_follow_game,
            commands::get_telemetry_forwards,
            commands::set_telemetry_forwards,
            commands::set_favourite_presets,
            commands::set_preset_games,
            commands::save_preset,
            commands::delete_preset,
            commands::list_moza_bases,
            commands::get_moza_lighting_defaults,
            commands::import_moza_preset,
        ])
        .setup(|app| {
            if app::updates::signed_updates_enabled(app.handle().clone()) {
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
                if let Err(error) = account::settings_sync::restore_at_launch(&controller_folder) {
                    tracing::error!("Could not restore settings snapshot: {error}");
                }
            }
            let start_minimized =
                account::settings_sync::preferences(&controller_folder).start_minimized;
            let state = AppState::new(documents.clone(), legacy, safe_mode);
            games::game_keys::start(
                documents.clone(),
                app.path().app_local_data_dir()?.join("game-profiles.json"),
            );
            for category in presets::Category::ALL {
                let folder = state.preset_folder.join(category.folder());
                if let Err(error) = std::fs::create_dir_all(folder) {
                    tracing::warn!("preset folder unavailable: {error}");
                }
            }
            if let Err(error) = games::config::ensure(&documents) {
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
            devices::pedal_bases::load(
                app.path()
                    .app_local_data_dir()?
                    .join("pedals-only-bases.json"),
            );
            app.state::<Arc<AppState>>()
                .rgb_bridge
                .write()
                .load(app.path().app_local_data_dir()?.join("rgb-bridge.json"));
            let account =
                account::Account::new(app.path().app_local_data_dir()?.join("account.dpapi"))?;
            app.manage(account.clone());
            app::steps::start(
                app.handle().clone(),
                app.path().app_local_data_dir()?.join("freezes.log"),
            );
            app::presence::start(
                app.path().app_local_data_dir()?.join("install-id"),
                app.state::<Arc<AppState>>().inner().clone(),
                account.clone(),
            );
            let control = web_server::control::Control::new(
                app.path().app_local_data_dir()?.join("device-control.json"),
            );
            app.manage(control.clone());
            let window = app.handle().clone();
            control.on_change(move || {
                let _ = tauri::Emitter::emit(&window, "settings-changed", ());
            });
            if let Err(error) = web_server::start(
                app.state::<Arc<AppState>>().inner().clone(),
                account,
                control,
            ) {
                tracing::warn!("Telemetry web server unavailable: {error}");
            }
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
                } else {
                    app::window::bring_into_view(&window);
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
                // Windows reports minimising as a resize.
                RunEvent::WindowEvent {
                    label,
                    event: WindowEvent::Resized(_),
                    ..
                } if label == "main" => {
                    if let Some(window) = app.get_webview_window("main") {
                        if matches!(window.is_minimized(), Ok(true))
                            && matches!(window.is_visible(), Ok(true))
                            && app.tray_by_id("kimdog-controller").is_some()
                            && account::settings_sync::preferences(
                                &state.documents.join("KimDog Controller"),
                            )
                            .minimize_to_tray
                        {
                            let _ = window.hide();
                            let _ = app.emit_to("main", "window-hidden", true);
                        }
                    }
                }
                RunEvent::WindowEvent {
                    label,
                    event: WindowEvent::CloseRequested { api, .. },
                    ..
                } if label == "main" => {
                    // Only hide when the tray exists, or the window could not come back.
                    if app.tray_by_id("kimdog-controller").is_some()
                        && account::settings_sync::preferences(
                            &state.documents.join("KimDog Controller"),
                        )
                        .close_to_tray
                    {
                        if let Some(window) = app.get_webview_window("main") {
                            api.prevent_close();
                            let _ = window.hide();
                            let _ = app.emit_to("main", "window-hidden", true);
                            return;
                        }
                    }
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
