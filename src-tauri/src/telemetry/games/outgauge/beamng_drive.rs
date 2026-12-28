use crate::telemetry::{float, gear, int, rpm, speed, DriverInputs, Sample, SetupGuide};
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

pub(in crate::telemetry) const NAME: &str = "BeamNG.drive";
const ERROR: &str = "Cannot listen for BeamNG telemetry on localhost ports 4444–4446.";
const FRESH: Duration = Duration::from_millis(350);

pub(in crate::telemetry) fn setup() -> SetupGuide {
    SetupGuide {
        game: NAME.into(),
        steps: vec![
            "In BeamNG.drive, open Options > Other > Protocols.".into(),
            "Enable OutGauge UDP protocol. Set IP to 127.0.0.1 and port to 4444.".into(),
            "For motion channels, optionally enable MotionSim UDP on 127.0.0.1:4445.".into(),
            "For engine and per-wheel channels, install KimDog Controller's BeamNG add-on and enable Other UDP protocols.".into(),
            "Enter a vehicle in a driving session.".into(),
        ],
    }
}

fn outgauge(data: &[u8]) -> Option<Sample> {
    if data.get(4..8)? != b"beam" {
        return None;
    }
    crate::telemetry::games::outgauge::decode(data)
}

fn motion(data: &[u8]) -> Option<Sample> {
    if data.len() != 88 || &data[..4] != b"BNG1" {
        return None;
    }
    let [x, y, z] = [16, 20, 24].map(|offset| float(data, offset));
    let mut sample = Sample {
        speed_kmh: speed(x.hypot(y).hypot(z)).filter(|value| *value <= 1600.0),
        ..Default::default()
    };
    for (index, name) in [
        "Position X (m)",
        "Position Y (m)",
        "Position Z (m)",
        "Velocity X (m/s)",
        "Velocity Y (m/s)",
        "Velocity Z (m/s)",
        "Acceleration X (m/s²)",
        "Acceleration Y (m/s²)",
        "Acceleration Z (m/s²)",
        "Up vector X",
        "Up vector Y",
        "Up vector Z",
        "Roll (rad)",
        "Pitch (rad)",
        "Yaw (rad)",
        "Roll velocity (rad/s)",
        "Pitch velocity (rad/s)",
        "Yaw velocity (rad/s)",
        "Roll acceleration (rad/s²)",
        "Pitch acceleration (rad/s²)",
        "Yaw acceleration (rad/s²)",
    ]
    .into_iter()
    .enumerate()
    {
        let value = float(data, 4 + index * 4);
        if value.is_finite() {
            sample.extra.insert(name.into(), value);
        }
    }
    Some(sample)
}

fn extended(data: &[u8]) -> Option<Sample> {
    if data.len() != 588 || &data[..4] != b"KDB1" || int(data, 4) != 1 {
        return None;
    }
    let number = |index: usize| {
        let value = float(data, 8 + index * 4);
        value.is_finite().then_some(value)
    };
    let input = |index, min| number(index).filter(|value| (min..=1.0).contains(value));
    let mut sample = Sample {
        speed_kmh: number(0).and_then(speed).filter(|value| *value <= 1600.0),
        rpm: number(1).and_then(rpm),
        max_rpm: number(2).and_then(rpm).filter(|&value| value >= 500),
        gear: number(3)
            .filter(|value| value.fract() == 0.0)
            .and_then(|value| gear(value as i32)),
        inputs: DriverInputs {
            throttle: input(4, 0.0),
            brake: input(5, 0.0),
            clutch: input(6, 0.0),
            steering: input(7, -1.0),
        },
        ..Default::default()
    };
    for (index, name) in [
        (8, "Fuel (0–1)"),
        (9, "Engine temperature (°C)"),
        (10, "Oil temperature (°C)"),
        (11, "Turbo boost (psi)"),
        (12, "Parking brake (0–1)"),
        (13, "Engine torque (N·m)"),
        (14, "Engine running"),
        (15, "Vehicle air speed (m/s)"),
    ] {
        if let Some(value) = number(index) {
            sample.extra.insert(name.into(), value);
        }
    }
    let wheel_count = int(data, 72).clamp(0, 16) as usize;
    for wheel in 0..wheel_count {
        for (index, (key, label, unit)) in [
            ("angular_velocity", "angular velocity", "rad/s"),
            ("slip", "longitudinal slip speed", "m/s"),
            ("side_slip", "lateral slip speed", "m/s"),
            ("load", "load", "N"),
            ("propulsion_torque", "propulsion torque", "N·m"),
            ("brake_surface", "brake surface temperature", "°C"),
            ("brake_core", "brake core temperature", "°C"),
            ("radius", "radius", "m"),
        ]
        .into_iter()
        .enumerate()
        {
            let value = float(data, 76 + (wheel * 8 + index) * 4);
            if value.is_finite() {
                sample
                    .native_channels
                    .push(crate::telemetry::NativeChannel {
                        id: format!("beamng.wheel.{}.{key}", wheel + 1),
                        label: format!("Wheel {} {label}", wheel + 1),
                        unit: unit.into(),
                        value: f64::from(value),
                    });
            }
        }
    }
    Some(sample)
}

struct Feed {
    port: u16,
    decode: fn(&[u8]) -> Option<Sample>,
    socket: Option<UdpSocket>,
    last: Option<(Instant, Sample)>,
}

impl Feed {
    fn new(port: u16, decode: fn(&[u8]) -> Option<Sample>) -> Self {
        Self {
            port,
            decode,
            socket: None,
            last: None,
        }
    }

    fn receive(&mut self, now: Instant) -> bool {
        let Some(socket) = &self.socket else {
            return false;
        };
        let mut buffer = [0; 1024];
        let mut changed = false;
        for _ in 0..128 {
            let Ok((length, peer)) = socket.recv_from(&mut buffer) else {
                break;
            };
            if peer.ip().is_loopback() {
                crate::telemetry::forward::send(&buffer[..length]);
                if let Some(sample) = (self.decode)(&buffer[..length]) {
                    self.last = Some((now, sample));
                    changed = true;
                }
            }
        }
        changed
    }

    fn fresh(&self, now: Instant) -> Option<&Sample> {
        self.last
            .as_ref()
            .filter(|(received, _)| now.duration_since(*received) < FRESH)
            .map(|(_, sample)| sample)
    }
}

pub(in crate::telemetry) struct Receiver {
    feeds: [Feed; 3],
    next_bind: Instant,
}

impl Receiver {
    pub(in crate::telemetry) fn new() -> Self {
        Self {
            feeds: [
                Feed::new(4444, outgauge),
                Feed::new(4445, motion),
                Feed::new(4446, extended),
            ],
            next_bind: Instant::now(),
        }
    }

    pub(in crate::telemetry) fn read(
        &mut self,
        now: Instant,
    ) -> Result<Option<Sample>, &'static str> {
        if now >= self.next_bind {
            self.next_bind = now + Duration::from_secs(2);
            for feed in &mut self.feeds {
                if feed.socket.is_none() {
                    feed.socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, feed.port))
                        .ok()
                        .filter(|socket| socket.set_nonblocking(true).is_ok());
                }
            }
        }
        if self.feeds.iter().all(|feed| feed.socket.is_none()) {
            return Err(ERROR);
        }
        let mut changed = false;
        for feed in &mut self.feeds {
            changed |= feed.receive(now);
        }
        if !changed {
            return Ok(None);
        }
        let [dashboard, motion, extended] = self.feeds.each_ref().map(|feed| feed.fresh(now));
        let mut latest = dashboard.cloned().unwrap_or_default();
        if let Some(motion) = motion {
            latest.speed_kmh = latest.speed_kmh.or(motion.speed_kmh);
            latest.extra.extend(motion.extra.clone());
        }
        if let Some(extended) = extended {
            latest.speed_kmh = latest.speed_kmh.or(extended.speed_kmh);
            latest.rpm = latest.rpm.or(extended.rpm);
            latest.gear = latest.gear.or(extended.gear);
            latest.max_rpm = extended.max_rpm;
            latest.inputs.steering = extended.inputs.steering;
            latest.inputs.throttle = latest.inputs.throttle.or(extended.inputs.throttle);
            latest.inputs.brake = latest.inputs.brake.or(extended.inputs.brake);
            latest.inputs.clutch = latest.inputs.clutch.or(extended.inputs.clutch);
            latest.native_channels.clone_from(&extended.native_channels);
            latest.extra.extend(extended.extra.clone());
            latest
                .metadata
                .insert("BeamNG add-on".into(), "Connected".into());
        }
        Ok(Some(latest))
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let mut dashboard = vec![0; 96];
    dashboard[4..8].copy_from_slice(b"beam");
    dashboard[10] = 3;
    dashboard[16..20].copy_from_slice(&5000.0f32.to_le_bytes());
    let mut moving = vec![0; 88];
    moving[..4].copy_from_slice(b"BNG1");
    let mut addon = vec![0; 588];
    addon[..4].copy_from_slice(b"KDB1");
    addon[4..8].copy_from_slice(&1u32.to_le_bytes());
    addon[12..16].copy_from_slice(&1500.0f32.to_le_bytes());
    addon[16..20].copy_from_slice(&6500.0f32.to_le_bytes());
    addon[72..76].copy_from_slice(&4u32.to_le_bytes());
    [outgauge(&dashboard), motion(&moving), extended(&addon)]
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_beamng_driver_inputs_and_motion() {
        let mut packet = [0; 96];
        packet[4..8].copy_from_slice(b"beam");
        packet[10] = 3;
        packet[12..16].copy_from_slice(&25.0f32.to_le_bytes());
        packet[48..52].copy_from_slice(&0.4f32.to_le_bytes());
        let sample = outgauge(&packet).unwrap();
        assert_eq!(
            (sample.speed_kmh, sample.gear, sample.inputs.throttle),
            (Some(90.0), Some(2), Some(0.4))
        );
        let mut motion = [0; 88];
        motion[..4].copy_from_slice(b"BNG1");
        motion[4..8].copy_from_slice(&30.0f32.to_le_bytes());
        assert_eq!(
            super::motion(&motion).unwrap().extra["Position X (m)"],
            30.0
        );
    }

    #[test]
    fn receives_motion_without_outgauge_and_expires_motion_while_addon_streams() {
        let now = Instant::now();
        let mut receiver = Receiver::new();
        receiver.next_bind = now + Duration::from_secs(5);
        for feed in &mut receiver.feeds {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            socket.set_nonblocking(true).unwrap();
            feed.socket = Some(socket);
        }
        let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let send = |index: usize, packet: &[u8], receiver: &Receiver| {
            let address = receiver.feeds[index]
                .socket
                .as_ref()
                .unwrap()
                .local_addr()
                .unwrap();
            sender.send_to(packet, address).unwrap();
        };
        let read = |receiver: &mut Receiver, time| {
            for _ in 0..100 {
                if let Some(sample) = receiver.read(time).unwrap() {
                    return sample;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("BeamNG UDP fixture did not arrive");
        };
        let mut motion = [0; 88];
        motion[..4].copy_from_slice(b"BNG1");
        motion[16..20].copy_from_slice(&10.0f32.to_le_bytes());
        send(1, &motion, &receiver);
        let sample = read(&mut receiver, now);
        assert_eq!(sample.speed_kmh, Some(36.0));
        assert_eq!(sample.rpm, None);

        let mut addon = [0; 588];
        for field in addon.chunks_exact_mut(4) {
            field.copy_from_slice(&f32::NAN.to_le_bytes());
        }
        addon[..4].copy_from_slice(b"KDB1");
        addon[4..8].copy_from_slice(&1u32.to_le_bytes());
        addon[12..16].copy_from_slice(&1500.0f32.to_le_bytes());
        addon[16..20].copy_from_slice(&6500.0f32.to_le_bytes());
        addon[72..76].copy_from_slice(&1u32.to_le_bytes());
        addon[76..80].copy_from_slice(&12.0f32.to_le_bytes());
        send(2, &addon, &receiver);
        let sample = read(&mut receiver, now + Duration::from_millis(10));
        assert_eq!(sample.speed_kmh, Some(36.0));
        assert_eq!(sample.max_rpm, Some(6500));
        assert_eq!(sample.native_channels[0].value, 12.0);
        send(2, &addon, &receiver);
        let sample = read(&mut receiver, now + FRESH);
        assert_eq!(sample.speed_kmh, None);
        assert_eq!(sample.rpm, Some(1500));
        assert!(!sample.extra.contains_key("Velocity X (m/s)"));
    }
}
