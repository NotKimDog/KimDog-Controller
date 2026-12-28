use crate::devices::protocol::{self, Decoder};
use crate::state::AppState;
use serde::Serialize;
use std::io::{self, Read, Write};
use std::sync::{atomic::Ordering, Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Default, Serialize)]
pub struct Status {
    pub state: &'static str,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Register {
    label: &'static str,
    address: u8,
    read: u8,
    write: u8,
    key: u8,
    write_key: u8,
    subkey: Option<u8>,
    bytes: Vec<u8>,
    /// The preset's name for it, and the wire value as `shown * ratio.0 / ratio.1`.
    field: &'static str,
    ratio: (i32, i32),
}

#[derive(Clone, PartialEq)]
struct Job {
    id: String,
    name: String,
    model: String,
    port: String,
    registers: Vec<Register>,
    skipped: Vec<&'static str>,
}

fn register_values(
    profile: &crate::lighting::LightingProfile,
) -> (Vec<Register>, Vec<&'static str>) {
    let imported = profile
        .moza
        .as_ref()
        .filter(|preset| preset.device_type == "Motor");
    if profile.wheelbase.is_none() && imported.is_none() {
        return (Vec::new(), Vec::new());
    }
    let value_of = |key| crate::wheelbase::preset_value(profile, key);

    let mut registers = Vec::new();
    let mut skipped = Vec::new();
    // Master uses 0x28/0x29, big-endian values, and the display-to-wire scales below.
    for (label, field, key, min, max, scale, divisor) in [
        (
            "Steering Range",
            "maximumSteeringAngle",
            0x01,
            90,
            2700,
            1,
            2,
        ),
        (
            "In-Game Steering Range",
            "maximumGameSteeringAngle",
            0x17,
            90,
            2700,
            1,
            2,
        ),
        (
            "Game Force Feedback",
            "gameForceFeedbackStrength",
            0x02,
            0,
            100,
            10,
            1,
        ),
        ("Torque Limit", "maximumTorque", 0x12, 50, 100, 1, 1),
        (
            "Maximum Wheel Speed",
            "maximumSteeringSpeed",
            0x0a,
            0,
            200,
            10,
            1,
        ),
        (
            "Reverse Force Feedback",
            "gameForceFeedbackReversal",
            0x18,
            0,
            1,
            1,
            1,
        ),
        ("Natural Damping", "mechanicalDamper", 0x07, 0, 100, 10, 1),
        (
            "Natural Friction",
            "mechanicalFriction",
            0x08,
            0,
            100,
            10,
            1,
        ),
        // The base accepts Soft (56) to Hard (100); anything outside is reported as skipped.
        (
            "Soft Stop Strength",
            "softLimitStrength",
            0x1b,
            56,
            100,
            1,
            1,
        ),
        ("Natural Inertia", "naturalInertiaV2", 0x04, 100, 500, 10, 1),
        (
            "Wheel Spring",
            "mechanicalSpringStrength",
            0x09,
            0,
            100,
            10,
            1,
        ),
        (
            "Speed-Dependent Damping",
            "speedDependentDamping",
            0x19,
            0,
            100,
            1,
            1,
        ),
        (
            "Damping Start Speed",
            "initialSpeedDependentDamping",
            0x1a,
            0,
            400,
            1,
            1,
        ),
    ] {
        if let Some(value) = value_of(field) {
            if (min..=max).contains(&value) {
                let raw = ((value * scale + divisor / 2) / divisor) as u16;
                registers.push(Register {
                    label,
                    address: 0x13,
                    read: 0x28,
                    write: 0x29,
                    key,
                    write_key: key,
                    subkey: None,
                    bytes: raw.to_be_bytes().to_vec(),
                    field,
                    ratio: (scale, divisor),
                });
            } else {
                skipped.push(label);
            }
        }
    }
    if let Some(value) = value_of("gameForceFeedbackFilter") {
        if (0..=100).contains(&value) {
            registers.push(Register {
                label: "Force Feedback Interpolation",
                address: 0x12,
                read: 0x1f,
                write: 0x1f,
                key: 0x4d,
                write_key: 0x4c,
                subkey: None,
                bytes: vec![value as u8],
                field: "gameForceFeedbackFilter",
                ratio: (1, 1),
            });
        } else {
            skipped.push("Force Feedback Interpolation");
        }
    }
    for (label, field, key) in [
        ("Equaliser 10 Hz", "equalizerGain1", 0x0e),
        ("Equaliser 15 Hz", "equalizerGain2", 0x0f),
        ("Equaliser 25 Hz", "equalizerGain3", 0x10),
        ("Equaliser 40 Hz", "equalizerGain4", 0x11),
        ("Equaliser 60 Hz", "equalizerGain5", 0x14),
        ("Equaliser 100 Hz", "equalizerGain6", 0x2c),
    ] {
        if let Some(value) = value_of(field) {
            if (0..=400).contains(&value) {
                registers.push(Register {
                    label,
                    address: 0x13,
                    read: 0x28,
                    write: 0x29,
                    key,
                    write_key: key,
                    subkey: None,
                    bytes: (value as u16).to_be_bytes().to_vec(),
                    field,
                    ratio: (1, 1),
                });
            } else {
                skipped.push(label);
            }
        }
    }
    // The force curve: inputs are points 1 to 4 of setting 34, outputs 5 to 9.
    for (field, index) in [
        "ffbCurveX1",
        "ffbCurveX2",
        "ffbCurveX3",
        "ffbCurveX4",
        "ffbCurveY1",
        "ffbCurveY2",
        "ffbCurveY3",
        "ffbCurveY4",
        "ffbCurveY5",
    ]
    .into_iter()
    .zip(1u8..)
    {
        if let Some(value) = value_of(field) {
            if (0..=100).contains(&value) {
                registers.push(Register {
                    label: "Force Curve",
                    address: 0x13,
                    read: 0x28,
                    write: 0x29,
                    key: 0x22,
                    write_key: 0x22,
                    subkey: Some(index),
                    bytes: vec![value as u8],
                    field,
                    ratio: (1, 1),
                });
            } else {
                skipped.push("Force Curve");
            }
        }
    }
    for (label, field, index) in [
        ("Game Spring", "setGameSpringValue", 8),
        ("Game Damping", "setGameDampingValue", 9),
        ("Game Inertia", "setGameInertiaValue", 10),
        ("Game Friction", "setGameFrictionValue", 11),
    ] {
        if let Some(value) = value_of(field) {
            if (0..=100).contains(&value) {
                registers.push(Register {
                    label,
                    address: 0x12,
                    read: 0x1f,
                    write: 0x1f,
                    key: 0x4f,
                    write_key: 0x4e,
                    subkey: Some(index),
                    bytes: vec![((value * 255 + 50) / 100) as u8],
                    field,
                    ratio: (255, 100),
                });
            } else {
                skipped.push(label);
            }
        }
    }
    (registers, skipped)
}

/// Every preset setting the base can be asked about.
fn readable() -> Vec<Register> {
    let mut profile = crate::lighting::default_profiles().remove(0);
    profile.moza = None;
    // Any value each one accepts: only the register and its size are wanted.
    profile.wheelbase = Some(
        crate::wheelbase::CONTROLS
            .iter()
            .map(|control| (control.key.into(), control.max.min(100)))
            .collect(),
    );
    register_values(&profile).0
}

/// A reply turned back into the number the sliders show.
fn shown(reg: &Register, bytes: &[u8]) -> i32 {
    let wire = bytes
        .iter()
        .fold(0, |total, byte| total * 256 + i32::from(*byte));
    let (scale, divisor) = reg.ratio;
    (wire * divisor + scale / 2) / scale
}

fn desired(app: &AppState) -> Result<Option<Job>, String> {
    let devices = app.devices.read();
    let store = app.presets.read();
    let Some(id) = store.preferences.effective_for(
        crate::presets::Category::Wheelbase,
        &store.running_games,
        &devices,
    ) else {
        return Ok(None);
    };
    let Some(profile) = store.preferences.custom_profiles.iter().find(|profile| {
        profile.id == id && profile.category == crate::presets::Category::Wheelbase
    }) else {
        return Ok(None);
    };
    let (registers, skipped) = register_values(profile);
    if registers.is_empty() {
        return Err("The selected preset has no supported wheelbase settings.".into());
    }
    let mut compatible = devices.iter().filter(|device| {
        device.connected
            && device.kind == crate::devices::DeviceKind::Wheelbase
            && device.manufacturer.eq_ignore_ascii_case("MOZA")
            && device.port.is_some()
            && crate::presets::compatibility::matches(profile, std::slice::from_ref(device))
    });
    let Some(base) = compatible.next() else {
        return Err("No compatible MOZA wheelbase is connected by serial USB.".into());
    };
    if compatible.next().is_some() {
        return Err("More than one connected base matches the preset. Connect one matching base to apply it.".into());
    }
    Ok(Some(Job {
        id,
        name: profile.name.clone(),
        model: base.model.clone(),
        port: base.port.clone().unwrap(),
        registers,
        skipped,
    }))
}

pub(crate) struct Session<T> {
    port: T,
    decoder: Decoder,
}

impl Session<Box<dyn serialport::SerialPort>> {
    /// Asks for a name without waiting; the answer turns up in `pending`.
    /// Short form only: repeating the longer one restarts the HGP shifter.
    pub(crate) fn ask_identity(&mut self, address: u8) -> io::Result<()> {
        self.send(7, address, &[1], &[])
    }

    /// Asks for the firmware code; the answer turns up in `pending`.
    pub(crate) fn ask_firmware(&mut self, address: u8) -> io::Result<()> {
        self.send(15, address, &[1], &[])
    }

    /// Asks for the hardware code, answered the same way.
    pub(crate) fn ask_hardware(&mut self, address: u8) -> io::Result<()> {
        self.send(8, address, &[1], &[])
    }

    /// Replies that have already arrived.
    pub(crate) fn pending(&mut self) -> io::Result<Vec<protocol::MozaReply>> {
        let mut replies = Vec::new();
        let mut buffer = [0; 256];
        // Bounded so a chattering device cannot hold the caller here.
        for _ in 0..16 {
            let waiting = self.port.bytes_to_read()? as usize;
            if waiting == 0 {
                break;
            }
            let size = waiting.min(buffer.len());
            let count = self.port.read(&mut buffer[..size])?;
            replies.extend(self.decoder.feed(&buffer[..count]));
        }
        Ok(replies)
    }
}

impl<T: Read + Write> Session<T> {
    /// One wait for incoming bytes; nothing when none turned up in time.
    pub(crate) fn receive(&mut self) -> io::Result<Option<Vec<protocol::MozaReply>>> {
        let mut buffer = [0; 256];
        match self.port.read(&mut buffer) {
            Ok(count) => Ok(Some(self.decoder.feed(&buffer[..count]))),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                        | io::ErrorKind::WouldBlock
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) fn new(port: T) -> Self {
        Self {
            port,
            decoder: Decoder::new(),
        }
    }

    pub(crate) fn send(
        &mut self,
        group: u8,
        address: u8,
        prefix: &[u8],
        value: &[u8],
    ) -> io::Result<()> {
        let payload = [prefix, value].concat();
        let frame = protocol::encode(group, address, &payload).map_err(io::Error::other)?;
        self.port.write_all(&frame)?;
        self.port.flush()?;
        thread::sleep(Duration::from_millis(3));
        Ok(())
    }

    pub(crate) fn query(
        &mut self,
        group: u8,
        address: u8,
        command: &[u8],
        value: &[u8],
        prefix: &[u8],
    ) -> io::Result<Vec<u8>> {
        self.send(group, address, command, value)?;
        let deadline = Instant::now() + Duration::from_millis(500);
        let mut buffer = [0; 256];
        while Instant::now() < deadline {
            match self.port.read(&mut buffer) {
                Ok(n) => {
                    for reply in self.decoder.feed(&buffer[..n]) {
                        if reply.group == group | 0x80
                            && reply.device == protocol::response_device(address)
                            && reply.payload.starts_with(prefix)
                        {
                            return Ok(reply.payload[prefix.len()..].to_vec());
                        }
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                            | io::ErrorKind::WouldBlock
                    ) => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "The wheelbase did not reply.",
        ))
    }

    /// Makes the wheel's present position straight ahead. The base remembers it.
    /// The command is the one Boxflat sends: setting 1 of group 42, value 1.
    fn center(&mut self) -> io::Result<()> {
        self.query(42, 0x13, &[1], &[0, 1], &[1]).map(drop)
    }

    /// Restarts the base's own chip, as Pit House's soft restart does. MOZA's
    /// command list calls it device control, value 2: reset. The other values
    /// belong to firmware updates and must never be sent. Nothing replies.
    fn restart(&mut self) -> io::Result<()> {
        self.send(1, 0x13, &[], &[2])
    }

    fn identity(&mut self) -> io::Result<String> {
        self.identity_of(0x13)
    }

    /// Model name reported by the device at `address` (0x13 base, 0x17 wheel).
    pub(crate) fn identity_of(&mut self, address: u8) -> io::Result<String> {
        let data = match self.query(7, address, &[1], &[], &[]) {
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                self.query(7, address, &[1], &[0], &[])?
            }
            result => result?,
        };
        let data = data.strip_prefix(&[1]).unwrap_or(&data);
        if data.is_empty()
            || data.len() > 32
            || data
                .iter()
                .any(|byte| *byte != 0 && !(32..=126).contains(byte))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognised device identity.",
            ));
        }
        Ok(String::from_utf8_lossy(data)
            .trim_end_matches(['\0', ' '])
            .to_owned())
    }

    fn read_register(&mut self, reg: &Register) -> io::Result<Vec<u8>> {
        let probe = [0, 1];
        let command = [reg.key, reg.subkey.unwrap_or_default()];
        let prefix = &command[..if reg.subkey.is_some() { 2 } else { 1 }];
        let mut bytes = self.query(
            reg.read,
            reg.address,
            prefix,
            &probe[2 - reg.bytes.len()..],
            prefix,
        )?;
        if reg.key == 0x4f && bytes.len() == 2 && bytes[1] <= 1 {
            // A game effect: its strength, then whether the game is using it.
            bytes.pop();
        } else if reg.subkey.is_some() && bytes.len() == 2 {
            // Some R5 firmware returns the one-byte gain with trailing zero padding.
            // Master also handles firmware that zero-extends it on the left.
            if bytes[0] == 0 {
                bytes.remove(0);
            } else if bytes[1] == 0 {
                bytes.pop();
            }
        }
        if bytes.len() != reg.bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: expected {} readback bytes, received {:02x?}.",
                    reg.label,
                    reg.bytes.len(),
                    bytes
                ),
            ));
        }
        Ok(bytes)
    }

    fn apply(
        &mut self,
        job: &Job,
        current: impl Fn() -> bool,
    ) -> io::Result<(usize, Vec<&'static str>)> {
        let mut confirmed = 0;
        let mut skipped = job.skipped.clone();
        for reg in &job.registers {
            if !current() {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "The selected preset changed.",
                ));
            }
            match self.read_register(reg) {
                Ok(value) if value == reg.bytes => {
                    confirmed += 1;
                    continue;
                }
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::InvalidData
                    ) =>
                {
                    skipped.push(reg.label);
                    continue;
                }
                Err(error) => return Err(error),
            }
            if !current() {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "The selected preset changed.",
                ));
            }
            let command = [reg.write_key, reg.subkey.unwrap_or_default()];
            self.send(
                reg.write,
                reg.address,
                &command[..if reg.subkey.is_some() { 2 } else { 1 }],
                &reg.bytes,
            )?;
            let mut readback = self.read_register(reg);
            for _ in 0..2 {
                if readback.as_ref().is_ok_and(|value| value == &reg.bytes) {
                    break;
                }
                thread::sleep(Duration::from_millis(45));
                readback = self.read_register(reg);
            }
            // A setting the base will not take is named, and the rest still go.
            match readback {
                Ok(value) if value == reg.bytes => confirmed += 1,
                Ok(_) => skipped.push(reg.label),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::InvalidData
                    ) =>
                {
                    skipped.push(reg.label)
                }
                Err(error) => return Err(error),
            }
        }
        Ok((confirmed, skipped))
    }
}

pub(crate) fn open_device(
    port_name: &str,
    model: &str,
) -> Result<Session<Box<dyn serialport::SerialPort>>, String> {
    let mut port = serialport::new(port_name, 115_200)
        .timeout(Duration::from_millis(45))
        .dtr_on_open(false)
        .open()
        .map_err(|error| {
            if error.kind() == serialport::ErrorKind::Io(io::ErrorKind::PermissionDenied) {
                #[cfg(target_os = "linux")]
                return format!(
                    "Permission denied for {port_name}. Grant your Linux session access to the MOZA serial device, then retry."
                );
                #[cfg(not(target_os = "linux"))]
                format!("{port_name} is unavailable: {error} Close any other KimDog Controller instance or wheel tool using the port, then retry.")
            } else {
                format!("Could not open {port_name}: {error}")
            }
        })?;
    port.write_request_to_send(false)
        .map_err(|error| error.to_string())?;
    let mut session = Session::new(port);
    let identity = session.identity().map_err(|error| error.to_string())?;
    if crate::presets::compatibility::model_key(&identity)
        != crate::presets::compatibility::model_key(model)
    {
        return Err(format!(
            "{} identified as {identity}. Expected {}.",
            port_name, model
        ));
    }
    Ok(session)
}

pub(crate) fn pit_house_running(processes: &mut sysinfo::System) -> bool {
    processes.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );
    processes.processes().values().any(|process| {
        let name = process.name().to_string_lossy().to_ascii_lowercase();
        matches!(
            name.trim_end_matches(".exe"),
            "moza pit house" | "moza pithouse" | "pithouse"
        )
    })
}

/// Runs a short job on a MOZA serial port, asking the lighting worker to let go of it.
pub(crate) fn with_port<R>(
    app: &AppState,
    port_name: &str,
    job: impl FnOnce(&mut Session<Box<dyn serialport::SerialPort>>) -> Result<R, String>,
) -> Result<R, String> {
    if pit_house_running(&mut sysinfo::System::new()) {
        return Err("Close MOZA Pit House, including its tray icon, then try again.".into());
    }
    app.serial_yield.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_millis(900);
    let result = {
        let _guard = loop {
            let guard = app.serial_gate.lock();
            if !app.wheel_serial_open.load(Ordering::Acquire) || Instant::now() >= deadline {
                break guard;
            }
            drop(guard);
            thread::sleep(Duration::from_millis(5));
        };
        serialport::new(port_name, 115_200)
            .timeout(Duration::from_millis(45))
            .dtr_on_open(false)
            .open()
            .and_then(|mut port| {
                port.write_request_to_send(false)?;
                Ok(Session::new(port))
            })
            .map_err(|error| format!("Could not open {port_name}: {error}"))
            .and_then(|mut session| job(&mut session))
    };
    app.serial_yield.store(false, Ordering::Release);
    result
}

/// The writes for a few changed values, without touching anything else.
fn live_job(
    device: &crate::devices::DeviceSummary,
    values: crate::wheelbase::Values,
) -> Result<Job, String> {
    let mut profile = crate::lighting::default_profiles().remove(0);
    profile.wheelbase = Some(values);
    profile.moza = None;
    let (registers, skipped) = register_values(&profile);
    Ok(Job {
        id: profile.id,
        name: profile.name,
        model: device.model.clone(),
        port: device.port.clone().ok_or("Connect the wheelbase by USB.")?,
        registers,
        skipped,
    })
}

/// Sends settings to the base as they are moved, before anything is saved.
/// Returns the names of any the base would not take.
#[tauri::command]
pub async fn set_wheelbase_live(
    state: tauri::State<'_, Arc<AppState>>,
    device_id: String,
    values: crate::wheelbase::Values,
) -> Result<Vec<&'static str>, String> {
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || send_live(&state, &device_id, values))
        .await
        .map_err(|error| error.to_string())?
}

/// Writes settings to the base now. Takes a moment, so never on the window's thread.
pub(crate) fn send_live(
    state: &AppState,
    device_id: &str,
    values: crate::wheelbase::Values,
) -> Result<Vec<&'static str>, String> {
    let device = state
        .devices
        .read()
        .iter()
        .find(|device| {
            device.id == device_id
                && device.connected
                && device.kind == crate::devices::DeviceKind::Wheelbase
                && device.manufacturer.eq_ignore_ascii_case("MOZA")
        })
        .cloned()
        .ok_or("That wheelbase is no longer connected.")?;
    let job = live_job(&device, values)?;
    with_port(state, &job.port, |session| {
        session
            .apply(&job, || true)
            .map(|(_, skipped)| skipped)
            .map_err(|error| error.to_string())
    })
}

/// Makes where the wheel is now its centre.
pub(crate) fn center(state: &AppState) -> Result<(), String> {
    on_base(state, |session| {
        session
            .center()
            .map_err(|error| format!("The base did not confirm the new centre: {error}"))
    })
}

/// What the base holds now, so a change made elsewhere, such as in MOZA's phone
/// app, shows up. A setting that does not answer is left out.
#[tauri::command]
pub async fn read_wheelbase_live(
    state: tauri::State<'_, Arc<AppState>>,
    device_id: String,
) -> Result<crate::wheelbase::Values, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let port = state
            .devices
            .read()
            .iter()
            .find(|device| {
                device.id == device_id
                    && device.connected
                    && device.kind == crate::devices::DeviceKind::Wheelbase
                    && device.manufacturer.eq_ignore_ascii_case("MOZA")
            })
            .and_then(|device| device.port.clone())
            .ok_or("Connect the wheelbase by USB.")?;
        with_port(&state, &port, |session| {
            Ok(readable()
                .iter()
                .filter_map(|reg| {
                    let bytes = session.read_register(reg).ok()?;
                    Some((reg.field.into(), shown(reg, &bytes)))
                })
                .collect())
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Does one thing on the MOZA base's port, borrowing it from the lighting worker.
fn on_base(
    app: &AppState,
    action: impl FnOnce(&mut Session<Box<dyn serialport::SerialPort>>) -> Result<(), String>,
) -> Result<(), String> {
    let (port, model) = app
        .devices
        .read()
        .iter()
        .find(|device| {
            device.connected
                && device.kind == crate::devices::DeviceKind::Wheelbase
                && device.manufacturer.eq_ignore_ascii_case("MOZA")
        })
        .and_then(|device| Some((device.port.clone()?, device.model.clone())))
        .ok_or("Connect a MOZA wheelbase by USB first.")?;
    if pit_house_running(&mut sysinfo::System::new()) {
        return Err("Close MOZA Pit House, including its tray icon, then try again.".into());
    }
    // Ask the lighting worker to let go of the port for a moment.
    app.serial_yield.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_millis(900);
    let result = {
        let _guard = loop {
            let guard = app.serial_gate.lock();
            if !app.wheel_serial_open.load(Ordering::Acquire) || Instant::now() >= deadline {
                break guard;
            }
            drop(guard);
            thread::sleep(Duration::from_millis(5));
        };
        open_device(&port, &model).and_then(|mut session| action(&mut session))
    };
    app.serial_yield.store(false, Ordering::Release);
    result
}

#[tauri::command]
pub async fn center_wheelbase(state: tauri::State<'_, Arc<AppState>>) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || center(&state))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn restart_wheelbase(state: tauri::State<'_, Arc<AppState>>) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        on_base(&state, |session| {
            session
                .restart()
                .map_err(|error| format!("The restart could not be sent: {error}"))
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

pub fn start(state: &Arc<AppState>) {
    let state = Arc::downgrade(state);
    crate::spawn_named("base-apply", move || {
        run(state.clone());
        if let Some(app) = state.upgrade() {
            app.wheelbase_stopped.store(true, Ordering::Release);
        }
    });
}

fn run(state: Weak<AppState>) {
    let mut applied = None;
    let mut failed: Option<(Job, Instant)> = None;
    let mut processes = sysinfo::System::new();
    while let Some(app) = state.upgrade() {
        if app.rgb_stop.load(Ordering::Acquire) {
            break;
        }
        let result = match desired(&app) {
            Ok(Some(job)) if applied.as_ref() == Some(&job) => None,
            Ok(Some(job))
                if failed.as_ref().is_some_and(|(previous, time)| {
                    previous == &job && time.elapsed() < Duration::from_secs(10)
                }) =>
            {
                None
            }
            Ok(Some(job)) => {
                applied = None;
                *app.wheelbase_status.write() = Status {
                    state: "applying",
                    message: format!("Applying {} to {}…", job.name, job.model),
                };
                let pit_house = pit_house_running(&mut processes);
                let result = if pit_house {
                    Err("Close MOZA Pit House, including its tray icon, to let KimDog Controller write to the base.".into())
                } else {
                    let deadline = Instant::now() + Duration::from_millis(650);
                    while app.wheel_serial_open.load(Ordering::Acquire)
                        && Instant::now() < deadline
                        && !app.rgb_stop.load(Ordering::Acquire)
                    {
                        thread::sleep(Duration::from_millis(4));
                    }
                    let _guard = app.serial_gate.lock();
                    if app.rgb_stop.load(Ordering::Acquire) {
                        break;
                    }
                    if app.wheel_serial_open.load(Ordering::Acquire) {
                        Err("Waiting for wheel RGB to release the serial port.".into())
                    } else {
                        open_device(&job.port, &job.model).and_then(|mut session| {
                            session
                                .apply(&job, || {
                                    !app.rgb_stop.load(Ordering::Acquire)
                                        && desired(&app).ok().flatten().as_ref() == Some(&job)
                                })
                                .map_err(|error| error.to_string())
                        })
                    }
                };
                Some(match result {
                    Ok((count, skipped)) if count > 0 => {
                        let state = if skipped.is_empty() {
                            "applied"
                        } else {
                            "partial"
                        };
                        let message = if skipped.is_empty() {
                            format!("{} · {count} settings verified on {}.", job.name, job.model)
                        } else {
                            format!(
                                "{} · {count} settings verified on {}. Skipped: {}.",
                                job.name,
                                job.model,
                                skipped.join(", ")
                            )
                        };
                        applied = Some(job);
                        failed = None;
                        Status { state, message }
                    }
                    Ok(_) => {
                        failed = Some((job, Instant::now()));
                        Status {
                            state: "failed",
                            message: "The base did not confirm any preset settings.".into(),
                        }
                    }
                    Err(message) => {
                        failed = Some((job, Instant::now()));
                        Status {
                            state: "failed",
                            message,
                        }
                    }
                })
            }
            result => {
                applied = None;
                failed = None;
                Some(Status {
                    state: "idle",
                    message: result.err().unwrap_or_else(|| {
                        "The current preset contains no wheelbase settings.".into()
                    }),
                })
            }
        };
        if let Some(status) = result {
            *app.wheelbase_status.write() = status;
        }
        drop(app);
        thread::sleep(Duration::from_millis(650));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Wire {
        sent: Vec<Vec<u8>>,
        responses: VecDeque<Vec<u8>>,
    }

    impl Read for Wire {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let reply = self
                .responses
                .pop_front()
                .ok_or(io::ErrorKind::UnexpectedEof)?;
            buffer[..reply.len()].copy_from_slice(&reply);
            Ok(reply.len())
        }
    }

    impl Write for Wire {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.sent.push(bytes.to_vec());
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn pit_house_angles_use_raw_half_angles_and_kimdog_angles_use_degrees() {
        let mut profile = crate::lighting::default_profiles().remove(0);
        profile.moza = Some(
            serde_json::from_value(serde_json::json!({
                "id": "truck-test", "name": "Trucking", "deviceType": "Motor", "devices": ["R5"],
                "deviceParams": {"maximumSteeringAngle": 900, "maximumGameSteeringAngle": 900}
            }))
            .unwrap(),
        );
        let displayed = crate::wheelbase::settings(&profile);
        assert_eq!(displayed["maximumSteeringAngle"], 1800);
        assert_eq!(displayed["maximumGameSteeringAngle"], 1800);
        let (registers, _) = register_values(&profile);
        assert_eq!(registers[0].bytes, 900u16.to_be_bytes());
        assert_eq!(registers[1].bytes, 900u16.to_be_bytes());

        profile.wheelbase = Some(
            [("maximumSteeringAngle".into(), 2700)]
                .into_iter()
                .collect(),
        );
        assert_eq!(
            crate::wheelbase::settings(&profile)["maximumSteeringAngle"],
            2700
        );
        assert_eq!(register_values(&profile).0[0].bytes, 1350u16.to_be_bytes());
    }

    #[test]
    fn what_is_written_reads_back_as_the_same_number() {
        let all = readable();
        assert_eq!(all.len(), crate::wheelbase::CONTROLS.len());
        for reg in &all {
            assert_eq!(
                shown(reg, &reg.bytes),
                100.min(if reg.field == "gameForceFeedbackReversal" {
                    1
                } else {
                    100
                }),
                "{}",
                reg.field
            );
        }
    }

    #[test]
    fn a_live_change_writes_only_what_moved() {
        let device = crate::devices::DeviceSummary {
            id: "base".into(),
            name: "MOZA R12 Base".into(),
            model: "MOZA R12 Base".into(),
            kind: crate::devices::DeviceKind::Wheelbase,
            manufacturer: "MOZA".into(),
            connected: true,
            firmware: None,
            port: Some("COM6".into()),
        };
        let job = live_job(&device, [("maximumTorque".into(), 70)].into()).unwrap();
        assert_eq!(job.registers.len(), 1);
        assert_eq!(job.registers[0].bytes, 70u16.to_be_bytes());
    }

    #[test]
    fn centring_sends_one_calibration_write() {
        let mut wire = Wire::default();
        wire.responses
            .push_back(protocol::encode(0xaa, 0x31, &[1, 0, 1]).unwrap());
        let mut session = Session::new(wire);
        session.center().unwrap();
        let frames: Vec<_> = session
            .port
            .sent
            .iter()
            .flat_map(|bytes| Decoder::new().feed(bytes))
            .collect();
        assert_eq!(frames.len(), 1);
        assert_eq!((frames[0].group, frames[0].device), (42, 0x13));
        assert_eq!(frames[0].payload, [1, 0, 1]);
    }

    #[test]
    fn a_refused_setting_does_not_stop_the_rest() {
        let mut profile = crate::lighting::default_profiles().remove(0);
        profile.wheelbase = Some(
            [
                ("maximumSteeringAngle".into(), 900),
                ("gameForceFeedbackStrength".into(), 80),
            ]
            .into_iter()
            .collect(),
        );
        let (registers, skipped) = register_values(&profile);
        let mut wire = Wire::default();
        // The range stays at its old value however often it is read; the
        // strength then takes its write.
        for (key, value) in [
            (0x01, 360u16),
            (0x01, 360),
            (0x01, 360),
            (0x01, 360),
            (0x02, 500),
            (0x02, 800),
        ] {
            let bytes = value.to_be_bytes();
            wire.responses
                .push_back(protocol::encode(0xa8, 0x31, &[key, bytes[0], bytes[1]]).unwrap());
        }
        let mut session = Session {
            port: wire,
            decoder: Decoder::new(),
        };
        let job = Job {
            id: "test".into(),
            name: "Test".into(),
            model: "R12".into(),
            port: "test".into(),
            registers,
            skipped,
        };
        let (confirmed, skipped) = session.apply(&job, || true).unwrap();
        assert_eq!(confirmed, 1);
        assert_eq!(skipped, ["Steering Range"]);
    }

    #[test]
    fn writes_changed_registers_and_verifies_readback() {
        let mut profile = crate::lighting::default_profiles().remove(0);
        profile.wheelbase = Some(
            [
                ("maximumSteeringAngle".into(), 900),
                ("gameForceFeedbackStrength".into(), 80),
            ]
            .into_iter()
            .collect(),
        );
        let (registers, skipped) = register_values(&profile);
        assert_eq!(registers[0].bytes, 450u16.to_be_bytes());
        assert_eq!(registers[1].bytes, 800u16.to_be_bytes());
        let mut wire = Wire::default();
        for (key, value) in [(0x01, 360u16), (0x01, 450), (0x02, 800)] {
            let bytes = value.to_be_bytes();
            wire.responses
                .push_back(protocol::encode(0xa8, 0x31, &[key, bytes[0], bytes[1]]).unwrap());
        }
        let mut session = Session {
            port: wire,
            decoder: Decoder::new(),
        };
        let job = Job {
            id: "preset".into(),
            name: "Test Preset".into(),
            model: "R5".into(),
            port: "test".into(),
            registers,
            skipped,
        };
        assert_eq!(session.apply(&job, || true).unwrap(), (2, vec![]));
        let writes: Vec<_> = session
            .port
            .sent
            .iter()
            .flat_map(|bytes| Decoder::new().feed(bytes))
            .filter(|frame| frame.group == 0x29)
            .map(|frame| frame.payload)
            .collect();
        assert_eq!(writes, vec![vec![0x01, 0x01, 0xc2]]);
    }
}
