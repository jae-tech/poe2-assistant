//! The small verdict next to the mouse after a copy in the game.
//!
//! It gets neither clicks nor the keyboard, and goes away as soon as the mouse
//! leaves the item, like the game's own description.

use crate::overlay::{self, Area};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow};

pub const LABEL: &str = "hint";
const WIDTH: f64 = 320.0;
/// The mouse is only looked at while a hint is open.
const PAUSE: Duration = Duration::from_millis(50);
/// A mouse that was let go of does not keep it forever.
const LONGEST: Duration = Duration::from_secs(20);

/// The copy the hint belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Copied {
    mouse: (i32, i32),
    monitor: Area,
    at: Instant,
}

impl Copied {
    /// About one square of the game's inventory, whatever the resolution.
    fn reach(&self) -> i32 {
        self.monitor.height / 20
    }

    fn is_left(&self, mouse: (i32, i32)) -> bool {
        let away = |a: i32, b: i32| (a - b).abs() > self.reach();
        away(mouse.0, self.mouse.0) || away(mouse.1, self.mouse.1)
    }

    /// Below the item, or above it where the monitor ends.
    fn place(&self, width: i32, height: i32) -> (i32, i32) {
        let m = self.monitor;
        let last = (m.x + m.width - width).max(m.x);
        let x = (self.mouse.0 - width / 2).clamp(m.x, last);
        let below = self.mouse.1 + self.reach();
        let y = if below + height <= m.y + m.height {
            below
        } else {
            (self.mouse.1 - self.reach() - height).max(m.y)
        };
        (x, y)
    }
}

#[derive(Default)]
pub struct Hint(Mutex<Option<Copied>>);

impl Hint {
    fn current(&self) -> Option<Copied> {
        *self.0.lock().unwrap()
    }

    /// False if another copy has taken over.
    fn end(&self, copied: Copied) -> bool {
        let mut current = self.0.lock().unwrap();
        let ours = *current == Some(copied);
        if ours {
            *current = None;
        }
        ours
    }
}

fn mouse(app: &AppHandle) -> Option<(i32, i32)> {
    let at = app.cursor_position().ok()?;
    Some((at.x as i32, at.y as i32))
}

/// Remembers where the item is and watches for the mouse leaving it. This
/// comes before the item is judged, which takes a moment.
pub fn begin(app: &AppHandle) -> Option<()> {
    let window = app.get_webview_window(LABEL)?;
    let mouse = mouse(app)?;
    let monitors = window.available_monitors().ok()?;
    let copied = Copied {
        mouse,
        monitor: monitors
            .iter()
            .map(overlay::area)
            .find(|m| m.contains(mouse))?,
        at: Instant::now(),
    };
    let _ = window.hide();
    *app.state::<Hint>().0.lock().unwrap() = Some(copied);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while stays(&app, copied) {
            tokio::time::sleep(PAUSE).await;
        }
        if app.state::<Hint>().end(copied) {
            let _ = window.hide();
        }
    });
    Some(())
}

fn stays(app: &AppHandle, copied: Copied) -> bool {
    app.state::<Hint>().current() == Some(copied)
        && copied.at.elapsed() < LONGEST
        && !mouse(app).is_none_or(|m| copied.is_left(m))
        && !overlay::is_open(app)
        && crate::game::in_front()
}

/// The overlay takes over.
pub fn dismiss(app: &AppHandle) {
    let ended = app.state::<Hint>().0.lock().unwrap().take();
    if ended.is_some()
        && let Some(window) = app.get_webview_window(LABEL)
    {
        let _ = window.hide();
    }
}

/// The page has the verdict ready and is this tall. False if the mouse has
/// left the item by now.
pub fn show(app: &AppHandle, height: f64) -> tauri::Result<bool> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(false);
    };
    let hint = app.state::<Hint>();
    let Some(copied) = hint.current() else {
        return Ok(false);
    };
    let visible = window.is_visible()?;
    if !visible {
        // On its monitor first: another one can have another scale. A hint
        // that is seen is there already, and would be seen jumping.
        let m = copied.monitor;
        window.set_position(PhysicalPosition::new(m.x, m.y))?;
    }
    put(&window, copied, height)?;
    if !visible {
        window.show()?;
    }
    // It may have ended while the window was being placed.
    let open = hint.current().is_some();
    if !open {
        window.hide()?;
    }
    Ok(open)
}

fn put(window: &WebviewWindow, copied: Copied, height: f64) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let height = height.clamp(1.0, 600.0);
    let (x, y) = copied.place((WIDTH * scale) as i32, (height * scale).ceil() as i32);
    window.set_size(LogicalSize::new(WIDTH, height))?;
    window.set_position(PhysicalPosition::new(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copied(mouse: (i32, i32)) -> Copied {
        Copied {
            mouse,
            monitor: Area {
                x: 0,
                y: 0,
                width: 2560,
                height: 1440,
            },
            at: Instant::now(),
        }
    }

    #[test]
    fn it_goes_when_the_mouse_leaves_the_item() {
        let c = copied((1000, 700));
        assert!(!c.is_left((1000, 700)));
        assert!(!c.is_left((1030, 660)));
        assert!(c.is_left((1100, 700)));
        assert!(c.is_left((1000, 600)));
    }

    #[test]
    fn it_never_covers_the_mouse_and_stays_on_the_monitor() {
        for mouse in [(0, 0), (1280, 720), (2559, 1439), (2500, 10), (5, 1430)] {
            let (x, y) = copied(mouse).place(320, 180);
            assert!(x >= 0 && x + 320 <= 2560 && y >= 0 && y + 180 <= 1440);
            assert!(mouse.1 < y || mouse.1 >= y + 180, "{mouse:?} under {y}");
        }
    }

    #[test]
    fn an_older_copy_does_not_end_a_newer_one() {
        let hint = Hint::default();
        let (old, new) = (copied((1, 1)), copied((2, 2)));
        *hint.0.lock().unwrap() = Some(new);
        assert!(!hint.end(old));
        assert_eq!(hint.current(), Some(new));
        assert!(hint.end(new));
        assert_eq!(hint.current(), None);
    }
}
