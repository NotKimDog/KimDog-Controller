//! The app itself: setup, updates, support and what surrounds them.

pub mod artwork;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub mod discord_presence;
pub mod history;
pub mod migration;
pub mod onboarding;
pub mod requirements;
pub mod services;
pub mod support;
pub mod themes;
pub mod updates;
