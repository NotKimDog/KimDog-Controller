pub mod battery;
mod brands;
mod common;
pub mod pedal_bases;
pub mod peripherals;
pub mod portable;

pub use brands::moza::{bluetooth, firmware, protocol, settings};
pub use brands::{logitech, moza, thrustmaster};
#[cfg(windows)]
use common::usb_names;
pub use common::{details, racing, wheels};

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

    #[cfg(windows)]
    let reported = usb_names::by_port();
    #[cfg(not(windows))]
    let reported = HashMap::<String, String>::new();

    // Serial ports (Moza LED / control links appear here when connected)
    match serialport::available_ports() {
        Ok(ports) => {
            for p in ports {
                let port_name = p.port_name.clone();
                let (manufacturer, model, kind) = match &p.port_type {
                    serialport::SerialPortType::UsbPort(info) => {
                        let mfr = info.manufacturer.as_deref().unwrap_or("USB");
                        let prod =
                            reported
                                .get(&port_name)
                                .map(String::as_str)
                                .unwrap_or_else(|| {
                                    without_port(info.product.as_deref().unwrap_or("Serial device"))
                                });
                        if info.vid == moza::VENDOR {
                            tracing::debug!(
                                "MOZA serial device {port_name}: pid=0x{:04x} product={prod:?}",
                                info.pid
                            );
                            let (model, kind) = moza::identity(info.pid, prod);
                            ("MOZA".into(), model.into(), kind)
                        } else {
                            let kind = if prod.eq_ignore_ascii_case("Shift Knob") {
                                DeviceKind::Shifter
                            } else {
                                other_kind(mfr, prod)
                            };
                            // Windows names itself as the maker of generic devices.
                            let maker = match (info.vid, mfr) {
                                (0x2341, _) => "Arduino LLC",
                                (_, "Microsoft") => "USB",
                                _ => mfr,
                            };
                            (maker.to_owned(), prod.to_owned(), kind)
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

                // Built-in motherboard ports with nothing named behind them.
                if model == "Serial port" {
                    continue;
                }

                devices.push(DeviceSummary {
                    id: format!("serial:{}", port_name),
                    name: model.clone(),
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

    pedal_bases::apply(&mut devices);
    devices
}

/// Drops the " (COM4)" Windows puts after a device's name.
fn without_port(name: &str) -> &str {
    match name.rsplit_once(" (COM") {
        Some((start, end)) if end.ends_with(')') => start,
        _ => name,
    }
}

/// A serial device from some other maker, which may still carry MOZA's name.
fn other_kind(manufacturer: &str, product: &str) -> DeviceKind {
    let blob = format!("{manufacturer} {product}").to_lowercase();
    if blob.contains("moza") {
        moza::classify(manufacturer, product)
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
