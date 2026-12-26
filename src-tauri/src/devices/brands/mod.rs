//! Sim gear from other makers, told apart by its USB numbers. These are
//! recognised only: listed, drawn and read, with no settings to change.
//!
//! Each maker's numbers are in its own file. They come from the Linux kernel's HID list, JacKeTUs' simracing-hwdb
//! and linux-steering-wheels, and the hid-fanatecff and simagic-ff drivers.
//! Add a product only with a published number for it.

mod ascher;
mod asetek;
mod cammus;
mod conspit;
mod cube_controls;
mod fanatec;
mod ffbeast;
mod gomez;
mod heusinkveld;
mod hori;
mod leo_bodnar;
mod lite_star;
pub mod logitech;
mod mmos;
pub mod moza;
mod oddor;
mod openffboard;
mod pxn;
mod shh;
mod sim_lab;
mod simagic;
mod simgrade;
mod simjack;
mod simnet;
mod simruito;
mod simsonn;
mod simtrecs;
mod simucube;
mod simxperience;
pub mod thrustmaster;
mod turtle_beach;
mod vnm;
mod vrs;

use crate::devices::DeviceKind;

use DeviceKind::{Handbrake, Pedals, Shifter, Wheelbase};

/// One maker's gear. Each maker has its own file.
pub struct Maker {
    pub name: &'static str,
    /// A vendor number no one else uses, so a product missing from the list
    /// can still be placed by its name.
    pub own_vendor: Option<u16>,
    /// `(vendor, product, model, kind)`.
    pub products: &'static [(u16, u16, &'static str, DeviceKind)],
}

const MAKERS: &[Maker] = &[
    ascher::MAKER,
    asetek::MAKER,
    cammus::MAKER,
    conspit::MAKER,
    cube_controls::MAKER,
    fanatec::MAKER,
    ffbeast::MAKER,
    gomez::MAKER,
    heusinkveld::MAKER,
    hori::MAKER,
    leo_bodnar::MAKER,
    lite_star::MAKER,
    mmos::MAKER,
    oddor::MAKER,
    openffboard::MAKER,
    pxn::MAKER,
    shh::MAKER,
    sim_lab::MAKER,
    simagic::MAKER,
    simgrade::MAKER,
    simjack::MAKER,
    simnet::MAKER,
    simruito::MAKER,
    simsonn::MAKER,
    simtrecs::MAKER,
    simucube::MAKER,
    simxperience::MAKER,
    turtle_beach::MAKER,
    vnm::MAKER,
    vrs::MAKER,
];

fn kind_by_name(name: &str, driving: bool) -> Option<DeviceKind> {
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if has(&["pedal"]) {
        Some(Pedals)
    } else if has(&["shifter"]) {
        Some(Shifter)
    } else if has(&["handbrake"]) {
        Some(Handbrake)
    } else if driving || has(&["wheel"]) {
        Some(Wheelbase)
    } else {
        None
    }
}

/// The maker, full model name and kind of a game controller, if it is known.
/// `name` is what Windows calls it.
pub fn find(
    vendor: u16,
    product: u16,
    name: &str,
    driving: bool,
) -> Option<(&'static str, String, DeviceKind)> {
    let listed = MAKERS.iter().find_map(|maker| {
        maker
            .products
            .iter()
            .find(|entry| entry.0 == vendor && entry.1 == product)
            .map(|(_, _, model, kind)| {
                (maker.name, format!("{} {model}", maker.name), kind.clone())
            })
    });
    if listed.is_some() {
        return listed;
    }
    // An unlisted product is placed by its name, if the vendor number or the
    // name itself says whose it is.
    let lower = name.to_ascii_lowercase();
    let maker = MAKERS
        .iter()
        .find(|maker| maker.own_vendor == Some(vendor))
        .or_else(|| {
            MAKERS
                .iter()
                .find(|maker| lower.starts_with(&format!("{} ", maker.name.to_ascii_lowercase())))
        })?
        .name;
    let kind = kind_by_name(&lower, driving)?;
    let model = if lower.starts_with(&maker.to_ascii_lowercase()) {
        format!("{maker}{}", &name[maker.len()..])
    } else {
        format!("{maker} {name}")
    };
    Some((maker, model, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_product_is_listed_once() {
        let mut seen = std::collections::HashSet::new();
        for &(vendor, product, ..) in MAKERS.iter().flat_map(|maker| maker.products) {
            assert!(seen.insert((vendor, product)), "{vendor:04x}:{product:04x}");
        }
    }

    #[test]
    fn a_shared_vendor_number_needs_the_exact_product() {
        let found = find(0x0483, 0xa355, "DirectForce", true).unwrap();
        assert_eq!(found.1, "VRS DirectForce Pro");
        assert!(find(0x0483, 0x5740, "STM32 Wheel", true).is_none());
    }

    #[test]
    fn a_name_is_enough_without_a_number() {
        let found = find(0x1234, 0x0001, "Cube Controls Wheel", false).unwrap();
        assert_eq!(
            found,
            ("Cube Controls", "Cube Controls Wheel".into(), Wheelbase)
        );
        assert!(find(0x1234, 0x0001, "Hori Gamepad", false).is_none());
    }

    #[test]
    fn a_sim_makers_new_product_is_placed_by_name() {
        let found = find(0x0eb7, 0xffff, "FANATEC New Pedals", false).unwrap();
        assert_eq!(found, ("Fanatec", "Fanatec New Pedals".into(), Pedals));
        assert!(find(0x0eb7, 0xffff, "Fanatec Gadget", false).is_none());
    }
}
