use crate::telemetry::f1::{Format, F1_21_LAYOUT};

pub(in crate::telemetry) const GAME: (&str, Format) = (
    "F1 2020",
    Format {
        year: 2020,
        telemetry: 58,
        tail: 7,
        status: 60,
        ..F1_21_LAYOUT
    },
);
