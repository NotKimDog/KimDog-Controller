pub mod profiles;
pub use profiles::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub mod alerts;
#[cfg(windows)]
mod bluetooth;
pub mod bridge;
pub mod buttons;
mod dark;
pub mod effects;
pub mod indicators;
mod output;
pub mod watch;
pub mod wheel_settings;

pub const EFFECTS: &[&str] = &[
    "Static",
    "Rainbow Wave",
    "Rainbow Cycle",
    "Breathing",
    "Colour Pulse",
    "Knight Rider",
    "Comet",
    "Meteor",
    "Colour Chase",
    "Dual Chase",
    "Alternating",
    "Colour Wipe",
    "Sparkle",
    "Twinkle",
    "Police Lights",
    "Fire Effect",
    "Ocean Wave",
    "Purple Wave",
    "Custom Gradient",
    "LED Off",
    "Candlelight",
    "Aurora",
    "Sunset",
    "Colour drift",
    "Alternating fade",
    "Theatre Chase",
    "Rainbow Chase",
    "Ripple",
    "Heartbeat",
    "Fill Bounce",
    "Lava",
    "Lightning",
    "Confetti",
];
pub const STARTUP: &[&str] = &[
    "Classic Boot",
    "Gentle RGB startup",
    "Rainbow Sweep",
    "Purple Sweep",
    "Sequential LED Fill",
    "Dual-Sided Fill",
    "Centre-Out Animation",
    "Outside-In Animation",
    "Knight Rider Boot",
    "Colour Wave",
    "Double Scan",
    "Meteor Strike",
    "Curtain Close",
    "Rainbow Burst",
    "Triple Flash",
    "Custom Startup Sequence",
    "No Animation",
];

/// Turn signals always flash green, whatever a saved file says.
pub(crate) const INDICATOR_GREEN: [u8; 3] = [0, 255, 0];

/// Frames from an open menu. Each lasts a moment, so the wheel goes back to
/// normal by itself once the menu stops sending.
#[derive(Default)]
pub struct LightTrial {
    pub rim: Option<(Vec<[u8; 3]>, std::time::Instant)>,
    pub buttons: Option<(Vec<[u8; 3]>, std::time::Instant)>,
    /// The room lights.
    pub room: Option<(Vec<[u8; 3]>, std::time::Instant)>,
}

impl LightTrial {
    pub const LASTS: std::time::Duration = std::time::Duration::from_millis(500);

    pub fn fresh(frame: &Option<(Vec<[u8; 3]>, std::time::Instant)>) -> Option<Vec<[u8; 3]>> {
        frame
            .as_ref()
            .filter(|(_, at)| at.elapsed() < Self::LASTS)
            .map(|(pixels, _)| pixels.clone())
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RimStartup {
    pub startup: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub follow_rig_preset: bool,
    pub effect: String,
    pub primary: String,
    pub secondary: String,
    pub brightness: u8,
    pub speed: f64,
    pub intensity: f64,
    pub trail: usize,
    pub reverse: bool,
    pub repeat: bool,
    pub startup: String,
    pub synchronize_startup: bool,
    /// The startup chosen for each rim, by the name the rim gives.
    pub rim_startups: std::collections::BTreeMap<String, RimStartup>,
    /// The colour a startup ends on, set while it plays. Green when not set.
    #[serde(skip)]
    pub ready_colour: Option<[u8; 3]>,
    pub startup_primary: String,
    pub startup_secondary: String,
    pub startup_speed: f64,
    pub startup_brightness: u8,
    pub startup_sequence: String,
    pub telemetry: bool,
    pub max_rpm: u32,
    pub redline_flash: bool,
    pub redline_percent: u8,
    pub idle_rpm: u32,
    pub indicators: bool,
    pub indicator_colour: String,
    pub indicator_brightness: u8,
    pub indicator_priority: bool,
    pub redline_colour: String,
    pub wheel_palette: Vec<String>,
    pub palette_in_standby: bool,
    pub palette_in_telemetry: bool,
    pub devices: String,
    pub auto_connect_lights: bool,
    pub indicator_animation: u8,
    pub indicator_leds: u8,
    pub indicator_outside_in: bool,
    pub indicator_duration_ms: u16,
    pub indicator_adaptive: bool,
    pub indicator_end_flash: bool,
    pub redline_style: u8,
    pub flash_speed: f64,
    pub flash_intensity: f64,
    pub button_effect: String,
    /// A new colour each cycle, for the idle effect and the button animation.
    pub random_colours: bool,
    pub button_random: bool,
    pub button_reverse: bool,
    pub button_speed: f64,
    pub button_redline: bool,
    /// Animate the buttons in the two colours below instead of the wheel's stored ones.
    pub button_two_colours: bool,
    pub button_primary: String,
    pub button_secondary: String,
    #[serde(deserialize_with = "alerts::current_rules")]
    pub telemetry_effects: Vec<alerts::Rule>,
    /// Games and trucks with effects of their own, by game name or
    /// `alerts::truck_key`.
    #[serde(alias = "truck_effects", deserialize_with = "alerts::current_sets")]
    pub effect_sets: std::collections::BTreeMap<String, Vec<alerts::Rule>>,
    /// In the truck games, button lights go off with the ignition and dim
    /// while the engine is off.
    pub button_truck_power: bool,
    /// Percent of full brightness with the ignition on and the engine off.
    pub button_engine_off: u8,
    /// What the buttons show while a game is feeding telemetry: one of
    /// `effects::BUTTONS_DRIVING`.
    pub button_driving: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            follow_rig_preset: true,
            effect: "Static".into(),
            primary: "#CC00CC".into(),
            secondary: "#00DDFF".into(),
            brightness: 75,
            speed: 1.0,
            intensity: 1.0,
            trail: 4,
            reverse: false,
            repeat: true,
            startup: "Classic Boot".into(),
            synchronize_startup: true,
            rim_startups: Default::default(),
            ready_colour: None,
            startup_primary: "#CC00CC".into(),
            startup_secondary: "#00DDFF".into(),
            startup_speed: 1.0,
            startup_brightness: 75,
            startup_sequence: "#CC00CC@300;#00DDFF@300;#FFFFFF@200".into(),
            telemetry: true,
            max_rpm: 8000,
            redline_flash: true,
            redline_percent: 90,
            idle_rpm: 1000,
            indicators: true,
            indicator_colour: "#00FF00".into(),
            indicator_brightness: 100,
            indicator_priority: true,
            redline_colour: "#FF0000".into(),
            wheel_palette: (0..10)
                .map(|i| {
                    match i {
                        0..=3 => "#00FF00",
                        4..=6 => "#FFDD00",
                        _ => "#FF0000",
                    }
                    .to_owned()
                })
                .collect(),
            palette_in_standby: false,
            palette_in_telemetry: false,
            devices: String::new(),
            auto_connect_lights: true,
            indicator_animation: 0,
            indicator_leds: 5,
            indicator_outside_in: false,
            indicator_duration_ms: 250,
            indicator_adaptive: false,
            indicator_end_flash: false,
            redline_style: 1,
            flash_speed: 1.0,
            flash_intensity: 1.0,
            button_effect: "Stored colours".into(),
            random_colours: false,
            button_random: false,
            button_reverse: false,
            button_speed: 1.0,
            button_redline: false,
            button_two_colours: true,
            button_primary: "#00DDFF".into(),
            button_secondary: "#FF2FB0".into(),
            telemetry_effects: Vec::new(),
            effect_sets: Default::default(),
            button_truck_power: true,
            button_engine_off: 40,
            button_driving: effects::BUTTONS_DRIVING[0].into(),
        }
    }
}

impl Settings {
    /// The truck's own effects, else the game's, else the shared ones.
    pub fn rules_for(&self, sample: &crate::telemetry::TelemetryStatus) -> &[alerts::Rule] {
        alerts::truck_key(sample)
            .and_then(|truck| self.effect_sets.get(&truck))
            .or_else(|| {
                sample
                    .active_game
                    .as_ref()
                    .and_then(|game| self.effect_sets.get(game))
            })
            .unwrap_or(&self.telemetry_effects)
    }

    pub fn validate(&self) -> Result<(), String> {
        let colours = [
            &self.primary,
            &self.secondary,
            &self.startup_primary,
            &self.startup_secondary,
            &self.button_primary,
            &self.button_secondary,
            &self.indicator_colour,
            &self.redline_colour,
        ];
        if !EFFECTS.contains(&self.effect.as_str())
            || !STARTUP.contains(&self.startup.as_str())
            || colours
                .iter()
                .any(|colour| crate::lighting::parse_colour(colour).is_none())
            || !(0.1..=5.0).contains(&self.speed)
            || !(0.1..=5.0).contains(&self.startup_speed)
            || !(0.0..=1.0).contains(&self.intensity)
            || !(1..=10).contains(&self.trail)
            || self.brightness > 100
            || self.startup_brightness > 100
            || self.indicator_brightness > 100
            || self.wheel_palette.len() != 10
            || self
                .wheel_palette
                .iter()
                .any(|colour| crate::lighting::parse_colour(colour).is_none())
            || self.idle_rpm >= self.max_rpm
            || self.max_rpm > 50000
            || !(1..=100).contains(&self.redline_percent)
            || self.devices.chars().count() > 4000
            || usize::from(self.indicator_animation) >= indicators::NAMES.len()
            || !(1..=5).contains(&self.indicator_leds)
            || !(100..=450).contains(&self.indicator_duration_ms)
            || usize::from(self.redline_style) >= effects::LIMITER_STYLES.len()
            || !(0.25..=3.0).contains(&self.flash_speed)
            || !(0.0..=1.0).contains(&self.flash_intensity)
            || !effects::BUTTON_EFFECTS.contains(&self.button_effect.as_str())
            || !(0.1..=5.0).contains(&self.button_speed)
            || self.telemetry_effects.len() > alerts::EFFECTS.len()
            || !self.telemetry_effects.iter().all(alerts::Rule::valid)
            || self.button_engine_off > 100
            || !effects::BUTTONS_DRIVING.contains(&self.button_driving.as_str())
            || self.effect_sets.len() > 100
            || self.effect_sets.iter().any(|(name, rules)| {
                name.len() > 200
                    || rules.len() > alerts::EFFECTS.len()
                    || !rules.iter().all(alerts::Rule::valid)
            })
        {
            return Err("One or more lighting settings are outside their supported range.".into());
        }
        if self.rim_startups.len() > 32
            || self
                .rim_startups
                .iter()
                .any(|(rim, own)| rim.len() > 64 || !STARTUP.contains(&own.startup.as_str()))
        {
            return Err("That startup animation is not one KimDog Controller knows.".into());
        }
        if self.startup == "Custom Startup Sequence" {
            effects::sequence(&self.startup_sequence)?;
        }
        for device in self
            .devices
            .split([',', '\n'])
            .map(str::trim)
            .filter(|device| !device.is_empty())
        {
            if bluetooth_address(device).is_none() {
                return Err("Enter Bluetooth addresses in the form AA:BB:CC:DD:EE:FF.".into());
            }
        }
        Ok(())
    }
}

pub fn bluetooth_address(text: &str) -> Option<u64> {
    let digits = text.replace([':', '-'], "");
    (digits.len() == 12)
        .then(|| u64::from_str_radix(&digits, 16).ok())
        .flatten()
}

pub struct Channel {
    path: PathBuf,
    pub settings: Settings,
    pub status: String,
    pub started: Instant,
    pub boot: Option<Instant>,
    error: Option<String>,
}

impl Channel {
    fn open(
        path: PathBuf,
        legacy: Option<&Path>,
        application: Option<&Path>,
        ambient: bool,
    ) -> Self {
        let mut settings = Settings::default();
        let mut error = None;
        match crate::app::migration::load_ini(&path, "RGB") {
            Ok(Some(saved)) => settings = saved,
            Ok(None) => {
                if let Some(source) =
                    legacy.and_then(|source| crate::app::migration::read_json(source).ok())
                {
                    let application = application
                        .and_then(|source| crate::app::migration::read_json(source).ok());
                    settings = migrate(&source, application.as_ref(), ambient);
                    if let Err(reason) =
                        crate::app::migration::save_ini(&path, "RGB", &settings, Some(&source))
                    {
                        error = Some(reason);
                    }
                }
            }
            Err(reason) => error = Some(reason),
        }
        if let Err(reason) = settings.validate() {
            error = Some(reason);
            settings.enabled = false;
        }
        let status = error
            .clone()
            .unwrap_or_else(|| "Waiting for hardware".into());
        Self {
            path,
            settings,
            status,
            started: Instant::now(),
            boot: None,
            error,
        }
    }

    pub fn save(&mut self, settings: Settings, replay: bool) -> Result<(), String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        settings.validate()?;
        crate::app::migration::save_ini(&self.path, "RGB", &settings, None)?;
        self.started = Instant::now();
        if replay {
            self.boot = Some(self.started);
        }
        self.settings = settings;
        Ok(())
    }
}

pub struct Store {
    pub wheel: Channel,
    pub ambient: Channel,
}

impl Store {
    pub fn open(presets: &Path, sources: &crate::app::migration::Sources) -> Self {
        Self {
            wheel: Channel::open(
                presets.join("Steering Wheel").join("wheel-rgb.ini"),
                sources.wheel.as_deref(),
                sources.application.as_deref(),
                false,
            ),
            ambient: Channel::open(
                presets.join("Lighting").join("ambient-rgb.ini"),
                sources.ambient.as_deref(),
                None,
                true,
            ),
        }
    }
    pub fn channel(&mut self, ambient: bool) -> &mut Channel {
        if ambient {
            &mut self.ambient
        } else {
            &mut self.wheel
        }
    }
}

pub fn migrate(raw: &Value, application: Option<&Value>, ambient: bool) -> Settings {
    let mut out = Settings::default();
    let text = |v: &Value, fallback: &str| v.as_str().unwrap_or(fallback).to_owned();
    let bounded =
        |v: &Value, default: f64, min: f64, max: f64| v.as_f64().unwrap_or(default).clamp(min, max);
    let colour = |v: &Value, default: &str| {
        v.as_str()
            .filter(|hex| crate::lighting::parse_colour(hex).is_some())
            .unwrap_or(default)
            .to_owned()
    };
    let number = |v: &Value, default: u32| {
        v.as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .or_else(|| v.as_str()?.parse().ok())
            .unwrap_or(default)
            .min(50000)
    };
    if ambient {
        out.enabled = raw["Enabled"].as_bool().unwrap_or(false);
        out.effect = match raw["Effect"].as_str() {
            Some("Synchronized rainbow") => "Rainbow Cycle",
            Some("Rainbow wave") => "Rainbow Wave",
            Some("Pulse") => "Colour Pulse",
            Some("Ocean") => "Ocean Wave",
            Some(effect) if EFFECTS.contains(&effect) => effect,
            _ => "Static",
        }
        .into();
        out.primary = colour(&raw["Color"], &out.primary);
        out.brightness = bounded(&raw["Brightness"], 75.0, 0., 100.) as u8;
        out.speed = (bounded(&raw["Speed"], 45., 1., 100.) / 25.).clamp(0.1, 5.);
        out.startup = if raw["BootAnimation"].as_bool().unwrap_or(false) {
            "Gentle RGB startup"
        } else {
            "No Animation"
        }
        .into();
        out.startup_brightness = bounded(&raw["BootBrightness"], 30., 0., 100.) as u8;
        out.startup_speed =
            (3400.0 / bounded(&raw["BootDurationMs"], 3400., 500., 10000.)).clamp(0.1, 5.);
        out.synchronize_startup = raw["SynchronizeStartup"].as_bool().unwrap_or(true);
        out.startup_primary = "#CC00CC".into();
        out.telemetry = raw["TelemetryEnabled"].as_bool().unwrap_or(false);
        let mut addresses = std::collections::BTreeMap::new();
        for (id, device) in raw["Devices"].as_object().into_iter().flatten() {
            if device["AutoConnect"].as_bool().unwrap_or(true)
                && device["Enabled"].as_bool().unwrap_or(true)
            {
                if let Some(address) = bluetooth_address(id) {
                    addresses.insert(address, id.clone());
                }
            }
        }
        out.devices = addresses.into_values().collect::<Vec<_>>().join(", ");
    } else {
        out.enabled = application
            .and_then(|raw| raw["AutoConnect"].as_bool())
            .unwrap_or(false);
        let lighting = if raw["Lighting"].is_object() {
            &raw["Lighting"]
        } else {
            raw
        };
        let effect = &lighting["Standby"];
        let boot = &lighting["Startup"];
        out.effect = text(&effect["Effect"], &out.effect);
        if !EFFECTS.contains(&out.effect.as_str()) {
            out.effect = "Static".into();
        }
        out.primary = colour(&effect["Primary"], &out.primary);
        out.secondary = colour(&effect["Secondary"], &out.secondary);
        out.brightness = (bounded(&effect["Brightness"], 1., 0., 1.) * 100.) as u8;
        out.speed = bounded(&effect["Speed"], 1., 0.1, 5.);
        out.intensity = bounded(&effect["Intensity"], 1., 0., 1.);
        out.trail = bounded(&effect["Trail"], 4., 1., 10.) as usize;
        out.reverse = effect["Reverse"].as_bool().unwrap_or(false);
        out.repeat = effect["Loop"].as_bool().unwrap_or(true);
        out.startup = if boot["Enabled"].as_bool().unwrap_or(false) {
            text(&boot["Animation"], &out.startup)
        } else {
            "No Animation".into()
        };
        if !STARTUP.contains(&out.startup.as_str()) {
            out.startup = "No Animation".into();
        }
        out.startup_primary = colour(&boot["Primary"], &out.startup_primary);
        out.startup_secondary = colour(&boot["Secondary"], &out.startup_secondary);
        out.startup_speed = bounded(&boot["Speed"], 1., 0.1, 5.);
        out.startup_brightness = bounded(&raw["Brightness"], 100., 0., 100.) as u8;
        out.startup_sequence = text(&boot["Sequence"], &out.startup_sequence);
        out.telemetry = raw["Telemetry"]["EnableEngineRpmLeds"]
            .as_bool()
            .unwrap_or(true);
        out.redline_flash = raw["Telemetry"]["LimiterFlash"].as_bool().unwrap_or(true);
        out.indicators = raw["Telemetry"]["GameSyncedIndicators"]
            .as_bool()
            .unwrap_or(true);
        out.indicator_colour = colour(
            &raw["Telemetry"]["IndicatorColourHex"],
            &out.indicator_colour,
        );
        out.indicator_brightness =
            (bounded(&raw["Telemetry"]["IndicatorBrightness"], 100., 0., 100.)) as u8;
        let telemetry = &raw["Telemetry"];
        out.indicator_animation = bounded(&telemetry["IndicatorAnimation"], 0., 0., 26.) as u8;
        out.indicator_leds = bounded(&telemetry["IndicatorLedCount"], 5., 1., 5.) as u8;
        out.indicator_outside_in = telemetry["IndicatorDirection"].as_u64() == Some(1);
        out.indicator_duration_ms =
            bounded(&telemetry["IndicatorAnimationDurationMs"], 250., 100., 450.) as u16;
        out.indicator_adaptive = telemetry["IndicatorAdaptiveTiming"]
            .as_bool()
            .unwrap_or(false);
        out.indicator_end_flash = telemetry["IndicatorEndFlash"].as_bool().unwrap_or(false);
        out.redline_style = telemetry["LimiterStyle"]
            .as_u64()
            .filter(|style| *style < effects::LIMITER_STYLES.len() as u64)
            .map_or(out.redline_style, |style| style as u8);
        out.flash_speed = bounded(&lighting["FlashSpeed"], 1., 0.25, 3.);
        out.flash_intensity = bounded(&lighting["FlashIntensity"], 1., 0., 1.);
        out.palette_in_telemetry = lighting["UsePerLedRpm"].as_bool().unwrap_or(false);
        if let Some(values) = raw["Colours"].as_array().filter(|items| items.len() == 10) {
            for (destination, value) in out.wheel_palette.iter_mut().zip(values) {
                *destination = colour(value, destination);
            }
        }
        out.max_rpm = number(&raw["MaxRpm"], out.max_rpm).max(500);
        out.idle_rpm = number(&raw["IdleRpm"], out.idle_rpm).min(out.max_rpm - 1);
    }
    out
}

pub fn start(app: &std::sync::Arc<crate::state::AppState>) {
    crate::devices::firmware::start(&app);
    crate::devices::wheels::start(app);
    output::start(app);
}
