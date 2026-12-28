mod axis;
mod handbrake;
pub mod haptics;
mod settings;
mod shifter;
pub mod stalks;
pub mod tablet;

pub use axis::*;
pub use handbrake::*;
use serde::{Deserialize, Serialize};
pub use settings::*;
pub use shifter::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub id: String,
    pub device: String,
    pub label: String,
    pub button: usize,
    pub key: String,
    pub mode: String,
    pub milliseconds: u64,
    #[serde(default)]
    pub virtual_button: Option<u8>,
    /// The driver's own name for the button, such as "Horn".
    #[serde(default)]
    pub name: String,
    /// The game this is for: empty for every game, "trucks" for both truck games.
    #[serde(default)]
    pub game: String,
    /// The game action whose key this follows, such as "horn". Empty keeps `key`.
    #[serde(default)]
    pub action: String,
}

/// Feeds every assigned pedal and handbrake axis to the fault monitor.
#[cfg(any(windows, target_os = "linux"))]
pub fn check_health(
    monitor: &mut health::Monitor,
    settings: &Settings,
    axes: &[Axis],
    now: std::time::Instant,
) -> Vec<health::Alert> {
    let pedals = ["Throttle", "Brake", "Clutch"]
        .into_iter()
        .zip(settings.virtual_pedals.axes.iter())
        .map(|(name, binding)| (name, binding.source.as_str(), binding.invert));
    let assigned: Vec<_> = pedals
        .chain([(
            "Handbrake",
            settings.handbrake.source.as_str(),
            settings.handbrake.invert,
        )])
        .filter(|(_, source, _)| !source.is_empty())
        .map(|(name, source, invert)| {
            let reading = axes
                .iter()
                .find(|axis| axis.id == source && axis.max > axis.min)
                .map(|axis| {
                    let ratio = ((f64::from(axis.raw) - f64::from(axis.min))
                        / (f64::from(axis.max) - f64::from(axis.min)))
                    .clamp(0.0, 1.0);
                    (if invert { 1.0 - ratio } else { ratio }, axis.raw)
                });
            (name, source, reading)
        })
        .collect();
    monitor.observe(&assigned, now)
}

pub mod health;

#[derive(Clone, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub button_count: usize,
}

#[derive(Clone, Serialize)]
pub struct Press {
    pub sequence: u64,
    pub device: String,
    pub label: String,
    pub button: usize,
}

#[derive(Clone, Serialize)]
pub struct Axis {
    pub id: String,
    pub device_id: String,
    pub standard_axis: Option<char>,
    pub device: String,
    pub name: String,
    pub raw: i32,
    pub min: i32,
    pub max: i32,
}

#[derive(Clone, Default, Serialize)]
pub struct InputTiming {
    pub direct_input_ms: Option<u32>,
    pub direct_input_device: Option<String>,
    pub vjoy_ms: Option<u32>,
}

#[cfg(windows)]
fn slow_input_ms(elapsed: std::time::Duration) -> Option<u32> {
    const THRESHOLD_MS: u128 = 50;
    let ms = elapsed.as_millis();
    (ms >= THRESHOLD_MS).then(|| u32::try_from(ms).unwrap_or(u32::MAX))
}

#[derive(Clone, Serialize)]
pub struct View {
    pub settings: Settings,
    pub devices: Vec<Device>,
    pub last_press: Option<Press>,
    pub axes: Vec<Axis>,
    pub axis_sample_gap_ms: Option<u32>,
    pub timing: InputTiming,
    pub virtual_status: String,
    pub virtual_button_capacity: Option<usize>,
    pub required_virtual_buttons: u8,
    pub keyboard_status: String,
    pub shifter_gear: Option<usize>,
    pub shifter_conflict: bool,
    pub handbrake_pressed: bool,
    pub pedal_trace: [Option<PedalSample>; 3],
    pub alerts: Vec<health::Alert>,
    pub note: String,
}

pub struct Store {
    path: PathBuf,
    /// Thrustmaster and Logitech gear among the game controllers.
    pub racing: Vec<crate::devices::DeviceSummary>,
    /// USB vendor and product of each game controller in iew.devices.
    pub usb: std::collections::HashMap<String, (u16, u16)>,
    /// Buttons held down right now, as (controller, button number).
    pub held: Vec<(String, usize)>,
    pub view: View,
    error: Option<String>,
}

impl Store {
    pub fn open(path: PathBuf, legacy: Option<&Path>) -> Self {
        let mut view = View {
            settings: Settings::default(),
            devices: Vec::new(),
            last_press: None,
            axes: Vec::new(),
            axis_sample_gap_ms: None,
            timing: InputTiming::default(),
            virtual_status: "vJoy output is off".into(),
            virtual_button_capacity: None,
            required_virtual_buttons: 0,
            keyboard_status: String::new(),
            shifter_gear: None,
            shifter_conflict: false,
            handbrake_pressed: false,
            pedal_trace: [None; 3],
            alerts: Vec::new(),
            note: "Waiting for controller input".into(),
        };
        let mut error = None;
        match crate::app::migration::load_ini(&path, "Mapping") {
            Ok(Some(settings)) => view.settings = settings,
            Ok(None) => {
                if let Some(raw) =
                    legacy.and_then(|path| crate::app::migration::read_json(path).ok())
                {
                    view.settings = migrate(&raw);
                    if let Err(reason) = crate::app::migration::save_ini(
                        &path,
                        "Mapping",
                        &view.settings,
                        Some(&raw),
                    ) {
                        error = Some(reason);
                    }
                }
            }
            Err(reason) => error = Some(reason),
        }
        if let Some(reason) = &error {
            view.note = format!("Input settings are unavailable: {reason}");
        }
        Self {
            path,
            racing: Vec::new(),
            usb: Default::default(),
            held: Vec::new(),
            view,
            error,
        }
    }

    pub fn save_mapping(&mut self, mut settings: Settings) -> Result<(), String> {
        settings.virtual_pedals = self.view.settings.virtual_pedals.clone();
        settings.shifter = self.view.settings.shifter.clone();
        settings.handbrake = self.view.settings.handbrake.clone();
        self.save(settings)
    }

    /// Replaces the output options and the maps of every controller in `replaced`.
    pub fn import_mapping(&mut self, shared: Settings, replaced: &[String]) -> Result<(), String> {
        let mut settings = self.view.settings.clone();
        settings.enabled = shared.enabled;
        settings.game_only = shared.game_only;
        settings.games = shared.games;
        settings.virtual_buttons_enabled = shared.virtual_buttons_enabled;
        settings
            .bindings
            .retain(|binding| !replaced.contains(&binding.device));
        settings.bindings.extend(shared.bindings);
        self.save(settings)
    }

    pub fn mirror_buttons(&mut self, device_id: &str, limit: u8) -> Result<usize, String> {
        let device = self
            .view
            .devices
            .iter()
            .find(|device| device.id == device_id)
            .ok_or("Connect the controller before mirroring its buttons.")?;
        if device.name.to_ascii_lowercase().contains("vjoy") {
            return Err("Choose a physical controller.".into());
        }
        let mut settings = self.view.settings.clone();
        let added = settings.mirror_buttons(device, limit)?;
        if added > 0 {
            self.save(settings)?;
        }
        Ok(added)
    }

    pub fn save_virtual_pedals(&mut self, pedals: VirtualPedals) -> Result<(), String> {
        if pedals.axes.iter().any(|axis| axis.deadzone_percent > 100) {
            return Err("Pedal deadzones must be between 0% and 100%.".into());
        }
        if pedals
            .axes
            .iter()
            .any(|axis| !(-100..=100).contains(&axis.curve) || axis.smoothing_ms > 500)
        {
            return Err("Check the pedal curve and smoothing values.".into());
        }
        if pedals
            .axes
            .iter()
            .any(|axis| axis.high > 1000 || (axis.high > 0 && axis.low >= axis.high))
        {
            return Err("Calibrate that pedal again.".into());
        }
        if pedals.enabled && pedals.axes.iter().all(|axis| axis.source.is_empty()) {
            return Err("Select at least one physical pedal axis to enable vJoy.".into());
        }
        let mut settings = self.view.settings.clone();
        settings.virtual_pedals = pedals;
        self.save(settings)
    }

    pub fn save_shifter(&mut self, shifter: Shifter) -> Result<(), String> {
        shifter.validate()?;
        let mut settings = self.view.settings.clone();
        settings.shifter = shifter;
        self.save(settings)
    }

    pub fn save_handbrake(&mut self, handbrake: Handbrake) -> Result<(), String> {
        if handbrake.virtual_axis >= 5
            || !(1..=128).contains(&handbrake.virtual_button)
            || !(1..=100).contains(&handbrake.threshold)
        {
            return Err(
                "Choose a valid vJoy axis or button and a threshold between 1% and 100%.".into(),
            );
        }
        if handbrake.enabled && handbrake.source.is_empty() {
            return Err("Select a physical axis before enabling handbrake output.".into());
        }
        let mut settings = self.view.settings.clone();
        settings.handbrake = handbrake;
        self.save(settings)
    }

    fn save(&mut self, settings: Settings) -> Result<(), String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        if settings.bindings.len() > 1024
            || settings.bindings.iter().any(|item| {
                !(1..=128).contains(&item.button)
                    || item.device.is_empty()
                    || item
                        .virtual_button
                        .is_some_and(|button| !(1..=128).contains(&button))
                    || !(25..=1000).contains(&item.milliseconds)
            })
        {
            return Err("Check the controller, button number and pulse duration.".into());
        }
        if settings.handbrake.enabled
            && settings.handbrake.mode == HandbrakeMode::Button
            && settings.shifter.enabled
            && settings
                .shifter
                .source_buttons
                .into_iter()
                .zip(settings.shifter.output_buttons)
                .any(|(source, output)| source != 0 && output == settings.handbrake.virtual_button)
        {
            return Err("That vJoy button is already assigned to a shifter gear.".into());
        }
        write(&self.path, &settings)?;
        self.view.settings = settings;
        Ok(())
    }
}

pub fn keycode(name: &str) -> Option<u16> {
    let upper = name.trim().to_ascii_uppercase();
    let single = upper
        .strip_prefix("KEY")
        .or_else(|| upper.strip_prefix("DIGIT"))
        .or_else(|| {
            upper
                .strip_prefix('D')
                .filter(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        })
        .unwrap_or(&upper);
    if single.len() == 1 && single.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(single.as_bytes()[0] as u16);
    }
    if let Some(n) = upper
        .strip_prefix('F')
        .and_then(|n| n.parse::<u16>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        return Some(0x6f + n);
    }
    if let Some(number) = upper
        .strip_prefix("NUMPAD")
        .and_then(|text| text.parse::<u16>().ok())
        .filter(|n| *n < 10)
    {
        return Some(0x60 + number);
    }
    Some(match upper.as_str() {
        "SPACE" => 0x20,
        "ENTER" | "RETURN" => 0x0d,
        "ESCAPE" => 0x1b,
        "TAB" => 9,
        "ARROWLEFT" | "LEFT" => 0x25,
        "ARROWUP" | "UP" => 0x26,
        "ARROWRIGHT" | "RIGHT" => 0x27,
        "ARROWDOWN" | "DOWN" => 0x28,
        "ALTLEFT" | "LEFTALT" => 0xa4,
        "ALTRIGHT" | "RIGHTALT" => 0xa5,
        "CONTROLLEFT" | "LEFTCTRL" | "LEFTCONTROL" | "CTRL" | "CONTROL" => 0xa2,
        "CONTROLRIGHT" | "RIGHTCTRL" | "RIGHTCONTROL" => 0xa3,
        "SHIFT" => 0xa0,
        "ALT" => 0xa4,
        "SHIFTRIGHT" | "RIGHTSHIFT" => 0xa1,
        "INSERT" => 0x2d,
        "DELETE" => 0x2e,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PRIOR" => 0x21,
        "PAGEDOWN" | "NEXT" => 0x22,
        "NUMLOCK" => 0x90,
        "SCROLLLOCK" => 0x91,
        "CAPSLOCK" => 0x14,
        "PAUSE" => 0x13,
        "NUMPADADD" | "ADD" => 0x6b,
        "NUMPADSUBTRACT" | "SUBTRACT" => 0x6d,
        "NUMPADDECIMAL" | "DECIMAL" => 0x6e,
        "BACKQUOTE" | "OEM3" => 0xc0,
        "EQUAL" | "=" | "OEMPLUS" => 0xbb,
        "SHIFTLEFT" | "LEFTSHIFT" => 0xa0,
        "BACKSLASH" | "\\" | "OEM5" => 0xdc,
        "SEMICOLON" | "OEM1" => 0xba,
        "QUOTE" | "OEM7" => 0xde,
        "NUMPADDIVIDE" | "DIVIDE" => 0x6f,
        "NUMPADMULTIPLY" | "MULTIPLY" => 0x6a,
        "BACKSPACE" => 8,
        "BRACKETLEFT" | "[" | "OEM4" => 0xdb,
        "BRACKETRIGHT" | "]" | "OEM6" => 0xdd,
        "MINUS" | "-" | "OEMMINUS" => 0xbd,
        "PERIOD" | "." | "OEMPERIOD" => 0xbe,
        "COMMA" | "," | "OEMCOMMA" => 0xbc,
        "SLASH" | "/" | "OEM2" => 0xbf,
        _ => return None,
    })
}

pub fn start(app: &Arc<crate::state::AppState>, window: isize) {
    #[cfg(windows)]
    {
        let state = Arc::downgrade(app);
        crate::spawn_named("input", move || {
            windows_input::run(state.clone(), window);
            if let Some(app) = state.upgrade() {
                app.input_stopped
                    .store(true, std::sync::atomic::Ordering::Release);
            }
        });
    }
    #[cfg(target_os = "linux")]
    {
        let _ = window;
        let state = Arc::downgrade(app);
        crate::spawn_named("input", move || {
            linux::run(state.clone());
            if let Some(app) = state.upgrade() {
                app.input_stopped
                    .store(true, std::sync::atomic::Ordering::Release);
            }
        });
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = window;
        let mut input = app.input.write();
        input.view.note = "Controller mapping is currently available on Windows".into();
        input.view.virtual_status = "vJoy is available on Windows".into();
    }
}

#[cfg(windows)]
mod windows_input;

#[cfg(windows)]
mod vjoy;

#[cfg(target_os = "linux")]
pub(crate) mod linux;

#[cfg(target_os = "linux")]
mod linux_keyboard;

#[cfg(any(windows, target_os = "linux"))]
mod key_state;

#[cfg(test)]
mod tests;
