//! Notices that something was copied in the game or while the overlay is open.
//!
//! Windows counts the changes of its clipboard. Only that number is looked at
//! until it changes in one of the two situations; then the text is read once.
//!
//! A hotkey about an item also makes the copy: it presses Ctrl+C in the game
//! once, the only keys this app ever sends.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const PAUSE: Duration = Duration::from_millis(150);

/// What password managers put next to a text that no program should look at.
#[cfg(windows)]
const PRIVATE: &str = "ExcludeClipboardContentFromMonitorProcessing";

/// Put next to a text that this app wrote, so that it is not taken for a copy.
#[cfg(windows)]
const OURS: &str = "POE2 Companion";

/// Which copy a text came from.
pub type Copy = Option<NonZeroU32>;

/// How long the game gets to answer Ctrl+C. It does nothing when the mouse is
/// not on an item.
#[cfg(windows)]
const ANSWER: Duration = Duration::from_millis(500);
/// How long the player gets to let go of a hotkey's own Ctrl, Alt or Shift,
/// which would turn Ctrl+C into something else.
#[cfg(windows)]
const LET_GO: Duration = Duration::from_secs(1);
#[cfg(windows)]
const LOOK: Duration = Duration::from_millis(20);

/// The last copy made by a hotkey. Its item is already being shown, so the
/// watch below leaves it alone.
#[derive(Default)]
pub struct Asked(AtomicU32);

impl Asked {
    #[cfg_attr(not(windows), allow(dead_code))]
    fn made(&self, copy: Copy) {
        self.0
            .store(copy.map_or(0, NonZeroU32::get), Ordering::Relaxed);
    }

    fn is(&self, copy: Copy) -> bool {
        copy.is_some_and(|c| c.get() == self.0.load(Ordering::Relaxed))
    }
}

/// Presses Ctrl+C in the game once and waits for the copy. Does nothing while
/// another window is in front. Without a new copy the clipboard keeps what
/// the player copied before.
#[cfg(windows)]
pub async fn ask_game(app: &AppHandle) {
    use tokio::time::{Instant, sleep};
    let end = Instant::now() + LET_GO;
    while modifier_held() {
        if Instant::now() >= end {
            return;
        }
        sleep(LOOK).await;
    }
    let before = changes();
    if before.is_none() || !crate::game::in_front() {
        return;
    }
    let pressed = press(&[(CTRL, true), (C, true)]);
    // Long enough for a game that looks at the keys once per picture.
    sleep(LOOK * 2).await;
    let released = press(&[(C, false), (CTRL, false)]);
    if let Err(e) = pressed.and(released) {
        crate::report::note(&format!("copy: {e}"));
        return;
    }
    let mut copies = Copies::new(before);
    let end = Instant::now() + ANSWER;
    while Instant::now() < end {
        if copies.finished(changes()) {
            app.state::<Asked>().made(copies.seen);
            return;
        }
        sleep(LOOK).await;
    }
}

#[cfg(not(windows))]
pub async fn ask_game(_: &AppHandle) {}

/// A key and its place on the keyboard, which some games look at instead.
#[cfg(windows)]
type Key = (winsafe::co::VK, u16);
#[cfg(windows)]
const CTRL: Key = (winsafe::co::VK::CONTROL, 0x1d);
#[cfg(windows)]
const C: Key = (winsafe::co::VK::CHAR_C, 0x2e);

#[cfg(windows)]
fn press(keys: &[(Key, bool)]) -> winsafe::SysResult<u32> {
    use winsafe::{HwKbMouse, KEYBDINPUT, co::KEYEVENTF};
    let inputs: Vec<_> = keys
        .iter()
        .map(|&((key, place), down)| {
            HwKbMouse::Kb(KEYBDINPUT {
                wVk: key,
                wScan: place,
                dwFlags: if down {
                    KEYEVENTF::NoValue
                } else {
                    KEYEVENTF::KEYUP
                },
                ..Default::default()
            })
        })
        .collect();
    winsafe::SendInput(&inputs)
}

#[cfg(windows)]
fn modifier_held() -> bool {
    use winsafe::{GetAsyncKeyState, co::VK};
    [VK::CONTROL, VK::MENU, VK::SHIFT, VK::LWIN, VK::RWIN]
        .into_iter()
        .any(GetAsyncKeyState)
}

#[cfg(windows)]
fn changes() -> Option<NonZeroU32> {
    clipboard_win::seq_num()
}

#[cfg(windows)]
fn is_private() -> bool {
    clipboard_win::register_format(PRIVATE)
        .is_some_and(|format| clipboard_win::is_format_avail(format.get()))
}

#[cfg(windows)]
fn is_ours() -> bool {
    clipboard_win::register_format(OURS)
        .is_some_and(|format| clipboard_win::is_format_avail(format.get()))
}

/// Puts `text` in the place of `copy`. Does nothing if something else was
/// copied since: nobody can copy while the clipboard is held open here.
#[cfg(windows)]
pub fn replace(copy: Copy, text: &str) -> bool {
    use clipboard_win::{Clipboard, raw, register_format};
    let Some(ours) = register_format(OURS) else {
        return false;
    };
    let Ok(_open) = Clipboard::new_attempts(10) else {
        return false;
    };
    changes() == copy
        && raw::set_string(text).is_ok()
        && raw::set_without_clear(ours.get(), &[1]).is_ok()
}

/// The time of day on this PC at `at`, in seconds since 1970.
#[cfg(windows)]
pub fn clock(at: i64) -> String {
    let now = winsafe::GetLocalTime();
    let minutes = i64::from(now.wHour) * 60 + i64::from(now.wMinute);
    time_of_day(minutes - (persistence::now() - at) / 60)
}

#[cfg(not(windows))]
pub fn clock(at: i64) -> String {
    time_of_day(at / 60)
}

fn time_of_day(minutes: i64) -> String {
    let minutes = minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(not(windows))]
pub fn replace(_: Copy, _: &str) -> bool {
    false
}

#[cfg(not(windows))]
fn is_ours() -> bool {
    false
}

#[cfg(not(windows))]
fn changes() -> Option<NonZeroU32> {
    None
}

#[cfg(not(windows))]
fn is_private() -> bool {
    false
}

struct Copies {
    seen: Option<NonZeroU32>,
    settling: bool,
}

impl Copies {
    fn new(now: Option<NonZeroU32>) -> Self {
        Self {
            seen: now,
            settling: false,
        }
    }

    /// True once per copy. One copy changes the number more than once, so it
    /// has to stay the same for one look.
    fn finished(&mut self, now: Option<NonZeroU32>) -> bool {
        let changed = now != self.seen;
        self.seen = now;
        let finished = self.settling && !changed;
        self.settling = changed;
        finished
    }
}

pub fn watch(app: AppHandle) {
    if !cfg!(windows) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut copies = Copies::new(changes());
        loop {
            tokio::time::sleep(PAUSE).await;
            if !copies.finished(changes()) || is_private() || is_ours() {
                continue;
            }
            let copy = copies.seen;
            if app.state::<Asked>().is(copy) {
                continue;
            }
            let in_game = crate::game::in_front();
            let done = if crate::overlay::is_open(&app) {
                crate::follow_copy(&app, in_game.then_some(copy)).await
            } else if in_game {
                crate::hint_at_copy(&app, copy).await
            } else {
                Ok(())
            };
            if let Err(e) = done {
                crate::report::note(&format!("copied: {e}"));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_of_an_older_price_can_be_yesterday() {
        assert_eq!(time_of_day(14 * 60 + 5), "14:05");
        assert_eq!(time_of_day(-10), "23:50");
    }

    /// Uses the PC's real clipboard: `cargo test -p poe2-companion --lib
    /// real_clipboard -- --ignored`
    #[cfg(windows)]
    #[test]
    #[ignore = "changes the clipboard"]
    fn real_clipboard() {
        let read = || clipboard_win::get_clipboard_string().unwrap();
        clipboard_win::set_clipboard_string("첫 아이템").unwrap();
        let copy = changes();
        assert!(!is_ours());
        assert!(replace(copy, "첫 아이템\r\n시세"));
        assert_eq!(read(), "첫 아이템\r\n시세");
        assert!(is_ours());
        // Something newer stays, and counts as a copy again.
        clipboard_win::set_clipboard_string("다음 아이템").unwrap();
        assert!(!replace(copy, "첫 아이템"));
        assert_eq!(read(), "다음 아이템");
        assert!(!is_ours());
    }

    #[test]
    fn only_the_hotkeys_own_copy_is_left_alone() {
        let asked = Asked::default();
        assert!(!asked.is(None));
        assert!(!asked.is(NonZeroU32::new(5)));
        asked.made(NonZeroU32::new(5));
        assert!(asked.is(NonZeroU32::new(5)));
        assert!(!asked.is(NonZeroU32::new(6)));
        asked.made(None);
        assert!(!asked.is(None));
    }

    #[test]
    fn one_copy_counts_once_when_it_is_finished() {
        let mut copies = Copies::new(NonZeroU32::new(5));
        let seen = [5, 5, 6, 8, 8, 8, 9, 9].map(|n| copies.finished(NonZeroU32::new(n)));
        assert_eq!(seen, [false, false, false, false, true, false, false, true]);
    }
}
