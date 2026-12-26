//! Watches the assigned physical axes for hardware faults.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A jump this large between two close samples is suspicious...
const SPIKE_JUMP: f64 = 0.40;
const SPIKE_SAMPLE_GAP: Duration = Duration::from_millis(60);
/// ...if the axis also returns to where it was this quickly.
const SPIKE_RETURN: Duration = Duration::from_millis(100);
const SPIKE_RETURN_TOLERANCE: f64 = 0.10;
const SPIKE_SHOWN: Duration = Duration::from_secs(10);
/// A part-pressed axis that does not change by a single count for this long.
const STUCK_AFTER: Duration = Duration::from_secs(20);
const STUCK_RANGE: std::ops::Range<f64> = 0.10..0.97;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Alert {
    pub control: &'static str,
    pub kind: &'static str,
    pub message: String,
}

/// A control name, its source axis id and the current (travel, raw) reading.
pub type Input<'a> = (&'static str, &'a str, Option<(f64, i32)>);

struct Track {
    travel: f64,
    raw: i32,
    seen: Instant,
    unchanged_since: Instant,
    missing: bool,
    jump: Option<(f64, Instant)>,
    spiked: Option<Instant>,
}

#[derive(Default)]
pub struct Monitor {
    tracks: HashMap<(&'static str, String), Track>,
}

impl Monitor {
    /// `inputs` holds every assigned control as (name, source id, reading),
    /// where the reading is (travel 0..=1, raw value) or `None` when the axis
    /// is not currently reported.
    pub fn observe(&mut self, inputs: &[Input<'_>], now: Instant) -> Vec<Alert> {
        self.tracks.retain(|(control, source), _| {
            inputs
                .iter()
                .any(|input| input.0 == *control && input.1 == source)
        });
        let mut alerts = Vec::new();
        for &(control, source, reading) in inputs {
            let key = (control, source.to_owned());
            let Some((travel, raw)) = reading else {
                // Only report a loss for an axis that was working this session.
                if let Some(track) = self.tracks.get_mut(&key) {
                    track.missing = true;
                    track.jump = None;
                    alerts.push(Alert {
                        control,
                        kind: "dropout",
                        message: format!(
                            "{control} stopped reporting. Check USB, cable and power."
                        ),
                    });
                }
                continue;
            };
            let track = self.tracks.entry(key).or_insert_with(|| Track {
                travel,
                raw,
                seen: now,
                unchanged_since: now,
                missing: false,
                jump: None,
                spiked: None,
            });
            if track.missing {
                track.missing = false;
                track.unchanged_since = now;
            } else if let Some((before, at)) = track.jump {
                if now.duration_since(at) > SPIKE_RETURN {
                    track.jump = None;
                } else if (travel - before).abs() <= SPIKE_RETURN_TOLERANCE {
                    track.spiked = Some(now);
                    track.jump = None;
                }
            } else if (travel - track.travel).abs() >= SPIKE_JUMP
                && now.duration_since(track.seen) <= SPIKE_SAMPLE_GAP
            {
                track.jump = Some((track.travel, now));
            }
            if raw != track.raw {
                track.unchanged_since = now;
            }
            track.travel = travel;
            track.raw = raw;
            track.seen = now;
            if track
                .spiked
                .is_some_and(|at| now.duration_since(at) < SPIKE_SHOWN)
            {
                alerts.push(Alert {
                    control,
                    kind: "spike",
                    message: format!("{control} jumped. Check USB, cable and power."),
                });
            }
            if STUCK_RANGE.contains(&travel)
                && now.duration_since(track.unchanged_since) >= STUCK_AFTER
            {
                alerts.push(Alert {
                    control,
                    kind: "stuck",
                    message: format!(
                        "{control} has not moved from {:.0}% for a while. It may be stuck or need calibration.",
                        travel * 100.0
                    ),
                });
            }
        }
        alerts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(monitor: &mut Monitor, reading: Option<(f64, i32)>, at: Instant) -> Vec<&'static str> {
        monitor
            .observe(&[("Throttle", "a", reading)], at)
            .iter()
            .map(|alert| alert.kind)
            .collect()
    }

    fn ms(start: Instant, value: u64) -> Instant {
        start + Duration::from_millis(value)
    }

    #[test]
    fn dropout_needs_a_previous_reading_and_clears_on_return() {
        let (mut monitor, start) = (Monitor::default(), Instant::now());
        assert!(kinds(&mut monitor, None, start).is_empty());
        assert!(kinds(&mut monitor, Some((0.0, 0)), ms(start, 16)).is_empty());
        assert_eq!(kinds(&mut monitor, None, ms(start, 32)), ["dropout"]);
        assert!(kinds(&mut monitor, Some((0.0, 0)), ms(start, 48)).is_empty());
    }

    #[test]
    fn spike_that_snaps_back_is_reported_but_a_held_stab_is_not() {
        let (mut monitor, start) = (Monitor::default(), Instant::now());
        kinds(&mut monitor, Some((0.0, 0)), start);
        kinds(&mut monitor, Some((0.9, 900)), ms(start, 16));
        assert_eq!(
            kinds(&mut monitor, Some((0.0, 0)), ms(start, 32)),
            ["spike"]
        );
        assert!(kinds(&mut monitor, Some((0.0, 0)), ms(start, 20_000)).is_empty());

        let (mut monitor, start) = (Monitor::default(), Instant::now());
        kinds(&mut monitor, Some((0.0, 0)), start);
        kinds(&mut monitor, Some((0.9, 900)), ms(start, 16));
        for step in 2..20 {
            assert!(kinds(&mut monitor, Some((0.9, 900)), ms(start, step * 16)).is_empty());
        }
        assert!(kinds(&mut monitor, Some((0.0, 0)), ms(start, 400)).is_empty());
    }

    #[test]
    fn only_a_part_pressed_frozen_axis_counts_as_stuck() {
        let (mut monitor, start) = (Monitor::default(), Instant::now());
        kinds(&mut monitor, Some((0.5, 500)), start);
        assert_eq!(
            kinds(&mut monitor, Some((0.5, 500)), ms(start, 20_000)),
            ["stuck"]
        );
        assert!(kinds(&mut monitor, Some((0.5, 501)), ms(start, 20_016)).is_empty());

        for resting in [0.0, 1.0] {
            let (mut monitor, start) = (Monitor::default(), Instant::now());
            kinds(&mut monitor, Some((resting, 0)), start);
            assert!(kinds(&mut monitor, Some((resting, 0)), ms(start, 60_000)).is_empty());
        }
    }
}
