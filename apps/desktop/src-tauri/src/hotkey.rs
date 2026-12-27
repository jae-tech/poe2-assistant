//! Global hotkeys. One press leads to exactly one action. The only keys the
//! app ever sends are one Ctrl+C to the game (`copied.rs`).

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
    Trade,
    Trial,
    Stash,
    Close,
    ClickThrough,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Hotkeys {
    pub analyze: String,
    pub compare: String,
    pub trade: String,
    pub trial: String,
    pub stash: String,
    pub close: String,
    pub click_through: String,
}

/// In reach of the hand on WASD without Alt and without a movement key. The
/// game itself uses F1 and F8, and F5 reloads pages everywhere.
impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            analyze: "F2".into(),
            compare: "F3".into(),
            trade: "F6".into(),
            trial: "F7".into(),
            stash: "F10".into(),
            close: "F4".into(),
            click_through: "F9".into(),
        }
    }
}

/// Every default, and one more than there are actions, so one is always free.
const SPARE: [&str; 8] = ["F2", "F3", "F4", "F6", "F7", "F9", "F10", "F11"];

impl Hotkeys {
    pub fn entries(&self) -> [(HotkeyAction, &str); 7] {
        [
            (HotkeyAction::Analyze, &self.analyze),
            (HotkeyAction::Compare, &self.compare),
            (HotkeyAction::Trade, &self.trade),
            (HotkeyAction::Trial, &self.trial),
            (HotkeyAction::Stash, &self.stash),
            (HotkeyAction::Close, &self.close),
            (HotkeyAction::ClickThrough, &self.click_through),
        ]
    }

    /// For settings saved while the defaults were Alt with a letter. Keys the
    /// player chose stay; old defaults, and newer keys in the way, move.
    pub fn leave_alt(&mut self) {
        let new = Self::default();
        let mut used = Vec::new();
        let mut moving = Vec::new();
        for (key, old, new) in [
            (&mut self.analyze, "Alt+A", new.analyze),
            (&mut self.compare, "Alt+C", new.compare),
            (&mut self.close, "Alt+X", new.close),
            (&mut self.trade, "Alt+D", new.trade),
            (&mut self.click_through, "Alt+V", new.click_through),
            (&mut self.trial, "Alt+S", new.trial),
        ] {
            if is_used(&[old.to_owned()], key) || is_used(&used, key) {
                moving.push((key, new));
            } else {
                used.push(key.clone());
            }
        }
        for (key, new) in moving {
            *key = std::iter::once(new.as_str())
                .chain(SPARE)
                .find(|k| !is_used(&used, k))
                .unwrap_or_default()
                .to_owned();
            used.push(key.clone());
        }
    }

    /// For settings saved before the stash had a key: the player's own keys
    /// stay where they are.
    pub fn make_room_for_stash(&mut self) {
        let others = self.entries();
        let others = others.iter().filter(|(a, _)| *a != HotkeyAction::Stash);
        let used: Vec<_> = others.map(|(_, key)| (*key).to_owned()).collect();
        if is_used(&used, &self.stash) {
            let free = SPARE.into_iter().find(|k| !is_used(&used, k));
            self.stash = free.unwrap_or_default().to_owned();
        }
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

fn is_used(used: &[String], key: &str) -> bool {
    let id = |text: &str| parse_shortcut(text).ok().map(|s| s.id());
    id(key).is_some_and(|key| used.iter().any(|u| id(u) == Some(key)))
}

/// A key without Alt, Ctrl or Shift would be taken away from the game, so
/// only function keys may stand alone.
fn parse_shortcut(text: &str) -> Result<Shortcut, String> {
    let shortcut: Shortcut = text
        .parse()
        .map_err(|_| format!("{text} 단축키는 사용할 수 없습니다."))?;
    if shortcut.mods.is_empty() && !is_function_key(shortcut.key) {
        return Err(format!(
            "{text} 단축키는 Alt, Ctrl, Shift 중 하나와 함께 지정해 주세요."
        ));
    }
    Ok(shortcut)
}

fn is_function_key(key: Code) -> bool {
    matches!(
        key,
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
    )
}

/// A function key on its own means something in most programs, so the app
/// takes it only while the player is in the game.
pub fn only_with_game(shortcut: &Shortcut) -> bool {
    shortcut.mods.is_empty()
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
        assert_eq!(Hotkeys::default().parse().unwrap().len(), 7);
    }

    #[test]
    fn two_actions_cannot_share_a_key() {
        assert!(keys("F3").parse().unwrap_err().contains("중복"));
    }

    #[test]
    fn a_plain_letter_would_be_taken_from_the_game() {
        assert!(keys("A").parse().is_err());
        assert!(keys("F11").parse().is_ok());
    }

    fn before_stash(keys: &Hotkeys) -> [String; 6] {
        let all = keys.entries().into_iter();
        let old = all.filter(|(a, _)| *a != HotkeyAction::Stash);
        let old: Vec<_> = old.map(|(_, key)| key.to_owned()).collect();
        old.try_into().unwrap()
    }

    #[test]
    fn the_stash_key_makes_way_for_a_chosen_one() {
        let mut keys = keys("F10");
        keys.make_room_for_stash();
        assert_eq!((keys.analyze.as_str(), keys.stash.as_str()), ("F10", "F2"));
        assert!(keys.parse().is_ok());
    }

    fn moved(saved: &str) -> [String; 6] {
        let mut keys: Hotkeys = serde_json::from_str(saved).unwrap();
        keys.leave_alt();
        keys.make_room_for_stash();
        assert!(keys.parse().is_ok(), "{keys:?}");
        before_stash(&keys)
    }

    #[test]
    fn the_old_defaults_become_the_new_ones() {
        let old = r#"{"analyze":"Alt+A","compare":"Alt+C","trade":"Alt+D","trial":"Alt+S","close":"Alt+X","clickThrough":"Alt+V"}"#;
        let new = before_stash(&Hotkeys::default());
        assert_eq!(moved(old), new);
        assert_eq!(moved("{}"), new);
    }

    #[test]
    fn keys_the_player_chose_stay() {
        let old = r#"{"analyze":"Alt+D","compare":"F2","trade":"Alt+Shift+D","trial":"Alt+S","close":"Alt+X","clickThrough":"Alt+V"}"#;
        assert_eq!(moved(old), ["Alt+D", "F2", "Alt+Shift+D", "F7", "F4", "F9"]);
    }

    #[test]
    fn a_moved_key_makes_way_for_a_chosen_one() {
        let old = r#"{"analyze":"Alt+A","compare":"Alt+C","trade":"F2","trial":"Alt+S","close":"Alt+X","clickThrough":"Alt+V"}"#;
        assert_eq!(moved(old), ["F3", "F4", "F2", "F7", "F6", "F9"]);
        // Saved before the trade, trial and click-through keys existed.
        let older = r#"{"analyze":"F6","compare":"F7","close":"F9"}"#;
        assert_eq!(moved(older), ["F6", "F7", "F2", "F4", "F9", "F3"]);
    }

    #[test]
    fn only_a_key_on_its_own_waits_for_the_game() {
        let waits = |text| only_with_game(&parse_shortcut(text).unwrap());
        assert!(waits("F2"));
        assert!(!waits("Alt+A") && !waits("Ctrl+F2"));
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
