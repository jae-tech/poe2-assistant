use crate::hotkey::Hotkeys;
use crate::light::Outcome;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub hotkeys: Hotkeys,
    /// Which defaults the hotkeys were saved under. Missing means the first.
    #[serde(default = "first_hotkeys")]
    pub hotkeys_version: u32,
    /// Background opacity of the overlay in percent. Text stays opaque.
    pub overlay_opacity: u32,
    /// Copying an item in the game shows its verdict next to the mouse.
    pub copy_hint: bool,
    /// Copying an item in the game adds its price to the copied text.
    pub copy_price: bool,
    /// Bend the brightness of the game's monitor to the scene.
    pub auto_light: bool,
    /// How much of the difference between scenes that evens out, in percent.
    pub light_strength: u32,
    /// Mark the ways that are still open while the game's map is over the scene.
    pub map_guide: bool,
    /// Also confirm Kakao's notice about reading PC data when starting.
    pub confirm_pc: bool,
    /// Show the character that the game's log names.
    pub follow_log: bool,
    /// Where the game is installed. Empty means where Kakao says it is.
    pub game_folder: String,
}

const HOTKEYS_VERSION: u32 = 3;

fn first_hotkeys() -> u32 {
    1
}

pub const KEY: &str = "settings";
/// Text keeps a contrast of 5:1 here even over a white scene. At 60 it is
/// under 4:1.
const MIN_OPACITY: u32 = 70;

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkeys: Hotkeys::default(),
            hotkeys_version: HOTKEYS_VERSION,
            overlay_opacity: 94,
            copy_hint: true,
            copy_price: true,
            auto_light: false,
            light_strength: 50,
            map_guide: false,
            confirm_pc: false,
            follow_log: true,
            game_folder: String::new(),
        }
    }
}

impl Settings {
    /// Settings as saved, brought up to this version.
    pub fn updated(mut self) -> Self {
        if self.hotkeys_version < 2 {
            self.hotkeys.leave_alt();
        }
        if self.hotkeys_version < HOTKEYS_VERSION {
            self.hotkeys.make_room_for_stash();
            self.hotkeys_version = HOTKEYS_VERSION;
        }
        self
    }

    pub fn checked(mut self) -> Result<Self, String> {
        self.hotkeys.parse()?;
        self.overlay_opacity = self.overlay_opacity.clamp(MIN_OPACITY, 100);
        self.light_strength = self.light_strength.clamp(10, 100);
        // Windows puts quotes around a path copied from the explorer.
        self.game_folder = self.game_folder.trim().trim_matches('"').to_owned();
        // A network path would be asked for every few seconds.
        if self.game_folder.starts_with("\\\\") {
            return Err("게임 폴더는 이 PC에 있는 폴더로 지정해 주세요.".into());
        }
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
    /// How bending the brightness went. `None` until it was tried.
    pub light: Option<Outcome>,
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

    #[test]
    fn settings_from_an_older_version_never_confirm_the_pc_notice() {
        let old: Settings = serde_json::from_str(r#"{"overlayOpacity":80}"#).unwrap();
        assert!(!old.confirm_pc && !old.auto_light && !old.map_guide);
        assert!(old.follow_log && old.copy_hint && old.copy_price);
    }

    #[test]
    fn the_old_hotkeys_move_once() {
        let old = r#"{"hotkeys":{"analyze":"Alt+A"}}"#;
        let old: Settings = serde_json::from_str(old).unwrap();
        let mut new = old.updated();
        assert_eq!(new.hotkeys.analyze, "F2");
        // The player may go back to the old key.
        new.hotkeys.analyze = "Alt+A".into();
        let saved = serde_json::to_string(&new).unwrap();
        let again: Settings = serde_json::from_str(&saved).unwrap();
        assert_eq!(again.updated().hotkeys.analyze, "Alt+A");
    }

    #[test]
    fn a_pasted_game_folder_loses_its_quotes() {
        let with = |folder: &str| Settings {
            game_folder: folder.into(),
            ..Default::default()
        };
        let s = with(" \"C:\\Games\\POE2\" ").checked().unwrap();
        assert_eq!(s.game_folder, "C:\\Games\\POE2");
        assert!(with("\\\\server\\share").checked().is_err());
    }
}
