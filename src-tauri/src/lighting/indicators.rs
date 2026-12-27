//! Turn-indicator animations, ported from the previous KimDog app.
//!
//! Each side has five LEDs. An animation decides how bright each of them is at
//! a given point of one lamp-on phase. The game's indicator signal sets the
//! phase, so the wheel never runs its own blink timer while driving.

pub const NAMES: [&str; 27] = [
    "Standard",
    "Sequential",
    "Sweep",
    "Sequential Pro",
    "Comet",
    "Double Sweep",
    "Bounce",
    "Cascade",
    "Strobe",
    "Sequential Pro V2",
    "Knight Rider",
    "Meteor",
    "Ripple",
    "Reverse Sequential",
    "Heartbeat",
    "Wave",
    "Progressive Fade",
    "Audi Dynamic",
    "Sequential Pro V3",
    "Triple Pulse",
    "Elastic Sweep",
    "Domino",
    "Scanner",
    "Afterglow",
    "Dual Pulse",
    "Rolling Wave",
    "Sequential Ultra",
];

pub const SIDE: usize = 5;

/// Brightness of each step, counted from the first LED of the animation.
pub fn steps(animation: u8, count: usize, end_flash: bool, progress: f64) -> [f64; SIDE] {
    let count = count.clamp(1, SIDE);
    let p = progress.clamp(0., 1.);
    let n = count as f64;
    let last = count - 1;
    let head = ((p * n) as usize).min(last);
    let mut out = [0.; SIDE];
    let mut light = |step: usize, level: f64| {
        if step < count && level > 0. {
            out[step] = level.min(1.);
        }
    };
    macro_rules! all {
        ($level:expr) => {
            for i in 0..count {
                light(i, $level);
            }
        };
    }
    macro_rules! upto {
        ($end:expr) => {
            for i in 0..=$end {
                light(i, 1.);
            }
        };
    }
    let out_and_back =
        || (((if p < 0.5 { p * 2. } else { (1. - p) * 2. }) * (n - 0.001)) as usize).min(last);
    match animation {
        1 => upto!(head),
        2 => light(head, 1.),
        3 => {
            if p >= 0.8 {
                all!(1.);
            } else {
                upto!(((p / 0.8 * n) as usize).min(last));
            }
        }
        4 => {
            light(head, 1.);
            for (back, level) in [(1, 0.48), (2, 0.18)] {
                if head >= back {
                    light(head - back, level);
                }
            }
        }
        5 => light((((p * 2.).min(1.999999) % 1. * n) as usize).min(last), 1.),
        6 | 10 => light(out_and_back(), 1.),
        7 => {
            for i in 0..=head {
                light(i, (1. - (head - i) as f64 * 0.21).max(0.16));
            }
        }
        8 => {
            if p >= 1. || (p * 4.) % 1. < 0.5 {
                all!(1.);
            }
        }
        9 => {
            if p < 0.78 {
                upto!(((p / 0.78 * n) as usize).min(last));
            } else {
                all!(1. - 0.58 * ((p - 0.78) / 0.22));
            }
        }
        11 => {
            for (back, level) in [1., 0.7, 0.44, 0.23, 0.1].into_iter().enumerate() {
                if head >= back {
                    light(head - back, level);
                }
            }
        }
        12 => {
            let centre = last / 2;
            let radius = ((p * (n + 1.)) as usize).min(count);
            for i in 0..count {
                if i.abs_diff(centre) <= radius {
                    light(i, 1.);
                }
            }
        }
        13 => {
            for i in ((p * (n + 1.)) as usize).min(count)..count {
                light(i, 1.);
            }
        }
        14 => {
            if (0.05..0.23).contains(&p) || (0.35..0.6).contains(&p) {
                all!(if p < 0.23 { 1. } else { 0.7 });
            }
        }
        15 => {
            for i in 0..count {
                light(
                    i,
                    0.5 + 0.5 * ((i as f64 / n - p) * std::f64::consts::TAU).cos(),
                );
            }
        }
        16 => {
            if p < 0.7 {
                upto!(((p / 0.7 * n) as usize).min(last));
            } else {
                all!(1. - (p - 0.7) / 0.3);
            }
        }
        17 => {
            let fill = (p / 0.82).min(1.);
            let fill = fill * fill * (3. - 2. * fill);
            for i in 0..count {
                light(i, (fill * n - i as f64).clamp(0., 1.));
            }
        }
        18 => {
            if p < 0.7 {
                for i in 0..count {
                    light(i, (p / 0.7 * n - i as f64).clamp(0., 1.));
                }
            } else if p < 0.8 {
                all!(1.);
            } else {
                all!((1. - (p - 0.8) / 0.2 * 0.88).max(0.12));
            }
        }
        19 => {
            if p >= 1. || (p * 3.) % 1. < 0.58 {
                all!(1.);
            }
        }
        20 => light((((1. - (1. - p).powi(3)) * n) as usize).min(last), 1.),
        21 => {
            let position = p * last.max(1) as f64;
            let at = (position as usize).min(last);
            let part = position - at as f64;
            light(at, 1. - 0.4 * part);
            light(at + 1, 0.6 * part);
        }
        22 => {
            let phase = if p < 0.5 { p * 2. } else { (1. - p) * 2. };
            let eased = 0.5 - 0.5 * (std::f64::consts::PI * phase).cos();
            light(((eased * last as f64).round() as usize).min(last), 1.);
        }
        23 => {
            let glow = p * last.max(1) as f64;
            for i in 0..count {
                if i as f64 <= glow + 0.3 {
                    light(i, (-(glow - i as f64).max(0.) * 0.63).exp());
                }
            }
        }
        24 => {
            if p >= 0.76 {
                all!(1.);
            } else {
                for i in 0..count {
                    if i % 2 == usize::from(p >= 0.38) {
                        light(i, 1.);
                    }
                }
            }
        }
        25 => {
            for i in 0..count {
                let distance = i as f64 / last.max(1) as f64 - p;
                light(i, 0.12 + 0.88 * (-distance * distance / 0.045).exp());
            }
        }
        26 => {
            if p < 0.58 {
                for i in 0..count {
                    light(i, (p / 0.58 * n - i as f64).clamp(0., 1.));
                }
            } else if p < 0.73 {
                all!(1.);
            } else {
                all!(1. - (p - 0.73) / 0.27);
            }
        }
        _ => all!(1.),
    }
    // Sequential Pro and Pro V2 already finish with their own flash.
    if end_flash && !matches!(animation, 0 | 3 | 9) && p >= 0.9 {
        all!(1.);
    }
    out
}

/// Where a step sits within its side. Index 0 is the outer edge on the left
/// and the centre on the right.
pub fn position(right: bool, outside_in: bool, step: usize) -> usize {
    let from_edge = if outside_in { step } else { SIDE - 1 - step };
    if right {
        SIDE - 1 - from_edge
    } else {
        from_edge
    }
}

/// Timing of one side, followed across frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct Side {
    start: Option<f64>,
    measured: f64,
}

impl Side {
    pub fn started_at(start: f64) -> Self {
        Self {
            start: Some(start),
            measured: 0.,
        }
    }

    /// Returns how far through the animation this frame is, while the lamp is on.
    pub fn progress(&mut self, lit: bool, now: f64, duration: f64, adaptive: bool) -> Option<f64> {
        if !lit {
            if let Some(start) = self.start.take() {
                let pulse = now - start;
                if (0.06..=1.5).contains(&pulse) {
                    self.measured = if self.measured <= 0. {
                        pulse
                    } else {
                        self.measured * 0.65 + pulse * 0.35
                    };
                }
            }
            return None;
        }
        let start = *self.start.get_or_insert(now);
        let duration = if adaptive && self.measured > 0. {
            (self.measured * 0.93).max(0.06)
        } else {
            duration.max(0.1)
        };
        Some(((now - start).max(0.) / duration).min(1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_animation_stays_in_range_and_lights_something() {
        for animation in 0..NAMES.len() as u8 {
            for count in 1..=SIDE {
                let mut lit = false;
                for tick in 0..=100 {
                    let frame = steps(animation, count, false, f64::from(tick) / 100.);
                    assert!(frame.iter().all(|level| (0.0..=1.0).contains(level)));
                    assert!(frame[count..].iter().all(|level| *level == 0.));
                    lit |= frame.iter().any(|level| *level > 0.);
                }
                assert!(lit, "{} with {count}", NAMES[usize::from(animation)]);
            }
        }
    }

    #[test]
    fn standard_lights_the_whole_side_and_sequential_builds() {
        assert_eq!(steps(0, 5, false, 0.), [1.; 5]);
        assert_eq!(steps(1, 5, false, 0.), [1., 0., 0., 0., 0.]);
        assert_eq!(steps(1, 5, false, 1.), [1.; 5]);
        assert_eq!(position(false, false, 0), 4);
        assert_eq!(position(true, false, 0), 0);
        assert_eq!(position(false, true, 0), 0);
    }

    #[test]
    fn adaptive_timing_learns_the_lamp_phase() {
        let mut side = Side::default();
        assert_eq!(side.progress(true, 0.0, 0.25, true), Some(0.));
        assert_eq!(side.progress(false, 0.5, 0.25, true), None);
        side.progress(true, 1.0, 0.25, true);
        let halfway = side.progress(true, 1.2325, 0.25, true).unwrap();
        assert!((halfway - 0.5).abs() < 1e-9);
    }
}
