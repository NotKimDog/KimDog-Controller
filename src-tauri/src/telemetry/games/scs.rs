use crate::telemetry::{bytes, float, gear, int, mapping, rpm, speed, Sample};

pub(super) fn read(game: i32) -> Option<Sample> {
    let data = mapping::read(r"Local\SCSTelemetry", 21600)?;
    decode_scs(&data, game)
}

pub(in crate::telemetry) fn decode_scs(data: &[u8], game: i32) -> Option<Sample> {
    if data.len() != 21600
        || data[0] == 0
        || data[4] != 0
        || int(data, 40) != 12
        || int(data, 52) != game
    {
        return None;
    }
    let sequence = u64::from_le_bytes(bytes(data, 8));
    if sequence == 0 {
        return None;
    }
    Some(Sample {
        sequence,
        rpm: rpm(float(data, 952)),
        max_rpm: rpm(float(data, 740)).filter(|r| *r >= 500),
        speed_kmh: speed(float(data, 948)),
        gear: gear(int(data, 504)),
        left: data[1580] != 0,
        right: data[1581] != 0,
        turns: Some((data[1578] != 0, data[1579] != 0)),
        truck_lights: Some(if data[1583] != 0 {
            2
        } else if data[1582] != 0 {
            1
        } else {
            0
        }),
        truck_wipers: Some(data[1577] != 0),
        selectors: [
            (int(data, 84) >= 1).then(|| data[1606] != 0),
            (int(data, 84) >= 2).then(|| data[1607] != 0),
        ],
    })
}
