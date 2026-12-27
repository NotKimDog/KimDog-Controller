//! The shifter, and the blip on a downshift.

use super::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shifter {
    pub enabled: bool,
    pub device: String,
    pub device_name: String,
    pub source_buttons: [u8; 8],
    pub output_buttons: [u8; 8],
    /// Raises the vJoy throttle for a moment on a downshift.
    pub blip: bool,
    pub blip_percent: u8,
    pub blip_ms: u16,
}

/// Watches the H-pattern for downshifts.
#[derive(Default)]
pub(super) struct Blip {
    pub(super) last_gear: Option<usize>,
    pub(super) until: Option<Instant>,
}

impl Blip {
    /// The throttle to hold, from 0 to 1, while a blip is running. Gear 0 is
    /// reverse, and neutral between two gears is passed over.
    pub(super) fn step(
        &mut self,
        gear: Option<usize>,
        shifter: &Shifter,
        now: Instant,
    ) -> Option<f64> {
        if let Some(gear) = gear {
            let down_one = self.last_gear == Some(gear + 1) && gear >= 1;
            if shifter.blip && down_one {
                self.until = Some(now + Duration::from_millis(shifter.blip_ms.min(1000).into()));
            }
            self.last_gear = Some(gear);
        }
        self.until
            .filter(|&until| shifter.blip && now < until)
            .map(|_| f64::from(shifter.blip_percent.min(100)) / 100.)
    }
}

impl Shifter {
    pub(super) fn validate(&self) -> Result<(), String> {
        let mut physical = std::collections::BTreeSet::new();
        let mut virtual_buttons = std::collections::BTreeSet::new();
        for (source, output) in self.source_buttons.into_iter().zip(self.output_buttons) {
            if source > 128 || output > 128 {
                return Err("Use button numbers 1–128 or 0 for unassigned.".into());
            }
            if source > 0
                && output > 0
                && (!physical.insert(source) || !virtual_buttons.insert(output))
            {
                return Err("Each gear needs a different physical and vJoy button.".into());
            }
        }
        if self.enabled && (self.device.is_empty() || physical.is_empty()) {
            return Err(
                "Select a shifter and assign at least one gear before enabling vJoy.".into(),
            );
        }
        Ok(())
    }
}
