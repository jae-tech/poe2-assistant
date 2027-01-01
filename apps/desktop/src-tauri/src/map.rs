//! Marks the ways that are still open while the game's map lies over the scene.
//!
//! The screen is looked at a few times a second, only while the player is in the
//! game and only if they switched this on, see `docs/adr/0026`. The marks are in
//! a window of their own that gets neither clicks nor the keyboard and that
//! Windows leaves out of pictures of the screen, so they are never read back.

use crate::settings::Settings;
use crate::update::Updates;
use crate::{game, overlay, report};
use capture::{Area, CaptureError};
use map_reader::{Guide, Opening, Picture};
use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use ts_rs::TS;

pub const LABEL: &str = "map";
/// While the map is open.
const FAST: Duration = Duration::from_millis(250);
/// How long it can take to notice that it was opened.
const SLOW: Duration = Duration::from_millis(500);
/// A bright spell can hide the map for a moment.
const MISSES: u32 = 2;
/// More marks than this would hide the map.
const MOST: usize = 12;

/// A mark, as shares of the monitor's width and height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Mark {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Default)]
struct Inner {
    on: bool,
    in_game: bool,
}

#[derive(Default)]
pub struct MapGuide(Mutex<Inner>);

impl MapGuide {
    pub fn set(&self, settings: &Settings) {
        self.0.lock().unwrap().on = settings.map_guide;
    }

    pub fn follow_front(&self, in_game: bool) {
        self.0.lock().unwrap().in_game = in_game;
    }

    fn is_wanted(&self) -> bool {
        let inner = self.0.lock().unwrap();
        inner.on && inner.in_game
    }
}

/// What the last pictures showed.
#[derive(Default)]
struct Watch {
    guide: Guide,
    open: bool,
    marks: Vec<Mark>,
    misses: u32,
}

impl Watch {
    /// The marks to show now, the one to go to first. `None` closes them.
    fn see(&mut self, openings: Option<Vec<Opening>>, wide: f64) -> Option<Vec<Mark>> {
        let Some(openings) = openings else {
            self.misses += 1;
            if self.misses >= MISSES {
                *self = Self::default();
            }
            return self.open.then(|| self.marks.clone());
        };
        self.misses = 0;
        self.open = true;
        let sorted = self.guide.sort(openings, wide);
        let mark = |o: &Opening| Mark { x: o.x, y: o.y };
        self.marks = sorted.iter().take(MOST).map(mark).collect();
        Some(self.marks.clone())
    }
}

fn show(app: &AppHandle, marks: &[Mark], monitor: Area) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    app.emit_to(LABEL, "map-changed", marks)?;
    let at = PhysicalPosition::new(monitor.x, monitor.y);
    let size = PhysicalSize::new(monitor.width, monitor.height);
    if window.outer_position()? != at {
        window.set_position(at)?;
    }
    if window.inner_size()? != size {
        window.set_size(size)?;
    }
    if !window.is_visible()? {
        window.show()?;
    }
    Ok(())
}

fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL)
        && window.is_visible().unwrap_or(false)
    {
        // The old marks must not be seen for a moment the next time.
        let _ = app.emit_to(LABEL, "map-changed", Vec::<Mark>::new());
        let _ = window.hide();
    }
}

fn look(app: &AppHandle, watch: &mut Watch) -> Result<(), CaptureError> {
    let Some(middle) = game::front_middle() else {
        return Ok(());
    };
    let screen = capture::screen(middle, overlay::on_screen(app))?;
    let openings = map_reader::read(Picture {
        width: screen.width,
        height: screen.height,
        rgba: &screen.rgba,
    });
    let wide = screen.width as f64 / screen.height as f64;
    let marks = watch.see(openings, wide);
    // The player may have left the game while the picture was read.
    match marks.filter(|_| app.state::<MapGuide>().is_wanted()) {
        Some(marks) => {
            app.state::<Updates>().used();
            if let Err(e) = show(app, &marks, screen.area) {
                report::note(&format!("map: {e}"));
            }
        }
        None => hide(app),
    }
    Ok(())
}

pub fn watch(app: AppHandle) {
    if !cfg!(windows) {
        return;
    }
    std::thread::spawn(move || {
        let mut watch = Watch::default();
        let mut failed = false;
        loop {
            if app.state::<MapGuide>().is_wanted() {
                let seen = look(&app, &mut watch);
                if let Err(e) = &seen {
                    hide(&app);
                    // Once, not several times a second.
                    if !failed {
                        report::note(&format!("map: {e}"));
                    }
                }
                failed = seen.is_err();
            } else {
                hide(&app);
                watch = Watch::default();
            }
            std::thread::sleep(if watch.open { FAST } else { SLOW });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening(x: f64) -> Opening {
        Opening {
            x,
            y: 0.5,
            length: 0.1,
        }
    }

    #[test]
    fn nothing_is_read_unless_switched_on_and_in_the_game() {
        let guide = MapGuide::default();
        guide.follow_front(true);
        assert!(!guide.is_wanted());
        guide.set(&Settings {
            map_guide: true,
            ..Default::default()
        });
        assert!(guide.is_wanted());
        guide.follow_front(false);
        assert!(!guide.is_wanted());
    }

    #[test]
    fn the_marks_outlast_one_picture_without_a_map() {
        let mut watch = Watch::default();
        assert_eq!(watch.see(None, 1.6), None);
        let marks = watch.see(Some(vec![opening(0.9), opening(0.4)]), 1.6);
        assert_eq!(marks.as_ref().unwrap()[0], Mark { x: 0.4, y: 0.5 });
        assert_eq!(watch.see(None, 1.6), marks);
        assert_eq!(watch.see(None, 1.6), None);
    }

    #[test]
    fn a_map_without_open_ways_stays_open() {
        let mut watch = Watch::default();
        assert_eq!(watch.see(Some(Vec::new()), 1.6), Some(Vec::new()));
        assert!(watch.open);
    }
}
