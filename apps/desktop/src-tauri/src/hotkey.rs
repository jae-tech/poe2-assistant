//! Global hotkeys. One press leads to exactly one action, and the app never
//! sends a key to any window.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Mutex;
use tauri_plugin_global_shortcut::{Code, Shortcut};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HotkeyAction {
    Analyze,
    Compare,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Hotkeys {
    pub analyze: String,
    pub compare: String,
    pub close: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            analyze: "Alt+A".into(),
            compare: "Alt+C".into(),
            close: "Alt+X".into(),
        }
    }
}

impl Hotkeys {
    pub fn entries(&self) -> [(HotkeyAction, &str); 3] {
        [
            (HotkeyAction::Analyze, &self.analyze),
            (HotkeyAction::Compare, &self.compare),
            (HotkeyAction::Close, &self.close),
        ]
    }

    pub fn parse(&self) -> Result<Vec<(HotkeyAction, Shortcut)>, String> {
        let mut seen = HashSet::new();
        self.entries()
            .into_iter()
            .map(|(action, text)| {
                let shortcut = parse_shortcut(text)?;
                if !seen.insert(shortcut.id()) {
                    return Err(format!("{text} 단축키가 두 기능에 중복되어 있습니다."));
                }
                Ok((action, shortcut))
            })
            .collect()
    }
}

/// A key without Alt, Ctrl or Shift would be taken away from the game, so
/// only function keys may stand alone.
fn parse_shortcut(text: &str) -> Result<Shortcut, String> {
    let shortcut: Shortcut = text
        .parse()
        .map_err(|_| format!("{text} 단축키는 사용할 수 없습니다."))?;
    let function_key = matches!(
        shortcut.key,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
    );
    if shortcut.mods.is_empty() && !function_key {
        return Err(format!(
            "{text} 단축키는 Alt, Ctrl, Shift 중 하나와 함께 지정해 주세요."
        ));
    }
    Ok(shortcut)
}

/// Lets one press through and ignores repeats until the key is released.
#[derive(Default)]
pub struct PressGate {
    held: Mutex<HashSet<HotkeyAction>>,
}

impl PressGate {
    /// True only for the first event of a press.
    pub fn press(&self, action: HotkeyAction) -> bool {
        self.held.lock().unwrap().insert(action)
    }

    pub fn release(&self, action: HotkeyAction) {
        self.held.lock().unwrap().remove(&action);
    }

    /// Changing the hotkeys can swallow a release.
    pub fn reset(&self) {
        self.held.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(analyze: &str) -> Hotkeys {
        Hotkeys {
            analyze: analyze.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_defaults_are_valid() {
        assert_eq!(Hotkeys::default().parse().unwrap().len(), 3);
    }

    #[test]
    fn two_actions_cannot_share_a_key() {
        assert!(keys("Alt+C").parse().unwrap_err().contains("중복"));
    }

    #[test]
    fn a_plain_letter_would_be_taken_from_the_game() {
        assert!(keys("A").parse().is_err());
        assert!(keys("F6").parse().is_ok());
    }

    #[test]
    fn nonsense_is_rejected() {
        assert!(keys("Alt+없음").parse().is_err());
        assert!(keys("").parse().is_err());
    }

    #[test]
    fn holding_a_key_counts_once() {
        let gate = PressGate::default();
        let presses = (0..50)
            .filter(|_| gate.press(HotkeyAction::Analyze))
            .count();
        assert_eq!(presses, 1);
        gate.release(HotkeyAction::Analyze);
        assert!(gate.press(HotkeyAction::Analyze));
    }
}
