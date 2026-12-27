//! Letting a phone or tablet change the rig. It is off until switched on in Settings, and each
//! device has to be paired with the code shown there, as anything on the home network can reach
//! this server and these settings move a motor.

use crate::devices::{DeviceKind, DeviceSummary};
use crate::state::AppState;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

const WRONG_CODES_ALLOWED: u8 = 5;
const LOCKED_FOR: Duration = Duration::from_secs(60);
const PAIRED_DEVICES_KEPT: usize = 8;
/// A wheel setting a device may change.
struct Adjustable {
    key: &'static str,
    group: &'static str,
    /// How far one press moves it.
    step: i32,
    /// The same limits as the Wheelbase page.
    range: (i32, i32),
    help: &'static str,
}

const fn adjustable(
    key: &'static str,
    group: &'static str,
    step: i32,
    range: (i32, i32),
    help: &'static str,
) -> Adjustable {
    Adjustable {
        key,
        group,
        step,
        range,
        help,
    }
}

#[rustfmt::skip]
const ADJUSTABLE: [Adjustable; 8] = [
    adjustable("gameForceFeedbackStrength", "Force Feedback", 5, (0, 100), "How strong the game\u{2019}s force feedback is at the wheel."),
    adjustable("maximumTorque", "Force Feedback", 5, (50, 100), "The most torque the motor may use, as a share of what the base can give."),
    adjustable("maximumSteeringSpeed", "Force Feedback", 10, (0, 200), "The fastest the motor may spin the wheel."),
    adjustable("maximumSteeringAngle", "Steering", 90, (90, 2700), "How far the wheel turns from one stop to the other."),
    adjustable("mechanicalDamper", "Wheel Feel", 5, (0, 100), "Resistance that grows the faster you turn."),
    adjustable("mechanicalFriction", "Wheel Feel", 5, (0, 100), "A steady drag as you turn."),
    adjustable("naturalInertiaV2", "Wheel Feel", 10, (100, 500), "How heavy the wheel feels to get moving and to stop."),
    adjustable("mechanicalSpringStrength", "Wheel Feel", 5, (0, 100), "Pulls the wheel back to the middle, whatever the game is doing."),
];

/// One setting as a device shows it.
fn described(setting: &Adjustable, values: &crate::wheelbase::Values) -> Option<Value> {
    let spec = crate::wheelbase::CONTROLS
        .iter()
        .find(|spec| spec.key() == setting.key)?;
    Some(
        json!({"key": setting.key, "label": spec.label(), "unit": spec.unit(),
        "value": values.get(setting.key)?, "min": setting.range.0, "max": setting.range.1,
        "step": setting.step, "group": setting.group, "help": setting.help}),
    )
}

fn running_game(state: &AppState) -> Option<String> {
    state.presets.read().running_games.first().cloned()
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    enabled: bool,
    /// How devices were kept before they had names. Read once, then moved to `devices`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tokens: Vec<String>,
    devices: Vec<Device>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Device {
    /// Names the device to the window, which is never given its token.
    id: String,
    token: String,
    name: String,
    /// Seconds since 1970. Nothing for a device paired before this was recorded.
    paired_at: u64,
    last_used: u64,
    /// "USB Cable" or "Wi-Fi".
    via: String,
}

/// One device as Settings lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    id: String,
    name: String,
    paired_at: u64,
    last_used: u64,
    via: String,
    online: bool,
}

/// How long a device may be quiet and still count as connected.
const QUIET_FOR: u64 = 10;
/// How often a device's last use is written to disk.
const WRITE_EVERY: u64 = 60;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// The model an Android device says it is, such as "Lenovo TB-X306F".
fn device_name(agent: &str) -> Option<String> {
    let details = agent.split_once("(Linux;")?.1.split_once(')')?.0;
    let model = details.split(';').next_back()?.trim();
    let model = model.split(" Build/").next()?.trim();
    let usable =
        !model.is_empty() && !model.starts_with("Android") && model != "K" && model != "wv";
    usable.then(|| model.chars().filter(|c| !c.is_control()).take(40).collect())
}

#[derive(Default)]
struct Inner {
    saved: Saved,
    code: String,
    wrong: u8,
    locked_until: Option<Instant>,
    /// When the device list was last written.
    written: u64,
}

#[derive(Clone)]
pub struct Control {
    path: PathBuf,
    inner: Arc<Mutex<Inner>>,
    /// Told when a device has changed something the desktop window shows.
    window: Arc<OnceLock<Box<dyn Fn() + Send + Sync>>>,
}

/// What Settings shows.
#[derive(Serialize)]
pub struct Access {
    enabled: bool,
    code: String,
    paired: usize,
    devices: Vec<Listed>,
}

fn new_code() -> String {
    let random = uuid::Uuid::new_v4().as_u128();
    format!("{:06}", random % 1_000_000)
}

/// A refusal, as an HTTP status and what to tell the person.
pub(super) type Refusal = (&'static str, String);

fn refuse(message: impl Into<String>) -> Refusal {
    ("409 Conflict", message.into())
}

impl Control {
    pub fn new(path: PathBuf) -> Self {
        let mut saved: Saved = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        for token in std::mem::take(&mut saved.tokens) {
            saved.devices.push(Device {
                id: uuid::Uuid::new_v4().simple().to_string(),
                token,
                name: "Phone or Tablet".into(),
                ..Device::default()
            });
        }
        Self {
            path,
            window: Arc::default(),
            inner: Arc::new(Mutex::new(Inner {
                saved,
                code: new_code(),
                ..Inner::default()
            })),
        }
    }

    fn keep(&self, saved: &Saved) -> Result<(), String> {
        let bytes = serde_json::to_vec(saved).map_err(|error| error.to_string())?;
        std::fs::write(&self.path, bytes)
            .map_err(|error| format!("Could not save device control: {error}"))
    }

    fn access(&self) -> Access {
        let inner = self.inner.lock();
        Access {
            enabled: inner.saved.enabled,
            code: inner.code.clone(),
            paired: inner.saved.devices.len(),
            devices: inner
                .saved
                .devices
                .iter()
                .map(|device| Listed {
                    id: device.id.clone(),
                    name: device.name.clone(),
                    paired_at: device.paired_at,
                    last_used: device.last_used,
                    via: device.via.clone(),
                    online: now().saturating_sub(device.last_used) <= QUIET_FOR,
                })
                .collect(),
        }
    }

    /// Notes that a paired device is here, keeping its name and when it was last used.
    pub(super) fn seen(&self, token: &str, agent: &str, over_usb: bool) {
        let mut inner = self.inner.lock();
        let now = now();
        let Some(device) = inner
            .saved
            .devices
            .iter_mut()
            .find(|device| device.token == token)
        else {
            return;
        };
        let via = if over_usb { "USB Cable" } else { "Wi-Fi" };
        let name = device_name(agent).unwrap_or_else(|| device.name.clone());
        let renamed = device.name != name || device.via != via;
        device.name = name;
        device.via = via.into();
        device.last_used = now;
        if renamed || now.saturating_sub(inner.written) >= WRITE_EVERY {
            inner.written = now;
            if let Err(error) = self.keep(&inner.saved) {
                tracing::debug!("{error}");
            }
        }
    }

    fn remove(&self, id: &str) -> Result<Access, String> {
        {
            let mut inner = self.inner.lock();
            inner.saved.devices.retain(|device| device.id != id);
            self.keep(&inner.saved)?;
        }
        Ok(self.access())
    }

    pub fn on_change(&self, tell: impl Fn() + Send + Sync + 'static) {
        let _ = self.window.set(Box::new(tell));
    }

    pub(super) fn changed(&self) {
        if let Some(tell) = self.window.get() {
            tell();
        }
    }

    pub(super) fn enabled(&self) -> bool {
        self.inner.lock().saved.enabled
    }

    fn set_enabled(&self, enabled: bool) -> Result<Access, String> {
        {
            let mut inner = self.inner.lock();
            inner.saved.enabled = enabled;
            inner.code = new_code();
            self.keep(&inner.saved)?;
        }
        Ok(self.access())
    }

    fn forget(&self) -> Result<Access, String> {
        {
            let mut inner = self.inner.lock();
            inner.saved.devices.clear();
            inner.code = new_code();
            self.keep(&inner.saved)?;
        }
        Ok(self.access())
    }

    /// Swaps the code on the PC's screen for a token the device keeps.
    pub(super) fn pair(&self, code: &str, agent: &str) -> Result<String, Refusal> {
        let mut inner = self.inner.lock();
        if !inner.saved.enabled {
            return Err(refuse("Turn on device control in Settings on your PC."));
        }
        if inner
            .locked_until
            .is_some_and(|until| Instant::now() < until)
        {
            return Err((
                "429 Too Many Requests",
                "Too many wrong codes. Wait a minute.".into(),
            ));
        }
        if code != inner.code {
            inner.wrong += 1;
            if inner.wrong >= WRONG_CODES_ALLOWED {
                inner.wrong = 0;
                inner.code = new_code();
                inner.locked_until = Some(Instant::now() + LOCKED_FOR);
            }
            return Err(refuse(
                "That is not the code on your PC. Check it and try again.",
            ));
        }
        let token = uuid::Uuid::new_v4().simple().to_string();
        let now = now();
        inner.saved.devices.push(Device {
            id: uuid::Uuid::new_v4().simple().to_string(),
            token: token.clone(),
            name: device_name(agent).unwrap_or_else(|| "Phone or Tablet".into()),
            paired_at: now,
            last_used: now,
            via: String::new(),
        });
        let extra = inner
            .saved
            .devices
            .len()
            .saturating_sub(PAIRED_DEVICES_KEPT);
        inner.saved.devices.drain(..extra);
        inner.wrong = 0;
        // Each code pairs one device.
        inner.code = new_code();
        self.keep(&inner.saved).map_err(refuse)?;
        Ok(token)
    }

    pub(super) fn allows(&self, token: Option<&str>) -> bool {
        let inner = self.inner.lock();
        inner.saved.enabled
            && token.is_some_and(|token| {
                inner
                    .saved
                    .devices
                    .iter()
                    .any(|device| device.token == token)
            })
    }
}

#[tauri::command]
pub fn get_device_control(control: tauri::State<'_, Control>) -> Access {
    control.access()
}

/// This PC's address on the home network. Nothing is sent to find it.
fn home_address() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("10.254.254.254:9").ok()?;
    socket.local_addr().ok().map(|address| address.ip())
}

/// A QR code a device can scan to find this PC and pair with it, as an SVG.
#[tauri::command]
pub fn get_pairing_qr(control: tauri::State<'_, Control>) -> Result<String, String> {
    let access = control.access();
    if !access.enabled {
        return Err("Turn on Phone and Tablet Control first.".into());
    }
    let host = home_address().ok_or("This PC is not on a network.")?;
    pairing_svg(&format!(
        "kimdog://pair?host={host}&port=8765&code={}",
        access.code
    ))
}

fn pairing_svg(link: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(link.as_bytes()).map_err(|error| error.to_string())?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(440, 440)
        .build())
}

#[tauri::command]
pub fn set_device_control(
    control: tauri::State<'_, Control>,
    enabled: bool,
) -> Result<Access, String> {
    control.set_enabled(enabled)
}

#[tauri::command]
pub fn remove_control_device(
    control: tauri::State<'_, Control>,
    id: String,
) -> Result<Access, String> {
    control.remove(&id)
}

#[tauri::command]
pub fn forget_control_devices(control: tauri::State<'_, Control>) -> Result<Access, String> {
    control.forget()
}

fn base(state: &AppState) -> Option<DeviceSummary> {
    state
        .devices
        .read()
        .iter()
        .find(|device| device.connected && device.kind == DeviceKind::Wheelbase)
        .cloned()
}

/// The gear plugged in, by name.
pub(super) fn connected(state: &AppState) -> Vec<Value> {
    state
        .devices
        .read()
        .iter()
        .filter(|device| device.connected && device.kind != DeviceKind::SerialPort)
        .map(|device| json!({"name": device.name, "kind": device.kind}))
        .collect()
}

/// Everything the Rig page shows.
pub(super) fn rig(state: &AppState) -> Value {
    let devices = connected(state);
    let temperatures = {
        let health = state.base_health.read();
        health
            .at
            .filter(|at| at.elapsed().as_secs() < 5)
            .map(|_| health.temperatures)
            .map(|[controller, mosfet, motor]| json!({"controller": controller, "mosfet": mosfet, "motor": motor}))
    };
    let wheelbase = base(state).and_then(|device| {
        let view = crate::commands::wheelbase_view(state, None, Some(&device.id)).ok()?;
        let settings: Vec<Value> = ADJUSTABLE
            .iter()
            .filter_map(|setting| described(setting, view.values()))
            .collect();
        Some(json!({"name": device.name, "presetId": view.profile_id(), "presetName": view.profile_name(),
            "canChange": view.can_update(), "settings": settings}))
    });
    json!({
        "lightsPaused": state.lights_paused.load(Ordering::Acquire),
        "runningGame": running_game(state),
        "devices": devices,
        "temperatures": temperatures,
        "wheelbase": wheelbase,
    })
}

/// The presets that fit the base, with what each would set.
pub(super) fn presets(state: &AppState) -> Value {
    let game = running_game(state);
    let presets: Vec<Value> = base(state)
        .map(|device| crate::commands::wheelbase_library(state, &device.id, game.as_deref()))
        .unwrap_or_default()
        .into_iter()
        .map(|preset| {
            let settings: Vec<Value> = ADJUSTABLE
                .iter()
                .filter_map(|setting| described(setting, &preset.values))
                .collect();
            json!({"id": preset.id, "name": preset.name, "description": preset.description,
                "author": preset.author, "builtIn": preset.built_in, "imported": preset.imported,
                "unofficial": preset.unofficial, "forGame": preset.for_game,
                "settings": settings})
        })
        .collect();
    json!({ "presets": presets })
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(super) enum Action {
    Preset { id: String },
    Wheel { key: String, value: i32 },
    Centre,
    Lights { paused: bool },
    Launch { game: String },
    Appearance { key: String, value: String },
    Units { key: String, value: String },
    Button { button: u8 },
}

pub(super) fn act(state: &AppState, action: Action) -> Result<(), Refusal> {
    state.onboarding.read().require_complete().map_err(refuse)?;
    if state.info.safe_mode {
        return Err(refuse("Hardware is disabled in Safe Mode."));
    }
    match action {
        Action::Appearance { key, value } => {
            super::appearance::change(state, &key, &value).map_err(refuse)
        }
        Action::Units { key, value } => {
            let root = state.documents.join("KimDog Controller");
            crate::app::units::save(&root, &[(key, value)].into()).map_err(refuse)
        }
        Action::Button { button } => crate::input::tablet::press(button).map_err(refuse),
        Action::Preset { id } => crate::commands::select_profile(state, id).map_err(refuse),
        Action::Wheel { key, value } => adjust(state, &key, value).map_err(refuse),
        Action::Centre => crate::wheelbase::apply::center(state).map_err(refuse),
        Action::Lights { paused } => {
            state.lights_paused.store(paused, Ordering::Release);
            if paused {
                *state.wheel_colour_preview.write() = None;
            }
            Ok(())
        }
        Action::Launch { game } => {
            if state
                .presets
                .read()
                .running_games
                .iter()
                .any(|running| *running == game)
            {
                return Err(refuse("This game is already running."));
            }
            crate::games::installations::launch(&state.documents, &game).map_err(refuse)
        }
    }
}

/// Changes one wheel setting in the preset in use and sends it to the base, the same way the
/// Wheelbase page does.
fn adjust(state: &AppState, key: &str, value: i32) -> Result<(), String> {
    let setting = ADJUSTABLE
        .iter()
        .find(|setting| setting.key == key)
        .ok_or("That setting can only be changed on your PC.")?;
    if !(setting.range.0..=setting.range.1).contains(&value) {
        return Err(format!(
            "Choose a value from {} to {}.",
            setting.range.0, setting.range.1
        ));
    }
    let device = base(state).ok_or("Connect a wheelbase first.")?;
    let view = crate::commands::wheelbase_view(state, None, Some(&device.id))?;
    if !view.can_update() {
        return Err("This preset is built in. Pick one of your own to change it.".into());
    }
    let mut values = view.values().clone();
    values.insert(key.to_owned(), value);
    // One steering range: the base's own and the one games are told.
    if key == "maximumSteeringAngle" {
        values.insert("maximumGameSteeringAngle".into(), value);
    }
    crate::wheelbase::validate(&values)?;
    crate::wheelbase::apply::send_live(state, &device.id, values.clone())?;
    crate::commands::store_wheelbase(state, view.profile_id(), values, &device.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control() -> Control {
        Control::new(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()))
    }

    #[test]
    fn a_device_needs_control_switched_on_and_the_code_from_the_screen() {
        let control = control();
        let code = control.access().code;
        assert!(control.pair(&code, "").is_err(), "off until switched on");

        control.set_enabled(true).unwrap();
        let code = control.access().code;
        let token = control.pair(&code, "").unwrap();
        assert!(control.allows(Some(&token)));
        assert!(!control.allows(Some("guess")));
        assert!(!control.allows(None));
        assert!(control.pair(&code, "").is_err(), "a code pairs once");

        control.set_enabled(false).unwrap();
        assert!(!control.allows(Some(&token)));
        control.set_enabled(true).unwrap();
        control.forget().unwrap();
        assert!(!control.allows(Some(&token)));
    }

    #[test]
    fn guessing_the_code_is_locked_out() {
        let control = control();
        control.set_enabled(true).unwrap();
        for _ in 0..WRONG_CODES_ALLOWED {
            assert!(control.pair("not it", "").is_err());
        }
        let right = control.access().code;
        assert_eq!(
            control.pair(&right, "").unwrap_err().0,
            "429 Too Many Requests"
        );
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;

    #[test]
    fn names_a_device_from_what_it_says_it_is() {
        let tablet = "Dalvik/2.1.0 (Linux; U; Android 11; Lenovo TB-X306F Build/RP1A.200720.011)";
        assert_eq!(device_name(tablet).as_deref(), Some("Lenovo TB-X306F"));
        assert_eq!(device_name("Mozilla/5.0 (Linux; Android 10; K)"), None);
        assert_eq!(device_name("curl/8.0"), None);
    }

    #[test]
    fn keeps_devices_paired_before_they_had_names() {
        let path = std::env::temp_dir().join(format!("kimdog-devices-{}.json", std::process::id()));
        std::fs::write(&path, br#"{"enabled":true,"tokens":["abc"]}"#).unwrap();
        let control = Control::new(path.clone());
        assert!(control.allows(Some("abc")));
        control.seen(
            "abc",
            "Dalvik/2.1.0 (Linux; U; Android 11; Pixel 7 Build/X)",
            true,
        );
        let listed = control.access().devices;
        assert_eq!(
            (listed[0].name.as_str(), listed[0].via.as_str()),
            ("Pixel 7", "USB Cable")
        );
        assert!(listed[0].online);
        control.remove(&listed[0].id).unwrap();
        assert!(!control.allows(Some("abc")));
        std::fs::remove_file(path).unwrap();
    }
}
