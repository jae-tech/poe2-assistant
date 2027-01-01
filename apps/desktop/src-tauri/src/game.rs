//! What the app knows about the game itself: whether it runs, how far a start
//! has come, and which character the game's log names.

use crate::commands::load_settings;
use crate::session::Session;
use crate::start::{Phase, Start, Tick};
use crate::update::Updates;
use crate::{portal, settings::Settings};
use game_log::GameLog;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager, Url};
use ts_rs::TS;

/// Every client's program starts with this: `PathOfExile_KG.exe`,
/// `PathOfExile_x64_KG.exe`, `PathOfExileSteam.exe` and so on.
const PROGRAM: &str = "pathofexile";
/// Programs of the same name that are not the game itself.
const NOT_THE_GAME: &[&str] = &["setup", "launcher", "crash"];
const LOG_FILE: &str = "logs/KakaoClient.txt";
const IDLE_PAUSE: Duration = Duration::from_secs(5);
const START_PAUSE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartStep {
    SigningIn,
    CheckingPc,
    Starting,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LogState {
    /// Switched off, or not looked at yet.
    #[default]
    Off,
    /// The game's folder is unknown or has no log.
    Missing,
    /// Read, but no character has levelled up in it.
    NoCharacter,
    Found,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameView {
    pub running: bool,
    /// `None` while nothing is being started.
    pub step: Option<StartStep>,
    /// What the player should know or do.
    pub notice: Option<String>,
    pub log: LogState,
}

#[derive(Default)]
struct Inner {
    start: Option<Start>,
    view: GameView,
}

#[derive(Default)]
pub struct Game(Mutex<Inner>);

impl Game {
    pub fn view(&self) -> GameView {
        self.0.lock().unwrap().view.clone()
    }

    /// Runs `change` and tells the windows if it changed what they show.
    fn change<T>(&self, app: &AppHandle, change: impl FnOnce(&mut Inner) -> T) -> T {
        let (out, changed) = {
            let mut inner = self.0.lock().unwrap();
            let before = inner.view.clone();
            let out = change(&mut inner);
            inner.view.step = inner.start.as_ref().map(|s| match s.phase() {
                Phase::SigningIn => StartStep::SigningIn,
                Phase::CheckingPc => StartStep::CheckingPc,
                Phase::Starting => StartStep::Starting,
            });
            (out, inner.view != before)
        };
        if changed {
            let _ = app.emit("game-changed", ());
        }
        out
    }

    /// One press of the start button.
    pub fn begin(&self, app: &AppHandle, confirm_pc: bool) -> Result<(), String> {
        if game_runs() {
            return Err("게임이 이미 실행 중입니다.".into());
        }
        let fresh = self.change(app, |g| {
            if g.start.is_some() {
                return false;
            }
            g.start = Some(Start::new(portal::LABEL, confirm_pc, Instant::now()));
            g.view.notice = None;
            true
        });
        if !fresh {
            return Ok(());
        }
        portal::begin(app).map_err(|e| {
            self.change(app, |g| g.start = None);
            format!("시작 창을 열지 못했습니다: {e}")
        })
    }

    pub fn cancel(&self, app: &AppHandle) {
        self.change(app, |g| {
            g.start = None;
            g.view.notice = None;
        });
        portal::leave(app);
    }

    /// Shows the page the start is on.
    pub fn show(&self, app: &AppHandle) {
        let label = {
            let inner = self.0.lock().unwrap();
            inner.start.as_ref().map(|s| s.label().to_owned())
        };
        portal::show(app, label.as_deref().unwrap_or(portal::LABEL));
    }

    /// A page finished loading. Returns the script to run on it.
    pub fn loaded(&self, app: &AppHandle, label: &str, url: &Url) -> Option<String> {
        let loaded = self.change(app, |g| {
            let loaded = g.start.as_mut()?.loaded(label, url, Instant::now());
            g.view.notice = loaded
                .needs_player
                .then(|| "직접 확인이 필요합니다. 열린 창에서 계속 진행해 주세요.".to_owned());
            Some(loaded)
        })?;
        if loaded.needs_player {
            portal::show(app, label);
        }
        loaded.script
    }

    pub fn starter_called(&self, app: &AppHandle) -> bool {
        self.change(app, |g| {
            g.start
                .as_mut()
                .is_some_and(|s| s.starter_called(Instant::now()))
        })
    }

    /// A page wanted to go somewhere that is not an official Kakao page.
    pub fn blocked(&self, app: &AppHandle, place: &str) {
        self.change(app, |g| {
            g.view.notice = Some(format!("공식 주소가 아니어서 차단했습니다: {place}"));
        });
    }

    /// Looks at the game and moves a start along. True while one is going on.
    fn tick(&self, app: &AppHandle) -> bool {
        let running = game_runs();
        let (show, done) = self.change(app, |g| {
            g.view.running = running;
            let Some(start) = &mut g.start else {
                return (None, false);
            };
            if running {
                g.start = None;
                g.view.notice = None;
                return (None, true);
            }
            let notice = match start.tick(Instant::now()) {
                Tick::Wait => return (None, false),
                Tick::Show(label) => {
                    g.view.notice =
                        Some("진행이 멈췄습니다. 열린 창에서 계속 진행해 주세요.".to_owned());
                    return (Some(label), false);
                }
                Tick::Late => {
                    "게임이 아직 실행되지 않았습니다. 카카오게임즈 스타터 창을 확인해 주세요."
                }
                Tick::GaveUp => "10분 안에 게임이 실행되지 않아 취소했습니다. 다시 시도해 주세요.",
            };
            g.start = None;
            g.view.notice = Some(notice.to_owned());
            (None, false)
        });
        if let Some(label) = show {
            portal::show(app, &label);
        }
        if done {
            portal::put_away(app);
        }
        self.0.lock().unwrap().start.is_some()
    }
}

/// Looks at the names of running programs and at nothing else about them.
fn game_runs() -> bool {
    let Ok(mut system) = System::new() else {
        return false;
    };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(is_game)
}

fn is_game(process: &sysinfo::Process) -> bool {
    is_game_name(&process.name().to_string_lossy())
}

fn is_game_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with(PROGRAM)
        && name.ends_with(".exe")
        && !NOT_THE_GAME.iter().any(|other| name.contains(other))
}

/// The window that gets the keys right now, and its program.
#[cfg(windows)]
pub fn front_window() -> Option<(isize, u32)> {
    let window = winsafe::HWND::GetForegroundWindow()?;
    Some((window.ptr() as isize, window.GetWindowThreadProcessId().1))
}

#[cfg(not(windows))]
pub fn front_window() -> Option<(isize, u32)> {
    None
}

/// The middle of the window in front, on the desktop.
#[cfg(windows)]
pub fn front_middle() -> Option<(i32, i32)> {
    let r = winsafe::HWND::GetForegroundWindow()?.GetWindowRect().ok()?;
    Some(((r.left + r.right) / 2, (r.top + r.bottom) / 2))
}

#[cfg(not(windows))]
pub fn front_middle() -> Option<(i32, i32)> {
    None
}

/// Whether the player is in the game right now and not in another program.
pub fn in_front() -> bool {
    front_window().is_some_and(|(_, program)| is_game_program(program))
}

pub fn is_game_program(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    let Ok(mut system) = System::new() else {
        return false;
    };
    let only = [pid];
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&only),
        true,
        ProcessRefreshKind::nothing(),
    );
    system.process(pid).is_some_and(is_game)
}

fn log_path(settings: &Settings) -> Option<PathBuf> {
    let folder = if settings.game_folder.is_empty() {
        installed_folder()?
    } else {
        PathBuf::from(&settings.game_folder)
    };
    Some(folder.join(LOG_FILE))
}

/// The Kakao client writes down where it was installed.
#[cfg(windows)]
fn installed_folder() -> Option<PathBuf> {
    windows_registry::CURRENT_USER
        .open("Software\\KakaoGames\\POE2")
        .and_then(|key| key.get_string("InstallPath"))
        .ok()
        .map(PathBuf::from)
}

#[cfg(not(windows))]
fn installed_folder() -> Option<PathBuf> {
    None
}

/// Reads the log's new lines, if the player allows it, and keeps the
/// character in the app the same as in the game.
fn follow(app: &AppHandle, log: &mut Option<GameLog>) -> LogState {
    let session = app.state::<Session>();
    let settings = tauri::async_runtime::block_on(load_settings(&session));
    if !settings.follow_log {
        *log = None;
        return LogState::Off;
    }
    let Some(path) = log_path(&settings) else {
        return LogState::Missing;
    };
    if log.as_ref().is_none_or(|l| l.path() != path) {
        *log = Some(GameLog::new(path));
    }
    let Some(log) = log else {
        return LogState::Missing;
    };
    if log.catch_up().is_err() {
        return LogState::Missing;
    }
    if session.arrive(log.area()) {
        crate::commands::changed(app);
    }
    let Some(seen) = log.current() else {
        return LogState::NoCharacter;
    };
    if let Ok(true) = tauri::async_runtime::block_on(session.follow(seen)) {
        crate::commands::character_changed(app);
    }
    // After `follow`, so that a character new to the app is known by now.
    if let Ok(true) = tauri::async_runtime::block_on(session.learn(&log.histories())) {
        crate::commands::character_changed(app);
    }
    LogState::Found
}

/// Runs for as long as the app does.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut log = None;
        loop {
            let state = follow(&app, &mut log);
            let game = app.state::<Game>();
            game.change(&app, |g| g.view.log = state);
            let starting = game.tick(&app);
            if starting {
                // An update must not end the app halfway.
                app.state::<Updates>().used();
            }
            std::thread::sleep(if starting { START_PAUSE } else { IDLE_PAUSE });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_client_is_the_game() {
        for name in [
            "PathOfExile_KG.exe",
            "PathOfExile_x64_KG.exe",
            "PathOfExile2_KG.exe",
            "PathOfExileSteam.exe",
            "PathOfExile_x64Steam.exe",
            "pathofexile.exe",
        ] {
            assert!(is_game_name(name), "{name}");
        }
    }

    #[test]
    fn other_programs_are_not_the_game() {
        for name in [
            "PathOfExile2_Setup.exe",
            "PathOfExileLauncher.exe",
            "poe2-companion.exe",
            "chrome.exe",
            "",
        ] {
            assert!(!is_game_name(name), "{name}");
        }
    }
}
