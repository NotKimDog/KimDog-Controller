use super::{
    alerts,
    indicators::{self, Side},
    Settings,
};
use crate::telemetry::TelemetryStatus;
use std::f64::consts::{PI, TAU};

pub type Pixel = [u8; 3];
pub(super) const OFF: Pixel = [0; 3];

pub(super) fn colour(value: &str) -> Pixel {
    let (r, g, b) = crate::lighting::parse_colour(value).unwrap_or_default();
    [r, g, b]
}
pub(super) fn scale(color: Pixel, amount: f64) -> Pixel {
    color.map(|component| (f64::from(component) * amount).clamp(0., 255.) as u8)
}
pub(super) fn mix(a: Pixel, b: Pixel, t: f64) -> Pixel {
    std::array::from_fn(|i| {
        (f64::from(a[i]) * (1. - t) + f64::from(b[i]) * t).clamp(0., 255.) as u8
    })
}
fn hue(value: f64) -> Pixel {
    let h = value.rem_euclid(360.) / 60.;
    let x = ((1. - (h % 2. - 1.).abs()) * 255.) as u8;
    match h as u8 {
        0 => [255, x, 0],
        1 => [x, 255, 0],
        2 => [0, 255, x],
        3 => [0, x, 255],
        4 => [x, 0, 255],
        _ => [255, 0, x],
    }
}
fn noise(index: usize, tick: u32) -> f64 {
    let n = (index as u32)
        .wrapping_mul(374761393)
        .wrapping_add(tick.wrapping_mul(668265263));
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    f64::from(n ^ (n >> 16)) / f64::from(u32::MAX)
}

/// 1 at the two beats of a heart, 0 between them.
fn heartbeat(t: f64) -> f64 {
    let phase = (t / 1.2).rem_euclid(1.);
    let beat = |at: f64| (1. - (phase - at).abs() / 0.1).max(0.);
    beat(0.12).max(0.7 * beat(0.36))
}

/// How lit an LED is by rings spreading out from the middle.
fn ripple(index: usize, count: usize, t: f64) -> f64 {
    let centre = (count as f64 - 1.) / 2.;
    let radius = (t * 6.).rem_euclid(count as f64 / 2. + 2.);
    (1. - ((index as f64 - centre).abs() - radius).abs()).max(0.)
}

/// LEDs lit while a bar fills from one end and drains back, from none to all.
fn bounce(t: f64, count: usize) -> usize {
    let phase = (t / 2.4).rem_euclid(2.);
    let travel = if phase < 1. { phase } else { 2. - phase };
    ((travel * 1.3 * count as f64) as usize).min(count)
}

/// Idle effects drawn in the chosen colours, which can be random instead.
pub const RANDOM_EFFECTS: [&str; 20] = [
    "Static",
    "Breathing",
    "Colour Pulse",
    "Knight Rider",
    "Comet",
    "Meteor",
    "Colour Chase",
    "Dual Chase",
    "Alternating",
    "Colour Wipe",
    "Sparkle",
    "Twinkle",
    "Custom Gradient",
    "Colour drift",
    "Alternating fade",
    "Theatre Chase",
    "Ripple",
    "Heartbeat",
    "Fill Bounce",
    "Strobe",
];

/// Button animations that can swap the stored colours for random ones.
pub const RANDOM_BUTTONS: [&str; 15] = [
    "Breathing",
    "Pulse",
    "Colour Wave",
    "Chase",
    "Sparkle",
    "Strobe",
    "Fill sweep",
    "Knight Rider",
    "Comet",
    "Alternating",
    "Theatre Chase",
    "Ripple",
    "Heartbeat",
    "Twinkle",
    "Alternating fade",
];

/// A colour for each cycle of an animation, well apart from the one before.
fn cycle_colour(cycle: u64) -> Pixel {
    hue(cycle as f64 * 137.508 + noise(7, cycle as u32) * 60.)
}

/// Which time round an animation is on, so each can take a new colour.
fn cycle(effect: &str, buttons: bool, t: f64, count: usize) -> u64 {
    let n = count as f64;
    let there_and_back = (n - 1.).max(1.) * 2.;
    let (offset, length) = match effect {
        "Breathing" => (0.5, 2.),
        "Colour Pulse" | "Pulse" => (0.25, 1.),
        "Fill sweep" | "Fill Bounce" => (0., 4.8),
        "Heartbeat" => (0., 1.2),
        "Knight Rider" => (0., there_and_back / if buttons { 12. } else { 5. }),
        "Dual Chase" => (0., there_and_back / 5.),
        "Comet" if buttons => (0., n / 10.),
        "Chase" => (0., n / 6.),
        "Comet" | "Meteor" | "Colour Chase" | "Colour Wipe" => (0., n / 4.),
        "Ripple" => (0., (n / 2. + 2.) / 6.),
        "Alternating" => (0., if buttons { 1. } else { 2. / 3. }),
        "Strobe" => (0., 0.25),
        "Sparkle" => (0., 1.),
        _ => (0., 2.),
    };
    ((t + offset) / length) as u64
}

pub fn sequence(text: &str) -> Result<Vec<(Pixel, u32)>, String> {
    if text.len() > 8192 {
        return Err("The startup sequence is too long.".into());
    }
    let steps: Option<Vec<_>> = text
        .split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|step| {
            let (hex, duration) = step.split_once('@')?;
            crate::lighting::parse_colour(hex.trim())?;
            let duration = duration.trim().parse::<u32>().ok()?;
            (20..=10000)
                .contains(&duration)
                .then(|| (colour(hex.trim()), duration))
        })
        .collect();
    steps
        .filter(|steps| {
            !steps.is_empty() && steps.iter().map(|(_, duration)| duration).sum::<u32>() <= 60000
        })
        .ok_or_else(|| {
            "Use #RRGGBB@milliseconds steps separated by semicolons (up to 60 seconds).".into()
        })
}

/// One steady light at the end of a startup, showing how the rig is.
const READY_SECONDS: f64 = 0.5;
pub const READY_GOOD: Pixel = [0, 255, 0];
/// Something needs a look: the base is hot, or a pedal or handbrake is misbehaving.
pub const READY_ATTENTION: Pixel = [255, 130, 0];
/// The base reports a fault.
pub const READY_FAULT: Pixel = [255, 0, 0];

fn ready_light(settings: &Settings) -> Pixel {
    scale(
        settings.ready_colour.unwrap_or(READY_GOOD),
        f64::from(settings.startup_brightness) / 100.,
    )
}

/// The animation and then the status light. Nothing at all with "No Animation".
pub fn startup_duration(settings: &Settings) -> f64 {
    let intro = intro_duration(settings);
    if intro > 0. {
        intro + READY_SECONDS
    } else {
        0.
    }
}

fn intro_duration(settings: &Settings) -> f64 {
    (match settings.startup.as_str() {
        "No Animation" => 0.,
        "Custom Startup Sequence" => sequence(&settings.startup_sequence)
            .unwrap_or_default()
            .iter()
            .map(|(_, ms)| f64::from(*ms) / 1000.)
            .sum(),
        "Classic Boot" => 2.15,
        "Gentle RGB startup" => 3.4,
        _ => 2.,
    }) / settings.startup_speed
}

fn boot(settings: &Settings, seconds: f64, count: usize) -> Vec<Pixel> {
    let intro = intro_duration(settings);
    if intro > 0. && seconds >= intro {
        return vec![ready_light(settings); count];
    }
    let t = seconds * settings.startup_speed;
    let a = colour(&settings.startup_primary);
    let b = colour(&settings.startup_secondary);
    let n = ((t / 2.) * count as f64) as usize;
    let endpoint = count.saturating_sub(1);
    let scan = (t * endpoint as f64) as usize;
    let scan = if scan > endpoint {
        2 * endpoint - scan.min(2 * endpoint)
    } else {
        scan
    };
    let custom = if settings.startup == "Custom Startup Sequence" {
        let mut at = (t * 1000.) as u32;
        sequence(&settings.startup_sequence)
            .unwrap_or_default()
            .into_iter()
            .find_map(|(pixel, ms)| {
                if at < ms {
                    Some(pixel)
                } else {
                    at -= ms;
                    None
                }
            })
            .unwrap_or(OFF)
    } else {
        OFF
    };
    (0..count)
        .map(|i| {
            let pixel = match settings.startup.as_str() {
                "Gentle RGB startup" => scale(a, (PI * t / 3.4).sin()),
                "Classic Boot" => {
                    let step = (t / 2.15 * 4. * count as f64) as usize;
                    let position = step % count;
                    let target = if step / count % 2 == 0 {
                        endpoint - position
                    } else {
                        position
                    };
                    if i == target {
                        [204, 0, 204]
                    } else {
                        OFF
                    }
                }
                "Rainbow Sweep" if i <= n => hue(i as f64 * 360. / count as f64),
                "Purple Sweep" if i == n => a,
                "Sequential LED Fill" if i <= n => a,
                "Dual-Sided Fill" if i.min(endpoint - i) <= n / 2 => {
                    if i < count / 2 {
                        a
                    } else {
                        b
                    }
                }
                "Outside-In Animation" if i.min(endpoint - i) <= n / 2 => a,
                "Centre-Out Animation"
                    if (i as f64 - endpoint as f64 / 2.).abs() <= n as f64 / 2. + 0.5 =>
                {
                    a
                }
                "Knight Rider Boot" if i == scan => a,
                "Colour Wave" => mix(a, b, (1. + (t * 6. - i as f64 * 0.6).sin()) / 2.),
                "Custom Startup Sequence" => custom,
                "Double Scan" if i == scan => a,
                "Double Scan" if i == endpoint - scan => b,
                "Meteor Strike" => {
                    let head = t / 1.6 * (count + 3) as f64;
                    let behind = head.floor() - i as f64;
                    if (0. ..4.).contains(&behind) {
                        scale(a, 1. - behind / 4.)
                    } else {
                        OFF
                    }
                }
                "Curtain Close"
                    if (i as f64 - endpoint as f64 / 2.).abs()
                        >= endpoint as f64 / 2. * (1. - t / 1.6) =>
                {
                    if i < count / 2 {
                        a
                    } else {
                        b
                    }
                }
                "Rainbow Burst" => {
                    let distance = (i as f64 - endpoint as f64 / 2.).abs();
                    if distance <= t / 1.2 * count as f64 / 2. {
                        hue(distance * 50. + t * 180.)
                    } else {
                        OFF
                    }
                }
                "Triple Flash" if t < 1.8 && t % 0.6 < 0.3 => a,
                _ => OFF,
            };
            scale(pixel, f64::from(settings.startup_brightness) / 100.)
        })
        .collect()
}

fn standby(settings: &Settings, seconds: f64, count: usize) -> Vec<Pixel> {
    let mut t = seconds * settings.speed;
    if !settings.repeat {
        t = t.min(3.999);
    }
    let random = settings.random_colours && RANDOM_EFFECTS.contains(&settings.effect.as_str());
    let (a, b) = if random {
        let round = cycle(&settings.effect, false, t, count);
        (cycle_colour(round), cycle_colour(round.wrapping_sub(1)))
    } else {
        (colour(&settings.primary), colour(&settings.secondary))
    };
    let position = (t * 4.) % count as f64;
    let end = count.saturating_sub(1) as f64;
    let scan = if end > 0. {
        end - ((t * 5.) % (end * 2.) - end).abs()
    } else {
        0.
    };
    if settings.effect == "Static" && settings.palette_in_standby && !random {
        return (0..count)
            .map(|i| {
                let index = if settings.reverse { count - 1 - i } else { i };
                let pixel = settings
                    .wheel_palette
                    .get(index * 10 / count)
                    .map_or(a, |value| colour(value));
                scale(pixel, f64::from(settings.brightness) / 100.)
            })
            .collect();
    }
    (0..count)
        .map(|i| {
            let index = if settings.reverse { count - 1 - i } else { i };
            let j = index as f64;
            let wave = (1. + (t * TAU - j * 0.65).sin()) / 2.;
            let distance = (j - position).rem_euclid(count as f64);
            let trail = settings.trail as f64;
            let c = match settings.effect.as_str() {
                "Static" => a,
                "Rainbow Wave" => hue(j * 360. / count as f64 - t * 90.),
                "Rainbow Cycle" => hue(t * 90.),
                "Breathing" => scale(a, 0.05 + 0.95 * (1. + (t * PI).sin()) / 2.),
                "Colour Pulse" => scale(a, ((1. + (t * TAU).sin()) / 2.).powi(4)),
                "Knight Rider" => scale(a, (1. - (j - scan).abs()).max(0.)),
                "Comet" | "Meteor" => scale(
                    a,
                    (1. - distance / trail)
                        .max(0.)
                        .powi(if settings.effect == "Meteor" { 1 } else { 2 }),
                ),
                "Colour Chase" if index == position as usize => a,
                "Dual Chase" if index == scan as usize || index == end as usize - scan as usize => {
                    a
                }
                "Alternating" => {
                    if (index < count / 2) == ((t * 3.) as u64 % 2 == 0) {
                        a
                    } else {
                        b
                    }
                }
                "Colour Wipe" => {
                    if index <= position as usize {
                        a
                    } else {
                        b
                    }
                }
                "Sparkle" if noise(index, (t * 10.) as u32) > 0.75 => a,
                "Twinkle" => scale(
                    a,
                    ((1. + (t * (1. + noise(index, 0) * 3.) + j * 2.).sin()) / 2.).powi(6),
                ),
                "Police Lights" => {
                    if (index < count / 2) == ((t * 5.) as u64 % 2 == 0) {
                        [255, 0, 0]
                    } else {
                        [0, 0, 255]
                    }
                }
                "Fire Effect" | "Candlelight" => scale(
                    mix([255, 0, 0], [255, 160, 0], noise(index, (t * 14.) as u32)),
                    0.3 + 0.7 * noise(index + 10, (t * 14.) as u32),
                ),
                "Ocean Wave" => mix([0, 20, 180], [0, 255, 255], wave),
                "Purple Wave" => mix([40, 0, 100], [220, 30, 255], wave),
                "Aurora" => mix([0, 216, 166], [115, 28, 245], wave),
                "Sunset" => mix([255, 46, 12], [192, 24, 110], wave),
                "Custom Gradient" | "Colour drift" | "Alternating fade" => mix(a, b, wave),
                "Theatre Chase" if (index + (t * 6.) as usize) % 3 == 0 => a,
                "Rainbow Chase" if (index + (t * 6.) as usize) % 3 == 0 => hue(t * 60. + j * 36.),
                "Ripple" => scale(a, ripple(index, count, t)),
                "Heartbeat" => scale(a, heartbeat(t)),
                "Fill Bounce" if index < bounce(t, count) => a,
                "Lava" => mix(
                    [140, 0, 0],
                    [255, 120, 0],
                    (1. + (t * 1.3 + j * 0.9).sin() * (t * 0.7 - j * 0.4).cos()) / 2.,
                ),
                "Lightning" => {
                    let strike = noise(0, (t * 9.) as u32) > 0.82;
                    if strike && noise(index, (t * 30.) as u32) > 0.35 {
                        [230, 240, 255]
                    } else {
                        [0, 6, 30]
                    }
                }
                "Confetti" => {
                    let tick = (t * 6.) as u32;
                    if noise(index, tick) > 0.65 {
                        hue(noise(index + 31, tick) * 360.)
                    } else {
                        OFF
                    }
                }
                _ => OFF,
            };
            let c = if matches!(settings.effect.as_str(), "Static" | "LED Off") {
                c
            } else {
                mix(a, c, settings.intensity)
            };
            scale(c, f64::from(settings.brightness) / 100.)
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Startup,
    WaitingForTelemetry,
    Telemetry,
    Standby,
}

pub fn mode(
    settings: &Settings,
    boot_time: Option<f64>,
    telemetry: Option<&TelemetryStatus>,
) -> Mode {
    if settings.telemetry {
        if let Some(sample) = telemetry {
            if sample.connected {
                return Mode::Telemetry;
            }
            if sample.expects_feed() {
                return Mode::WaitingForTelemetry;
            }
        }
    }
    if boot_time.is_some_and(|time| time < startup_duration(settings)) {
        Mode::Startup
    } else {
        Mode::Standby
    }
}

pub fn redline_rpm(settings: &Settings, sample: &TelemetryStatus) -> u32 {
    let maximum = sample
        .max_rpm
        .filter(|rpm| *rpm > 0)
        .unwrap_or(settings.max_rpm);
    (maximum * u32::from(settings.redline_percent)).div_ceil(100)
}

pub const LIMITER_STYLES: [&str; 16] = [
    "Classic red blink",
    "Selected colour blink",
    "Rapid red strobe",
    "Alternating halves",
    "Red / white alternating",
    "Red breathing",
    "Solid red",
    "Double blink",
    "Police",
    "Centre burst",
    "Edges closing in",
    "Every other light",
    "Red / blue swap",
    "Lightning",
    "Chequered",
    "Rainbow blink",
];

pub const BUTTON_EFFECTS: [&str; 22] = [
    "Stored colours",
    "Breathing",
    "Pulse",
    "Colour Wave",
    "Chase",
    "Sparkle",
    "Strobe",
    "Rainbow Wave",
    "Rainbow Cycle",
    "RPM fill",
    "Fill sweep",
    "Knight Rider",
    "Comet",
    "Alternating",
    "Theatre Chase",
    "Ripple",
    "Heartbeat",
    "Twinkle",
    "Fire",
    "Police Lights",
    "Alternating fade",
    "Steady",
];

/// What the renderer has to remember between frames of a live wheel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Animator {
    left: Side,
    right: Side,
    limiting: bool,
    threshold: u32,
}

impl Animator {
    /// For previews and tests: lamps light at the start of every second.
    pub fn preview(elapsed: f64) -> Self {
        let start = elapsed - elapsed.rem_euclid(1.);
        Self {
            left: Side::started_at(start),
            right: Side::started_at(start),
            ..Self::default()
        }
    }

    /// Stays on until the revs fall clearly below the threshold, so the
    /// engine's own limiter does not make the bar flicker.
    fn limiter(&mut self, settings: &Settings, sample: &TelemetryStatus) -> bool {
        let threshold = redline_rpm(settings, sample);
        if threshold != self.threshold {
            self.limiting = false;
            self.threshold = threshold;
        }
        let rpm = sample.rpm.filter(|_| settings.redline_flash);
        self.limiting = match rpm {
            None => false,
            Some(rpm) if self.limiting => rpm >= threshold.saturating_sub((threshold / 50).max(50)),
            Some(rpm) => rpm >= threshold,
        };
        self.limiting
    }
}

fn limiter_pixel(settings: &Settings, index: usize, count: usize, elapsed: f64) -> Pixel {
    const RED: Pixel = [255, 0, 0];
    const BLUE: Pixel = [0, 60, 255];
    let t = elapsed * settings.flash_speed;
    let slow = (t * 6.) as u64 % 2 == 0;
    // Two quick flashes, then a short dark gap.
    let double = |phase: f64| phase < 0.16 || (0.28..0.44).contains(&phase);
    let middle = (count as f64 - 1.) / 2.;
    let out_from_middle = (index as f64 - middle).abs();
    let step = (t * 5.).fract() * (middle + 1.);
    let pixel = match settings.redline_style {
        1 if slow => colour(&settings.redline_colour),
        2 if (t * 12.) as u64 % 2 == 0 => RED,
        3 if (index < count / 2) == slow => RED,
        4 if slow => RED,
        4 => [255; 3],
        5 => scale(RED, 0.12 + 0.88 * (1. + (t * PI * 8.).sin()) / 2.),
        6 => RED,
        7 if double((t * 2.2).fract()) => RED,
        // The halves take turns, each with its own double flash.
        8 if double((t * 2.).fract() * 2. % 1.)
            && ((t * 2.).fract() < 0.5) == (index < count / 2) =>
        {
            if index < count / 2 {
                RED
            } else {
                BLUE
            }
        }
        9 if out_from_middle <= step => RED,
        10 if middle + 0.5 - out_from_middle <= step => RED,
        11 if (index % 2 == 0) == slow => RED,
        12 if (index % 2 == 0) == slow => RED,
        12 => BLUE,
        13 if noise(index, (t * 18.) as u32) > 0.62 => [255; 3],
        13 => scale(RED, 0.35),
        14 if (index / 2 % 2 == 0) == slow => RED,
        14 => [255; 3],
        15 if (t * 10.) as u64 % 2 == 0 => hue(t * 240. + index as f64 * 360. / count as f64),
        0 if slow => RED,
        _ => OFF,
    };
    scale(
        pixel,
        f64::from(settings.brightness) / 100. * settings.flash_intensity,
    )
}

/// Made-up revs climbing from idle to the maximum every three seconds, so the
/// rev effects can be seen without a game.
pub(crate) fn rev_sweep(settings: &Settings, seconds: f64) -> TelemetryStatus {
    let mut sample = TelemetryStatus::default_status();
    sample.connected = true;
    sample.max_rpm = Some(settings.max_rpm);
    let range = f64::from(settings.max_rpm.saturating_sub(settings.idle_rpm));
    sample.rpm = Some(settings.idle_rpm + (range * (seconds % 3.0) / 2.7).min(range) as u32);
    sample
}

/// Button colours to stream, or `None` to show what is stored on the wheel.
/// The same startup, run across the rim's buttons. `None` once it is over.
pub fn render_button_startup(
    settings: &Settings,
    count: usize,
    seconds: f64,
) -> Option<Vec<Pixel>> {
    (count > 0 && seconds < startup_duration(settings)).then(|| boot(settings, seconds, count))
}

/// What the buttons can show in a game, in place of their idle animation.
pub const BUTTONS_DRIVING: [&str; 3] = ["Two colours", "Wheel colours", "Animation"];

/// Whether telemetry mode has taken the buttons over from their idle animation.
pub fn buttons_driving(settings: &Settings, telemetry: Option<&TelemetryStatus>) -> bool {
    settings.button_truck_power
        && settings.telemetry
        && telemetry.is_some_and(|sample| sample.connected)
        && settings.button_driving != BUTTONS_DRIVING[2]
        && settings.button_effect != "RPM fill"
}

/// How bright the truck lets the buttons be: off with the ignition, dimmed until
/// the engine runs. `None` leaves them alone.
pub fn truck_power(settings: &Settings, telemetry: Option<&TelemetryStatus>) -> Option<f64> {
    let sample = telemetry
        .filter(|sample| settings.button_truck_power && settings.telemetry && sample.connected)?;
    let on = |name: &str| sample.extra.get(name).map(|&value| value > 0.);
    match (on("Ignition on")?, on("Engine running")?) {
        (_, true) => None,
        (true, false) => Some(f64::from(settings.button_engine_off) / 100.),
        (false, false) => Some(0.),
    }
}

pub fn render_buttons(
    settings: &Settings,
    stored: &[Pixel],
    elapsed: f64,
    telemetry: Option<&TelemetryStatus>,
) -> Option<Vec<Pixel>> {
    let animated = animate_buttons(settings, stored, elapsed, telemetry);
    // A headlight effect on the buttons has its own say about dimming, and
    // parking lights work with the ignition off.
    let own_dimming = telemetry
        .filter(|sample| settings.telemetry && sample.connected)
        .and_then(|sample| alerts::winner(settings.rules_for(sample), sample, true))
        .is_some_and(alerts::Rule::is_headlight);
    if own_dimming {
        return animated;
    }
    match truck_power(settings, telemetry) {
        Some(level) if !stored.is_empty() => Some(
            animated
                .unwrap_or_else(|| stored.to_vec())
                .into_iter()
                .map(|pixel| scale(pixel, level))
                .collect(),
        ),
        _ => animated,
    }
}

fn animate_buttons(
    settings: &Settings,
    stored: &[Pixel],
    elapsed: f64,
    telemetry: Option<&TelemetryStatus>,
) -> Option<Vec<Pixel>> {
    let count = stored.len();
    if count == 0 {
        return None;
    }
    let live = telemetry.filter(|sample| settings.telemetry && sample.connected);
    if let Some(sample) = live {
        if let Some(rule) = alerts::winner(settings.rules_for(sample), sample, true) {
            return Some(vec![
                alerts::flat(rule, elapsed, rule.engine_dim(sample));
                count
            ]);
        }
        if settings.button_redline
            && sample
                .rpm
                .is_some_and(|rpm| rpm >= redline_rpm(settings, sample))
        {
            return Some(
                (0..count)
                    .map(|i| limiter_pixel(settings, i, count, elapsed))
                    .collect(),
            );
        }
    }
    // Buttons that follow the truck's lights are dark while those are off.
    if live.is_some_and(|sample| alerts::button_lamps_off(settings.rules_for(sample), sample)) {
        return Some(vec![OFF; count]);
    }
    // In telemetry mode the idle animation stops, as it does on the LED bar.
    if buttons_driving(settings, telemetry) {
        if settings.button_driving == BUTTONS_DRIVING[1] {
            return Some(stored.to_vec());
        }
        let two = [
            colour(&settings.button_primary),
            colour(&settings.button_secondary),
        ];
        return Some((0..count).map(|i| two[i % 2]).collect());
    }
    let t = elapsed * settings.button_speed;
    // The two chosen colours take over from the stored ones, and from random colours.
    let pair = settings.button_two_colours.then(|| {
        [
            colour(&settings.button_primary),
            colour(&settings.button_secondary),
        ]
    });
    let tint = (pair.is_none()
        && settings.button_random
        && RANDOM_BUTTONS.contains(&settings.button_effect.as_str()))
    .then(|| cycle_colour(cycle(&settings.button_effect, true, t, count)));
    let pattern = |f: &dyn Fn(usize, Pixel) -> Pixel| {
        Some(
            stored
                .iter()
                .enumerate()
                .map(|(i, &pixel)| {
                    // Reversed, the animation runs from the other end.
                    let at = if settings.button_reverse {
                        count - 1 - i
                    } else {
                        i
                    };
                    // Neighbouring buttons take turns between the two colours.
                    f(at, pair.map_or(tint.unwrap_or(pixel), |two| two[i % 2]))
                })
                .collect(),
        )
    };
    match settings.button_effect.as_str() {
        "Steady" => pattern(&|_, p| p),
        "Breathing" => pattern(&|_, p| scale(p, 0.08 + 0.92 * (1. + (t * PI).sin()) / 2.)),
        "Pulse" => pattern(&|_, p| scale(p, ((1. + (t * TAU).sin()) / 2.).powi(4))),
        "Colour Wave" => pattern(&|i, p| {
            scale(
                p,
                0.15 + 0.85 * (1. + (t * TAU - i as f64 * 0.7).sin()) / 2.,
            )
        }),
        "Chase" => pattern(&|i, p| {
            if i == (t * 6.) as usize % count {
                p
            } else {
                scale(p, 0.08)
            }
        }),
        "Sparkle" => pattern(&|i, p| {
            if noise(i, (t * 8.) as u32) > 0.72 {
                p
            } else {
                scale(p, 0.15)
            }
        }),
        "Strobe" => pattern(&|_, p| if (t * 8.) as u64 % 2 == 0 { p } else { OFF }),
        // The RPM fill's look on a loop of its own: fill up, hold, drain back, repeat.
        "Fill sweep" => {
            let lit = bounce(t, count);
            pattern(&|i, p| if i < lit { p } else { OFF })
        }
        "Knight Rider" => {
            let end = count.saturating_sub(1) as f64;
            let scan = if end > 0. {
                end - ((t * 12.) % (end * 2.) - end).abs()
            } else {
                0.
            };
            pattern(&|i, p| scale(p, (1. - (i as f64 - scan).abs() * 0.4).max(0.08)))
        }
        "Comet" => {
            let head = (t * 10.) as usize % count;
            pattern(&|i, p| {
                let behind = (head + count - i) % count;
                scale(p, (1. - behind as f64 / 5.).max(0.05))
            })
        }
        "Alternating" => pattern(&|i, p| {
            if (i % 2 == 0) == ((t * 2.) as u64 % 2 == 0) {
                p
            } else {
                scale(p, 0.08)
            }
        }),
        "Alternating fade" => {
            // 0 to 1 and back, so the odd and even buttons trade places smoothly.
            let swap = (1. - (t * PI).cos()) / 2.;
            match pair {
                Some([a, b]) => pattern(&|i, _| {
                    if i % 2 == 0 {
                        mix(a, b, swap)
                    } else {
                        mix(b, a, swap)
                    }
                }),
                None => pattern(&|i, p| {
                    let level = if i % 2 == 0 { 1. - swap } else { swap };
                    scale(p, 0.08 + 0.92 * level)
                }),
            }
        }
        "Theatre Chase" => pattern(&|i, p| {
            if (i + (t * 6.) as usize) % 3 == 0 {
                p
            } else {
                scale(p, 0.08)
            }
        }),
        "Ripple" => pattern(&|i, p| scale(p, ripple(i, count, t).max(0.06))),
        "Heartbeat" => pattern(&|_, p| scale(p, 0.06 + 0.94 * heartbeat(t))),
        "Twinkle" => pattern(&|i, p| {
            let rate = 1. + noise(i, 0) * 3.;
            let glow = ((1. + (t * rate + i as f64 * 2.).sin()) / 2.).powi(6);
            scale(p, 0.08 + 0.92 * glow)
        }),
        "Fire" => pattern(&|i, _| {
            let tick = (t * 14.) as u32;
            let [a, b] = pair.unwrap_or([[255, 0, 0], [255, 160, 0]]);
            scale(mix(a, b, noise(i, tick)), 0.3 + 0.7 * noise(i + 10, tick))
        }),
        "Police Lights" => pattern(&|i, _| {
            let [a, b] = pair.unwrap_or([[255, 0, 0], [0, 0, 255]]);
            if (i < count / 2) == ((t * 5.) as u64 % 2 == 0) {
                a
            } else {
                b
            }
        }),
        "Rainbow Wave" => pattern(&|i, _| hue(i as f64 * 360. / count as f64 - t * 90.)),
        "Rainbow Cycle" => pattern(&|_, _| hue(t * 90.)),
        "RPM fill" => {
            let sample = live?;
            let rpm = sample.rpm?;
            let max = sample
                .max_rpm
                .unwrap_or(settings.max_rpm)
                .max(settings.idle_rpm + 1);
            let travel = f64::from(rpm.saturating_sub(settings.idle_rpm))
                / f64::from(max - settings.idle_rpm);
            let lit = (travel.clamp(0., 1.) * count as f64).ceil() as usize;
            pattern(&|i, p| if i < lit { p } else { OFF })
        }
        _ => None,
    }
}

pub fn render(
    settings: &Settings,
    elapsed: f64,
    boot_time: Option<f64>,
    telemetry: Option<&TelemetryStatus>,
    count: usize,
) -> Vec<Pixel> {
    render_channel(
        &mut Animator::preview(elapsed),
        settings,
        elapsed,
        boot_time,
        telemetry,
        count,
        false,
    )
}

/// The ten LED wheel bar without remembered state.
pub(crate) fn render_wheel(
    settings: &Settings,
    elapsed: f64,
    boot_time: Option<f64>,
    telemetry: Option<&TelemetryStatus>,
) -> Vec<Pixel> {
    let mut animator = Animator::preview(elapsed);
    render_live(&mut animator, settings, elapsed, boot_time, telemetry)
}

pub(crate) fn render_live(
    animator: &mut Animator,
    settings: &Settings,
    elapsed: f64,
    boot_time: Option<f64>,
    telemetry: Option<&TelemetryStatus>,
) -> Vec<Pixel> {
    render_channel(animator, settings, elapsed, boot_time, telemetry, 10, true)
}

fn render_channel(
    animator: &mut Animator,
    settings: &Settings,
    elapsed: f64,
    boot_time: Option<f64>,
    telemetry: Option<&TelemetryStatus>,
    count: usize,
    wheel: bool,
) -> Vec<Pixel> {
    let count = count.clamp(1, 32);
    match mode(settings, boot_time, telemetry) {
        Mode::Startup => return boot(settings, boot_time.unwrap_or(0.), count),
        Mode::Standby => return standby(settings, elapsed, count),
        Mode::WaitingForTelemetry => return vec![OFF; count],
        Mode::Telemetry => {}
    }
    let sample = telemetry.expect("telemetry mode requires a sample");
    let brightness = f64::from(settings.brightness) / 100.;
    let rpm = sample.rpm.unwrap_or(0);
    let (left_active, right_active) = sample.turns.unwrap_or((sample.left, sample.right));
    let signal = scale(
        super::INDICATOR_GREEN,
        f64::from(settings.indicator_brightness) / 100. * brightness,
    );
    let signalling =
        |index| (index <= (count - 1) / 2 && sample.left) || (index >= count / 2 && sample.right);
    if !wheel && settings.indicators && settings.indicator_priority && (left_active || right_active)
    {
        return (0..count)
            .map(|index| if signalling(index) { signal } else { OFF })
            .collect();
    }

    let limiting = animator.limiter(settings, sample);
    let mut frame: Vec<Pixel> = if limiting {
        (0..count)
            .map(|i| limiter_pixel(settings, i, count, elapsed))
            .collect()
    } else {
        let max = sample
            .max_rpm
            .unwrap_or(settings.max_rpm)
            .max(settings.idle_rpm + 1);
        let fraction =
            f64::from(rpm.saturating_sub(settings.idle_rpm)) / f64::from(max - settings.idle_rpm);
        let travel = fraction.clamp(0., 1.) * count as f64;
        (0..count)
            .map(|i| {
                let j = if settings.reverse { count - 1 - i } else { i };
                let led = if (j as f64) < travel {
                    if settings.palette_in_telemetry {
                        settings
                            .wheel_palette
                            .get(j * 10 / count)
                            .map_or(OFF, |value| colour(value))
                    } else {
                        hue(120. * (1. - j as f64 / count as f64))
                    }
                } else {
                    OFF
                };
                let coverage = if wheel {
                    (travel - j as f64).clamp(0., 1.)
                } else {
                    1.
                };
                scale(led, brightness * coverage)
            })
            .collect()
    };

    if !wheel {
        if settings.indicators && !limiting {
            for (i, pixel) in frame.iter_mut().enumerate() {
                if signalling(i) {
                    *pixel = signal;
                }
            }
        }
        return frame;
    }

    if let Some(rule) = alerts::winner(settings.rules_for(sample), sample, false) {
        frame = alerts::bar(rule, sample, elapsed, brightness, count);
    }

    // The redline flash has the whole bar to itself.
    if !limiting {
        alerts::overlay(
            settings.rules_for(sample),
            sample,
            elapsed,
            brightness,
            &mut frame,
        );
    }

    // Turn signals go on top, each on its own half of the bar.
    if settings.indicators {
        let duration = f64::from(settings.indicator_duration_ms) / 1000.;
        for (right, side, lit, active) in [
            (false, &mut animator.left, sample.left, left_active),
            (true, &mut animator.right, sample.right, right_active),
        ] {
            let progress = side.progress(lit, elapsed, duration, settings.indicator_adaptive);
            if !active && !lit {
                continue;
            }
            let levels = progress.map_or([0.; indicators::SIDE], |progress| {
                indicators::steps(
                    settings.indicator_animation,
                    usize::from(settings.indicator_leds),
                    settings.indicator_end_flash,
                    progress,
                )
            });
            let offset = if right { indicators::SIDE } else { 0 };
            // While the lamp is dark the side stays reserved, if asked to.
            let reserve = settings.indicator_priority && (lit || sample.turns.is_some());
            for (step, level) in levels.into_iter().enumerate() {
                let led = offset + indicators::position(right, settings.indicator_outside_in, step);
                if level > 0. {
                    frame[led] = scale(signal, level);
                } else if reserve {
                    frame[led] = OFF;
                }
            }
        }
    }
    frame
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_redline_flash_lights_up_and_moves() {
        let mut settings = Settings::default();
        for (style, name) in LIMITER_STYLES.iter().enumerate() {
            settings.redline_style = style as u8;
            let frames: Vec<Vec<Pixel>> = (0..120)
                .map(|step| {
                    (0..10)
                        .map(|i| limiter_pixel(&settings, i, 10, f64::from(step) / 60.))
                        .collect()
                })
                .collect();
            assert!(frames.iter().flatten().any(|&pixel| pixel != OFF), "{name}");
            let moves = frames.windows(2).any(|pair| pair[0] != pair[1]);
            assert_eq!(moves, *name != "Solid red", "{name}");
        }
    }

    #[test]
    fn startup_ends_with_one_light_showing_the_status() {
        let mut settings = Settings {
            startup_brightness: 100,
            ..Settings::default()
        };
        for &startup in crate::lighting::STARTUP {
            settings.startup = startup.into();
            if startup == "No Animation" {
                assert_eq!(startup_duration(&settings), 0.);
                assert!(render_button_startup(&settings, 14, 0.).is_none());
                continue;
            }
            let ready = startup_duration(&settings) - READY_SECONDS + 0.01;
            assert_eq!(
                boot(&settings, ready, 10),
                vec![[0, 255, 0]; 10],
                "{startup}"
            );
            assert_eq!(
                render_button_startup(&settings, 14, ready),
                Some(vec![[0, 255, 0]; 14]),
                "{startup}"
            );
            assert!(render_button_startup(&settings, 14, 600.).is_none());
            // Steady for the whole half second, in the colour of the rig's state.
            settings.ready_colour = Some(READY_ATTENTION);
            for later in [0.0, 0.2, 0.45] {
                assert_eq!(
                    boot(&settings, ready + later, 10),
                    vec![READY_ATTENTION; 10]
                );
            }
            settings.ready_colour = None;
        }
    }

    #[test]
    fn startup_and_standby_share_a_renderer_across_output_sizes() {
        let settings = Settings::default();
        assert_eq!(render(&settings, 0., Some(0.), None, 10)[9], [153, 0, 153]);
        assert_eq!(
            render(&settings, 0., Some(2.2), None, 2),
            vec![[0, 191, 0]; 2]
        );
        assert_eq!(
            render(&settings, 10., None, None, 2),
            vec![[153, 0, 153]; 2]
        );
    }
    #[test]
    fn every_standby_and_startup_effect_renders_on_wheel_and_ambient() {
        let mut settings = Settings::default();
        for &effect in crate::lighting::EFFECTS {
            settings.effect = effect.into();
            for time in [0.0, 0.5, 1.25, 4.0] {
                let wheel = render_wheel(&settings, time, None, None);
                assert_eq!(wheel, render(&settings, time, None, None, 10), "{effect}");
                for count in [1, 6, 32] {
                    assert_eq!(render(&settings, time, None, None, count).len(), count);
                }
            }
        }
        settings.startup_sequence = "#FF0000@500;#0000FF@500".into();
        for &startup in crate::lighting::STARTUP {
            settings.startup = startup.into();
            for progress in [0.0, 0.25, 0.75, 1.0] {
                let elapsed = startup_duration(&settings) * progress;
                let boot = Some(elapsed);
                let wheel = render_wheel(&settings, elapsed, boot, None);
                assert_eq!(
                    wheel,
                    render(&settings, elapsed, boot, None, 10),
                    "{startup}"
                );
                for count in [1, 6, 32] {
                    assert_eq!(render(&settings, elapsed, boot, None, count).len(), count);
                }
            }
        }
    }

    #[test]
    fn active_game_preempts_boot_and_idle_rpm_stays_out_of_standby() {
        let settings = Settings::default();
        let mut sample = TelemetryStatus::default_status();
        sample.engine_ready = true;
        sample.active_game = Some("F1® 25".into());
        assert_eq!(
            mode(&settings, Some(0.), Some(&sample)),
            Mode::WaitingForTelemetry
        );
        assert_eq!(
            render(&settings, 0., Some(0.), Some(&sample), 10),
            vec![OFF; 10]
        );
        sample.connected = true;
        sample.rpm = Some(settings.idle_rpm);
        assert_eq!(mode(&settings, Some(0.), Some(&sample)), Mode::Telemetry);
        assert_eq!(
            render(&settings, 0., Some(0.), Some(&sample), 10),
            vec![OFF; 10]
        );
        sample.connected = false;
        sample.active_game = None;
        assert_eq!(mode(&settings, None, Some(&sample)), Mode::Standby);
    }

    #[test]
    fn wheel_indicator_keeps_rpm_visible_on_the_other_side() {
        let settings = Settings {
            redline_flash: false,
            ..Settings::default()
        };
        let mut sample = TelemetryStatus::default_status();
        sample.connected = true;
        sample.rpm = Some(2000);
        sample.max_rpm = Some(2200);
        sample.turns = Some((true, false));
        let dark_phase = render_wheel(&settings, 0.0, None, Some(&sample));
        assert_eq!(&dark_phase[..5], &[OFF; 5]);
        assert_ne!(dark_phase[5], OFF);

        sample.left = true;
        let lit_phase = render_wheel(&settings, 0.0, None, Some(&sample));
        assert_ne!(lit_phase[0], OFF);
        assert_eq!(&dark_phase[5..], &lit_phase[5..]);
    }

    #[test]
    fn flashes_red_at_ninety_percent_of_live_max_rpm() {
        let mut settings = Settings::default();
        let mut sample = TelemetryStatus::default_status();
        sample.connected = true;
        sample.max_rpm = Some(2200);
        sample.rpm = Some(1979);
        assert_eq!(redline_rpm(&settings, &sample), 1980);
        assert_ne!(
            render(&settings, 0., None, Some(&sample), 10),
            vec![[191, 0, 0]; 10]
        );
        sample.rpm = Some(1980);
        assert_eq!(
            render(&settings, 0., None, Some(&sample), 10),
            vec![[191, 0, 0]; 10]
        );
        assert_eq!(
            render(&settings, 0.20, None, Some(&sample), 10),
            vec![OFF; 10]
        );
        settings.redline_percent = 95;
        assert_eq!(redline_rpm(&settings, &sample), 2090);
        sample.max_rpm = None;
        assert_eq!(redline_rpm(&settings, &sample), 7600);
        settings.redline_flash = false;
        sample.rpm = Some(8000);
        assert_ne!(
            render(&settings, 0., None, Some(&sample), 10),
            vec![[191, 0, 0]; 10]
        );
    }
}

#[cfg(test)]
mod catalogue_tests {
    use super::*;

    fn lights_up(mut frame: impl FnMut(f64) -> Vec<Pixel>) -> bool {
        (0..200).any(|tick| frame(f64::from(tick) * 0.05).iter().any(|led| *led != OFF))
    }

    #[test]
    fn every_listed_effect_lights_something() {
        let mut settings = Settings::default();
        for name in super::super::EFFECTS
            .iter()
            .filter(|name| **name != "LED Off")
        {
            settings.effect = (*name).into();
            assert!(lights_up(|t| standby(&settings, t, 10)), "idle {name}");
        }
        for name in super::super::STARTUP {
            if *name == "No Animation" {
                continue;
            }
            settings.startup = (*name).into();
            assert!(lights_up(|t| boot(&settings, t, 10)), "startup {name}");
        }
        let stored = [[200, 40, 90]; 14];
        for name in &BUTTON_EFFECTS[1..] {
            settings.button_effect = (*name).into();
            let sample = rev_sweep(&settings, 1.5);
            assert!(
                lights_up(
                    |t| render_buttons(&settings, &stored, t, Some(&sample)).expect("an animation")
                ),
                "buttons {name}"
            );
        }
    }

    #[test]
    fn random_colours_change_every_cycle() {
        let mut settings = Settings {
            effect: "Breathing".into(),
            random_colours: true,
            brightness: 100,
            intensity: 1.,
            ..Settings::default()
        };
        // Full brightness comes half a second into each two second breath.
        let first = standby(&settings, 0.5, 10);
        let next = standby(&settings, 2.5, 10);
        assert_ne!(first, next);
        settings.random_colours = false;
        assert_eq!(standby(&settings, 0.5, 10), standby(&settings, 2.5, 10));

        settings.button_effect = "Fill sweep".into();
        settings.button_random = true;
        settings.button_two_colours = false;
        let stored = [[10, 10, 10]; 14];
        let lit = |t| render_buttons(&settings, &stored, t, None).unwrap();
        assert_ne!(lit(2.4)[0], stored[0]);
        assert_ne!(lit(2.4)[0], lit(7.2)[0]);
    }

    #[test]
    fn two_colour_buttons_take_turns_and_trade_places() {
        let settings = Settings {
            button_effect: "Alternating fade".into(),
            button_random: true,
            ..Settings::default()
        };
        let stored = [[10, 10, 10]; 14];
        let (blue, pink) = ([0, 221, 255], [255, 47, 176]);
        let at = |t| render_buttons(&settings, &stored, t, None).unwrap();
        assert_eq!((at(0.)[0], at(0.)[1]), (blue, pink));
        assert_eq!((at(1.)[0], at(1.)[1]), (pink, blue));
    }

    #[test]
    fn truck_buttons_follow_the_ignition() {
        let settings = Settings {
            telemetry: true,
            ..Settings::default()
        };
        let stored = [[200, 100, 0]; 4];
        let buttons = |ignition: f32, engine: f32| {
            let mut sample = TelemetryStatus::default_status();
            sample.connected = true;
            sample.extra.insert("Ignition on".into(), ignition);
            sample.extra.insert("Engine running".into(), engine);
            render_buttons(&settings, &stored, 0., Some(&sample))
        };
        assert_eq!(buttons(0., 0.), Some(vec![OFF; 4]));
        let dimmed = buttons(1., 0.).unwrap();
        assert_eq!(dimmed[0], scale([0, 221, 255], 0.4));
        // Running: the driving colours, not the idle animation.
        assert_eq!(
            buttons(1., 1.).unwrap()[..2],
            [[0, 221, 255], [255, 47, 176]]
        );
    }

    #[test]
    fn buttons_given_the_parking_lights_go_dark_without_them() {
        let mut rule = alerts::Rule::named("Parking Lights");
        rule.enabled = true;
        rule.target = "Buttons".into();
        let settings = Settings {
            telemetry: true,
            telemetry_effects: vec![rule],
            ..Settings::default()
        };
        let stored = [[200, 100, 0]; 4];
        let mut sample = TelemetryStatus::default_status();
        sample.connected = true;
        sample.extra.insert("Parking lights".into(), 0.);
        let buttons = |sample: &TelemetryStatus| {
            render_buttons(&settings, &stored, 0., Some(sample)).unwrap()
        };
        assert_eq!(buttons(&sample), vec![OFF; 4]);
        sample.extra.insert("Parking lights".into(), 1.);
        assert_eq!(buttons(&sample), vec![[255, 170, 0]; 4]);
    }

    #[test]
    fn a_bounce_reaches_both_empty_and_full() {
        assert_eq!(bounce(0., 14), 0);
        assert_eq!(bounce(2.4, 14), 14);
        assert_eq!(bounce(4.8, 14), 0);
    }
}
