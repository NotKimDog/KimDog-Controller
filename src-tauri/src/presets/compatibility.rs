use crate::devices::{DeviceKind, DeviceSummary};
use crate::lighting::LightingProfile;
use crate::presets::Category;

pub fn model_key(model: &str) -> String {
    let value = model.trim().to_ascii_lowercase();
    let mut value = value
        .split_once(" # ")
        .map_or(value.as_str(), |(model, _)| model);
    // Collaborations can contain MOZA in the middle of the actual model name.
    let strip_brand = !value.starts_with("moza x ");
    if strip_brand {
        value = value
            .strip_prefix("moza racing ")
            .or_else(|| value.strip_prefix("moza "))
            .unwrap_or(value);
    }
    for suffix in [
        " wheel base",
        " wheelbase",
        " base",
        " steering wheel",
        " wheel",
        " pedals",
        " pedal",
        " digital dash",
    ] {
        if let Some(model) = value.strip_suffix(suffix) {
            value = model;
            break;
        }
    }
    value = value.strip_suffix(" black").unwrap_or(value);
    let key: String = value.chars().filter(char::is_ascii_alphanumeric).collect();
    match key.as_str() {
        "csp" => "srp".into(),
        "xrp" => "srplite".into(),
        "cm2" => "s09".into(),
        _ => key,
    }
}

pub fn category_kind(category: Category) -> Option<DeviceKind> {
    match category {
        Category::Wheelbase => Some(DeviceKind::Wheelbase),
        Category::SteeringWheel => Some(DeviceKind::Wheel),
        Category::Pedals => Some(DeviceKind::Pedals),
        Category::Meter => Some(DeviceKind::Meter),
        Category::FarmingControlPanel => Some(DeviceKind::FarmingControlPanel),
        Category::VibrationModule => Some(DeviceKind::VibrationModule),
        Category::Lighting => None,
    }
}

pub fn vendor_category(device_type: &str) -> Option<Category> {
    match device_type {
        "Motor" => Some(Category::Wheelbase),
        "Steering Wheel" => Some(Category::SteeringWheel),
        "Pedals" => Some(Category::Pedals),
        "Meter" => Some(Category::Meter),
        "Farming Control Panel" => Some(Category::FarmingControlPanel),
        "Vibration Module" => Some(Category::VibrationModule),
        _ => None,
    }
}

pub fn vendor_matches(device_type: &str, models: &[String], devices: &[DeviceSummary]) -> bool {
    let Some(kind) = vendor_category(device_type).and_then(category_kind) else {
        return false;
    };
    devices.iter().any(|device| {
        device.connected
            && device.kind == kind
            && device.manufacturer.eq_ignore_ascii_case("MOZA")
            && models
                .iter()
                .any(|model| model_key(model) == model_key(&device.model))
    })
}

pub fn matches(profile: &LightingProfile, devices: &[DeviceSummary]) -> bool {
    if let Some(preset) = &profile.moza {
        return vendor_matches(&preset.device_type, &preset.devices, devices)
            && profile
                .target_model
                .as_ref()
                .is_none_or(|model| target_matches(profile.category, model, devices));
    }
    if matches!(profile.id.as_str(), "default" | "race" | "night" | "off") {
        return true;
    }
    if let Some(model) = &profile.target_model {
        return target_matches(profile.category, model, devices);
    }
    category_kind(profile.category).is_none_or(|kind| {
        devices
            .iter()
            .any(|device| device.connected && device.kind == kind)
    })
}

fn target_matches(category: Category, model: &str, devices: &[DeviceSummary]) -> bool {
    category_kind(category).is_some_and(|kind| {
        devices.iter().any(|device| {
            device.connected && device.kind == kind && model_key(model) == model_key(&device.model)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(kind: DeviceKind, model: &str) -> DeviceSummary {
        DeviceSummary {
            id: model.into(),
            name: model.into(),
            model: model.into(),
            kind,
            manufacturer: "MOZA".into(),
            connected: true,
            firmware: None,
            port: None,
        }
    }

    #[test]
    fn matches_exact_models_and_keeps_device_categories_distinct() {
        let devices = [
            device(DeviceKind::Wheelbase, "MOZA R5 Base"),
            device(DeviceKind::Pedals, "MOZA CRP Pedals"),
        ];
        assert!(vendor_matches(
            "Motor",
            &["R5".into(), "R9".into()],
            &devices
        ));
        assert!(!vendor_matches(
            "Motor",
            &["R21".into(), "R5 Pro".into()],
            &devices
        ));
        assert!(vendor_matches("Pedals", &["CRP".into()], &devices));
        assert!(!vendor_matches("Pedals", &["CRP2".into()], &devices));
        assert!(!vendor_matches("Steering Wheel", &["R5".into()], &devices));
        assert!(!vendor_matches("Motor", &["R5".into()], &[]));
        assert_eq!(model_key("R5 Black # MOT-1"), model_key("MOZA R5 Base"));
        assert_eq!(
            model_key("MOZA x MotoGP"),
            model_key("MOZA x MotoGP Steering Wheel")
        );
    }
}
