//! Pedals settings.

use super::*;

pub(super) const PEDAL_REGISTER: (u8, u8) = (35, 36);
macro_rules! pedal {
    ($name:literal, $group:literal, $dir:literal, $min:literal, $max:literal, $y:expr) => {
        [
            item(
                concat!($name, "Direction"),
                $group,
                "Direction",
                PEDAL_REGISTER,
                &[$dir],
                2,
                AXIS_DIRECTION,
            ),
            item(
                concat!($name, "Min"),
                $group,
                "Range start",
                PEDAL_REGISTER,
                &[$min],
                2,
                range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
            ),
            item(
                concat!($name, "Max"),
                $group,
                "Range end",
                PEDAL_REGISTER,
                &[$max],
                2,
                range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
            ),
            item(
                concat!($name, "Y1"),
                $group,
                "Curve at 20%",
                PEDAL_REGISTER,
                &[$y[0]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y2"),
                $group,
                "Curve at 40%",
                PEDAL_REGISTER,
                &[$y[1]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y3"),
                $group,
                "Curve at 60%",
                PEDAL_REGISTER,
                &[$y[2]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y4"),
                $group,
                "Curve at 80%",
                PEDAL_REGISTER,
                &[$y[3]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y5"),
                $group,
                "Curve at 100%",
                PEDAL_REGISTER,
                &[$y[4]],
                4,
                percent_float(),
            ),
        ]
    };
}
pub(super) static THROTTLE: [Item; 8] =
    pedal!("throttle", "Throttle", 1, 2, 3, [14, 15, 16, 17, 27]);
pub(super) static BRAKE: [Item; 8] = pedal!("brake", "Brake", 4, 5, 6, [18, 19, 20, 21, 28]);
pub(super) static CLUTCH: [Item; 8] = pedal!("clutch", "Clutch", 7, 8, 9, [22, 23, 24, 25, 29]);
pub(super) static BRAKE_SENSOR: [Item; 1] = [item(
    "brakeSensor",
    "Brake",
    "Load cell share",
    PEDAL_REGISTER,
    &[26],
    4,
    percent_float(),
)];
