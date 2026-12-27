//! Assetto Corsa EVO shared memory.
//!
//! EVO publishes three Windows file mappings in the `Local\` namespace:
//!
//! * `acevo_pmf_physics`  – 800 bytes, rewritten every physics step (~333 Hz).
//!   Offsets 0..416 are the original AC layout; 416..800 are EVO additions
//!   (tyre forces, brake wear, engine state, FFB vibration, ...).
//! * `acevo_pmf_graphics` – ~4.9 kB, rewritten every rendered frame. This is a
//!   brand new layout (HUD/dash state, timing, electronics, session, 60-car map).
//! * `acevo_pmf_static`   – 208 bytes, written once per session.
//!
//! The structs below are `#[repr(C)]` mirrors that exist only so the compiler
//! computes every field offset (via `offset_of!`) instead of hand-typed numbers.
//! They are never instantiated or transmuted; the game's memory is always read
//! through the bounds-checked [`Reader`].
//!
//! Layout notes:
//! * The game declares no `#pragma pack`, so natural alignment applies. The only
//!   8-byte fields are the four car GUID halves at offsets 8..40 (aligned either
//!   way) and the trailing `car_ids` table. Every other field has the same
//!   offset under natural alignment and 4-byte packing, so the trailing
//!   `car_ids` table is deliberately never read and the graphics read stops
//!   just before it.
//! * Physics-page temperatures are reported as-is (`(raw)`): their unit is not
//!   documented, whereas the graphics page carries explicit `_c` (°C) fields.

use super::assetto_modern::{
    self as modern, add_unrecognised as add_unrecognised_words, put, put_at, put_native, put_text,
    read_adaptive, read_stable, Kind::*, PhysicsUnits, Reader, AXES, CORNERS, PHYSICS_FULL,
    PHYSICS_LEGACY,
};
use crate::telemetry::{mapping, Sample};
use std::mem::{offset_of, size_of};
use std::sync::atomic::AtomicUsize;

const STATUS_LIVE: i32 = 2;

const UNITS: PhysicsUnits = PhysicsUnits {
    temperature: "(raw)",
    fuel: "(raw)",
    suspension: "(m)",
    slip_angle: "(rad)",
    vibration: "Road vibration",
    prefix: "ac_evo",
};

fn decode_physics_page(data: &[u8]) -> Option<Sample> {
    modern::decode_physics_page(data, &UNITS)
}

fn add_unrecognised(sample: &mut Sample, data: &[u8], known_end: usize, page: &str) {
    add_unrecognised_words(sample, data, known_end, page, UNITS.prefix);
}

// ---------------------------------------------------------------------------
// Layout mirrors
// ---------------------------------------------------------------------------

#[repr(C)]
#[allow(dead_code)]
struct TyreState {
    slip: f32,
    lock: bool,
    tyre_pressure: f32,
    tyre_temperature_c: f32,
    brake_temperature_c: f32,
    brake_pressure: f32,
    tyre_temperature_left: f32,
    tyre_temperature_center: f32,
    tyre_temperature_right: f32,
    tyre_compound_front: [u8; 33],
    tyre_compound_rear: [u8; 33],
    tyre_normalized_pressure: f32,
    tyre_normalized_temperature_left: f32,
    tyre_normalized_temperature_center: f32,
    tyre_normalized_temperature_right: f32,
    brake_normalized_temperature: f32,
    tyre_normalized_temperature_core: f32,
    _pad: [u8; 128],
}

#[repr(C)]
#[allow(dead_code)]
struct DamageState {
    damage_front: f32,
    damage_rear: f32,
    damage_left: f32,
    damage_right: f32,
    damage_center: f32,
    damage_suspension_lf: f32,
    damage_suspension_rf: f32,
    damage_suspension_lr: f32,
    damage_suspension_rr: f32,
    _pad: [u8; 92],
}

#[repr(C)]
#[allow(dead_code)]
struct PitInfo {
    damage: i8,
    fuel: i8,
    tyres_lf: i8,
    tyres_rf: i8,
    tyres_lr: i8,
    tyres_rr: i8,
    _pad: [u8; 58],
}

#[repr(C)]
#[allow(dead_code)]
struct Electronics {
    tc_level: i8,
    tc_cut_level: i8,
    abs_level: i8,
    esc_level: i8,
    ebb_level: i8,
    brake_bias: f32,
    engine_map_level: i8,
    turbo_level: f32,
    ers_deployment_map: i8,
    ers_recharge_map: f32,
    is_ers_heat_charging_on: bool,
    is_ers_overtake_mode_on: bool,
    is_drs_open: bool,
    diff_power_level: i8,
    diff_coast_level: i8,
    front_bump_damper_level: i8,
    front_rebound_damper_level: i8,
    rear_bump_damper_level: i8,
    rear_rebound_damper_level: i8,
    is_ignition_on: bool,
    is_pitlimiter_on: bool,
    active_performance_mode: i8,
    _pad: [u8; 88],
}

#[repr(C)]
#[allow(dead_code)]
struct Instrumentation {
    main_light_stage: i8,
    special_light_stage: i8,
    cockpit_light_stage: i8,
    wiper_level: i8,
    rain_lights: bool,
    direction_light_left: bool,
    direction_light_right: bool,
    flashing_lights: bool,
    warning_lights: bool,
    selected_display_index: i8,
    display_current_page_index: [i8; 16],
    are_headlights_visible: bool,
    _pad: [u8; 101],
}

#[repr(C)]
#[allow(dead_code)]
struct SessionState {
    phase_name: [u8; 33],
    time_left: [u8; 15],
    time_left_ms: i32,
    wait_time: [u8; 15],
    total_lap: i32,
    current_lap: i32,
    lights_on: i32,
    lights_mode: i32,
    lap_length_km: f32,
    end_session_flag: i32,
    time_to_next_session: [u8; 15],
    disconnected_from_server: bool,
    restart_season_enabled: bool,
    ui_enable_drive: bool,
    ui_enable_setup: bool,
    is_ready_to_next_blinking: bool,
    show_waiting_for_players: bool,
    _pad: [u8; 143],
}

#[repr(C)]
#[allow(dead_code)]
struct TimingState {
    current_laptime: [u8; 15],
    delta_current: [u8; 15],
    delta_current_p: i32,
    last_laptime: [u8; 15],
    delta_last: [u8; 15],
    delta_last_p: i32,
    best_laptime: [u8; 15],
    ideal_laptime: [u8; 15],
    total_time: [u8; 15],
    is_invalid: bool,
    _pad: [u8; 138],
}

#[repr(C)]
#[allow(dead_code)]
struct AssistsState {
    auto_gear: u8,
    auto_blip: u8,
    auto_clutch: u8,
    auto_clutch_on_start: u8,
    manual_ignition_e_start: u8,
    auto_pit_limiter: u8,
    standing_start_assist: u8,
    auto_steer: f32,
    arcade_stability_control: f32,
    _pad: [u8; 48],
}

#[repr(C)]
#[allow(dead_code)]
struct Graphics {
    packet_id: i32,
    status: i32,
    focused_car_id_a: u64,
    focused_car_id_b: u64,
    player_car_id_a: u64,
    player_car_id_b: u64,
    rpm: u16,
    is_rpm_limiter_on: bool,
    is_change_up_rpm: bool,
    is_change_down_rpm: bool,
    tc_active: bool,
    abs_active: bool,
    esc_active: bool,
    launch_active: bool,
    is_ignition_on: bool,
    is_engine_running: bool,
    kers_is_charging: bool,
    is_wrong_way: bool,
    is_drs_available: bool,
    battery_is_charging: bool,
    is_max_kj_per_lap_reached: bool,
    is_max_charge_kj_per_lap_reached: bool,
    display_speed_kmh: i16,
    display_speed_mph: i16,
    display_speed_ms: i16,
    pitspeeding_delta: f32,
    gear_int: i16,
    rpm_percent: f32,
    gas_percent: f32,
    brake_percent: f32,
    handbrake_percent: f32,
    clutch_percent: f32,
    steering_percent: f32,
    ffb_strength: f32,
    car_ffb_multiplier: f32,
    water_temperature_percent: f32,
    water_pressure_bar: f32,
    fuel_pressure_bar: f32,
    water_temperature_c: i8,
    air_temperature_c: i8,
    oil_temperature_c: f32,
    oil_pressure_bar: f32,
    exhaust_temperature_c: f32,
    g_forces_x: f32,
    g_forces_y: f32,
    g_forces_z: f32,
    turbo_boost: f32,
    turbo_boost_level: f32,
    turbo_boost_perc: f32,
    steer_degrees: i32,
    current_km: f32,
    total_km: u32,
    total_driving_time_s: u32,
    time_of_day_hours: i32,
    time_of_day_minutes: i32,
    time_of_day_seconds: i32,
    delta_time_ms: i32,
    current_lap_time_ms: i32,
    predicted_lap_time_ms: i32,
    fuel_liter_current_quantity: f32,
    fuel_liter_current_quantity_percent: f32,
    fuel_liter_per_km: f32,
    km_per_fuel_liter: f32,
    current_torque: f32,
    current_bhp: i32,
    tyre_lf: TyreState,
    tyre_rf: TyreState,
    tyre_lr: TyreState,
    tyre_rr: TyreState,
    npos: f32,
    kers_charge_perc: f32,
    kers_current_perc: f32,
    control_lock_time: f32,
    car_damage: DamageState,
    car_location: i32,
    pit_info: PitInfo,
    fuel_liter_used: f32,
    fuel_liter_per_lap: f32,
    laps_possible_with_fuel: f32,
    battery_temperature: f32,
    battery_voltage: f32,
    instantaneous_fuel_liter_per_km: f32,
    instantaneous_km_per_fuel_liter: f32,
    gear_rpm_window: f32,
    instrumentation: Instrumentation,
    instrumentation_min_limit: Instrumentation,
    instrumentation_max_limit: Instrumentation,
    electronics: Electronics,
    electronics_min_limit: Electronics,
    electronics_max_limit: Electronics,
    electronics_is_modifiable: Electronics,
    total_lap_count: i32,
    current_pos: u32,
    total_drivers: u32,
    last_laptime_ms: i32,
    best_laptime_ms: i32,
    flag: i32,
    global_flag: i32,
    max_gears: u32,
    engine_type: i32,
    has_kers: bool,
    is_last_lap: bool,
    performance_mode_name: [u8; 33],
    diff_coast_raw_value: f32,
    diff_power_raw_value: f32,
    race_cut_gained_time_ms: i32,
    distance_to_deadline: i32,
    race_cut_current_delta: f32,
    session_state: SessionState,
    timing_state: TimingState,
    player_ping: i32,
    player_latency: i32,
    player_cpu_usage: i32,
    player_cpu_usage_avg: i32,
    player_qos: i32,
    player_qos_avg: i32,
    player_fps: i32,
    player_fps_avg: i32,
    driver_name: [u8; 33],
    driver_surname: [u8; 33],
    car_model_name: [u8; 33],
    is_in_pit_box: bool,
    is_in_pit_lane: bool,
    is_valid_lap: bool,
    car_coordinates: [[f32; 3]; 60],
    gap_ahead: f32,
    gap_behind: f32,
    active_cars: u8,
    fuel_per_lap: f32,
    fuel_estimated_laps: f32,
    assists_state: AssistsState,
    max_fuel: f32,
    max_turbo_boost: f32,
    use_single_compound: bool,
    car_ids: [[u64; 2]; 60],
}

#[repr(C)]
#[allow(dead_code)]
struct Static {
    sm_version: [u8; 15],
    ac_evo_version: [u8; 15],
    session: i32,
    session_name: [u8; 33],
    event_id: u8,
    session_id: u8,
    starting_grip: i32,
    starting_ambient_temperature_c: f32,
    starting_ground_temperature_c: f32,
    is_static_weather: bool,
    is_timed_race: bool,
    is_online: bool,
    number_of_sessions: i32,
    nation: [u8; 33],
    longitude: f32,
    latitude: f32,
    track: [u8; 33],
    track_configuration: [u8; 33],
    track_length_m: f32,
}

/// Graphics bytes actually read: everything before the trailing `car_ids` GUID
/// table, whose offset depends on 8-byte alignment (see module docs). Both
/// layouts are at least this long, so the mapping always covers the read.
const GRAPHICS_READ: usize = offset_of!(Graphics, car_ids);
const STATIC_SIZE: usize = size_of::<Static>();

// Compile-time guards: sub-struct sizes are fixed by the game's own size
// asserts, and the spot offsets below were cross-checked with a C compiler
// under both natural alignment and `#pragma pack(4)`.
const _: () = {
    assert!(size_of::<TyreState>() == 256);
    assert!(size_of::<DamageState>() == 128);
    assert!(size_of::<PitInfo>() == 64);
    assert!(size_of::<Electronics>() == 128);
    assert!(size_of::<Instrumentation>() == 128);
    assert!(size_of::<SessionState>() == 256);
    assert!(size_of::<TimingState>() == 256);
    assert!(size_of::<AssistsState>() == 64);
    assert!(size_of::<Static>() == 208);
    assert!(offset_of!(Graphics, status) == 4);
    assert!(offset_of!(Graphics, rpm) == 40);
    assert!(offset_of!(Graphics, tyre_lf) == 220);
    assert!(offset_of!(Graphics, electronics) == 1872);
    assert!(offset_of!(Graphics, session_state) == 2476);
    assert!(offset_of!(Graphics, car_coordinates) == 3124);
    assert!(offset_of!(Graphics, use_single_compound) == 3936);
    assert!(GRAPHICS_READ == 3944);
};

macro_rules! gr {
    ($($path:tt)+) => {
        offset_of!(Graphics, $($path)+)
    };
}

// ---------------------------------------------------------------------------
// Bounds-checked reading
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Physics page
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Graphics page
// ---------------------------------------------------------------------------

fn game_status(status: i32) -> Option<&'static str> {
    Some(match status {
        0 => "Off",
        1 => "Replay",
        2 => "Live",
        3 => "Paused",
        _ => return None,
    })
}

fn add_graphics(sample: &mut Sample, data: &[u8]) {
    let r = Reader(data);
    put(
        sample,
        &r,
        &[
            ("Graphics packet", I32, gr!(packet_id)),
            ("Game status", I32, gr!(status)),
            ("RPM (display)", U16, gr!(rpm)),
            ("RPM limiter active", Flag, gr!(is_rpm_limiter_on)),
            ("Shift up indicator", Flag, gr!(is_change_up_rpm)),
            ("Shift down indicator", Flag, gr!(is_change_down_rpm)),
            ("Traction control active", Flag, gr!(tc_active)),
            ("ABS active", Flag, gr!(abs_active)),
            ("Stability control active", Flag, gr!(esc_active)),
            ("Launch control active", Flag, gr!(launch_active)),
            ("Ignition on", Flag, gr!(is_ignition_on)),
            ("Engine running", Flag, gr!(is_engine_running)),
            ("KERS charging", Flag, gr!(kers_is_charging)),
            ("Wrong way", Flag, gr!(is_wrong_way)),
            ("DRS available (graphics)", Flag, gr!(is_drs_available)),
            ("Battery charging", Flag, gr!(battery_is_charging)),
            (
                "Max kJ per lap reached",
                Flag,
                gr!(is_max_kj_per_lap_reached),
            ),
            (
                "Max charge kJ per lap reached",
                Flag,
                gr!(is_max_charge_kj_per_lap_reached),
            ),
            ("Display speed (km/h)", I16, gr!(display_speed_kmh)),
            ("Display speed (mph)", I16, gr!(display_speed_mph)),
            ("Display speed (m/s)", I16, gr!(display_speed_ms)),
            ("Pit speeding delta", F32, gr!(pitspeeding_delta)),
            ("Displayed gear", I16, gr!(gear_int)),
            ("RPM percent", F32, gr!(rpm_percent)),
            ("Throttle percent", F32, gr!(gas_percent)),
            ("Brake percent", F32, gr!(brake_percent)),
            ("Handbrake percent", F32, gr!(handbrake_percent)),
            ("Clutch percent", F32, gr!(clutch_percent)),
            ("Steering percent", F32, gr!(steering_percent)),
            ("Force feedback strength", F32, gr!(ffb_strength)),
            (
                "Car force feedback multiplier",
                F32,
                gr!(car_ffb_multiplier),
            ),
            (
                "Water temperature percent",
                F32,
                gr!(water_temperature_percent),
            ),
            ("Water pressure (bar)", F32, gr!(water_pressure_bar)),
            ("Fuel pressure (bar)", F32, gr!(fuel_pressure_bar)),
            ("Water temperature (°C)", I8, gr!(water_temperature_c)),
            ("Air temperature (°C)", I8, gr!(air_temperature_c)),
            ("Oil temperature (°C)", F32, gr!(oil_temperature_c)),
            ("Oil pressure (bar)", F32, gr!(oil_pressure_bar)),
            ("Exhaust temperature (°C)", F32, gr!(exhaust_temperature_c)),
            ("G-force X", F32, gr!(g_forces_x)),
            ("G-force Y", F32, gr!(g_forces_y)),
            ("G-force Z", F32, gr!(g_forces_z)),
            ("Turbo boost (graphics)", F32, gr!(turbo_boost)),
            ("Turbo boost level", F32, gr!(turbo_boost_level)),
            ("Turbo boost percent", F32, gr!(turbo_boost_perc)),
            ("Steering angle (°)", I32, gr!(steer_degrees)),
            ("Trip distance (km)", F32, gr!(current_km)),
            ("Odometer (km)", U32, gr!(total_km)),
            ("Total driving time (s)", U32, gr!(total_driving_time_s)),
            ("Time of day hours", I32, gr!(time_of_day_hours)),
            ("Time of day minutes", I32, gr!(time_of_day_minutes)),
            ("Time of day seconds", I32, gr!(time_of_day_seconds)),
            ("Delta time (ms)", I32, gr!(delta_time_ms)),
            ("Current lap time (s)", Seconds, gr!(current_lap_time_ms)),
            (
                "Predicted lap time (s)",
                Seconds,
                gr!(predicted_lap_time_ms),
            ),
            ("Fuel (L)", F32, gr!(fuel_liter_current_quantity)),
            (
                "Fuel percent",
                F32,
                gr!(fuel_liter_current_quantity_percent),
            ),
            ("Fuel use (L/km)", F32, gr!(fuel_liter_per_km)),
            ("Fuel economy (km/L)", F32, gr!(km_per_fuel_liter)),
            ("Engine torque (N·m)", F32, gr!(current_torque)),
            ("Engine power (bhp)", I32, gr!(current_bhp)),
            ("Normalised track position (0–1)", F32, gr!(npos)),
            ("KERS charge percent", F32, gr!(kers_charge_perc)),
            ("KERS current percent", F32, gr!(kers_current_perc)),
            ("Control lock time (s)", F32, gr!(control_lock_time)),
            ("Car location", I32, gr!(car_location)),
            ("Fuel used (L)", F32, gr!(fuel_liter_used)),
            ("Fuel use per lap (L)", F32, gr!(fuel_liter_per_lap)),
            ("Laps possible with fuel", F32, gr!(laps_possible_with_fuel)),
            ("Battery temperature", F32, gr!(battery_temperature)),
            ("Battery voltage (V)", F32, gr!(battery_voltage)),
            (
                "Instant fuel use (L/km)",
                F32,
                gr!(instantaneous_fuel_liter_per_km),
            ),
            (
                "Instant fuel economy (km/L)",
                F32,
                gr!(instantaneous_km_per_fuel_liter),
            ),
            ("Gear RPM window", F32, gr!(gear_rpm_window)),
            ("Total laps", I32, gr!(total_lap_count)),
            ("Race position", U32, gr!(current_pos)),
            ("Drivers in session", U32, gr!(total_drivers)),
            ("Last lap time (s)", Seconds, gr!(last_laptime_ms)),
            ("Best lap time (s)", Seconds, gr!(best_laptime_ms)),
            ("Flag", I32, gr!(flag)),
            ("Global flag", I32, gr!(global_flag)),
            ("Gear count", U32, gr!(max_gears)),
            ("Engine type", I32, gr!(engine_type)),
            ("Has KERS", Flag, gr!(has_kers)),
            ("Last lap", Flag, gr!(is_last_lap)),
            ("Diff coast (raw)", F32, gr!(diff_coast_raw_value)),
            ("Diff power (raw)", F32, gr!(diff_power_raw_value)),
            (
                "Race cut time gained (ms)",
                I32,
                gr!(race_cut_gained_time_ms),
            ),
            ("Distance to deadline", I32, gr!(distance_to_deadline)),
            ("Race cut current delta", F32, gr!(race_cut_current_delta)),
            ("Ping (ms)", I32, gr!(player_ping)),
            ("Latency (ms)", I32, gr!(player_latency)),
            ("CPU usage", I32, gr!(player_cpu_usage)),
            ("CPU usage average", I32, gr!(player_cpu_usage_avg)),
            ("Connection quality", I32, gr!(player_qos)),
            ("Connection quality average", I32, gr!(player_qos_avg)),
            ("Frame rate", I32, gr!(player_fps)),
            ("Frame rate average", I32, gr!(player_fps_avg)),
            ("In pit box", Flag, gr!(is_in_pit_box)),
            ("In pit lane", Flag, gr!(is_in_pit_lane)),
            ("Valid lap", Flag, gr!(is_valid_lap)),
            ("Gap ahead", F32, gr!(gap_ahead)),
            ("Gap behind", F32, gr!(gap_behind)),
            ("Active cars", U8, gr!(active_cars)),
            ("Fuel per lap (L)", F32, gr!(fuel_per_lap)),
            ("Estimated fuel laps", F32, gr!(fuel_estimated_laps)),
            ("Fuel capacity (L)", F32, gr!(max_fuel)),
            ("Maximum turbo boost", F32, gr!(max_turbo_boost)),
            ("Single tyre compound", Flag, gr!(use_single_compound)),
        ],
    );

    // Tyres: slip/pressure/temperature/brake state per wheel.
    for (corner, base) in
        CORNERS
            .iter()
            .zip([gr!(tyre_lf), gr!(tyre_rf), gr!(tyre_lr), gr!(tyre_rr)])
    {
        for (label, kind, offset) in [
            ("tyre slip (graphics)", F32, offset_of!(TyreState, slip)),
            ("tyre locked", Flag, offset_of!(TyreState, lock)),
            (
                "tyre pressure (graphics)",
                F32,
                offset_of!(TyreState, tyre_pressure),
            ),
            (
                "tyre temperature (°C)",
                F32,
                offset_of!(TyreState, tyre_temperature_c),
            ),
            (
                "brake temperature (°C)",
                F32,
                offset_of!(TyreState, brake_temperature_c),
            ),
            ("brake pressure", F32, offset_of!(TyreState, brake_pressure)),
            (
                "tyre temperature left (°C)",
                F32,
                offset_of!(TyreState, tyre_temperature_left),
            ),
            (
                "tyre temperature centre (°C)",
                F32,
                offset_of!(TyreState, tyre_temperature_center),
            ),
            (
                "tyre temperature right (°C)",
                F32,
                offset_of!(TyreState, tyre_temperature_right),
            ),
            (
                "normalised tyre pressure",
                F32,
                offset_of!(TyreState, tyre_normalized_pressure),
            ),
            (
                "normalised tyre temperature left",
                F32,
                offset_of!(TyreState, tyre_normalized_temperature_left),
            ),
            (
                "normalised tyre temperature centre",
                F32,
                offset_of!(TyreState, tyre_normalized_temperature_center),
            ),
            (
                "normalised tyre temperature right",
                F32,
                offset_of!(TyreState, tyre_normalized_temperature_right),
            ),
            (
                "normalised brake temperature",
                F32,
                offset_of!(TyreState, brake_normalized_temperature),
            ),
            (
                "normalised tyre core temperature",
                F32,
                offset_of!(TyreState, tyre_normalized_temperature_core),
            ),
        ] {
            if let Some(value) = r.value(kind, base + offset) {
                sample.extra.insert(format!("{corner} {label}"), value);
            }
        }
    }
    // Compounds are stored per axle in the front-left / rear-left tyre blocks.
    let tyre_lf = gr!(tyre_lf);
    let tyre_lr = gr!(tyre_lr);
    put_text(
        sample,
        &r,
        &[
            (
                "Front tyre compound",
                tyre_lf + offset_of!(TyreState, tyre_compound_front),
                33,
            ),
            (
                "Rear tyre compound",
                tyre_lr + offset_of!(TyreState, tyre_compound_rear),
                33,
            ),
        ],
    );

    // Body damage and pit-stop request.
    put_at(
        sample,
        &r,
        gr!(car_damage),
        "",
        &[
            ("Front damage", F32, offset_of!(DamageState, damage_front)),
            ("Rear damage", F32, offset_of!(DamageState, damage_rear)),
            ("Left damage", F32, offset_of!(DamageState, damage_left)),
            ("Right damage", F32, offset_of!(DamageState, damage_right)),
            ("Centre damage", F32, offset_of!(DamageState, damage_center)),
            (
                "Front left suspension damage",
                F32,
                offset_of!(DamageState, damage_suspension_lf),
            ),
            (
                "Front right suspension damage",
                F32,
                offset_of!(DamageState, damage_suspension_rf),
            ),
            (
                "Rear left suspension damage",
                F32,
                offset_of!(DamageState, damage_suspension_lr),
            ),
            (
                "Rear right suspension damage",
                F32,
                offset_of!(DamageState, damage_suspension_rr),
            ),
        ],
    );
    put_at(
        sample,
        &r,
        gr!(pit_info),
        "",
        &[
            (
                "Pit request: repair damage",
                I8,
                offset_of!(PitInfo, damage),
            ),
            ("Pit request: refuel", I8, offset_of!(PitInfo, fuel)),
            (
                "Pit request: front left tyre",
                I8,
                offset_of!(PitInfo, tyres_lf),
            ),
            (
                "Pit request: front right tyre",
                I8,
                offset_of!(PitInfo, tyres_rf),
            ),
            (
                "Pit request: rear left tyre",
                I8,
                offset_of!(PitInfo, tyres_lr),
            ),
            (
                "Pit request: rear right tyre",
                I8,
                offset_of!(PitInfo, tyres_rr),
            ),
        ],
    );

    // Electronics: current value plus the game's min/max/adjustable tables.
    for (base, suffix) in [
        (gr!(electronics), ""),
        (gr!(electronics_min_limit), " (min)"),
        (gr!(electronics_max_limit), " (max)"),
        (gr!(electronics_is_modifiable), " (adjustable)"),
    ] {
        put_at(
            sample,
            &r,
            base,
            suffix,
            &[
                ("TC level", I8, offset_of!(Electronics, tc_level)),
                ("TC cut level", I8, offset_of!(Electronics, tc_cut_level)),
                ("ABS level", I8, offset_of!(Electronics, abs_level)),
                ("ESC level", I8, offset_of!(Electronics, esc_level)),
                ("Engine brake level", I8, offset_of!(Electronics, ebb_level)),
                (
                    "Brake bias (electronics)",
                    F32,
                    offset_of!(Electronics, brake_bias),
                ),
                ("Engine map", I8, offset_of!(Electronics, engine_map_level)),
                ("Turbo level", F32, offset_of!(Electronics, turbo_level)),
                (
                    "ERS deployment map",
                    I8,
                    offset_of!(Electronics, ers_deployment_map),
                ),
                (
                    "ERS recharge map",
                    F32,
                    offset_of!(Electronics, ers_recharge_map),
                ),
                (
                    "ERS heat charging (electronics)",
                    Flag,
                    offset_of!(Electronics, is_ers_heat_charging_on),
                ),
                (
                    "ERS overtake mode",
                    Flag,
                    offset_of!(Electronics, is_ers_overtake_mode_on),
                ),
                ("DRS open", Flag, offset_of!(Electronics, is_drs_open)),
                (
                    "Differential power level",
                    I8,
                    offset_of!(Electronics, diff_power_level),
                ),
                (
                    "Differential coast level",
                    I8,
                    offset_of!(Electronics, diff_coast_level),
                ),
                (
                    "Front bump damper level",
                    I8,
                    offset_of!(Electronics, front_bump_damper_level),
                ),
                (
                    "Front rebound damper level",
                    I8,
                    offset_of!(Electronics, front_rebound_damper_level),
                ),
                (
                    "Rear bump damper level",
                    I8,
                    offset_of!(Electronics, rear_bump_damper_level),
                ),
                (
                    "Rear rebound damper level",
                    I8,
                    offset_of!(Electronics, rear_rebound_damper_level),
                ),
                (
                    "Ignition (electronics)",
                    Flag,
                    offset_of!(Electronics, is_ignition_on),
                ),
                (
                    "Pit limiter (electronics)",
                    Flag,
                    offset_of!(Electronics, is_pitlimiter_on),
                ),
                (
                    "Performance mode",
                    I8,
                    offset_of!(Electronics, active_performance_mode),
                ),
            ],
        );
    }

    // Dashboard instrumentation (lights, wipers, display pages).
    for (base, suffix) in [
        (gr!(instrumentation), ""),
        (gr!(instrumentation_min_limit), " (min)"),
        (gr!(instrumentation_max_limit), " (max)"),
    ] {
        put_at(
            sample,
            &r,
            base,
            suffix,
            &[
                (
                    "Main light stage",
                    I8,
                    offset_of!(Instrumentation, main_light_stage),
                ),
                (
                    "Special light stage",
                    I8,
                    offset_of!(Instrumentation, special_light_stage),
                ),
                (
                    "Cockpit light stage",
                    I8,
                    offset_of!(Instrumentation, cockpit_light_stage),
                ),
                ("Wiper level", I8, offset_of!(Instrumentation, wiper_level)),
                (
                    "Rain lights",
                    Flag,
                    offset_of!(Instrumentation, rain_lights),
                ),
                (
                    "Left indicator",
                    Flag,
                    offset_of!(Instrumentation, direction_light_left),
                ),
                (
                    "Right indicator",
                    Flag,
                    offset_of!(Instrumentation, direction_light_right),
                ),
                (
                    "Flashing lights",
                    Flag,
                    offset_of!(Instrumentation, flashing_lights),
                ),
                (
                    "Warning lights",
                    Flag,
                    offset_of!(Instrumentation, warning_lights),
                ),
                (
                    "Selected display",
                    I8,
                    offset_of!(Instrumentation, selected_display_index),
                ),
                (
                    "Headlights visible",
                    Flag,
                    offset_of!(Instrumentation, are_headlights_visible),
                ),
            ],
        );
    }
    for page in 0..16 {
        if let Some(value) = r.value(
            I8,
            gr!(instrumentation) + offset_of!(Instrumentation, display_current_page_index) + page,
        ) {
            sample
                .extra
                .insert(format!("Display {} page", page + 1), value);
        }
    }

    // Session clock and timing state.
    put_at(
        sample,
        &r,
        gr!(session_state),
        "",
        &[
            (
                "Session time left (ms)",
                I32,
                offset_of!(SessionState, time_left_ms),
            ),
            (
                "Session total laps",
                I32,
                offset_of!(SessionState, total_lap),
            ),
            (
                "Session current lap",
                I32,
                offset_of!(SessionState, current_lap),
            ),
            ("Start lights on", I32, offset_of!(SessionState, lights_on)),
            (
                "Start lights mode",
                I32,
                offset_of!(SessionState, lights_mode),
            ),
            (
                "Lap length (km)",
                F32,
                offset_of!(SessionState, lap_length_km),
            ),
            (
                "End of session flag",
                I32,
                offset_of!(SessionState, end_session_flag),
            ),
            (
                "Disconnected from server",
                Flag,
                offset_of!(SessionState, disconnected_from_server),
            ),
            (
                "Restart season enabled",
                Flag,
                offset_of!(SessionState, restart_season_enabled),
            ),
            (
                "UI drive enabled",
                Flag,
                offset_of!(SessionState, ui_enable_drive),
            ),
            (
                "UI setup enabled",
                Flag,
                offset_of!(SessionState, ui_enable_setup),
            ),
            (
                "Ready for next blinking",
                Flag,
                offset_of!(SessionState, is_ready_to_next_blinking),
            ),
            (
                "Waiting for players shown",
                Flag,
                offset_of!(SessionState, show_waiting_for_players),
            ),
        ],
    );
    put_at(
        sample,
        &r,
        gr!(timing_state),
        "",
        &[
            (
                "Delta to best (raw)",
                I32,
                offset_of!(TimingState, delta_current_p),
            ),
            (
                "Delta to last (raw)",
                I32,
                offset_of!(TimingState, delta_last_p),
            ),
            ("Lap invalid", Flag, offset_of!(TimingState, is_invalid)),
        ],
    );
    put_at(
        sample,
        &r,
        gr!(assists_state),
        "",
        &[
            (
                "Assist: automatic gears",
                Flag,
                offset_of!(AssistsState, auto_gear),
            ),
            (
                "Assist: automatic blip",
                Flag,
                offset_of!(AssistsState, auto_blip),
            ),
            (
                "Assist: automatic clutch",
                Flag,
                offset_of!(AssistsState, auto_clutch),
            ),
            (
                "Assist: automatic clutch on start",
                Flag,
                offset_of!(AssistsState, auto_clutch_on_start),
            ),
            (
                "Assist: manual ignition start",
                Flag,
                offset_of!(AssistsState, manual_ignition_e_start),
            ),
            (
                "Assist: automatic pit limiter",
                Flag,
                offset_of!(AssistsState, auto_pit_limiter),
            ),
            (
                "Assist: standing start",
                Flag,
                offset_of!(AssistsState, standing_start_assist),
            ),
            (
                "Assist: auto steer",
                F32,
                offset_of!(AssistsState, auto_steer),
            ),
            (
                "Assist: arcade stability control",
                F32,
                offset_of!(AssistsState, arcade_stability_control),
            ),
        ],
    );

    let session = gr!(session_state);
    let timing = gr!(timing_state);
    put_text(
        sample,
        &r,
        &[
            ("Performance mode name", gr!(performance_mode_name), 33),
            ("Driver name", gr!(driver_name), 33),
            ("Driver surname", gr!(driver_surname), 33),
            ("Car model", gr!(car_model_name), 33),
            (
                "Session phase",
                session + offset_of!(SessionState, phase_name),
                33,
            ),
            (
                "Session time left",
                session + offset_of!(SessionState, time_left),
                15,
            ),
            (
                "Session wait time",
                session + offset_of!(SessionState, wait_time),
                15,
            ),
            (
                "Time to next session",
                session + offset_of!(SessionState, time_to_next_session),
                15,
            ),
            (
                "Current lap (text)",
                timing + offset_of!(TimingState, current_laptime),
                15,
            ),
            (
                "Delta to best (text)",
                timing + offset_of!(TimingState, delta_current),
                15,
            ),
            (
                "Last lap (text)",
                timing + offset_of!(TimingState, last_laptime),
                15,
            ),
            (
                "Delta to last (text)",
                timing + offset_of!(TimingState, delta_last),
                15,
            ),
            (
                "Best lap (text)",
                timing + offset_of!(TimingState, best_laptime),
                15,
            ),
            (
                "Ideal lap (text)",
                timing + offset_of!(TimingState, ideal_laptime),
                15,
            ),
            (
                "Total time (text)",
                timing + offset_of!(TimingState, total_time),
                15,
            ),
        ],
    );
    if let Some(status) = r.i32(gr!(status)).and_then(game_status) {
        sample.metadata.insert("Game status".into(), status.into());
    }

    // Positions of every active car (the table holds up to 60).
    let active = r
        .value(U8, gr!(active_cars))
        .map_or(0, |count| count as usize)
        .min(60);
    for car in 0..active {
        for (axis, name) in AXES.iter().enumerate() {
            if let Some(value) = r.value(F32, gr!(car_coordinates) + (car * 3 + axis) * 4) {
                put_native(
                    sample,
                    format!("ac_evo.car.{car}.position.{}", name.to_ascii_lowercase()),
                    format!("Car {} position {name}", car + 1),
                    "m",
                    value,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Static page
// ---------------------------------------------------------------------------

fn add_static(sample: &mut Sample, data: &[u8]) {
    let r = Reader(data);
    put(
        sample,
        &r,
        &[
            ("Session index", I32, offset_of!(Static, session)),
            ("Event ID", U8, offset_of!(Static, event_id)),
            ("Session ID", U8, offset_of!(Static, session_id)),
            ("Starting grip", I32, offset_of!(Static, starting_grip)),
            (
                "Starting ambient temperature (°C)",
                F32,
                offset_of!(Static, starting_ambient_temperature_c),
            ),
            (
                "Starting ground temperature (°C)",
                F32,
                offset_of!(Static, starting_ground_temperature_c),
            ),
            (
                "Static weather",
                Flag,
                offset_of!(Static, is_static_weather),
            ),
            ("Timed race", Flag, offset_of!(Static, is_timed_race)),
            ("Online session", Flag, offset_of!(Static, is_online)),
            ("Session count", I32, offset_of!(Static, number_of_sessions)),
            ("Longitude", F32, offset_of!(Static, longitude)),
            ("Latitude", F32, offset_of!(Static, latitude)),
            ("Track length (m)", F32, offset_of!(Static, track_length_m)),
        ],
    );
    put_text(
        sample,
        &r,
        &[
            ("Shared memory version", offset_of!(Static, sm_version), 15),
            ("Game version", offset_of!(Static, ac_evo_version), 15),
            ("Session name", offset_of!(Static, session_name), 33),
            ("Nation", offset_of!(Static, nation), 33),
            ("Track", offset_of!(Static, track), 33),
            (
                "Track configuration",
                offset_of!(Static, track_configuration),
                33,
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

// Future-proofing -----------------------------------------------------------
//
// Kunos is still adding fields to these pages. Rather than stop at today's
// struct end, the reader asks for the largest size first (the game maps whole
// pages, so a longer read than the struct is valid) and remembers the size that
// worked. Anything past the end of the known layout is published as raw words
// so new data is visible before this file learns what it means.

/// End of the known layout of each page, in bytes.
const PHYSICS_KNOWN_END: usize = PHYSICS_FULL;
const GRAPHICS_KNOWN_END: usize = GRAPHICS_READ + size_of::<[[u64; 2]; 60]>();
const STATIC_KNOWN_END: usize = STATIC_SIZE;

/// Largest first; the last entry is the minimum size this reader can use.
const PHYSICS_SIZES: [usize; 3] = [4096, PHYSICS_FULL, PHYSICS_LEGACY];
const GRAPHICS_SIZES: [usize; 3] = [8192, GRAPHICS_KNOWN_END, GRAPHICS_READ];
const STATIC_SIZES: [usize; 2] = [2048, STATIC_SIZE];

static PHYSICS_LEN: AtomicUsize = AtomicUsize::new(0);
static GRAPHICS_LEN: AtomicUsize = AtomicUsize::new(0);
static STATIC_LEN: AtomicUsize = AtomicUsize::new(0);

pub(in crate::telemetry) fn read() -> Option<Sample> {
    let status = mapping::read(r"Local\acevo_pmf_graphics", 8)?;
    if Reader(&status).i32(4)? != STATUS_LIVE {
        return None;
    }
    let physics = read_adaptive(
        |size| read_stable(r"Local\acevo_pmf_physics", size),
        &PHYSICS_SIZES,
        &PHYSICS_LEN,
    )?;
    let mut sample = decode_physics_page(&physics)?;
    add_unrecognised(&mut sample, &physics, PHYSICS_KNOWN_END, "physics");
    if let Some(graphics) = read_adaptive(
        |size| read_stable(r"Local\acevo_pmf_graphics", size),
        &GRAPHICS_SIZES,
        &GRAPHICS_LEN,
    ) {
        add_graphics(&mut sample, &graphics);
        add_unrecognised(&mut sample, &graphics, GRAPHICS_KNOWN_END, "graphics");
    }
    if let Some(info) = read_adaptive(
        |size| read_stable(r"Local\acevo_pmf_static", size),
        &STATIC_SIZES,
        &STATIC_LEN,
    ) {
        add_static(&mut sample, &info);
        add_unrecognised(&mut sample, &info, STATIC_KNOWN_END, "static");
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
    let Some(mut sample) = decode_physics_page(&physics) else {
        return Vec::new();
    };
    add_graphics(&mut sample, &vec![1; std::mem::size_of::<Graphics>()]);
    add_static(&mut sample, &vec![1; std::mem::size_of::<Static>()]);
    vec![sample]
}

#[cfg(test)]
mod tests {
    use super::super::assetto_modern::{ph, MAX_RAW_WORDS};
    use super::*;
    use std::sync::atomic::Ordering;

    fn put_f32(buffer: &mut [u8], offset: usize, value: f32) {
        buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put_i32(buffer: &mut [u8], offset: usize, value: i32) {
        buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put_str(buffer: &mut [u8], offset: usize, value: &str) {
        buffer[offset..offset + value.len()].copy_from_slice(value.as_bytes());
    }

    fn physics() -> Vec<u8> {
        let mut p = vec![0u8; PHYSICS_FULL];
        put_i32(&mut p, ph!(packet_id), 77);
        put_f32(&mut p, ph!(gas), 0.8);
        put_f32(&mut p, ph!(brake), 0.1);
        put_i32(&mut p, ph!(gear), 4);
        put_i32(&mut p, ph!(rpms), 6400);
        put_f32(&mut p, ph!(speed_kmh), 123.0);
        put_f32(&mut p, ph!(clutch), 0.25);
        put_i32(&mut p, ph!(current_max_rpm), 8200);
        put_f32(&mut p, ph!(fy) + 4, -1234.5);
        put_f32(&mut p, ph!(abs_vibrations), 0.5);
        put_f32(&mut p, ph!(tyre_contact_point) + 3 * 4 + 4, 9.0);
        p
    }

    #[test]
    fn decodes_core_physics_and_evo_extensions() {
        let sample = decode_physics_page(&physics()).unwrap();
        assert_eq!(
            (sample.sequence, sample.rpm, sample.max_rpm, sample.gear),
            (77, Some(6400), Some(8200), Some(3))
        );
        assert_eq!(sample.speed_kmh, Some(123.0));
        assert_eq!(sample.inputs.clutch, Some(0.25));
        assert_eq!(sample.extra["Front right tyre lateral force (N)"], -1234.5);
        assert_eq!(sample.extra["ABS vibration"], 0.5);
        let contact = sample
            .native_channels
            .iter()
            .find(|c| c.id == "ac_evo.tyre.1.contact.point.y")
            .unwrap();
        assert_eq!(contact.value, 9.0);
        assert!(!sample.extra.keys().any(|k| k.contains("wear")));
    }

    #[test]
    fn legacy_592_byte_physics_still_decodes_without_extension_fields() {
        let sample = decode_physics_page(&physics()[..PHYSICS_LEGACY]).unwrap();
        assert_eq!(sample.rpm, Some(6400));
        assert!(!sample.extra.contains_key("ABS vibration"));
        assert!(!sample
            .extra
            .contains_key("Front right tyre lateral force (N)"));
        assert!(decode_physics_page(&physics()[..100]).is_none());
    }

    #[test]
    fn decodes_graphics_page_including_nested_blocks() {
        let mut g = vec![0u8; GRAPHICS_READ];
        put_i32(&mut g, gr!(status), STATUS_LIVE);
        g[gr!(rpm)..gr!(rpm) + 2].copy_from_slice(&7000u16.to_le_bytes());
        g[gr!(is_wrong_way)] = 1;
        put_i32(&mut g, gr!(current_lap_time_ms), 61_250);
        put_i32(&mut g, gr!(last_laptime_ms), 0); // not set yet: omitted
        put_f32(
            &mut g,
            gr!(tyre_rf) + offset_of!(TyreState, tyre_temperature_c),
            88.5,
        );
        put_str(
            &mut g,
            gr!(tyre_lf) + offset_of!(TyreState, tyre_compound_front),
            "Soft",
        );
        g[gr!(electronics_max_limit) + offset_of!(Electronics, tc_level)] = 12;
        g[gr!(instrumentation) + offset_of!(Instrumentation, direction_light_left)] = 1;
        g[gr!(instrumentation) + offset_of!(Instrumentation, display_current_page_index) + 15] = 3;
        put_str(&mut g, gr!(driver_surname), "Senna");
        put_str(
            &mut g,
            gr!(timing_state) + offset_of!(TimingState, best_laptime),
            "1:23.456",
        );
        g[gr!(active_cars)] = 2;
        put_f32(&mut g, gr!(car_coordinates) + 3 * 4, 55.0); // car 2, X

        let mut sample = Sample::default();
        add_graphics(&mut sample, &g);
        assert_eq!(sample.extra["RPM (display)"], 7000.0);
        assert_eq!(sample.extra["Wrong way"], 1.0);
        assert_eq!(sample.extra["Current lap time (s)"], 61.25);
        assert!(!sample.extra.contains_key("Last lap time (s)"));
        assert_eq!(sample.extra["Front right tyre temperature (°C)"], 88.5);
        assert_eq!(sample.extra["TC level (max)"], 12.0);
        assert_eq!(sample.extra["Left indicator"], 1.0);
        assert_eq!(sample.extra["Display 16 page"], 3.0);
        assert_eq!(sample.metadata["Front tyre compound"], "Soft");
        assert_eq!(sample.metadata["Driver surname"], "Senna");
        assert_eq!(sample.metadata["Best lap (text)"], "1:23.456");
        assert_eq!(sample.metadata["Game status"], "Live");
        let cars: Vec<_> = sample
            .native_channels
            .iter()
            .filter(|c| c.id.starts_with("ac_evo.car."))
            .collect();
        assert_eq!(cars.len(), 6, "only active cars are published");
        assert_eq!(
            cars.iter()
                .find(|c| c.id == "ac_evo.car.1.position.x")
                .unwrap()
                .value,
            55.0
        );
    }

    #[test]
    fn decodes_static_page_and_tolerates_short_buffers() {
        let mut s = vec![0u8; STATIC_SIZE];
        put_str(&mut s, offset_of!(Static, track), "monza");
        put_str(&mut s, offset_of!(Static, ac_evo_version), "0.5.1");
        put_f32(&mut s, offset_of!(Static, track_length_m), 5793.0);
        let mut sample = Sample::default();
        add_static(&mut sample, &s);
        assert_eq!(sample.metadata["Track"], "monza");
        assert_eq!(sample.metadata["Game version"], "0.5.1");
        assert_eq!(sample.extra["Track length (m)"], 5793.0);
        let mut short = Sample::default();
        add_static(&mut short, &s[..40]);
        assert!(!short.extra.contains_key("Track length (m)"));
    }

    #[test]
    fn publishes_fields_the_game_appends_past_the_known_layout() {
        let mut page = vec![0u8; 4096];
        put_f32(&mut page, PHYSICS_KNOWN_END + 8, 0.75); // a new float field
        put_i32(&mut page, PHYSICS_KNOWN_END + 16, 3); // a new integer field
        let mut sample = Sample::default();
        add_unrecognised(&mut sample, &page, PHYSICS_KNOWN_END, "physics");
        let by_id = |id: &str| {
            sample
                .native_channels
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.value)
        };
        assert_eq!(by_id("ac_evo.physics.unrecognised.808"), Some(0.75));
        assert_eq!(by_id("ac_evo.physics.unrecognised.816"), Some(3.0));
        assert_eq!(sample.native_channels.len(), 2, "zero words are skipped");
        assert_eq!(sample.extra["Unrecognised physics words"], 2.0);
        assert!(sample.metadata["Unrecognised physics data"].contains("byte 808"));

        // An exactly-known page reports nothing, and a runaway page is capped.
        let mut quiet = Sample::default();
        add_unrecognised(
            &mut quiet,
            &page[..PHYSICS_KNOWN_END],
            PHYSICS_KNOWN_END,
            "physics",
        );
        assert!(quiet.native_channels.is_empty() && quiet.metadata.is_empty());
        let noisy = vec![0xFFu8; 8192];
        let mut capped = Sample::default();
        add_unrecognised(&mut capped, &noisy, 0, "graphics");
        assert_eq!(capped.native_channels.len(), MAX_RAW_WORDS);
        assert_eq!(capped.extra["Unrecognised graphics words"], 2048.0);
    }

    #[test]
    fn adaptive_read_remembers_the_largest_size_the_mapping_allows() {
        use std::cell::Cell;
        let limit = Cell::new(4904usize);
        let attempts = Cell::new(0usize);
        let read = |size: usize| {
            attempts.set(attempts.get() + 1);
            (size <= limit.get()).then(|| vec![0u8; size])
        };
        let remembered = AtomicUsize::new(0);
        assert_eq!(
            read_adaptive(read, &GRAPHICS_SIZES, &remembered)
                .unwrap()
                .len(),
            4904
        );
        assert_eq!(remembered.load(Ordering::Relaxed), 4904);
        // Steady state: one attempt per frame, no probing.
        attempts.set(0);
        assert_eq!(
            read_adaptive(read, &GRAPHICS_SIZES, &remembered)
                .unwrap()
                .len(),
            4904
        );
        assert_eq!(attempts.get(), 1);
        // A smaller mapping (older build or new session) triggers a re-probe.
        limit.set(GRAPHICS_READ);
        assert_eq!(
            read_adaptive(read, &GRAPHICS_SIZES, &remembered)
                .unwrap()
                .len(),
            GRAPHICS_READ
        );
        assert_eq!(remembered.load(Ordering::Relaxed), GRAPHICS_READ);
        // Too small for the reader at all: nothing, and the cache is cleared.
        limit.set(100);
        assert!(read_adaptive(read, &GRAPHICS_SIZES, &remembered).is_none());
        assert_eq!(remembered.load(Ordering::Relaxed), 0);
    }
}
