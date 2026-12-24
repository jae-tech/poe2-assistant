//! Reads the player's own characters from the official site, in a window that
//! has the same kept sign-in as the game start. What the site answers goes
//! into the app's database and nowhere else.

use crate::commands::{character_changed, load_settings};
use crate::pictures::Pictures;
use crate::session::{Read, Session};
use crate::update::Updates;
use crate::{portal, start};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Url};
use ts_rs::TS;

pub const PAGE: &str = "https://poe2.kakaogames.com/my-account/characters";
const HOST: &str = "poe2.kakaogames.com";

const PAUSE: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(5);
/// Signing in takes several pages. Longer than this needs the player.
const ALONE: Duration = Duration::from_secs(25);
const GIVE_UP: Duration = Duration::from_secs(600);
/// How often one reading presses the same sign-in button.
const PRESSES: u32 = 2;

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountView {
    pub reading: bool,
    /// What the player should know or do.
    pub notice: Option<String>,
    /// When the characters were last read, in seconds since 1970.
    #[ts(type = "number | null")]
    pub read_at: Option<i64>,
    pub characters: u32,
}

#[derive(Default)]
struct Inner {
    reading: bool,
    notice: Option<String>,
    pressed: u32,
}

#[derive(Default)]
pub struct Account {
    inner: Mutex<Inner>,
    /// Counts readings, so that one that was called off can tell.
    turn: AtomicU32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase", tag = "state")]
enum Answer {
    Elsewhere,
    Waiting,
    Failed { error: Option<String> },
    Done { read: Read },
}

fn changed(app: &AppHandle) {
    let _ = app.emit("game-changed", ());
}

impl Account {
    pub async fn view(&self, session: &Session) -> AccountView {
        let kept = session.account().await.unwrap_or_default();
        let inner = self.inner.lock().unwrap();
        AccountView {
            reading: inner.reading,
            notice: inner.notice.clone(),
            read_at: kept.read_at,
            characters: kept.characters,
        }
    }

    /// Reads once. `asked` says that the player is there to sign in; without
    /// it no window appears.
    pub fn read(&self, app: &AppHandle, asked: bool) -> Result<(), String> {
        let turn = {
            let mut inner = self.inner.lock().unwrap();
            if inner.reading {
                return Ok(());
            }
            *inner = Inner {
                reading: true,
                ..Inner::default()
            };
            self.turn.fetch_add(1, Ordering::SeqCst) + 1
        };
        changed(app);
        if let Err(e) = portal::open_account(app) {
            self.end(app, turn, Some(format!("계정 창을 열지 못했습니다: {e}")));
            return Err("계정 창을 열지 못했습니다.".into());
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let account = app.state::<Account>();
            let notice = account.wait(&app, turn, asked).err();
            account.end(&app, turn, notice);
        });
        Ok(())
    }

    pub fn cancel(&self, app: &AppHandle) {
        self.end(app, self.turn.load(Ordering::SeqCst), None);
    }

    fn end(&self, app: &AppHandle, turn: u32, notice: Option<String>) {
        {
            let mut inner = self.inner.lock().unwrap();
            if !inner.reading || !self.is_on(turn) {
                return;
            }
            inner.reading = false;
            inner.notice = notice;
            self.turn.fetch_add(1, Ordering::SeqCst);
        }
        portal::close_account(app);
        changed(app);
    }

    fn is_on(&self, turn: u32) -> bool {
        self.turn.load(Ordering::SeqCst) == turn
    }

    /// `Err` holds what to tell the player.
    fn wait(&self, app: &AppHandle, turn: u32, asked: bool) -> Result<(), String> {
        let session = app.state::<Session>();
        let names = tauri::async_runtime::block_on(session.names_to_read());
        let script = script(&names);
        let began = Instant::now();
        let mut shown = false;
        while self.is_on(turn) {
            std::thread::sleep(PAUSE);
            // An update must not end the app halfway.
            app.state::<Updates>().used();
            let Some(window) = portal::account_window(app) else {
                // The player closed it.
                return if self.is_on(turn) {
                    Err("계정 창이 닫혀 캐릭터를 불러오지 못했습니다.".into())
                } else {
                    Ok(())
                };
            };
            let (send, receive) = mpsc::channel();
            let _ = window.eval_with_callback(script.clone(), move |answer| {
                let _ = send.send(answer);
            });
            let answer = receive.recv_timeout(PATIENCE).ok();
            match answer.and_then(|a| serde_json::from_str(&a).ok()) {
                Some(Answer::Done { read }) => return self.keep(app, turn, &read),
                Some(Answer::Failed { error }) => {
                    let why = error.unwrap_or_default();
                    return Err(format!(
                        "공식 사이트에서 캐릭터를 불러오지 못했습니다. {why}"
                    ));
                }
                Some(Answer::Elsewhere | Answer::Waiting) | None => {}
            }
            if !shown && began.elapsed() >= ALONE {
                if !asked {
                    return Err("캐릭터를 다시 불러오려면 로그인해 주세요.".into());
                }
                shown = true;
                self.inner.lock().unwrap().notice = Some(
                    "열린 창에서 로그인이나 확인을 완료해 주세요. 완료되면 창이 자동으로 닫힙니다."
                        .into(),
                );
                changed(app);
                portal::show(app, portal::ACCOUNT);
            }
            if began.elapsed() >= GIVE_UP {
                return Err("10분 안에 로그인이 완료되지 않아 취소했습니다.".into());
            }
        }
        Ok(())
    }

    fn keep(&self, app: &AppHandle, turn: u32, read: &Read) -> Result<(), String> {
        if !self.is_on(turn) {
            return Ok(());
        }
        if read.characters.is_empty() {
            return Err("이 계정에서 POE2 캐릭터를 찾지 못했습니다.".into());
        }
        let session = app.state::<Session>();
        let kept = tauri::async_runtime::block_on(async {
            let follows = load_settings(&session).await.follow_log;
            session.adopt(read, follows).await
        });
        kept.map_err(|e| format!("불러온 캐릭터를 저장하지 못했습니다: {e}"))?;
        character_changed(app);
        // The pictures are there before the player looks at the equipment.
        let addresses = tauri::async_runtime::block_on(session.learn_pictures(read));
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            for address in addresses.unwrap_or_default() {
                app.state::<Pictures>().get(&address).await;
            }
        });
        Ok(())
    }

    /// A page of the account window finished loading. Returns the script that
    /// presses its sign-in button.
    pub fn loaded(&self, url: &Url) -> Option<String> {
        let script = start::sign_in_script(url)?;
        let mut inner = self.inner.lock().unwrap();
        // Two pages have such a button.
        if !inner.reading || inner.pressed == 2 * PRESSES {
            return None;
        }
        inner.pressed += 1;
        Some(script)
    }

    pub fn blocked(&self, app: &AppHandle, place: &str) {
        self.inner.lock().unwrap().notice =
            Some(format!("공식 주소가 아니어서 차단했습니다: {place}"));
        changed(app);
    }
}

fn script(names: &[String]) -> String {
    include_str!("account.js")
        .replace("$HOST", &serde_json::json!(HOST).to_string())
        .replace("$NAMES", &serde_json::json!(names).to_string())
}

/// Reads again when the app starts, once the player has done it by hand.
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let session = app.state::<Session>();
        if session.account().await.is_ok_and(|a| a.read_at.is_some()) {
            let _ = app.state::<Account>().read(&app, false);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_the_page_are_understood() {
        let read = |t: &str| serde_json::from_str::<Answer>(t);
        assert!(matches!(
            read(r#"{"state":"waiting"}"#),
            Ok(Answer::Waiting)
        ));
        assert!(matches!(
            read(r#"{"state":"failed","error":"401"}"#),
            Ok(Answer::Failed { error: Some(_) })
        ));
        let done = r#"{"state":"done","read":{"latest":"나","worn":{"나":[{}]},
            "characters":[{"name":"나","className":"위치","level":3,"league":"Standard"}]}}"#;
        let Ok(Answer::Done { read }) = read(done) else {
            panic!("not understood");
        };
        assert_eq!(read.characters[0].class_name, "위치");
        assert_eq!(read.worn["나"].len(), 1);
    }

    #[test]
    fn names_cannot_leave_their_quotes() {
        let script = script(&["a\"]; alert(1); [\"".into()]);
        assert!(script.contains(r#"["a\"]; alert(1); [\""]"#));
        assert!(!script.contains("$NAMES") && !script.contains("$HOST"));
    }
}
