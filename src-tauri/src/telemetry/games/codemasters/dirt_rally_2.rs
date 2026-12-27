use crate::telemetry::{float, gear, rpm, speed, DriverInputs, Sample, SetupGuide};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

pub(in crate::telemetry) const NAME: &str = "DiRT Rally 2.0";
/// These Codemasters games send the same `extradata="3"` packet. Each one's
/// name is also its folder under Documents/My Games.
pub(in crate::telemetry) const GAMES: &[(&str, &str)] = &[
    (NAME, "dirt-rally-2"),
    ("DiRT Rally", "dirt-rally"),
    ("DiRT 4", "dirt-4"),
];
const BIND_ERROR: &str =
    "Cannot listen on 127.0.0.1:20777. Close other telemetry listeners using that port.";

pub(in crate::telemetry) fn supports(name: &str) -> bool {
    GAMES.iter().any(|(game, _)| *game == name)
}

pub(in crate::telemetry) fn setup(name: &str) -> SetupGuide {
    SetupGuide {
        game: name.into(),
        steps: vec![
            format!("Close {name} after launching it at least once."),
            format!("Open Documents/My Games/{name}/hardwaresettings/hardware_settings_config.xml. For VR, use hardware_settings_config_vr.xml."),
            r#"In motion_platform, set the udp entry to <udp enabled="true" extradata="3" ip="127.0.0.1" port="20777" delay="1" />."#.into(),
            "Save the file, reopen the game and start a stage.".into(),
        ],
    }
}

fn decode(data: &[u8]) -> Option<Sample> {
    if data.len() != 264 {
        return None;
    }
    let engine_limit = rpm(float(data, 252) * 10.0).filter(|value| *value >= 500)?;
    let engine = rpm(float(data, 148) * 10.0)?;
    let pedal = |offset| {
        let value = float(data, offset);
        (0.0..=1.0).contains(&value).then_some(value)
    };
    let steering = float(data, 120);
    let raw_gear = float(data, 132);
    Some(Sample {
        rpm: Some(engine),
        max_rpm: Some(engine_limit),
        speed_kmh: speed(float(data, 28).abs()),
        gear: if raw_gear == 10.0 {
            Some(-1)
        } else if raw_gear.fract() == 0.0 && (-1.0..=9.0).contains(&raw_gear) {
            gear(raw_gear as i32)
        } else {
            None
        },
        inputs: DriverInputs {
            throttle: pedal(116),
            steering: (-1.0..=1.0).contains(&steering).then_some(steering),
            brake: pedal(124),
            clutch: pedal(128),
        },
        extra: [
            ("Session time (s)", 0),
            ("Stage time (s)", 4),
            ("Stage distance (m)", 8),
            ("Position X (m)", 16),
            ("Position Y (m)", 20),
            ("Position Z (m)", 24),
            ("Velocity X (m/s)", 32),
            ("Velocity Y (m/s)", 36),
            ("Velocity Z (m/s)", 40),
            ("Rear left suspension travel (mm)", 68),
            ("Rear right suspension travel (mm)", 72),
            ("Front left suspension travel (mm)", 76),
            ("Front right suspension travel (mm)", 80),
            ("Rear left suspension velocity (mm/s)", 84),
            ("Rear right suspension velocity (mm/s)", 88),
            ("Front left suspension velocity (mm/s)", 92),
            ("Front right suspension velocity (mm/s)", 96),
            ("Rear left wheel speed (m/s)", 100),
            ("Rear right wheel speed (m/s)", 104),
            ("Front left wheel speed (m/s)", 108),
            ("Front right wheel speed (m/s)", 112),
            ("Lateral acceleration (g)", 136),
            ("Longitudinal acceleration (g)", 140),
            ("Sector index", 192),
            ("First sector time (s)", 196),
            ("Second sector time (s)", 200),
            ("Rear left brake temperature (°C)", 204),
            ("Rear right brake temperature (°C)", 208),
            ("Front left brake temperature (°C)", 212),
            ("Front right brake temperature (°C)", 216),
            ("Stage length (m)", 244),
            ("Last stage time (s)", 248),
            ("Idle speed (RPM)", 256),
            ("Forward gears", 260),
            ("Total distance (m)", 12),
            ("Right direction X", 44),
            ("Right direction Y", 48),
            ("Right direction Z", 52),
            ("Forward direction X", 56),
            ("Forward direction Y", 60),
            ("Forward direction Z", 64),
            ("Current lap", 144),
            ("SLI light support", 152),
            ("Race position", 156),
            ("KERS level", 160),
            ("KERS capacity", 164),
            ("DRS enabled", 168),
            ("Traction control setting", 172),
            ("ABS level", 176),
            ("Fuel level", 180),
            ("Fuel capacity", 184),
            ("In pits", 188),
            ("Rear left tyre pressure (psi)", 220),
            ("Rear right tyre pressure (psi)", 224),
            ("Front left tyre pressure (psi)", 228),
            ("Front right tyre pressure (psi)", 232),
            ("Laps completed", 236),
            ("Total laps", 240),
        ]
        .into_iter()
        .filter_map(|(label, offset)| {
            let value = float(data, offset) * if offset == 256 { 10.0 } else { 1.0 };
            value.is_finite().then(|| (label.into(), value))
        })
        .collect(),
        ..Sample::default()
    })
}

pub(in crate::telemetry) struct Receiver {
    socket: Option<UdpSocket>,
    next_bind: Instant,
}

impl Receiver {
    pub(in crate::telemetry) fn new() -> Self {
        Self {
            socket: None,
            next_bind: Instant::now(),
        }
    }

    pub(in crate::telemetry) fn read(
        &mut self,
        now: Instant,
    ) -> Result<Option<Sample>, &'static str> {
        if self.socket.is_none() {
            if now < self.next_bind {
                return Err(BIND_ERROR);
            }
            self.next_bind = now + Duration::from_secs(2);
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 20777)).map_err(|_| BIND_ERROR)?;
            socket.set_nonblocking(true).map_err(|_| BIND_ERROR)?;
            self.socket = Some(socket);
        }
        let socket = self.socket.as_ref().ok_or(BIND_ERROR)?;
        let mut buffer = [0; 2048];
        let mut latest = None;
        for _ in 0..256 {
            match socket.recv_from(&mut buffer) {
                Ok((length, _)) => {
                    crate::telemetry::forward::send(&buffer[..length]);
                    if let Some(sample) = decode(&buffer[..length]) {
                        latest = Some(sample);
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.socket = None;
                    return Err(BIND_ERROR);
                }
            }
        }
        Ok(latest)
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let mut data: Vec<u8> = 1.0f32.to_le_bytes().repeat(66);
    for (at, value) in [(148, 500.0f32), (252, 800.0)] {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    decode(&data).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_dirt_rally_rev_limit_reverse_and_driver_inputs() {
        let mut packet = [0; 264];
        for (offset, value) in [
            (28, 25.0f32),
            (116, 0.75),
            (120, -0.25),
            (132, 10.0),
            (148, 675.0),
            (156, 3.0),
            (232, 24.5),
            (252, 800.0),
        ] {
            packet[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let sample = decode(&packet).unwrap();
        assert_eq!(
            (sample.rpm, sample.max_rpm, sample.gear, sample.speed_kmh),
            (Some(6750), Some(8000), Some(-1), Some(90.0))
        );
        assert_eq!(sample.inputs.throttle, Some(0.75));
        assert_eq!(sample.inputs.steering, Some(-0.25));
        assert_eq!(sample.extra["Race position"], 3.0);
        assert_eq!(sample.extra["Front right tyre pressure (psi)"], 24.5);
        assert!(decode(&packet[..263]).is_none());
        assert!(decode(&[0; 264]).is_none());
    }
}
