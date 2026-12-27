//! MOZA gear: found by its serial ports and USB vendor number.

pub mod bluetooth;
pub mod firmware;
pub mod pithouse;
pub mod protocol;
pub mod settings;

use crate::devices::DeviceKind;

pub const VENDOR: u16 = 0x346e;

/// Model and kind from the USB product number, or failing that the name.
pub fn identity(pid: u16, product: &str) -> (&str, DeviceKind) {
    match pid {
        // Wheelbases (V1 = 0x000x, V2 = 0x001x). The base reports as a generic
        // "USB Serial Device", so the PID is the only way to tell models apart.
        0x0002 => ("MOZA R9 Base", DeviceKind::Wheelbase),
        0x0004 => ("MOZA R5 Base", DeviceKind::Wheelbase),
        0x0005 => ("MOZA R3 Base", DeviceKind::Wheelbase),
        0x0006 => ("MOZA R12 Base", DeviceKind::Wheelbase),
        0x0012 => ("MOZA R9 Base", DeviceKind::Wheelbase),
        0x0014 => ("MOZA R5 Base", DeviceKind::Wheelbase),
        0x0015 => ("MOZA R3 Base", DeviceKind::Wheelbase),
        0x0016 => ("MOZA R12 Base", DeviceKind::Wheelbase),
        0x0001 => ("MOZA CRP Pedals", DeviceKind::Pedals),
        0x001e => ("MOZA HGP Shifter", DeviceKind::Shifter),
        0x001f => ("MOZA HBP Handbrake", DeviceKind::Handbrake),
        0x0024 => ("MOZA Multi-function Stalks", DeviceKind::Stalks),
        _ if product == "Serial device" || product.eq_ignore_ascii_case("USB Serial Device") => {
            ("MOZA USB device", DeviceKind::Other)
        }
        _ => (product, classify("MOZA", product)),
    }
}

/// What a MOZA device is, going by its name.
pub fn classify(manufacturer: &str, product: &str) -> DeviceKind {
    let blob = format!("{} {}", manufacturer, product).to_lowercase();
    let model = crate::presets::compatibility::model_key(product);
    if blob.contains("farming control panel") {
        DeviceKind::FarmingControlPanel
    } else if blob.contains("vibration module") || model == "phf" {
        DeviceKind::VibrationModule
    } else if blob.contains("meter") || blob.contains("dash") || model == "s09" {
        DeviceKind::Meter
    } else if blob.contains("base")
        || matches!(
            model.as_str(),
            "r3" | "r5"
                | "r5pro"
                | "r5spro"
                | "r9"
                | "r9pro"
                | "r12"
                | "r12pro"
                | "r16"
                | "r16ultra"
                | "r16sultra"
                | "r21"
                | "r21ultra"
                | "r25ultratruetorque"
        )
    {
        DeviceKind::Wheelbase
    } else if blob.contains("stalk") {
        DeviceKind::Stalks
    } else if blob.contains("pedal")
        || matches!(
            model.as_str(),
            "crp" | "crp2" | "srp" | "srp2" | "srplite" | "srplite2" | "mbooster" | "mboosterultra"
        )
    {
        DeviceKind::Pedals
    } else if blob.contains("shifter") || blob.contains("h-pattern") {
        DeviceKind::Shifter
    } else if blob.contains("handbrake") {
        DeviceKind::Handbrake
    } else if blob.contains("wheel")
        || matches!(
            model.as_str(),
            "cs" | "csv2"
                | "cspro"
                | "es"
                | "espro"
                | "esproforplaystation"
                | "esx"
                | "fsr"
                | "fsrv2"
                | "gs"
                | "gsv2"
                | "ks"
                | "ksv2"
                | "kspro"
                | "rsv2"
                | "tsw"
                | "visiongs"
                | "w23"
        )
    {
        DeviceKind::Wheel
    } else {
        DeviceKind::Other
    }
}
