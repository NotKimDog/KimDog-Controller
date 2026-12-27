use crate::telemetry::f1::{Format, MODERN};

pub(in crate::telemetry) const GAME: (&str, Format) = (
    "F1® 24",
    Format {
        year: 2024,
        ..MODERN
    },
);
