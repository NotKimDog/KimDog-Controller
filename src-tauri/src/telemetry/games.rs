mod american_truck_simulator;
pub(super) mod ams2;
mod assetto_corsa;
mod assetto_corsa_competizione;
mod assetto_corsa_evo;
mod assetto_corsa_rally;
mod assetto_modern;
mod assetto_shared;
pub(super) mod beamng_drive;
pub(super) mod carx_drift_racing_online;
pub(super) mod dirt_rally_2;
pub(super) mod ea_sports_wrc;
mod euro_truck_simulator_2;
mod f1_18;
mod f1_19;
mod f1_20;
mod f1_21;
mod f1_22;
mod f1_23;
mod f1_24;
mod f1_25;
mod farming_simulator_19;
mod farming_simulator_22;
mod farming_simulator_25;
pub(super) mod forza;
mod forza_horizon_4;
mod forza_horizon_5;
mod forza_horizon_6;
mod forza_motorsport;
mod iracing;
pub(super) mod le_mans_ultimate;
pub(super) mod live_for_speed;
mod outgauge;
pub(super) mod raceroom;
pub(super) mod rfactor1;
pub(super) mod rfactor2;
mod scs;

#[cfg(test)]
pub(super) use scs::decode_scs;

use super::Sample;

pub(super) const F1: &[(&str, super::f1::Format)] = &[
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
pub(super) fn farming_feed(name: &str) -> Option<super::farming::Feed> {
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
