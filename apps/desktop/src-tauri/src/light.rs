//! Evens out how bright the game's areas are, by bending the gamma of the
//! monitor the game is on. The game itself is not touched. Off until the player
//! switches it on, see `docs/adr/0025`.

use crate::settings::Settings;
use crate::{game, report};
use screen_light::{Follower, Monitor, Ramp};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

const PAUSE: Duration = Duration::from_millis(250);
/// The screen is looked at once a second.
const LOOK: u32 = 4;
/// So many black looks in a row are no loading screen any more.
const NEVER_SEEN: u32 = 60;
const BEFORE: &str = "screen-before.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Outcome {
    Working,
    /// The monitor shows HDR, where bending is not defined.
    Hdr,
    /// Windows or the graphics driver does not take the change.
    Refused,
    /// The game's picture is black for other programs.
    Unseen,
}

/// The monitor as it was. It is also in a file while it is changed, because
/// Windows keeps the change when the app ends without undoing it.
#[derive(Serialize, Deserialize)]
struct Before {
    monitor: String,
    steps: Vec<u16>,
}

struct Bending {
    monitor: Monitor,
    before: Ramp,
    follower: Follower,
    bent: bool,
}

#[derive(Default)]
struct Inner {
    on: bool,
    strength: f64,
    /// The game's window while the player is in the game.
    game: Option<isize>,
    paused: bool,
    bending: Option<Bending>,
    /// The monitor that did not take it, until the player comes back to the game.
    given_up: Option<Monitor>,
    outcome: Option<Outcome>,
    looks: u32,
    black: u32,
}

pub struct Light {
    inner: Mutex<Inner>,
    file: PathBuf,
}

impl Light {
    /// Also undoes what an app that crashed has left behind.
    pub fn new(folder: &Path) -> Self {
        let light = Self {
            inner: Mutex::default(),
            file: folder.join(BEFORE),
        };
        let left = std::fs::read(&light.file)
            .ok()
            .and_then(|f| serde_json::from_slice::<Before>(&f).ok());
        if let Some(before) = left
            && let Some(ramp) = Ramp::new(before.steps)
        {
            Monitor::named(before.monitor).set_ramp(&ramp);
        }
        let _ = std::fs::remove_file(&light.file);
        light
    }

    pub fn set(&self, settings: &Settings) {
        let mut inner = self.inner.lock().unwrap();
        inner.on = settings.auto_light;
        inner.strength = f64::from(settings.light_strength) / 100.0;
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.inner.lock().unwrap().outcome
    }

    /// `game` is `None` while one of the app's own windows lies over the game.
    pub fn follow_front(&self, in_game: bool, game: Option<isize>) {
        let mut inner = self.inner.lock().unwrap();
        if !in_game {
            inner.game = None;
            inner.given_up = None;
        } else if game.is_some() {
            inner.game = game;
        }
    }

    /// Puts the screen back and leaves it alone until `resume`.
    pub fn pause(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.paused = true;
        self.restore(&mut inner);
    }

    pub fn resume(&self) {
        self.inner.lock().unwrap().paused = false;
    }

    fn restore(&self, inner: &mut Inner) {
        if let Some(bending) = inner.bending.take()
            && bending.bent
        {
            bending.monitor.set_ramp(&bending.before);
            let _ = std::fs::remove_file(&self.file);
        }
    }

    fn remember(&self, bending: &Bending) -> bool {
        let before = Before {
            monitor: bending.monitor.name().to_owned(),
            steps: bending.before.steps().to_vec(),
        };
        let written = serde_json::to_vec(&before)
            .map_err(|e| e.to_string())
            .and_then(|f| std::fs::write(&self.file, f).map_err(|e| e.to_string()));
        if let Err(e) = &written {
            report::note(&format!("light: {e}"));
        }
        written.is_ok()
    }

    fn give_up(&self, inner: &mut Inner, monitor: Monitor, why: Outcome) {
        self.restore(inner);
        inner.given_up = Some(monitor);
        inner.outcome = Some(why);
    }

    /// True if the settings have something new to show.
    fn tick(&self) -> bool {
        let inner = &mut *self.inner.lock().unwrap();
        let before = inner.outcome;
        match inner.game.filter(|_| inner.on && !inner.paused) {
            Some(window) => self.follow(inner, window),
            None => self.restore(inner),
        }
        inner.outcome != before
    }

    fn follow(&self, inner: &mut Inner, window: isize) {
        // Another window may have come to the front a moment ago, and the app's
        // own windows are no part of the scene.
        let in_front = game::front_window().is_some_and(|(front, _)| front == window);
        inner.looks += 1;
        if in_front && inner.looks >= LOOK {
            inner.looks = 0;
            self.look(inner, window);
        }
        let Some(bending) = &mut inner.bending else {
            return;
        };
        let Some(exponent) = bending.follower.step() else {
            return;
        };
        if !bending.bent {
            if !self.remember(bending) {
                return;
            }
            bending.bent = true;
        }
        let ramp = bending.before.bent(exponent);
        let taken = bending.monitor.set_ramp(&ramp)
            // Windows can refuse and still call it a success.
            && (ramp == bending.before
                || bending.monitor.ramp().is_some_and(|now| now != bending.before));
        if taken {
            inner.outcome = Some(Outcome::Working);
        } else {
            let monitor = bending.monitor.clone();
            self.give_up(inner, monitor, Outcome::Refused);
        }
    }

    fn look(&self, inner: &mut Inner, window: isize) {
        let Some(monitor) = Monitor::of(window) else {
            return;
        };
        if inner.given_up.as_ref() == Some(&monitor) {
            return;
        }
        if inner.bending.as_ref().map(|b| &b.monitor) != Some(&monitor) {
            self.restore(inner);
            if monitor.is_hdr() {
                return self.give_up(inner, monitor, Outcome::Hdr);
            }
            let Some(before) = monitor.ramp() else {
                return self.give_up(inner, monitor, Outcome::Refused);
            };
            inner.black = 0;
            inner.bending = Some(Bending {
                monitor,
                before,
                follower: Follower::default(),
                bent: false,
            });
        }
        let Some(bending) = &mut inner.bending else {
            return;
        };
        let brightness = screen_light::brightness(window).unwrap_or(0.0);
        if bending.follower.see(brightness, inner.strength) {
            inner.black = 0;
            if inner.outcome == Some(Outcome::Unseen) {
                inner.outcome = None;
            }
        } else {
            inner.black += 1;
            if inner.black == NEVER_SEEN {
                inner.outcome = Some(Outcome::Unseen);
            }
        }
    }
}

/// Changing the ramp can take Windows a fifth of a second, so this has a thread
/// of its own.
pub fn watch(app: AppHandle) {
    if !cfg!(windows) {
        return;
    }
    std::thread::spawn(move || {
        loop {
            if app.state::<Light>().tick() {
                let _ = app.emit("data-changed", ());
            }
            std::thread::sleep(PAUSE);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("light-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn what_a_crash_left_is_undone_once() {
        let folder = folder("crash");
        let file = folder.join(BEFORE);
        let left = Before {
            monitor: "none".into(),
            steps: vec![0; Ramp::LENGTH],
        };
        std::fs::write(&file, serde_json::to_vec(&left).unwrap()).unwrap();
        Light::new(&folder);
        assert!(!file.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_app_over_the_game_keeps_the_games_window() {
        let folder = folder("front");
        let light = Light::new(&folder);
        let game = || light.inner.lock().unwrap().game;
        light.follow_front(true, Some(7));
        light.follow_front(true, None);
        assert_eq!(game(), Some(7));
        light.follow_front(false, Some(9));
        assert_eq!(game(), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
