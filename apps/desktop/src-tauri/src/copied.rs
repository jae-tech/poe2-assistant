//! Notices that something was copied in the game or while the overlay is open.
//!
//! Windows counts the changes of its clipboard. Only that number is looked at
//! until it changes in one of the two situations; then the text is read once.

use std::num::NonZeroU32;
use std::time::Duration;
use tauri::AppHandle;

const PAUSE: Duration = Duration::from_millis(150);

/// What password managers put next to a text that no program should look at.
#[cfg(windows)]
const PRIVATE: &str = "ExcludeClipboardContentFromMonitorProcessing";

/// Put next to a text that this app wrote, so that it is not taken for a copy.
#[cfg(windows)]
const OURS: &str = "POE2 Companion";

/// Which copy a text came from.
pub type Copy = Option<NonZeroU32>;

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
    fn one_copy_counts_once_when_it_is_finished() {
        let mut copies = Copies::new(NonZeroU32::new(5));
        let seen = [5, 5, 6, 8, 8, 8, 9, 9].map(|n| copies.finished(NonZeroU32::new(n)));
        assert_eq!(seen, [false, false, false, false, true, false, false, true]);
    }
}
