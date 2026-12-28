//! Everything known about one device, for the Device Manager's details view.

use crate::devices::{firmware, DeviceKind, DeviceSummary};
use crate::state::AppState;
use serde::Serialize;

#[derive(Serialize)]
pub struct Usb {
    vendor: u16,
    product: u16,
    serial_number: Option<String>,
}

#[derive(Serialize)]
pub struct Details {
    hardware: Option<String>,
    usb: Option<Usb>,
    /// The base this plugs into, for gear with no USB port of its own.
    through: Option<String>,
    /// The game controller whose inputs belong to this device.
    controller: Option<String>,
}

impl Details {
    pub(crate) fn usb_ids(&self) -> Option<(u16, u16)> {
        self.usb.as_ref().map(|usb| (usb.vendor, usb.product))
    }

    pub(crate) fn hardware_code(&self) -> Option<&str> {
        self.hardware.as_deref()
    }
}

#[derive(Serialize)]
pub struct Axis {
    name: String,
    /// 'x', 'y' or 'z' when the controller says which axis this is.
    axis: Option<char>,
    percent: f64,
    raw: i32,
}

#[derive(Serialize)]
pub struct Inputs {
    buttons: usize,
    held: Vec<usize>,
    axes: Vec<Axis>,
}

fn serial_usb(port: &str) -> Option<Usb> {
    serialport::available_ports()
        .ok()?
        .into_iter()
        .find(|found| found.port_name == port)
        .and_then(|found| match found.port_type {
            serialport::SerialPortType::UsbPort(info) => Some(Usb {
                vendor: info.vid,
                product: info.pid,
                serial_number: info.serial_number,
            }),
            _ => None,
        })
}

/// `devices` is the list as the Device Manager shows it.
pub fn details(state: &AppState, devices: &[DeviceSummary], id: &str) -> Option<Details> {
    let device = devices.iter().find(|device| device.id == id)?;
    // Gear on a MOZA base is reached through the base's own USB connection.
    let base = (device.port.is_none() && device.manufacturer == "MOZA")
        .then(|| {
            devices
                .iter()
                .find(|other| other.kind == DeviceKind::Wheelbase && other.manufacturer == "MOZA")
        })
        .flatten();
    let mut usb = device
        .port
        .as_deref()
        .or_else(|| base.and_then(|base| base.port.as_deref()))
        .and_then(serial_usb);
    let input = state.input.read();
    // Racing gear from other makers is listed under its controller's own id.
    let controller = match device.id.strip_prefix("game:") {
        Some(game) => {
            let game = game.trim_end_matches(":pedals");
            Some(game.trim_matches(['{', '}']).to_ascii_lowercase())
        }
        None => usb.as_ref().and_then(|usb| {
            input
                .view
                .devices
                .iter()
                .find(|found| input.usb.get(&found.id) == Some(&(usb.vendor, usb.product)))
                .map(|found| found.id.clone())
        }),
    };
    if usb.is_none() {
        usb = controller
            .as_ref()
            .and_then(|id| input.usb.get(id))
            .map(|&(vendor, product)| Usb {
                vendor,
                product,
                serial_number: None,
            });
    }
    let hardware = firmware::code_key(device)
        .and_then(|key| state.firmware.read().get(&format!("{key}/hw")).cloned());
    Some(Details {
        hardware,
        usb,
        through: base.map(|base| base.name.clone()),
        controller,
    })
}

pub fn inputs(state: &AppState, controller: &str) -> Option<Inputs> {
    let input = state.input.read();
    let device = input
        .view
        .devices
        .iter()
        .find(|device| device.id == controller)?;
    let mut held: Vec<usize> = input
        .held
        .iter()
        .filter(|(id, _)| id == controller)
        .map(|&(_, button)| button)
        .collect();
    held.sort_unstable();
    let axes = input
        .view
        .axes
        .iter()
        .filter(|axis| axis.device_id == controller && axis.max > axis.min)
        .map(|axis| Axis {
            name: axis.name.clone(),
            axis: axis.standard_axis,
            percent: ((f64::from(axis.raw) - f64::from(axis.min))
                / (f64::from(axis.max) - f64::from(axis.min)))
            .clamp(0.0, 1.0)
                * 100.0,
            raw: axis.raw,
        })
        .collect();
    Some(Inputs {
        buttons: device.button_count,
        held,
        axes,
    })
}
