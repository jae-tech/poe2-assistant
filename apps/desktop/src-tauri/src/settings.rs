use crate::hotkey::Hotkeys;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub hotkeys: Hotkeys,
    /// Background opacity of the overlay in percent. Text stays opaque.
    pub overlay_opacity: u32,
}

pub const KEY: &str = "settings";
/// Below this the text is hard to read over a bright scene.
const MIN_OPACITY: u32 = 60;

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkeys: Hotkeys::default(),
            overlay_opacity: 94,
        }
    }
}

impl Settings {
    pub fn checked(mut self) -> Result<Self, String> {
        self.hotkeys.parse()?;
        self.overlay_opacity = self.overlay_opacity.clamp(MIN_OPACITY, 100);
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsView {
    pub settings: Settings,
    /// Hotkeys another program already uses.
    pub taken_hotkeys: Vec<String>,
    pub app_version: String,
    pub catalog_version: String,
    pub rules_version: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opacity_never_drops_below_readable() {
        let s = Settings {
            overlay_opacity: 5,
            ..Default::default()
        };
        assert_eq!(s.checked().unwrap().overlay_opacity, MIN_OPACITY);
    }
}
