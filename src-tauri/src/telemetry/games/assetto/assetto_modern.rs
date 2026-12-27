//! Pieces shared by the Assetto Corsa Competizione and Assetto Corsa EVO readers.
//!
//! Both games publish the same 800-byte physics page (85 fields, ACC 1.8 layout)
//! and both are still growing their pages, so the bounds-checked reader helpers,
//! the adaptive read size and the "unrecognised words" capture live here.

use super::assetto_shared::decode_physics;
use crate::telemetry::{mapping, NativeChannel, Sample};
use std::mem::{offset_of, size_of};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(in crate::telemetry) const PHYSICS_FULL: usize = 800;
pub(in crate::telemetry) const PHYSICS_LEGACY: usize = 592;
/// Caps the raw words published per page so a page full of unrelated data can
/// never balloon the telemetry payload.
pub(in crate::telemetry) const MAX_RAW_WORDS: usize = 256;

pub(in crate::telemetry) const CORNERS: [&str; 4] =
    ["Front left", "Front right", "Rear left", "Rear right"];
pub(in crate::telemetry) const AXES: [&str; 3] = ["X", "Y", "Z"];

/// Unit suffixes and ids that differ between the two games' physics pages.
pub(in crate::telemetry) struct PhysicsUnits {
    pub(in crate::telemetry) temperature: &'static str,
    pub(in crate::telemetry) fuel: &'static str,
    pub(in crate::telemetry) suspension: &'static str,
    pub(in crate::telemetry) slip_angle: &'static str,
    /// Offset 792 is `roadVibrations` in EVO and `gVibrations` in ACC.
    pub(in crate::telemetry) vibration: &'static str,
    /// Prefix for native channel ids, e.g. `ac_evo`.
    pub(in crate::telemetry) prefix: &'static str,
}

#[repr(C)]
#[allow(dead_code)]
pub(in crate::telemetry) struct Physics {
    pub(in crate::telemetry) packet_id: i32,
    pub(in crate::telemetry) gas: f32,
    pub(in crate::telemetry) brake: f32,
    pub(in crate::telemetry) fuel: f32,
    pub(in crate::telemetry) gear: i32,
    pub(in crate::telemetry) rpms: i32,
    pub(in crate::telemetry) steer_angle: f32,
    pub(in crate::telemetry) speed_kmh: f32,
    pub(in crate::telemetry) velocity: [f32; 3],
    pub(in crate::telemetry) acc_g: [f32; 3],
    pub(in crate::telemetry) wheel_slip: [f32; 4],
    pub(in crate::telemetry) wheel_load: [f32; 4],
    pub(in crate::telemetry) wheels_pressure: [f32; 4],
    pub(in crate::telemetry) wheel_angular_speed: [f32; 4],
    pub(in crate::telemetry) tyre_wear: [f32; 4],
    pub(in crate::telemetry) tyre_dirty_level: [f32; 4],
    pub(in crate::telemetry) tyre_core_temperature: [f32; 4],
    pub(in crate::telemetry) camber_rad: [f32; 4],
    pub(in crate::telemetry) suspension_travel: [f32; 4],
    pub(in crate::telemetry) drs: f32,
    pub(in crate::telemetry) tc: f32,
    pub(in crate::telemetry) heading: f32,
    pub(in crate::telemetry) pitch: f32,
    pub(in crate::telemetry) roll: f32,
    pub(in crate::telemetry) cg_height: f32,
    pub(in crate::telemetry) car_damage: [f32; 5],
    pub(in crate::telemetry) number_of_tyres_out: i32,
    pub(in crate::telemetry) pit_limiter_on: i32,
    pub(in crate::telemetry) abs: f32,
    pub(in crate::telemetry) kers_charge: f32,
    pub(in crate::telemetry) kers_input: f32,
    pub(in crate::telemetry) auto_shifter_on: i32,
    pub(in crate::telemetry) ride_height: [f32; 2],
    pub(in crate::telemetry) turbo_boost: f32,
    pub(in crate::telemetry) ballast: f32,
    pub(in crate::telemetry) air_density: f32,
    pub(in crate::telemetry) air_temp: f32,
    pub(in crate::telemetry) road_temp: f32,
    pub(in crate::telemetry) local_angular_vel: [f32; 3],
    pub(in crate::telemetry) final_ff: f32,
    pub(in crate::telemetry) performance_meter: f32,
    pub(in crate::telemetry) engine_brake: i32,
    pub(in crate::telemetry) ers_recovery_level: i32,
    pub(in crate::telemetry) ers_power_level: i32,
    pub(in crate::telemetry) ers_heat_charging: i32,
    pub(in crate::telemetry) ers_is_charging: i32,
    pub(in crate::telemetry) kers_current_kj: f32,
    pub(in crate::telemetry) drs_available: i32,
    pub(in crate::telemetry) drs_enabled: i32,
    pub(in crate::telemetry) brake_temp: [f32; 4],
    pub(in crate::telemetry) clutch: f32,
    pub(in crate::telemetry) tyre_temp_i: [f32; 4],
    pub(in crate::telemetry) tyre_temp_m: [f32; 4],
    pub(in crate::telemetry) tyre_temp_o: [f32; 4],
    pub(in crate::telemetry) is_ai_controlled: i32,
    pub(in crate::telemetry) tyre_contact_point: [[f32; 3]; 4],
    pub(in crate::telemetry) tyre_contact_normal: [[f32; 3]; 4],
    pub(in crate::telemetry) tyre_contact_heading: [[f32; 3]; 4],
    pub(in crate::telemetry) brake_bias: f32,
    pub(in crate::telemetry) local_velocity: [f32; 3],
    pub(in crate::telemetry) p2p_activations: i32,
    pub(in crate::telemetry) p2p_status: i32,
    pub(in crate::telemetry) current_max_rpm: i32,
    pub(in crate::telemetry) mz: [f32; 4],
    pub(in crate::telemetry) fx: [f32; 4],
    pub(in crate::telemetry) fy: [f32; 4],
    pub(in crate::telemetry) slip_ratio: [f32; 4],
    pub(in crate::telemetry) slip_angle: [f32; 4],
    pub(in crate::telemetry) tcin_action: i32,
    pub(in crate::telemetry) abs_in_action: i32,
    pub(in crate::telemetry) suspension_damage: [f32; 4],
    pub(in crate::telemetry) tyre_temp: [f32; 4],
    pub(in crate::telemetry) water_temp: f32,
    pub(in crate::telemetry) brake_torque: [f32; 4],
    pub(in crate::telemetry) front_brake_compound: i32,
    pub(in crate::telemetry) rear_brake_compound: i32,
    pub(in crate::telemetry) pad_life: [f32; 4],
    pub(in crate::telemetry) disc_life: [f32; 4],
    pub(in crate::telemetry) ignition_on: i32,
    pub(in crate::telemetry) starter_engine_on: i32,
    pub(in crate::telemetry) is_engine_running: i32,
    pub(in crate::telemetry) kerb_vibration: f32,
    pub(in crate::telemetry) slip_vibrations: f32,
    pub(in crate::telemetry) road_vibrations: f32,
    pub(in crate::telemetry) abs_vibrations: f32,
}

macro_rules! ph {
    ($($path:tt)+) => {
        offset_of!($crate::telemetry::games::assetto_modern::Physics, $($path)+)
    };
}
#[cfg(test)]
pub(in crate::telemetry) use ph;

const _: () = {
    assert!(size_of::<Physics>() == PHYSICS_FULL);
    assert!(offset_of!(Physics, current_max_rpm) == 588);
    assert!(offset_of!(Physics, clutch) == 364);
    assert!(offset_of!(Physics, abs_vibrations) == 796);
};

#[derive(Clone, Copy)]
pub(in crate::telemetry) enum Kind {
    F32,
    I32,
    U32,
    I16,
    U16,
    I8,
    U8,
    Flag,
    /// Millisecond `i32` shown as seconds, only when positive (lap clocks).
    Seconds,
}
pub(in crate::telemetry) use Kind::*;

pub(in crate::telemetry) struct Reader<'a>(pub(in crate::telemetry) &'a [u8]);

impl Reader<'_> {
    pub(in crate::telemetry) fn raw<const N: usize>(&self, offset: usize) -> Option<[u8; N]> {
        self.0.get(offset..offset.checked_add(N)?)?.try_into().ok()
    }

    pub(in crate::telemetry) fn value(&self, kind: Kind, offset: usize) -> Option<f32> {
        match kind {
            F32 => Some(f32::from_le_bytes(self.raw(offset)?)).filter(|v| v.is_finite()),
            I32 => Some(i32::from_le_bytes(self.raw(offset)?) as f32),
            U32 => Some(u32::from_le_bytes(self.raw(offset)?) as f32),
            I16 => Some(f32::from(i16::from_le_bytes(self.raw(offset)?))),
            U16 => Some(f32::from(u16::from_le_bytes(self.raw(offset)?))),
            I8 => Some(f32::from(i8::from_le_bytes(self.raw(offset)?))),
            U8 => self.0.get(offset).map(|byte| f32::from(*byte)),
            Flag => self.0.get(offset).map(|byte| f32::from(*byte != 0)),
            Seconds => Some(i32::from_le_bytes(self.raw(offset)?))
                .filter(|ms| *ms > 0)
                .map(|ms| ms as f32 / 1000.0),
        }
    }

    pub(in crate::telemetry) fn i32(&self, offset: usize) -> Option<i32> {
        Some(i32::from_le_bytes(self.raw(offset)?))
    }

    /// NUL-terminated UTF-16 text stored in a fixed-size `wchar_t` array.
    pub(in crate::telemetry) fn wtext(&self, offset: usize, chars: usize) -> Option<String> {
        let bytes = self
            .0
            .get(offset..offset.checked_add(chars.checked_mul(2)?)?)?;
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect();
        let text = String::from_utf16_lossy(&units).trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// NUL-terminated UTF-8 text stored in a fixed-size `char` array.
    pub(in crate::telemetry) fn text(&self, offset: usize, length: usize) -> Option<String> {
        let bytes = self.0.get(offset..offset.checked_add(length)?)?;
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        let text = String::from_utf8_lossy(&bytes[..end]).trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

pub(in crate::telemetry) fn put(
    sample: &mut Sample,
    reader: &Reader,
    fields: &[(&str, Kind, usize)],
) {
    for &(label, kind, offset) in fields {
        if let Some(value) = reader.value(kind, offset) {
            sample.extra.insert(label.into(), value);
        }
    }
}

/// Same field list at a base offset, with a per-set label suffix.
pub(in crate::telemetry) fn put_at(
    sample: &mut Sample,
    reader: &Reader,
    base: usize,
    suffix: &str,
    fields: &[(&str, Kind, usize)],
) {
    for &(label, kind, offset) in fields {
        if let Some(value) = reader.value(kind, base + offset) {
            sample.extra.insert(format!("{label}{suffix}"), value);
        }
    }
}

pub(in crate::telemetry) fn put_text(
    sample: &mut Sample,
    reader: &Reader,
    fields: &[(&str, usize, usize)],
) {
    for &(label, offset, length) in fields {
        if let Some(text) = reader.text(offset, length) {
            sample.metadata.insert(label.into(), text);
        }
    }
}

pub(in crate::telemetry) fn put_vector(
    sample: &mut Sample,
    reader: &Reader,
    label: &str,
    unit: &str,
    offset: usize,
) {
    for (axis, name) in AXES.iter().enumerate() {
        if let Some(value) = reader.value(F32, offset + axis * 4) {
            sample
                .extra
                .insert(format!("{label} {name} ({unit})"), value);
        }
    }
}

pub(in crate::telemetry) fn put_native(
    sample: &mut Sample,
    id: String,
    label: String,
    unit: &str,
    value: f32,
) {
    sample.native_channels.push(NativeChannel {
        id,
        label,
        unit: unit.into(),
        value: f64::from(value),
    });
}

pub(in crate::telemetry) fn decode_physics_page(data: &[u8], u: &PhysicsUnits) -> Option<Sample> {
    let mut sample = decode_physics(data)?;
    let r = Reader(data);
    sample.inputs.clutch = r
        .value(F32, ph!(clutch))
        .filter(|v| (0.0..=1.0).contains(v));

    put(
        &mut sample,
        &r,
        &[
            (&format!("Fuel {}", u.fuel), F32, ph!(fuel)),
            ("Steering angle (raw)", F32, ph!(steer_angle)),
            ("DRS", F32, ph!(drs)),
            ("Traction control", F32, ph!(tc)),
            ("Heading (rad)", F32, ph!(heading)),
            ("Pitch (rad)", F32, ph!(pitch)),
            ("Roll (rad)", F32, ph!(roll)),
            ("Centre of gravity height (m)", F32, ph!(cg_height)),
            ("ABS", F32, ph!(abs)),
            ("KERS charge", F32, ph!(kers_charge)),
            ("KERS input", F32, ph!(kers_input)),
            ("Turbo boost (bar)", F32, ph!(turbo_boost)),
            ("Ballast (kg)", F32, ph!(ballast)),
            ("Air density (kg/m³)", F32, ph!(air_density)),
            (
                &format!("Air temperature {}", u.temperature),
                F32,
                ph!(air_temp),
            ),
            (
                &format!("Road temperature {}", u.temperature),
                F32,
                ph!(road_temp),
            ),
            ("Final force feedback output", F32, ph!(final_ff)),
            ("Performance meter", F32, ph!(performance_meter)),
            ("KERS energy (kJ)", F32, ph!(kers_current_kj)),
            ("Brake bias (0–1)", F32, ph!(brake_bias)),
            (
                &format!("Water temperature {}", u.temperature),
                F32,
                ph!(water_temp),
            ),
            ("Kerb vibration", F32, ph!(kerb_vibration)),
            ("Slip vibration", F32, ph!(slip_vibrations)),
            (u.vibration, F32, ph!(road_vibrations)),
            ("ABS vibration", F32, ph!(abs_vibrations)),
            ("Tyres off track", I32, ph!(number_of_tyres_out)),
            ("Pit limiter", I32, ph!(pit_limiter_on)),
            ("Automatic shifting", I32, ph!(auto_shifter_on)),
            ("Engine braking setting", I32, ph!(engine_brake)),
            ("ERS recovery level", I32, ph!(ers_recovery_level)),
            ("ERS power level", I32, ph!(ers_power_level)),
            ("ERS heat charging", I32, ph!(ers_heat_charging)),
            ("ERS charging", I32, ph!(ers_is_charging)),
            ("DRS available", I32, ph!(drs_available)),
            ("DRS enabled", I32, ph!(drs_enabled)),
            ("AI controlled", I32, ph!(is_ai_controlled)),
            ("Push-to-pass activations", I32, ph!(p2p_activations)),
            ("Push-to-pass status", I32, ph!(p2p_status)),
            ("Traction control in action", I32, ph!(tcin_action)),
            ("ABS in action", I32, ph!(abs_in_action)),
            ("Front brake compound", I32, ph!(front_brake_compound)),
            ("Rear brake compound", I32, ph!(rear_brake_compound)),
            ("Ignition (physics)", I32, ph!(ignition_on)),
            ("Starter engaged", I32, ph!(starter_engine_on)),
            ("Engine running (physics)", I32, ph!(is_engine_running)),
        ],
    );
    for (label, unit, offset) in [
        ("Velocity", "m/s", ph!(velocity)),
        ("Acceleration", "g", ph!(acc_g)),
        ("Local angular velocity", "rad/s", ph!(local_angular_vel)),
        ("Local velocity", "m/s", ph!(local_velocity)),
    ] {
        put_vector(&mut sample, &r, label, unit, offset);
    }
    for (index, label) in ["Front", "Rear", "Left", "Right", "Centre"]
        .iter()
        .enumerate()
    {
        put(
            &mut sample,
            &r,
            &[(
                &format!("{label} body damage"),
                F32,
                ph!(car_damage) + index * 4,
            )],
        );
    }
    for (axis, label) in ["Front", "Rear"].iter().enumerate() {
        put(
            &mut sample,
            &r,
            &[(
                &format!("{label} ride height (m or mm)"),
                F32,
                ph!(ride_height) + axis * 4,
            )],
        );
    }

    // `tyre_wear` is intentionally absent: the game leaves it at zero.
    for (wheel, corner) in CORNERS.iter().enumerate() {
        let step = wheel * 4;
        for (label, offset) in [
            ("wheel slip", ph!(wheel_slip)),
            ("wheel load (N)", ph!(wheel_load)),
            ("tyre pressure (psi)", ph!(wheels_pressure)),
            ("wheel angular speed (rad/s)", ph!(wheel_angular_speed)),
            ("tyre dirt level", ph!(tyre_dirty_level)),
            (
                &format!("tyre core temperature {}", u.temperature),
                ph!(tyre_core_temperature),
            ),
            ("camber (rad)", ph!(camber_rad)),
            (
                &format!("suspension travel {}", u.suspension),
                ph!(suspension_travel),
            ),
            (
                &format!("brake temperature {}", u.temperature),
                ph!(brake_temp),
            ),
            (
                &format!("tyre inner temperature {}", u.temperature),
                ph!(tyre_temp_i),
            ),
            (
                &format!("tyre middle temperature {}", u.temperature),
                ph!(tyre_temp_m),
            ),
            (
                &format!("tyre outer temperature {}", u.temperature),
                ph!(tyre_temp_o),
            ),
            ("tyre aligning moment (N·m)", ph!(mz)),
            ("tyre longitudinal force (N)", ph!(fx)),
            ("tyre lateral force (N)", ph!(fy)),
            ("tyre slip ratio", ph!(slip_ratio)),
            (
                &format!("tyre slip angle {}", u.slip_angle),
                ph!(slip_angle),
            ),
            ("suspension damage", ph!(suspension_damage)),
            (
                &format!("tyre temperature {}", u.temperature),
                ph!(tyre_temp),
            ),
            ("brake torque (N·m)", ph!(brake_torque)),
            ("brake pad life", ph!(pad_life)),
            ("brake disc life", ph!(disc_life)),
        ] {
            put(
                &mut sample,
                &r,
                &[(&format!("{corner} {label}"), F32, offset + step)],
            );
        }
        for (key, label, unit, base) in [
            ("point", "contact point", "m", ph!(tyre_contact_point)),
            ("normal", "contact normal", "", ph!(tyre_contact_normal)),
            ("heading", "contact heading", "", ph!(tyre_contact_heading)),
        ] {
            for (axis, name) in AXES.iter().enumerate() {
                if let Some(value) = r.value(F32, base + (wheel * 3 + axis) * 4) {
                    put_native(
                        &mut sample,
                        format!(
                            "{}.tyre.{wheel}.contact.{key}.{}",
                            u.prefix,
                            name.to_ascii_lowercase()
                        ),
                        format!("{corner} {label} {name}"),
                        unit,
                        value,
                    );
                }
            }
        }
    }
    Some(sample)
}

/// `mapping::read` rejects a frame if the game rewrote it mid-copy. The
/// graphics page changes every frame, so retry a few times before giving up.
pub(in crate::telemetry) fn read_stable(name: &str, length: usize) -> Option<Vec<u8>> {
    (0..3).find_map(|_| mapping::read(name, length))
}

/// Reads a page at the remembered size, probing downward from the largest
/// size when there is none or it stops working (new game session, older build).
pub(in crate::telemetry) fn read_adaptive(
    read: impl Fn(usize) -> Option<Vec<u8>>,
    sizes: &[usize],
    remembered: &AtomicUsize,
) -> Option<Vec<u8>> {
    let cached = remembered.load(Ordering::Relaxed);
    if cached != 0 {
        if let Some(data) = read(cached) {
            return Some(data);
        }
        remembered.store(0, Ordering::Relaxed);
    }
    sizes.iter().find_map(|&size| {
        let data = read(size)?;
        remembered.store(size, Ordering::Relaxed);
        Some(data)
    })
}

/// Publishes every non-zero 4-byte word past `known_end`. A word is shown as a
/// float when that reading is plausible and as an unsigned integer otherwise.
pub(in crate::telemetry) fn add_unrecognised(
    sample: &mut Sample,
    data: &[u8],
    known_end: usize,
    page: &str,
    prefix: &str,
) {
    let mut found = 0usize;
    let mut first = None;
    for (index, chunk) in data
        .get(known_end..)
        .unwrap_or_default()
        .chunks_exact(4)
        .enumerate()
    {
        let bits = u32::from_le_bytes(chunk.try_into().expect("four bytes"));
        if bits == 0 {
            continue;
        }
        let offset = known_end + index * 4;
        first.get_or_insert(offset);
        found += 1;
        if found > MAX_RAW_WORDS {
            continue;
        }
        let float = f32::from_bits(bits);
        let value = if float.is_finite() && (1e-4..1e9).contains(&float.abs()) {
            f64::from(float)
        } else {
            f64::from(bits)
        };
        sample.native_channels.push(NativeChannel {
            id: format!("{prefix}.{page}.unrecognised.{offset}"),
            label: format!("Unrecognised {page} word at byte {offset}"),
            unit: "raw".into(),
            value,
        });
    }
    if let Some(first) = first {
        sample
            .extra
            .insert(format!("Unrecognised {page} words"), found as f32);
        sample.metadata.insert(
            format!("Unrecognised {page} data"),
            format!(
                "The game sends {page} data beyond the layout this app knows ({found} non-zero words from byte {first})."
            ),
        );
    }
}
