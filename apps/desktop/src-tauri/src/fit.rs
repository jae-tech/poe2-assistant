//! Zooms Kakao's pages out until their buttons are in view. Some of them,
//! such as the security center, have a fixed width and cut off the rest.

use serde::Deserialize;
use std::sync::mpsc;
use std::time::Duration;
use tauri::WebviewWindow;

const PAUSE: Duration = Duration::from_millis(700);
const PATIENCE: Duration = Duration::from_secs(5);
/// Below these a page is hard to read, and scrolling is better.
const SMALLEST_FOR_WIDTH: f64 = 0.5;
const SMALLEST_FOR_HEIGHT: f64 = 0.65;
/// A window that changed by more than a scroll bar gets a new look.
const RESIZED: f64 = 40.0;
/// A page that grows with its window would shrink for ever.
const CHANGES: u8 = 3;

#[derive(Debug, Clone, Deserialize)]
struct Measured {
    page: String,
    room: [f64; 2],
    needs: [f64; 2],
}

struct Fit {
    page: String,
    /// The window itself, whatever the zoom.
    window: [f64; 2],
    zoom: f64,
    changes: u8,
}

impl Fit {
    fn new() -> Self {
        Self {
            page: String::new(),
            window: [0.0; 2],
            zoom: 1.0,
            changes: 0,
        }
    }

    /// The zoom to set, if it should change.
    fn next(&mut self, m: &Measured) -> Option<f64> {
        let before = self.zoom;
        let window = m.room.map(|r| r * before);
        let resized = (0..2).any(|i| (window[i] - self.window[i]).abs() > RESIZED);
        if m.page != self.page || resized {
            *self = Self::new();
            self.window = window;
            self.page.clone_from(&m.page);
            if before != self.zoom {
                // Measured at the old page's zoom, so look again first.
                return Some(self.zoom);
            }
        }
        if self.changes == CHANGES {
            return None;
        }
        let [width, height] = [0, 1].map(|i| {
            let fits = m.needs[i] <= m.room[i] + 1.0 || m.needs[i] <= 0.0;
            let ratio = if fits { 1.0 } else { m.room[i] / m.needs[i] };
            self.zoom * ratio
        });
        let mut zoom = width.max(SMALLEST_FOR_WIDTH);
        if height >= SMALLEST_FOR_HEIGHT {
            zoom = zoom.min(height);
        }
        // Rounded down, so that a fraction of a pixel cuts nothing off.
        let zoom = (zoom * 100.0).floor() / 100.0;
        if zoom >= self.zoom {
            return None;
        }
        self.zoom = zoom;
        self.changes += 1;
        Some(zoom)
    }
}

/// Watches the window for as long as it exists. A page can change without
/// loading a new one, so looking once per page load is not enough.
pub fn watch(window: WebviewWindow) {
    std::thread::spawn(move || {
        let mut fit = Fit::new();
        loop {
            std::thread::sleep(PAUSE);
            match window.is_visible() {
                Ok(true) => {}
                Ok(false) => continue,
                Err(_) => return,
            }
            let (send, receive) = mpsc::channel();
            let asked = window.eval_with_callback(include_str!("fit.js"), move |answer| {
                let _ = send.send(answer);
            });
            if asked.is_err() {
                return;
            }
            let measured = receive
                .recv_timeout(PATIENCE)
                .ok()
                .and_then(|answer| serde_json::from_str::<Measured>(&answer).ok());
            if let Some(zoom) = measured.and_then(|m| fit.next(&m)) {
                let _ = window.set_zoom(zoom);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(page: &str, room: [f64; 2], needs: [f64; 2]) -> Measured {
        Measured {
            page: page.into(),
            room,
            needs,
        }
    }

    #[test]
    fn a_page_that_fits_is_left_alone() {
        let mut fit = Fit::new();
        assert_eq!(fit.next(&at("a", [1300.0, 800.0], [1300.0, 700.0])), None);
    }

    #[test]
    fn a_fixed_width_page_shrinks_until_it_fits() {
        let mut fit = Fit::new();
        let zoom = fit.next(&at("a", [1000.0, 800.0], [1220.0, 800.0]));
        assert_eq!(zoom, Some(0.81));
        // At 0.81 the window has room for 1234 of the page's pixels.
        assert_eq!(fit.next(&at("a", [1234.0, 987.0], [1234.0, 900.0])), None);
    }

    #[test]
    fn a_long_page_scrolls_instead() {
        let mut fit = Fit::new();
        assert_eq!(fit.next(&at("a", [1300.0, 800.0], [1300.0, 9000.0])), None);
        assert_eq!(
            fit.next(&at("a", [1300.0, 800.0], [1300.0, 1000.0])),
            Some(0.8)
        );
    }

    #[test]
    fn shrinking_ends() {
        let mut fit = Fit::new();
        let changes = (0..20)
            .filter(|_| {
                let room = [1000.0, 800.0].map(|r| r / fit.zoom);
                fit.next(&at("a", room, room.map(|r| r * 1.05))).is_some()
            })
            .count();
        assert_eq!(changes, usize::from(CHANGES));
    }

    #[test]
    fn a_larger_window_shows_the_page_larger_again() {
        let mut fit = Fit::new();
        fit.next(&at("a", [1000.0, 800.0], [1220.0, 800.0]));
        assert_eq!(
            fit.next(&at("a", [1605.0, 1234.0], [1605.0, 900.0])),
            Some(1.0)
        );
        assert_eq!(fit.next(&at("a", [1300.0, 1000.0], [1300.0, 900.0])), None);
    }

    #[test]
    fn the_next_page_starts_at_full_size() {
        let mut fit = Fit::new();
        fit.next(&at("a", [1000.0, 800.0], [1220.0, 800.0]));
        assert_eq!(
            fit.next(&at("b", [1234.0, 987.0], [1234.0, 987.0])),
            Some(1.0)
        );
        assert_eq!(fit.next(&at("b", [1000.0, 800.0], [1000.0, 800.0])), None);
    }
}
