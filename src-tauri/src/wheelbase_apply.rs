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
            "Steering range",
            "maximumSteeringAngle",
            0x01,
            90,
            2700,
            1,
            2,
        ),
        (
            "In-game steering range",
            "maximumGameSteeringAngle",
            0x17,
            90,
            2700,
            1,
            2,
        ),
        (
            "Game force feedback",
            "gameForceFeedbackStrength",
            0x02,
            0,
            100,
            10,
            1,
        ),
        ("Torque limit", "maximumTorque", 0x12, 50, 100, 1, 1),
        (
            "Maximum wheel speed",
            "maximumSteeringSpeed",
            0x0a,
            0,
            200,
            10,
            1,
        ),
        (
            "Reverse force feedback",
            "gameForceFeedbackReversal",
            0x18,
            0,
            1,
            1,
            1,
        ),
        ("Natural damping", "mechanicalDamper", 0x07, 0, 100, 10, 1),
        (
            "Natural friction",
            "mechanicalFriction",
            0x08,
            0,
            100,
            10,
            1,
        ),
        ("Natural inertia", "naturalInertiaV2", 0x04, 100, 500, 10, 1),
        (
            "Wheel spring",
            "mechanicalSpringStrength",
            0x09,
            0,
            100,
            10,
            1,
        ),
        (
            "Speed-dependent damping",
            "speedDependentDamping",
            0x19,
            0,
            100,
            1,
            1,
        ),
        (
            "Damping start speed",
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
                });
            } else {
                skipped.push(label);
            }
        }
    }
    if let Some(value) = value_of("gameForceFeedbackFilter") {
        if (0..=100).contains(&value) {
            registers.push(Register {
                label: "Force feedback smoothing",
                address: 0x12,
                read: 0x1f,
                write: 0x1f,
                key: 0x4d,
                write_key: 0x4c,
                subkey: None,
                bytes: vec![value as u8],
            });
        } else {
            skipped.push("Force feedback smoothing");
        }
    }
    for (label, field, index) in [
        ("Game spring", "setGameSpringValue", 8),
        ("Game damping", "setGameDampingValue", 9),
        ("Game inertia", "setGameInertiaValue", 10),
        ("Game friction", "setGameFrictionValue", 11),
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
                });
            } else {
                skipped.push(label);
            }
        }
    }
    if value_of("softLimitStrength").is_some() {
        skipped.push("Soft stop strength");
    }
    (registers, skipped)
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
            && crate::preset_compatibility::matches(profile, std::slice::from_ref(device))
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

impl<T: Read + Write> Session<T> {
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

    fn identity(&mut self) -> io::Result<String> {
        let data = match self.query(7, 0x13, &[1], &[], &[]) {
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                self.query(7, 0x13, &[1], &[0], &[])?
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
                "Unrecognised wheelbase identity.",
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
        if reg.subkey.is_some() && bytes.len() == 2 {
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
            match readback {
                Ok(value) if value == reg.bytes => confirmed += 1,
                Ok(value) => {
                    return Err(io::Error::other(format!(
                        "{} did not match on readback. Expected {:02x?}, received {:02x?}.",
                        reg.label, reg.bytes, value
                    )))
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
    let mut session = Session {
        port,
        decoder: Decoder::new(),
    };
    let identity = session.identity().map_err(|error| error.to_string())?;
    if crate::preset_compatibility::model_key(&identity)
        != crate::preset_compatibility::model_key(model)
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

pub fn start(state: &Arc<AppState>) {
    let state = Arc::downgrade(state);
    thread::spawn(move || {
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
                    Err("Close MOZA Pit House, including its tray icon, to let KimDog write to the base.".into())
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
            name: "Test preset".into(),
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
