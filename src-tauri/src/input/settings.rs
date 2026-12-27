//! The saved input settings and how old ones are brought forward.

use super::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub game_only: bool,
    pub games: String,
    pub bindings: Vec<Binding>,
    pub virtual_pedals: VirtualPedals,
    pub virtual_buttons_enabled: bool,
    pub shifter: Shifter,
    pub handbrake: Handbrake,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            game_only: true,
            games: "amtrucks, eurotrucks2".into(),
            bindings: Vec::new(),
            virtual_pedals: VirtualPedals::default(),
            virtual_buttons_enabled: false,
            shifter: Shifter::default(),
            handbrake: Handbrake::default(),
        }
    }
}

impl Settings {
    pub fn required_virtual_buttons(&self) -> u8 {
        self.assigned_virtual_buttons().max().unwrap_or(0)
    }

    pub(super) fn assigned_virtual_buttons(&self) -> impl Iterator<Item = u8> + '_ {
        self.bindings
            .iter()
            .filter_map(|binding| binding.virtual_button)
            .chain(
                self.shifter
                    .source_buttons
                    .into_iter()
                    .zip(self.shifter.output_buttons)
                    .filter(|(source, output)| self.shifter.enabled && *source > 0 && *output > 0)
                    .map(|(_, output)| output),
            )
            .chain(
                (self.handbrake.enabled && self.handbrake.mode == HandbrakeMode::Button)
                    .then_some(self.handbrake.virtual_button),
            )
    }

    pub(super) fn mirror_buttons(&mut self, device: &Device, limit: u8) -> Result<usize, String> {
        if device.button_count == 0 {
            return Err("The controller did not report any buttons.".into());
        }
        let used: std::collections::BTreeSet<_> = self.assigned_virtual_buttons().collect();
        let missing: Vec<_> = (1..=device.button_count.min(128))
            .filter(|button| {
                !self.bindings.iter().any(|binding| {
                    binding.device == device.id
                        && binding.button == *button
                        && binding.virtual_button.is_some()
                })
            })
            .collect();
        let free: Vec<_> = (1..=limit)
            .filter(|button| !used.contains(button))
            .take(missing.len())
            .collect();
        if free.len() < missing.len() {
            return Err(format!(
                "{} buttons need outputs, but only {} of {limit} virtual button slots are free.",
                missing.len(),
                free.len()
            ));
        }
        let count = missing.len();
        for (button, target) in missing.into_iter().zip(free) {
            if let Some(existing) = self.bindings.iter_mut().find(|binding| {
                binding.device == device.id
                    && binding.button == button
                    && binding.virtual_button.is_none()
            }) {
                existing.virtual_button = Some(target);
            } else {
                self.bindings.push(Binding {
                    id: uuid::Uuid::new_v4().to_string(),
                    device: device.id.clone(),
                    label: device.name.clone(),
                    button,
                    key: String::new(),
                    mode: "Hold".into(),
                    milliseconds: 90,
                    virtual_button: Some(target),
                    name: String::new(),
                    game: String::new(),
                    action: String::new(),
                });
            }
        }
        Ok(count)
    }
}

/// The buttons in force while `game` runs: its own, and the every-game ones on buttons it
/// does not use itself.
pub(super) fn for_game(all: &[Binding], game: Option<&str>) -> Vec<Binding> {
    let map = game.map(|name| {
        if name.contains("Truck Simulator") {
            "trucks"
        } else {
            name
        }
    });
    let own: Vec<&Binding> = all
        .iter()
        .filter(|binding| Some(binding.game.as_str()) == map)
        .collect();
    // A controller's id changes between some drivers, so its name counts too.
    let replaced = |shared: &Binding| {
        own.iter().any(|binding| {
            binding.button == shared.button
                && (binding.device == shared.device
                    || binding.label.eq_ignore_ascii_case(&shared.label))
        })
    };
    all.iter()
        .filter(|binding| {
            Some(binding.game.as_str()) == map || (binding.game.is_empty() && !replaced(binding))
        })
        .cloned()
        .collect()
}

pub(super) fn write(path: &Path, settings: &Settings) -> Result<(), String> {
    crate::app::migration::save_ini(path, "Mapping", settings, None)
}

pub(super) fn migrate(data: &serde_json::Value) -> Settings {
    let text = |key| data[key].as_str().unwrap_or_default().to_owned();
    let bindings = data["Bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let button = item["Button"].as_u64()? as usize;
            let device = item["DeviceGuid"]
                .as_str()?
                .trim_matches(['{', '}'])
                .to_ascii_lowercase();
            if device.is_empty() || !(1..=128).contains(&button) {
                return None;
            }
            Some(Binding {
                id: uuid::Uuid::new_v4().to_string(),
                device,
                button,
                label: item["DeviceLabel"]
                    .as_str()
                    .unwrap_or("Imported controller")
                    .into(),
                key: item["Key"].as_str()?.into(),
                virtual_button: None,
                name: String::new(),
                game: String::new(),
                action: String::new(),
                mode: item["Mode"].as_str().unwrap_or("Hold").into(),
                milliseconds: item["PulseMilliseconds"]
                    .as_u64()
                    .unwrap_or(90)
                    .clamp(25, 1000),
            })
        })
        .collect();
    Settings {
        enabled: data["Enabled"].as_bool().unwrap_or(false),
        game_only: data["GameOnly"].as_bool().unwrap_or(true),
        games: text("AllowedProcesses"),
        bindings,
        virtual_pedals: VirtualPedals::default(),
        virtual_buttons_enabled: false,
        shifter: Shifter::default(),
        handbrake: Handbrake::default(),
    }
}
