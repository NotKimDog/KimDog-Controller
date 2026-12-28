use crate::telemetry::{gear, rpm, speed, DriverInputs, NativeChannel, Sample, SetupGuide};
use serde_json::Value;
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

pub(in crate::telemetry) const NAME: &str = "CarX Drift Racing Online";
const ERROR: &str = "Cannot listen for CarX telemetry on 127.0.0.1:9998.";

pub(in crate::telemetry) fn setup() -> SetupGuide {
    SetupGuide {
        game: NAME.into(),
        steps: vec![
            "Select the moddable branch in Steam > CarX Drift Racing Online > Properties > Betas.".into(),
            "With CarX closed, KimDog Controller can install KiNO, KSL and ErinsMod from their official releases.".into(),
            "In ErinsMod, turn on OutGauge API. KimDog Controller reads its local JSON feed on UDP port 9998."
                .into(),
            "Enter a track to start sending telemetry.".into(),
        ],
    }
}

fn decode(packet: &[u8]) -> Option<Sample> {
    let data: Value = serde_json::from_slice(packet).ok()?;
    let fields = data.as_object()?;
    let number = |name: &str| {
        fields
            .get(name)?
            .as_f64()
            .map(|value| value as f32)
            .filter(|value| value.is_finite())
    };
    let engine = rpm(number("rpm")?)?;
    let kmh = number("kmh").or_else(|| number("speed").and_then(speed))?;
    if !(0.0..=1000.0).contains(&kmh) {
        return None;
    }
    let pedal = |name| number(name).filter(|value| (0.0..=1.0).contains(value));
    let mut sample = Sample {
        sequence: data["time"].as_u64().unwrap_or_default(),
        rpm: Some(engine),
        max_rpm: number("limiter")
            .and_then(rpm)
            .filter(|value| *value >= 500),
        speed_kmh: Some(kmh),
        gear: data["gear"]
            .as_i64()
            .and_then(|value| i32::try_from(value).ok())
            .and_then(|value| value.checked_sub(1))
            .and_then(gear),
        inputs: DriverInputs {
            throttle: pedal("throttle"),
            brake: pedal("brake"),
            clutch: pedal("clutch"),
            steering: number("steering").filter(|value| (-1.0..=1.0).contains(value)),
        },
        ..Default::default()
    };
    if let Some(value) = data["car"]
        .as_str()
        .filter(|value| !value.is_empty() && value.len() <= 128)
    {
        sample.metadata.insert("Car".into(), value.into());
    }
    for (key, value) in fields.iter().take(128) {
        if key.len() > 64 {
            continue;
        }
        let numeric = value
            .as_f64()
            .or_else(|| value.as_bool().map(|item| f64::from(u8::from(item))));
        if let Some(value) = numeric.filter(|value| value.is_finite()) {
            let (label, unit) = match key.as_str() {
                "rpm" => ("Engine speed", "RPM"),
                "limiter" => ("Rev limiter", "RPM"),
                "kmh" => ("Vehicle speed", "km/h"),
                "mph" => ("Vehicle speed (source mph)", "mph"),
                "speed" => ("Vehicle speed (source m/s)", "m/s"),
                "time" => ("Source clock", "ms"),
                "gear" => ("OutGauge gear index", ""),
                "turbo" | "bar" => ("Boost", "bar"),
                "psi" => ("Boost", "psi"),
                "throttle" => ("Throttle", "0–1"),
                "brake" => ("Brake", "0–1"),
                "clutch" => ("Clutch", "0–1"),
                _ => (key.as_str(), ""),
            };
            sample.native_channels.push(NativeChannel {
                id: format!("carx.outgauge.{key}"),
                label: label.into(),
                unit: unit.into(),
                value,
            });
        }
    }
    Some(sample)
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
        if self.socket.is_none() && now >= self.next_bind {
            self.next_bind = now + Duration::from_secs(2);
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 9998)).map_err(|_| ERROR)?;
            socket.set_nonblocking(true).map_err(|_| ERROR)?;
            self.socket = Some(socket);
        }
        let socket = self.socket.as_ref().ok_or(ERROR)?;
        let mut buffer = [0; 8192];
        let mut latest = None;
        for _ in 0..128 {
            let Ok((length, peer)) = socket.recv_from(&mut buffer) else {
                break;
            };
            if peer.ip().is_loopback() {
                crate::telemetry::forward::send(&buffer[..length]);
                latest = decode(&buffer[..length]).or(latest);
            }
        }
        Ok(latest)
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    decode(
        br#"{"rpm":5000,"limiter":8000,"kmh":90,"mph":56,"speed":25,"time":1,"gear":3,"turbo":1,
        "throttle":1,"brake":0,"clutch":0,"steering":0,"car":"Car"}"#,
    )
    .into_iter()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_erinsmod_json_and_keeps_native_values() {
        let sample = decode(br#"{"car":"ERX","speed":25,"rpm":4850,"limiter":7200,"gear":0,"throttle":0.5,"psi":8.4}"#).unwrap();
        assert_eq!(
            (sample.speed_kmh, sample.gear, sample.rpm, sample.max_rpm),
            (Some(90.0), Some(-1), Some(4850), Some(7200))
        );
        assert_eq!(sample.inputs.throttle, Some(0.5));
        assert!(sample
            .native_channels
            .iter()
            .any(|channel| channel.id == "carx.outgauge.psi" && channel.value == 8.4));
    }
}
