use super::{gear, Sample};
use std::{
    io,
    net::{Ipv4Addr, UdpSocket},
    time::{Duration, Instant},
};

const PORT: u16 = 20777;
#[derive(Clone, Copy)]
pub(in crate::telemetry) struct Format {
    pub year: u16,
    pub header: usize,
    pub player: usize,
    pub frame: usize,
    pub version: usize,
    pub cars: usize,
    pub telemetry: usize,
    pub tail: usize,
    pub status: usize,
    pub gear: usize,
    pub max_rpm: usize,
}

pub(in crate::telemetry) const MODERN: Format = Format {
    year: 2025,
    header: 29,
    player: 27,
    frame: 23,
    version: 5,
    cars: 22,
    telemetry: 60,
    tail: 3,
    status: 55,
    gear: 15,
    max_rpm: 17,
};

pub(in crate::telemetry) const F1_21_LAYOUT: Format = Format {
    year: 2021,
    header: 24,
    player: 22,
    frame: 18,
    version: 4,
    status: 47,
    ..MODERN
};

pub(super) fn format(name: &str) -> Option<Format> {
    let suffix = name.strip_prefix("F1")?.trim_start_matches('®').trim();
    let number: u16 = suffix.parse().ok()?;
    let year = if number < 100 { 2000 + number } else { number };
    super::games::F1
        .iter()
        .find_map(|&(_, format)| (format.year == year).then_some(format))
}

#[derive(Default)]
struct Decoder {
    player: Option<(u64, u8)>,
    frame: Option<u32>,
    max_rpm: Option<u32>,
}

impl Decoder {
    fn read(&mut self, packet: &[u8], format: Format) -> Option<Sample> {
        let header = packet.get(..format.header)?;
        if u16::from_le_bytes(header[..2].try_into().ok()?) != format.year
            || header[format.version] != 1
        {
            return None;
        }
        let car = usize::from(header[format.player]);
        let kind = header[format.version + 1];
        let stride = match kind {
            6 if packet.len() == format.header + format.cars * format.telemetry + format.tail => {
                format.telemetry
            }
            7 if packet.len() == format.header + format.cars * format.status => format.status,
            _ => return None,
        };
        if car >= format.cars {
            return None;
        }
        let session = u64::from_le_bytes(
            header[format.version + 2..format.version + 10]
                .try_into()
                .ok()?,
        );
        let player = (session, header[format.player]);
        if self.player != Some(player) {
            *self = Self {
                player: Some(player),
                ..Self::default()
            };
        }
        let row = &packet[format.header + car * stride..][..stride];
        let word = |offset: usize| u16::from_le_bytes([row[offset], row[offset + 1]]);
        if kind == 7 {
            self.max_rpm =
                Some(u32::from(word(format.max_rpm))).filter(|rpm| (1000..=30_000).contains(rpm));
            return None;
        }
        let frame = u32::from_le_bytes(header[format.frame..format.frame + 4].try_into().ok()?);
        if self
            .frame
            .is_some_and(|old| (frame.wrapping_sub(old) as i32) <= 0)
        {
            return None;
        }
        self.frame = Some(frame);
        let input = |offset, range: std::ops::RangeInclusive<f32>| {
            let value = super::float(row, offset);
            range.contains(&value).then_some(value)
        };
        let inputs = if format.gear == 6 {
            let percent = |value: u8| (value <= 100).then_some(f32::from(value) / 100.0);
            let steering = row[3] as i8;
            super::DriverInputs {
                throttle: percent(row[2]),
                brake: percent(row[4]),
                clutch: percent(row[5]),
                steering: (-100..=100)
                    .contains(&steering)
                    .then_some(f32::from(steering) / 100.0),
            }
        } else {
            super::DriverInputs {
                throttle: input(2, 0.0..=1.0),
                steering: input(6, -1.0..=1.0),
                brake: input(10, 0.0..=1.0),
                clutch: (row[14] <= 100).then_some(f32::from(row[14]) / 100.0),
            }
        };
        Some(Sample {
            sequence: u64::from(frame),
            inputs,
            rpm: Some(u32::from(word(format.gear + 1))),
            max_rpm: Some(self.max_rpm.unwrap_or(15_000)),
            speed_kmh: Some(f32::from(word(0))),
            gear: gear(i32::from(row[format.gear] as i8)),
            ..Sample::default()
        })
    }
}

pub(super) struct Receiver {
    socket: Option<UdpSocket>,
    next_bind: Instant,
    decoder: Decoder,
}

impl Receiver {
    pub(super) fn new() -> Self {
        Self {
            socket: None,
            next_bind: Instant::now(),
            decoder: Decoder::default(),
        }
    }

    pub(super) fn read(
        &mut self,
        format: Format,
        now: Instant,
    ) -> Result<Option<Sample>, &'static str> {
        const BIND_ERROR: &str = "Cannot listen on 127.0.0.1:20777. Close the other telemetry listener and check the in-game UDP port.";
        if self.socket.is_none() {
            if now < self.next_bind {
                return Err(BIND_ERROR);
            }
            self.next_bind = now + Duration::from_secs(2);
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, PORT)).map_err(|_| BIND_ERROR)?;
            socket.set_nonblocking(true).map_err(|_| BIND_ERROR)?;
            self.socket = Some(socket);
        }
        let socket = self
            .socket
            .as_ref()
            .expect("F1 UDP listener should be open");
        let mut buffer = [0; 2048];
        let mut latest = None;
        for _ in 0..256 {
            match socket.recv_from(&mut buffer) {
                Ok((len, peer)) if peer.ip().is_loopback() => {
                    if let Some(sample) = self.decoder.read(&buffer[..len], format) {
                        latest = Some(sample);
                    }
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.socket = None;
                    return Err(BIND_ERROR);
                }
            }
        }
        Ok(latest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn telemetry(format: Format, car: usize) -> Vec<u8> {
        let mut packet = vec![0; format.header + format.cars * format.telemetry + format.tail];
        packet[..2].copy_from_slice(&format.year.to_le_bytes());
        packet[format.version] = 1;
        packet[format.version + 1] = 6;
        packet[format.player] = car as u8;
        let at = format.header + car * format.telemetry;
        packet[at..at + 2].copy_from_slice(&231u16.to_le_bytes());
        packet[at + format.gear - 1] = 74;
        packet[at + format.gear] = 6;
        packet[at + format.gear + 1..at + format.gear + 3]
            .copy_from_slice(&11_800u16.to_le_bytes());
        packet
    }

    #[test]
    fn receives_a_car_sample_over_loopback_udp() {
        let mut receiver = Receiver::new();
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        socket.set_nonblocking(true).unwrap();
        let target = socket.local_addr().unwrap();
        receiver.socket = Some(socket);
        let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        sender.send_to(&telemetry(MODERN, 0), target).unwrap();
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            let now = Instant::now();
            if let Some(sample) = receiver.read(MODERN, now).unwrap() {
                assert_eq!(sample.rpm, Some(11_800));
                break;
            }
            assert!(now < deadline, "UDP packet did not arrive");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn reads_local_car_and_rejects_stale_or_mismatched_packets_for_each_title() {
        for &(name, layout) in crate::telemetry::games::F1 {
            assert_eq!(format(name).unwrap().year, layout.year);
            let mut decoder = Decoder::default();
            let car = layout.cars - 1;
            let mut status = vec![0; layout.header + layout.cars * layout.status];
            status[..2].copy_from_slice(&layout.year.to_le_bytes());
            status[layout.version] = 1;
            status[layout.version + 1] = 7;
            status[layout.player] = car as u8;
            let offset = layout.header + car * layout.status + layout.max_rpm;
            status[offset..offset + 2].copy_from_slice(&13_500u16.to_le_bytes());
            assert!(decoder.read(&status, layout).is_none());
            let mut packet = telemetry(layout, car);
            assert!(decoder
                .read(
                    &packet,
                    Format {
                        year: 2017,
                        ..layout
                    }
                )
                .is_none());
            assert!(decoder.read(&packet[..100], layout).is_none());
            let sample = decoder.read(&packet, layout).unwrap();
            assert_eq!(
                (sample.rpm, sample.max_rpm, sample.speed_kmh, sample.gear),
                (Some(11_800), Some(13_500), Some(231.0), Some(6)),
                "{name}"
            );
            assert!(decoder.read(&packet, layout).is_none());
            packet[layout.version + 2] = 1;
            assert_eq!(decoder.read(&packet, layout).unwrap().max_rpm, Some(15_000));
            packet[layout.player] = 255;
            assert!(decoder.read(&packet, layout).is_none());
        }
    }
}
