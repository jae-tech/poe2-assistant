//! The overlay is an ordinary always-on-top window. It is never drawn into
//! the game, and showing it leaves the keyboard focus where it was.

use crate::session::Session;
use crate::tray;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow};
use ts_rs::TS;

pub const LABEL: &str = "overlay";
const POSITION_KEY: &str = "overlayPosition";
const LAYOUT_KEY: &str = "overlayLayout";
const MARGIN: i32 = 24;

/// What the player chose on the overlay itself. It is stored apart from the
/// settings, whose form would otherwise write back an older choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OverlayLayout {
    pub width: u32,
    /// The window is as tall as its content, up to this.
    pub max_height: u32,
    /// It can be neither moved nor resized.
    pub pinned: bool,
}

impl Default for OverlayLayout {
    fn default() -> Self {
        Self {
            width: 380,
            max_height: 680,
            pinned: false,
        }
    }
}

impl OverlayLayout {
    /// The same limits are in `src/lib/overlay.ts`.
    fn checked(self) -> Self {
        Self {
            width: self.width.clamp(340, 640),
            max_height: self.max_height.clamp(200, 1000),
            ..self
        }
    }
}

/// Whether clicks go through the overlay to the game. It is off after every
/// start of the app, so that starting again always brings the buttons back.
#[derive(Default)]
pub struct ClickThrough(AtomicBool);

impl ClickThrough {
    pub fn on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// How many presses are about to show the overlay. The item is judged first,
/// which takes a moment, and no hint may come up under it meanwhile.
#[derive(Default)]
pub struct Opening(AtomicU32);

pub struct OpeningGuard(AppHandle);

impl Drop for OpeningGuard {
    fn drop(&mut self) {
        self.0.state::<Opening>().0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The overlay counts as open until the result is dropped, even before it is
/// shown.
pub fn opening(app: &AppHandle) -> OpeningGuard {
    app.state::<Opening>().0.fetch_add(1, Ordering::Relaxed);
    OpeningGuard(app.clone())
}

pub async fn layout(session: &Session) -> OverlayLayout {
    let stored: Option<OverlayLayout> = session.store.setting(LAYOUT_KEY).await.ok().flatten();
    stored.unwrap_or_default().checked()
}

pub async fn save_layout(app: &AppHandle, layout: OverlayLayout) -> Result<(), String> {
    app.state::<Session>()
        .store
        .set_setting(LAYOUT_KEY, &layout.checked())
        .await
        .map_err(|e| e.to_string())?;
    app.emit_to(LABEL, "overlay-changed", ())
        .map_err(|e| e.to_string())
}

pub fn set_click_through(app: &AppHandle, on: bool) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    window.set_ignore_cursor_events(on)?;
    app.state::<ClickThrough>().0.store(on, Ordering::Relaxed);
    tray::show_click_through(app, on);
    // A click on the overlay's button gave it the keyboard. Hiding it hands
    // the keyboard back to the window behind, which is the game.
    if on && window.is_visible()? && window.is_focused()? {
        window.hide()?;
        show_without_focus(&window)?;
    }
    app.emit_to(LABEL, "overlay-changed", ())
}

/// The hotkey does nothing while there is no overlay to see the change on.
pub fn toggle_click_through(app: &AppHandle) -> tauri::Result<()> {
    match app.get_webview_window(LABEL) {
        Some(window) if window.is_visible()? => {
            set_click_through(app, !app.state::<ClickThrough>().on())
        }
        _ => Ok(()),
    }
}

/// Back to the first place and size, with buttons that can be clicked.
pub async fn reset(app: &AppHandle) -> Result<(), String> {
    let store = &app.state::<Session>().store;
    store
        .set_setting(POSITION_KEY, &None::<Position>)
        .await
        .map_err(|e| e.to_string())?;
    save_layout(app, OverlayLayout::default()).await?;
    let place = async {
        set_click_through(app, false)?;
        if let Some(window) = app.get_webview_window(LABEL) {
            arrange(app, &window).await?;
        }
        Ok(())
    };
    place.await.map_err(|e: tauri::Error| e.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Position {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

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

pub fn area(m: &tauri::Monitor) -> Area {
    Area {
        x: m.position().x,
        y: m.position().y,
        width: m.size().width as i32,
        height: m.size().height as i32,
    }
}

async fn target(app: &AppHandle, window: &WebviewWindow, width: u32) -> Option<Position> {
    let saved: Option<Option<Position>> = app
        .state::<Session>()
        .store
        .setting(POSITION_KEY)
        .await
        .ok()
        .flatten();
    let saved = saved.flatten();
    let monitors: Vec<Area> = window.available_monitors().ok()?.iter().map(area).collect();
    let main = window.primary_monitor().ok()?.as_ref().map(area);
    let main = main.or(monitors.first().copied())?;
    let width = (f64::from(width) * window.scale_factor().ok()?) as i32;
    Some(place(saved, &monitors, main, width))
}

/// Puts the window at its place in its width. The page sets the height.
async fn arrange(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let width = layout(&app.state::<Session>()).await.width;
    let height = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    if let Some(p) = target(app, window, width).await {
        window.set_position(PhysicalPosition::new(p.x, p.y))?;
    }
    window.set_size(LogicalSize::new(f64::from(width), height.height))
}

fn show_without_focus(window: &WebviewWindow) -> tauri::Result<()> {
    window.set_focusable(false)?;
    window.show()?;
    // A later click may focus it, so that Esc works there.
    window.set_focusable(true)
}

pub fn is_open(app: &AppHandle) -> bool {
    app.state::<Opening>().0.load(Ordering::Relaxed) > 0
        || app
            .get_webview_window(LABEL)
            .is_some_and(|w| w.is_visible().unwrap_or(false))
}

/// What the open overlay covers, to leave it out of a picture of the screen.
pub fn on_screen(app: &AppHandle) -> Option<capture::Area> {
    let window = app.get_webview_window(LABEL)?;
    if !window.is_visible().unwrap_or(false) {
        return None;
    }
    let (at, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
    Some(capture::Area {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    })
}

pub async fn show(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    app.emit_to(LABEL, "overlay-changed", ())?;
    if !window.is_visible()? {
        arrange(app, &window).await?;
        show_without_focus(&window)?;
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
    fn a_wider_overlay_still_starts_inside_the_screen() {
        assert_eq!(place(None, &[MAIN], MAIN, 640), Position { x: 1896, y: 96 });
    }

    #[test]
    fn a_stored_layout_stays_usable() {
        let tiny: OverlayLayout = serde_json::from_str(r#"{"width":1,"maxHeight":99999}"#).unwrap();
        let tiny = tiny.checked();
        assert_eq!((tiny.width, tiny.max_height), (340, 1000));
        assert!(!tiny.pinned);
        let first = OverlayLayout::default();
        assert_eq!(first.checked(), first);
    }

    #[test]
    fn clicks_reach_the_overlay_after_a_start() {
        assert!(!ClickThrough::default().on());
    }

    #[test]
    fn nothing_remembered_uses_the_top_right() {
        assert_eq!(place(None, &[MAIN], MAIN, 380), Position { x: 2156, y: 96 });
    }
}
