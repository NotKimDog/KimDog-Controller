use crate::telemetry::f1::{Format, MODERN};

pub(super) const GAME: (&str, Format) = (
    "F1® 23",
    Format {
        year: 2023,
        ..MODERN
    },
);
