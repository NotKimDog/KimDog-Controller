use super::assetto_shared::decode_physics;
use crate::telemetry::{float, int, mapping, NativeChannel, Sample};

const PHYSICS_SIZE: usize = 712;
const GRAPHICS_SIZE: usize = 268;
const AXES: [&str; 3] = ["X", "Y", "Z"];
const CORNERS: [(&str, &str); 4] = [
    ("fl", "Front left"),
    ("fr", "Front right"),
    ("rl", "Rear left"),
    ("rr", "Rear right"),
];

pub(in crate::telemetry) fn read() -> Option<Sample> {
    // Rally can leave graphics status at zero even while physics packets advance.
    let data = mapping::read(r"Local\acpmf_physics", PHYSICS_SIZE)
        .or_else(|| mapping::read(r"Local\acpmf_physics", 592))?;
    let mut sample = decode_live_physics(&data)?;
    if let Some(graphics) = mapping::read(r"Local\acpmf_graphics", GRAPHICS_SIZE) {
        if int(&graphics, 0) != 0 {
            add_graphics(&mut sample, &graphics);
        }
    }
    Some(sample)
}

fn decode_live_physics(data: &[u8]) -> Option<Sample> {
    let mut sample = decode_physics(data)?;
    if sample.sequence == 0
        || sample.rpm.is_none()
        || sample.max_rpm.is_none()
        || sample.speed_kmh.is_none()
    {
        return None;
    }

    let clutch = float(data, 364);
    sample.inputs.clutch = (0.0..=1.0).contains(&clutch).then_some(clutch);

    for (label, offset) in [
        ("Fuel (kg)", 12),
        ("Steering angle (raw)", 24),
        ("Heading (rad)", 208),
        ("Pitch (rad)", 212),
        ("Roll (rad)", 216),
        ("Final force feedback output", 308),
        ("Brake bias (0–1)", 564),
    ] {
        add(&mut sample, data, offset, label.into());
    }
    for (label, offset, unit) in [
        ("Velocity", 32, "m/s"),
        ("Acceleration", 44, "g"),
        ("Local velocity", 568, "m/s"),
    ] {
        for (axis, name) in AXES.iter().enumerate() {
            add(
                &mut sample,
                data,
                offset + axis * 4,
                format!("{label} {name} ({unit})"),
            );
        }
    }
    for (corner, (id, name)) in CORNERS.iter().enumerate() {
        for (label, offset, unit) in [
            ("wheel slip", 56, ""),
            ("wheel load", 72, "N"),
            ("tyre pressure", 88, "psi"),
            ("wheel angular speed", 104, "rad/s"),
            ("tyre core temperature", 152, "K"),
            ("suspension travel", 184, "m"),
            ("brake temperature", 348, "K"),
            ("tyre aligning moment", 592, "N·m"),
            ("tyre longitudinal force", 608, "N"),
            ("tyre lateral force", 624, "N"),
            ("tyre slip ratio", 640, ""),
            ("tyre slip angle", 656, "rad"),
            ("tyre temperature", 696, "K"),
        ] {
            let label = if unit.is_empty() {
                format!("{name} {label}")
            } else {
                format!("{name} {label} ({unit})")
            };
            add(&mut sample, data, offset + corner * 4, label);
        }
        for (key, label, offset, unit) in [
            ("point", "contact point", 420, "m"),
            ("normal", "contact normal", 468, ""),
            ("heading", "contact heading", 516, ""),
        ] {
            for (axis, axis_name) in AXES.iter().enumerate() {
                let value = float(data, offset + (corner * 3 + axis) * 4);
                if value.is_finite() {
                    sample.native_channels.push(NativeChannel {
                        id: format!("tyre_{id}_contact_{key}_{}", axis_name.to_ascii_lowercase()),
                        label: format!("{name} tyre {label} {axis_name}"),
                        unit: unit.into(),
                        value: f64::from(value),
                    });
                }
            }
        }
    }
    Some(sample)
}

fn add(sample: &mut Sample, data: &[u8], offset: usize, label: String) {
    if let Some(bytes) = data.get(offset..offset + 4) {
        let value = f32::from_le_bytes(bytes.try_into().expect("four bytes"));
        if value.is_finite() {
            sample.extra.insert(label, value);
        }
    }
}

fn add_graphics(sample: &mut Sample, graphics: &[u8]) {
    add(sample, graphics, 156, "Stage distance (m)".into());
    for (axis, name) in AXES.iter().enumerate() {
        add(
            sample,
            graphics,
            256 + axis * 4,
            format!("Position {name} (m)"),
        );
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let mut physics = vec![1; PHYSICS_SIZE];
    for (at, value) in [(16, 3i32), (20, 3920), (588, 7250)] {
        physics[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    physics[28..32].copy_from_slice(&47.0f32.to_le_bytes());
    let Some(mut sample) = decode_live_physics(&physics) else {
        return Vec::new();
    };
    add_graphics(&mut sample, &vec![1; GRAPHICS_SIZE]);
    vec![sample]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_live_rally_physics_without_a_graphics_status() {
        let mut physics = [0; PHYSICS_SIZE];
        assert!(decode_live_physics(&physics).is_none());
        physics[0..4].copy_from_slice(&25235i32.to_le_bytes());
        physics[16..20].copy_from_slice(&3i32.to_le_bytes());
        physics[20..24].copy_from_slice(&3920i32.to_le_bytes());
        physics[28..32].copy_from_slice(&47.65f32.to_le_bytes());
        physics[588..592].copy_from_slice(&7250i32.to_le_bytes());
        physics[24..28].copy_from_slice(&1.5f32.to_le_bytes());
        physics[364..368].copy_from_slice(&0.42f32.to_le_bytes());
        physics[700..704].copy_from_slice(&280f32.to_le_bytes());
        physics[424..428].copy_from_slice(&12.5f32.to_le_bytes());
        let mut sample = decode_live_physics(&physics).unwrap();
        assert_eq!(sample.inputs.clutch, Some(0.42));
        assert_eq!(sample.extra["Steering angle (raw)"], 1.5);
        assert_eq!(sample.extra["Front right tyre temperature (K)"], 280.0);
        assert_eq!(
            sample
                .native_channels
                .iter()
                .find(|value| value.id == "tyre_fl_contact_point_y")
                .unwrap()
                .value,
            12.5
        );
        let mut graphics = [0; GRAPHICS_SIZE];
        graphics[156..160].copy_from_slice(&320.0f32.to_le_bytes());
        graphics[256..260].copy_from_slice(&25.0f32.to_le_bytes());
        add_graphics(&mut sample, &graphics);
        assert_eq!(sample.extra["Stage distance (m)"], 320.0);
        assert_eq!(sample.extra["Position X (m)"], 25.0);
        let short = decode_live_physics(&physics[..592]).unwrap();
        assert!(!short.extra.contains_key("Front right tyre temperature (K)"));
        assert_eq!(
            (sample.rpm, sample.max_rpm, sample.gear),
            (Some(3920), Some(7250), Some(2))
        );
    }
}
