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

#[cfg(windows)]
fn changes() -> Option<NonZeroU32> {
    clipboard_win::seq_num()
}

#[cfg(windows)]
fn is_private() -> bool {
    clipboard_win::register_format(PRIVATE)
        .is_some_and(|format| clipboard_win::is_format_avail(format.get()))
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
            if !copies.finished(changes()) || is_private() {
                continue;
            }
            let done = if crate::overlay::is_open(&app) {
                crate::follow_copy(&app).await
            } else if crate::game::in_front() {
                crate::hint_at_copy(&app).await
            } else {
                Ok(())
            };
            if let Err(e) = done {
                eprintln!("copied: {e}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_copy_counts_once_when_it_is_finished() {
        let mut copies = Copies::new(NonZeroU32::new(5));
        let seen = [5, 5, 6, 8, 8, 8, 9, 9].map(|n| copies.finished(NonZeroU32::new(n)));
        assert_eq!(seen, [false, false, false, false, true, false, false, true]);
    }
}
