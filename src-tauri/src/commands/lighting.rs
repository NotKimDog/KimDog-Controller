//! Wheel and ambient lighting.

use super::*;
use crate::devices::{self, LedState};
use crate::lighting::LightingStatus;
use crate::state::AppState;
use std::sync::Arc;
use tauri::State;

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
    select_profile(&state, profile_id)?;
    Ok(state.lighting_status())
}

pub(crate) fn select_profile(state: &AppState, profile_id: String) -> Result<(), String> {
    let devices = state.devices.read().clone();
    state.presets.write().change(|preferences| {
        if !preferences.is_available(&profile_id, &devices) {
            return Err("This preset requires compatible connected hardware.".into());
        }
        preferences.select_manual(profile_id);
        Ok(())
    })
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
) -> Result<Option<crate::lighting::buttons::Buttons>, String> {
    if state.info.safe_mode {
        return Err("Hardware is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::lighting::buttons::load(&state))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_wheel_buttons(
    state: State<'_, Arc<AppState>>,
    colours: Vec<String>,
    brightness: u8,
) -> Result<crate::lighting::buttons::Buttons, String> {
    if state.info.safe_mode {
        return Err("Hardware is disabled in Safe Mode.".into());
    }
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::lighting::buttons::save(&state, &colours, brightness)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn preview_solid_colour(r: u8, g: u8, b: u8) -> Vec<u8> {
    devices::solid_colour_frame(r, g, b)
}

#[derive(serde::Serialize)]
pub struct RgbView {
    settings: crate::lighting::Settings,
    effects: &'static [&'static str],
    startup: &'static [&'static str],
    status: String,
    wheel_connected: bool,
    wheel_preview_active: bool,
    /// Room lights being driven now; none for the wheel.
    lights: usize,
}

#[tauri::command]
pub fn get_rgb(state: State<'_, Arc<AppState>>, ambient: bool) -> RgbView {
    let rgb = state.rgb.read();
    let channel = if ambient { &rgb.ambient } else { &rgb.wheel };
    RgbView {
        settings: channel.settings.clone(),
        effects: crate::lighting::EFFECTS,
        startup: crate::lighting::STARTUP,
        status: channel.status.clone(),
        wheel_connected: channel.settings.enabled
            && state
                .wheel_serial_open
                .load(std::sync::atomic::Ordering::Acquire),
        wheel_preview_active: state
            .wheel_colour_preview
            .read()
            .is_some_and(|(_, until)| std::time::Instant::now() < until),
        lights: if ambient {
            state
                .ambient_lights
                .load(std::sync::atomic::Ordering::Relaxed)
        } else {
            0
        },
    }
}

#[tauri::command]
pub fn save_rgb(
    state: State<'_, Arc<AppState>>,
    ambient: bool,
    settings: crate::lighting::Settings,
    replay: bool,
) -> Result<(), String> {
    let synchronized = ambient && replay && settings.synchronize_startup;
    let mut rgb = state.rgb.write();
    rgb.channel(ambient).save(settings, replay)?;
    if synchronized && rgb.wheel.settings.enabled {
        let now = std::time::Instant::now();
        rgb.wheel.boot = Some(now);
        rgb.ambient.boot = Some(
            now + std::time::Duration::from_secs_f64(crate::lighting::effects::startup_duration(
                &rgb.wheel.settings,
            )),
        );
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct BridgeView {
    address: String,
    configured: bool,
    online: bool,
    problem: String,
    lights: Vec<crate::lighting::bridge::Light>,
}

fn bridge_view(state: &AppState) -> BridgeView {
    let bridge = state.rgb_bridge.read();
    BridgeView {
        address: bridge
            .config
            .as_ref()
            .map(|config| config.address.clone())
            .unwrap_or_default(),
        configured: bridge.config.is_some(),
        online: bridge.online,
        problem: bridge.problem.clone(),
        lights: bridge.lights.clone(),
    }
}

/// The token stays in the backend: the page only learns whether one is set.
#[tauri::command]
pub fn get_rgb_bridge(state: State<'_, Arc<AppState>>) -> BridgeView {
    bridge_view(&state)
}

/// Connects to a bridge server, or forgets it when the address is empty.
#[tauri::command]
pub async fn set_rgb_bridge(
    state: State<'_, Arc<AppState>>,
    address: String,
    token: String,
) -> Result<BridgeView, String> {
    use crate::lighting::bridge;
    if address.trim().is_empty() {
        state.rgb_bridge.write().save(None)?;
        return Ok(bridge_view(&state));
    }
    let kept = state
        .rgb_bridge
        .read()
        .config
        .as_ref()
        .map(|config| config.token.clone());
    let token = match token.trim() {
        "" => kept.ok_or("Paste the token from the server’s rgb_server.json file.")?,
        typed => typed.to_string(),
    };
    let config = bridge::Config {
        address: bridge::address(&address)?,
        token,
    };
    let lights = bridge::status(&bridge::client(), &config).await?;
    {
        let mut bridge = state.rgb_bridge.write();
        bridge.save(Some(config))?;
        bridge.lights = lights;
        bridge.online = true;
    }
    Ok(bridge_view(&state))
}

#[tauri::command]
pub async fn find_rgb_bridge() -> Option<String> {
    use crate::lighting::bridge;
    bridge::find(&bridge::client()).await
}

/// Has the server look for lights, then reads back what it knows.
#[tauri::command]
pub async fn scan_rgb_bridge(state: State<'_, Arc<AppState>>) -> Result<BridgeView, String> {
    use crate::lighting::bridge;
    let config = state.rgb_bridge.read().config.clone();
    let config = config.ok_or("No server is set up.")?;
    let client = bridge::client();
    bridge::scan(&client, &config).await?;
    let lights = bridge::status(&client, &config).await?;
    state.rgb_bridge.write().lights = lights;
    Ok(bridge_view(&state))
}

#[tauri::command]
pub async fn use_rgb_bridge_light(
    state: State<'_, Arc<AppState>>,
    id: String,
    on: bool,
) -> Result<BridgeView, String> {
    use crate::lighting::bridge;
    let config = state.rgb_bridge.read().config.clone();
    let config = config.ok_or("No server is set up.")?;
    let client = bridge::client();
    bridge::enable(&client, &config, &id, on).await?;
    let lights = bridge::status(&client, &config).await?;
    state.rgb_bridge.write().lights = lights;
    Ok(bridge_view(&state))
}

#[tauri::command]
pub async fn get_portable_devices() -> Vec<crate::devices::portable::Portable> {
    crate::devices::portable::connected().await
}

#[tauri::command]
pub async fn get_peripherals(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<crate::devices::peripherals::Peripheral>, String> {
    let history = state
        .documents
        .join("KimDog Controller")
        .join("battery-history.json");
    tauri::async_runtime::spawn_blocking(move || crate::devices::peripherals::connected(&history))
        .await
        .map_err(|error| error.to_string())
}

/// Phones and tablets with the dashboard open over Wi-Fi.
#[tauri::command]
pub fn get_visitors() -> Vec<crate::web_server::visitors::Visitor> {
    crate::web_server::visitors::connected()
}

/// What to open on a phone or tablet so it shows up.
#[tauri::command]
pub fn get_dashboard_address() -> Option<String> {
    crate::web_server::visitors::lan_address()
}

#[derive(serde::Serialize)]
pub struct RoomLight {
    id: String,
    /// Yours if you gave it one, else what the light calls itself.
    name: String,
    connected: bool,
    enabled: bool,
    /// Held by the bridge server, not this PC's Bluetooth.
    server: bool,
}

/// Every room light, in the order effects run along them.
fn room_lights(state: &AppState) -> Vec<RoomLight> {
    use crate::lighting::bridge::address_text;
    let local = state.local_lights.read().clone();
    let bridge = state.rgb_bridge.read();
    let named = |id: &str, own: Option<&str>| {
        bridge
            .prefs
            .names
            .get(id)
            .cloned()
            .or_else(|| own.filter(|name| !name.is_empty()).map(str::to_owned))
            .unwrap_or_else(|| "Bluetooth Light".into())
    };
    let mut lights: Vec<RoomLight> = local
        .into_iter()
        .map(|(address, connected)| {
            let id = address_text(address);
            RoomLight {
                name: named(&id, None),
                id,
                connected,
                enabled: true,
                server: false,
            }
        })
        .chain(bridge.lights.iter().map(|light| RoomLight {
            id: light.id.clone(),
            name: named(&light.id, light.name.as_deref()),
            connected: bridge.online && light.connected,
            enabled: light.enabled,
            server: true,
        }))
        .collect();
    let mut order: Vec<String> = lights.iter().map(|light| light.id.clone()).collect();
    bridge.prefs.sort(&mut order);
    lights.sort_by_key(|light| order.iter().position(|id| *id == light.id));
    lights
}

#[tauri::command]
pub fn get_room_lights(state: State<'_, Arc<AppState>>) -> Vec<RoomLight> {
    room_lights(&state)
}

/// An empty name goes back to the light's own.
#[tauri::command]
pub fn name_room_light(
    state: State<'_, Arc<AppState>>,
    id: String,
    name: String,
) -> Result<Vec<RoomLight>, String> {
    let name = name.trim();
    if id.len() > 128 || name.chars().count() > 48 {
        return Err("Keep the name under 48 characters.".into());
    }
    {
        let mut bridge = state.rgb_bridge.write();
        if name.is_empty() {
            bridge.prefs.names.remove(&id);
        } else {
            bridge.prefs.names.insert(id, name.to_string());
        }
        bridge.save_prefs()?;
    }
    Ok(room_lights(&state))
}

/// Moves a light one place earlier or later along the effects.
#[tauri::command]
pub fn move_room_light(
    state: State<'_, Arc<AppState>>,
    id: String,
    earlier: bool,
) -> Result<Vec<RoomLight>, String> {
    let mut order: Vec<String> = room_lights(&state)
        .into_iter()
        .map(|light| light.id)
        .collect();
    if let Some(at) = order.iter().position(|known| *known == id) {
        let to = if earlier {
            at.saturating_sub(1)
        } else {
            (at + 1).min(order.len() - 1)
        };
        order.swap(at, to);
        let mut bridge = state.rgb_bridge.write();
        bridge.prefs.order = order;
        bridge.save_prefs()?;
    }
    Ok(room_lights(&state))
}

/// Flashes one light white for a few seconds.
#[tauri::command]
pub fn identify_room_light(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    if !state.rgb.read().ambient.settings.enabled {
        return Err("Turn on “Send to Lights” in Ambient RGB first.".into());
    }
    if state
        .lights_paused
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return Err("The lights are stopped. Press Start lights first.".into());
    }
    *state.identify_light.write() = Some((id, std::time::Instant::now()));
    Ok(())
}

/// The buttons as one telemetry effect would light them, for its preview.
#[tauri::command]
pub fn preview_effect_buttons(
    rule: crate::lighting::alerts::Rule,
    seconds: f64,
    count: usize,
) -> Vec<[u8; 3]> {
    let pixel = crate::lighting::alerts::flat(&rule, seconds.clamp(0.0, 86400.0), 1.);
    vec![pixel; count.min(32)]
}

/// Shows an open menu's frame on the room lights without saving anything.
#[tauri::command]
pub fn show_on_lights(state: State<'_, Arc<AppState>>, frame: Vec<[u8; 3]>) -> Result<(), String> {
    if frame.len() > 32 {
        return Err("That is more lights than can be driven.".into());
    }
    if !state.rgb.read().ambient.settings.enabled {
        return Err("Turn on “Send to Lights” to see it on your lights.".into());
    }
    if state
        .lights_paused
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return Err("The lights are stopped. Press Start lights to see it.".into());
    }
    state.light_trial.write().room = Some((frame, std::time::Instant::now()));
    Ok(())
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
    settings: crate::lighting::Settings,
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
        return crate::lighting::alerts::bar(
            &rule,
            &sample,
            elapsed,
            brightness,
            count.clamp(1, 32),
        );
    }
    let boot_time = boot.then_some(elapsed);
    if ambient {
        crate::lighting::effects::render(&settings, elapsed, boot_time, telemetry.as_ref(), count)
    } else {
        crate::lighting::effects::render_wheel(&settings, elapsed, boot_time, telemetry.as_ref())
    }
}

#[tauri::command]
pub fn preview_buttons(
    settings: crate::lighting::Settings,
    seconds: f64,
    colours: Vec<String>,
    boot: Option<bool>,
) -> Vec<[u8; 3]> {
    let stored = crate::lighting::buttons::pixels(&colours);
    let elapsed = seconds.clamp(0.0, 86400.0);
    if boot == Some(true) {
        return crate::lighting::effects::render_button_startup(&settings, stored.len(), elapsed)
            .unwrap_or(stored);
    }
    // The RPM fill has nothing to show without revs.
    let mut sample = crate::lighting::effects::rev_sweep(&settings, elapsed);
    sample.connected = settings.button_effect == "RPM fill";
    let mut settings = settings;
    settings.telemetry = true;
    settings.button_redline = false;
    settings.telemetry_effects.clear();
    crate::lighting::effects::render_buttons(&settings, &stored, elapsed, Some(&sample))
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

#[derive(serde::Serialize)]
pub struct EffectInfo {
    rule: crate::lighting::alerts::Rule,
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
            .then(|| crate::lighting::alerts::truck_key(&telemetry))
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
        indicators: &crate::lighting::indicators::NAMES,
        limiters: &crate::lighting::effects::LIMITER_STYLES,
        buttons: &crate::lighting::effects::BUTTON_EFFECTS,
        random_effects: &crate::lighting::effects::RANDOM_EFFECTS,
        random_buttons: &crate::lighting::effects::RANDOM_BUTTONS,
        patterns: &crate::lighting::alerts::PATTERNS,
        targets: &crate::lighting::alerts::TARGETS,
        effects: crate::lighting::alerts::EFFECTS
            .iter()
            .map(|&(name, games)| {
                let rule = crate::lighting::alerts::Rule::named(name);
                let live = telemetry
                    .connected
                    .then(|| crate::lighting::alerts::signal(&rule, &telemetry))
                    .flatten();
                let played = all
                    .iter()
                    .filter(|game| crate::lighting::alerts::applies(name, game))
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
