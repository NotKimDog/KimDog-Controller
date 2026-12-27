use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const WARNING_REVISION: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    #[default]
    EarlyAccess,
    Stable,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    accepted_warning: u8,
    /// App version that was running when the warning was accepted.
    accepted_version: String,
    completed_setup: bool,
    update_channel: UpdateChannel,
}

#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub accepted: bool,
    pub complete: bool,
    pub update_channel: UpdateChannel,
    pub error: Option<String>,
}

pub struct Store {
    preferences: Preferences,
    path: PathBuf,
    error: Option<String>,
}

impl Store {
    pub fn open(path: PathBuf) -> Self {
        let (preferences, error) = match crate::app::migration::load_ini(&path, "Setup") {
            Ok(saved) => (saved.unwrap_or_default(), None),
            Err(error) => (Preferences::default(), Some(error)),
        };
        Self {
            preferences,
            path,
            error,
        }
    }

    pub fn view(&self) -> View {
        let accepted =
            self.error.is_none() && self.preferences.accepted_warning == WARNING_REVISION;
        View {
            accepted,
            complete: accepted && self.preferences.completed_setup,
            update_channel: self.preferences.update_channel,
            error: self.error.clone(),
        }
    }

    pub fn accept(&mut self, confirmed: bool) -> Result<View, String> {
        if !confirmed {
            return Err("Check the acknowledgement before continuing.".into());
        }
        if let Some(error) = &self.error {
            return Err(format!("Setup settings could not be read: {error}"));
        }
        if !self.view().accepted {
            let preferences = Preferences {
                accepted_warning: WARNING_REVISION,
                accepted_version: env!("CARGO_PKG_VERSION").into(),
                completed_setup: false,
                update_channel: self.preferences.update_channel,
            };
            crate::app::migration::save_ini(&self.path, "Setup", &preferences, None)?;
            self.preferences = preferences;
        }
        Ok(self.view())
    }

    pub fn finish(&mut self, update_channel: UpdateChannel) -> Result<View, String> {
        self.require_warning()?;
        let preferences = Preferences {
            accepted_warning: WARNING_REVISION,
            accepted_version: self.preferences.accepted_version.clone(),
            completed_setup: true,
            update_channel,
        };
        crate::app::migration::save_ini(&self.path, "Setup", &preferences, None)?;
        self.preferences = preferences;
        Ok(self.view())
    }

    pub fn require_warning(&self) -> Result<(), String> {
        self.view()
            .accepted
            .then_some(())
            .ok_or_else(|| "Accept the hardware warning first.".into())
    }

    pub fn require_complete(&self) -> Result<(), String> {
        self.view()
            .complete
            .then_some(())
            .ok_or_else(|| "Finish first-time setup before starting the hardware engines.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acceptance_and_completion_are_separate_and_persisted() {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = folder.join("first-launch.ini");
        let mut store = Store::open(path.clone());
        assert!(store.require_complete().is_err());
        assert!(store.finish(UpdateChannel::Stable).is_err());
        assert!(store.accept(false).is_err());
        assert!(!path.exists());

        store.accept(true).unwrap();
        let mut store = Store::open(path.clone());
        assert_eq!(
            store.preferences.accepted_version,
            env!("CARGO_PKG_VERSION")
        );
        assert!(store.require_warning().is_ok());
        assert!(store.require_complete().is_err());

        store.finish(UpdateChannel::Stable).unwrap();
        let store = Store::open(path);
        assert!(store.require_complete().is_ok());
        assert!(matches!(store.view().update_channel, UpdateChannel::Stable));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
