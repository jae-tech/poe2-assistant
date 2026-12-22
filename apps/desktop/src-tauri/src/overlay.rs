//! The overlay is an ordinary always-on-top window. It is never drawn into
//! the game, and showing it leaves the keyboard focus where it was.

use crate::session::Session;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};

pub const LABEL: &str = "overlay";
const POSITION_KEY: &str = "overlayPosition";
const MARGIN: i32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Position {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Area {
    /// The drag bar must stay reachable: its middle has to be on the monitor.
    fn holds(&self, p: Position, window_width: i32) -> bool {
        let middle = p.x + window_width / 2;
        (self.x..self.x + self.width).contains(&middle)
            && (self.y..self.y + self.height - MARGIN).contains(&p.y)
    }

    fn top_right(&self, window_width: i32) -> Position {
        Position {
            x: self.x + self.width - window_width - MARGIN,
            y: self.y + MARGIN * 4,
        }
    }
}

/// The remembered place, unless that monitor is gone.
fn place(saved: Option<Position>, monitors: &[Area], main: Area, window_width: i32) -> Position {
    saved
        .filter(|p| monitors.iter().any(|m| m.holds(*p, window_width)))
        .unwrap_or_else(|| main.top_right(window_width))
}

fn area(m: &tauri::Monitor) -> Area {
    Area {
        x: m.position().x,
        y: m.position().y,
        width: m.size().width as i32,
        height: m.size().height as i32,
    }
}

async fn target(app: &AppHandle, window: &WebviewWindow) -> Option<Position> {
    let saved = app
        .state::<Session>()
        .store
        .setting(POSITION_KEY)
        .await
        .ok()
        .flatten();
    let monitors: Vec<Area> = window.available_monitors().ok()?.iter().map(area).collect();
    let main = window.primary_monitor().ok()?.as_ref().map(area);
    let main = main.or(monitors.first().copied())?;
    let width = window.outer_size().ok()?.width as i32;
    Some(place(saved, &monitors, main, width))
}

pub async fn show(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    app.emit_to(LABEL, "overlay-changed", ())?;
    if !window.is_visible()? {
        if let Some(p) = target(app, &window).await {
            window.set_position(PhysicalPosition::new(p.x, p.y))?;
        }
        window.show()?;
        // Shown without taking focus. A later click may focus it, so that
        // Esc works there.
        window.set_focusable(true)?;
    }
    Ok(())
}

pub async fn hide(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    if !window.is_visible()? {
        return Ok(());
    }
    let at = window.outer_position()?;
    window.hide()?;
    window.set_focusable(false)?;
    let position = Position { x: at.x, y: at.y };
    // Forgetting a position is harmless; the default place is used next time.
    let _ = app
        .state::<Session>()
        .store
        .set_setting(POSITION_KEY, &position)
        .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Area = Area {
        x: -1920,
        y: 0,
        width: 1920,
        height: 1080,
    };
    const MAIN: Area = Area {
        x: 0,
        y: 0,
        width: 2560,
        height: 1440,
    };

    #[test]
    fn a_remembered_place_on_a_second_monitor_is_kept() {
        let p = Position { x: -1500, y: 200 };
        assert_eq!(place(Some(p), &[MAIN, LEFT], MAIN, 380), p);
    }

    #[test]
    fn a_place_on_a_missing_monitor_falls_back() {
        let p = Position { x: -1500, y: 200 };
        assert_eq!(
            place(Some(p), &[MAIN], MAIN, 380),
            Position { x: 2156, y: 96 }
        );
    }

    #[test]
    fn nothing_remembered_uses_the_top_right() {
        assert_eq!(place(None, &[MAIN], MAIN, 380), Position { x: 2156, y: 96 });
    }
}
