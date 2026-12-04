use crate::telemetry::f1::{Format, MODERN};

pub(super) const GAME: (&str, Format) = (
    "F1® 25",
    Format {
        year: 2025,
        ..MODERN
    },
);
