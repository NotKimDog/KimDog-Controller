//! Assetto Corsa Competizione shared memory (ACC 1.8+ layout).
//!
//! ACC publishes three `Local\` mappings: `acpmf_physics` (800 bytes, the same
//! 85-field page EVO uses), `acpmf_graphics` (1588 bytes, HUD/timing/strategy
//! state) and `acpmf_static` (820 bytes, written per session).
//!
//! As with EVO, the structs below are `#[repr(C)]` mirrors used only so the
//! compiler computes offsets (`offset_of!`); the game's memory is read through
//! the bounds-checked [`Reader`]. Kunos declares `#pragma pack(4)`; every field
//! here is at most 4 bytes wide, so natural alignment gives identical offsets.
//!
//! The first part of graphics (to `rainTyres`) and static match the original
//! documented header. The later graphics fields were added in ACC 1.8/1.9, so
//! they are only trusted when a runtime check on the boolean flags among them
//! passes (see [`late_section_is_aligned`]).

use super::assetto_modern::{
    self as modern, add_unrecognised as add_unrecognised_words, put, put_native, read_adaptive,
    read_stable, Kind::*, PhysicsUnits, Reader, AXES, PHYSICS_FULL, PHYSICS_LEGACY,
};
use crate::telemetry::{mapping, Sample};
use std::mem::{offset_of, size_of};
use std::sync::atomic::AtomicUsize;

const STATUS_LIVE: i32 = 2;

const UNITS: PhysicsUnits = PhysicsUnits {
    temperature: "(°C)",
    fuel: "(L)",
    suspension: "(raw)",
    slip_angle: "(raw)",
    vibration: "G vibration",
    prefix: "acc",
};

type Wide<const N: usize> = [u16; N];

#[repr(C)]
#[allow(dead_code)]
struct Graphics {
    packet_id: i32,
    status: i32,
    session: i32,
    current_time: Wide<15>,
    last_time: Wide<15>,
    best_time: Wide<15>,
    split: Wide<15>,
    completed_laps: i32,
    position: i32,
    i_current_time: i32,
    i_last_time: i32,
    i_best_time: i32,
    session_time_left: f32,
    distance_traveled: f32,
    is_in_pit: i32,
    current_sector_index: i32,
    last_sector_time: i32,
    number_of_laps: i32,
    tyre_compound: Wide<33>,
    replay_time_multiplier: f32,
    normalized_car_position: f32,
    active_cars: i32,
    car_coordinates: [[f32; 3]; 60],
    car_id: [i32; 60],
    player_car_id: i32,
    penalty_time: f32,
    flag: i32,
    penalty: i32,
    ideal_line_on: i32,
    is_in_pit_lane: i32,
    surface_grip: f32,
    mandatory_pit_done: i32,
    wind_speed: f32,
    wind_direction: f32,
    is_setup_menu_visible: i32,
    main_display_index: i32,
    secondary_display_index: i32,
    tc: i32,
    tc_cut: i32,
    engine_map: i32,
    abs: i32,
    fuel_x_lap: i32,
    rain_lights: i32,
    flashing_lights: i32,
    lights_stage: i32,
    exhaust_temperature: f32,
    wiper_lv: i32,
    driver_stint_total_time_left: i32,
    driver_stint_time_left: i32,
    rain_tyres: i32,
    // --- added in later ACC versions ---
    session_index: i32,
    used_fuel: f32,
    delta_lap_time: Wide<15>,
    i_delta_lap_time: i32,
    estimated_lap_time: Wide<15>,
    i_estimated_lap_time: i32,
    is_delta_positive: i32,
    i_split: i32,
    is_valid_lap: i32,
    fuel_estimated_laps: f32,
    track_status: Wide<33>,
    missing_mandatory_pits: i32,
    clock: f32,
    direction_lights_left: i32,
    direction_lights_right: i32,
    global_yellow: i32,
    global_yellow1: i32,
    global_yellow2: i32,
    global_yellow3: i32,
    global_white: i32,
    global_green: i32,
    global_chequered: i32,
    global_red: i32,
    mfd_tyre_set: i32,
    mfd_fuel_to_add: f32,
    mfd_tyre_pressure_lf: f32,
    mfd_tyre_pressure_rf: f32,
    mfd_tyre_pressure_lr: f32,
    mfd_tyre_pressure_rr: f32,
    track_grip_status: i32,
    rain_intensity: i32,
    rain_intensity_in_10min: i32,
    rain_intensity_in_30min: i32,
    current_tyre_set: i32,
    strategy_tyre_set: i32,
    gap_ahead: i32,
    gap_behind: i32,
}

#[repr(C)]
#[allow(dead_code)]
struct Static {
    sm_version: Wide<15>,
    ac_version: Wide<15>,
    number_of_sessions: i32,
    num_cars: i32,
    car_model: Wide<33>,
    track: Wide<33>,
    player_name: Wide<33>,
    player_surname: Wide<33>,
    player_nick: Wide<33>,
    sector_count: i32,
    max_torque: f32,
    max_power: f32,
    max_rpm: i32,
    max_fuel: f32,
    suspension_max_travel: [f32; 4],
    tyre_radius: [f32; 4],
    max_turbo_boost: f32,
    deprecated_1: f32,
    deprecated_2: f32,
    penalties_enabled: i32,
    aid_fuel_rate: f32,
    aid_tire_rate: f32,
    aid_mechanical_damage: f32,
    aid_allow_tyre_blankets: i32,
    aid_stability: f32,
    aid_auto_clutch: i32,
    aid_auto_blip: i32,
    has_drs: i32,
    has_ers: i32,
    has_kers: i32,
    kers_max_j: f32,
    engine_brake_settings_count: i32,
    ers_power_controller_count: i32,
    track_spline_length: f32,
    track_configuration: Wide<33>,
    ers_max_j: f32,
    is_timed_race: i32,
    has_extra_lap: i32,
    car_skin: Wide<33>,
    reversed_grid_positions: i32,
    pit_window_start: i32,
    pit_window_end: i32,
    is_online: i32,
    dry_tyres_name: Wide<33>,
    wet_tyres_name: Wide<33>,
}

const GRAPHICS_FULL: usize = size_of::<Graphics>();
/// End of the section that matches the original documented header.
const GRAPHICS_BASE: usize = offset_of!(Graphics, session_index);
const STATIC_FULL: usize = size_of::<Static>();
/// The static page before `isOnline` and the tyre names were added.
const STATIC_BASE: usize = offset_of!(Static, is_online);

// Offsets cross-checked with a C compiler under `#pragma pack(4)`.
const _: () = {
    assert!(GRAPHICS_FULL == 1588);
    assert!(STATIC_FULL == 820);
    assert!(offset_of!(Graphics, i_current_time) == 140);
    assert!(offset_of!(Graphics, tyre_compound) == 176);
    assert!(offset_of!(Graphics, car_coordinates) == 256);
    assert!(offset_of!(Graphics, car_id) == 976);
    assert!(offset_of!(Graphics, player_car_id) == 1216);
    assert!(offset_of!(Graphics, rain_tyres) == 1316);
    assert!(offset_of!(Graphics, session_index) == 1320);
    assert!(offset_of!(Graphics, track_status) == 1416);
    assert!(offset_of!(Graphics, clock) == 1488);
    assert!(offset_of!(Graphics, gap_behind) == 1584);
    assert!(offset_of!(Static, max_rpm) == 412);
    assert!(offset_of!(Static, track_configuration) == 524);
    assert!(offset_of!(Static, ers_max_j) == 592);
    assert!(offset_of!(Static, is_online) == 684);
};

macro_rules! gr {
    ($($path:tt)+) => {
        offset_of!(Graphics, $($path)+)
    };
}
macro_rules! st {
    ($($path:tt)+) => {
        offset_of!(Static, $($path)+)
    };
}

const SESSION_TYPES: [&str; 10] = [
    "Unknown",
    "Practice",
    "Qualifying",
    "Race",
    "Hotlap",
    "Time attack",
    "Drift",
    "Drag",
    "Hot stint",
    "Hotlap superpole",
];
const FLAGS: [&str; 7] = [
    "None",
    "Blue",
    "Yellow",
    "Black",
    "White",
    "Chequered",
    "Penalty",
];
const PENALTIES: [&str; 22] = [
    "None",
    "Drive-through (cutting)",
    "Stop-and-go 10s (cutting)",
    "Stop-and-go 20s (cutting)",
    "Stop-and-go 30s (cutting)",
    "Disqualified (cutting)",
    "Best lap removed (cutting)",
    "Drive-through (pit speeding)",
    "Stop-and-go 10s (pit speeding)",
    "Stop-and-go 20s (pit speeding)",
    "Stop-and-go 30s (pit speeding)",
    "Disqualified (pit speeding)",
    "Best lap removed (pit speeding)",
    "Disqualified (ignored mandatory pit)",
    "Post-race time",
    "Disqualified (trolling)",
    "Disqualified (pit entry)",
    "Disqualified (pit exit)",
    "Disqualified (wrong way)",
    "Drive-through (ignored driver stint)",
    "Disqualified (ignored driver stint)",
    "Disqualified (exceeded driver stint limit)",
];
const STATUSES: [&str; 4] = ["Off", "Replay", "Live", "Paused"];

fn name(list: &'static [&'static str], value: Option<f32>, first: i32) -> Option<&'static str> {
    let index = usize::try_from(value? as i32 - first).ok()?;
    list.get(index).copied()
}

/// The ACC 1.8+ graphics fields sit after `rainTyres`. If the game's layout
/// ever shifts, the boolean-like flags among them stop being exactly 0 or 1;
/// check them before publishing anything from that section.
fn late_section_is_aligned(reader: &Reader) -> bool {
    [
        gr!(is_delta_positive),
        gr!(is_valid_lap),
        gr!(direction_lights_left),
        gr!(direction_lights_right),
        gr!(global_yellow),
        gr!(global_yellow1),
        gr!(global_yellow2),
        gr!(global_yellow3),
        gr!(global_white),
        gr!(global_green),
        gr!(global_chequered),
        gr!(global_red),
    ]
    .into_iter()
    .all(|offset| matches!(reader.value(I32, offset), Some(v) if v == 0.0 || v == 1.0))
}

fn add_graphics(sample: &mut Sample, data: &[u8]) {
    let r = Reader(data);
    put(
        sample,
        &r,
        &[
            ("Graphics packet", I32, gr!(packet_id)),
            ("Game status", I32, gr!(status)),
            ("Session type", I32, gr!(session)),
            ("Laps completed", I32, gr!(completed_laps)),
            ("Race position", I32, gr!(position)),
            ("Current lap time (s)", Seconds, gr!(i_current_time)),
            ("Last lap time (s)", Seconds, gr!(i_last_time)),
            ("Best lap time (s)", Seconds, gr!(i_best_time)),
            ("Distance travelled (m)", F32, gr!(distance_traveled)),
            ("In pit", I32, gr!(is_in_pit)),
            ("Sector index", I32, gr!(current_sector_index)),
            ("Last sector time (s)", Seconds, gr!(last_sector_time)),
            ("Race laps", I32, gr!(number_of_laps)),
            ("Replay time multiplier", F32, gr!(replay_time_multiplier)),
            ("Track progress (0–1)", F32, gr!(normalized_car_position)),
            ("Active cars", I32, gr!(active_cars)),
            ("Player car ID", I32, gr!(player_car_id)),
            ("Penalty time (s)", F32, gr!(penalty_time)),
            ("Flag", I32, gr!(flag)),
            ("Penalty", I32, gr!(penalty)),
            ("Ideal line", I32, gr!(ideal_line_on)),
            ("In pit lane", I32, gr!(is_in_pit_lane)),
            ("Surface grip", F32, gr!(surface_grip)),
            ("Mandatory pit completed", I32, gr!(mandatory_pit_done)),
            ("Wind speed (m/s)", F32, gr!(wind_speed)),
            ("Wind direction (°)", F32, gr!(wind_direction)),
            ("Setup menu visible", I32, gr!(is_setup_menu_visible)),
            ("Main display index", I32, gr!(main_display_index)),
            ("Secondary display index", I32, gr!(secondary_display_index)),
            ("TC level", I32, gr!(tc)),
            ("TC cut level", I32, gr!(tc_cut)),
            ("Engine map", I32, gr!(engine_map)),
            ("ABS level", I32, gr!(abs)),
            ("Fuel per lap (display)", I32, gr!(fuel_x_lap)),
            ("Rain lights", I32, gr!(rain_lights)),
            ("Flashing lights", I32, gr!(flashing_lights)),
            ("Lights stage", I32, gr!(lights_stage)),
            ("Exhaust temperature (°C)", F32, gr!(exhaust_temperature)),
            ("Wiper level", I32, gr!(wiper_lv)),
            (
                "Driver stint total time left (s)",
                I32,
                gr!(driver_stint_total_time_left),
            ),
            (
                "Driver stint time left (s)",
                I32,
                gr!(driver_stint_time_left),
            ),
            ("Rain tyres", I32, gr!(rain_tyres)),
        ],
    );
    if let Some(left) = r.value(F32, gr!(session_time_left)).filter(|v| *v >= 0.0) {
        sample
            .extra
            .insert("Session time remaining (s)".into(), left / 1000.0);
    }

    if late_section_is_aligned(&r) {
        put(
            sample,
            &r,
            &[
                ("Session index", I32, gr!(session_index)),
                ("Fuel used (L)", F32, gr!(used_fuel)),
                ("Delta to best (ms)", I32, gr!(i_delta_lap_time)),
                ("Estimated lap time (s)", Seconds, gr!(i_estimated_lap_time)),
                ("Delta positive", I32, gr!(is_delta_positive)),
                ("Split time (ms)", I32, gr!(i_split)),
                ("Valid lap", I32, gr!(is_valid_lap)),
                ("Estimated fuel laps", F32, gr!(fuel_estimated_laps)),
                ("Missing mandatory pits", I32, gr!(missing_mandatory_pits)),
                ("Clock (s)", F32, gr!(clock)),
                ("Left indicator", I32, gr!(direction_lights_left)),
                ("Right indicator", I32, gr!(direction_lights_right)),
                ("Global yellow", I32, gr!(global_yellow)),
                ("Global yellow sector 1", I32, gr!(global_yellow1)),
                ("Global yellow sector 2", I32, gr!(global_yellow2)),
                ("Global yellow sector 3", I32, gr!(global_yellow3)),
                ("Global white", I32, gr!(global_white)),
                ("Global green", I32, gr!(global_green)),
                ("Global chequered", I32, gr!(global_chequered)),
                ("Global red", I32, gr!(global_red)),
                ("MFD tyre set", I32, gr!(mfd_tyre_set)),
                ("MFD fuel to add (L)", F32, gr!(mfd_fuel_to_add)),
                (
                    "MFD front left tyre pressure (psi)",
                    F32,
                    gr!(mfd_tyre_pressure_lf),
                ),
                (
                    "MFD front right tyre pressure (psi)",
                    F32,
                    gr!(mfd_tyre_pressure_rf),
                ),
                (
                    "MFD rear left tyre pressure (psi)",
                    F32,
                    gr!(mfd_tyre_pressure_lr),
                ),
                (
                    "MFD rear right tyre pressure (psi)",
                    F32,
                    gr!(mfd_tyre_pressure_rr),
                ),
                ("Track grip status", I32, gr!(track_grip_status)),
                ("Rain intensity", I32, gr!(rain_intensity)),
                (
                    "Rain intensity in 10 min",
                    I32,
                    gr!(rain_intensity_in_10min),
                ),
                (
                    "Rain intensity in 30 min",
                    I32,
                    gr!(rain_intensity_in_30min),
                ),
                ("Current tyre set", I32, gr!(current_tyre_set)),
                ("Strategy tyre set", I32, gr!(strategy_tyre_set)),
                ("Gap ahead (ms)", I32, gr!(gap_ahead)),
                ("Gap behind (ms)", I32, gr!(gap_behind)),
            ],
        );
        put_wide(
            sample,
            &r,
            &[
                ("Delta to best (text)", gr!(delta_lap_time), 15),
                ("Estimated lap (text)", gr!(estimated_lap_time), 15),
                ("Track status", gr!(track_status), 33),
            ],
        );
    } else if data.len() >= GRAPHICS_FULL {
        sample.metadata.insert(
            "Graphics layout check".into(),
            "Newer ACC graphics fields were skipped: their layout did not match this reader."
                .into(),
        );
    }

    put_wide(
        sample,
        &r,
        &[
            ("Current lap (text)", gr!(current_time), 15),
            ("Last lap (text)", gr!(last_time), 15),
            ("Best lap (text)", gr!(best_time), 15),
            ("Split (text)", gr!(split), 15),
            ("Tyre compound", gr!(tyre_compound), 33),
        ],
    );
    let meta = [
        ("Game status", name(&STATUSES, r.value(I32, gr!(status)), 0)),
        (
            "Session type name",
            name(&SESSION_TYPES, r.value(I32, gr!(session)), -1),
        ),
        ("Flag name", name(&FLAGS, r.value(I32, gr!(flag)), 0)),
        (
            "Penalty name",
            name(&PENALTIES, r.value(I32, gr!(penalty)), 0),
        ),
    ];
    for (label, value) in meta {
        if let Some(value) = value {
            sample.metadata.insert(label.into(), value.into());
        }
    }

    // Every active car: world position and the game's car id.
    let active = r
        .value(I32, gr!(active_cars))
        .map_or(0, |count| count.max(0.0) as usize)
        .min(60);
    for car in 0..active {
        for (axis, axis_name) in AXES.iter().enumerate() {
            if let Some(value) = r.value(F32, gr!(car_coordinates) + (car * 3 + axis) * 4) {
                put_native(
                    sample,
                    format!("acc.car.{car}.position.{}", axis_name.to_ascii_lowercase()),
                    format!("Car {} position {axis_name}", car + 1),
                    "m",
                    value,
                );
            }
        }
        if let Some(id) = r.value(I32, gr!(car_id) + car * 4) {
            put_native(
                sample,
                format!("acc.car.{car}.id"),
                format!("Car {} ID", car + 1),
                "",
                id,
            );
        }
    }
}

/// Like `put_text` but for UTF-16 `wchar_t` arrays.
fn put_wide(sample: &mut Sample, reader: &Reader, fields: &[(&str, usize, usize)]) {
    for &(label, offset, chars) in fields {
        if let Some(text) = reader.wtext(offset, chars) {
            sample.metadata.insert(label.into(), text);
        }
    }
}

fn add_static(sample: &mut Sample, data: &[u8]) {
    let r = Reader(data);
    put(
        sample,
        &r,
        &[
            ("Session count", I32, st!(number_of_sessions)),
            ("Car count", I32, st!(num_cars)),
            ("Sector count", I32, st!(sector_count)),
            ("Maximum torque (N·m)", F32, st!(max_torque)),
            ("Maximum power (W)", F32, st!(max_power)),
            ("Maximum RPM", I32, st!(max_rpm)),
            ("Fuel capacity (L)", F32, st!(max_fuel)),
            ("Maximum turbo boost", F32, st!(max_turbo_boost)),
            ("Penalties enabled", I32, st!(penalties_enabled)),
            ("Fuel use multiplier", F32, st!(aid_fuel_rate)),
            ("Tyre wear multiplier", F32, st!(aid_tire_rate)),
            (
                "Mechanical damage multiplier",
                F32,
                st!(aid_mechanical_damage),
            ),
            ("Tyre blankets allowed", I32, st!(aid_allow_tyre_blankets)),
            ("Stability assist", F32, st!(aid_stability)),
            ("Automatic clutch assist", I32, st!(aid_auto_clutch)),
            ("Automatic throttle blip", I32, st!(aid_auto_blip)),
            ("Car has DRS", I32, st!(has_drs)),
            ("Car has ERS", I32, st!(has_ers)),
            ("Car has KERS", I32, st!(has_kers)),
            ("KERS capacity (J)", F32, st!(kers_max_j)),
            (
                "Engine braking settings",
                I32,
                st!(engine_brake_settings_count),
            ),
            ("ERS power settings", I32, st!(ers_power_controller_count)),
            ("Track length (m)", F32, st!(track_spline_length)),
            ("ERS capacity (J)", F32, st!(ers_max_j)),
            ("Timed race", I32, st!(is_timed_race)),
            ("Extra lap", I32, st!(has_extra_lap)),
            ("Reversed grid positions", I32, st!(reversed_grid_positions)),
            ("Pit window start", I32, st!(pit_window_start)),
            ("Pit window end", I32, st!(pit_window_end)),
            ("Online session", I32, st!(is_online)),
        ],
    );
    for (wheel, corner) in modern::CORNERS.iter().enumerate() {
        put(
            sample,
            &r,
            &[
                (
                    &format!("{corner} maximum suspension travel"),
                    F32,
                    st!(suspension_max_travel) + wheel * 4,
                ),
                (
                    &format!("{corner} tyre radius (m)"),
                    F32,
                    st!(tyre_radius) + wheel * 4,
                ),
            ],
        );
    }
    put_wide(
        sample,
        &r,
        &[
            ("Shared memory version", st!(sm_version), 15),
            ("Game version", st!(ac_version), 15),
            ("Car model", st!(car_model), 33),
            ("Track", st!(track), 33),
            ("Player name", st!(player_name), 33),
            ("Player surname", st!(player_surname), 33),
            ("Player nickname", st!(player_nick), 33),
            ("Track configuration", st!(track_configuration), 33),
            ("Car skin", st!(car_skin), 33),
            ("Dry tyre compound name", st!(dry_tyres_name), 33),
            ("Wet tyre compound name", st!(wet_tyres_name), 33),
        ],
    );
}

const PHYSICS_KNOWN_END: usize = PHYSICS_FULL;
const PHYSICS_SIZES: [usize; 3] = [4096, PHYSICS_FULL, PHYSICS_LEGACY];
const GRAPHICS_SIZES: [usize; 3] = [4096, GRAPHICS_FULL, GRAPHICS_BASE];
const STATIC_SIZES: [usize; 3] = [2048, STATIC_FULL, STATIC_BASE];

static PHYSICS_LEN: AtomicUsize = AtomicUsize::new(0);
static GRAPHICS_LEN: AtomicUsize = AtomicUsize::new(0);
static STATIC_LEN: AtomicUsize = AtomicUsize::new(0);

pub(in crate::telemetry) fn read() -> Option<Sample> {
    let status = mapping::read(r"Local\acpmf_graphics", 8)?;
    if Reader(&status).i32(4)? != STATUS_LIVE {
        return None;
    }
    let physics = read_adaptive(
        |size| read_stable(r"Local\acpmf_physics", size),
        &PHYSICS_SIZES,
        &PHYSICS_LEN,
    )?;
    let mut sample = modern::decode_physics_page(&physics, &UNITS)?;
    add_unrecognised_words(
        &mut sample,
        &physics,
        PHYSICS_KNOWN_END,
        "physics",
        UNITS.prefix,
    );
    if let Some(graphics) = read_adaptive(
        |size| read_stable(r"Local\acpmf_graphics", size),
        &GRAPHICS_SIZES,
        &GRAPHICS_LEN,
    ) {
        add_graphics(&mut sample, &graphics);
        add_unrecognised_words(
            &mut sample,
            &graphics,
            GRAPHICS_FULL,
            "graphics",
            UNITS.prefix,
        );
    }
    if let Some(info) = read_adaptive(
        |size| read_stable(r"Local\acpmf_static", size),
        &STATIC_SIZES,
        &STATIC_LEN,
    ) {
        add_static(&mut sample, &info);
        add_unrecognised_words(&mut sample, &info, STATIC_FULL, "static", UNITS.prefix);
    }
    Some(sample)
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    use super::assetto_modern::ph;
    let mut physics = vec![1; PHYSICS_FULL];
    for (at, value) in [
        (ph!(gear), 4i32),
        (ph!(rpms), 6400),
        (ph!(current_max_rpm), 8200),
    ] {
        physics[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    physics[ph!(speed_kmh)..ph!(speed_kmh) + 4].copy_from_slice(&90.0f32.to_le_bytes());
    let Some(mut sample) = modern::decode_physics_page(&physics, &UNITS) else {
        return Vec::new();
    };
    let mut graphics = vec![1; GRAPHICS_FULL];
    let cars = gr!(active_cars);
    graphics[cars..cars + 4].copy_from_slice(&1i32.to_le_bytes());
    add_graphics(&mut sample, &graphics);
    add_static(&mut sample, &vec![1; STATIC_FULL]);
    vec![sample]
}

#[cfg(test)]
mod tests {
    use super::super::assetto_modern::ph;
    use super::*;

    fn put_i32(buffer: &mut [u8], offset: usize, value: i32) {
        buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put_f32(buffer: &mut [u8], offset: usize, value: f32) {
        buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put_wide_text(buffer: &mut [u8], offset: usize, value: &str) {
        for (index, unit) in value.encode_utf16().enumerate() {
            buffer[offset + index * 2..offset + index * 2 + 2].copy_from_slice(&unit.to_le_bytes());
        }
    }

    #[test]
    fn physics_uses_documented_acc_units_and_extended_fields() {
        let mut p = vec![0u8; PHYSICS_FULL];
        put_i32(&mut p, ph!(packet_id), 5);
        put_i32(&mut p, ph!(rpms), 7200);
        put_i32(&mut p, ph!(gear), 3);
        put_f32(&mut p, ph!(speed_kmh), 180.0);
        put_i32(&mut p, ph!(current_max_rpm), 9000);
        put_f32(&mut p, ph!(tyre_core_temperature) + 8, 91.5);
        put_f32(&mut p, ph!(pad_life), 77.0);
        put_f32(&mut p, ph!(abs_vibrations), 0.4);
        put_f32(&mut p, ph!(road_vibrations), 0.9);
        let sample = modern::decode_physics_page(&p, &UNITS).unwrap();
        assert_eq!(
            (sample.rpm, sample.max_rpm, sample.gear),
            (Some(7200), Some(9000), Some(2))
        );
        assert_eq!(sample.extra["Rear left tyre core temperature (°C)"], 91.5);
        assert_eq!(sample.extra["Front left brake pad life"], 77.0);
        assert_eq!(sample.extra["ABS vibration"], 0.4);
        assert_eq!(sample.extra["G vibration"], 0.9);
    }

    #[test]
    fn graphics_decodes_timing_strategy_and_every_active_car() {
        let mut g = vec![0u8; GRAPHICS_FULL];
        put_i32(&mut g, gr!(status), STATUS_LIVE);
        put_i32(&mut g, gr!(session), 2); // AC_RACE
        put_i32(&mut g, gr!(i_current_time), 92_345);
        put_i32(&mut g, gr!(i_last_time), 0);
        put_f32(&mut g, gr!(session_time_left), 600_000.0);
        put_wide_text(&mut g, gr!(tyre_compound), "dry_compound");
        put_wide_text(&mut g, gr!(track_status), "Green Flag");
        put_i32(&mut g, gr!(is_valid_lap), 1);
        put_i32(&mut g, gr!(direction_lights_left), 1);
        put_i32(&mut g, gr!(gap_ahead), -1234);
        put_f32(&mut g, gr!(mfd_tyre_pressure_rr), 27.4);
        put_i32(&mut g, gr!(active_cars), 2);
        put_f32(&mut g, gr!(car_coordinates) + 3 * 4, 55.0);
        put_i32(&mut g, gr!(car_id) + 4, 1002);
        put_i32(&mut g, gr!(flag), 2);
        put_i32(&mut g, gr!(penalty), 7);
        let mut sample = Sample::default();
        add_graphics(&mut sample, &g);
        assert_eq!(sample.extra["Current lap time (s)"], 92.345);
        assert!(!sample.extra.contains_key("Last lap time (s)"));
        assert_eq!(sample.extra["Session time remaining (s)"], 600.0);
        assert_eq!(sample.extra["Gap ahead (ms)"], -1234.0);
        assert_eq!(sample.extra["Left indicator"], 1.0);
        assert_eq!(sample.extra["MFD rear right tyre pressure (psi)"], 27.4);
        assert_eq!(sample.metadata["Tyre compound"], "dry_compound");
        assert_eq!(sample.metadata["Track status"], "Green Flag");
        assert_eq!(sample.metadata["Session type name"], "Race");
        assert_eq!(sample.metadata["Flag name"], "Yellow");
        assert_eq!(
            sample.metadata["Penalty name"],
            "Drive-through (pit speeding)"
        );
        assert_eq!(sample.metadata["Game status"], "Live");
        let id = sample
            .native_channels
            .iter()
            .find(|c| c.id == "acc.car.1.id")
            .unwrap();
        assert_eq!(id.value, 1002.0);
        assert_eq!(
            sample
                .native_channels
                .iter()
                .filter(|c| c.id.starts_with("acc.car."))
                .count(),
            8
        );
    }

    #[test]
    fn misaligned_late_section_is_withheld_but_base_fields_survive() {
        let mut g = vec![0u8; GRAPHICS_FULL];
        put_i32(&mut g, gr!(status), STATUS_LIVE);
        put_i32(&mut g, gr!(i_current_time), 1000);
        put_i32(&mut g, gr!(is_valid_lap), 0x3f80_0000); // a float where a flag belongs
        put_i32(&mut g, gr!(gap_ahead), 5);
        let mut sample = Sample::default();
        add_graphics(&mut sample, &g);
        assert_eq!(sample.extra["Current lap time (s)"], 1.0);
        assert!(!sample.extra.contains_key("Gap ahead (ms)"));
        assert!(sample.metadata["Graphics layout check"].contains("skipped"));
    }

    #[test]
    fn older_short_graphics_page_still_gives_the_base_fields() {
        let mut g = vec![0u8; GRAPHICS_BASE];
        put_i32(&mut g, gr!(i_best_time), 80_000);
        let mut sample = Sample::default();
        add_graphics(&mut sample, &g);
        assert_eq!(sample.extra["Best lap time (s)"], 80.0);
        assert!(!sample.metadata.contains_key("Graphics layout check"));
    }

    #[test]
    fn static_page_reads_wide_strings_and_numbers() {
        let mut s = vec![0u8; STATIC_FULL];
        put_wide_text(&mut s, st!(car_model), "ferrari_296_gt3");
        put_wide_text(&mut s, st!(track), "Monza");
        put_wide_text(&mut s, st!(wet_tyres_name), "wet_compound");
        put_i32(&mut s, st!(max_rpm), 8500);
        put_f32(&mut s, st!(max_fuel), 120.0);
        put_f32(&mut s, st!(tyre_radius) + 4, 0.34);
        let mut sample = Sample::default();
        add_static(&mut sample, &s);
        assert_eq!(sample.metadata["Car model"], "ferrari_296_gt3");
        assert_eq!(sample.metadata["Track"], "Monza");
        assert_eq!(sample.metadata["Wet tyre compound name"], "wet_compound");
        assert_eq!(sample.extra["Maximum RPM"], 8500.0);
        assert_eq!(sample.extra["Fuel capacity (L)"], 120.0);
        assert_eq!(sample.extra["Front right tyre radius (m)"], 0.34);
        let mut older = Sample::default();
        add_static(&mut older, &s[..STATIC_BASE]);
        assert_eq!(older.metadata["Track"], "Monza");
        assert!(!older.extra.contains_key("Online session"));
    }
}
