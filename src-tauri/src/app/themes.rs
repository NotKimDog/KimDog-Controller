//! The themes someone has made, kept in the settings folder so backups and
//! cloud sync carry them.

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc};
use tauri::State;

const FILE: &str = "themes.json";
const MOST: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub author: String,
    pub background: String,
    pub sidebar: String,
    pub cards: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    /// How round the corners are, in pixels.
    pub radius: u8,
}

fn colour(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid(theme: &Theme) -> bool {
    let named = |text: &str| !text.trim().is_empty() && text.chars().count() <= 40;
    !theme.id.is_empty()
        && theme.id.len() <= 40
        && theme
            .id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && named(&theme.name)
        && named(&theme.author)
        && theme.radius <= 30
        && [
            &theme.background,
            &theme.sidebar,
            &theme.cards,
            &theme.text,
            &theme.muted,
            &theme.accent,
        ]
        .iter()
        .all(|value| colour(value))
}

/// A file edited by hand or damaged gives only the themes that still make sense.
pub(crate) fn read(root: &Path) -> Vec<Theme> {
    std::fs::read(root.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<Theme>>(&bytes).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(valid)
        .take(MOST)
        .collect()
}

fn write(root: &Path, themes: &[Theme]) -> Result<(), String> {
    if themes.len() > MOST || !themes.iter().all(valid) {
        return Err("A theme needs a name, your name and six colours.".into());
    }
    std::fs::create_dir_all(root).map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec_pretty(themes).map_err(|error| error.to_string())?;
    crate::presets::atomic_save(&root.join(FILE), &bytes).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_themes(state: State<'_, Arc<AppState>>) -> Vec<Theme> {
    read(&state.documents.join("KimDog Controller"))
}

#[tauri::command]
pub fn save_themes(state: State<'_, Arc<AppState>>, themes: Vec<Theme>) -> Result<(), String> {
    write(&state.documents.join("KimDog Controller"), &themes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Theme {
        Theme {
            id: "night-1".into(),
            name: "Night".into(),
            author: "Driver".into(),
            background: "#000000".into(),
            sidebar: "#101010".into(),
            cards: "#181818".into(),
            text: "#ffffff".into(),
            muted: "#aaaaaa".into(),
            accent: "#22c55e".into(),
            radius: 12,
        }
    }

    #[test]
    fn a_made_theme_survives_a_save_and_a_bad_one_is_refused() {
        let root = std::env::temp_dir().join(format!("kimdog-themes-{}", std::process::id()));
        write(&root, &[sample()]).unwrap();
        assert_eq!(read(&root), [sample()]);
        let bad = Theme {
            accent: "red;}".into(),
            ..sample()
        };
        assert!(write(&root, &[bad]).is_err());
        assert_eq!(read(&root), [sample()]);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
