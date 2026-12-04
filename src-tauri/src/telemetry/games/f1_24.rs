use crate::telemetry::f1::{Format, MODERN};

pub(super) const GAME: (&str, Format) = (
    "F1® 24",
    Format {
        year: 2024,
        ..MODERN
    },
);
