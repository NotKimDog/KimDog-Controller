//! Switching the wheel's lights off when KimDog closes, and putting them back.

use super::buttons;
use crate::{state::AppState, wheelbase::apply::Session};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    path::PathBuf,
};

const MODE: &[u8] = &[28, 0];
const BUTTON_BRIGHTNESS: &[u8] = &[27, 1, 255];

/// Each rim left dark, with the button brightness it had.
type Notes = BTreeMap<String, u8>;

fn file(app: &AppState) -> PathBuf {
    app.documents
        .join("KimDog Controller")
        .join("wheel-lights-off.json")
}

fn notes(app: &AppState) -> Notes {
    std::fs::read(file(app))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn keep(app: &AppState, notes: &Notes) -> io::Result<()> {
    let bytes = serde_json::to_vec(notes)?;
    crate::presets::atomic_save(&file(app), &bytes).map_err(io::Error::other)
}

pub fn is_dark(app: &AppState, rim: &str) -> bool {
    notes(app).contains_key(rim)
}

/// Notes what the rim had before darkening it, so it can always be undone.
pub(super) fn off<T: Read + Write>(
    port: &mut Session<T>,
    app: &AppState,
    rim: &str,
) -> io::Result<()> {
    let brightness = buttons::read(port, BUTTON_BRIGHTNESS, 1).ok();
    let mut all = notes(app);
    // Already noted as dark: what it shows now is not what it had.
    all.entry(rim.to_string())
        .or_insert_with(|| brightness.as_ref().map_or(100, |bytes| bytes[0]));
    keep(app, &all)?;
    if brightness.is_some() {
        buttons::write(port, BUTTON_BRIGHTNESS, &[0])?;
    }
    buttons::write(port, MODE, &[0])
}

/// Gives a rim left dark its lights again. `mode` is the one it had.
pub(super) fn on<T: Read + Write>(
    port: &mut Session<T>,
    app: &AppState,
    rim: &str,
    mode: Option<u8>,
) -> io::Result<()> {
    let mut all = notes(app);
    let Some(&brightness) = all.get(rim) else {
        return Ok(());
    };
    // A rim without button lights does not answer for them.
    if buttons::read(port, BUTTON_BRIGHTNESS, 1).is_ok() {
        buttons::write(port, BUTTON_BRIGHTNESS, &[brightness])?;
    }
    if let Some(mode) = mode {
        buttons::write(port, MODE, &[mode])?;
    }
    all.remove(rim);
    keep(app, &all)
}
