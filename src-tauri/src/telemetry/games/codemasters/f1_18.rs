use crate::telemetry::f1::Format;

pub(in crate::telemetry) const GAME: (&str, Format) = (
    "F1 2018",
    Format {
        year: 2018,
        header: 21,
        player: 20,
        frame: 16,
        version: 2,
        cars: 20,
        telemetry: 53,
        tail: 4,
        status: 52,
        gear: 6,
        max_rpm: 13,
    },
);
