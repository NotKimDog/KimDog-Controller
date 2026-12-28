//! Pedal axes and their filtering.

use super::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualAxis {
    pub source: String,
    pub invert: bool,
    pub deadzone_percent: u8,
    /// -100..=100. Positive is gentler at the start of travel, 0 is linear.
    pub curve: i8,
    pub smoothing_ms: u16,
    /// Where this pedal's travel was found to start and end, in thousandths of
    /// the axis. An end of 0 means it has not been calibrated here.
    pub low: u16,
    pub high: u16,
}

#[cfg(any(windows, target_os = "linux", test))]
impl VirtualAxis {
    pub(super) fn output_fraction(&self, axis: &Axis) -> Option<f64> {
        if axis.min >= axis.max {
            return None;
        }
        let ratio = ((f64::from(axis.raw) - f64::from(axis.min))
            / (f64::from(axis.max) - f64::from(axis.min)))
        .clamp(0.0, 1.0);
        let mut travel = if self.invert { 1.0 - ratio } else { ratio };
        if self.high > self.low {
            let (low, high) = (f64::from(self.low) / 1000.0, f64::from(self.high) / 1000.0);
            travel = ((travel - low) / (high - low)).clamp(0.0, 1.0);
        }
        let deadzone = f64::from(self.deadzone_percent) / 100.0;
        let live = if travel <= deadzone {
            0.0
        } else {
            (travel - deadzone) / (1.0 - deadzone)
        };
        Some(if self.curve == 0 {
            live
        } else {
            live.powf(2_f64.powf(f64::from(self.curve) / 50.0))
        })
    }
}

/// What one pedal reads and what is actually sent after filtering.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct PedalSample {
    /// Physical travel after inversion only.
    pub travel: f64,
    /// Value sent to the virtual controller.
    pub output: f64,
}

/// A pedal that misses a reading for no longer than this keeps its last value, so
/// one bad read does not drop the throttle to nothing and back.
#[cfg(any(windows, target_os = "linux", test))]
const HOLD_SECONDS: f64 = 0.1;

/// Smoothing needs the previous output.
#[cfg(any(windows, target_os = "linux", test))]
#[derive(Default)]
pub struct AxisFilter {
    pub(super) previous: Option<(String, f64)>,
    /// The last good reading and for how long there has been none since.
    held: Option<(String, PedalSample, f64)>,
}

#[cfg(any(windows, target_os = "linux", test))]
impl AxisFilter {
    pub fn step(
        &mut self,
        binding: &VirtualAxis,
        axes: &[Axis],
        seconds: f64,
    ) -> Option<PedalSample> {
        let reading = axes
            .iter()
            .find(|axis| axis.id == binding.source)
            .and_then(|axis| Some((axis, binding.output_fraction(axis)?)));
        let Some((axis, target)) = reading else {
            if let Some((source, sample, missed)) = &mut self.held {
                *missed += seconds;
                if source == &binding.source && *missed <= HOLD_SECONDS {
                    return Some(*sample);
                }
            }
            self.previous = None;
            self.held = None;
            return None;
        };
        let mut output = target;
        if let Some((source, previous)) = &self.previous {
            if source == &binding.source && binding.smoothing_ms > 0 {
                let tau = f64::from(binding.smoothing_ms) / 1000.0;
                output = previous + (target - previous) * (1.0 - (-seconds / tau).exp());
                // Let the pedal reach exactly 0% and 100%.
                if (target - output).abs() < 0.002 {
                    output = target;
                }
            }
        }
        self.previous = Some((binding.source.clone(), output));
        let ratio = ((f64::from(axis.raw) - f64::from(axis.min))
            / (f64::from(axis.max) - f64::from(axis.min)))
        .clamp(0.0, 1.0);
        let sample = PedalSample {
            travel: if binding.invert { 1.0 - ratio } else { ratio },
            output,
        };
        self.held = Some((binding.source.clone(), sample, 0.0));
        Some(sample)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualPedals {
    pub enabled: bool,
    pub axes: [VirtualAxis; 3],
}
