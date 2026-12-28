//! Writes `src/lib/telemetry-catalogue.json`, the list of values each game's
//! reader takes, straight from the readers themselves. After changing a reader,
//! run the tests once with `KIMDOG_WRITE_CATALOGUE=1` to bring the file up to date.

use super::Sample;
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn entry(samples: Vec<Sample>, note: &str) -> Value {
    let mut core = Vec::new();
    let mut add = |name: &'static str, present: fn(&Sample) -> bool| {
        if samples.iter().any(present) {
            core.push(name);
        }
    };
    add("speed", |s| s.speed_kmh.is_some());
    add("rpm", |s| s.rpm.is_some());
    add("max_rpm", |s| s.max_rpm.is_some());
    add("gear", |s| s.gear.is_some());
    add("throttle", |s| s.inputs.throttle.is_some());
    add("brake", |s| s.inputs.brake.is_some());
    add("clutch", |s| s.inputs.clutch.is_some());
    add("steering", |s| s.inputs.steering.is_some());
    add("indicators", |s| s.turns.is_some());
    add("lights", |s| s.truck_lights.is_some());
    add("wipers", |s| s.truck_wipers.is_some());
    add("range", |s| s.selectors[0].is_some());
    add("splitter", |s| s.selectors[1].is_some());
    let extra: BTreeSet<_> = samples.iter().flat_map(|s| s.extra.keys()).collect();
    let text: BTreeSet<_> = samples.iter().flat_map(|s| s.metadata.keys()).collect();
    let native: BTreeSet<_> = samples
        .iter()
        .flat_map(|s| &s.native_channels)
        .map(|channel| (&channel.label, &channel.unit))
        .collect();
    json!({ "core": core, "extra": extra, "native": native, "text": text, "note": note })
}

/// A game whose own files decide what it sends, so there is no fixed list.
fn own(core: &[&str], note: &str) -> Value {
    json!({ "core": core, "extra": [], "native": [], "text": [], "note": note })
}

fn catalogue() -> Value {
    use super::*;
    let mut games = serde_json::Map::new();
    for game in crate::telemetry::supported_games() {
        let value = match game.id.as_str() {
            "ats" | "ets2" => entry(scs_software::demo(), ""),
            "ac" => entry(assetto_corsa::demo(), "Values marked CSP need the KimDog Telemetry app for Custom Shaders Patch."),
            "ac-evo" => entry(assetto_corsa_evo::demo(), ""),
            "acc" => entry(assetto_corsa_competizione::demo(), ""),
            "ac-rally" => entry(assetto_corsa_rally::demo(), ""),
            "iracing" => own(
                &["speed", "rpm", "max_rpm", "gear", "throttle", "brake", "clutch"],
                "iRacing publishes its own list of values for each car. KimDog Controller shows up to 512 of them while you drive.",
            ),
            "raceroom" => entry(raceroom::demo(), ""),
            "fs19" | "fs22" | "fs25" => entry(
                farming::demo(),
                "Numbered tanks, parts, wheels and implements repeat for however many the vehicle has.",
            ),
            "rfactor1" | "automobilista" => entry(rfactor1::demo(), ""),
            "rfactor2" => entry(rfactor2::demo(), ""),
            "le-mans-ultimate" => entry(le_mans_ultimate::demo(), ""),
            "ams2" => entry(ams2::demo(), ""),
            "lfs" => entry(live_for_speed::demo(), ""),
            "carx-drift-racing-online" => entry(
                carx_drift_racing_online::demo(),
                "Any other number the CarX mod sends is shown too.",
            ),
            "beamng-drive" => entry(
                beamng_drive::demo(),
                "Wheel and engine values need the KimDog Controller BeamNG add-on; motion values need MotionSim.",
            ),
            "ea-sports-wrc" => own(
                &["speed", "rpm", "max_rpm", "gear", "throttle", "brake", "clutch", "steering"],
                "EA SPORTS WRC lists its values in its own telemetry files. KimDog Controller shows everything in the packet while you drive.",
            ),
            id if id.starts_with("f1-") => match f1::format(&game.name) {
                Some(format) => entry(f1::demo(format), ""),
                None => continue,
            },
            id if id.starts_with("forza-") => entry(forza::demo(&game.name), ""),
            id if id.starts_with("dirt-") => entry(dirt_rally_2::demo(), ""),
            other => panic!("no catalogue entry for {other}"),
        };
        games.insert(game.name, value);
    }
    Value::Object(games)
}

#[test]
fn the_catalogue_matches_what_the_readers_take() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../src/lib/telemetry-catalogue.json");
    let now = serde_json::to_string(&catalogue()).unwrap() + "\n";
    if std::env::var_os("KIMDOG_WRITE_CATALOGUE").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let saved = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        saved.trim_end() == now.trim_end(),
        "telemetry-catalogue.json is out of date; rerun with KIMDOG_WRITE_CATALOGUE=1"
    );
}
