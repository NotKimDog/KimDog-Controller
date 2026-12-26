use crate::devices::{self, DeviceSummary, LedState};
use crate::lighting::{LightingProfile, LightingStatus};
use crate::state::{AppInfo, AppState, NavItem};
use crate::telemetry::TelemetryStatus;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn set_discord_page(state: State<'_, Arc<AppState>>, page: String) {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        *state.discord_activity.write() = crate::discord_presence::page_activity(&page);
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let _ = (state, page);
}

#[tauri::command]
pub fn get_app_info(state: State<'_, Arc<AppState>>) -> AppInfo {
    state.info.clone()
}

#[tauri::command]
pub fn get_lights_paused(state: State<'_, Arc<AppState>>) -> bool {
    state
        .lights_paused
        .load(std::sync::atomic::Ordering::Acquire)
}

#[tauri::command]
pub fn set_lights_paused(state: State<'_, Arc<AppState>>, paused: bool) -> Result<bool, String> {
    state.onboarding.read().require_complete()?;
    state
        .lights_paused
        .store(paused, std::sync::atomic::Ordering::Release);
    if paused {
        *state.wheel_colour_preview.write() = None;
    }
    Ok(paused)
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
            label: "Button map".into(),
            icon: "edit".into(),
            section: Some("configuration".into()),
        },
        NavItem {
            id: "share".into(),
            label: "Share setup".into(),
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
            id: "telemetry-guide".into(),
            label: "Telemetry Guide".into(),
            icon: "games".into(),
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
            name: format!("MOZA {rim} Wheel"),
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
        crate::wheelbase_apply::pit_house_running(&mut sysinfo::System::new())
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
        with_rim(&state, devices)
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_lighting_status(state: State<'_, Arc<AppState>>) -> LightingStatus {
    state.lighting_status()
}

#[tauri::command]
pub fn list_lighting_profiles(state: State<'_, Arc<AppState>>) -> Vec<ProfileView> {
    let devices = state.devices.read();
    profile_views(&state.presets.read().preferences, &devices)
        .into_iter()
        .filter(|profile| profile.category == crate::presets::Category::SteeringWheel)
        .collect()
}

#[tauri::command]
pub fn set_active_profile(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<LightingStatus, String> {
    let devices = state.devices.read().clone();
    state.presets.write().change(|preferences| {
        if !preferences.is_available(&profile_id, &devices) {
            return Err("This preset requires compatible connected hardware.".into());
        }
        preferences.select_manual(profile_id);
        Ok(())
    })?;
    Ok(state.lighting_status())
}

#[tauri::command]
pub fn set_wheel_leds_active(state: State<'_, Arc<AppState>>, active: bool) -> LightingStatus {
    let mut lighting = state.lighting.write();
    lighting.wheel_leds_active = active;
    lighting.clone()
}

#[tauri::command]
pub fn preview_led_frame(leds: Vec<LedState>) -> Vec<u8> {
    devices::build_led_frame(&leds)
}

#[tauri::command]
pub fn set_wheel_colour_preview(
    state: State<'_, Arc<AppState>>,
    colour: Option<[u8; 3]>,
) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    if colour.is_some() && state.lights_paused.load(Ordering::Acquire) {
        return Err("Resume lights before previewing on the wheel.".into());
    }
    if colour.is_some()
        && (!state.wheel_serial_open.load(Ordering::Acquire)
            || state.rgb_stop.load(Ordering::Acquire))
    {
        return Err("Enable wheel RGB and wait for the wheel to connect before previewing.".into());
    }
    *state.wheel_colour_preview.write() = colour.map(|rgb| {
        (
            rgb,
            std::time::Instant::now() + std::time::Duration::from_secs(5),
        )
    });
    Ok(())
}

/// Button colours stored on the attached wheel, or null if it has none to set.
#[tauri::command]
pub async fn get_wheel_buttons(
    state: State<'_, Arc<AppState>>,
) -> Result<Option<crate::rgb::buttons::Buttons>, String> {
    if state.info.safe_mode {
        return Err("Hardware is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::rgb::buttons::load(&state))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_wheel_buttons(
    state: State<'_, Arc<AppState>>,
    colours: Vec<String>,
    brightness: u8,
) -> Result<crate::rgb::buttons::Buttons, String> {
    if state.info.safe_mode {
        return Err("Hardware is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::rgb::buttons::save(&state, &colours, brightness)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn preview_solid_colour(r: u8, g: u8, b: u8) -> Vec<u8> {
    devices::solid_colour_frame(r, g, b)
}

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

fn is_summary_telemetry_channel(key: &str) -> bool {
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
pub struct RgbView {
    settings: crate::rgb::Settings,
    effects: &'static [&'static str],
    startup: &'static [&'static str],
    status: String,
    wheel_connected: bool,
    wheel_preview_active: bool,
}
#[derive(serde::Serialize)]
pub struct Diagnostics {
    telemetry: TelemetryStatus,
    devices: Vec<DeviceSummary>,
    running_games: Vec<String>,
    active_presets: std::collections::BTreeMap<crate::presets::Category, String>,
    wheelbase: crate::wheelbase_apply::Status,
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
    crate::support::remember_errors(&state);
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
pub fn get_rgb(state: State<'_, Arc<AppState>>, ambient: bool) -> RgbView {
    let rgb = state.rgb.read();
    let channel = if ambient { &rgb.ambient } else { &rgb.wheel };
    RgbView {
        settings: channel.settings.clone(),
        effects: crate::rgb::EFFECTS,
        startup: crate::rgb::STARTUP,
        status: channel.status.clone(),
        wheel_connected: channel.settings.enabled
            && state
                .wheel_serial_open
                .load(std::sync::atomic::Ordering::Acquire),
        wheel_preview_active: state
            .wheel_colour_preview
            .read()
            .is_some_and(|(_, until)| std::time::Instant::now() < until),
    }
}
#[tauri::command]
pub fn save_rgb(
    state: State<'_, Arc<AppState>>,
    ambient: bool,
    settings: crate::rgb::Settings,
    replay: bool,
) -> Result<(), String> {
    let synchronized = ambient && replay && settings.synchronize_startup;
    let mut rgb = state.rgb.write();
    rgb.channel(ambient).save(settings, replay)?;
    if synchronized && rgb.wheel.settings.enabled {
        let now = std::time::Instant::now();
        rgb.wheel.boot = Some(now);
        rgb.ambient.boot = Some(
            now + std::time::Duration::from_secs_f64(crate::rgb::effects::startup_duration(
                &rgb.wheel.settings,
            )),
        );
    }
    Ok(())
}
/// The buttons as one telemetry effect would light them, for its preview.
#[tauri::command]
pub fn preview_effect_buttons(
    rule: crate::rgb::alerts::Rule,
    seconds: f64,
    count: usize,
) -> Vec<[u8; 3]> {
    let pixel = crate::rgb::alerts::flat(&rule, seconds.clamp(0.0, 86400.0), 1.);
    vec![pixel; count.min(32)]
}

/// Shows an open menu's frame on the wheel without saving anything.
#[tauri::command]
pub fn show_on_wheel(
    state: State<'_, Arc<AppState>>,
    rim: Option<Vec<[u8; 3]>>,
    buttons: Option<Vec<[u8; 3]>>,
) -> Result<(), String> {
    if [&rim, &buttons]
        .iter()
        .any(|frame| frame.as_ref().is_some_and(|pixels| pixels.len() > 32))
    {
        return Err("That is more lights than a wheel has.".into());
    }
    if !state.rgb.read().wheel.settings.enabled {
        return Err("Turn on “Send to wheel” and save to see it on the wheel.".into());
    }
    if state
        .lights_paused
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return Err("The lights are stopped. Press Start lights to see it on the wheel.".into());
    }
    let now = std::time::Instant::now();
    let mut trial = state.light_trial.write();
    trial.rim = rim.map(|pixels| (pixels, now));
    trial.buttons = buttons.map(|pixels| (pixels, now));
    Ok(())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn preview_rgb(
    settings: crate::rgb::Settings,
    seconds: f64,
    boot: bool,
    count: usize,
    ambient: bool,
    preview_rpm: Option<u32>,
    preview_signal: Option<String>,
    preview_effect: Option<String>,
) -> Vec<[u8; 3]> {
    let elapsed = seconds.clamp(0.0, 86400.0);
    let mut settings = settings;
    let mut telemetry = preview_rpm.map(|rpm| {
        let mut sample = crate::telemetry::TelemetryStatus::default_status();
        sample.connected = true;
        sample.rpm = Some(rpm.min(50_000));
        sample.max_rpm = Some(settings.max_rpm);
        sample
    });
    // Indicator lamps blinking once a second, without a game.
    if let Some(side) = preview_signal {
        let sample =
            telemetry.get_or_insert_with(crate::telemetry::TelemetryStatus::default_status);
        sample.connected = true;
        let lit = elapsed.rem_euclid(1.0) < 0.5;
        let (left, right) = (side != "right", side != "left");
        sample.turns = Some((left, right));
        sample.left = left && lit;
        sample.right = right && lit;
        settings.telemetry = true;
        settings.indicators = true;
    }
    // One telemetry effect on its own, as if the thing were happening.
    if let Some(rule) = preview_effect.and_then(|effect| {
        settings
            .telemetry_effects
            .iter()
            .find(|rule| rule.effect == effect)
            .cloned()
    }) {
        let sweep = (elapsed % 3.0) / 3.0;
        let mut sample = crate::telemetry::TelemetryStatus::default_status();
        sample.connected = true;
        sample.gear = Some(1);
        sample.max_rpm = Some(settings.max_rpm);
        sample.rpm = Some(settings.idle_rpm + (f64::from(settings.max_rpm) * sweep) as u32);
        sample.left = true;
        sample.right = true;
        let brightness = f64::from(settings.brightness) / 100.0;
        // Only what this effect itself lights: no made-up revs or signals under it.
        if !rule.on_leds() {
            return vec![[0; 3]; count.clamp(1, 32)];
        }
        return crate::rgb::alerts::bar(&rule, &sample, elapsed, brightness, count.clamp(1, 32));
    }
    let boot_time = boot.then_some(elapsed);
    if ambient {
        crate::rgb::effects::render(&settings, elapsed, boot_time, telemetry.as_ref(), count)
    } else {
        crate::rgb::effects::render_wheel(&settings, elapsed, boot_time, telemetry.as_ref())
    }
}

#[tauri::command]
pub fn preview_buttons(
    settings: crate::rgb::Settings,
    seconds: f64,
    colours: Vec<String>,
    boot: Option<bool>,
) -> Vec<[u8; 3]> {
    let stored = crate::rgb::buttons::pixels(&colours);
    let elapsed = seconds.clamp(0.0, 86400.0);
    if boot == Some(true) {
        return crate::rgb::effects::render_button_startup(&settings, stored.len(), elapsed)
            .unwrap_or(stored);
    }
    // The RPM fill has nothing to show without revs.
    let mut sample = crate::rgb::effects::rev_sweep(&settings, elapsed);
    sample.connected = settings.button_effect == "RPM fill";
    let mut settings = settings;
    settings.telemetry = true;
    settings.button_redline = false;
    settings.telemetry_effects.clear();
    crate::rgb::effects::render_buttons(&settings, &stored, elapsed, Some(&sample))
        .unwrap_or(stored)
}

/// Plays the RPM fill on the wheel's buttons for a few seconds with made-up revs.
#[tauri::command]
pub fn test_button_rpm(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if !state.rgb.read().wheel.settings.enabled {
        return Err("Turn on “Send to wheel” and save first.".into());
    }
    *state.button_test.write() = Some(std::time::Instant::now());
    Ok(())
}

#[tauri::command]
pub async fn get_device_art(name: String) -> Result<Option<crate::pithouse::Art>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::pithouse::art(&name))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_device_pictures(
    names: Vec<String>,
) -> Result<std::collections::HashMap<String, crate::pithouse::Picture>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::pithouse::pictures(&names))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_wheel_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<crate::rgb::wheel_settings::Wheel, String> {
    if state.info.safe_mode {
        return Err("Hardware is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::rgb::wheel_settings::load(&state))
        .await
        .map_err(|error| error.to_string())?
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
        crate::rgb::wheel_settings::save(&state, &key, value)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(serde::Serialize)]
pub struct EffectInfo {
    rule: crate::rgb::alerts::Rule,
    games: &'static str,
    /// What the running game reports for this effect, if it reports it.
    live: Option<bool>,
    /// The games that send it.
    played: Vec<String>,
}

#[derive(serde::Serialize)]
pub struct RgbOptions {
    games: Vec<String>,
    indicators: &'static [&'static str],
    limiters: &'static [&'static str],
    buttons: &'static [&'static str],
    random_effects: &'static [&'static str],
    random_buttons: &'static [&'static str],
    patterns: &'static [&'static str],
    targets: &'static [&'static str],
    effects: Vec<EffectInfo>,
}

#[derive(serde::Serialize)]
pub struct Driving {
    game: Option<String>,
    /// As the truck's own effects are saved.
    truck: Option<String>,
}

/// What is being played right now, for the effects menu to follow.
#[tauri::command]
pub fn driving(state: State<'_, Arc<AppState>>) -> Driving {
    let telemetry = state.telemetry.read();
    Driving {
        game: telemetry.active_game.clone(),
        truck: telemetry
            .connected
            .then(|| crate::rgb::alerts::truck_key(&telemetry))
            .flatten(),
    }
}

#[tauri::command]
pub fn get_rgb_options(state: State<'_, Arc<AppState>>) -> RgbOptions {
    let telemetry = state.telemetry.read().clone();
    let all: Vec<String> = crate::telemetry::supported_games()
        .into_iter()
        .map(|game| game.name)
        .collect();
    RgbOptions {
        indicators: &crate::rgb::indicators::NAMES,
        limiters: &crate::rgb::effects::LIMITER_STYLES,
        buttons: &crate::rgb::effects::BUTTON_EFFECTS,
        random_effects: &crate::rgb::effects::RANDOM_EFFECTS,
        random_buttons: &crate::rgb::effects::RANDOM_BUTTONS,
        patterns: &crate::rgb::alerts::PATTERNS,
        targets: &crate::rgb::alerts::TARGETS,
        effects: crate::rgb::alerts::EFFECTS
            .iter()
            .map(|&(name, games)| {
                let rule = crate::rgb::alerts::Rule::named(name);
                let live = telemetry
                    .connected
                    .then(|| crate::rgb::alerts::signal(&rule, &telemetry))
                    .flatten();
                let played = all
                    .iter()
                    .filter(|game| crate::rgb::alerts::applies(name, game))
                    .cloned()
                    .collect();
                EffectInfo {
                    rule,
                    games,
                    live,
                    played,
                }
            })
            .collect(),
        games: all.clone(),
    }
}

#[tauri::command]
pub fn get_game_config(
    state: State<'_, Arc<AppState>>,
) -> Result<crate::game_config::GameConfigView, String> {
    let mut config = crate::game_config::read(&state.documents)?;
    // Listed once, as Assetto Corsa.
    config
        .games
        .retain(|game| game.name.trim() != crate::game_config::CONTENT_MANAGER_NAME);
    Ok(config)
}

#[derive(serde::Serialize)]
pub struct ProfileView {
    id: String,
    name: String,
    author: Option<String>,
    /// Made by this user rather than shipped by MOZA.
    own: bool,
    description: String,
    rpm_enabled: bool,
    flags_enabled: bool,
    brightness: u8,
    colour: String,
    games: Vec<String>,
    /// Pit House's tags, which name the games a preset was tuned for.
    tags: Vec<String>,
    category: crate::presets::Category,
    automatic_import: bool,
    ambient: Option<crate::lighting::AmbientSettings>,
    moza: Option<MozaSummary>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MozaSummary {
    id: String,
    name: String,
    device_type: String,
    devices: Vec<String>,
}

fn is_own(profile: &LightingProfile) -> bool {
    !matches!(profile.id.as_str(), "default" | "race" | "night" | "off")
        && (!profile.automatic_import
            || profile
                .moza
                .as_ref()
                .is_some_and(|preset| preset.unofficial()))
}

/// A name someone typed, or nothing.
fn author_name(author: Option<String>) -> Option<String> {
    let author: String = author?.trim().chars().take(64).collect();
    (!author.is_empty()).then_some(author)
}

#[tauri::command]
pub fn rename_preset(
    state: State<'_, Arc<AppState>>,
    id: String,
    name: String,
    author: Option<String>,
) -> Result<(), String> {
    let name: String = name.trim().chars().take(128).collect();
    if name.is_empty() {
        return Err("Give the preset a name.".into());
    }
    state.presets.write().change(|preferences| {
        let profile = preferences
            .custom_profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or("Only saved presets can be renamed.")?;
        profile.name = name;
        profile.author = author_name(author);
        Ok(())
    })
}

fn profile_views(
    preferences: &crate::presets::Preferences,
    devices: &[DeviceSummary],
) -> Vec<ProfileView> {
    crate::lighting::default_profiles()
        .iter()
        .chain(&preferences.custom_profiles)
        .filter(|profile| crate::preset_compatibility::matches(profile, devices))
        .map(|profile| ProfileView {
            id: profile.id.clone(),
            name: profile.name.clone(),
            author: profile.author.clone(),
            own: is_own(profile),
            description: profile.description.clone(),
            rpm_enabled: profile.rpm_enabled,
            flags_enabled: profile.flags_enabled,
            brightness: profile.brightness,
            colour: profile.colour.clone(),
            games: profile.games.clone(),
            tags: profile
                .moza
                .as_ref()
                .map(|preset| preset.tags())
                .unwrap_or_default(),
            category: profile.category,
            automatic_import: profile.automatic_import,
            ambient: profile.ambient.clone(),
            moza: profile.moza.as_ref().map(|preset| MozaSummary {
                id: preset.id.clone(),
                name: preset.name.clone(),
                device_type: preset.device_type.clone(),
                devices: preset.devices.clone(),
            }),
        })
        .collect()
}

#[derive(serde::Serialize)]
pub struct PresetsView {
    profiles: Vec<ProfileView>,
    manual_profile: String,
    manual_by_category: std::collections::BTreeMap<crate::presets::Category, String>,
    active_by_category: std::collections::BTreeMap<crate::presets::Category, String>,
    effective_profile: String,
    running_games: Vec<String>,
    follow_game: bool,
    assignments_by_category: std::collections::BTreeMap<
        crate::presets::Category,
        std::collections::BTreeMap<String, String>,
    >,
    error: Option<String>,
    folder: std::path::PathBuf,
    /// Imported presets that were deleted and can be restored.
    deleted: usize,
    /// The wheel base preset Follow game is holding, while a game runs.
    followed: Option<crate::presets::Followed>,
}

#[tauri::command]
pub fn get_presets(state: State<'_, Arc<AppState>>, device_id: Option<String>) -> PresetsView {
    let connected = state.devices.read();
    let scoped: Vec<_>;
    let devices = if let Some(id) = device_id {
        scoped = connected
            .iter()
            .filter(|device| device.id == id && device.connected)
            .cloned()
            .collect();
        &scoped
    } else {
        &connected
    };
    let store = state.presets.read();
    PresetsView {
        profiles: profile_views(&store.preferences, devices),
        manual_profile: store.preferences.manual_profile.clone(),
        manual_by_category: store.preferences.manual_by_category.clone(),
        active_by_category: crate::presets::Category::ALL
            .into_iter()
            .filter_map(|category| {
                store
                    .preferences
                    .effective_for(category, &store.running_games, devices)
                    .map(|id| (category, id))
            })
            .collect(),
        effective_profile: store
            .preferences
            .effective_profile(&store.running_games, devices),
        running_games: store.running_games.clone(),
        follow_game: store.preferences.follow_game,
        assignments_by_category: store.preferences.game_defaults(),
        error: store.error(),
        folder: state.preset_folder.clone(),
        deleted: store.preferences.hidden_imports.len(),
        followed: store.preferences.followed(
            crate::presets::Category::Wheelbase,
            &store.running_games,
            devices,
        ),
    }
}

#[tauri::command]
pub fn set_favourite_presets(
    state: State<'_, Arc<AppState>>,
    names: std::collections::BTreeSet<String>,
) -> Result<(), String> {
    if state.presets.read().preferences.favourites == names {
        return Ok(());
    }
    state.presets.write().change(|preferences| {
        preferences.favourites = names;
        Ok(())
    })
}

/// The games a wheel base preset is bound to. A game has one preset, so binding
/// it here takes it from whichever held it.
#[tauri::command]
pub fn set_preset_games(
    state: State<'_, Arc<AppState>>,
    id: String,
    games: Vec<String>,
) -> Result<(), String> {
    state.presets.write().change(|preferences| {
        let category = preferences
            .custom_profiles
            .iter()
            .find(|profile| profile.id == id)
            .ok_or("Only saved presets can be bound to a game.")?
            .category;
        preferences.clear_game_defaults_for(&id);
        for game in games {
            preferences.set_game_default(category, game, id.clone());
        }
        Ok(())
    })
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

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetDraft {
    id: Option<String>,
    name: String,
    notes: String,
    brightness: u8,
    colour: String,
    rpm_enabled: bool,
    flags_enabled: bool,
    games: Vec<String>,
    game_default: bool,
    moza_id: Option<String>,
    #[serde(default)]
    category: crate::presets::Category,
    ambient: Option<crate::lighting::AmbientSettings>,
}

#[tauri::command]
pub fn save_preset(state: State<'_, Arc<AppState>>, draft: PresetDraft) -> Result<String, String> {
    if draft.notes.chars().count() > 1000 {
        return Err("Preset notes must fit within 1,000 characters.".into());
    }
    let mut seen = std::collections::HashSet::new();
    let games: Vec<_> = draft
        .games
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
        .collect();
    let game_default = draft.game_default;
    let selected_moza = draft.moza_id;
    let mut store = state.presets.write();
    let existing = match draft.id {
        Some(id) => Some(
            store
                .preferences
                .custom_profiles
                .iter()
                .find(|profile| profile.id == id)
                .ok_or("Only saved KimDog presets can be edited.")?
                .clone(),
        ),
        None => None,
    };
    let moza = match selected_moza {
        Some(id) => {
            if let Some(previous) = existing
                .as_ref()
                .and_then(|preset| preset.moza.as_ref())
                .filter(|preset| preset.id == id)
            {
                Some(previous.clone())
            } else {
                let catalog = moza_catalog(&state)?;
                Some(
                    catalog
                        .get(&id)
                        .ok_or("The selected MOZA preset is unavailable.")?
                        .clone(),
                )
            }
        }
        None => None,
    };
    let id = existing.as_ref().map_or_else(
        || uuid::Uuid::new_v4().to_string(),
        |profile| profile.id.clone(),
    );
    let category = existing
        .as_ref()
        .map_or(draft.category, |profile| profile.category);
    let author = existing.as_ref().and_then(|profile| profile.author.clone());
    let ambient = draft.ambient.or_else(|| {
        existing
            .as_ref()
            .and_then(|profile| profile.ambient.clone())
    });
    let target_model = existing
        .as_ref()
        .and_then(|profile| profile.target_model.clone());
    let automatic_import = existing
        .as_ref()
        .is_some_and(|profile| profile.automatic_import);
    let rgb_settings = existing
        .as_ref()
        .and_then(|profile| profile.rgb_settings.clone());
    let legacy_rgb = existing
        .as_ref()
        .and_then(|profile| profile.legacy_rgb.clone());
    let wheelbase = existing.and_then(|profile| profile.wheelbase);
    let preset = LightingProfile {
        id: id.clone(),
        name: draft.name.trim().to_owned(),
        author,
        description: draft.notes,
        brightness: draft.brightness,
        colour: draft.colour,
        rpm_enabled: draft.rpm_enabled,
        flags_enabled: draft.flags_enabled,
        games,
        category,
        automatic_import,
        target_model,
        rgb_settings,
        legacy_rgb,
        wheelbase,
        ambient,
        moza,
    };
    store.change(|preferences| {
        preferences.clear_game_defaults_for(&id);
        if game_default {
            for game in &preset.games {
                preferences.set_game_default(category, game.clone(), id.clone());
            }
        }
        if let Some(previous) = preferences
            .custom_profiles
            .iter_mut()
            .find(|previous| previous.id == id)
        {
            *previous = preset;
        } else {
            preferences.custom_profiles.push(preset);
        }
        preferences.select_manual(id.clone());
        Ok(())
    })?;
    Ok(id)
}

#[tauri::command]
pub fn delete_preset(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state.presets.write().change(|preferences| {
        let index = preferences
            .custom_profiles
            .iter()
            .position(|profile| profile.id == id)
            .ok_or("Only saved KimDog presets can be deleted.")?;
        if preferences.custom_profiles.remove(index).automatic_import {
            preferences.hidden_imports.insert(id.clone());
        }
        preferences.clear_game_defaults_for(&id);
        preferences
            .manual_by_category
            .retain(|_, selected| selected != &id);
        if preferences.manual_profile == id {
            preferences.manual_profile = "default".into();
        }
        Ok(())
    })
}

#[derive(serde::Serialize)]
pub struct MozaBasesView {
    bases: Vec<crate::moza_presets::MozaBase>,
    warnings: Vec<String>,
}

fn moza_catalog(state: &AppState) -> Result<crate::moza_presets::Catalog, String> {
    let mut catalog = crate::moza_presets::Catalog::read(
        &state.documents.join("MOZA Pit House").join("Presets"),
    )?;
    catalog.include_folder(&state.preset_folder)?;
    Ok(catalog)
}

#[tauri::command]
pub fn list_moza_bases(state: State<'_, Arc<AppState>>) -> Result<MozaBasesView, String> {
    let catalog = moza_catalog(&state)?;
    Ok(MozaBasesView {
        bases: catalog
            .bases()
            .into_iter()
            .filter(|base| {
                crate::preset_compatibility::vendor_matches(
                    &base.device_type,
                    &base.devices,
                    &state.devices.read(),
                )
            })
            .collect(),
        warnings: catalog.warnings,
    })
}

#[tauri::command]
pub fn get_moza_lighting_defaults(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<LightingProfile, String> {
    let catalog = moza_catalog(&state)?;
    let source = catalog.get(&id).ok_or("MOZA preset not found.")?;
    if !crate::preset_compatibility::vendor_matches(
        &source.device_type,
        &source.devices,
        &state.devices.read(),
    ) {
        return Err("This MOZA preset requires compatible connected hardware.".into());
    }
    let mut profile = crate::lighting::default_profiles().remove(0);
    source.apply_lighting_defaults(&mut profile);
    profile.name = source.name.clone();
    Ok(profile)
}

#[tauri::command]
pub fn import_moza_preset(state: State<'_, Arc<AppState>>, bytes: Vec<u8>) -> Result<(), String> {
    crate::moza_presets::import(&state.preset_folder, bytes)
}

#[derive(serde::Serialize)]
pub struct WheelbaseView {
    controls: &'static [crate::wheelbase::Control],
    profile_id: String,
    profile_name: String,
    values: crate::wheelbase::Values,
    can_update: bool,
}

pub(crate) fn wheelbase_profile(profile: &LightingProfile, devices: &[DeviceSummary]) -> bool {
    (matches!(profile.id.as_str(), "default" | "race" | "night" | "off")
        || profile.category == crate::presets::Category::Wheelbase)
        && crate::preset_compatibility::matches(profile, devices)
}

pub(crate) fn wheelbase_scope(state: &AppState, device_id: Option<&str>) -> Vec<DeviceSummary> {
    state
        .devices
        .read()
        .iter()
        .filter(|device| device.connected && device.kind == devices::DeviceKind::Wheelbase)
        .find(|device| device_id.is_none_or(|id| device.id == id))
        .cloned()
        .into_iter()
        .collect()
}

#[tauri::command]
pub fn get_wheelbase_settings(
    state: State<'_, Arc<AppState>>,
    profile_id: Option<String>,
    device_id: Option<String>,
) -> Result<WheelbaseView, String> {
    let devices = wheelbase_scope(&state, device_id.as_deref());
    let store = state.presets.read();
    let lookup = |id: &str| {
        store
            .preferences
            .profiles()
            .find(|profile| profile.id == id && wheelbase_profile(profile, &devices))
    };
    let profile = if let Some(id) = profile_id {
        lookup(&id).ok_or("This preset requires a compatible wheelbase.")?
    } else {
        let id = store.preferences.effective_for(
            crate::presets::Category::Wheelbase,
            &store.running_games,
            &devices,
        );
        id.as_deref()
            .and_then(lookup)
            .or_else(|| lookup("default"))
            .expect("built-in default profile")
    };
    let values = crate::wheelbase::settings(&profile);
    Ok(WheelbaseView {
        controls: crate::wheelbase::CONTROLS,
        values,
        can_update: matches!(profile.category, crate::presets::Category::Wheelbase),
        profile_id: profile.id,
        profile_name: profile.name,
    })
}

#[tauri::command]
pub fn save_wheelbase_settings(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    new_name: Option<String>,
    values: crate::wheelbase::Values,
    device_id: Option<String>,
    author: Option<String>,
) -> Result<String, String> {
    let devices = wheelbase_scope(&state, device_id.as_deref());
    let base = devices
        .first()
        .ok_or("Connect a wheelbase to save its preset.")?;
    crate::wheelbase::validate(&values)?;
    let mut result = profile_id.clone();
    state.presets.write().change(|prefs| {
        if let Some(name) = new_name {
            let mut profile = prefs
                .profiles()
                .find(|profile| profile.id == profile_id && wheelbase_profile(profile, &devices))
                .ok_or("This preset requires a compatible wheelbase.")?;
            result = uuid::Uuid::new_v4().to_string();
            profile.id = result.clone();
            profile.category = crate::presets::Category::Wheelbase;
            profile.target_model = Some(base.model.clone());
            profile.name = name.trim().to_owned();
            profile.author = author_name(author);
            profile.games.clear();
            profile.automatic_import = false;
            profile.wheelbase = Some(values);
            profile.ambient = None;
            profile.rgb_settings = None;
            profile.legacy_rgb = None;
            prefs.custom_profiles.push(profile);
            prefs.select_manual(result.clone());
        } else {
            let profile = prefs
                .custom_profiles
                .iter_mut()
                .find(|profile| {
                    profile.id == profile_id
                        && matches!(profile.category, crate::presets::Category::Wheelbase)
                        && wheelbase_profile(profile, &devices)
                })
                .ok_or("Choose Save as new preset to create a wheelbase preset.")?;
            profile.wheelbase = Some(values);
        }
        Ok(())
    })?;
    Ok(result)
}

#[tauri::command]
pub fn save_ambient_preset(
    state: State<'_, Arc<AppState>>,
    id: Option<String>,
    name: String,
    brightness: u8,
    colour: String,
    ambient: crate::lighting::AmbientSettings,
) -> Result<String, String> {
    let mut result = String::new();
    state.presets.write().change(|prefs| {
        let index = if let Some(id) = id {
            prefs
                .custom_profiles
                .iter()
                .position(|profile| {
                    profile.id == id
                        && matches!(profile.category, crate::presets::Category::Lighting)
                })
                .ok_or("Ambient RGB preset not found.")?
        } else {
            let mut profile = crate::lighting::default_profiles().remove(0);
            profile.id = uuid::Uuid::new_v4().to_string();
            profile.description.clear();
            profile.category = crate::presets::Category::Lighting;
            profile.rpm_enabled = false;
            profile.flags_enabled = false;
            prefs.custom_profiles.push(profile);
            prefs.custom_profiles.len() - 1
        };
        let profile = &mut prefs.custom_profiles[index];
        profile.name = name.trim().to_owned();
        profile.colour = colour;
        profile.brightness = brightness;
        profile.ambient = Some(ambient);
        result = profile.id.clone();
        Ok(())
    })?;
    Ok(result)
}

#[tauri::command]
pub fn get_wheelbase_apply_status(
    state: State<'_, Arc<AppState>>,
) -> crate::wheelbase_apply::Status {
    state.wheelbase_status.read().clone()
}

#[derive(serde::Serialize)]
pub struct RgbPresetView {
    id: String,
    name: String,
    settings: crate::rgb::Settings,
}

#[tauri::command]
pub fn list_rgb_profiles(state: State<'_, Arc<AppState>>, ambient: bool) -> Vec<RgbPresetView> {
    let category = if ambient {
        crate::presets::Category::Lighting
    } else {
        crate::presets::Category::SteeringWheel
    };
    let store = state.presets.read();
    store
        .preferences
        .custom_profiles
        .iter()
        .filter(|profile| profile.category == category)
        .filter_map(|profile| {
            Some(RgbPresetView {
                id: profile.id.clone(),
                name: profile.name.clone(),
                settings: profile.rgb_settings.clone()?,
            })
        })
        .collect()
}

#[tauri::command]
pub fn save_rgb_profile(
    state: State<'_, Arc<AppState>>,
    ambient: bool,
    id: Option<String>,
    name: String,
    settings: crate::rgb::Settings,
) -> Result<String, String> {
    settings.validate()?;
    let category = if ambient {
        crate::presets::Category::Lighting
    } else {
        crate::presets::Category::SteeringWheel
    };
    let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let mut store = state.presets.write();
    store.change(|prefs| {
        if let Some(profile) = prefs
            .custom_profiles
            .iter_mut()
            .find(|profile| profile.id == id)
        {
            if profile.category != category || profile.rgb_settings.is_none() {
                return Err("Matching RGB preset is unavailable.".into());
            }
            profile.name = name.trim().to_owned();
            profile.rgb_settings = Some(settings);
        } else {
            let mut profile = crate::lighting::default_profiles().remove(0);
            profile.id = id.clone();
            profile.name = name.trim().to_owned();
            profile.description.clear();
            profile.category = category;
            profile.colour = settings.primary.clone();
            profile.brightness = settings.brightness;
            profile.rgb_settings = Some(settings);
            prefs.custom_profiles.push(profile);
        }
        Ok(())
    })?;
    Ok(id)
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
        let config = crate::game_config::read(&documents)?;
        let running = crate::game_detection::running_games(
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

#[derive(serde::Serialize)]
pub struct StalkView {
    settings: crate::stalks::Settings,
    actions: &'static [crate::stalks::Action],
    status: String,
    device_name: Option<String>,
    devices: Vec<crate::input::Device>,
}

#[tauri::command]
pub fn get_stalks(state: State<'_, Arc<AppState>>) -> StalkView {
    let store = state.stalks.read();
    StalkView {
        settings: store.settings.clone(),
        actions: crate::stalks::ACTIONS,
        status: store.status.clone(),
        device_name: store.device_name.clone(),
        devices: state.input.read().view.devices.clone(),
    }
}
#[tauri::command]
pub fn save_stalks(
    state: State<'_, Arc<AppState>>,
    settings: crate::stalks::Settings,
) -> Result<(), String> {
    state.stalks.write().save(settings)
}
#[tauri::command]
pub fn reset_stalks(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state
        .stalks
        .write()
        .save(crate::stalks::Settings::default())
}

#[tauri::command]
pub fn get_application_settings(
    state: State<'_, Arc<AppState>>,
) -> crate::settings_sync::Preferences {
    crate::settings_sync::preferences(&state.documents.join("KimDog Controller"))
}
#[tauri::command]
pub fn save_application_settings(
    state: State<'_, Arc<AppState>>,
    settings: crate::settings_sync::Preferences,
) -> Result<(), String> {
    crate::settings_sync::save_preferences(&state.documents.join("KimDog Controller"), settings)
}
#[derive(serde::Serialize)]
pub struct SettingsSync {
    preferences: crate::settings_sync::Preferences,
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
            let local_saved = crate::settings_sync::saved_at(&root);
            let remote = serde_json::from_value(cloud["settings"].clone()).ok();
            match remote {
                Some(preferences) if cloud_saved > local_saved => {
                    crate::settings_sync::save_preferences_at(&root, preferences, cloud_saved)?;
                    "synced"
                }
                Some(_) if cloud_saved == local_saved => "synced",
                _ => {
                    let settings = serde_json::to_value(crate::settings_sync::preferences(&root))
                        .map_err(|error| error.to_string())?;
                    match account.save_cloud_settings(settings, local_saved).await {
                        Ok(()) => "synced",
                        Err(_) => "offline",
                    }
                }
            }
        }
    };
    Ok(SettingsSync {
        preferences: crate::settings_sync::preferences(&root),
        status,
    })
}
#[tauri::command]
pub fn list_settings_backups(state: State<'_, Arc<AppState>>) -> crate::settings_sync::Inventory {
    crate::settings_sync::inventory(&state.documents.join("KimDog Controller"))
}
#[tauri::command]
pub fn create_settings_backup(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    crate::settings_sync::export(&state.documents.join("KimDog Controller"))
}
#[tauri::command]
pub fn queue_settings_restore(state: State<'_, Arc<AppState>>, name: String) -> Result<(), String> {
    crate::settings_sync::queue_restore(&state.documents.join("KimDog Controller"), &name)
}
#[tauri::command]
pub fn import_settings_backup(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<String, String> {
    crate::settings_sync::import_file(
        &state.documents.join("KimDog Controller"),
        std::path::Path::new(&path),
    )
}

#[tauri::command]
pub fn get_setup(state: State<'_, Arc<AppState>>) -> crate::onboarding::View {
    state.onboarding.read().view()
}
#[tauri::command]
pub fn accept_warning(
    state: State<'_, Arc<AppState>>,
    confirmed: bool,
) -> Result<crate::onboarding::View, String> {
    state.onboarding.write().accept(confirmed)
}
#[tauri::command]
pub fn save_update_channel(
    state: State<'_, Arc<AppState>>,
    channel: crate::onboarding::UpdateChannel,
) -> Result<(), String> {
    let mut onboarding = state.onboarding.write();
    onboarding.require_complete()?;
    onboarding.finish(channel)?;
    Ok(())
}

#[tauri::command]
pub fn finish_setup(
    state: State<'_, Arc<AppState>>,
    update_channel: crate::onboarding::UpdateChannel,
) -> Result<crate::onboarding::View, String> {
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
            crate::game_detection::start(&state, state.documents.clone());
            crate::preset_import::start(&state);
            crate::wheelbase_apply::start(&state);
            crate::telemetry::start(&state, app.clone());
            #[cfg(windows)]
            crate::telemetry::install::start(&state);
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            crate::discord_presence::start(&state);
            crate::input::start(&state, hwnd);
            crate::rgb::start(&state);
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
