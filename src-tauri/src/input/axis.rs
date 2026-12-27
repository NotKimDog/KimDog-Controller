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
    /// Largest output change in percent per second. 0 is unlimited.
    pub rate_limit: u16,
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
        let travel = if self.invert { 1.0 - ratio } else { ratio };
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

/// Smoothing and rate limiting need the previous output.
#[cfg(any(windows, target_os = "linux", test))]
#[derive(Default)]
pub struct AxisFilter {
    pub(super) previous: Option<(String, f64)>,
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
            self.previous = None;
            return None;
        };
        let mut output = target;
        if let Some((source, previous)) = &self.previous {
            if source == &binding.source {
                if binding.smoothing_ms > 0 {
                    let tau = f64::from(binding.smoothing_ms) / 1000.0;
                    output = previous + (target - previous) * (1.0 - (-seconds / tau).exp());
                    // Let the pedal reach exactly 0% and 100%.
                    if (target - output).abs() < 0.002 {
                        output = target;
                    }
                }
                if binding.rate_limit > 0 {
                    let step = f64::from(binding.rate_limit) / 100.0 * seconds;
                    output = output.clamp(previous - step, previous + step);
                }
            }
        }
        self.previous = Some((binding.source.clone(), output));
        let ratio = ((f64::from(axis.raw) - f64::from(axis.min))
            / (f64::from(axis.max) - f64::from(axis.min)))
        .clamp(0.0, 1.0);
        Some(PedalSample {
            travel: if binding.invert { 1.0 - ratio } else { ratio },
            output,
        })
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualPedals {
    pub enabled: bool,
    pub axes: [VirtualAxis; 3],
}
