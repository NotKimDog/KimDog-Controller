pub mod protocol;

use protocol::led_packet;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSummary {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub connected: bool,
    pub manufacturer: String,
    pub model: String,
    pub firmware: Option<String>,
    pub port: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Wheelbase,
    Wheel,
    Pedals,
    Shifter,
    Handbrake,
    Stalks,
    Meter,
    FarmingControlPanel,
    VibrationModule,
    AmbientController,
    SerialPort,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedState {
    pub index: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Discover devices currently present on the machine.
/// Matches the C# app approach: only report what is actually found, no product catalogue.
pub fn scan_devices() -> Vec<DeviceSummary> {
    let mut devices = Vec::new();

    // Serial ports (Moza LED / control links appear here when connected)
    match serialport::available_ports() {
        Ok(ports) => {
            for p in ports {
                let port_name = p.port_name.clone();
                let (manufacturer, model, kind) = match &p.port_type {
                    serialport::SerialPortType::UsbPort(info) => {
                        let mfr = info.manufacturer.as_deref().unwrap_or("USB");
                        let prod = info.product.as_deref().unwrap_or("Serial device");
                        if info.vid == 0x346e {
                            let (model, kind) = moza_identity(info.pid, prod);
                            ("MOZA".into(), model.into(), kind)
                        } else {
                            (mfr.into(), prod.into(), classify_usb(mfr, prod))
                        }
                    }
                    serialport::SerialPortType::PciPort => {
                        ("PCI".into(), "Serial port".into(), DeviceKind::SerialPort)
                    }
                    serialport::SerialPortType::BluetoothPort => (
                        "Bluetooth".into(),
                        "Serial port".into(),
                        DeviceKind::SerialPort,
                    ),
                    serialport::SerialPortType::Unknown => (
                        "Unknown".into(),
                        "Serial port".into(),
                        DeviceKind::SerialPort,
                    ),
                };

                devices.push(DeviceSummary {
                    id: format!("serial:{}", port_name),
                    name: if model != "Serial device" && model != "Serial port" {
                        format!("{} ({})", model, port_name)
                    } else {
                        port_name.clone()
                    },
                    kind,
                    connected: true,
                    manufacturer,
                    model,
                    firmware: None,
                    port: Some(port_name),
                });
            }
        }
        Err(e) => {
            tracing::warn!("serial port scan failed: {e}");
        }
    }

    devices
}

fn moza_identity(pid: u16, product: &str) -> (&str, DeviceKind) {
    match pid {
        0x0004 => ("MOZA R5 Base", DeviceKind::Wheelbase),
        0x0001 => ("MOZA CRP Pedals", DeviceKind::Pedals),
        0x001e => ("MOZA HGP Shifter", DeviceKind::Shifter),
        0x001f => ("MOZA HBP Handbrake", DeviceKind::Handbrake),
        0x0024 => ("MOZA Multi-function Stalks", DeviceKind::Stalks),
        _ if product == "Serial device" || product.eq_ignore_ascii_case("USB Serial Device") => {
            ("MOZA USB device", DeviceKind::Other)
        }
        _ => (product, classify_usb("MOZA", product)),
    }
}

fn classify_usb(manufacturer: &str, product: &str) -> DeviceKind {
    let blob = format!("{} {}", manufacturer, product).to_lowercase();
    if blob.contains("moza") {
        let model = crate::preset_compatibility::model_key(product);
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
                "crp"
                    | "crp2"
                    | "srp"
                    | "srp2"
                    | "srplite"
                    | "srplite2"
                    | "mbooster"
                    | "mboosterultra"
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
    } else {
        DeviceKind::SerialPort
    }
}

/// Build wire bytes for LED indices 0..=9 (Moza CS V2 style packets).
pub fn build_led_frame(leds: &[LedState]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(12 * 10);
    let mut map: HashMap<u8, (u8, u8, u8)> = HashMap::new();
    for led in leds {
        if led.index <= 9 {
            map.insert(led.index, (led.r, led.g, led.b));
        }
    }
    for i in 0u8..=9 {
        let (r, g, b) = map.get(&i).copied().unwrap_or((0, 0, 0));
        if let Ok(pkt) = led_packet(i, r, g, b) {
            frame.extend_from_slice(&pkt);
        }
    }
    frame
}

pub fn solid_colour_frame(r: u8, g: u8, b: u8) -> Vec<u8> {
    let leds: Vec<LedState> = (0..=9).map(|i| LedState { index: i, r, g, b }).collect();
    build_led_frame(&leds)
}
