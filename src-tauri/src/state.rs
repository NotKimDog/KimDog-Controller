use crate::devices::DeviceSummary;
use crate::lighting::LightingStatus;
use crate::telemetry::TelemetryStatus;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub stage: String,
    pub platform: String,
    pub safe_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavItem {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub section: Option<String>,
}

pub struct AppState {
    pub info: AppInfo,
    pub devices: RwLock<Vec<DeviceSummary>>,
    pub lighting: RwLock<LightingStatus>,
    pub presets: RwLock<crate::presets::Store>,
    pub preset_folder: PathBuf,
    pub documents: PathBuf,
    /// Past drives, and the one going on.
    pub drive_history: parking_lot::Mutex<crate::app::history::History>,
    pub wheelbase_status: RwLock<crate::wheelbase::apply::Status>,
    pub telemetry: RwLock<TelemetryStatus>,
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub discord_activity: RwLock<&'static str>,
    pub input: RwLock<crate::input::Store>,
    pub stalks: RwLock<crate::input::stalks::Store>,
    pub onboarding: RwLock<crate::app::onboarding::Store>,
    pub boot_gate: parking_lot::Mutex<()>,
    pub runtime_started: std::sync::atomic::AtomicBool,
    pub rgb: RwLock<crate::lighting::Store>,
    pub wheel_serial_open: std::sync::atomic::AtomicBool,
    /// Set while a one-off wheel job needs the RGB worker to close its port.
    pub serial_yield: std::sync::atomic::AtomicBool,
    /// Stored button colours of the attached wheel, once something has read them.
    pub wheel_buttons: RwLock<Option<Vec<[u8; 3]>>>,
    /// The steering wheel's own name, asked through the base.
    pub wheel_rim: RwLock<Option<String>>,
    /// The wheel is answering but will not say which it is.
    pub wheel_nameless: std::sync::atomic::AtomicBool,
    /// Its name has just been picked by hand.
    pub wheel_repick: std::sync::atomic::AtomicBool,
    /// Each wheel's lighting mode and standby effect from before KimDog took over.
    pub wheel_lighting_originals: parking_lot::Mutex<std::collections::HashMap<String, (u8, u8)>>,
    /// Names reported by gear plugged into the base.
    pub base_accessories: RwLock<Vec<String>>,
    pub base_health: RwLock<crate::lighting::watch::BaseHealth>,
    pub haptics: RwLock<crate::input::haptics::Store>,
    /// Settings last sent to Logitech and Thrustmaster wheels.
    pub wheels: RwLock<crate::devices::wheels::Store>,
    /// Firmware codes by base address ("17") or, for gear with its own port, port name.
    pub firmware: RwLock<std::collections::HashMap<String, String>>,
    /// When the last button rev test was started.
    pub button_test: RwLock<Option<std::time::Instant>>,
    pub wheel_colour_preview: RwLock<Option<([u8; 3], std::time::Instant)>>,
    pub serial_gate: parking_lot::Mutex<()>,
    pub lights_paused: std::sync::atomic::AtomicBool,
    /// What an open animation menu is drawing, to be shown on the wheel too.
    pub light_trial: parking_lot::RwLock<crate::lighting::LightTrial>,
    pub support_history: parking_lot::Mutex<crate::app::support::History>,
    pub rgb_stop: std::sync::atomic::AtomicBool,
    pub shutdown_complete: std::sync::atomic::AtomicBool,
    pub ambient_stopped: std::sync::atomic::AtomicBool,
    pub rgb_bridge: parking_lot::RwLock<crate::lighting::bridge::Bridge>,
    /// How many room lights are being driven, so the preview can show as many.
    pub ambient_lights: std::sync::atomic::AtomicUsize,
    /// This PC's own Bluetooth lights, and whether each is connected.
    pub local_lights: parking_lot::RwLock<Vec<(u64, bool)>>,
    /// A light asked to flash, so you can see which one it is.
    pub identify_light: parking_lot::RwLock<Option<(String, std::time::Instant)>>,
    pub input_stopped: std::sync::atomic::AtomicBool,
    pub wheelbase_stopped: std::sync::atomic::AtomicBool,
    pub rgb_restored: std::sync::atomic::AtomicBool,
}

impl AppState {
    pub fn lighting_status(&self) -> LightingStatus {
        let mut status = self.lighting.read().clone();
        let devices = self.devices.read();
        let store = self.presets.read();
        let id = store
            .preferences
            .effective_profile(&store.running_games, &devices);
        if let Some(profile) = store
            .preferences
            .profiles()
            .find(|profile| profile.id == id)
        {
            status.zones = crate::lighting::preview_colours(&profile, &status.zones);
        }
        status.active_profile = Some(id);
        status
    }

    pub fn new(documents: PathBuf, legacy: PathBuf, safe_mode: bool) -> Arc<Self> {
        let preset_folder = documents.join("KimDog Controller").join("Presets");
        let mut presets = crate::presets::Store::open(preset_folder.join("settings.ini"), &legacy);

        let sources = crate::app::migration::Sources::discover();
        crate::app::migration::import_wheel_presets(&sources, &mut presets);
        let input = crate::input::Store::open(
            documents.join("KimDog Controller/input-mapping.ini"),
            sources.input.as_deref(),
        );
        let stalks = crate::input::stalks::Store::open(
            documents.join("KimDog Controller/indicator-stalks.ini"),
            sources.input.as_deref(),
        );
        let rgb = crate::lighting::Store::open(&preset_folder, &sources);

        let haptics =
            crate::input::haptics::Store::open(documents.join("KimDog Controller/haptics.json"));

        let wheels = crate::devices::wheels::Store::open(
            documents.join("KimDog Controller/wheel-controls.json"),
        );

        Arc::new(Self {
            wheels: RwLock::new(wheels),
            haptics: RwLock::new(haptics),
            info: AppInfo {
                name: "KimDog Controller".into(),
                version: env!("CARGO_PKG_VERSION").into(),
                stage: "Early Access".into(),
                safe_mode,
                platform: if cfg!(target_os = "windows") {
                    "Windows"
                } else if cfg!(target_os = "linux") {
                    "Linux"
                } else {
                    std::env::consts::OS
                }
                .into(),
            },
            devices: RwLock::new(Vec::new()),
            lighting: RwLock::new(LightingStatus::default_status()),
            presets: RwLock::new(presets),
            preset_folder,
            onboarding: RwLock::new(crate::app::onboarding::Store::open(
                documents.join("KimDog Controller/first-launch.ini"),
            )),
            wheel_lighting_originals: parking_lot::Mutex::new(
                crate::lighting::wheel_settings::recall(&documents),
            ),
            drive_history: parking_lot::Mutex::new(crate::app::history::History::open(&documents)),
            documents,
            wheelbase_status: RwLock::new(crate::wheelbase::apply::Status::default()),
            telemetry: RwLock::new(TelemetryStatus::default_status()),
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            discord_activity: RwLock::new("Idle"),
            input: RwLock::new(input),
            stalks: RwLock::new(stalks),
            boot_gate: parking_lot::Mutex::new(()),
            runtime_started: std::sync::atomic::AtomicBool::new(false),
            rgb: RwLock::new(rgb),
            wheel_serial_open: std::sync::atomic::AtomicBool::new(false),
            serial_yield: std::sync::atomic::AtomicBool::new(false),
            wheel_buttons: RwLock::new(None),
            wheel_rim: RwLock::new(None),
            wheel_nameless: Default::default(),
            wheel_repick: Default::default(),
            base_accessories: RwLock::new(Vec::new()),
            base_health: RwLock::new(Default::default()),
            firmware: RwLock::new(Default::default()),
            button_test: RwLock::new(None),
            wheel_colour_preview: RwLock::new(None),
            serial_gate: parking_lot::Mutex::new(()),
            lights_paused: std::sync::atomic::AtomicBool::new(false),
            light_trial: Default::default(),
            support_history: parking_lot::Mutex::new(crate::app::support::History::default()),
            rgb_stop: std::sync::atomic::AtomicBool::new(false),
            shutdown_complete: std::sync::atomic::AtomicBool::new(false),
            ambient_stopped: std::sync::atomic::AtomicBool::new(cfg!(not(windows))),
            rgb_bridge: Default::default(),
            ambient_lights: Default::default(),
            local_lights: Default::default(),
            identify_light: Default::default(),
            input_stopped: std::sync::atomic::AtomicBool::new(cfg!(not(windows))),
            wheelbase_stopped: std::sync::atomic::AtomicBool::new(false),
            rgb_restored: std::sync::atomic::AtomicBool::new(false),
        })
    }
}
