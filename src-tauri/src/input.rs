use serde::{Deserialize, Serialize};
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
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualAxis {
    pub source: String,
    pub invert: bool,
    pub deadzone_percent: u8,
    /// -100..=100. Positive is gentler at the start of travel, 0 is linear.
    pub curve: i8,
    pub smoothing_ms: u16,
    /// Largest output change in percent per second. 0 is unlimited.
    pub rate_limit: u16,
}

#[cfg(any(windows, target_os = "linux", test))]
impl VirtualAxis {
    fn output_fraction(&self, axis: &Axis) -> Option<f64> {
        if axis.min >= axis.max {
            return None;
        }
        let ratio = ((f64::from(axis.raw) - f64::from(axis.min))
            / (f64::from(axis.max) - f64::from(axis.min)))
        .clamp(0.0, 1.0);
        let travel = if self.invert { 1.0 - ratio } else { ratio };
        let deadzone = f64::from(self.deadzone_percent) / 100.0;
        let live = if travel <= deadzone {
            0.0
        } else {
            (travel - deadzone) / (1.0 - deadzone)
        };
        Some(if self.curve == 0 {
            live
        } else {
            live.powf(2_f64.powf(f64::from(self.curve) / 50.0))
        })
    }
}

/// What one pedal reads and what is actually sent after filtering.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct PedalSample {
    /// Physical travel after inversion only.
    pub travel: f64,
    /// Value sent to the virtual controller.
    pub output: f64,
}

/// Smoothing and rate limiting need the previous output.
#[cfg(any(windows, target_os = "linux", test))]
#[derive(Default)]
pub struct AxisFilter {
    previous: Option<(String, f64)>,
}

#[cfg(any(windows, target_os = "linux", test))]
impl AxisFilter {
    pub fn step(
        &mut self,
        binding: &VirtualAxis,
        axes: &[Axis],
        seconds: f64,
    ) -> Option<PedalSample> {
        let reading = axes
            .iter()
            .find(|axis| axis.id == binding.source)
            .and_then(|axis| Some((axis, binding.output_fraction(axis)?)));
        let Some((axis, target)) = reading else {
            self.previous = None;
            return None;
        };
        let mut output = target;
        if let Some((source, previous)) = &self.previous {
            if source == &binding.source {
                if binding.smoothing_ms > 0 {
                    let tau = f64::from(binding.smoothing_ms) / 1000.0;
                    output = previous + (target - previous) * (1.0 - (-seconds / tau).exp());
                    // Let the pedal reach exactly 0% and 100%.
                    if (target - output).abs() < 0.002 {
                        output = target;
                    }
                }
                if binding.rate_limit > 0 {
                    let step = f64::from(binding.rate_limit) / 100.0 * seconds;
                    output = output.clamp(previous - step, previous + step);
                }
            }
        }
        self.previous = Some((binding.source.clone(), output));
        let ratio = ((f64::from(axis.raw) - f64::from(axis.min))
            / (f64::from(axis.max) - f64::from(axis.min)))
        .clamp(0.0, 1.0);
        Some(PedalSample {
            travel: if binding.invert { 1.0 - ratio } else { ratio },
            output,
        })
    }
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

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualPedals {
    pub enabled: bool,
    pub axes: [VirtualAxis; 3],
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandbrakeMode {
    #[default]
    Axis,
    Button,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Handbrake {
    pub enabled: bool,
    pub source: String,
    pub invert: bool,
    pub mode: HandbrakeMode,
    pub virtual_axis: usize,
    pub virtual_button: u8,
    pub threshold: u8,
}

impl Default for Handbrake {
    fn default() -> Self {
        Self {
            enabled: false,
            source: String::new(),
            invert: false,
            mode: HandbrakeMode::Axis,
            virtual_axis: 0,
            virtual_button: 1,
            threshold: 50,
        }
    }
}

impl Handbrake {
    #[cfg(any(windows, target_os = "linux", test))]
    fn button_pressed(&self, travel: Option<f64>, was_pressed: bool) -> bool {
        let threshold = f64::from(self.threshold) / 100.;
        let release = f64::from(self.threshold.saturating_sub(5)) / 100.;
        travel.is_some_and(|value| {
            if was_pressed {
                value > release
            } else {
                value >= threshold
            }
        })
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shifter {
    pub enabled: bool,
    pub device: String,
    pub device_name: String,
    pub source_buttons: [u8; 8],
    pub output_buttons: [u8; 8],
    /// Raises the vJoy throttle for a moment on a downshift.
    pub blip: bool,
    pub blip_percent: u8,
    pub blip_ms: u16,
}

/// Watches the H-pattern for downshifts.
#[derive(Default)]
struct Blip {
    last_gear: Option<usize>,
    until: Option<Instant>,
}

impl Blip {
    /// The throttle to hold, from 0 to 1, while a blip is running. Gear 0 is
    /// reverse, and neutral between two gears is passed over.
    fn step(&mut self, gear: Option<usize>, shifter: &Shifter, now: Instant) -> Option<f64> {
        if let Some(gear) = gear {
            let down_one = self.last_gear == Some(gear + 1) && gear >= 1;
            if shifter.blip && down_one {
                self.until = Some(now + Duration::from_millis(shifter.blip_ms.min(1000).into()));
            }
            self.last_gear = Some(gear);
        }
        self.until
            .filter(|&until| shifter.blip && now < until)
            .map(|_| f64::from(shifter.blip_percent.min(100)) / 100.)
    }
}

impl Shifter {
    fn validate(&self) -> Result<(), String> {
        let mut physical = std::collections::BTreeSet::new();
        let mut virtual_buttons = std::collections::BTreeSet::new();
        for (source, output) in self.source_buttons.into_iter().zip(self.output_buttons) {
            if source > 128 || output > 128 {
                return Err("Use button numbers 1–128 or 0 for unassigned.".into());
            }
            if source > 0
                && output > 0
                && (!physical.insert(source) || !virtual_buttons.insert(output))
            {
                return Err("Each gear needs a different physical and vJoy button.".into());
            }
        }
        if self.enabled && (self.device.is_empty() || physical.is_empty()) {
            return Err(
                "Select a shifter and assign at least one gear before enabling vJoy.".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub game_only: bool,
    pub games: String,
    pub bindings: Vec<Binding>,
    pub virtual_pedals: VirtualPedals,
    pub virtual_buttons_enabled: bool,
    pub shifter: Shifter,
    pub handbrake: Handbrake,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            game_only: true,
            games: "amtrucks, eurotrucks2".into(),
            bindings: Vec::new(),
            virtual_pedals: VirtualPedals::default(),
            virtual_buttons_enabled: false,
            shifter: Shifter::default(),
            handbrake: Handbrake::default(),
        }
    }
}

impl Settings {
    pub fn required_virtual_buttons(&self) -> u8 {
        self.assigned_virtual_buttons().max().unwrap_or(0)
    }

    fn assigned_virtual_buttons(&self) -> impl Iterator<Item = u8> + '_ {
        self.bindings
            .iter()
            .filter_map(|binding| binding.virtual_button)
            .chain(
                self.shifter
                    .source_buttons
                    .into_iter()
                    .zip(self.shifter.output_buttons)
                    .filter(|(source, output)| self.shifter.enabled && *source > 0 && *output > 0)
                    .map(|(_, output)| output),
            )
            .chain(
                (self.handbrake.enabled && self.handbrake.mode == HandbrakeMode::Button)
                    .then_some(self.handbrake.virtual_button),
            )
    }

    fn mirror_buttons(&mut self, device: &Device, limit: u8) -> Result<usize, String> {
        if device.button_count == 0 {
            return Err("The controller did not report any buttons.".into());
        }
        let used: std::collections::BTreeSet<_> = self.assigned_virtual_buttons().collect();
        let missing: Vec<_> = (1..=device.button_count.min(128))
            .filter(|button| {
                !self.bindings.iter().any(|binding| {
                    binding.device == device.id
                        && binding.button == *button
                        && binding.virtual_button.is_some()
                })
            })
            .collect();
        let free: Vec<_> = (1..=limit)
            .filter(|button| !used.contains(button))
            .take(missing.len())
            .collect();
        if free.len() < missing.len() {
            return Err(format!(
                "{} buttons need outputs, but only {} of {limit} virtual button slots are free.",
                missing.len(),
                free.len()
            ));
        }
        let count = missing.len();
        for (button, target) in missing.into_iter().zip(free) {
            if let Some(existing) = self.bindings.iter_mut().find(|binding| {
                binding.device == device.id
                    && binding.button == button
                    && binding.virtual_button.is_none()
            }) {
                existing.virtual_button = Some(target);
            } else {
                self.bindings.push(Binding {
                    id: uuid::Uuid::new_v4().to_string(),
                    device: device.id.clone(),
                    label: device.name.clone(),
                    button,
                    key: String::new(),
                    mode: "Hold".into(),
                    milliseconds: 90,
                    virtual_button: Some(target),
                    name: String::new(),
                });
            }
        }
        Ok(count)
    }
}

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
        match crate::migration::load_ini(&path, "Mapping") {
            Ok(Some(settings)) => view.settings = settings,
            Ok(None) => {
                if let Some(raw) = legacy.and_then(|path| crate::migration::read_json(path).ok()) {
                    view.settings = migrate(&raw);
                    if let Err(reason) =
                        crate::migration::save_ini(&path, "Mapping", &view.settings, Some(&raw))
                    {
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
        if pedals.axes.iter().any(|axis| {
            !(-100..=100).contains(&axis.curve) || axis.smoothing_ms > 500 || axis.rate_limit > 2000
        }) {
            return Err("Check the pedal curve, smoothing and rate limit values.".into());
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

fn write(path: &Path, settings: &Settings) -> Result<(), String> {
    crate::migration::save_ini(path, "Mapping", settings, None)
}

fn migrate(data: &serde_json::Value) -> Settings {
    let text = |key| data[key].as_str().unwrap_or_default().to_owned();
    let bindings = data["Bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let button = item["Button"].as_u64()? as usize;
            let device = item["DeviceGuid"]
                .as_str()?
                .trim_matches(['{', '}'])
                .to_ascii_lowercase();
            if device.is_empty() || !(1..=128).contains(&button) {
                return None;
            }
            Some(Binding {
                id: uuid::Uuid::new_v4().to_string(),
                device,
                button,
                label: item["DeviceLabel"]
                    .as_str()
                    .unwrap_or("Imported controller")
                    .into(),
                key: item["Key"].as_str()?.into(),
                virtual_button: None,
                name: String::new(),
                mode: item["Mode"].as_str().unwrap_or("Hold").into(),
                milliseconds: item["PulseMilliseconds"]
                    .as_u64()
                    .unwrap_or(90)
                    .clamp(25, 1000),
            })
        })
        .collect();
    Settings {
        enabled: data["Enabled"].as_bool().unwrap_or(false),
        game_only: data["GameOnly"].as_bool().unwrap_or(true),
        games: text("AllowedProcesses"),
        bindings,
        virtual_pedals: VirtualPedals::default(),
        virtual_buttons_enabled: false,
        shifter: Shifter::default(),
        handbrake: Handbrake::default(),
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
mod windows_input {
    use super::{
        key_state::{enqueue, Contact, Pulses},
        *,
    };
    use std::{
        collections::{HashMap, HashSet},
        ffi::c_void,
        mem::size_of,
        sync::Weak,
        time::{Duration, Instant},
    };
    use windows::{
        core::Interface,
        Win32::{
            Devices::HumanInterfaceDevice as di,
            Foundation::{HINSTANCE, HWND},
            System::LibraryLoader::GetModuleHandleW,
        },
    };
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::{
            Input::KeyboardAndMouse as keyboard,
            WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
        },
    };

    struct Stick {
        info: Device,
        handle: di::IDirectInputDevice8W,
        buffered: bool,
        axes: Vec<(u32, Option<char>, String, i32, i32)>,
    }

    fn binding_device<'a>(
        devices: &'a HashMap<String, Stick>,
        binding: &Binding,
    ) -> Option<&'a Stick> {
        if let Some(device) = devices.get(&binding.device) {
            return Some(device);
        }
        let mut matches = devices
            .values()
            .filter(|stick| stick.info.name.eq_ignore_ascii_case(&binding.label));
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }

    unsafe extern "system" fn enumerate(
        device: *mut di::DIDEVICEINSTANCEW,
        list: *mut c_void,
    ) -> windows::core::BOOL {
        unsafe {
            (*list.cast::<Vec<di::DIDEVICEINSTANCEW>>()).push(*device);
        }
        windows::core::BOOL(1)
    }

    unsafe extern "system" fn enumerate_axis(
        object: *mut di::DIDEVICEOBJECTINSTANCEW,
        list: *mut c_void,
    ) -> windows::core::BOOL {
        unsafe { (*list.cast::<Vec<di::DIDEVICEOBJECTINSTANCEW>>()).push(*object) };
        windows::core::BOOL(1)
    }

    fn joystick_api() -> windows::core::Result<di::IDirectInput8W> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let mut pointer = std::ptr::null_mut();
            di::DirectInput8Create(
                HINSTANCE(instance.0),
                0x0800,
                &di::IDirectInput8W::IID,
                &mut pointer,
                None,
            )?;
            Ok(di::IDirectInput8W::from_raw(pointer))
        }
    }

    fn discover(api: &di::IDirectInput8W) -> windows::core::Result<Vec<di::DIDEVICEINSTANCEW>> {
        let mut attached = Vec::<di::DIDEVICEINSTANCEW>::new();
        unsafe {
            api.EnumDevices(
                di::DI8DEVCLASS_GAMECTRL,
                Some(enumerate),
                (&mut attached as *mut Vec<_>).cast(),
                di::DIEDFL_ATTACHEDONLY,
            )?;
        }
        Ok(attached)
    }

    /// Thrustmaster and Logitech entries for the device list.
    fn racing_gear(attached: &[di::DIDEVICEINSTANCEW]) -> Vec<crate::devices::DeviceSummary> {
        attached
            .iter()
            .flat_map(|entry| {
                let name = String::from_utf16_lossy(&entry.tszProductName);
                crate::devices::racing::describe(
                    &format!("{:?}", entry.guidInstance),
                    // The product GUID starts with the USB product and vendor numbers.
                    (entry.guidProduct.data1 & 0xffff) as u16,
                    (entry.guidProduct.data1 >> 16) as u16,
                    entry.dwDevType,
                    name.trim_end_matches('\0'),
                )
            })
            .collect()
    }

    fn apply_inventory(
        api: &di::IDirectInput8W,
        hwnd: HWND,
        devices: &mut HashMap<String, Stick>,
        attached: Vec<di::DIDEVICEINSTANCEW>,
    ) {
        let mut seen = HashSet::new();
        for entry in attached {
            let id = format!("{:?}", entry.guidInstance)
                .trim_matches(['{', '}'])
                .to_ascii_lowercase();
            seen.insert(id.clone());
            if devices.contains_key(&id) {
                continue;
            }
            let result = (|| -> windows::core::Result<Stick> {
                let mut joystick = None;
                unsafe {
                    api.CreateDevice(&entry.guidInstance, &mut joystick, None)?;
                }
                let handle = joystick.ok_or(windows::core::Error::from_hresult(
                    windows::core::HRESULT(0x80004005_u32 as i32),
                ))?;
                let mut capabilities = di::DIDEVCAPS {
                    dwSize: size_of::<di::DIDEVCAPS>() as u32,
                    ..Default::default()
                };
                let button_count = unsafe { handle.GetCapabilities(&mut capabilities) }
                    .map_or(0, |_| capabilities.dwButtons.min(128) as usize);
                let mut objects: Vec<di::DIOBJECTDATAFORMAT> = (0..128)
                    .map(|i| di::DIOBJECTDATAFORMAT {
                        pguid: &di::GUID_Button,
                        dwOfs: i,
                        dwType: di::DIDFT_BUTTON | (i << 8) | 0x8000_0000,
                        dwFlags: 0,
                    })
                    .collect();
                let mut axis_objects = Vec::<di::DIDEVICEOBJECTINSTANCEW>::new();
                unsafe {
                    let _ = handle.EnumObjects(
                        Some(enumerate_axis),
                        (&mut axis_objects as *mut Vec<_>).cast(),
                        di::DIDFT_ABSAXIS,
                    );
                }
                // Leave the existing 128 button offsets intact for buffered button events.
                objects.extend(axis_objects.iter().enumerate().map(|(index, axis)| {
                    di::DIOBJECTDATAFORMAT {
                        pguid: &axis.guidType,
                        dwOfs: 128 + index as u32 * 4,
                        dwType: axis.dwType & 0x00ff_ffff,
                        dwFlags: 0,
                    }
                }));
                let mut format = di::DIDATAFORMAT {
                    dwSize: size_of::<di::DIDATAFORMAT>() as u32,
                    dwObjSize: size_of::<di::DIOBJECTDATAFORMAT>() as u32,
                    dwFlags: di::DIDF_ABSAXIS,
                    dwDataSize: 128 + axis_objects.len() as u32 * 4,
                    dwNumObjs: objects.len() as u32,
                    rgodf: objects.as_mut_ptr(),
                };
                let buffered;
                let mut ranges = Vec::new();
                unsafe {
                    if handle.SetDataFormat(&mut format).is_err() {
                        // Preserve button mapping on drivers that reject a combined format.
                        format.dwFlags = 0;
                        format.dwDataSize = 128;
                        format.dwNumObjs = 128;
                        axis_objects.clear();
                        handle.SetDataFormat(&mut format)?;
                    }
                    for axis in &axis_objects {
                        let mut range = di::DIPROPRANGE {
                            diph: di::DIPROPHEADER {
                                dwSize: size_of::<di::DIPROPRANGE>() as u32,
                                dwHeaderSize: size_of::<di::DIPROPHEADER>() as u32,
                                dwObj: axis.dwType,
                                dwHow: di::DIPH_BYID,
                            },
                            lMin: 0,
                            lMax: 0,
                        };
                        let _ = handle
                            .GetProperty(4usize as *const windows::core::GUID, &mut range.diph);
                        let name = String::from_utf16_lossy(&axis.tszName)
                            .trim_end_matches('\0')
                            .to_owned();
                        let standard_axis = match axis.guidType {
                            di::GUID_XAxis => Some('x'),
                            di::GUID_YAxis => Some('y'),
                            di::GUID_ZAxis => Some('z'),
                            _ => None,
                        };
                        ranges.push((axis.dwType, standard_axis, name, range.lMin, range.lMax));
                    }
                    handle
                        .SetCooperativeLevel(hwnd, di::DISCL_NONEXCLUSIVE | di::DISCL_BACKGROUND)?;
                    let mut buffer = di::DIPROPDWORD {
                        diph: di::DIPROPHEADER {
                            dwSize: size_of::<di::DIPROPDWORD>() as u32,
                            dwHeaderSize: size_of::<di::DIPROPHEADER>() as u32,
                            dwObj: 0,
                            dwHow: di::DIPH_DEVICE,
                        },
                        dwData: 256,
                    };
                    // DirectInput encodes predefined properties as pointer-sized IDs.
                    buffered = handle
                        .SetProperty(1usize as *const windows::core::GUID, &mut buffer.diph)
                        .is_ok();
                    handle.Acquire()?;
                }
                let name = String::from_utf16_lossy(&entry.tszProductName)
                    .trim_end_matches('\0')
                    .to_owned();
                Ok(Stick {
                    info: Device {
                        id: id.clone(),
                        name,
                        button_count,
                    },
                    handle,
                    buffered,
                    axes: ranges,
                })
            })();
            if let Ok(stick) = result {
                devices.insert(id, stick);
            }
        }
        devices.retain(|id, _| seen.contains(id));
    }

    fn watch_devices(
        weak: Weak<crate::state::AppState>,
    ) -> std::sync::mpsc::Receiver<Vec<di::DIDEVICEINSTANCEW>> {
        use std::sync::{
            atomic::Ordering,
            mpsc::{sync_channel, TrySendError},
        };
        let (sender, receiver) = sync_channel(1);
        /// The controllers Windows has right now. Cheap, unlike asking DirectInput.
        fn plugged() -> Vec<usize> {
            use windows_sys::Win32::UI::Input::{
                GetRawInputDeviceList, RAWINPUTDEVICELIST, RIM_TYPEHID,
            };
            let size = size_of::<RAWINPUTDEVICELIST>() as u32;
            let mut count = 0;
            // SAFETY: a null list only asks for the count, and the second call is
            // given exactly that much room.
            unsafe {
                GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size);
                let mut list: Vec<RAWINPUTDEVICELIST> = vec![std::mem::zeroed(); count as usize];
                let found = GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size);
                if found == u32::MAX {
                    return Vec::new();
                }
                let mut ids: Vec<usize> = list
                    .iter()
                    .take(found as usize)
                    .filter(|device| device.dwType == RIM_TYPEHID)
                    .map(|device| device.hDevice as usize)
                    .collect();
                ids.sort_unstable();
                ids
            }
        }
        crate::spawn_named("input-joystick", move || {
            let Ok(api) = joystick_api() else {
                return;
            };
            // Listing controllers is slow, so it is only done when one comes or goes,
            // once more while it settles, and now and then in case that was missed.
            let mut seen = Vec::new();
            let mut scanned: Option<Instant> = None;
            let mut again = false;
            while let Some(app) = weak.upgrade() {
                if app.rgb_stop.load(Ordering::Acquire) {
                    break;
                }
                drop(app);
                let now = plugged();
                let changed = now != seen;
                if changed || again || scanned.is_none_or(|at| at.elapsed().as_secs() >= 30) {
                    match discover(&api) {
                        Ok(attached) => match sender.try_send(attached) {
                            Ok(()) => {
                                again = changed;
                                seen = now;
                                scanned = Some(Instant::now());
                            }
                            // Not taken yet: offer it again on the next look.
                            Err(TrySendError::Full(_)) => {}
                            Err(TrySendError::Disconnected(_)) => break,
                        },
                        Err(error) => tracing::warn!("DirectInput inventory scan: {error}"),
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        receiver
    }

    fn key_input(code: u16, down: bool) -> keyboard::INPUT {
        let scan =
            unsafe { keyboard::MapVirtualKeyW(u32::from(code), keyboard::MAPVK_VK_TO_VSC_EX) };
        let extended = scan >> 8 == 0xe0
            || matches!(code, 0x21..=0x28 | 0x2d | 0x2e | 0x6f | 0x90 | 0xa3 | 0xa5);
        let flags = (if down { 0 } else { keyboard::KEYEVENTF_KEYUP })
            | (if scan != 0 {
                keyboard::KEYEVENTF_SCANCODE
            } else {
                0
            })
            | (if extended {
                keyboard::KEYEVENTF_EXTENDEDKEY
            } else {
                0
            });
        keyboard::INPUT {
            r#type: keyboard::INPUT_KEYBOARD,
            Anonymous: keyboard::INPUT_0 {
                ki: keyboard::KEYBDINPUT {
                    wVk: if scan == 0 { code } else { 0 },
                    wScan: (scan & 0xff) as u16,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn send_batch(events: &[(u16, bool)]) -> usize {
        let inputs: Vec<_> = events
            .iter()
            .map(|&(key, down)| key_input(key, down))
            .collect();
        if inputs.is_empty() {
            return 0;
        }
        unsafe {
            keyboard::SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<keyboard::INPUT>() as i32,
            ) as usize
        }
    }

    fn is_modifier(code: u16) -> bool {
        matches!(code, 0xa0..=0xa5 | 0x5b | 0x5c)
    }

    fn foreground_game() -> Option<String> {
        let mut pid = 0;
        let mut name = [0u16; 1024];
        let mut size = name.len() as u32;
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let ok = QueryFullProcessImageNameW(handle, 0, name.as_mut_ptr(), &mut size);
            CloseHandle(handle);
            if ok == 0 {
                return None;
            }
        }
        let executable = String::from_utf16_lossy(&name[..size as usize]).to_ascii_lowercase();
        let file = executable
            .rsplit('\\')
            .next()
            .unwrap_or(&executable)
            .trim_end_matches(".exe");
        Some(file.to_owned())
    }

    pub fn run(weak: Weak<crate::state::AppState>, window: isize) {
        let Ok(api) = joystick_api() else {
            if let Some(state) = weak.upgrade() {
                state.input.write().view.note = "DirectInput could not start".into();
            }
            return;
        };
        let mut devices = HashMap::new();
        let inventory = watch_devices(weak.clone());
        let mut previous = HashSet::new();
        let mut held = HashSet::new();
        let mut toggles = HashSet::new();
        let mut contacts = HashMap::<String, Contact>::new();
        let mut momentary = HashMap::<String, Instant>::new();
        let mut pulses = HashMap::<u16, Pulses>::new();
        let mut virtual_pulse_until = [None::<Instant>; 128];
        let mut selectors = HashMap::<String, (bool, Instant)>::new();
        let mut last_allowed = false;
        let mut next_key_attempt = Instant::now();
        let mut last_output_error = Instant::now() - Duration::from_secs(2);
        let mut sequence = 0;
        let mut last_focus = Instant::now() - Duration::from_secs(1);
        let mut allowed = false;
        let mut foreground = None;
        let started = Instant::now();
        let mut stalk_runtime = crate::stalks::Runtime::default();
        let mut last_stalk = None;
        let mut stalk_status = "";
        let mut last_stalk_scan = Instant::now() - Duration::from_secs(1);
        let mut device_data = Vec::<i32>::new();
        let virtual_output = super::vjoy::Worker::start(weak.clone());
        let mut virtual_was_enabled = false;
        let mut filters: [AxisFilter; 3] = Default::default();
        let mut pedal_trace = [None; 3];
        let mut last_filtered = Instant::now();
        let mut monitor = health::Monitor::default();
        let mut held_handbrake = false;
        let mut blip = Blip::default();
        let mut previous_handbrake: Option<(String, bool, u8, u8)> = None;
        let mut last_axes = Instant::now() - Duration::from_millis(16);
        while let Some(state) = weak.upgrade() {
            if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            if let Ok(attached) = inventory.try_recv() {
                let racing = racing_gear(&attached);
                let usb = attached
                    .iter()
                    .map(|entry| {
                        let id = format!("{:?}", entry.guidInstance)
                            .trim_matches(['{', '}'])
                            .to_ascii_lowercase();
                        let product = entry.guidProduct.data1;
                        (id, ((product & 0xffff) as u16, (product >> 16) as u16))
                    })
                    .collect();
                apply_inventory(&api, HWND(window as *mut c_void), &mut devices, attached);
                let mut store = state.input.write();
                store.racing = racing;
                store.usb = usb;
                store.view.devices = devices.values().map(|stick| stick.info.clone()).collect();
                store.view.devices.sort_by(|a, b| a.name.cmp(&b.name));
                store.view.note = format!("{} DirectInput devices connected", devices.len());
            }
            let mut pressed = HashSet::new();
            let mut pressed_edges = HashMap::<_, usize>::new();
            let mut released_edges = HashMap::<_, usize>::new();
            let settings = state.input.read().view.settings.clone();
            let virtual_pedals = &settings.virtual_pedals;
            let handbrake = &settings.handbrake;
            let handbrake_button = (handbrake.enabled
                && handbrake.mode == HandbrakeMode::Button
                && (1..=128).contains(&handbrake.virtual_button))
            .then_some(handbrake.virtual_button);
            let digital_enabled = settings.virtual_buttons_enabled
                || settings.shifter.enabled
                || handbrake_button.is_some();
            let virtual_enabled = virtual_pedals.enabled || digital_enabled || handbrake.enabled;
            let publish_axes = last_axes.elapsed() >= Duration::from_millis(16);
            let mut axes = Vec::new();
            for (id, stick) in &devices {
                // Avoid polling the virtual device while feeding it. Some vJoy
                // driver versions can block clients waiting on the same device.
                if virtual_enabled && stick.info.name.to_ascii_lowercase().contains("vjoy") {
                    continue;
                }
                device_data.resize(32 + stick.axes.len(), 0);
                device_data.fill(0);
                let read_started = Instant::now();
                let read = unsafe {
                    let _ = stick.handle.Poll();
                    if stick.buffered {
                        let mut data = [di::DIDEVICEOBJECTDATA::default(); 256];
                        let mut count = data.len() as u32;
                        if stick
                            .handle
                            .GetDeviceData(
                                size_of::<di::DIDEVICEOBJECTDATA>() as u32,
                                data.as_mut_ptr(),
                                &mut count,
                                0,
                            )
                            .is_ok()
                        {
                            for edge in data
                                .iter()
                                .take(count as usize)
                                .filter(|edge| edge.dwOfs < 128)
                            {
                                let control = (id.clone(), edge.dwOfs as usize + 1);
                                if edge.dwData & 0x80 != 0 {
                                    *pressed_edges.entry(control).or_default() += 1;
                                } else {
                                    *released_edges.entry(control).or_default() += 1;
                                }
                            }
                        }
                    }
                    stick.handle.GetDeviceState(
                        (device_data.len() * 4) as u32,
                        device_data.as_mut_ptr().cast(),
                    )
                };
                if read.is_err() {
                    unsafe {
                        let _ = stick.handle.Acquire();
                    }
                }
                if let Some(ms) = super::slow_input_ms(read_started.elapsed()) {
                    let mut store = state.input.write();
                    store.view.timing.direct_input_ms = Some(ms);
                    store.view.timing.direct_input_device = Some(stick.info.name.clone());
                }
                if read.is_err() {
                    continue;
                }
                if (publish_axes || virtual_pedals.enabled || handbrake.enabled)
                    && !stick.info.name.to_ascii_lowercase().contains("vjoy")
                {
                    for ((object, standard_axis, name, min, max), raw) in
                        stick.axes.iter().zip(&device_data[32..])
                    {
                        axes.push(Axis {
                            id: format!("{id}:{object}"),
                            device_id: id.clone(),
                            standard_axis: *standard_axis,
                            device: stick.info.name.clone(),
                            name: name.clone(),
                            raw: *raw,
                            min: *min,
                            max: *max,
                        });
                    }
                }
                for (index, value) in device_data[..32]
                    .iter()
                    .flat_map(|word| word.to_ne_bytes())
                    .enumerate()
                {
                    if value & 0x80 != 0 {
                        pressed.insert((id.clone(), index + 1));
                    }
                }
            }
            if let Some((id, button)) = pressed_edges
                .keys()
                .next()
                .or_else(|| pressed.difference(&previous).next())
            {
                sequence += 1;
                state.input.write().view.last_press = Some(Press {
                    sequence,
                    device: id.clone(),
                    label: devices[id].info.name.clone(),
                    button: *button,
                });
            }
            if last_focus.elapsed() >= Duration::from_millis(20) {
                foreground = foreground_game();
                allowed = !settings.game_only
                    || foreground.as_ref().is_some_and(|file| {
                        settings
                            .games
                            .split([',', ';', '\n'])
                            .map(str::trim)
                            .any(|game| game.trim_end_matches(".exe").eq_ignore_ascii_case(file))
                    });
                last_focus = Instant::now();
            }
            let mut virtual_buttons = [false; 128];
            if settings.virtual_buttons_enabled {
                for binding in &settings.bindings {
                    let Some(target) = binding
                        .virtual_button
                        .filter(|button| (1..=128).contains(button))
                    else {
                        continue;
                    };
                    if let Some(stick) = binding_device(&devices, binding)
                        .filter(|stick| !stick.info.name.to_ascii_lowercase().contains("vjoy"))
                    {
                        let source = (stick.info.id.clone(), binding.button);
                        let index = usize::from(target - 1);
                        if pressed_edges.contains_key(&source) {
                            virtual_pulse_until[index] =
                                Some(Instant::now() + Duration::from_millis(45));
                        }
                        virtual_buttons[index] |= pressed.contains(&source);
                    }
                }
                let now = Instant::now();
                for (button, deadline) in virtual_buttons.iter_mut().zip(virtual_pulse_until) {
                    *button |= deadline.is_some_and(|until| until > now);
                }
            } else {
                virtual_pulse_until = [None; 128];
            }

            let shifter = &settings.shifter;
            let device = devices
                .get(&shifter.device)
                .or_else(|| {
                    let mut matches = devices.values().filter(|stick| {
                        !shifter.device_name.is_empty()
                            && stick.info.name.eq_ignore_ascii_case(&shifter.device_name)
                    });
                    let first = matches.next()?;
                    matches.next().is_none().then_some(first)
                })
                .filter(|stick| !stick.info.name.to_ascii_lowercase().contains("vjoy"));
            let mut active =
                shifter
                    .source_buttons
                    .iter()
                    .enumerate()
                    .filter_map(|(index, &button)| {
                        (button != 0
                            && device.is_some_and(|stick| {
                                pressed.contains(&(stick.info.id.clone(), usize::from(button)))
                            }))
                        .then_some(index)
                    });
            let gear = active.next();
            let conflict = active.next().is_some();
            if shifter.enabled {
                for &button in &shifter.output_buttons {
                    if (1..=128).contains(&button) {
                        virtual_buttons[usize::from(button - 1)] = false;
                    }
                }
                if let Some(button) = gear
                    .filter(|_| !conflict)
                    .map(|index| shifter.output_buttons[index])
                    .filter(|button| (1..=128).contains(button))
                {
                    virtual_buttons[usize::from(button - 1)] = true;
                }
            }
            let handbrake_travel = if handbrake.enabled {
                axes.iter()
                    .find(|axis| axis.id == handbrake.source)
                    .and_then(|axis| {
                        if axis.max <= axis.min {
                            return None;
                        }
                        let travel = ((f64::from(axis.raw) - f64::from(axis.min))
                            / (f64::from(axis.max) - f64::from(axis.min)))
                        .clamp(0., 1.);
                        Some(if handbrake.invert {
                            1. - travel
                        } else {
                            travel
                        })
                    })
            } else {
                None
            };
            if let Some(button) = handbrake_button {
                let changed = previous_handbrake.as_ref().is_none_or(|previous| {
                    previous.0 != handbrake.source
                        || previous.1 != handbrake.invert
                        || previous.2 != handbrake.threshold
                        || previous.3 != button
                });
                if changed {
                    held_handbrake = false;
                    previous_handbrake = Some((
                        handbrake.source.clone(),
                        handbrake.invert,
                        handbrake.threshold,
                        button,
                    ));
                }
                held_handbrake = handbrake.button_pressed(handbrake_travel, held_handbrake);
                virtual_buttons[usize::from(button - 1)] = held_handbrake;
            } else {
                held_handbrake = false;
                previous_handbrake = None;
            }
            let handbrake_axis = (handbrake.enabled
                && handbrake.mode == HandbrakeMode::Axis
                && handbrake.virtual_axis < 5)
                .then_some((handbrake.virtual_axis, handbrake_travel));
            let filtered_at = Instant::now();
            let seconds = filtered_at
                .duration_since(last_filtered)
                .as_secs_f64()
                .min(0.1);
            // Axes are only collected on publish ticks unless output is live.
            if publish_axes || virtual_pedals.enabled || handbrake.enabled {
                for ((filter, sample), binding) in filters
                    .iter_mut()
                    .zip(pedal_trace.iter_mut())
                    .zip(&virtual_pedals.axes)
                {
                    *sample = filter.step(binding, &axes, seconds);
                }
                last_filtered = filtered_at;
            }
            if virtual_enabled || virtual_was_enabled {
                let mut inputs = pedal_trace.map(|sample| sample.map(|sample| sample.output));
                // Only ever adds to the driver's own throttle.
                let gear = gear.filter(|_| !conflict);
                if let Some(level) = blip.step(gear, shifter, Instant::now()) {
                    inputs[0] = inputs[0].map(|throttle| throttle.max(level));
                }
                virtual_output.submit(super::vjoy::Sample {
                    pedals_enabled: virtual_pedals.enabled,
                    inputs,
                    buttons_enabled: digital_enabled,
                    buttons: virtual_buttons,
                    handbrake_axis,
                    handbrake_button,
                });
                virtual_was_enabled = virtual_enabled;
            }
            if publish_axes {
                let alerts = check_health(&mut monitor, &settings, &axes, Instant::now());
                axes.sort_by(|a, b| (&a.device, &a.name).cmp(&(&b.device, &b.name)));
                let mut store = state.input.write();
                let now = Instant::now();
                let gap = now.duration_since(last_axes);
                if !store.view.axes.is_empty() && gap >= Duration::from_millis(100) {
                    store.view.axis_sample_gap_ms =
                        Some(gap.as_millis().min(u32::MAX as u128) as u32);
                }
                store.view.axes = axes;
                store.held = pressed.iter().cloned().collect();
                store.view.pedal_trace = pedal_trace;
                store.view.alerts = alerts;
                store.view.shifter_gear = gear.filter(|_| !conflict);
                store.view.shifter_conflict = conflict;
                store.view.handbrake_pressed = held_handbrake;
                last_axes = now;
            }
            let mut wanted = HashSet::new();
            let stalk_settings = state.stalks.read().settings.clone();
            let truck_focused = foreground
                .as_deref()
                .is_some_and(|name| matches!(name, "amtrucks" | "eurotrucks2"));
            let stalk = if let Some(id) = &stalk_settings.device {
                devices.get(id)
            } else {
                devices
                    .values()
                    .find(|stick| {
                        stick
                            .info
                            .name
                            .to_ascii_lowercase()
                            .contains("multi-function stalk")
                    })
                    .or_else(|| {
                        settings
                            .bindings
                            .iter()
                            .find(|binding| binding.label.to_ascii_lowercase().contains("stalk"))
                            .and_then(|binding| devices.get(&binding.device))
                    })
            };
            let stalk_status_now = if !stalk_settings.enabled {
                "Stalk assistance is off"
            } else if stalk.is_none() {
                "Waiting for a MOZA indicator stalk"
            } else if !settings.enabled {
                "Enable keyboard output in Button mapping"
            } else if !truck_focused || !allowed {
                "Waiting for ATS or ETS2 in the foreground"
            } else {
                "Stalk assistance active"
            };
            if stalk_status != stalk_status_now
                || last_stalk_scan.elapsed() > Duration::from_secs(1)
            {
                let mut store = state.stalks.write();
                store.status = stalk_status_now.into();
                store.device_name = stalk.map(|stick| stick.info.name.clone());
                stalk_status = stalk_status_now;
                last_stalk_scan = Instant::now();
            }
            if settings.enabled && allowed {
                if let Some(stick) = stalk.filter(|_| stalk_settings.enabled && truck_focused) {
                    let id = &stick.info.id;
                    if last_stalk.as_ref() != Some(id) {
                        stalk_runtime = crate::stalks::Runtime::default();
                    }
                    let actual = |button| pressed.contains(&(id.clone(), button));
                    let rising = |button| {
                        last_stalk.as_ref() == Some(id)
                            && (pressed_edges.contains_key(&(id.clone(), button))
                                || actual(button) && !previous.contains(&(id.clone(), button)))
                    };
                    let overridden = |button| {
                        settings.bindings.iter().any(|binding| {
                            binding.button == button
                                && binding
                                    .key
                                    .split('+')
                                    .any(|key| keycode(key.trim()).is_some())
                                && binding_device(&devices, binding)
                                    .is_some_and(|device| device.info.id == *id)
                        })
                    };
                    let telemetry = state.telemetry.read();
                    wanted.extend(
                        stalk_runtime
                            .tick(
                                &stalk_settings,
                                started.elapsed().as_millis() as u64,
                                actual,
                                rising,
                                overridden,
                                &telemetry,
                            )
                            .into_iter()
                            .filter_map(|action| {
                                stalk_settings.keys.get(action).and_then(|key| keycode(key))
                            }),
                    );
                    last_stalk = Some(id.clone());
                } else {
                    last_stalk = None;
                }
                let selector_status = state.telemetry.read().selectors;
                for binding in &settings.bindings {
                    let codes = || binding.key.split('+').filter_map(|key| keycode(key.trim()));
                    if codes().next().is_none() {
                        continue;
                    }
                    let Some(device) = binding_device(&devices, binding) else {
                        continue;
                    };
                    let guid = &device.info.id;
                    let control = (guid.clone(), binding.button);
                    let now = pressed.contains(&control);
                    let was = previous.contains(&control);
                    let rises = pressed_edges
                        .get(&control)
                        .copied()
                        .unwrap_or(usize::from(now && !was));
                    let falls = released_edges
                        .get(&control)
                        .copied()
                        .unwrap_or(usize::from(!now && was));
                    let rose = rises > 0;
                    if let Some(index) = binding
                        .mode
                        .strip_prefix("Selector ")
                        .and_then(|text| text.chars().next())
                        .and_then(|c| c.to_digit(10))
                        .filter(|index| (1..=2).contains(index))
                    {
                        if !truck_focused || !devices.contains_key(guid) {
                            selectors.remove(&binding.id);
                            continue;
                        }
                        let desired = now ^ binding.mode.to_ascii_lowercase().ends_with("inverted");
                        if now != was || !last_allowed {
                            selectors.insert(binding.id.clone(), (desired, Instant::now()));
                        }
                        if let Some((wanted, started)) = selectors.get(&binding.id).copied() {
                            if started.elapsed() > Duration::from_secs(1) {
                                selectors.remove(&binding.id);
                            } else if let Some(actual) = selector_status[(index - 1) as usize] {
                                selectors.remove(&binding.id);
                                if actual != wanted {
                                    enqueue(
                                        &mut pulses,
                                        codes(),
                                        Duration::from_millis(binding.milliseconds),
                                        1,
                                    );
                                }
                            }
                        }
                        continue;
                    }
                    let timestamp = Instant::now();
                    let press = binding.mode == "Press"
                        && rose
                        && (last_allowed || pressed_edges.contains_key(&control))
                        && momentary.get(&binding.id).is_none_or(|last| {
                            timestamp.duration_since(*last) >= Duration::from_millis(60)
                        });
                    let switched = binding.mode == "Switch"
                        && contacts
                            .entry(binding.id.clone())
                            .or_insert(Contact {
                                candidate: now,
                                settled: now,
                                changed: timestamp,
                            })
                            .settled_change(now, timestamp);
                    if press {
                        momentary.insert(binding.id.clone(), timestamp);
                    }
                    let duration = Duration::from_millis(binding.milliseconds);
                    match binding.mode.as_str() {
                        "Hold" if now => wanted.extend(codes()),
                        "Hold" if rose => enqueue(&mut pulses, codes(), duration, rises),
                        "Toggle" if rises % 2 == 1 => {
                            if !toggles.remove(&binding.id) {
                                toggles.insert(binding.id.clone());
                            }
                        }
                        "Pulse" => enqueue(&mut pulses, codes(), duration, rises),
                        "PulseBoth" => enqueue(&mut pulses, codes(), duration, rises + falls),
                        "Press" if press => enqueue(
                            &mut pulses,
                            codes(),
                            duration.max(Duration::from_millis(150)),
                            1,
                        ),
                        "Switch" if switched => enqueue(
                            &mut pulses,
                            codes(),
                            duration.max(Duration::from_millis(150)),
                            1,
                        ),
                        _ => {}
                    }
                    if binding.mode == "Toggle"
                        && toggles.contains(&binding.id)
                        && devices.contains_key(guid)
                    {
                        wanted.extend(codes());
                    }
                }
                let now = Instant::now();
                pulses.retain(|code, queue| {
                    let active = queue.advance(now);
                    if active {
                        wanted.insert(*code);
                    }
                    active
                        || !queue.pending.is_empty()
                        || queue.after.is_some_and(|after| now < after)
                });
            } else {
                toggles.clear();
                contacts.clear();
                momentary.clear();
                pulses.clear();
                selectors.clear();
                last_stalk = None;
            }
            if held != wanted && Instant::now() >= next_key_attempt {
                let mut releases: Vec<_> = held.difference(&wanted).copied().collect();
                let mut presses: Vec<_> = wanted.difference(&held).copied().collect();
                releases.sort_by_key(|key| (is_modifier(*key), *key));
                presses.sort_by_key(|key| (!is_modifier(*key), *key));
                let events: Vec<_> = releases
                    .into_iter()
                    .map(|key| (key, false))
                    .chain(presses.into_iter().map(|key| (key, true)))
                    .collect();
                let sent = send_batch(&events).min(events.len());
                for &(key, down) in &events[..sent] {
                    if down {
                        held.insert(key);
                    } else {
                        held.remove(&key);
                    }
                }
                if sent < events.len() {
                    next_key_attempt = Instant::now() + Duration::from_millis(70);
                    if last_output_error.elapsed() >= Duration::from_secs(2) {
                        let message = "Windows rejected a mapped key. If the game is elevated, run KimDog at the same privilege level.";
                        tracing::warn!("{message}");
                        state.input.write().view.note = message.into();
                        last_output_error = Instant::now();
                    }
                }
            }
            last_allowed = settings.enabled && allowed;
            previous = pressed;
            drop(state);
            std::thread::sleep(Duration::from_millis(4));
        }
        let mut releases: Vec<_> = held.into_iter().map(|key| (key, false)).collect();
        releases.sort_by_key(|(key, _)| (is_modifier(*key), *key));
        send_batch(&releases);
        virtual_output.stop();
    }
}

#[cfg(windows)]
mod vjoy;

#[cfg(target_os = "linux")]
pub(crate) mod linux;

#[cfg(target_os = "linux")]
mod linux_keyboard;

#[cfg(any(windows, target_os = "linux"))]
mod key_state;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirroring_preserves_keyboard_and_skips_reserved_gear_outputs() {
        let mut settings = Settings::default();
        settings.shifter.enabled = true;
        settings.shifter.source_buttons[1] = 5;
        settings.shifter.output_buttons[1] = 1;
        let device = Device {
            id: "wheel".into(),
            name: "Wheel".into(),
            button_count: 2,
        };
        settings.bindings.push(Binding {
            id: "existing".into(),
            device: device.id.clone(),
            label: device.name.clone(),
            button: 1,
            key: "Space".into(),
            mode: "Pulse".into(),
            milliseconds: 90,
            virtual_button: None,
            name: String::new(),
        });
        assert!(settings.mirror_buttons(&device, 2).is_err());
        assert_eq!(settings.bindings[0].virtual_button, None);
        assert_eq!(settings.mirror_buttons(&device, 3).unwrap(), 2);
        assert_eq!(settings.bindings[0].key, "Space");
        assert_eq!(settings.bindings[0].virtual_button, Some(2));
        assert_eq!(settings.bindings[1].virtual_button, Some(3));
        assert_eq!(settings.required_virtual_buttons(), 3);
        assert!(!settings.virtual_buttons_enabled);
        assert_eq!(settings.mirror_buttons(&device, 3).unwrap(), 0);
    }

    #[test]
    fn handbrake_button_holds_through_noise_and_releases_on_disconnect() {
        let settings = Handbrake::default();
        assert!(!settings.button_pressed(Some(0.49), false));
        assert!(settings.button_pressed(Some(0.50), false));
        assert!(settings.button_pressed(Some(0.48), true));
        assert!(!settings.button_pressed(Some(0.45), true));
        assert!(!settings.button_pressed(None, true));
    }

    #[test]
    fn a_blip_follows_a_single_downshift_only() {
        let shifter = Shifter {
            blip: true,
            blip_percent: 40,
            blip_ms: 100,
            ..Default::default()
        };
        let start = Instant::now();
        let mut blip = Blip::default();
        assert_eq!(blip.step(Some(3), &shifter, start), None);
        assert_eq!(blip.step(None, &shifter, start), None);
        assert_eq!(blip.step(Some(2), &shifter, start), Some(0.4));
        assert_eq!(
            blip.step(Some(2), &shifter, start + Duration::from_millis(101)),
            None
        );
        // Up, two down at once and into reverse do nothing.
        let later = start + Duration::from_secs(1);
        for gear in [4, 2, 1, 0] {
            let level = blip.step(Some(gear), &shifter, later);
            assert_eq!(level.is_some(), gear == 1);
            blip.until = None;
        }
    }

    #[test]
    fn shifter_rejects_duplicate_gear_buttons() {
        let mut settings = Shifter {
            enabled: true,
            device: "hgp".into(),
            source_buttons: [4, 5, 6, 7, 8, 9, 10, 11],
            output_buttons: [8, 1, 2, 3, 4, 5, 6, 7],
            ..Default::default()
        };
        assert!(settings.validate().is_ok());
        settings.output_buttons[1] = 8;
        assert!(settings.validate().is_err());
        settings.output_buttons[1] = 1;
        settings.source_buttons[1] = 4;
        assert!(settings.validate().is_err());
    }

    #[test]
    fn curve_smoothing_and_rate_limit_shape_the_output() {
        let mut binding = VirtualAxis {
            source: "a".into(),
            curve: 50,
            ..Default::default()
        };
        let mut axes = vec![Axis {
            id: "a".into(),
            device_id: String::new(),
            standard_axis: None,
            device: String::new(),
            name: String::new(),
            raw: 50,
            min: 0,
            max: 100,
        }];
        assert_eq!(binding.output_fraction(&axes[0]), Some(0.25));
        binding.curve = -50;
        assert!((binding.output_fraction(&axes[0]).unwrap() - 0.5_f64.sqrt()).abs() < 1e-10);

        binding.curve = 0;
        binding.rate_limit = 100;
        let mut filter = AxisFilter::default();
        axes[0].raw = 0;
        assert_eq!(filter.step(&binding, &axes, 0.1).unwrap().output, 0.0);
        axes[0].raw = 100;
        let limited = filter.step(&binding, &axes, 0.1).unwrap();
        assert!((limited.output - 0.1).abs() < 1e-10);
        assert_eq!(limited.travel, 1.0);

        binding.rate_limit = 0;
        binding.smoothing_ms = 100;
        let smoothed = filter.step(&binding, &axes, 0.1).unwrap().output;
        assert!(smoothed > 0.6 && smoothed < 0.7);
        for _ in 0..100 {
            filter.step(&binding, &axes, 0.016);
        }
        assert_eq!(filter.step(&binding, &axes, 0.016).unwrap().output, 1.0);
        assert!(filter.step(&binding, &[], 0.016).is_none());
    }

    #[test]
    fn pedal_deadzone_keeps_rest_at_zero_and_rescales_travel() {
        let mut binding = VirtualAxis {
            deadzone_percent: 5,
            ..Default::default()
        };
        let mut axis = Axis {
            id: String::new(),
            device_id: String::new(),
            standard_axis: None,
            device: String::new(),
            name: String::new(),
            raw: 4,
            min: 0,
            max: 100,
        };
        assert_eq!(binding.output_fraction(&axis), Some(0.0));
        axis.raw = 50;
        assert!((binding.output_fraction(&axis).unwrap() - 45.0 / 95.0).abs() < 1e-10);
        axis.raw = 100;
        assert_eq!(binding.output_fraction(&axis), Some(1.0));
        binding.invert = true;
        axis.raw = 96;
        assert_eq!(binding.output_fraction(&axis), Some(0.0));
        axis.raw = 0;
        assert_eq!(binding.output_fraction(&axis), Some(1.0));
        binding.deadzone_percent = 100;
        assert_eq!(binding.output_fraction(&axis), Some(0.0));
    }

    #[test]
    fn saving_keyboard_mappings_preserves_virtual_pedal_assignments() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = directory.join("input-mapping.ini");
        let mut store = Store::open(path.clone(), None);
        assert!(!store.view.settings.virtual_pedals.enabled);
        let stale_mapping_settings = store.view.settings.clone();

        let mut pedals = VirtualPedals {
            enabled: true,
            ..Default::default()
        };
        pedals.axes[1] = VirtualAxis {
            source: "pedals:1".into(),
            invert: true,
            deadzone_percent: 5,
            ..Default::default()
        };
        store.save_virtual_pedals(pedals).unwrap();
        store.save_mapping(stale_mapping_settings).unwrap();

        let reopened = Store::open(path, None);
        let saved = &reopened.view.settings.virtual_pedals;
        assert!(saved.enabled);
        assert_eq!(saved.axes[1].source, "pedals:1");
        assert!(saved.axes[1].invert);
        assert_eq!(saved.axes[1].deadzone_percent, 5);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
