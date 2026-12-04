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
            label: "Button mapping".into(),
            icon: "edit".into(),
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
            id: "led-studio".into(),
            label: "Lighting Studio".into(),
            icon: "light".into(),
            section: Some("lighting".into()),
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
            id: "community".into(),
            label: "Community".into(),
            icon: "people".into(),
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
    state.devices.read().clone()
}

#[tauri::command]
pub fn scan_devices(state: State<'_, Arc<AppState>>) -> Result<Vec<DeviceSummary>, String> {
    if state.info.safe_mode {
        return Err("Device scanning is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_warning()?;
    let devices = devices::scan_devices();
    *state.devices.write() = devices.clone();
    Ok(devices)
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
) -> LiveGameTelemetry {
    let live = state.telemetry.read();
    LiveGameTelemetry {
        schema_version: 1,
        metadata: live.metadata.clone(),
        source_sequence: live.source_sequence.map(|value| value.to_string()),
        native_channels: if include_native == Some(true) {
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
        extra: live.extra.clone(),
        left: live.left,
        right: live.right,
        turns: live.turns,
        selectors: live.selectors,
        truck_lights: live.truck_lights,
        truck_wipers: live.truck_wipers,
    }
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
    }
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
        wheel_connected: state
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
#[tauri::command]
pub fn preview_rgb(
    settings: crate::rgb::Settings,
    seconds: f64,
    boot: bool,
    count: usize,
    ambient: bool,
    preview_rpm: Option<u32>,
) -> Vec<[u8; 3]> {
    let telemetry = preview_rpm.map(|rpm| {
        let mut sample = crate::telemetry::TelemetryStatus::default_status();
        sample.connected = true;
        sample.rpm = Some(rpm.min(50_000));
        sample.max_rpm = Some(settings.max_rpm);
        sample
    });
    let elapsed = seconds.clamp(0.0, 86400.0);
    let boot_time = boot.then_some(elapsed);
    if ambient {
        crate::rgb::effects::render(&settings, elapsed, boot_time, telemetry.as_ref(), count)
    } else {
        crate::rgb::effects::render_wheel(&settings, elapsed, boot_time, telemetry.as_ref())
    }
}

#[tauri::command]
pub fn get_game_config(
    state: State<'_, Arc<AppState>>,
) -> Result<crate::game_config::GameConfigView, String> {
    crate::game_config::read(&state.documents)
}

#[derive(serde::Serialize)]
pub struct ProfileView {
    id: String,
    name: String,
    description: String,
    rpm_enabled: bool,
    flags_enabled: bool,
    brightness: u8,
    colour: String,
    games: Vec<String>,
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
            description: profile.description.clone(),
            rpm_enabled: profile.rpm_enabled,
            flags_enabled: profile.flags_enabled,
            brightness: profile.brightness,
            colour: profile.colour.clone(),
            games: profile.games.clone(),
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
    }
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

fn wheelbase_profile(profile: &LightingProfile, devices: &[DeviceSummary]) -> bool {
    (matches!(profile.id.as_str(), "default" | "race" | "night" | "off")
        || profile.category == crate::presets::Category::Wheelbase)
        && crate::preset_compatibility::matches(profile, devices)
}

fn wheelbase_scope(state: &AppState, device_id: Option<&str>) -> Vec<DeviceSummary> {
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
pub fn install_game_telemetry(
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
    if game == "dirt-rally-2" {
        let config = crate::game_config::read(&state.documents)?;
        let running = crate::game_detection::running_games(
            &mut sysinfo::System::new(),
            config
                .games
                .into_iter()
                .filter(|game| game.name == title)
                .collect(),
            Some(&state.documents),
        );
        if !running.is_empty() {
            return Err("Close DiRT Rally 2.0 before enabling its telemetry feed.".into());
        }
    }
    crate::telemetry::install::install(&game, &state.documents, directory.as_deref())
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

        record(
            "cloud",
            "idle",
            "Local mode · cloud sync is unavailable in this build".into(),
        );
        Ok(checks)
    })
    .await
    .map_err(|error| format!("Startup could not complete: {error}"))?
}
