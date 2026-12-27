//! Calibrations.

use super::*;

/// One write of a calibration: the command id and what it carries.
pub(super) type Step = (u8, &'static [u8]);

/// What a device can be calibrated for, and the writes that start and finish it.
pub(super) struct Calibration {
    pub(super) name: &'static str,
    pub(super) how: &'static str,
    pub(super) group: u8,
    pub(super) start: &'static [Step],
    pub(super) stop: &'static [Step],
}

/// Pedals, handbrake and shifter carry the same two bytes either way.
pub(super) const fn simple(
    name: &'static str,
    how: &'static str,
    group: u8,
    start: &'static [Step],
    stop: &'static [Step],
) -> Calibration {
    Calibration {
        name,
        how,
        group,
        start,
        stop,
    }
}

pub(super) fn calibrations(kind: &DeviceKind) -> &'static [Calibration] {
    match kind {
        DeviceKind::Pedals => {
            const PEDALS: &[Calibration] = &[
                simple(
                    "Throttle",
                    "Press the throttle all the way down once, then let go.",
                    38,
                    &[(12, &[0, 1])],
                    &[(16, &[0, 1])],
                ),
                simple(
                    "Brake",
                    "Press the brake as hard as you ever would once, then let go.",
                    38,
                    &[(13, &[0, 1])],
                    &[(17, &[0, 1])],
                ),
                simple(
                    "Clutch",
                    "Press the clutch all the way down once, then let go.",
                    38,
                    &[(14, &[0, 1])],
                    &[(18, &[0, 1])],
                ),
            ];
            PEDALS
        }
        DeviceKind::Handbrake => {
            const HANDBRAKE: &[Calibration] = &[simple(
                "Handbrake",
                "Pull the handbrake fully once, then release it.",
                94,
                &[(3, &[0, 1])],
                &[(4, &[0, 1])],
            )];
            HANDBRAKE
        }
        DeviceKind::Shifter => {
            const SHIFTER: &[Calibration] = &[simple(
                "Shifter",
                "Shift into reverse, then 7th, then reverse again, then neutral.",
                84,
                &[(3, &[0, 1])],
                &[(4, &[0, 1])],
            )];
            SHIFTER
        }
        // The values Boxflat, the open-source MOZA driver for Linux, sends.
        DeviceKind::Wheel => {
            const PADDLES: &[Calibration] = &[simple(
                "Clutch paddles",
                "Pull both clutch paddles all the way in, then let go.",
                RIM_REGISTER.1,
                &[(8, &[5])],
                &[(8, &[1]), (8, &[2])],
            )];
            PADDLES
        }
        _ => &[],
    }
}
