use crate::telemetry::{float, int, Sample, SetupGuide};
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

// This is the display name in GameConfigInfo.xml.
pub(in crate::telemetry) const NAME: &str = "LFS";
const PORT: u16 = 29998;
const ERROR: &str = "Cannot listen for Live for Speed OutGauge on 127.0.0.1:29998.";

pub(in crate::telemetry) fn setup() -> SetupGuide {
    SetupGuide {
        game: NAME.into(),
        steps: vec![
            "Close Live for Speed and open cfg.txt in its installation folder.".into(),
            "Set OutGauge Mode to 1 (driving) or 2 (driving and replays), and OutGauge Delay to 1."
                .into(),
            "Set OutGauge IP to 127.0.0.1 and OutGauge Port to 29998.".into(),
            "Reopen the game and enter a driving session in an internal camera view.".into(),
        ],
    }
}

fn decode(packet: &[u8]) -> Option<Sample> {
    let mut sample = crate::telemetry::games::outgauge::decode(packet)?;
    let car = packet[4..8].split(|byte| *byte == 0).next()?;
    if car.is_empty() || !car.iter().all(u8::is_ascii_alphanumeric) {
        return None;
    }
    sample.sequence = u64::from(int(packet, 0) as u32);
    sample
        .metadata
        .insert("Car code".into(), String::from_utf8_lossy(car).into_owned());
    sample
        .extra
        .insert("Viewed player ID".into(), f32::from(packet[11]));
    let pressure = float(packet, 32);
    if pressure.is_finite() {
        sample.extra.insert("Oil pressure (bar)".into(), pressure);
    }
    let available = int(packet, 40);
    let lit = int(packet, 44);
    for (bit, label) in [
        (3, "Pit speed limiter"),
        (7, "Shared turn signal"),
        (11, "Engine damage"),
        (12, "Rear fog light"),
        (13, "Front fog light"),
        (14, "Dipped headlights"),
        (15, "Low fuel warning"),
        (16, "Sidelights"),
        (17, "Neutral light"),
    ] {
        if available & (1 << bit) != 0 {
            sample
                .extra
                .insert(label.into(), f32::from(u8::from(lit & (1 << bit) != 0)));
        }
    }
    for (label, display) in [
        ("Dashboard display 1", &packet[60..76]),
        ("Dashboard display 2", &packet[76..92]),
    ] {
        let text =
            String::from_utf8_lossy(display.split(|byte| *byte == 0).next().unwrap_or_default());
        if !text.trim().is_empty() {
            sample.metadata.insert(label.into(), text.into_owned());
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
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, PORT)).map_err(|_| ERROR)?;
            socket.set_nonblocking(true).map_err(|_| ERROR)?;
            self.socket = Some(socket);
        }
        let socket = self.socket.as_ref().ok_or(ERROR)?;
        let mut latest = None;
        let mut buffer = [0; 97];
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
    let mut data = vec![1; 96];
    data[4..8].copy_from_slice(b"XFG\0");
    data[10] = 3;
    data[16..20].copy_from_slice(&5000.0f32.to_le_bytes());
    for at in [40, 44] {
        data[at..at + 4].copy_from_slice(&(-1i32).to_le_bytes());
    }
    decode(&data).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_outgauge_with_or_without_optional_id() {
        let mut packet = [0; 96];
        packet[4..7].copy_from_slice(b"XFG");
        packet[10] = 3;
        packet[12..16].copy_from_slice(&25.0f32.to_le_bytes());
        packet[32..36].copy_from_slice(&3.0f32.to_le_bytes());
        packet[40..44].copy_from_slice(&(1i32 << 15).to_le_bytes());
        packet[44..48].copy_from_slice(&(1i32 << 15).to_le_bytes());
        for length in [92, 96] {
            let sample = decode(&packet[..length]).unwrap();
            assert_eq!((sample.speed_kmh, sample.gear), (Some(90.0), Some(2)));
            assert_eq!(sample.metadata["Car code"], "XFG");
            assert_eq!(sample.extra["Oil pressure (bar)"], 3.0);
            assert_eq!(sample.extra["Low fuel warning"], 1.0);
        }
        assert!(decode(&packet[..95]).is_none());
    }
}
