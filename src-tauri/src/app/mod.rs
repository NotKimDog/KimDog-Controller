//! The app itself: setup, updates, support and what surrounds them.

pub mod admin;
pub mod artwork;
pub mod crashes;
pub mod dashboards;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub mod discord_presence;
pub mod history;
pub mod migration;
pub mod onboarding;
pub mod presence;
pub mod requirements;
pub mod services;
pub mod steps;
pub mod support;
pub mod themes;
pub mod units;
pub mod updates;
pub mod window;
