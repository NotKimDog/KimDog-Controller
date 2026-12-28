//! Automobilista 2's shared memory: version 14 of the Project CARS 2 layout.
//! Offsets follow the published `SharedMemory.h`, packed to 20,700 bytes.
use crate::telemetry::{
    float, gear, int, mapping, rpm, speed, DriverInputs, NativeChannel, Sample, SetupGuide,
};

pub(in crate::telemetry) const NAME: &str = "Automobilista 2";
const MAPPING: &str = "$pcars2$";
const SIZE: usize = 20_700;
/// Each of the 64 participants: active, name, position, then race progress.
const PARTICIPANT: usize = 28;
const PARTICIPANT_SIZE: usize = 100;
/// Odd while the game is part way through writing.
const SEQUENCE: usize = 7320;

const WHEELS: [&str; 4] = ["Front left", "Front right", "Rear left", "Rear right"];
const AXES: [&str; 3] = ["X", "Y", "Z"];

const FLOATS: &[(usize, &str, &str)] = &[
    (6704, "Track length", "m"),
    (6716, "Best lap time", "s"),
    (6720, "Last lap time", "s"),
    (6724, "Current lap time", "s"),
    (6728, "Split time ahead", "s"),
    (6732, "Split time behind", "s"),
    (6736, "Split time", "s"),
    (6740, "Event time remaining", "ms"),
    (6744, "Personal best lap", "s"),
    (6748, "World best lap", "s"),
    (6752, "Current sector 1 time", "s"),
    (6756, "Current sector 2 time", "s"),
    (6760, "Current sector 3 time", "s"),
    (6764, "Fastest sector 1 time", "s"),
    (6768, "Fastest sector 2 time", "s"),
    (6772, "Fastest sector 3 time", "s"),
    (6776, "Personal best sector 1 time", "s"),
    (6780, "Personal best sector 2 time", "s"),
    (6784, "Personal best sector 3 time", "s"),
    (6788, "World best sector 1 time", "s"),
    (6792, "World best sector 2 time", "s"),
    (6796, "World best sector 3 time", "s"),
    (6820, "Oil temperature", "°C"),
    (6824, "Oil pressure", "kPa"),
    (6828, "Water temperature", "°C"),
    (6832, "Water pressure", "kPa"),
    (6836, "Fuel pressure", "kPa"),
    (6840, "Fuel level", "0–1"),
    (6844, "Fuel capacity", "L"),
    (6884, "Odometer", "km"),
    (6896, "Last collision magnitude", ""),
    (6904, "Boost remaining", "%"),
    (7284, "Aero damage", "0–1"),
    (7288, "Engine damage", "0–1"),
    (7292, "Ambient temperature", "°C"),
    (7296, "Track temperature", "°C"),
    (7300, "Rain density", "0–1"),
    (7304, "Wind speed", ""),
    (7308, "Wind direction X", ""),
    (7312, "Wind direction Y", ""),
    (7316, "Cloud brightness", ""),
    (7388, "Engine speed", "rad/s"),
    (7392, "Engine torque", "N·m"),
    (7396, "Front wing", "0–1"),
    (7400, "Rear wing", "0–1"),
    (7404, "Handbrake", "0–1"),
    (19380, "Brake bias", "0–1"),
    (19384, "Turbo boost pressure", ""),
    (20572, "Snow density", "0–1"),
    (20576, "Session duration", "min"),
    (20676, "Clutch temperature", "K"),
    (20680, "Clutch wear", "0–1"),
];

const INTEGERS: &[(usize, &str)] = &[
    (4, "Build version"),
    (8, "Game state"),
    (12, "Session state"),
    (16, "Race state"),
    (24, "Participants"),
    (6572, "Laps in event"),
    (6708, "Sectors"),
    (6800, "Flag colour"),
    (6804, "Flag reason"),
    (6808, "Pit mode"),
    (6812, "Pit schedule"),
    (6816, "Car flags"),
    (6880, "Forward gears"),
    (6892, "Last collision opponent"),
    (7280, "Crash state"),
    (19248, "Mandatory pit lap"),
    (20580, "Extra laps after time"),
    (20632, "DRS state"),
    (20652, "Button mask"),
    (20656, "D-pad mask"),
    (20660, "ABS level"),
    (20664, "TC level"),
    (20668, "ERS deployment mode"),
    (20688, "Yellow flag state"),
    (20696, "Launch stage"),
];

const BOOLEANS: &[(usize, &str)] = &[
    (6712, "Lap invalidated"),
    (6888, "ABS active"),
    (6900, "Boost active"),
    (20672, "ERS auto mode"),
    (20684, "Clutch overheated"),
    (20685, "Clutch slipping"),
    (20692, "Private session"),
];

const VECTORS: &[(usize, &str, &str)] = &[
    (6908, "Orientation", "rad"),
    (6920, "Local velocity", "m/s"),
    (6932, "World velocity", "m/s"),
    (6944, "Angular velocity", "rad/s"),
    (6956, "Local acceleration", "m/s²"),
    (6968, "World acceleration", "m/s²"),
    (6980, "Extents centre", "m"),
];

const PER_WHEEL: &[(usize, &str, &str)] = &[
    (7040, "tyre rotation", "rps"),
    (7056, "tyre slip speed", "m/s"),
    (7072, "tyre temperature", "°C"),
    (7088, "tyre grip", ""),
    (7104, "tyre height above ground", "m"),
    (7120, "tyre lateral stiffness", ""),
    (7136, "tyre wear", "0–1"),
    (7152, "brake damage", "0–1"),
    (7168, "suspension damage", "0–1"),
    (7184, "brake temperature", "°C"),
    (7200, "tyre tread temperature", "K"),
    (7216, "tyre layer temperature", "K"),
    (7232, "tyre carcass temperature", "K"),
    (7248, "tyre rim temperature", "K"),
    (7264, "tyre air temperature", "K"),
    (7024, "tyre position Y", "m"),
    (7324, "wheel position Y", "m"),
    (7340, "suspension travel", "m"),
    (7356, "suspension velocity", "m/s"),
    (7372, "tyre pressure", "psi"),
    (20584, "tyre left temperature", "°C"),
    (20600, "tyre centre temperature", "°C"),
    (20616, "tyre right temperature", "°C"),
    (20636, "ride height", "cm"),
];

pub(in crate::telemetry) fn setup() -> SetupGuide {
    SetupGuide {
        game: NAME.into(),
        steps: vec![
            "In Automobilista 2, open Options > System.".into(),
            "Set Shared Memory and UDP Protocol Version to Project CARS 2.".into(),
            "Set the UDP rate to 9 for high-frequency telemetry. KimDog Controller reads the local shared-memory feed.".into(),
        ],
    }
}

pub(super) fn read() -> Option<Sample> {
    decode(&mapping::read(MAPPING, SIZE)?)
}

fn decode(data: &[u8]) -> Option<Sample> {
    if data.len() < SIZE || int(data, 0) != 14 {
        return None;
    }
    let player = int(data, 20);
    let count = int(data, 24);
    if !(0..64).contains(&player) || player >= count || count > 64 {
        return None;
    }
    let player = player as usize;
    let sequence = int(data, SEQUENCE) as u32;
    if !sequence.is_multiple_of(2) {
        return None;
    }
    let number = |offset: usize| float(data, offset);
    let mut sample = Sample {
        sequence: u64::from(sequence),
        rpm: rpm(number(6852)),
        max_rpm: rpm(number(6856)).filter(|value| *value >= 500),
        speed_kmh: speed(number(6848)),
        gear: gear(int(data, 6876)),
        inputs: DriverInputs {
            throttle: bounded(number(6864), 0.0),
            brake: bounded(number(6860), 0.0),
            clutch: bounded(number(6868), 0.0),
            steering: bounded(number(6872), -1.0),
        },
        ..Sample::default()
    };
    // The driver's own pedals, before the car's aids.
    for (label, offset) in [
        ("Unfiltered throttle", 6428),
        ("Unfiltered brake", 6432),
        ("Unfiltered steering", 6436),
        ("Unfiltered clutch", 6440),
    ] {
        record(&mut sample, label, "", number(offset));
    }
    for &(offset, label, unit) in FLOATS {
        record(&mut sample, label, unit, number(offset));
    }
    for &(offset, label) in INTEGERS {
        record(&mut sample, label, "", int(data, offset) as f32);
    }
    for &(offset, label) in BOOLEANS {
        record(
            &mut sample,
            label,
            "",
            f32::from(u8::from(data[offset] != 0)),
        );
    }
    for &(offset, label, unit) in VECTORS {
        for (index, axis) in AXES.into_iter().enumerate() {
            record(
                &mut sample,
                &format!("{label} {axis}"),
                unit,
                number(offset + index * 4),
            );
        }
    }
    for (index, wheel) in WHEELS.into_iter().enumerate() {
        for &(offset, label, unit) in PER_WHEEL {
            record(
                &mut sample,
                &format!("{wheel} {label}"),
                unit,
                number(offset + index * 4),
            );
        }
        record(
            &mut sample,
            &format!("{wheel} tyre flags"),
            "",
            int(data, 6992 + index * 4) as f32,
        );
        record(
            &mut sample,
            &format!("{wheel} terrain"),
            "",
            int(data, 7008 + index * 4) as f32,
        );
        text(
            &mut sample,
            &format!("{wheel} tyre compound"),
            &data[19388 + index * 40..19428 + index * 40],
        );
    }

    let own = PARTICIPANT + player * PARTICIPANT_SIZE;
    text(&mut sample, "Driver name", &data[own + 1..own + 65]);
    for (index, axis) in AXES.into_iter().enumerate() {
        record(
            &mut sample,
            &format!("Position {axis}"),
            "m",
            number(own + 68 + index * 4),
        );
    }
    record(&mut sample, "Lap distance", "m", number(own + 80));
    for (label, offset) in [
        ("Race position", 84),
        ("Laps completed", 88),
        ("Current lap", 92),
        ("Current sector", 96),
    ] {
        record(&mut sample, label, "", int(data, own + offset) as f32);
    }
    record(
        &mut sample,
        "Nationality",
        "",
        int(data, 20316 + player * 4) as f32,
    );

    let flags = int(data, 6816);
    record(&mut sample, "Headlights", "", bit(flags, 1));
    record(&mut sample, "Engine running", "", bit(flags, 2));
    record(&mut sample, "Engine warning", "", bit(flags, 4));
    record(&mut sample, "Pit limiter", "", bit(flags, 8));
    record(&mut sample, "ABS fitted", "", bit(flags, 16));
    record(&mut sample, "Handbrake on", "", bit(flags, 32));
    record(&mut sample, "Traction control fitted", "", bit(flags, 64));
    record(&mut sample, "Stability control fitted", "", bit(flags, 128));
    let drs = int(data, 20632);
    record(&mut sample, "DRS available", "", bit(drs, 8));
    record(&mut sample, "DRS enabled", "", bit(drs, 16));

    let flag = match int(data, 6800) {
        1 => "Green",
        2 => "Blue",
        3 | 4 => "White",
        5 => "Red",
        6 | 7 => "Yellow",
        8..=10 => "Black",
        11 => "Chequered",
        _ => "None",
    };
    sample.metadata.insert("Flag name".into(), flag.into());
    for (label, range) in [
        ("Car name", 6444..6508),
        ("Car class", 6508..6572),
        ("Track location", 6576..6640),
        ("Track variation", 6640..6704),
        ("Track location (translated)", 19252..19316),
        ("Track variation (translated)", 19316..19380),
    ] {
        text(&mut sample, label, &data[range]);
    }
    Some(sample)
}

fn bit(flags: i32, mask: i32) -> f32 {
    f32::from(u8::from(flags & mask != 0))
}

fn text(sample: &mut Sample, label: &str, bytes: &[u8]) {
    let length = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    let value = String::from_utf8_lossy(&bytes[..length]).trim().to_owned();
    if !value.is_empty() {
        sample.metadata.insert(label.into(), value);
    }
}

fn bounded(value: f32, minimum: f32) -> Option<f32> {
    (minimum..=1.0).contains(&value).then_some(value)
}

fn record(sample: &mut Sample, label: &str, unit: &str, value: f32) {
    // The game writes -1 for a time it does not have yet.
    if !value.is_finite() || (label.ends_with("time") || label.ends_with("lap")) && value < 0.0 {
        return;
    }
    sample.extra.insert(label.into(), value);
    sample.native_channels.push(NativeChannel {
        id: format!("ams2.{}", label.to_lowercase().replace(' ', "_")),
        label: label.into(),
        unit: unit.into(),
        value: f64::from(value),
    });
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let put = |data: &mut [u8], at: usize, value: [u8; 4]| data[at..at + 4].copy_from_slice(&value);
    let mut data = vec![1; SIZE];
    for (at, value) in [(0, 14i32), (20, 0), (24, 1), (SEQUENCE, 0), (6876, 3)] {
        put(&mut data, at, value.to_le_bytes());
    }
    for (at, value) in [(6848, 50.0f32), (6852, 5000.0), (6856, 8000.0)] {
        put(&mut data, at, value.to_le_bytes());
    }
    decode(&data).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_value_from_its_place_in_the_published_layout() {
        let mut packet = vec![0; SIZE];
        for (offset, value) in [(0, 14i32), (20, 1), (24, 2), (6876, 3), (6816, 8)] {
            packet[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (offset, value) in [
            (6848, 50.0f32),
            (6852, 5000.0),
            (6856, 8000.0),
            (6864, 0.5),
            (7372, 27.5),
            (20636 + 12, 7.0),
        ] {
            packet[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        packet[PARTICIPANT + PARTICIPANT_SIZE + 84] = 4;
        packet[6444..6447].copy_from_slice(b"GT3");
        packet[6888] = 1;

        let decoded = decode(&packet).unwrap();
        assert_eq!(
            (
                decoded.speed_kmh,
                decoded.rpm,
                decoded.max_rpm,
                decoded.gear,
                decoded.inputs.throttle
            ),
            (Some(180.0), Some(5000), Some(8000), Some(3), Some(0.5))
        );
        assert_eq!(decoded.extra["Front left tyre pressure"], 27.5);
        assert_eq!(decoded.extra["Rear right ride height"], 7.0);
        assert_eq!(decoded.extra["Race position"], 4.0);
        assert_eq!(decoded.extra["Pit limiter"], 1.0);
        assert_eq!(decoded.extra["ABS active"], 1.0);
        assert_eq!(decoded.metadata["Car name"], "GT3");

        // A half-written block and another game's version are both ignored.
        packet[SEQUENCE] = 1;
        assert!(decode(&packet).is_none());
        packet[SEQUENCE] = 2;
        packet[0] = 13;
        assert!(decode(&packet).is_none());
    }
}
