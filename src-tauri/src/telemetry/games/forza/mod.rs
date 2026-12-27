pub(in crate::telemetry) mod forza_horizon_4;
pub(in crate::telemetry) mod forza_horizon_5;
pub(in crate::telemetry) mod forza_horizon_6;
pub(in crate::telemetry) mod forza_motorsport;

use crate::telemetry::{float, gear, int, rpm, speed, DriverInputs, Sample, SetupGuide};
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

const PORT: u16 = 5301;
const HORIZON_6_PORT: u16 = 5310;
const ERROR: &str = "Cannot listen for Forza Data Out on UDP ports 5301 or 5310.";
pub(in crate::telemetry) const GAMES: &[(&str, &str)] = &[
    (forza_motorsport::NAME, "forza-motorsport"),
    (forza_horizon_4::NAME, "forza-horizon-4"),
    (forza_horizon_5::NAME, "forza-horizon-5"),
    (forza_horizon_6::NAME, "forza-horizon-6"),
];

fn motorsport(name: &str) -> bool {
    name == forza_motorsport::NAME
}

pub(in crate::telemetry) fn port(name: &str) -> u16 {
    if name == forza_horizon_6::NAME {
        HORIZON_6_PORT
    } else {
        PORT
    }
}

pub(in crate::telemetry) fn supports(name: &str) -> bool {
    GAMES.iter().any(|(game, _)| *game == name)
}

pub(in crate::telemetry) fn setup(name: &str) -> SetupGuide {
    let destination = if motorsport(name) {
        "Enter 127.0.0.1 for Data Out IP Address and select the Dash packet format. This PC’s local IPv4 address works too."
    } else {
        "Enter 127.0.0.1 for Data Out IP Address. If nothing arrives, as can happen with the Microsoft Store version, use this PC’s local IPv4 address."
    };
    SetupGuide {
        game: name.into(),
        steps: vec![
            "In the game’s settings, find Data Out and turn it on.".into(),
            destination.into(),
            format!(
                "Set Data Out IP Port to {} and enter a driving session.",
                port(name)
            ),
        ],
    }
}

fn decode(data: &[u8], name: &str) -> Option<Sample> {
    let dash = match (motorsport(name), data.len()) {
        (true, 232) => None,
        (true, 311 | 331) => Some(232),
        (false, 323 | 324) => Some(244),
        _ => return None,
    };
    if int(data, 0) != 1 {
        return None;
    }
    let [vx, vy, vz] = [32, 36, 40].map(|offset| float(data, offset));
    let mut sample = Sample {
        sequence: u64::from(int(data, 4) as u32),
        rpm: rpm(float(data, 16)),
        max_rpm: rpm(float(data, 8)).filter(|value| *value >= 500),
        speed_kmh: speed(vx.hypot(vy).hypot(vz)),
        ..Sample::default()
    };
    let mut record = |label: &str, value: f32| {
        if value.is_finite() {
            sample.extra.insert(label.into(), value);
        }
    };
    record("Idle speed (RPM)", float(data, 12));
    for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
        for (offset, field, unit) in [
            (20, "Acceleration", "m/s²"),
            (32, "Local velocity", "m/s"),
            (44, "Angular velocity", "rad/s"),
        ] {
            record(
                &format!("{field} {label} ({unit})"),
                float(data, offset + axis * 4),
            );
        }
    }
    for (offset, label) in [(56, "Yaw (rad)"), (60, "Pitch (rad)"), (64, "Roll (rad)")] {
        record(label, float(data, offset));
    }
    for (offset, label) in [
        (212, "Car ordinal"),
        (216, "Car class"),
        (220, "Performance index"),
        (224, "Drivetrain type"),
        (228, "Cylinders"),
    ] {
        record(label, int(data, offset) as f32);
    }
    for (wheel, corner) in ["Front left", "Front right", "Rear left", "Rear right"]
        .into_iter()
        .enumerate()
    {
        for (offset, label) in [
            (68, "normalized suspension travel"),
            (84, "tyre slip ratio"),
            (100, "wheel angular speed (rad/s)"),
            (132, "puddle depth"),
            (148, "surface rumble"),
            (164, "normalized slip angle"),
            (180, "combined slip"),
            (196, "suspension travel (m)"),
        ] {
            record(
                &format!("{corner} {label}"),
                float(data, offset + wheel * 4),
            );
        }
        record(
            &format!("{corner} on rumble strip"),
            int(data, 116 + wheel * 4) as f32,
        );
    }
    if name == forza_horizon_6::NAME {
        record("Car group", int(data, 232) as u32 as f32);
        record("Collision velocity loss (m/s)", float(data, 236));
        record("Collided object mass (kg)", float(data, 240));
    }
    if let Some(base) = dash {
        for (index, label) in [
            "Position X (m)",
            "Position Y (m)",
            "Position Z (m)",
            "Speed (m/s)",
            "Engine power (W)",
            "Engine torque (N·m)",
            "Front left tyre temperature (°C)",
            "Front right tyre temperature (°C)",
            "Rear left tyre temperature (°C)",
            "Rear right tyre temperature (°C)",
            "Boost (psi)",
            "Fuel (0–1)",
            "Distance travelled (m)",
            "Best lap time (s)",
            "Last lap time (s)",
            "Current lap time (s)",
            "Session time (s)",
        ]
        .into_iter()
        .enumerate()
        {
            let value = float(data, base + index * 4);
            let value = if label.ends_with("(°C)") {
                // Forza sends tyre temperatures in Fahrenheit.
                (value - 32.0) / 1.8
            } else {
                value
            };
            record(label, value);
        }
        record(
            "Lap number",
            f32::from(u16::from_le_bytes(
                data[base + 68..base + 70].try_into().ok()?,
            )),
        );
        record("Race position", f32::from(data[base + 70]));
        let pedal = |offset| f32::from(data[base + offset]) / 255.0;
        let signed = |offset| (f32::from(data[base + offset] as i8) / 127.0).max(-1.0);
        record("Handbrake (0–1)", pedal(74));
        record("Driving line", signed(77));
        record("AI brake difference", signed(78));
        if data.len() == 331 {
            for (index, corner) in ["Front left", "Front right", "Rear left", "Rear right"]
                .into_iter()
                .enumerate()
            {
                record(&format!("{corner} tyre wear"), float(data, 311 + index * 4));
            }
            record("Track ordinal", int(data, 327) as f32);
        }
        sample.speed_kmh = speed(float(data, base + 12)).or(sample.speed_kmh);
        sample.gear = match data[base + 75] {
            0 => Some(-1),
            11 => Some(0),
            forward => gear(i32::from(forward)),
        };
        sample.inputs = DriverInputs {
            throttle: Some(pedal(71)),
            brake: Some(pedal(72)),
            clutch: Some(pedal(73)),
            steering: Some(signed(76)),
        };
    }
    Some(sample)
}

pub(in crate::telemetry) struct Receiver {
    name: String,
    socket: Option<UdpSocket>,
    next_bind: Instant,
}

impl Receiver {
    pub(in crate::telemetry) fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            socket: None,
            next_bind: Instant::now(),
        }
    }

    pub(in crate::telemetry) fn read(
        &mut self,
        now: Instant,
    ) -> Result<Option<Sample>, &'static str> {
        if self.socket.is_none() && now >= self.next_bind {
            self.next_bind = now + Duration::from_secs(2);
            // Every address, so the game may be told 127.0.0.1 or this PC's own.
            let socket =
                UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port(&self.name))).map_err(|_| ERROR)?;
            socket.set_nonblocking(true).map_err(|_| ERROR)?;
            self.socket = Some(socket);
        }
        let socket = self.socket.as_ref().ok_or(ERROR)?;
        let mut latest = None;
        let mut buffer = [0; 2048];
        for _ in 0..128 {
            let Ok((length, peer)) = socket.recv_from(&mut buffer) else {
                break;
            };
            if matches!(peer.ip(), std::net::IpAddr::V4(ip) if ip.is_loopback() || ip.is_private() || ip.is_link_local())
            {
                crate::telemetry::forward::send(&buffer[..length]);
                latest = decode(&buffer[..length], &self.name).or(latest);
            }
        }
        Ok(latest)
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo(name: &str) -> Vec<Sample> {
    let length = match name {
        forza_motorsport::NAME => 331,
        forza_horizon_6::NAME => 323,
        _ => 324,
    };
    let mut data = vec![1; length];
    data[..4].copy_from_slice(&1i32.to_le_bytes());
    for (at, value) in [(8, 8000.0f32), (16, 5000.0)] {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    decode(&data, name).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tyres_are_read_as_celsius_and_boost_as_psi() {
        let name = super::forza_horizon_4::NAME;
        let mut packet = vec![0; 324];
        packet[..4].copy_from_slice(&1i32.to_le_bytes());
        for (at, value) in [(268, 212.0f32), (284, -14.7)] {
            packet[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let extra = decode(&packet, name).unwrap().extra;
        assert_eq!(extra["Front left tyre temperature (°C)"], 100.0);
        assert_eq!(extra["Boost (psi)"], -14.7);
    }

    #[test]
    fn reads_dash_at_each_games_offset_and_ignores_menus() {
        for (name, length, base) in [
            (super::forza_motorsport::NAME, 311, 232),
            (super::forza_motorsport::NAME, 331, 232),
            (super::forza_horizon_4::NAME, 324, 244),
            (super::forza_horizon_5::NAME, 324, 244),
            (super::forza_horizon_6::NAME, 323, 244),
        ] {
            let mut packet = vec![0; length];
            assert!(decode(&packet, name).is_none());
            packet[..4].copy_from_slice(&1i32.to_le_bytes());
            packet[base + 12..base + 16].copy_from_slice(&25f32.to_le_bytes());
            packet[base + 71] = 255;
            packet[base + 75] = 1;
            let decoded = decode(&packet, name).unwrap();
            assert_eq!(decoded.speed_kmh, Some(90.0));
            assert_eq!(decoded.inputs.throttle, Some(1.0));
            assert_eq!(decoded.gear, Some(1));
        }
    }
}
