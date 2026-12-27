use crate::telemetry::{gear, Sample};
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

pub(in crate::telemetry) fn format(name: &str) -> Option<Format> {
    let suffix = name.strip_prefix("F1")?.trim_start_matches('®').trim();
    let number: u16 = suffix.parse().ok()?;
    let year = if number < 100 { 2000 + number } else { number };
    crate::telemetry::games::F1
        .iter()
        .find_map(|&(_, format)| (format.year == year).then_some(format))
}

type Extras = std::collections::BTreeMap<String, f32>;

/// The F1 UDP wheel order is rear-left, rear-right, front-left, front-right.
const WHEELS: [&str; 4] = ["Rear left", "Rear right", "Front left", "Front right"];

fn bytes_at<const N: usize>(row: &[u8], offset: usize) -> Option<[u8; N]> {
    row.get(offset..offset.checked_add(N)?)?.try_into().ok()
}
fn u8_at(row: &[u8], offset: usize) -> Option<f32> {
    row.get(offset).map(|v| f32::from(*v))
}
fn i8_at(row: &[u8], offset: usize) -> Option<f32> {
    row.get(offset).map(|v| f32::from(*v as i8))
}
fn u16_at(row: &[u8], offset: usize) -> Option<f32> {
    Some(f32::from(u16::from_le_bytes(bytes_at(row, offset)?)))
}
fn i16_at(row: &[u8], offset: usize) -> Option<f32> {
    Some(f32::from(i16::from_le_bytes(bytes_at(row, offset)?)))
}
fn u32_at(row: &[u8], offset: usize) -> Option<f32> {
    Some(u32::from_le_bytes(bytes_at(row, offset)?) as f32)
}
fn f32_at(row: &[u8], offset: usize) -> Option<f32> {
    Some(f32::from_le_bytes(bytes_at(row, offset)?)).filter(|v| v.is_finite())
}
fn add(extras: &mut Extras, label: impl Into<String>, value: Option<f32>) {
    if let Some(value) = value {
        extras.insert(label.into(), value);
    }
}
/// Milliseconds (optionally plus whole minutes) as seconds; zero means "not set".
fn seconds(ms: Option<f32>, minutes: Option<f32>) -> Option<f32> {
    let total = ms? + minutes.unwrap_or(0.0) * 60_000.0;
    (total > 0.0).then_some(total / 1000.0)
}

/// How the car telemetry row changed between titles. Every layout below sums to
/// the per-car stride in each title's `Format` (checked by a test).
#[derive(Clone, Copy)]
struct TelemetryLayout {
    rev_bits: bool,
    wide_temps: bool,
    surface_type: bool,
}

fn telemetry_layout(year: u16) -> TelemetryLayout {
    let (rev_bits, wide_temps, surface_type) = match year {
        2018 => (false, true, false),
        2019 => (false, true, true),
        2020 => (false, false, true),
        _ => (true, false, true),
    };
    TelemetryLayout {
        rev_bits,
        wide_temps,
        surface_type,
    }
}

struct TelemetryOffsets {
    drs: usize,
    rev_percent: usize,
    rev_bits: Option<usize>,
    brakes: usize,
    surface: usize,
    inner: usize,
    temp_size: usize,
    engine: usize,
    pressure: usize,
    surface_type: Option<usize>,
    /// Read by the layout test.
    #[cfg_attr(not(test), allow(dead_code))]
    end: usize,
}

fn telemetry_offsets(format: Format) -> TelemetryOffsets {
    let layout = telemetry_layout(format.year);
    let drs = format.gear + 3; // gear (1) + rpm (2)
    let rev_percent = drs + 1;
    let mut at = rev_percent + 1;
    let rev_bits = layout.rev_bits.then(|| {
        let offset = at;
        at += 2;
        offset
    });
    let brakes = at;
    at += 8;
    let temp_size = if layout.wide_temps { 2 } else { 1 };
    let surface = at;
    at += 4 * temp_size;
    let inner = at;
    at += 4 * temp_size;
    let engine = at;
    at += 2;
    let pressure = at;
    at += 16;
    let surface_type = layout.surface_type.then(|| {
        let offset = at;
        at += 4;
        offset
    });
    TelemetryOffsets {
        drs,
        rev_percent,
        rev_bits,
        brakes,
        surface,
        inner,
        temp_size,
        engine,
        pressure,
        surface_type,
        end: at,
    }
}

fn telemetry_extras(row: &[u8], format: Format) -> Extras {
    let o = telemetry_offsets(format);
    let mut extras = Extras::new();
    add(&mut extras, "DRS", u8_at(row, o.drs));
    add(&mut extras, "Rev lights percent", u8_at(row, o.rev_percent));
    if let Some(offset) = o.rev_bits {
        add(&mut extras, "Rev lights bit value", u16_at(row, offset));
    }
    add(
        &mut extras,
        "Engine temperature (°C)",
        u16_at(row, o.engine),
    );
    let temp = |base: usize, wheel: usize| {
        if o.temp_size == 2 {
            u16_at(row, base + wheel * 2)
        } else {
            u8_at(row, base + wheel)
        }
    };
    for (wheel, name) in WHEELS.iter().enumerate() {
        add(
            &mut extras,
            format!("{name} brake temperature (°C)"),
            u16_at(row, o.brakes + wheel * 2),
        );
        add(
            &mut extras,
            format!("{name} tyre surface temperature (°C)"),
            temp(o.surface, wheel),
        );
        add(
            &mut extras,
            format!("{name} tyre inner temperature (°C)"),
            temp(o.inner, wheel),
        );
        add(
            &mut extras,
            format!("{name} tyre pressure (psi)"),
            f32_at(row, o.pressure + wheel * 4),
        );
        if let Some(offset) = o.surface_type {
            add(
                &mut extras,
                format!("{name} surface type"),
                u8_at(row, offset + wheel),
            );
        }
    }
    extras
}

/// Car status exists in a form we can read for 2020 onwards. Offsets 0..25 are
/// shared by those titles; the tail differs (tyre wear/damage in 2020, engine
/// power in 2023+).
fn status_extras(row: &[u8], year: u16) -> Extras {
    let mut x = Extras::new();
    if year < 2020 {
        return x;
    }
    add(&mut x, "Traction control setting", u8_at(row, 0));
    add(&mut x, "ABS", u8_at(row, 1));
    add(&mut x, "Fuel mix", u8_at(row, 2));
    add(&mut x, "Front brake bias (%)", u8_at(row, 3));
    add(&mut x, "Pit limiter", u8_at(row, 4));
    add(&mut x, "Fuel in tank (kg)", f32_at(row, 5));
    add(&mut x, "Fuel capacity (kg)", f32_at(row, 9));
    add(&mut x, "Fuel remaining laps", f32_at(row, 13));
    add(&mut x, "Idle RPM", u16_at(row, 19));
    add(&mut x, "Gear count", u8_at(row, 21));
    add(&mut x, "DRS allowed", u8_at(row, 22));
    add(&mut x, "DRS activation distance (m)", u16_at(row, 23));
    let ers = if year == 2020 {
        for (wheel, name) in WHEELS.iter().enumerate() {
            add(
                &mut x,
                format!("{name} tyre wear (%)"),
                u8_at(row, 25 + wheel),
            );
            add(
                &mut x,
                format!("{name} tyre damage (%)"),
                u8_at(row, 32 + wheel),
            );
        }
        add(&mut x, "Tyre compound", u8_at(row, 29));
        add(&mut x, "Visual tyre compound", u8_at(row, 30));
        add(&mut x, "Tyre age (laps)", u8_at(row, 31));
        add(&mut x, "Front left wing damage (%)", u8_at(row, 36));
        add(&mut x, "Front right wing damage (%)", u8_at(row, 37));
        add(&mut x, "Rear wing damage (%)", u8_at(row, 38));
        add(&mut x, "DRS fault", u8_at(row, 39));
        add(&mut x, "Engine damage (%)", u8_at(row, 40));
        add(&mut x, "Gearbox damage (%)", u8_at(row, 41));
        add(&mut x, "FIA flag", i8_at(row, 42));
        43
    } else {
        add(&mut x, "Tyre compound", u8_at(row, 25));
        add(&mut x, "Visual tyre compound", u8_at(row, 26));
        add(&mut x, "Tyre age (laps)", u8_at(row, 27));
        add(&mut x, "FIA flag", i8_at(row, 28));
        if year >= 2023 {
            add(&mut x, "Engine power ICE (W)", f32_at(row, 29));
            add(&mut x, "Engine power MGU-K (W)", f32_at(row, 33));
            37
        } else {
            29
        }
    };
    add(&mut x, "ERS stored energy (J)", f32_at(row, ers));
    add(&mut x, "ERS deploy mode", u8_at(row, ers + 4));
    add(
        &mut x,
        "ERS harvested MGU-K this lap (J)",
        f32_at(row, ers + 5),
    );
    add(
        &mut x,
        "ERS harvested MGU-H this lap (J)",
        f32_at(row, ers + 9),
    );
    add(&mut x, "ERS deployed this lap (J)", f32_at(row, ers + 13));
    if year >= 2021 {
        add(&mut x, "Network paused", u8_at(row, ers + 17));
    }
    x
}

/// Offset one past the last byte `status_extras` reads, for the layout check.
#[cfg(test)]
fn status_end(year: u16) -> Option<usize> {
    match year {
        2020 => Some(60),
        2021 | 2022 => Some(47),
        2023.. => Some(55),
        _ => None,
    }
}

/// Lap data layouts: (per-car stride, minutes-part fields present, speed trap).
#[derive(Clone, Copy)]
struct LapLayout {
    stride: usize,
    kind: LapKind,
}
#[derive(Clone, Copy, PartialEq)]
enum LapKind {
    /// 2021–2022: sector times as plain u16 milliseconds.
    Ms,
    /// 2023: sector times with a minutes byte, gaps in whole milliseconds.
    Minutes,
    /// 2024+: gaps gain a minutes byte, plus the speed trap.
    MinutesAndTrap,
}

fn lap_layout(year: u16) -> Option<LapLayout> {
    match year {
        2021 | 2022 => Some(LapLayout {
            stride: 43,
            kind: LapKind::Ms,
        }),
        2023 => Some(LapLayout {
            stride: 50,
            kind: LapKind::Minutes,
        }),
        2024.. => Some(LapLayout {
            stride: 57,
            kind: LapKind::MinutesAndTrap,
        }),
        _ => None,
    }
}

/// Returns `None` when the row fails basic sanity checks, so a layout that has
/// drifted publishes nothing rather than nonsense.
fn lap_extras(row: &[u8], layout: LapLayout) -> Option<Extras> {
    let mut x = Extras::new();
    add(&mut x, "Last lap time (s)", seconds(u32_at(row, 0), None));
    add(
        &mut x,
        "Current lap time (s)",
        seconds(u32_at(row, 4), None),
    );
    // Offsets of the fields after the two lap clocks, per layout.
    let (s1, s2, front, leader, distance) = match layout.kind {
        LapKind::Ms => (
            seconds(u16_at(row, 8), None),
            seconds(u16_at(row, 10), None),
            None,
            None,
            12,
        ),
        LapKind::Minutes => (
            seconds(u16_at(row, 8), u8_at(row, 10)),
            seconds(u16_at(row, 11), u8_at(row, 13)),
            seconds(u16_at(row, 14), None),
            seconds(u16_at(row, 16), None),
            18,
        ),
        LapKind::MinutesAndTrap => (
            seconds(u16_at(row, 8), u8_at(row, 10)),
            seconds(u16_at(row, 11), u8_at(row, 13)),
            seconds(u16_at(row, 14), u8_at(row, 16)),
            seconds(u16_at(row, 17), u8_at(row, 19)),
            20,
        ),
    };
    add(&mut x, "Sector 1 time (s)", s1);
    add(&mut x, "Sector 2 time (s)", s2);
    add(&mut x, "Gap to car in front (s)", front);
    add(&mut x, "Gap to leader (s)", leader);
    add(&mut x, "Lap distance (m)", f32_at(row, distance));
    add(&mut x, "Total distance (m)", f32_at(row, distance + 4));
    add(&mut x, "Safety car delta (s)", f32_at(row, distance + 8));
    let b = distance + 12; // first single-byte field: car position
    let position = *row.get(b)?;
    let sector = *row.get(b + 4)?;
    let pit = *row.get(b + 2)?;
    if position > 22 || sector > 2 || pit > 2 {
        return None;
    }
    add(&mut x, "Race position", u8_at(row, b));
    add(&mut x, "Lap number", u8_at(row, b + 1));
    add(&mut x, "Pit status", u8_at(row, b + 2));
    add(&mut x, "Pit stops", u8_at(row, b + 3));
    add(&mut x, "Sector index", u8_at(row, b + 4));
    add(&mut x, "Lap invalid", u8_at(row, b + 5));
    add(&mut x, "Penalties (s)", u8_at(row, b + 6));
    add(&mut x, "Warnings", u8_at(row, b + 7));
    let mut n = b + 8;
    if layout.kind != LapKind::Ms {
        add(&mut x, "Corner cutting warnings", u8_at(row, n));
        n += 1;
    }
    add(&mut x, "Unserved drive-through penalties", u8_at(row, n));
    add(&mut x, "Unserved stop-go penalties", u8_at(row, n + 1));
    add(&mut x, "Grid position", u8_at(row, n + 2));
    add(&mut x, "Driver status", u8_at(row, n + 3));
    add(&mut x, "Result status", u8_at(row, n + 4));
    add(&mut x, "Pit lane timer active", u8_at(row, n + 5));
    add(
        &mut x,
        "Pit lane time (s)",
        seconds(u16_at(row, n + 6), None),
    );
    add(
        &mut x,
        "Pit stop timer (s)",
        seconds(u16_at(row, n + 8), None),
    );
    add(&mut x, "Should serve penalty in pit", u8_at(row, n + 10));
    if layout.kind == LapKind::MinutesAndTrap {
        add(
            &mut x,
            "Speed trap fastest speed (km/h)",
            f32_at(row, n + 11),
        );
        add(&mut x, "Speed trap fastest lap", u8_at(row, n + 15));
    }
    Some(x)
}

/// Per-car motion entry: 60 bytes in every supported title.
const MOTION_STRIDE: usize = 60;

fn motion_extras(row: &[u8]) -> Extras {
    let mut x = Extras::new();
    for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
        add(
            &mut x,
            format!("Position {name} (m)"),
            f32_at(row, axis * 4),
        );
        add(
            &mut x,
            format!("Velocity {name} (m/s)"),
            f32_at(row, 12 + axis * 4),
        );
        // Direction vectors are normalised to i16 range.
        add(
            &mut x,
            format!("Forward direction {name}"),
            i16_at(row, 24 + axis * 2).map(|v| v / 32767.0),
        );
        add(
            &mut x,
            format!("Right direction {name}"),
            i16_at(row, 30 + axis * 2).map(|v| v / 32767.0),
        );
    }
    add(&mut x, "Lateral G", f32_at(row, 36));
    add(&mut x, "Longitudinal G", f32_at(row, 40));
    add(&mut x, "Vertical G", f32_at(row, 44));
    add(&mut x, "Yaw (rad)", f32_at(row, 48));
    add(&mut x, "Pitch (rad)", f32_at(row, 52));
    add(&mut x, "Roll (rad)", f32_at(row, 56));
    x
}

#[derive(Default)]
struct Decoder {
    player: Option<(u64, u8)>,
    frame: Option<u32>,
    max_rpm: Option<u32>,
    /// Latest values from the slower packets, merged into each telemetry sample.
    status: Extras,
    lap: Extras,
    motion: Extras,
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
        let body = format.header + format.cars * MOTION_STRIDE;
        let lap = lap_layout(format.year);
        let stride = match kind {
            6 if packet.len() == format.header + format.cars * format.telemetry + format.tail => {
                format.telemetry
            }
            7 if packet.len() == format.header + format.cars * format.status => format.status,
            // Motion carries extra player-only data in some titles.
            0 if (body..=body + 200).contains(&packet.len()) => MOTION_STRIDE,
            // Lap data may be followed by two time-trial car indices.
            2 if lap.is_some_and(|l| {
                let size = format.header + format.cars * l.stride;
                [size, size + 2].contains(&packet.len())
            }) =>
            {
                lap?.stride
            }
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
        match kind {
            7 => {
                self.max_rpm = Some(u32::from(word(format.max_rpm)))
                    .filter(|rpm| (1000..=30_000).contains(rpm));
                self.status = status_extras(row, format.year);
                return None;
            }
            0 => {
                self.motion = motion_extras(row);
                return None;
            }
            2 => {
                if let Some(extras) = lap.and_then(|layout| lap_extras(row, layout)) {
                    self.lap = extras;
                }
                return None;
            }
            _ => {}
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
            let value = crate::telemetry::float(row, offset);
            range.contains(&value).then_some(value)
        };
        let inputs = if format.gear == 6 {
            let percent = |value: u8| (value <= 100).then_some(f32::from(value) / 100.0);
            let steering = row[3] as i8;
            crate::telemetry::DriverInputs {
                throttle: percent(row[2]),
                brake: percent(row[4]),
                clutch: percent(row[5]),
                steering: (-100..=100)
                    .contains(&steering)
                    .then_some(f32::from(steering) / 100.0),
            }
        } else {
            crate::telemetry::DriverInputs {
                throttle: input(2, 0.0..=1.0),
                steering: input(6, -1.0..=1.0),
                brake: input(10, 0.0..=1.0),
                clutch: (row[14] <= 100).then_some(f32::from(row[14]) / 100.0),
            }
        };
        let mut extra = telemetry_extras(row, format);
        extra.extend(self.status.clone());
        extra.extend(self.lap.clone());
        extra.extend(self.motion.clone());
        Some(Sample {
            sequence: u64::from(frame),
            extra,
            inputs,
            rpm: Some(u32::from(word(format.gear + 1))),
            max_rpm: Some(self.max_rpm.unwrap_or(15_000)),
            speed_kmh: Some(f32::from(word(0))),
            gear: gear(i32::from(row[format.gear] as i8)),
            ..Sample::default()
        })
    }
}

pub(in crate::telemetry) struct Receiver {
    socket: Option<UdpSocket>,
    next_bind: Instant,
    decoder: Decoder,
}

impl Receiver {
    pub(in crate::telemetry) fn new() -> Self {
        Self {
            socket: None,
            next_bind: Instant::now(),
            decoder: Decoder::default(),
        }
    }

    pub(in crate::telemetry) fn read(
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
                    crate::telemetry::forward::send(&buffer[..len]);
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

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo(format: Format) -> Vec<Sample> {
    let car = 0;
    let mut decoder = Decoder::default();
    let packet = |kind: u8, length: usize, frame: u32| {
        let mut data = vec![0; length];
        data[..2].copy_from_slice(&format.year.to_le_bytes());
        data[format.version] = 1;
        data[format.version + 1] = kind;
        data[format.player] = car;
        data[format.frame..format.frame + 4].copy_from_slice(&frame.to_le_bytes());
        data
    };
    let cars = format.cars;
    let mut slower = vec![
        packet(7, format.header + cars * format.status, 1),
        packet(0, format.header + cars * MOTION_STRIDE + 120, 2),
    ];
    if let Some(lap) = lap_layout(format.year) {
        slower.push(packet(2, format.header + cars * lap.stride + 2, 3));
    }
    for data in &slower {
        decoder.read(data, format);
    }
    let length = format.header + cars * format.telemetry + format.tail;
    decoder
        .read(&packet(6, length, 4), format)
        .into_iter()
        .collect()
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

    fn put_u16(packet: &mut [u8], offset: usize, value: u16) {
        packet[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put_u32(packet: &mut [u8], offset: usize, value: u32) {
        packet[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put_f32(packet: &mut [u8], offset: usize, value: f32) {
        packet[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn header(format: Format, kind: u8, car: usize, len: usize, frame: u32) -> Vec<u8> {
        let mut packet = vec![0; len];
        packet[..2].copy_from_slice(&format.year.to_le_bytes());
        packet[format.version] = 1;
        packet[format.version + 1] = kind;
        packet[format.player] = car as u8;
        packet[format.frame..format.frame + 4].copy_from_slice(&frame.to_le_bytes());
        packet
    }

    #[test]
    fn every_derived_layout_sums_to_the_stride_the_title_declares() {
        for &(name, format) in crate::telemetry::games::F1 {
            assert_eq!(
                telemetry_offsets(format).end,
                format.telemetry,
                "{name} telemetry"
            );
            if let Some(end) = status_end(format.year) {
                assert_eq!(end, format.status, "{name} status");
            }
            // Telemetry reads must fit inside the per-car row.
            let row = vec![0u8; format.telemetry];
            assert!(
                telemetry_extras(&row, format).contains_key("Engine temperature (°C)"),
                "{name}"
            );
        }
        assert_eq!(lap_layout(2022).unwrap().stride, 43);
        assert_eq!(lap_layout(2023).unwrap().stride, 50);
        assert_eq!(lap_layout(2025).unwrap().stride, 57);
        assert!(lap_layout(2020).is_none());
    }

    #[test]
    fn telemetry_row_gains_tyre_brake_and_engine_channels_in_wheel_order() {
        let car = 3;
        let mut packet = telemetry(MODERN, car);
        let at = MODERN.header + car * MODERN.telemetry;
        let o = telemetry_offsets(MODERN);
        packet[at + o.drs] = 1;
        packet[at + o.rev_percent] = 80;
        put_u16(&mut packet, at + o.brakes + 2, 640); // rear right
        packet[at + o.surface + 2] = 91; // front left surface
        packet[at + o.inner + 3] = 88; // front right inner
        put_u16(&mut packet, at + o.engine, 112);
        put_f32(&mut packet, at + o.pressure, 21.5); // rear left
        let mut decoder = Decoder::default();
        let sample = decoder.read(&packet, MODERN).unwrap();
        assert_eq!(sample.extra["DRS"], 1.0);
        assert_eq!(sample.extra["Rev lights percent"], 80.0);
        assert_eq!(sample.extra["Rear right brake temperature (°C)"], 640.0);
        assert_eq!(
            sample.extra["Front left tyre surface temperature (°C)"],
            91.0
        );
        assert_eq!(
            sample.extra["Front right tyre inner temperature (°C)"],
            88.0
        );
        assert_eq!(sample.extra["Engine temperature (°C)"], 112.0);
        assert_eq!(sample.extra["Rear left tyre pressure (psi)"], 21.5);
    }

    #[test]
    fn slower_packets_are_merged_into_the_next_telemetry_sample() {
        let format = MODERN;
        let car = 2;
        let mut decoder = Decoder::default();

        let mut status = header(
            format,
            7,
            car,
            format.header + format.cars * format.status,
            1,
        );
        let at = format.header + car * format.status;
        status[at + 3] = 57; // brake bias
        put_f32(&mut status, at + 5, 63.5); // fuel in tank
        put_u16(&mut status, at + format.max_rpm, 13_000);
        status[at + 27] = 4; // tyre age
        put_f32(&mut status, at + 29, 750_000.0); // ICE power (2023+)
        put_f32(&mut status, at + 37, 2_500_000.0); // ERS store
        status[at + 41] = 2; // ERS mode
        assert!(decoder.read(&status, format).is_none());

        let mut lap = header(format, 2, car, format.header + format.cars * 57 + 2, 2);
        let lap_at = format.header + car * 57;
        put_u32(&mut lap, lap_at, 91_234); // last lap
        put_u32(&mut lap, lap_at + 4, 30_000); // current lap
        put_u16(&mut lap, lap_at + 8, 29_500); // sector 1 ms
        lap[lap_at + 10] = 1; // sector 1 minutes → 89.5 s
        put_u16(&mut lap, lap_at + 17, 1_250); // gap to leader
        put_f32(&mut lap, lap_at + 20, 1234.5); // lap distance
        lap[lap_at + 32] = 5; // position
        lap[lap_at + 33] = 7; // lap number
        lap[lap_at + 36] = 1; // sector
        lap[lap_at + 40] = 2; // corner cutting warnings
        put_f32(&mut lap, lap_at + 52, 331.5); // speed trap
        assert!(decoder.read(&lap, format).is_none());

        let mut motion = header(format, 0, car, format.header + format.cars * 60 + 120, 3);
        let m = format.header + car * 60;
        put_f32(&mut motion, m, 100.0); // world X
        put_f32(&mut motion, m + 36, 1.75); // lateral G
        put_f32(&mut motion, m + 48, 0.5); // yaw
        assert!(decoder.read(&motion, format).is_none());

        let mut packet = telemetry(format, car);
        packet[format.player] = car as u8;
        packet[format.frame..format.frame + 4].copy_from_slice(&4u32.to_le_bytes());
        let sample = decoder.read(&packet, format).unwrap();
        assert_eq!(sample.max_rpm, Some(13_000));
        assert_eq!(sample.extra["Front brake bias (%)"], 57.0);
        assert_eq!(sample.extra["Fuel in tank (kg)"], 63.5);
        assert_eq!(sample.extra["Tyre age (laps)"], 4.0);
        assert_eq!(sample.extra["Engine power ICE (W)"], 750_000.0);
        assert_eq!(sample.extra["ERS stored energy (J)"], 2_500_000.0);
        assert_eq!(sample.extra["ERS deploy mode"], 2.0);
        assert_eq!(sample.extra["Last lap time (s)"], 91.234);
        assert_eq!(sample.extra["Current lap time (s)"], 30.0);
        assert_eq!(sample.extra["Sector 1 time (s)"], 89.5);
        assert_eq!(sample.extra["Gap to leader (s)"], 1.25);
        assert_eq!(sample.extra["Lap distance (m)"], 1234.5);
        assert_eq!(sample.extra["Race position"], 5.0);
        assert_eq!(sample.extra["Lap number"], 7.0);
        assert_eq!(sample.extra["Sector index"], 1.0);
        assert_eq!(sample.extra["Corner cutting warnings"], 2.0);
        assert_eq!(sample.extra["Speed trap fastest speed (km/h)"], 331.5);
        assert_eq!(sample.extra["Position X (m)"], 100.0);
        assert_eq!(sample.extra["Lateral G"], 1.75);
        assert_eq!(sample.extra["Yaw (rad)"], 0.5);
    }

    #[test]
    fn older_titles_read_the_layout_they_actually_have() {
        // 2018 uses one-byte inputs and 16-bit tyre temperatures.
        let (_, f18) = crate::telemetry::games::F1[0];
        let o = telemetry_offsets(f18);
        let mut row = vec![0u8; f18.telemetry];
        put_u16(&mut row, o.surface, 301);
        put_u16(&mut row, o.inner + 4, 302); // wheel 2 = front left, 2 bytes each
        let x = telemetry_extras(&row, f18);
        assert_eq!(x["Rear left tyre surface temperature (°C)"], 301.0);
        assert_eq!(x["Front left tyre inner temperature (°C)"], 302.0);
        assert!(!x.contains_key("Rear left surface type"));
        assert!(!x.contains_key("Rev lights bit value"));
        // 2020 status carries tyre wear and wing damage, 2021 does not.
        let mut status = vec![0u8; 60];
        status[25] = 11; // rear left wear
        status[36] = 7; // front left wing
        let x = status_extras(&status, 2020);
        assert_eq!(x["Rear left tyre wear (%)"], 11.0);
        assert_eq!(x["Front left wing damage (%)"], 7.0);
        assert!(!status_extras(&[0u8; 47], 2022).contains_key("Rear left tyre wear (%)"));
        assert!(status_extras(&[0u8; 52], 2018).is_empty());
    }

    #[test]
    fn a_lap_row_that_fails_sanity_checks_publishes_nothing() {
        let layout = lap_layout(2024).unwrap();
        let mut row = vec![0u8; layout.stride];
        row[32] = 99; // impossible race position
        assert!(lap_extras(&row, layout).is_none());
        row[32] = 4;
        assert!(lap_extras(&row, layout).is_some());
        // A packet whose length matches no known layout is ignored outright.
        let mut decoder = Decoder::default();
        let odd = header(MODERN, 2, 0, MODERN.header + MODERN.cars * 55, 1);
        assert!(decoder.read(&odd, MODERN).is_none());
        assert!(decoder.lap.is_empty());
    }
}
