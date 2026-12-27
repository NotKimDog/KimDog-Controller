use crate::telemetry::{float, gear, int, mapping, rpm, NativeChannel, Sample};

const PHYSICS_SIZE: usize = 580;
const GRAPHICS_SIZE: usize = 296;
const STATIC_SIZE: usize = 684;
const CORNERS: [&str; 4] = ["Front left", "Front right", "Rear left", "Rear right"];

pub(in crate::telemetry) fn read() -> Option<Sample> {
    let graphics = mapping::read(r"Local\acpmf_graphics", GRAPHICS_SIZE)?;
    if int(&graphics, 4) != 2 {
        return None;
    }
    let physics = mapping::read(r"Local\acpmf_physics", PHYSICS_SIZE)?;
    let info = mapping::read(r"Local\acpmf_static", STATIC_SIZE);
    let mut sample = decode(&physics, &graphics, info.as_deref());
    add_csp(&mut sample);
    Some(sample)
}

fn add_csp(sample: &mut Sample) {
    use std::cell::Cell;
    use std::time::{Duration, Instant};
    thread_local! {
        static SEEN: Cell<Option<(i32, Instant)>> = const { Cell::new(None) };
    }
    let Some(data) = mapping::read(r"Local\KimDogAssettoCorsaCsp", 172) else {
        SEEN.with(|seen| seen.set(None));
        return;
    };
    let sequence = int(&data, 0);
    if sequence <= 0 || int(&data, 4) != 1 || sequence != int(&data, 168) {
        return;
    }
    let now = Instant::now();
    if !SEEN.with(|seen| {
        if let Some((previous, time)) = seen.get() {
            if previous == sequence {
                return now.duration_since(time) < Duration::from_millis(500);
            }
        }
        seen.set(Some((sequence, now)));
        true
    }) {
        return;
    }
    add_csp_values(sample, &data);
}

fn add_csp_values(sample: &mut Sample, data: &[u8]) {
    for (index, label) in [
        "CSP drift points",
        "CSP instant drift points",
        "CSP drift combo",
        "CSP drift valid",
        "CSP coolant temperature (°C)",
        "CSP oil temperature (°C)",
        "CSP oil pressure",
        "CSP exhaust temperature",
        "CSP battery voltage (V)",
        "CSP body wetness (0–1)",
        "CSP session distance (km)",
        "CSP powered wheel speed (km/h)",
    ]
    .into_iter()
    .enumerate()
    {
        add_floats(sample, data, &[(label, 8 + index * 4)]);
    }
    for (wheel, corner) in CORNERS.iter().enumerate() {
        for (index, label) in [
            "surface grip",
            "surface dirt",
            "surface damping",
            "water thickness (m)",
            "toe angle (°)",
            "loaded tyre radius (m)",
            "suspension damage",
        ]
        .into_iter()
        .enumerate()
        {
            add_floats(
                sample,
                data,
                &[(
                    &format!("CSP {corner} {label}"),
                    56 + wheel * 28 + index * 4,
                )],
            );
        }
    }
    sample
        .metadata
        .insert("CSP companion".into(), "Connected".into());
}

fn decode(physics: &[u8], graphics: &[u8], info: Option<&[u8]>) -> Sample {
    let pedal = |offset| {
        let value = float(physics, offset);
        (0.0..=1.0).contains(&value).then_some(value)
    };
    let speed = float(physics, 28);
    let mut sample = Sample {
        inputs: crate::telemetry::DriverInputs {
            throttle: pedal(4),
            brake: pedal(8),
            clutch: pedal(364),
            ..Default::default()
        },
        sequence: u64::from(int(physics, 0) as u32),
        rpm: rpm(int(physics, 20) as f32),
        max_rpm: info
            .and_then(|data| rpm(int(data, 412) as f32))
            .filter(|r| *r >= 500),
        gear: int(physics, 16).checked_sub(1).and_then(gear),
        speed_kmh: (0.0..=1500.0).contains(&speed).then_some(speed),
        ..Sample::default()
    };
    add_floats(
        &mut sample,
        physics,
        &[
            ("Fuel (L)", 12),
            ("Steering angle (raw)", 24),
            ("DRS", 200),
            ("Traction control", 204),
            ("Heading (rad)", 208),
            ("Pitch (rad)", 212),
            ("Roll (rad)", 216),
            ("Centre of gravity height (m)", 220),
            ("ABS", 252),
            ("KERS charge", 256),
            ("KERS input", 260),
            ("Front ride height (m)", 268),
            ("Rear ride height (m)", 272),
            ("Turbo boost (bar)", 276),
            ("Ballast (kg)", 280),
            ("Air density (kg/m³)", 284),
            ("Air temperature (°C)", 288),
            ("Road temperature (°C)", 292),
            ("Final force feedback output", 308),
            ("Performance meter", 312),
            ("KERS energy (kJ)", 336),
            ("Brake bias (0–1)", 564),
        ],
    );
    add_ints(
        &mut sample,
        physics,
        &[
            ("Tyres off track", 244),
            ("Pit limiter", 248),
            ("Automatic shifting", 264),
            ("Engine braking setting", 316),
            ("ERS recovery level", 320),
            ("ERS power level", 324),
            ("ERS heat charging", 328),
            ("ERS charging", 332),
            ("DRS available", 340),
            ("DRS enabled", 344),
            ("AI controlled", 416),
        ],
    );
    for (label, unit, offset) in [
        ("Velocity", "m/s", 32),
        ("Acceleration", "g", 44),
        ("Local angular velocity", "rad/s", 296),
        ("Local velocity", "m/s", 568),
    ] {
        add_vector(&mut sample, physics, label, unit, offset);
    }
    for (index, area) in ["Front", "Rear", "Left", "Right", "Centre"]
        .iter()
        .enumerate()
    {
        add_floats(
            &mut sample,
            physics,
            &[(&format!("{area} body damage"), 224 + index * 4)],
        );
    }
    for (index, corner) in CORNERS.iter().enumerate() {
        for (label, offset) in [
            ("wheel slip", 56),
            ("wheel load (N)", 72),
            ("tyre pressure (psi)", 88),
            ("wheel angular speed (rad/s)", 104),
            ("tyre remaining (%)", 120),
            ("tyre dirt level", 136),
            ("tyre core temperature (°C)", 152),
            ("camber (rad)", 168),
            ("suspension travel (m)", 184),
            ("brake temperature (°C)", 348),
            ("tyre inner temperature (°C)", 368),
            ("tyre middle temperature (°C)", 384),
            ("tyre outer temperature (°C)", 400),
        ] {
            add_floats(
                &mut sample,
                physics,
                &[(&format!("{corner} {label}"), offset + index * 4)],
            );
        }
        for (id, label, unit, offset) in [
            ("point", "point", "m", 420),
            ("normal", "normal", "", 468),
            ("heading", "heading", "", 516),
        ] {
            for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
                let value = float(physics, offset + index * 12 + axis * 4);
                if value.is_finite() {
                    sample.native_channels.push(NativeChannel {
                        id: format!("ac.tyre.{index}.contact.{id}.{}", name.to_ascii_lowercase()),
                        label: format!("{corner} contact {label} {name}"),
                        unit: unit.into(),
                        value: f64::from(value),
                    });
                }
            }
        }
    }
    for (label, offset) in [
        ("Current lap time (s)", 140),
        ("Last lap time (s)", 144),
        ("Best lap time (s)", 148),
        ("Last sector time (s)", 168),
    ] {
        let time = int(graphics, offset);
        if time > 0 {
            sample.extra.insert(label.into(), time as f32 / 1000.0);
        }
    }
    add_floats(
        &mut sample,
        graphics,
        &[
            ("Distance travelled (m)", 156),
            ("Replay time multiplier", 244),
            ("Track progress (0–1)", 248),
            ("Penalty time (s)", 264),
            ("Surface grip", 280),
            ("Wind speed", 288),
            ("Wind direction", 292),
        ],
    );
    let session_time = float(graphics, 152);
    if session_time.is_finite() && session_time >= 0.0 {
        sample
            .extra
            .insert("Session time remaining (s)".into(), session_time / 1000.0);
    }
    add_ints(
        &mut sample,
        graphics,
        &[
            ("Graphics packet", 0),
            ("Game status", 4),
            ("Session type", 8),
            ("Laps completed", 132),
            ("Race position", 136),
            ("In pit", 160),
            ("Sector index", 164),
            ("Race laps", 172),
            ("Flag", 268),
            ("Ideal line", 272),
            ("In pit lane", 276),
            ("Mandatory stop completed", 284),
        ],
    );
    add_vector(&mut sample, graphics, "Position", "m", 252);
    if let Some(info) = info {
        add_floats(
            &mut sample,
            info,
            &[
                ("Maximum torque (N·m)", 404),
                ("Maximum power (W)", 408),
                ("Fuel capacity (L)", 416),
                ("Maximum turbo boost", 452),
                ("Static air temperature (°C)", 456),
                ("Static road temperature (°C)", 460),
                ("Fuel use multiplier", 468),
                ("Tyre wear multiplier", 472),
                ("Mechanical damage multiplier", 476),
                ("Stability assist", 484),
                ("KERS capacity (J)", 508),
                ("Track length (m)", 520),
                ("ERS capacity (J)", 592),
            ],
        );
        add_ints(
            &mut sample,
            info,
            &[
                ("Session count", 60),
                ("Car count", 64),
                ("Sector count", 400),
                ("Penalties enabled", 464),
                ("Tyre blankets allowed", 480),
                ("Automatic clutch assist", 488),
                ("Automatic throttle blip", 492),
                ("Car has DRS", 496),
                ("Car has ERS", 500),
                ("Car has KERS", 504),
                ("Engine braking settings", 512),
                ("ERS power settings", 516),
                ("Timed race", 596),
                ("Extra lap", 600),
                ("Reversed grid positions", 672),
                ("Pit window start", 676),
                ("Pit window end", 680),
            ],
        );
        for (index, corner) in CORNERS.iter().enumerate() {
            add_floats(
                &mut sample,
                info,
                &[
                    (
                        &format!("{corner} maximum suspension travel (m)"),
                        420 + index * 4,
                    ),
                    (&format!("{corner} tyre radius (m)"), 436 + index * 4),
                ],
            );
        }
        for (label, offset, length) in [
            ("Shared memory version", 0, 30),
            ("Game version", 30, 30),
            ("Car model", 68, 66),
            ("Track", 134, 66),
            ("Track configuration", 524, 66),
            ("Car skin", 604, 66),
        ] {
            add_text(&mut sample, info, label, offset, length);
        }
    }
    add_text(&mut sample, graphics, "Tyre compound", 176, 66);
    sample
}

fn add_text(sample: &mut Sample, data: &[u8], label: &str, offset: usize, length: usize) {
    let value = String::from_utf16_lossy(
        &data[offset..offset + length]
            .chunks_exact(2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
            .take_while(|&character| character != 0)
            .collect::<Vec<_>>(),
    );
    if !value.trim().is_empty() {
        sample.metadata.insert(label.into(), value);
    }
}

fn add_floats(sample: &mut Sample, data: &[u8], fields: &[(&str, usize)]) {
    for &(label, offset) in fields {
        let value = float(data, offset);
        if value.is_finite() {
            sample.extra.insert(label.into(), value);
        }
    }
}

fn add_ints(sample: &mut Sample, data: &[u8], fields: &[(&str, usize)]) {
    for &(label, offset) in fields {
        sample.extra.insert(label.into(), int(data, offset) as f32);
    }
}

fn add_vector(sample: &mut Sample, data: &[u8], label: &str, unit: &str, offset: usize) {
    for (index, axis) in ["X", "Y", "Z"].iter().enumerate() {
        add_floats(
            sample,
            data,
            &[(&format!("{label} {axis} ({unit})"), offset + index * 4)],
        );
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let mut physics = vec![1; PHYSICS_SIZE];
    for (at, value) in [(16, 4i32), (20, 5000)] {
        physics[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    physics[28..32].copy_from_slice(&90.0f32.to_le_bytes());
    let mut info = vec![1; STATIC_SIZE];
    info[412..416].copy_from_slice(&8000i32.to_le_bytes());
    let mut sample = decode(&physics, &vec![1; GRAPHICS_SIZE], Some(&info));
    let mut extension = vec![1; 172];
    extension[..4].copy_from_slice(&1i32.to_le_bytes());
    add_csp_values(&mut sample, &extension);
    vec![sample]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_assetto_reads_clutch_lap_clock_coordinates_and_car_metadata() {
        let mut physics = [0; PHYSICS_SIZE];
        let mut graphics = [0; GRAPHICS_SIZE];
        let mut info = [0; STATIC_SIZE];
        physics[364..368].copy_from_slice(&0.25f32.to_le_bytes());
        graphics[140..144].copy_from_slice(&60_500i32.to_le_bytes());
        graphics[252..256].copy_from_slice(&12.0f32.to_le_bytes());
        info[412..416].copy_from_slice(&8_750i32.to_le_bytes());
        info[68..74].copy_from_slice(&[83, 0, 49, 0, 51, 0]);
        let sample = decode(&physics, &graphics, Some(&info));
        assert_eq!(sample.max_rpm, Some(8_750));
        assert_eq!(sample.inputs.clutch, Some(0.25));
        assert_eq!(sample.extra["Current lap time (s)"], 60.5);
        assert_eq!(sample.extra["Position X (m)"], 12.0);
        assert_eq!(sample.metadata["Car model"], "S13");
    }
}
