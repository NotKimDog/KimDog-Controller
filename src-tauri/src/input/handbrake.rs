//! The handbrake.

use super::*;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandbrakeMode {
    #[default]
    Axis,
    Button,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Handbrake {
    pub enabled: bool,
    pub source: String,
    pub invert: bool,
    pub mode: HandbrakeMode,
    pub virtual_axis: usize,
    pub virtual_button: u8,
    pub threshold: u8,
}

impl Default for Handbrake {
    fn default() -> Self {
        Self {
            enabled: false,
            source: String::new(),
            invert: false,
            mode: HandbrakeMode::Axis,
            virtual_axis: 0,
            virtual_button: 1,
            threshold: 50,
        }
    }
}

impl Handbrake {
    #[cfg(any(windows, target_os = "linux", test))]
    pub(super) fn button_pressed(&self, travel: Option<f64>, was_pressed: bool) -> bool {
        let threshold = f64::from(self.threshold) / 100.;
        let release = f64::from(self.threshold.saturating_sub(5)) / 100.;
        travel.is_some_and(|value| {
            if was_pressed {
                value > release
            } else {
                value >= threshold
            }
        })
    }
}
