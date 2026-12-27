pub(in crate::telemetry) const NAME: &str = "Farming Simulator 25";

#[cfg(windows)]
pub(in crate::telemetry) const FEED: crate::telemetry::farming::Feed =
    crate::telemetry::farming::Feed {
        year: 25,
        pipe: r"\\.\pipe\KimDogFarming25",
        decode: decode_frame,
    };

#[cfg(windows)]
fn decode_frame(frame: serde_json::Value) -> Option<crate::telemetry::Sample> {
    if frame["game"].as_u64() != Some(25) {
        return None;
    }
    crate::telemetry::farming::decode_channels(frame)
}
