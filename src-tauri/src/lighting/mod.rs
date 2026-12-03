use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightingStatus {
    pub engine_ready: bool,
    pub active_profile: Option<String>,
    pub wheel_leds_active: bool,
    pub ambient_active: bool,
    pub fps: u32,
    pub zones: Vec<LedZone>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedZone {
    pub id: String,
    pub name: String,
    pub index_start: u8,
    pub index_end: u8,
    pub colour: String,
    pub effect: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct LightingProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rpm_enabled: bool,
    pub flags_enabled: bool,
    pub brightness: u8,
    #[serde(default = "default_colour")]
    pub colour: String,
    #[serde(default)]
    pub games: Vec<String>,
    #[serde(default)]
    pub category: crate::presets::Category,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic_import: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgb_settings: Option<crate::rgb::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_rgb: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheelbase: Option<crate::wheelbase::Values>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<AmbientSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moza: Option<crate::moza_presets::MozaPreset>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmbientEffect {
    Standby,
    Solid,
    Off,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct AmbientSettings {
    pub enabled: bool,
    pub effect: AmbientEffect,
}

impl LightingStatus {
    pub fn default_status() -> Self {
        Self {
            engine_ready: true,
            active_profile: Some("default".into()),
            wheel_leds_active: false,
            ambient_active: false,
            fps: 60,
            zones: default_zones(),
        }
    }
}

fn default_zones() -> Vec<LedZone> {
    vec![
        LedZone {
            id: "rpm".into(),
            name: "RPM strip".into(),
            index_start: 0,
            index_end: 6,
            colour: "#22c55e".into(),
            effect: "rpm".into(),
        },
        LedZone {
            id: "flags".into(),
            name: "Flag indicators".into(),
            index_start: 7,
            index_end: 9,
            colour: "#3b82f6".into(),
            effect: "flags".into(),
        },
    ]
}

pub fn default_profiles() -> Vec<LightingProfile> {
    vec![
        LightingProfile {
            id: "default".into(),
            name: "Default".into(),
            description: "RPM + flags, balanced brightness".into(),
            rpm_enabled: true,
            flags_enabled: true,
            colour: default_colour(),
            games: Vec::new(),
            category: crate::presets::Category::SteeringWheel,
            automatic_import: false,
            target_model: None,
            rgb_settings: None,
            legacy_rgb: None,
            wheelbase: None,
            ambient: None,
            moza: None,
            brightness: 80,
        },
        LightingProfile {
            id: "race".into(),
            name: "Race".into(),
            description: "Aggressive RPM colours, flags on".into(),
            rpm_enabled: true,
            flags_enabled: true,
            colour: default_colour(),
            games: Vec::new(),
            category: crate::presets::Category::SteeringWheel,
            automatic_import: false,
            target_model: None,
            rgb_settings: None,
            legacy_rgb: None,
            wheelbase: None,
            ambient: None,
            moza: None,
            brightness: 100,
        },
        LightingProfile {
            id: "night".into(),
            name: "Night".into(),
            description: "Lower brightness, softer colours".into(),
            rpm_enabled: true,
            flags_enabled: false,
            colour: default_colour(),
            games: Vec::new(),
            category: crate::presets::Category::SteeringWheel,
            automatic_import: false,
            target_model: None,
            rgb_settings: None,
            legacy_rgb: None,
            wheelbase: None,
            ambient: None,
            moza: None,
            brightness: 40,
        },
        LightingProfile {
            id: "off".into(),
            name: "Off".into(),
            description: "All wheel LEDs disabled".into(),
            rpm_enabled: false,
            flags_enabled: false,
            colour: default_colour(),
            games: Vec::new(),
            category: crate::presets::Category::SteeringWheel,
            automatic_import: false,
            target_model: None,
            rgb_settings: None,
            legacy_rgb: None,
            wheelbase: None,
            ambient: None,
            moza: None,
            brightness: 0,
        },
    ]
}

/// Simple RPM colour ramp (green → yellow → red) for preview / future live data.
pub fn rpm_colour(rpm: u32, redline: u32) -> (u8, u8, u8) {
    if redline == 0 {
        return (0, 180, 80);
    }
    let t = (rpm as f32 / redline as f32).clamp(0.0, 1.0);
    if t < 0.6 {
        let local = t / 0.6;
        let r = (local * 200.0) as u8;
        let g = 180 + (local * 40.0) as u8;
        (r, g.min(220), 40)
    } else if t < 0.85 {
        let local = (t - 0.6) / 0.25;
        let r = 200 + (local * 55.0) as u8;
        let g = 220 - (local * 180.0) as u8;
        (r.min(255), g.max(40), 20)
    } else {
        (255, 30, 30)
    }
}

fn default_colour() -> String {
    "#22c55e".into()
}

pub fn parse_colour(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    Some(((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}

pub fn preview_colours(profile: &LightingProfile, zones: &[LedZone]) -> Vec<LedZone> {
    let dim = |colour: &str, enabled: bool| {
        let rgb = parse_colour(colour).unwrap_or_default();
        let level = if enabled {
            u16::from(profile.brightness)
        } else {
            0
        };
        let scale = |channel| (u16::from(channel) * level / 100) as u8;
        format!(
            "#{:02x}{:02x}{:02x}",
            scale(rgb.0),
            scale(rgb.1),
            scale(rgb.2)
        )
    };
    zones
        .iter()
        .cloned()
        .map(|mut zone| {
            zone.colour = if zone.id == "rpm" {
                dim(&profile.colour, profile.rpm_enabled)
            } else {
                dim(&zone.colour, profile.flags_enabled)
            };
            zone
        })
        .collect()
}
