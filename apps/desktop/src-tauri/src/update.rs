//! Looks for a newer version of this app, downloads it in the background and
//! installs it when nobody is using the app.
//!
//! The installer comes from this repository's GitHub releases and is only run
//! when its signature matches the public key in `tauri.conf.json`.

use crate::{notice, overlay, session::Session, tray};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use ts_rs::TS;

/// Shorter only in the build that update-test installs.
const MINUTE: Duration = Duration::from_secs(if cfg!(feature = "short-waits") {
    12
} else {
    60
});
const FIRST_CHECK: Duration = Duration::from_secs(5);
/// Short, so that a release is noticed within minutes. GitHub starts to refuse
/// at dozens of requests a minute.
const CHECK_EVERY: Duration = MINUTE.saturating_mul(5);
/// The installer is a large download, so one that did not start is not
/// fetched again right away.
const AFTER_FAILED_INSTALL: Duration = Duration::from_secs(3 * 60 * 60);
const TICK: Duration = Duration::from_secs(30);
/// Without a use for this long, a restart is not noticed.
const IDLE: Duration = MINUTE.saturating_mul(10);
const ANSWER: Duration = Duration::from_secs(30);
const DOWNLOAD: Duration = Duration::from_secs(30 * 60);
/// Whether the app updates by itself.
const AUTOMATIC_KEY: &str = "autoUpdate";
/// Whether Windows says that a version is ready.
const NOTICE_KEY: &str = "updateNotice";
/// The version that was installed unasked and must start in the tray.
const QUIET_START_KEY: &str = "quietStartVersion";
/// The version the player asked for, which must start with its window. The
/// installer repeats the arguments of the old run, so these alone would keep
/// an app that Windows had started in the tray.
const WINDOW_START_KEY: &str = "windowStartVersion";
/// The version the player was told about, so that it is said only once.
const TOLD_KEY: &str = "toldVersion";
/// The version whose installer was started last. The installer runs without a
/// window and after this app has ended, so only the next start can tell
/// whether it worked.
const INSTALLING_KEY: &str = "installingVersion";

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
    /// What is new in that version.
    pub added: Vec<String>,
    /// What that version repairs.
    pub fixed: Vec<String>,
    /// Checks and installs without being asked.
    pub automatic: bool,
    /// Shows a Windows notification when a version is ready.
    pub notice: bool,
    /// When the last check got an answer or gave up, in seconds since 1970.
    #[ts(type = "number | null")]
    pub checked_at: Option<i64>,
    /// Why the last check, download or installer start failed.
    pub error: Option<String>,
    /// The version whose installer ran without replacing this one.
    pub not_installed: Option<String>,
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
    notice: bool,
    checked_at: Option<i64>,
    not_installed: Option<String>,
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
            notice: true,
            checked_at: None,
            not_installed: None,
        }))
    }
}

impl Updates {
    pub fn view(&self) -> UpdateView {
        let state = self.0.lock().unwrap();
        UpdateView {
            automatic: state.automatic,
            notice: state.notice,
            checked_at: state.checked_at,
            not_installed: state.not_installed.clone(),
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
            state.view.error = None;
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

/// The new features and the repairs in the release notes, which
/// `.github/scripts/latest.mjs` writes.
fn notes(text: Option<&str>) -> (Vec<String>, Vec<String>) {
    let (mut added, mut fixed) = (Vec::new(), Vec::new());
    let mut part = &mut added;
    for line in text.unwrap_or_default().lines().map(str::trim) {
        match line {
            "" | "새 기능" => {}
            "버그 수정" => part = &mut fixed,
            _ => part.push(line.trim_start_matches("- ").to_owned()),
        }
    }
    (added, fixed)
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
    let new = match &found {
        Ok(Some(ready)) => Some(ready.update.version.clone()),
        _ => None,
    };
    set(app, |state| {
        state.checking = false;
        state.checked_at = Some(persistence::now());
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
                crate::report::note(&format!("update: {e}"));
                state.view.status = UpdateStatus::Failed;
                state.view.error = Some(e.to_string());
            }
        }
    });
    if let Some(version) = new {
        tell(app, version).await;
    }
}

/// Says that a version is ready. A window in front of the player shows it
/// already.
async fn tell(app: &AppHandle, version: String) {
    if !app.state::<Updates>().view().notice {
        return;
    }
    let store = &app.state::<Session>().store;
    let told: Option<Option<String>> = store.setting(TOLD_KEY).await.ok().flatten();
    let version = Some(version);
    if told == Some(version.clone()) {
        return;
    }
    let _ = store.set_setting(TOLD_KEY, &version).await;
    let window = app.get_webview_window("main");
    let in_front = window.is_some_and(|w| w.is_focused().unwrap_or(false));
    if let (false, Some(version)) = (in_front, version) {
        notice::update_ready(app, &version);
    }
}

fn view_of(update: &Update, status: UpdateStatus) -> UpdateView {
    let (added, fixed) = notes(update.body.as_deref());
    UpdateView {
        status,
        version: Some(update.version.clone()),
        added,
        fixed,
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
    let shown = (after == After::Window).then(|| ready.update.version.clone());
    let _ = store.set_setting(WINDOW_START_KEY, &shown).await;
    let version = Some(ready.update.version.clone());
    let _ = store.set_setting(INSTALLING_KEY, &version).await;
    let _ = overlay::hide(app).await;
    // The installer ends the app without the usual goodbye.
    app.state::<crate::light::Light>().pause();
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
    crate::report::note(&format!("update: {error}"));
    app.state::<crate::light::Light>().resume();
    // Tried again after a later check, from a fresh download.
    set(app, |state| {
        state.ready = None;
        state.last_check = Some(Instant::now());
        state.wait = AFTER_FAILED_INSTALL;
        state.view.status = UpdateStatus::Failed;
        state.view.error = Some(error);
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

pub async fn set_notice(app: &AppHandle, notice: bool) -> Result<(), String> {
    let store = &app.state::<Session>().store;
    let saved = store.set_setting(NOTICE_KEY, &notice).await;
    saved.map_err(|e| e.to_string())?;
    set(app, |state| state.notice = notice);
    Ok(())
}

/// The player's choices from an earlier run.
pub async fn load_choices(session: &Session, updates: &Updates) {
    if let Ok(Some(automatic)) = session.store.setting(AUTOMATIC_KEY).await {
        updates.0.lock().unwrap().automatic = automatic;
    }
    if let Ok(Some(notice)) = session.store.setting(NOTICE_KEY).await {
        updates.0.lock().unwrap().notice = notice;
    }
}

/// Notices when the installer that ran before this start changed nothing.
pub async fn load_outcome(session: &Session, updates: &Updates) {
    let version = take(session, INSTALLING_KEY).await;
    updates.0.lock().unwrap().not_installed = version.filter(|v| v != env!("CARGO_PKG_VERSION"));
}

/// Reads a version that was left for this start, and forgets it.
async fn take(session: &Session, key: &str) -> Option<String> {
    let version: Option<Option<String>> = session.store.setting(key).await.ok().flatten();
    let version = version.flatten()?;
    let _ = session.store.set_setting(key, &None::<String>).await;
    Some(version)
}

/// Whether this start leaves the window closed: after an update nobody asked
/// for, or when Windows started the app.
pub async fn starts_in_tray(session: &Session, by_windows: bool) -> bool {
    let quiet = take(session, QUIET_START_KEY).await;
    let asked = take(session, WINDOW_START_KEY).await.is_some();
    // Another version here means that the installer failed.
    quiet.is_some_and(|version| version == env!("CARGO_PKG_VERSION")) || (by_windows && !asked)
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
    fn what_the_player_turned_off_stays_off() {
        use tauri::async_runtime::block_on;
        let store = block_on(persistence::Store::in_memory()).unwrap();
        let judge = crate::build::Judge::new("nowhere".into(), "nowhere".as_ref(), || ());
        let session = Session::new(store, judge, crate::prices::Prices::offline());
        let updates = Updates::default();
        block_on(load_choices(&session, &updates));
        assert!(updates.view().automatic && updates.view().notice);
        block_on(session.store.set_setting(AUTOMATIC_KEY, &false)).unwrap();
        block_on(load_choices(&session, &updates));
        assert!(!updates.view().automatic && updates.view().notice);
        block_on(session.store.set_setting(NOTICE_KEY, &false)).unwrap();
        block_on(load_choices(&session, &updates));
        assert!(!updates.view().automatic && !updates.view().notice);
    }

    #[test]
    fn an_installer_that_changed_nothing_is_noticed_once() {
        use tauri::async_runtime::block_on;
        let store = block_on(persistence::Store::in_memory()).unwrap();
        let judge = crate::build::Judge::new("nowhere".into(), "nowhere".as_ref(), || ());
        let session = Session::new(store, judge, crate::prices::Prices::offline());
        let start = |installed: Option<&str>| {
            if let Some(version) = installed {
                let version = Some(version);
                block_on(session.store.set_setting(INSTALLING_KEY, &version)).unwrap();
            }
            let updates = Updates::default();
            block_on(load_outcome(&session, &updates));
            updates.view().not_installed
        };
        assert_eq!(start(None), None);
        assert_eq!(start(Some(env!("CARGO_PKG_VERSION"))), None);
        assert_eq!(start(Some("99.0.0")).as_deref(), Some("99.0.0"));
        assert_eq!(start(None), None);
    }

    #[test]
    fn only_one_check_runs_at_a_time() {
        let updates = Updates::default();
        assert!(updates.begin());
        assert_eq!(updates.view().status, UpdateStatus::Checking);
        assert!(!updates.begin());
    }

    #[test]
    fn release_notes_are_split_into_features_and_repairs() {
        let list = |lines: &[&str]| lines.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert_eq!(
            notes(Some("새 기능\n- 트레이\n- 탭\r\n\n버그 수정\n- 글꼴")),
            (list(&["트레이", "탭"]), list(&["글꼴"]))
        );
        assert_eq!(notes(Some("버그 수정\n- 글꼴")), (vec![], list(&["글꼴"])));
        assert_eq!(notes(None), (vec![], vec![]));
    }

    #[test]
    fn windows_starts_it_in_the_tray_unless_the_player_just_updated() {
        use tauri::async_runtime::block_on;
        let store = block_on(persistence::Store::in_memory()).unwrap();
        let judge = crate::build::Judge::new("nowhere".into(), "nowhere".as_ref(), || ());
        let session = Session::new(store, judge, crate::prices::Prices::offline());
        assert!(block_on(starts_in_tray(&session, true)));
        let version = Some(env!("CARGO_PKG_VERSION"));
        block_on(session.store.set_setting(WINDOW_START_KEY, &version)).unwrap();
        assert!(!block_on(starts_in_tray(&session, true)));
        assert!(block_on(starts_in_tray(&session, true)));
    }

    #[test]
    fn only_the_installed_version_starts_in_the_tray_and_only_once() {
        use tauri::async_runtime::block_on;
        let start = |version: &str| {
            let store = block_on(persistence::Store::in_memory()).unwrap();
            block_on(store.set_setting(QUIET_START_KEY, &Some(version))).unwrap();
            let judge = crate::build::Judge::new("nowhere".into(), "nowhere".as_ref(), || ());
            let session = Session::new(store, judge, crate::prices::Prices::offline());
            [
                block_on(starts_in_tray(&session, false)),
                block_on(starts_in_tray(&session, false)),
            ]
        };
        assert_eq!(start(env!("CARGO_PKG_VERSION")), [true, false]);
        assert_eq!(start("0.0.1"), [false, false]);
    }
}
