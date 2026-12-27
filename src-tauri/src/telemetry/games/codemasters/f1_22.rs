use crate::telemetry::f1::{Format, F1_21_LAYOUT};

pub(in crate::telemetry) const GAME: (&str, Format) = (
    "F1® 22",
    Format {
        year: 2022,
        ..F1_21_LAYOUT
    },
);
