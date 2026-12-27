//! The desktop's look and this PC's name, so a phone or tablet can show which PC it is on and
//! follow its theme.

use crate::account::settings_sync::{preferences, save_preferences};
use crate::state::AppState;
use serde_json::{json, Value};

pub(super) fn snapshot(state: &AppState) -> Value {
    let root = state.documents.join("KimDog Controller");
    let chosen = preferences(&root);
    let made = chosen.theme.strip_prefix("custom:").and_then(|id| {
        crate::app::themes::read(&root)
            .into_iter()
            .find(|theme| theme.id == id)
    });
    json!({
        "pcName": std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default(),
        "version": env!("CARGO_PKG_VERSION"),
        "theme": chosen.theme,
        "accent": chosen.accent,
        "font": chosen.font,
        "textWeight": chosen.text_weight,
        "made": made,
        "units": crate::app::units::read(&root),
    })
}

/// Changes one part of the desktop's look, taking only what its own settings offer.
pub(super) fn change(state: &AppState, key: &str, value: &str) -> Result<(), String> {
    let root = state.documents.join("KimDog Controller");
    let mut chosen = preferences(&root);
    let one_of = |all: &[&str]| all.contains(&value);
    let (field, allowed) = match key {
        "theme" => (
            &mut chosen.theme,
            one_of(&["dark", "light", "oled", "system"]),
        ),
        "font" => (&mut chosen.font, one_of(&["geist", "mono", "system"])),
        "textWeight" => (
            &mut chosen.text_weight,
            one_of(&["normal", "bold", "black"]),
        ),
        "accent" => (
            &mut chosen.accent,
            value.len() == 7
                && value.starts_with('#')
                && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit()),
        ),
        _ => return Err("That setting can only be changed on your PC.".into()),
    };
    if !allowed {
        return Err("Your PC does not offer that choice.".into());
    }
    value.clone_into(field);
    save_preferences(&root, chosen)
}
