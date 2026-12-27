use crate::telemetry::f1::{Format, MODERN};

pub(in crate::telemetry) const GAME: (&str, Format) = (
    "F1® 25",
    Format {
        year: 2025,
        ..MODERN
    },
);
