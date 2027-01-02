//! Reads everything the player has in public stash tabs from the trade site
//! and judges it at once. The site's own page asks, in a window that shares
//! the kept sign-in, and only for the seller the player named (ADR-022).

use crate::portal;
use crate::session::Session;
use crate::trade;
use crate::update::Updates;
use analysis::Analysis;
use persistence::{StoreError, now};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Url};
use ts_rs::TS;

const PAUSE: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(10);
/// A page that has not begun by then waits for the player.
const ALONE: Duration = Duration::from_secs(25);
/// Without the player nothing moves on after this.
const GIVE_UP: Duration = Duration::from_secs(600);
/// A full reading with the longest pauses the site can ask for.
const LONGEST: Duration = Duration::from_secs(1800);
/// All prices together. The lists behind them are few and kept.
const PRICES: Duration = Duration::from_secs(60);

const SELLER: &str = "stashSeller";

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StashItem {
    pub id: u32,
    /// The name of the stash tab, if the site says it.
    pub tab: Option<String>,
    pub count: u32,
    pub analysis: Analysis,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StashView {
    pub reading: bool,
    /// What it is doing now.
    pub progress: Option<String>,
    /// What the player should know or do.
    pub notice: Option<String>,
    /// The page waits for the player, so its window can be shown.
    pub waits: bool,
    /// The seller's name with its number: `이름#1234`.
    pub account: String,
    #[ts(type = "number | null")]
    pub read_at: Option<i64>,
    pub league: String,
    /// How many listings were read.
    pub total: u32,
    /// The site has more than it gave.
    pub incomplete: bool,
    pub items: Vec<StashItem>,
}

#[derive(Default)]
pub struct Stash {
    /// `account` in it stays empty: the store has it.
    inner: Mutex<StashView>,
    /// Counts readings, so that one that was called off can tell.
    turn: AtomicU32,
}

#[derive(Debug, Deserialize)]
struct Listing {
    item: Value,
    tab: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase", tag = "state")]
enum Answer {
    Elsewhere,
    Working {
        found: u32,
        total: u32,
        #[serde(default)]
        pause: u32,
    },
    /// The site wants a sign-in or a check by the player.
    Locked,
    Limited {
        error: Option<String>,
    },
    Failed {
        error: Option<String>,
    },
    Done {
        total: u32,
        league: Option<String>,
        items: Vec<Listing>,
    },
}

/// `이름#1234`, which the site needs whole.
fn seller(text: &str) -> Option<String> {
    let text = text.trim();
    let (name, number) = text.rsplit_once('#')?;
    let (name, number) = (name.trim(), number.trim());
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    (!name.is_empty() && digits && text.chars().count() <= 60).then(|| format!("{name}#{number}"))
}

fn script(account: &str, league: &str) -> String {
    let quoted = |t: &str| serde_json::json!(t).to_string();
    include_str!("stash.js")
        .replace("$HOST", &quoted(trade::HOST))
        .replace("$LEAGUE", &quoted(league))
        // Last, so that nothing in a name is replaced again.
        .replace("$ACCOUNT", &quoted(account))
}

/// Stacks of the same thing in the same tab become one line.
fn add(items: &mut Vec<StashItem>, tab: Option<String>, analysis: Analysis) {
    let count = analysis.item.stack();
    let stacks =
        |a: &Analysis| a.global.is_some() && a.item.goods.is_some() && a.item.mods.is_empty();
    let same = items.iter_mut().find(|i| {
        let (a, b) = (&i.analysis, &analysis);
        i.tab == tab && stacks(a) && stacks(b) && a.item.base == b.item.base && a.global == b.global
    });
    match same {
        Some(known) => known.count += count,
        None => items.push(StashItem {
            id: items.len() as u32,
            tab,
            count,
            analysis,
        }),
    }
}

/// Signing in can end on another page of the site than the trade.
fn strayed(at: &Url) -> bool {
    let path = at.path().to_lowercase();
    let signing_in = ["login", "auth", "check"].iter().any(|w| path.contains(w));
    at.host_str() == Some(trade::HOST) && !trade::on_trade_site(at) && !signing_in
}

fn nothing_found(account: &str) -> String {
    format!(
        "거래소에서 {account} 계정의 아이템을 찾지 못했습니다. 계정 이름이 맞는지, 창고 탭이 공개인지 확인하세요. 방금 공개했다면 몇 분 뒤에 다시 분석하세요."
    )
}

impl Stash {
    pub async fn view(&self, session: &Session) -> StashView {
        let account = session.store.setting(SELLER).await.ok().flatten();
        let mut view = self.inner.lock().unwrap().clone();
        view.account = account.unwrap_or_default();
        view
    }

    /// Without `account` it is the one named before.
    pub async fn read(&self, app: &AppHandle, account: Option<&str>) -> Result<(), String> {
        let session = app.state::<Session>();
        let account = match account {
            Some(typed) => {
                let account = seller(typed)
                    .ok_or("계정 이름을 이름#1234처럼 # 뒤의 숫자까지 입력해 주세요.")?;
                let kept = session.store.set_setting(SELLER, &account).await;
                kept.map_err(|e| e.to_string())?;
                account
            }
            None => session
                .store
                .setting::<String>(SELLER)
                .await
                .ok()
                .flatten()
                .filter(|a| !a.is_empty())
                .ok_or("no account name yet")?,
        };
        let turn = {
            let mut inner = self.inner.lock().unwrap();
            if inner.reading {
                return Ok(());
            }
            inner.reading = true;
            inner.waits = false;
            inner.notice = None;
            inner.progress = Some("거래소를 여는 중입니다.".into());
            self.turn.fetch_add(1, Ordering::SeqCst) + 1
        };
        self.changed(app);
        let league = session.trade_league().await;
        if let Err(e) = portal::open_stash(app, trade::front(&league)) {
            crate::report::note(&format!("stash window: {e}"));
            self.end(app, turn, Some("거래소를 열지 못했습니다.".into()));
            return Err("거래소를 열지 못했습니다.".into());
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let stash = app.state::<Stash>();
            let notice = stash.wait(&app, turn, &account, &league).err();
            stash.end(&app, turn, notice);
        });
        Ok(())
    }

    pub fn cancel(&self, app: &AppHandle) {
        self.end(app, self.turn.load(Ordering::SeqCst), None);
    }

    pub async fn forget(&self, app: &AppHandle, session: &Session) -> Result<(), StoreError> {
        self.cancel(app);
        *self.inner.lock().unwrap() = StashView::default();
        session.store.set_setting(SELLER, &String::new()).await
    }

    pub fn blocked(&self, app: &AppHandle, place: &str) {
        self.inner.lock().unwrap().notice =
            Some(format!("공식 주소가 아니어서 차단했습니다: {place}"));
        self.changed(app);
    }

    fn changed(&self, app: &AppHandle) {
        let _ = app.emit("stash-changed", ());
    }

    fn is_on(&self, turn: u32) -> bool {
        self.turn.load(Ordering::SeqCst) == turn
    }

    fn end(&self, app: &AppHandle, turn: u32, notice: Option<String>) {
        {
            let mut inner = self.inner.lock().unwrap();
            if !inner.reading || !self.is_on(turn) {
                return;
            }
            inner.reading = false;
            inner.waits = false;
            inner.progress = None;
            inner.notice = notice;
            self.turn.fetch_add(1, Ordering::SeqCst);
        }
        portal::close_stash(app);
        self.changed(app);
    }

    fn progress(&self, app: &AppHandle, text: String) {
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.progress.as_ref() == Some(&text) && !inner.waits {
                return;
            }
            inner.progress = Some(text);
            inner.waits = false;
            inner.notice = None;
        }
        self.changed(app);
    }

    /// `Err` holds what to tell the player.
    fn wait(&self, app: &AppHandle, turn: u32, account: &str, league: &str) -> Result<(), String> {
        let script = script(account, league);
        let began = Instant::now();
        let mut moved = Instant::now();
        let mut shown = false;
        let mut returned = false;
        while self.is_on(turn) {
            std::thread::sleep(PAUSE);
            // An update must not end the app halfway.
            app.state::<Updates>().used();
            let Some(window) = portal::stash_window(app) else {
                return match self.is_on(turn) {
                    true => Err("거래소 창이 닫혀 창고를 분석하지 못했습니다.".into()),
                    false => Ok(()),
                };
            };
            let (send, receive) = mpsc::channel();
            let _ = window.eval_with_callback(script.clone(), move |answer| {
                let _ = send.send(answer);
            });
            let answer = receive.recv_timeout(PATIENCE).ok();
            let mut locked = false;
            match answer.and_then(|a| serde_json::from_str(&a).ok()) {
                Some(Answer::Done {
                    total,
                    league: on,
                    items,
                }) => {
                    portal::close_stash(app);
                    return self.keep(
                        app,
                        turn,
                        account,
                        total,
                        on.as_deref().unwrap_or(league),
                        items,
                    );
                }
                Some(Answer::Working {
                    found,
                    total,
                    pause,
                }) => {
                    moved = Instant::now();
                    if std::mem::take(&mut shown) {
                        let _ = window.hide();
                    }
                    self.progress(app, working(found, total, pause));
                }
                Some(Answer::Limited { error }) => {
                    let minutes = error.unwrap_or_else(|| "5".into());
                    return Err(format!(
                        "거래소가 검색을 잠시 막았습니다. {minutes}분쯤 뒤에 다시 분석하세요."
                    ));
                }
                Some(Answer::Failed { error }) => {
                    let why = error.unwrap_or_default();
                    crate::report::note(&format!("stash: {why}"));
                    return Err(format!("거래소에서 아이템을 불러오지 못했습니다. {why}"));
                }
                Some(Answer::Locked) => locked = true,
                Some(Answer::Elsewhere)
                    if !returned && window.url().is_ok_and(|at| strayed(&at)) =>
                {
                    returned = true;
                    let _ = window.navigate(trade::front(league));
                }
                Some(Answer::Elsewhere) | None => {}
            }
            if !shown && (locked || moved.elapsed() >= ALONE) {
                shown = true;
                {
                    let mut inner = self.inner.lock().unwrap();
                    inner.waits = true;
                    inner.progress = None;
                    inner.notice = Some(
                        "열린 창에서 로그인이나 확인을 완료하고 거래소 화면으로 돌아오세요. 그러면 창이 닫히고 분석이 이어집니다."
                            .into(),
                    );
                }
                self.changed(app);
                portal::show(app, portal::STASH);
            }
            if moved.elapsed() >= GIVE_UP || began.elapsed() >= LONGEST {
                return Err("시간이 너무 오래 걸려 분석을 취소했습니다.".into());
            }
        }
        Ok(())
    }

    fn keep(
        &self,
        app: &AppHandle,
        turn: u32,
        account: &str,
        total: u32,
        league: &str,
        listings: Vec<Listing>,
    ) -> Result<(), String> {
        if listings.is_empty() {
            return Err(nothing_found(account));
        }
        let session = app.state::<Session>();
        let deadline = Instant::now() + PRICES;
        let (all, mut items, mut unread) = (listings.len(), Vec::new(), 0);
        for (i, Listing { item, tab }) in listings.into_iter().enumerate() {
            if !self.is_on(turn) {
                return Ok(());
            }
            if i % 20 == 0 {
                self.progress(
                    app,
                    format!("아이템 {all}개의 가치를 확인하는 중입니다. ({i}/{all})"),
                );
            }
            let judged = item_parser::site::listed(&item).map(|raw| {
                tauri::async_runtime::block_on(session.appraise(&raw, league, deadline))
            });
            match judged {
                Some(Ok(analysis)) => add(&mut items, tab, analysis),
                _ => unread += 1,
            }
        }
        if unread > 0 {
            crate::report::note(&format!(
                "stash: {unread} of {all} items were not understood"
            ));
        }
        let mut inner = self.inner.lock().unwrap();
        if self.is_on(turn) {
            inner.read_at = Some(now());
            league.clone_into(&mut inner.league);
            inner.total = all as u32;
            inner.incomplete = total > all as u32;
            inner.items = items;
        }
        Ok(())
    }
}

fn working(found: u32, total: u32, pause: u32) -> String {
    let doing = match (found, total) {
        (_, 0) => "거래소에서 아이템을 찾는 중입니다.".to_owned(),
        (0, _) => format!("아이템 {total}개를 찾았습니다. 불러오는 중입니다."),
        _ => format!("아이템을 불러오는 중입니다. ({found}/{total})"),
    };
    // The short pauses between requests need no words.
    match pause {
        0..=5 => doing,
        _ => format!("{doing} 거래소의 검색 제한에 맞춰 {pause}초 기다립니다."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::GoodsKind;

    #[test]
    fn a_seller_needs_the_number() {
        assert_eq!(seller(" 이름 #1234 ").as_deref(), Some("이름#1234"));
        for bad in ["", "이름", "이름#", "#1234", "이름#12a"] {
            assert_eq!(seller(bad), None, "{bad}");
        }
    }

    #[test]
    fn names_cannot_leave_their_quotes() {
        let script = script("a\"; alert(1); \"$LEAGUE#1", "리그");
        assert!(script.contains(r#"const account = "a\"; alert(1); \"$LEAGUE#1";"#));
        assert!(script.contains(r#"const wantedLeague = "리그";"#));
    }

    #[test]
    fn answers_of_the_page_are_understood() {
        let read = |t: &str| serde_json::from_str::<Answer>(t).unwrap();
        assert!(matches!(
            read(r#"{"state":"elsewhere"}"#),
            Answer::Elsewhere
        ));
        assert!(matches!(
            read(r#"{"state":"working","found":10,"total":40,"pause":0}"#),
            Answer::Working {
                found: 10,
                total: 40,
                ..
            }
        ));
        // Fields the page has not filled are missing or null.
        assert!(matches!(
            read(r#"{"state":"locked","error":"403","found":0,"total":0,"pause":0}"#),
            Answer::Locked
        ));
        let done = r#"{"state":"done","found":1,"total":1,"pause":0,"league":"Standard",
            "items":[{"item":{"typeLine":"x"},"tab":null}]}"#;
        assert!(matches!(read(done), Answer::Done { items, .. } if items.len() == 1));
    }

    #[test]
    fn only_a_page_after_signing_in_leads_back_to_the_trade() {
        let at = |path: &str| strayed(&format!("https://{}{path}", trade::HOST).parse().unwrap());
        assert!(at("/") && at("/my-account"));
        assert!(!at("/login") && !at("/trade/search/poe2/A") && !at("/login/check"));
        assert!(!strayed(&"https://accounts.kakao.com/".parse().unwrap()));
    }

    #[test]
    fn waiting_is_only_told_when_it_is_long() {
        assert!(!working(10, 40, 4).contains("기다립니다"));
        assert!(working(10, 40, 60).contains("60초"));
    }

    fn analysis(text: &str, price: bool) -> Analysis {
        let equipment = domain::Equipment::new();
        let context = analysis::Context {
            profile: None,
            equipment: &equipment,
            guide: None,
            gems: None,
            global: price.then(|| market::GlobalPrice {
                amount: 3.0,
                currency: "엑잘티드 오브".into(),
                league: "Standard".into(),
                listings: None,
                at: 1,
            }),
            filter: None,
            orbs: None,
            listed: None,
        };
        analysis::analyze(text, &context, |_| Vec::new()).unwrap()
    }

    #[test]
    fn stacks_are_added_up_but_equipment_is_not() {
        let orb = |n: u32| {
            let item = serde_json::json!({"frameType": 5, "typeLine": "신성한 오브", "baseType": "신성한 오브",
                "properties": [{"name": "[StackSize|중첩 개수]", "values": [[format!("{n}/20"), 0]]}]});
            analysis(&item_parser::site::listed(&item).unwrap(), true)
        };
        let ring =
            include_str!("../../../../crates/item-parser/tests/fixtures/ko/ring_rare_ruby.txt");
        let mut items = Vec::new();
        add(&mut items, Some("1".into()), orb(12));
        add(&mut items, Some("1".into()), orb(20));
        add(&mut items, Some("2".into()), orb(5));
        for _ in 0..2 {
            add(&mut items, Some("1".into()), analysis(ring, false));
        }
        let counts: Vec<_> = items.iter().map(|i| i.count).collect();
        assert_eq!(counts, [32, 5, 1, 1]);
        assert_eq!(items[0].analysis.item.goods, Some(GoodsKind::Currency));
    }

    #[test]
    fn a_verdict_on_the_stash_never_says_to_throw_away() {
        // Whether the player's own gear is worse was not looked at.
        let ring =
            include_str!("../../../../crates/item-parser/tests/fixtures/ko/ring_rare_ruby.txt");
        let label = analysis(ring, false).resale.unwrap().label;
        assert_ne!(label, "버려도 됨");
    }
}
