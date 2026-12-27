use crate::telemetry::f1::{Format, F1_21_LAYOUT};

pub(in crate::telemetry) const GAME: (&str, Format) = (
    "F1 2019",
    Format {
        year: 2019,
        header: 23,
        cars: 20,
        telemetry: 66,
        tail: 4,
        status: 56,
        ..F1_21_LAYOUT
    },
);
