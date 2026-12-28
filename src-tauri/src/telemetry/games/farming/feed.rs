use crate::telemetry::{
    feed_status, games, gear, rpm, selected_game, DriverInputs, FeedState, Sample,
};
use std::sync::Weak;
use std::time::{Duration, Instant};

pub(in crate::telemetry) struct Feed {
    pub year: u64,
    pub pipe: &'static str,
    pub decode: fn(serde_json::Value) -> Option<Sample>,
}

#[derive(Default)]
struct FarmingFrames {
    buffer: Vec<u8>,
    previous_sequence: Option<u64>,
    malformed_frames: u64,
}

impl FarmingFrames {
    fn mark_disconnected(last: &mut Option<(Instant, Sample)>, now: Instant) {
        if let Some((received, _)) = last {
            if let Some(weak_since) = now.checked_sub(Duration::from_millis(900)) {
                *received = (*received).min(weak_since);
            }
        }
    }

    fn push(&mut self, chunk: &[u8], source: &Feed, last: &mut Option<(Instant, Sample)>) -> bool {
        self.buffer.extend_from_slice(chunk);
        if self.buffer.len() > 1_048_576 {
            return false;
        }
        let Some(end) = self.buffer.iter().rposition(|byte| *byte == b'\n') else {
            return true;
        };
        for line in self.buffer[..end].split(|byte| *byte == b'\n') {
            if line.is_empty() {
                continue;
            }
            let decoded = String::from_utf8_lossy(line);
            let data: serde_json::Value = match serde_json::from_str(&decoded) {
                Ok(data) => data,
                Err(error) => {
                    self.malformed_frames += 1;
                    if self.malformed_frames.is_power_of_two() {
                        tracing::warn!(year = source.year, skipped = self.malformed_frames, %error, "Skipped a malformed farming telemetry record");
                    }
                    continue;
                }
            };
            let Some(sample) = (source.decode)(data) else {
                continue;
            };
            if self
                .previous_sequence
                .is_some_and(|previous| sample.sequence <= previous)
            {
                continue;
            }
            self.previous_sequence = Some(sample.sequence);
            *last = Some((Instant::now(), sample));
        }
        self.buffer.drain(..=end);
        true
    }
}

pub(in crate::telemetry) fn decode_channels(data: serde_json::Value) -> Option<Sample> {
    if data["schema"].as_u64() != Some(1) {
        return None;
    }
    let sequence = data["sequence"].as_u64().filter(|sequence| *sequence > 0)?;
    let number = |key: &str| {
        data[key]
            .as_f64()
            .map(|value| value as f32)
            .filter(|value| value.is_finite())
    };
    let input = |key, min| number(key).filter(|value| (min..=1.0).contains(value));
    let mut sample = Sample {
        sequence,
        ..Sample::default()
    };
    if data["in_vehicle"].as_bool() == Some(true) {
        sample.left = data["left"].as_bool() == Some(true);
        sample.right = data["right"].as_bool() == Some(true);
        sample.turns = data["left"].as_bool().zip(data["right"].as_bool());
        sample.speed_kmh = number("speed_kmh").map(f32::abs);
        sample.inputs = DriverInputs {
            steering: input("steering", -1.0),
            throttle: input("throttle", 0.0),
            brake: input("brake", 0.0),
            clutch: input("clutch", 0.0),
        };
        if data["engine_on"].as_bool() != Some(false) {
            sample.rpm = number("rpm").and_then(rpm);
            sample.max_rpm = number("max_rpm")
                .and_then(rpm)
                .filter(|value| *value >= 500);
        }
        sample.gear = data["gear"]
            .as_i64()
            .and_then(|value| i32::try_from(value).ok())
            .and_then(gear);
    }
    sample.extra.insert(
        "In vehicle".into(),
        f32::from(u8::from(data["in_vehicle"].as_bool() == Some(true))),
    );
    if let Some(channels) = data["channels"].as_object() {
        for (label, value) in channels.iter().take(1500) {
            match value {
                serde_json::Value::Number(value) => {
                    if let Some(value) = value
                        .as_f64()
                        .map(|value| value as f32)
                        .filter(|value| value.is_finite())
                    {
                        sample.extra.insert(label.clone(), value);
                    }
                }
                serde_json::Value::Bool(value) => {
                    sample
                        .extra
                        .insert(label.clone(), f32::from(u8::from(*value)));
                }
                serde_json::Value::String(value) => {
                    sample.metadata.insert(label.clone(), value.clone());
                }
                _ => {}
            }
        }
    }
    Some(sample)
}

pub(in crate::telemetry) async fn run(app: Weak<crate::state::AppState>) {
    use tokio::{
        io::AsyncReadExt,
        net::windows::named_pipe::ServerOptions,
        time::{sleep, timeout},
    };
    let active = |state: &crate::state::AppState| {
        if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        selected_game(state).filter(|name| games::is_farming(name))
    };
    let mut previous_game = None;
    let mut last = None;
    let publish = |state: &crate::state::AppState, name: &str, last: Option<&(Instant, Sample)>| {
        if active(state).as_deref() == Some(name) {
            *state.telemetry.write() = feed_status(
                name,
                "Waiting for KimDog Telemetry. Enable the mod for this save.",
                last,
                Instant::now(),
            );
        }
    };
    while let Some(state) = app.upgrade() {
        if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let Some(name) = active(&state) else {
            previous_game = None;
            last = None;
            drop(state);
            sleep(Duration::from_millis(200)).await;
            continue;
        };
        if previous_game.as_ref() != Some(&name) {
            previous_game = Some(name.clone());
            last = None;
        }
        publish(&state, &name, last.as_ref());
        drop(state);
        let Some(source) = games::farming_feed(&name) else {
            continue;
        };
        let pipe_name = source.pipe;
        if let Ok(mut pipe) = ServerOptions::new()
            .access_outbound(false)
            .reject_remote_clients(true)
            .first_pipe_instance(true)
            .in_buffer_size(65_536)
            .create(pipe_name)
        {
            let connected = loop {
                match timeout(Duration::from_millis(200), pipe.connect()).await {
                    Ok(result) => break result.is_ok(),
                    Err(_) => {
                        let Some(state) = app.upgrade() else {
                            return;
                        };
                        if active(&state).as_deref() != Some(&name) {
                            break false;
                        }
                        publish(&state, &name, last.as_ref());
                    }
                }
            };
            if !connected {
                sleep(Duration::from_millis(200)).await;
                continue;
            }
            let mut frames = FarmingFrames::default();
            let mut chunk = [0; 4096];
            while let Some(state) = app.upgrade() {
                if active(&state).as_ref() != Some(&name) {
                    break;
                }
                drop(state);
                match timeout(Duration::from_millis(200), pipe.read(&mut chunk)).await {
                    Ok(Ok(n)) if n > 0 => {
                        if !frames.push(&chunk[..n], &source, &mut last) {
                            break;
                        }
                    }
                    Ok(_) => break,
                    Err(_) => {}
                }
                if let Some(state) = app.upgrade() {
                    publish(&state, &name, last.as_ref());
                }
            }
            FarmingFrames::mark_disconnected(&mut last, Instant::now());
            if let Some(state) = app.upgrade() {
                publish(&state, &name, last.as_ref());
            }
        } else if let Some(state) = app.upgrade() {
            if active(&state).as_deref() == Some(&name) {
                let mut status = feed_status(
                    &name,
                    "The local KimDog Controller telemetry pipe is unavailable.",
                    last.as_ref(),
                    Instant::now(),
                );
                if status.feed_state == FeedState::Waiting {
                    status.feed_state = FeedState::Unavailable;
                }
                *state.telemetry.write() = status;
            }
        }
        sleep(Duration::from_millis(125)).await;
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    // The labels the bundled mod sends, with one tank, part, wheel and implement.
    let mut channels = serde_json::Map::new();
    let mut put = |label: String, value: serde_json::Value| channels.insert(label, value);
    for label in [
        "Map",
        "Map ID",
        "Save money",
        "Save timeScale",
        "Save timeScaleMultiplier",
        "Save playTime",
        "Save economicDifficulty",
        "Environment currentDay",
        "Environment currentHour",
        "Environment currentMinute",
        "Environment currentSeason",
        "Environment currentPeriod",
        "Environment dayTime",
        "Air temperature (°C)",
        "Rain intensity",
        "Snow height",
        "Minimum engine speed (RPM)",
        "Engine load (0–1)",
        "Maximum forward speed (km/h)",
        "Fuel use (L/h)",
        "Clutch input (0–1)",
        "Engine gear ratio",
        "Engine gearGroup",
        "Engine currentGearRatio",
        "Engine targetGear",
        "Engine targetGearGroup",
        "Engine lastMotorRpm",
        "Gear display",
        "Engine temperature (°C)",
        "Engine fan",
        "Reverser direction",
        "Cruise control speed (km/h)",
        "Cruise control state",
        "Lights turnLightState",
        "Lights beaconLightsActive",
        "Lights lightsTypesMask",
        "Lights highBeamLightsActive",
        "Lights brakeLightsActive",
        "Lights reverseLightsActive",
    ] {
        let value: serde_json::Value = match label {
            "Map" | "Map ID" => "Text".into(),
            _ => 1.into(),
        };
        put(label.into(), value);
    }
    for label in [
        "Name",
        "Speed (km/h)",
        "Damage (0–1)",
        "Wear (0–1)",
        "Dirt (0–1)",
        "AI active",
        "Implement lowered",
        "Implement switched on",
        "Active farm ID",
        "Price",
        "Resale price",
        "Operating time (s)",
        "isBroken",
        "movingDirection",
        "Tank 1 level (L)",
        "Tank 1 capacity (L)",
        "Tank 1 fill type ID",
        "Tank 1 material",
    ] {
        let value: serde_json::Value = match label {
            "Name" | "Tank 1 material" => "Text".into(),
            _ => 1.into(),
        };
        put(label.into(), value.clone());
        put(format!("Implement 1 {label}"), value);
    }
    for (name, unit) in [
        ("position", "m"),
        ("rotation", "rad"),
        ("velocity", "m/s"),
        ("angular velocity", "rad/s"),
    ] {
        for axis in ["X", "Y", "Z"] {
            put(format!("Component 1 {name} {axis} ({unit})"), 1.into());
        }
    }
    for label in [
        "radius",
        "width",
        "isLeft",
        "steeringAngle",
        "isDriven",
        "isInContact",
        "hasGroundContact",
        "lastColor",
        "lastTerrainValue",
        "wheelSlip",
        "lastSpeed",
        "suspensionTravel",
        "tireGroundFrictionCoeff",
        "driveMode",
    ] {
        put(format!("Wheel 1 {label}"), 1.into());
    }
    decode_channels(serde_json::json!({
        "schema": 1, "sequence": 1, "in_vehicle": true, "left": false, "right": false,
        "speed_kmh": 20, "steering": 0, "throttle": 0, "brake": 0, "clutch": 0,
        "rpm": 1500, "max_rpm": 2200, "gear": 2, "channels": channels
    }))
    .into_iter()
    .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn farming_feed_clears_on_disconnect_and_accepts_the_first_frame_after_reconnect() {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::windows::named_pipe::{ClientOptions, ServerOptions},
            time::timeout,
        };

        tauri::async_runtime::block_on(async {
            timeout(Duration::from_secs(5), async {
                let pipe_name = format!(r"\\.\pipe\KimDog-Farming-Test-{}", uuid::Uuid::new_v4());
                let name = "Farming Simulator 25";
                let source = games::farming_feed(name).unwrap();
                let mut last = None;
                for rpm in [1250, 2000] {
                    let mut pipe = ServerOptions::new().create(&pipe_name).unwrap();
                    let mut client = ClientOptions::new().open(&pipe_name).unwrap();
                    pipe.connect().await.unwrap();

                    let mut frames = FarmingFrames::default();
                    let mut frame =
                        format!(r#"{{"schema":1,"game":25,"sequence":1,"in_vehicle":true,"rpm":{rpm},"speed_kmh":20,"channels":{{"Fuel (L)":70,"Map":"Test farm"}}}}"#);
                    frame.push('\n');
                    let (first, second) = frame.as_bytes().split_at(20);
                    let mut partial = [0; 20];
                    client.write_all(first).await.unwrap();
                    pipe.read_exact(&mut partial).await.unwrap();
                    assert!(frames.push(&partial, &source, &mut last));
                    assert!(last
                        .as_ref()
                        .is_none_or(|(_, sample)| sample.rpm != Some(rpm)));

                    let mut tail = vec![0; second.len()];
                    client.write_all(second).await.unwrap();
                    pipe.read_exact(&mut tail).await.unwrap();
                    assert!(frames.push(&tail, &source, &mut last));
                    let live = feed_status(name, "", last.as_ref(), Instant::now());
                    assert_eq!(live.feed_state, FeedState::Connected);
                    assert_eq!(live.rpm, Some(rpm));
                    assert_eq!(live.speed_kmh, Some(20.0));
                    assert_eq!(live.extra["Fuel (L)"], 70.0);
                    assert_eq!(live.metadata["Map"], "Test farm");

                    drop(client);
                    match pipe.read(&mut partial).await {
                        Ok(0) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
                        other => panic!("Expected a disconnected pipe, got {other:?}"),
                    }
                    let now = Instant::now();
                    FarmingFrames::mark_disconnected(&mut last, now);
                    let interrupted = feed_status(name, "", last.as_ref(), now);
                    assert_eq!(interrupted.feed_state, FeedState::Weak);
                    assert_eq!(interrupted.rpm, Some(rpm));
                    let lost = feed_status(name, "", last.as_ref(), now + Duration::from_secs(4));
                    assert_eq!(lost.feed_state, FeedState::Lost);
                }
            })
            .await
            .expect("Farming Simulator pipe test timed out");
        });
    }

    use super::*;

    #[test]
    fn farming_pipe_recovers_after_bad_records_and_invalid_text() {
        let mut frames = FarmingFrames::default();
        let mut last = None;
        let data = b"broken\n{\"schema\":1,\"game\":25,\"sequence\":3,\"in_vehicle\":true,\"rpm\":1800,\"channels\":{\"Map\":\"Farm \xff\"}}\n";
        let fs22 = games::farming_feed("Farming Simulator 22").unwrap();
        assert!(frames.push(data, &fs22, &mut last));
        assert!(last.is_none());
        let fs25 = games::farming_feed("Farming Simulator 25").unwrap();
        assert!(frames.push(data, &fs25, &mut last));
        let (_, sample) = last.as_ref().unwrap();
        assert_eq!(sample.rpm, Some(1800));
        assert_eq!(sample.metadata["Map"], "Farm �");
        assert_eq!(frames.malformed_frames, 2);
        assert!(frames.buffer.is_empty());
    }
}
