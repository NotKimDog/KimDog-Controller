pub(in crate::telemetry) mod american_truck_simulator;
pub(in crate::telemetry) mod euro_truck_simulator_2;

use crate::telemetry::{
    bytes, float, gear, int, mapping, rpm, speed, DriverInputs, NativeChannel, Sample,
};

const MAP_SIZE: usize = 21_600;
const TRAILER_START: usize = 6_000;
const TRAILER_SIZE: usize = 1_560;
const MAX_WHEELS: usize = 16;

pub(in crate::telemetry) fn read(game: i32) -> Option<Sample> {
    let data = mapping::read(r"Local\SCSTelemetry", MAP_SIZE)?;
    decode_scs(&data, game)
}

pub(in crate::telemetry) fn decode_scs(data: &[u8], game: i32) -> Option<Sample> {
    if data.len() != MAP_SIZE
        || data[0] == 0
        || data[4] != 0
        || int(data, 40) != 12
        || int(data, 52) != game
    {
        return None;
    }
    let sequence = u64::from_le_bytes(bytes(data, 8));
    if sequence == 0 {
        return None;
    }
    let input = |offset, low| {
        let value = float(data, offset);
        (low..=1.0).contains(&value).then_some(value)
    };
    let mut sample = Sample {
        inputs: DriverInputs {
            steering: input(956, -1.0),
            throttle: input(960, 0.0),
            brake: input(964, 0.0),
            clutch: input(968, 0.0),
        },
        sequence,
        rpm: rpm(float(data, 952)),
        max_rpm: rpm(float(data, 740)).filter(|r| *r >= 500),
        speed_kmh: speed(float(data, 948)),
        gear: gear(int(data, 504)),
        left: data[1580] != 0,
        right: data[1581] != 0,
        turns: Some((data[1578] != 0, data[1579] != 0)),
        truck_lights: Some(if data[1583] != 0 {
            2
        } else if data[1582] != 0 {
            1
        } else {
            0
        }),
        truck_wipers: Some(data[1577] != 0),
        selectors: [
            (int(data, 84) >= 1).then(|| data[1606] != 0),
            (int(data, 84) >= 2).then(|| data[1607] != 0),
        ],
        ..Sample::default()
    };
    add_truck_channels(&mut sample, data);
    add_job_channels(&mut sample, data);
    add_trailers(&mut sample, data);
    Some(sample)
}

// Offsets follow scs-telemetry-common.hpp, shared-memory revision 12.
fn add_truck_channels(sample: &mut Sample, data: &[u8]) {
    add_numbers(
        sample,
        data,
        &[
            ("Game steering (−1 to 1)", 972),
            ("Game throttle (0–1)", 976),
            ("Game brake (0–1)", 980),
            ("Game clutch (0–1)", 984),
            ("Air pressure (psi)", 992),
            ("Brake temperature (°C)", 996),
            ("Fuel (L)", 1000),
            ("Average fuel consumption (L/km)", 1004),
            ("Fuel range (km)", 1008),
            ("AdBlue (L)", 1012),
            ("Oil pressure (psi)", 1016),
            ("Oil temperature (°C)", 1020),
            ("Coolant temperature (°C)", 1024),
            ("Battery voltage (V)", 1028),
            ("Dashboard backlight (0–1)", 1032),
            ("Engine wear (0–1)", 1036),
            ("Transmission wear (0–1)", 1040),
            ("Cabin wear (0–1)", 1044),
            ("Chassis wear (0–1)", 1048),
            ("Wheel wear (0–1)", 1052),
            ("Odometer (km)", 1056),
            ("Route distance (m)", 1060),
            ("Route time (s)", 1064),
            ("World time scale", 700),
            ("Fuel capacity (L)", 704),
            ("AdBlue capacity (L)", 712),
            ("Emergency air pressure (psi)", 724),
            ("Differential ratio", 744),
        ],
    );
    for (label, offset) in [
        ("Cruise control speed (km/h)", 988),
        ("Speed limit (km/h)", 1068),
    ] {
        if let Some(kmh) = speed(float(data, offset)) {
            sample.extra.insert(label.into(), kmh);
        }
    }
    for (label, offset) in [
        ("Game clock (min)", 64),
        ("Forward gears", 68),
        ("Reverse gears", 72),
        ("Retarder steps", 76),
        ("Truck wheels", 80),
        ("Shifter slot", 104),
        ("Retarder level", 108),
        ("Front auxiliary lights", 112),
        ("Roof auxiliary lights", 116),
        ("Rest stop countdown (min)", 500),
        ("Dashboard gear", 508),
    ] {
        sample.extra.insert(label.into(), int(data, offset) as f32);
    }
    for (label, offset) in [
        ("Parking brake", 1566),
        ("Engine brake", 1567),
        ("Low air pressure", 1568),
        ("Emergency air pressure warning", 1569),
        ("Low fuel", 1570),
        ("Low AdBlue", 1571),
        ("Low oil pressure", 1572),
        ("Coolant temperature warning", 1573),
        ("Battery voltage warning", 1574),
        ("Ignition on", 1575),
        ("Engine running", 1576),
        ("Parking lights", 1582),
        ("Low beams", 1583),
        ("High beams", 1584),
        ("Beacon", 1585),
        ("Brake lights", 1586),
        ("Reverse lights", 1587),
        ("Hazards", 1588),
        ("Cruise control", 1589),
        ("Differential lock", 1608),
        ("Lift axle control", 1609),
        ("Lift axle indicator", 1610),
        ("Trailer lift axle control", 1611),
        ("Trailer lift axle indicator", 1612),
    ] {
        sample
            .extra
            .insert(label.into(), f32::from(u8::from(data[offset] != 0)));
    }
    add_placement(sample, data, 2200, "truck", "Truck");
    for (id, label, unit, offset) in [
        ("linear_velocity", "Truck linear velocity", "m/s", 1868),
        ("angular_velocity", "Truck angular velocity", "", 1880),
        ("acceleration", "Truck linear acceleration", "m/s²", 1892),
        (
            "angular_acceleration",
            "Truck angular acceleration",
            "",
            1904,
        ),
        ("cabin_angular_velocity", "Cabin angular velocity", "", 1916),
        (
            "cabin_angular_acceleration",
            "Cabin angular acceleration",
            "",
            1928,
        ),
        ("cabin_offset", "Cabin offset", "m", 2000),
        ("head_offset", "Head offset", "m", 2024),
    ] {
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            add_native(
                sample,
                format!("truck.{id}.{}", axis.to_ascii_lowercase()),
                format!("{label} {axis}"),
                unit,
                f64::from(float(data, offset + index * 4)),
            );
        }
    }

    let wheels = wheel_count(data, 80);
    for wheel in 0..wheels {
        add_wheel(
            sample,
            data,
            wheel,
            "truck",
            "Truck",
            &[
                ("suspension", "suspension deflection", "m", 1072),
                ("velocity", "velocity", "", 1136),
                ("steering", "steering", "", 1200),
                ("rotation", "rotation", "", 1264),
                ("lift", "lift", "", 1328),
                ("lift_offset", "lift offset", "", 1392),
                ("radius", "radius", "m", 752),
            ],
            1590,
        );
    }
    for (label, offset) in [
        ("Truck make", 2364),
        ("Truck model", 2492),
        ("Truck licence plate", 3212),
        ("Truck licence plate country", 3340),
    ] {
        add_text(sample, data, label, offset, 64);
    }
}

fn add_job_channels(sample: &mut Sample, data: &[u8]) {
    sample
        .extra
        .insert("On a job".into(), f32::from(u8::from(data[4300] != 0)));
    for (label, offset) in [
        ("Job finished", 4301),
        ("Job cancelled", 4302),
        ("Job delivered", 4303),
        ("Traffic offence", 4304),
        ("Toll event", 4305),
        ("Ferry event", 4306),
        ("Train event", 4307),
        ("Refuelling", 4308),
        ("Refuel payment", 4309),
    ] {
        sample
            .extra
            .insert(label.into(), f32::from(u8::from(data[offset] != 0)));
    }
    if data[4300] != 0 {
        add_numbers(
            sample,
            data,
            &[("Cargo mass (kg)", 748), ("Cargo damage (0–1)", 1468)],
        );
        for (label, offset) in [
            ("Cargo", 2620),
            ("Destination city", 2748),
            ("Destination company", 2876),
            ("Origin city", 3004),
            ("Origin company", 3132),
        ] {
            add_text(sample, data, label, offset, 64);
        }
        add_text(sample, data, "Job market", 3404, 32);
        sample.metadata.insert(
            "Job income".into(),
            u64::from_le_bytes(bytes(data, 4000)).to_string(),
        );
    }
    for (flag, label, offset) in [
        (4302, "Job cancellation penalty", 4200),
        (4303, "Job delivery revenue", 4208),
        (4304, "Fine amount", 4216),
        (4305, "Toll amount", 4224),
        (4306, "Ferry cost", 4232),
        (4307, "Train cost", 4240),
    ] {
        if data[flag] != 0 {
            sample.metadata.insert(
                label.into(),
                i64::from_le_bytes(bytes(data, offset)).to_string(),
            );
        }
    }
    if data[4303] != 0 {
        add_numbers(
            sample,
            data,
            &[
                ("Delivered cargo damage (0–1)", 1456),
                ("Delivered distance (km)", 1460),
            ],
        );
    }
    if data[4308] != 0 || data[4309] != 0 {
        add_numbers(sample, data, &[("Refuelling amount (L)", 1464)]);
    }
    if data[4304] != 0 {
        add_text(sample, data, "Traffic offence", 3436, 32);
    }
    sample.extra.insert(
        "Trailer count".into(),
        data[TRAILER_START..]
            .chunks_exact(TRAILER_SIZE)
            .filter(|trailer| trailer[80] != 0)
            .count() as f32,
    );
}

fn add_trailers(sample: &mut Sample, data: &[u8]) {
    for (index, trailer) in data[TRAILER_START..].chunks_exact(TRAILER_SIZE).enumerate() {
        if trailer[80] == 0 {
            continue;
        }
        let id = format!("trailer.{}", index + 1);
        let label = format!("Trailer {}", index + 1);
        for (key, name, offset) in [
            ("cargo_damage", "cargo damage", 152),
            ("chassis_wear", "chassis wear", 156),
            ("wheel_wear", "wheel wear", 160),
            ("body_wear", "body wear", 164),
        ] {
            add_native(
                sample,
                format!("{id}.{key}"),
                format!("{label} {name}"),
                "0–1",
                f64::from(float(trailer, offset)),
            );
        }
        add_placement(sample, trailer, 872, &id, &label);
        for (name, offset) in [
            ("make", 1176),
            ("model", 1240),
            ("body type", 1048),
            ("chain type", 1304),
        ] {
            add_text(sample, trailer, &format!("{label} {name}"), offset, 64);
        }
        for wheel in 0..wheel_count(trailer, 148) {
            add_wheel(
                sample,
                trailer,
                wheel,
                &id,
                &label,
                &[
                    ("suspension", "suspension deflection", "m", 168),
                    ("velocity", "velocity", "", 232),
                    ("steering", "steering", "", 296),
                    ("rotation", "rotation", "", 360),
                    ("lift", "lift", "", 424),
                    ("lift_offset", "lift offset", "", 488),
                    ("radius", "radius", "m", 552),
                ],
                64,
            );
        }
    }
}

fn add_numbers(sample: &mut Sample, data: &[u8], fields: &[(&str, usize)]) {
    for &(name, offset) in fields {
        let value = float(data, offset);
        if value.is_finite() {
            sample.extra.insert(name.into(), value);
        }
    }
}

fn wheel_count(data: &[u8], offset: usize) -> usize {
    (u32::from_le_bytes(bytes(data, offset)) as usize).min(MAX_WHEELS)
}

fn add_wheel(
    sample: &mut Sample,
    data: &[u8],
    wheel: usize,
    id: &str,
    label: &str,
    fields: &[(&str, &str, &str, usize)],
    on_ground: usize,
) {
    let id = format!("{id}.wheel.{}", wheel + 1);
    let label = format!("{label} wheel {}", wheel + 1);
    for &(key, name, unit, start) in fields {
        add_native(
            sample,
            format!("{id}.{key}"),
            format!("{label} {name}"),
            unit,
            f64::from(float(data, start + wheel * 4)),
        );
    }
    add_native(
        sample,
        format!("{id}.on_ground"),
        format!("{label} on ground"),
        "0/1",
        f64::from(u8::from(data[on_ground + wheel] != 0)),
    );
}

fn add_placement(sample: &mut Sample, data: &[u8], offset: usize, id: &str, label: &str) {
    for (index, (key, name, unit)) in [
        ("position.x", "position X", "m"),
        ("position.y", "position Y", "m"),
        ("position.z", "position Z", "m"),
        ("rotation.x", "rotation X", "turns"),
        ("rotation.y", "rotation Y", "turns"),
        ("rotation.z", "rotation Z", "turns"),
    ]
    .into_iter()
    .enumerate()
    {
        add_native(
            sample,
            format!("{id}.{key}"),
            format!("{label} {name}"),
            unit,
            f64::from_le_bytes(bytes(data, offset + index * 8)),
        );
    }
}

fn add_native(sample: &mut Sample, id: String, label: String, unit: &str, value: f64) {
    if value.is_finite() {
        sample.native_channels.push(NativeChannel {
            id,
            label,
            unit: unit.into(),
            value,
        });
    }
}

fn add_text(sample: &mut Sample, data: &[u8], label: &str, offset: usize, size: usize) {
    let field = &data[offset..offset + size];
    let end = field.iter().position(|&byte| byte == 0).unwrap_or(size);
    let value = String::from_utf8_lossy(&field[..end]);
    if !value.trim().is_empty() {
        sample.metadata.insert(label.into(), value.into_owned());
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let mut data = vec![1; MAP_SIZE];
    data[4] = 0;
    for (at, value) in [(40, 12i32), (52, 1), (80, 6), (504, 3)] {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (at, value) in [(740, 2500.0f32), (948, 20.0), (952, 1500.0)] {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    for trailer in data[TRAILER_START..].chunks_exact_mut(TRAILER_SIZE).skip(1) {
        trailer[80] = 0;
    }
    decode_scs(&data, 1).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_shared_ats_and_ets2_channels_and_attached_trailers() {
        let mut data = [0; MAP_SIZE];
        data[0] = 1;
        data[8] = 1;
        data[40] = 12;
        data[960..964].copy_from_slice(&0.45f32.to_le_bytes());
        data[1064..1068].copy_from_slice(&90.0f32.to_le_bytes());
        data[2364..2369].copy_from_slice(b"Truck");
        data[TRAILER_START + 80] = 1;
        data[TRAILER_START + 148..TRAILER_START + 152].copy_from_slice(&u32::MAX.to_le_bytes());
        data[TRAILER_START + 168..TRAILER_START + 172].copy_from_slice(&0.125f32.to_le_bytes());
        for game in [1, 2] {
            data[52] = game;
            let sample = decode_scs(&data, i32::from(game)).unwrap();
            assert_eq!(sample.inputs.throttle, Some(0.45));
            assert_eq!(sample.extra["Route time (s)"], 90.0);
            assert_eq!(sample.extra["Trailer count"], 1.0);
            assert_eq!(sample.metadata["Truck make"], "Truck");
            assert!(sample
                .native_channels
                .iter()
                .any(|channel| channel.id == "trailer.1.wheel.1.suspension"
                    && channel.value == 0.125));
            assert!(!sample
                .native_channels
                .iter()
                .any(|channel| channel.id.starts_with("trailer.2.")));
        }
    }
}
