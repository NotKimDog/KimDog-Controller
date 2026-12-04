mod american_truck_simulator;
mod assetto_corsa;
mod assetto_corsa_competizione;
mod assetto_corsa_evo;
mod assetto_corsa_rally;
mod assetto_shared;
pub(super) mod dirt_rally_2;
mod euro_truck_simulator_2;
mod f1_18;
mod f1_19;
mod f1_20;
mod f1_21;
mod f1_22;
mod f1_23;
mod f1_24;
mod f1_25;
mod farming_simulator_22;
mod farming_simulator_25;
mod iracing;
mod raceroom;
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
        farming_simulator_22::NAME => Some(farming_simulator_22::FEED),
        farming_simulator_25::NAME => Some(farming_simulator_25::FEED),
        _ => None,
    }
}

pub(super) fn is_farming(name: &str) -> bool {
    matches!(
        name,
        farming_simulator_22::NAME | farming_simulator_25::NAME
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
        "RaceRoom Racing Experience" => raceroom::read(),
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
