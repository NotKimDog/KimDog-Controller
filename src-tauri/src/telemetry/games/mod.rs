//! One reader for each supported game, grouped by family.

pub(super) mod ams2;
pub(super) mod assetto;
// The farming readers are Windows-only, so the catalogue is checked there.
pub(super) mod carx_drift_racing_online;
#[cfg(all(test, windows))]
mod catalogue;
pub(super) mod codemasters;
pub(super) mod farming;
pub(super) mod forza;
mod iracing;
pub(super) mod outgauge;
pub(super) mod raceroom;
pub(super) mod rfactor;
pub(super) mod scs_software;

pub(super) use assetto::{
    assetto_corsa, assetto_corsa_competizione, assetto_corsa_evo, assetto_corsa_rally,
    assetto_modern,
};
pub(super) use codemasters::{
    dirt_rally_2, ea_sports_wrc, f1, f1_18, f1_19, f1_20, f1_21, f1_22, f1_23, f1_24, f1_25,
};
pub(super) use farming::{farming_simulator_19, farming_simulator_22, farming_simulator_25};
pub(super) use outgauge::{beamng_drive, live_for_speed};
pub(super) use rfactor::{le_mans_ultimate, rfactor1, rfactor2};
pub(super) use scs_software::{american_truck_simulator, euro_truck_simulator_2};

#[cfg(test)]
pub(super) use scs_software::decode_scs;

use super::Sample;

pub(super) const F1: &[(&str, f1::Format)] = &[
    f1_18::GAME,
    f1_19::GAME,
    f1_20::GAME,
    f1_21::GAME,
    f1_22::GAME,
    f1_23::GAME,
    f1_24::GAME,
    f1_25::GAME,
];

#[cfg(windows)]
pub(super) fn farming_feed(name: &str) -> Option<farming::Feed> {
    match name {
        farming_simulator_19::NAME => Some(farming_simulator_19::FEED),
        farming_simulator_22::NAME => Some(farming_simulator_22::FEED),
        farming_simulator_25::NAME => Some(farming_simulator_25::FEED),
        _ => None,
    }
}

pub(super) fn is_farming(name: &str) -> bool {
    matches!(
        name,
        farming_simulator_19::NAME | farming_simulator_22::NAME | farming_simulator_25::NAME
    )
}

pub(super) fn read_shared_memory(name: &str) -> Option<Sample> {
    match name {
        "American Truck Simulator" => american_truck_simulator::read(),
        "Euro Truck Simulator 2" => euro_truck_simulator_2::read(),
        "Assetto Corsa" => assetto_corsa::read(),
        "Assetto Corsa Competizione" => assetto_corsa_competizione::read(),
        "Assetto Corsa Evo" => assetto_corsa_evo::read(),
        "Assetto Corsa Rally" => assetto_corsa_rally::read(),
        "iRacing" => iracing::read(),
        ams2::NAME => ams2::read(),
        le_mans_ultimate::NAME => le_mans_ultimate::read(),
        "RaceRoom Racing Experience" => raceroom::read(),
        rfactor1::NAME | rfactor1::AUTOMOBILISTA => rfactor1::read(),
        rfactor2::NAME => rfactor2::read(),
        _ => None,
    }
}

pub(super) fn uses_shared_assetto_tags(name: &str) -> bool {
    matches!(
        name,
        "Assetto Corsa" | "Assetto Corsa Rally" | "Assetto Corsa Competizione"
    )
}

pub(super) fn reset_iracing() {
    iracing::reset();
}
