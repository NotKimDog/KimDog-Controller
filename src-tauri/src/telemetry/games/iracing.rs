use crate::telemetry::{
    float, gear, int, mapping, rpm, speed, DriverInputs, NativeChannel, Sample,
};
use std::cell::RefCell;

const MAPPING: &str = r"Local\IRSDKMemMapFileName";
const HEADER: usize = 112;
const VARIABLE: usize = 144;
const MAX_OFFSET: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Row {
    tick: i32,
    offset: usize,
    size: usize,
}

fn latest_row(header: &[u8]) -> Option<Row> {
    if header.len() < HEADER || int(header, 0) < 1 || int(header, 4) & 1 == 0 {
        return None;
    }
    let count = usize::try_from(int(header, 32))
        .ok()
        .filter(|count| (1..=4).contains(count))?;
    let size = usize::try_from(int(header, 36))
        .ok()
        .filter(|size| (4..=256 * 1024).contains(size))?;
    (0..count)
        .filter_map(|index| {
            let base = 48 + index * 16;
            Some(Row {
                tick: int(header, base),
                offset: usize::try_from(int(header, base + 4))
                    .ok()
                    .filter(|at| *at >= HEADER && at + size <= MAX_OFFSET)?,
                size,
            })
        })
        .max_by(|a, b| a.tick.cmp(&b.tick))
}

struct Field {
    id: String,
    label: String,
    unit: String,
    offset: usize,
    kind: i32,
    size: usize,
    count: usize,
}

impl Field {
    fn value(&self, row: &[u8], index: usize) -> Option<f64> {
        let at = self.offset + index * self.size;
        let value = match self.kind {
            1 => f64::from(u8::from(row[at] != 0)),
            2 => f64::from(int(row, at)),
            3 => f64::from(u32::from_le_bytes(crate::telemetry::bytes(row, at))),
            4 => f64::from(float(row, at)),
            5 => f64::from_le_bytes(crate::telemetry::bytes(row, at)),
            _ => return None,
        };
        value.is_finite().then_some(value)
    }
}

fn sdk_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes.split(|&byte| byte == 0).next().unwrap_or_default())
        .trim()
        .to_owned()
}

#[derive(Default)]
struct Layout {
    key: Option<(i32, i32, i32, i32, usize)>,
    rpm: Option<usize>,
    speed: Option<usize>,
    gear: Option<usize>,
    max_rpm: Option<u32>,
    fields: Vec<Field>,
    inputs: [Option<usize>; 3],
}

thread_local! {
    static CACHED: RefCell<Layout> = RefCell::new(Layout::default());
}

impl Layout {
    fn from_variables(data: &[u8], row_size: usize) -> Self {
        let mut layout = Self::default();
        for field in data.chunks_exact(VARIABLE) {
            let kind = int(field, 0);
            let size = match kind {
                1 => 1,
                2..=4 => 4,
                5 => 8,
                _ => continue,
            };
            let (Ok(offset), Ok(count)) = (
                usize::try_from(int(field, 4)),
                usize::try_from(int(field, 8)),
            ) else {
                continue;
            };
            if count == 0 || offset > row_size || count > (row_size - offset) / size {
                continue;
            }
            let id = sdk_text(&field[16..48]);
            if id.is_empty() {
                continue;
            }
            if count == 1 {
                match (id.as_str(), kind) {
                    ("RPM", 4) => layout.rpm = Some(offset),
                    ("Speed", 4) => layout.speed = Some(offset),
                    ("Gear", 2) => layout.gear = Some(offset),
                    ("Throttle", 4) => layout.inputs[0] = Some(offset),
                    ("Brake", 4) => layout.inputs[1] = Some(offset),
                    ("Clutch", 4) => layout.inputs[2] = Some(offset),
                    _ => {}
                }
            }
            let description = sdk_text(&field[48..112]);
            let label = if description.is_empty() {
                id.clone()
            } else {
                description
            };
            layout.fields.push(Field {
                id,
                label,
                unit: sdk_text(&field[112..144]),
                offset,
                kind,
                size,
                count,
            });
        }
        layout
    }

    fn sample(&self, row: &[u8], tick: i32) -> Option<Sample> {
        let pedal = |index: usize| {
            self.inputs[index]
                .map(|offset| float(row, offset))
                .filter(|value| (0.0..=1.0).contains(value))
        };
        // Single values first, then your car's lists, then the per-car lists
        // (CarIdx…), so other drivers cannot crowd out your own channels.
        let others = |field: &&Field| field.count > 1 && field.id.starts_with("CarIdx");
        let native_channels = self
            .fields
            .iter()
            .filter(|field| field.count == 1)
            .chain(
                self.fields
                    .iter()
                    .filter(|field| field.count > 1 && !others(field)),
            )
            .chain(self.fields.iter().filter(others))
            .flat_map(|field| {
                (0..field.count.min(64)).filter_map(move |index| {
                    let value = field.value(row, index)?;
                    let (id, label) = if field.count == 1 {
                        (field.id.clone(), field.label.clone())
                    } else {
                        (
                            format!("{}[{index}]", field.id),
                            format!("{} [{index}]", field.label),
                        )
                    };
                    Some(NativeChannel {
                        id,
                        label,
                        unit: field.unit.clone(),
                        value,
                    })
                })
            })
            .take(512)
            .collect();
        Some(Sample {
            native_channels,
            inputs: DriverInputs {
                throttle: pedal(0),
                brake: pedal(1),
                clutch: pedal(2),
                steering: None,
            },
            sequence: tick as u64,
            rpm: rpm(float(row, self.rpm?)),
            speed_kmh: speed(float(row, self.speed?)),
            gear: gear(int(row, self.gear?)),
            max_rpm: self.max_rpm,
            ..Sample::default()
        })
    }
}

fn redline(data: &[u8]) -> Option<u32> {
    let text = String::from_utf8_lossy(data);
    text.lines().find_map(|line| {
        let value = line.trim().strip_prefix("DriverCarRedLine:")?;
        rpm(value.trim().parse().ok()?).filter(|r| *r >= 500)
    })
}

pub(super) fn reset() {
    CACHED.with(|cached| *cached.borrow_mut() = Layout::default());
}

pub(super) fn read() -> Option<Sample> {
    let Some(header) = mapping::read(MAPPING, HEADER) else {
        reset();
        return None;
    };
    let row = latest_row(&header)?;
    let key = (
        int(&header, 12),
        int(&header, 20),
        int(&header, 24),
        int(&header, 28),
        row.size,
    );
    CACHED.with(|cached| {
        let mut layout = cached.borrow_mut();
        if layout.key != Some(key) {
            let (count, offset) = (usize::try_from(key.2).ok()?, usize::try_from(key.3).ok()?);
            if count == 0
                || count > 4096
                || offset < HEADER
                || offset + count * VARIABLE > MAX_OFFSET
            {
                return None;
            }
            let variables = mapping::read_range(MAPPING, offset, count * VARIABLE)?;
            *layout = Layout::from_variables(&variables, row.size);
            layout.max_rpm = usize::try_from(key.1)
                .ok()
                .filter(|offset| (HEADER..MAX_OFFSET).contains(offset))
                .zip(
                    usize::try_from(int(&header, 16))
                        .ok()
                        .filter(|len| (1..=1024 * 1024).contains(len)),
                )
                .filter(|(offset, len)| offset + len <= MAX_OFFSET)
                .and_then(|(offset, len)| mapping::read_range(MAPPING, offset, len))
                .and_then(|data| redline(&data));
            layout.key = Some(key);
        }
        let data = mapping::read_range(MAPPING, row.offset, row.size)?;
        let next_header = mapping::read(MAPPING, HEADER)?;
        // A newer row can be published while we read; only reject if our slot was overwritten.
        if int(&next_header, 4) & 1 == 0
            || !next_header[48..].chunks_exact(16).any(|slot| {
                int(slot, 0) == row.tick && usize::try_from(int(slot, 4)).ok() == Some(row.offset)
            })
        {
            return None;
        }
        layout.sample(&data, row.tick)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_newest_row_and_named_scalar_channels() {
        let mut header = [0u8; HEADER];
        for (at, value) in [
            (0, 1i32),
            (4, 1),
            (32, 2),
            (36, 12),
            (48, 8),
            (52, 200),
            (64, 9),
            (68, 240),
        ] {
            header[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        assert_eq!(
            latest_row(&header).map(|row| (row.tick, row.offset)),
            Some((9, 240))
        );
        let mut variables = [0u8; VARIABLE * 3];
        for (index, (name, ty)) in [
            (b"Gear".as_slice(), 2i32),
            (b"RPM".as_slice(), 4),
            (b"Speed".as_slice(), 4),
        ]
        .into_iter()
        .enumerate()
        {
            let field = &mut variables[index * VARIABLE..][..VARIABLE];
            field[..4].copy_from_slice(&ty.to_le_bytes());
            field[4..8].copy_from_slice(&(index as i32 * 4).to_le_bytes());
            field[8..12].copy_from_slice(&1i32.to_le_bytes());
            field[16..16 + name.len()].copy_from_slice(name);
        }
        let mut layout = Layout::from_variables(&variables, 12);
        layout.max_rpm = redline(b"DriverInfo:\n DriverCarRedLine: 8000\n");
        let mut data = Vec::new();
        data.extend(4i32.to_le_bytes());
        data.extend(6200f32.to_le_bytes());
        data.extend(50f32.to_le_bytes());
        let sample = layout.sample(&data, 9).unwrap();
        assert_eq!(
            sample
                .native_channels
                .iter()
                .find(|channel| channel.id == "Speed")
                .unwrap()
                .value,
            50.0
        );
        assert_eq!(
            (sample.rpm, sample.max_rpm, sample.gear, sample.speed_kmh),
            (Some(6200), Some(8000), Some(4), Some(180.0))
        );
    }
}
