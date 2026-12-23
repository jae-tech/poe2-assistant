//! Looks for a newer version of this app, downloads it in the background and
//! installs it when nobody is using the app.
//!
//! The installer comes from this repository's GitHub releases and is only run
//! when its signature matches the public key in `tauri.conf.json`.

use crate::{overlay, session::Session, tray};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use ts_rs::TS;

const FIRST_CHECK: Duration = Duration::from_secs(5);
/// Short, so that a release is noticed within minutes. GitHub starts to refuse
/// at dozens of requests a minute.
const CHECK_EVERY: Duration = Duration::from_secs(5 * 60);
/// The installer is a large download, so one that did not start is not
/// fetched again right away.
const AFTER_FAILED_INSTALL: Duration = Duration::from_secs(3 * 60 * 60);
const TICK: Duration = Duration::from_secs(30);
/// Without a use for this long, a restart is not noticed.
const IDLE: Duration = Duration::from_secs(10 * 60);
const ANSWER: Duration = Duration::from_secs(30);
const DOWNLOAD: Duration = Duration::from_secs(30 * 60);
/// Whether the app updates by itself.
const AUTOMATIC_KEY: &str = "autoUpdate";
/// The version that was installed unasked and must start in the tray.
const QUIET_START_KEY: &str = "quietStartVersion";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UpdateStatus {
    /// Not looked yet.
    #[default]
    Unknown,
    Checking,
    Downloading,
    Latest,
    /// Downloaded and waiting to be installed.
    Ready,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateView {
    pub status: UpdateStatus,
    /// The newer version, once one is known.
    pub version: Option<String>,
    /// What that version changes, one entry per line of its release notes.
    pub changes: Vec<String>,
    /// Checks and installs without being asked.
    pub automatic: bool,
}

struct Ready {
    update: Update,
    installer: Vec<u8>,
}

struct State {
    view: UpdateView,
    ready: Option<Arc<Ready>>,
    last_use: Instant,
    checking: bool,
    last_check: Option<Instant>,
    /// From the last check to the next one nobody asks for.
    wait: Duration,
    automatic: bool,
}

pub struct Updates(Mutex<State>);

impl Default for Updates {
    fn default() -> Self {
        Self(Mutex::new(State {
            view: UpdateView::default(),
            ready: None,
            last_use: Instant::now(),
            checking: false,
            last_check: None,
            wait: CHECK_EVERY,
            automatic: true,
        }))
    }
}

impl Updates {
    pub fn view(&self) -> UpdateView {
        let state = self.0.lock().unwrap();
        UpdateView {
            automatic: state.automatic,
            ..state.view.clone()
        }
    }

    /// The player just did something with the app.
    pub fn used(&self) {
        self.0.lock().unwrap().last_use = Instant::now();
    }

    /// False when a check is already going on.
    fn begin(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.checking {
            return false;
        }
        state.checking = true;
        state.last_check = Some(Instant::now());
        state.wait = CHECK_EVERY;
        // What is ready stays on offer while something newer is looked for.
        if state.ready.is_none() {
            state.view.status = UpdateStatus::Checking;
        }
        true
    }

    fn ready(&self) -> Option<Arc<Ready>> {
        self.0.lock().unwrap().ready.clone()
    }
}

/// What the app does once the installer is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Starts in the tray, so that no window comes up over the game.
    Tray,
    /// Starts with its window, because the player asked for the update.
    Window,
    Quit,
}

fn may_install_unasked(window_open: bool, unused_for: Duration) -> bool {
    !window_open && unused_for >= IDLE
}

fn check_is_due(automatic: bool, last_check: Option<Duration>, wait: Duration) -> bool {
    automatic && last_check.is_none_or(|ago| ago >= wait)
}

fn changes(notes: Option<&str>) -> Vec<String> {
    notes
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().trim_start_matches("- ").to_owned())
        .filter(|l| !l.is_empty())
        .collect()
}

fn set(app: &AppHandle, change: impl FnOnce(&mut State)) {
    change(&mut app.state::<Updates>().0.lock().unwrap());
    tray::refresh(app);
    let _ = app.emit("update-changed", ());
}

/// Checks now, and downloads what it finds.
pub async fn check(app: &AppHandle) {
    if !app.state::<Updates>().begin() {
        return;
    }
    set(app, |_| ());
    let found = look(app).await;
    set(app, |state| {
        state.checking = false;
        match (found, &state.ready) {
            (Ok(Some(ready)), _) => {
                state.view = view_of(&ready.update, UpdateStatus::Ready);
                state.ready = Some(Arc::new(ready));
            }
            // What was downloaded before is still good.
            (_, Some(ready)) => state.view = view_of(&ready.update, UpdateStatus::Ready),
            (Ok(None), None) => {
                state.view = UpdateView {
                    status: UpdateStatus::Latest,
                    ..UpdateView::default()
                };
            }
            (Err(e), None) => {
                eprintln!("update: {e}");
                state.view.status = UpdateStatus::Failed;
            }
        }
    });
}

fn view_of(update: &Update, status: UpdateStatus) -> UpdateView {
    UpdateView {
        status,
        version: Some(update.version.clone()),
        changes: changes(update.body.as_deref()),
        ..UpdateView::default()
    }
}

/// `None` when there is nothing newer than what runs or is already here.
async fn look(app: &AppHandle) -> Result<Option<Ready>, Box<dyn std::error::Error + Send + Sync>> {
    let updater = app.updater()?;
    let Some(update) = tokio::time::timeout(ANSWER, updater.check()).await?? else {
        return Ok(None);
    };
    let known = app.state::<Updates>().ready();
    if known.is_some_and(|r| r.update.version == update.version) {
        return Ok(None);
    }
    set(app, |state| {
        if state.ready.is_none() {
            state.view = view_of(&update, UpdateStatus::Downloading);
        }
    });
    let installer = tokio::time::timeout(DOWNLOAD, update.download(|_, _| (), || ())).await??;
    Ok(Some(Ready { update, installer }))
}

/// Runs the downloaded installer, which ends this app. Returns only when
/// there is nothing to install or the installer did not start.
pub async fn install(app: &AppHandle, after: After) -> Result<(), String> {
    let ready = app.state::<Updates>().ready();
    let ready = ready.ok_or("설치할 새 버전이 없습니다.")?;
    let quiet = (after == After::Tray).then(|| ready.update.version.clone());
    let store = &app.state::<Session>().store;
    let _ = store.set_setting(QUIET_START_KEY, &quiet).await;
    let _ = overlay::hide(app).await;
    let handle = app.clone();
    let installed = tauri::async_runtime::spawn_blocking(move || {
        // Its files are replaced too, and Windows locks those of a running program.
        handle.state::<Session>().judge.stop();
        let update = ready.update.clone();
        update
            .restart_after_install(after != After::Quit)
            .install(&ready.installer)
    })
    .await;
    let error = match installed {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(e)) => e.to_string(),
        Err(e) => e.to_string(),
    };
    eprintln!("update: {error}");
    // Tried again after a later check, from a fresh download.
    set(app, |state| {
        state.ready = None;
        state.last_check = Some(Instant::now());
        state.wait = AFTER_FAILED_INSTALL;
        state.view.status = UpdateStatus::Failed;
    });
    Err("업데이트를 설치하지 못했습니다. 잠시 후 다시 시도해 주세요.".to_owned())
}

/// Off means that nothing is looked for, downloaded or installed until the
/// player asks for it.
pub async fn set_automatic(app: &AppHandle, automatic: bool) -> Result<(), String> {
    let store = &app.state::<Session>().store;
    let saved = store.set_setting(AUTOMATIC_KEY, &automatic).await;
    saved.map_err(|e| e.to_string())?;
    set(app, |state| state.automatic = automatic);
    Ok(())
}

/// The player's choice from an earlier run.
pub async fn load_automatic(session: &Session, updates: &Updates) {
    if let Ok(Some(automatic)) = session.store.setting(AUTOMATIC_KEY).await {
        updates.0.lock().unwrap().automatic = automatic;
    }
}

/// Whether this start follows an update nobody asked for. True only once.
pub async fn starts_quietly(session: &Session) -> bool {
    let version: Option<Option<String>> =
        session.store.setting(QUIET_START_KEY).await.ok().flatten();
    let Some(Some(version)) = version else {
        return false;
    };
    let _ = session
        .store
        .set_setting(QUIET_START_KEY, &None::<String>)
        .await;
    // Another version here means that the installer failed.
    version == env!("CARGO_PKG_VERSION")
}

/// Any window counts, the overlay too.
fn window_open(app: &AppHandle) -> bool {
    let windows = app.webview_windows();
    windows.values().any(|w| w.is_visible().unwrap_or(true))
}

/// While automatic updates are on, checks from time to time and installs what
/// is ready once the app is idle.
pub async fn keep_current(app: AppHandle) {
    tokio::time::sleep(FIRST_CHECK).await;
    loop {
        let (due, install_ready) = {
            let updates = app.state::<Updates>();
            let state = updates.0.lock().unwrap();
            let idle = may_install_unasked(window_open(&app), state.last_use.elapsed());
            (
                check_is_due(
                    state.automatic,
                    state.last_check.map(|t| t.elapsed()),
                    state.wait,
                ),
                state.automatic && state.ready.is_some() && idle,
            )
        };
        if install_ready {
            let _ = install(&app, After::Tray).await;
        } else if due {
            check(&app).await;
        }
        tokio::time::sleep(TICK).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_restarts_while_the_app_is_in_use() {
        assert!(may_install_unasked(false, IDLE));
        assert!(!may_install_unasked(true, IDLE));
        assert!(!may_install_unasked(false, IDLE - Duration::from_secs(1)));
    }

    #[test]
    fn the_app_looks_by_itself_only_when_that_is_on() {
        let due = |automatic, ago| check_is_due(automatic, ago, CHECK_EVERY);
        assert!(due(true, None));
        assert!(due(true, Some(CHECK_EVERY)));
        assert!(!due(true, Some(TICK)));
        assert!(!due(false, None));
        assert!(!due(false, Some(CHECK_EVERY)));
    }

    #[test]
    fn turning_automatic_updates_off_is_remembered() {
        use tauri::async_runtime::block_on;
        let store = block_on(persistence::Store::in_memory()).unwrap();
        let judge = crate::build::Judge::new("nowhere".into(), || ());
        let session = Session::new(store, judge, crate::prices::Prices::offline());
        let updates = Updates::default();
        block_on(load_automatic(&session, &updates));
        assert!(updates.view().automatic);
        block_on(session.store.set_setting(AUTOMATIC_KEY, &false)).unwrap();
        block_on(load_automatic(&session, &updates));
        assert!(!updates.view().automatic);
    }

    #[test]
    fn only_one_check_runs_at_a_time() {
        let updates = Updates::default();
        assert!(updates.begin());
        assert_eq!(updates.view().status, UpdateStatus::Checking);
        assert!(!updates.begin());
    }

    #[test]
    fn release_notes_become_a_list() {
        assert_eq!(
            changes(Some("- 트레이 추가\n\n업데이트 탭\r\n")),
            ["트레이 추가", "업데이트 탭"]
        );
        assert!(changes(None).is_empty());
    }

    #[test]
    fn only_the_installed_version_starts_in_the_tray_and_only_once() {
        use tauri::async_runtime::block_on;
        let start = |version: &str| {
            let store = block_on(persistence::Store::in_memory()).unwrap();
            block_on(store.set_setting(QUIET_START_KEY, &Some(version))).unwrap();
            let judge = crate::build::Judge::new("nowhere".into(), || ());
            let session = Session::new(store, judge, crate::prices::Prices::offline());
            [
                block_on(starts_quietly(&session)),
                block_on(starts_quietly(&session)),
            ]
        };
        assert_eq!(start(env!("CARGO_PKG_VERSION")), [true, false]);
        assert_eq!(start("0.0.1"), [false, false]);
    }
}
