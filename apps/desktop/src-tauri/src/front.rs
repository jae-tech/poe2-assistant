//! Notices when the player enters or leaves the game, by the window in front.
//! The overlay and the trade site lie over the game and count as part of it.

use crate::light::Light;
use crate::map::MapGuide;
use crate::{game, overlay, portal};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};

const PAUSE: Duration = Duration::from_millis(150);
/// Finding a program's name takes much longer than seeing that the window in
/// front is still the same, so an unchanged window is only checked this often.
const RECHECK: u32 = 10;

fn is_over_the_game(label: &str) -> bool {
    label == overlay::LABEL || label.starts_with(portal::TRADE)
}

#[cfg(windows)]
fn id(window: &WebviewWindow) -> Option<isize> {
    window.hwnd().ok().map(|h| h.0 as isize)
}

#[cfg(not(windows))]
fn id(_: &WebviewWindow) -> Option<isize> {
    None
}

fn is_ours_over_the_game(app: &AppHandle, window: isize) -> bool {
    app.webview_windows()
        .iter()
        .any(|(label, w)| is_over_the_game(label) && id(w) == Some(window))
}

pub fn watch(app: AppHandle) {
    if !cfg!(windows) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut seen = None;
        let mut looks = 0;
        loop {
            let front = game::front_window();
            // While the front changes hands there can be none for a moment.
            if let Some((window, program)) = front
                && (front != seen || looks >= RECHECK)
            {
                (seen, looks) = (front, 0);
                let in_game = if program == std::process::id() {
                    is_ours_over_the_game(&app, window)
                } else {
                    game::is_game_program(program)
                };
                let game = (program != std::process::id()).then_some(window);
                app.state::<Light>().follow_front(in_game, game);
                app.state::<MapGuide>().follow_front(in_game);
                crate::hotkeys_follow_front(&app, in_game).await;
            }
            looks += 1;
            tokio::time::sleep(PAUSE).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windows_over_the_game_count_as_the_game() {
        for label in [overlay::LABEL, portal::TRADE, "trade-3"] {
            assert!(is_over_the_game(label), "{label}");
        }
        for label in ["main", portal::LABEL, portal::ACCOUNT] {
            assert!(!is_over_the_game(label), "{label}");
        }
    }
}
