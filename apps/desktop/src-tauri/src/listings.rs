//! Searches the official trade site for items like a rare one, to tell what
//! their sellers ask. It asks without an account. The site allows few requests and its maker does not support this,
//! so every item is asked for once and the site's limits are kept (ADR-007).

use crate::session::Session;
use domain::{Item, ItemClass, Rarity};
use market::Listing;
use market::trade::{Likeness, similar};
use persistence::now;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, RETRY_AFTER};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Url};
use tokio::sync::Mutex;

const SITE: &str = "https://www.pathofexile.com/api/trade2/";
/// The site gives no more than this at once.
const BATCH: usize = 10;
const MOST: usize = 20;
/// With fewer results the search is made wider, once.
const FEW: usize = 8;
/// A longer pause is told instead of waited for.
const LONGEST_PAUSE: Duration = Duration::from_secs(12);
const BLOCKED: Duration = Duration::from_secs(60);
const LEAGUE_PATIENCE: Duration = Duration::from_secs(20);

/// Equipment that no published price fits.
pub fn can_search(item: &Item) -> bool {
    matches!(item.rarity, Rarity::Rare)
        && item.identified
        && item.goods.is_none()
        && item.class != ItemClass::Other
        && !item.class.is_flask()
}

#[derive(Deserialize)]
struct Found {
    id: String,
    #[serde(default)]
    result: Vec<String>,
}

#[derive(Deserialize)]
struct Fetched {
    #[serde(default)]
    result: Vec<Option<Value>>,
}

/// Until when to leave each kind of request alone.
#[derive(Default)]
struct Pauses {
    search: Option<Instant>,
    fetch: Option<Instant>,
}

pub struct Site {
    client: Option<reqwest::Client>,
    address: String,
    /// Held while asking, so that requests follow each other.
    pauses: Mutex<Pauses>,
}

#[derive(Clone, Copy)]
enum Kind {
    Search,
    Fetch,
}

/// "5:10:60,15:60:300" is 5 requests in 10 seconds or a block of 60. The state
/// has the same form with the requests so far. One request is always left for
/// the player's own searches.
fn pause_after(headers: &HeaderMap) -> Duration {
    let text = |name: &str| {
        let value = headers.get(name).and_then(|v| v.to_str().ok());
        value.unwrap_or_default().to_owned()
    };
    let read = |name: &str| -> Vec<Vec<u64>> {
        let parts = text(name);
        let numbers = |p: &str| p.split(':').filter_map(|n| n.trim().parse().ok()).collect();
        parts.split(',').map(numbers).collect()
    };
    let mut pause = 0;
    for rule in text("x-rate-limit-rules").split(',').map(str::trim) {
        if rule.is_empty() {
            continue;
        }
        let limits = read(&format!("x-rate-limit-{rule}"));
        let states = read(&format!("x-rate-limit-{rule}-state"));
        for (limit, state) in limits.iter().zip(&states) {
            let ([most, period, ..], [used, _, blocked]) = (&limit[..], &state[..]) else {
                continue;
            };
            pause = pause.max(*blocked);
            if *used + 1 >= *most {
                pause = pause.max(*period);
            }
        }
    }
    Duration::from_secs(pause)
}

fn wait_first(pause: Duration) -> String {
    let seconds = pause.as_secs() + 1;
    format!("거래소의 검색 제한 때문에 쉬는 중입니다. {seconds}초 뒤에 시세 검색을 눌러 주세요.")
}

const NO_ANSWER: &str = "거래소에 연결하지 못했습니다. 잠시 뒤에 시세 검색을 눌러 주세요.";

impl Site {
    pub fn new(client: Option<reqwest::Client>) -> Self {
        Self::at(client, SITE.to_owned())
    }

    fn at(client: Option<reqwest::Client>, address: String) -> Self {
        Self {
            client,
            address,
            pauses: Mutex::default(),
        }
    }

    /// `Err` holds what to tell the player.
    async fn ask(&self, kind: Kind, path: &str, body: Option<&Value>) -> Result<String, String> {
        let client = self.client.as_ref().ok_or(NO_ANSWER)?;
        let url = format!("{}{path}", self.address);
        let url: Url = url.parse().map_err(|_| NO_ANSWER)?;
        let mut pauses = self.pauses.lock().await;
        let until = match kind {
            Kind::Search => &mut pauses.search,
            Kind::Fetch => &mut pauses.fetch,
        };
        if let Some(pause) = until.and_then(|u| u.checked_duration_since(Instant::now())) {
            if pause > LONGEST_PAUSE {
                return Err(wait_first(pause));
            }
            tokio::time::sleep(pause).await;
        }
        let request = match body {
            Some(body) => client
                .post(url)
                .header(CONTENT_TYPE, "application/json")
                .body(body.to_string()),
            None => client.get(url),
        };
        let answer = request.header(ACCEPT, "application/json").send().await;
        let answer = answer.map_err(|e| {
            crate::report::note(&format!("trade search: {}", e.without_url()));
            NO_ANSWER
        })?;
        let status = answer.status();
        let mut pause = pause_after(answer.headers());
        if status == StatusCode::TOO_MANY_REQUESTS {
            let told = answer.headers().get(RETRY_AFTER);
            let told = told.and_then(|v| v.to_str().ok()?.parse().ok());
            pause = pause.max(told.map_or(BLOCKED, Duration::from_secs));
        }
        *until = Some(Instant::now() + pause);
        match status {
            StatusCode::TOO_MANY_REQUESTS => Err(wait_first(pause)),
            StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => {
                crate::report::note(&format!("trade search: {status}"));
                Err("거래소가 앱의 검색을 거절했습니다. 비슷한 매물 보기로 직접 확인하세요.".into())
            }
            _ if !status.is_success() => {
                let text = answer.text().await.unwrap_or_default();
                let text: String = text.chars().take(200).collect();
                crate::report::note(&format!("trade search: {status} {text}"));
                Err("거래소가 검색에 답하지 못했습니다. 비슷한 매물 보기로 직접 확인하세요.".into())
            }
            _ => answer.text().await.map_err(|_| NO_ANSWER.to_owned()),
        }
    }

    async fn search(&self, item: &Item, league: &str, likeness: Likeness) -> Result<Found, String> {
        let body = json!({"query": similar(item, likeness), "sort": {"price": "asc"}});
        let mut path: Url = "https://x/search".parse().expect("a fixed address");
        if let Ok(mut parts) = path.path_segments_mut() {
            parts.push(league);
        }
        let path = path.path().trim_start_matches('/').to_owned();
        let text = self.ask(Kind::Search, &path, Some(&body)).await?;
        serde_json::from_str(&text).map_err(|e| {
            crate::report::note(&format!("trade search: {e}"));
            "거래소의 답을 읽지 못했습니다.".to_owned()
        })
    }

    /// The cheapest listings like the item, in the site's order.
    async fn listings(&self, item: &Item, league: &str) -> Result<Vec<Listing>, String> {
        let mut found = self.search(item, league, Likeness::Close).await?;
        if found.result.len() < FEW {
            // What is close is among what is less close.
            let wider = self.search(item, league, Likeness::Loose).await;
            match wider {
                Ok(wider) if wider.result.len() > found.result.len() => found = wider,
                _ => {}
            }
        }
        let mut out = Vec::new();
        let mut sellers = HashMap::new();
        let mut unread = 0;
        found.result.truncate(MOST);
        // Both come from the site and become part of an address.
        let plain = |t: &String| t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        found.result.retain(plain);
        if !plain(&found.id) {
            found.result.clear();
        }
        for ids in found.result.chunks(BATCH) {
            let path = format!("fetch/{}?query={}", ids.join(","), found.id);
            let text = match self.ask(Kind::Fetch, &path, None).await {
                Ok(text) => text,
                // The first ten say something too.
                Err(_) if !out.is_empty() => break,
                Err(e) => return Err(e),
            };
            let all = serde_json::from_str::<Fetched>(&text).map_or(vec![], |f| f.result);
            for one in all.into_iter().flatten() {
                match listing(&one, &mut sellers) {
                    Some(listing) => out.push(listing),
                    None => unread += 1,
                }
            }
        }
        if unread > 0 {
            crate::report::note(&format!("trade search: {unread} listings were not read"));
        }
        Ok(out)
    }
}

/// Who sells it only matters to tell two sellers apart, so no name is kept.
fn listing(one: &Value, sellers: &mut HashMap<String, u32>) -> Option<Listing> {
    let (id, listing) = (one["id"].as_str()?, &one["listing"]);
    let raw = item_parser::site::listed(&one["item"])?;
    let item = item_parser::parse(&raw).ok()?;
    let name = listing["account"]["name"].as_str().unwrap_or(id);
    let next = sellers.len() as u32;
    Some(Listing {
        item,
        seller: *sellers.entry(name.to_owned()).or_insert(next),
        amount: listing["price"]["amount"].as_f64().filter(|a| *a > 0.0)?,
        currency: listing["price"]["currency"].as_str()?.to_owned(),
    })
}

/// Looks up what similar items cost and refreshes the screens. What was asked
/// not long ago is not asked again, unless the player presses the button.
pub async fn look_up(app: &AppHandle, raw: &str, again: bool) {
    let Ok(item) = item_parser::parse(raw) else {
        return;
    };
    let session = app.state::<Session>();
    if !can_search(&item) || !session.begin_search(&item, again) {
        return;
    }
    let _ = app.emit("data-changed", ());
    let league = session.site_league(LEAGUE_PATIENCE).await;
    let found = match league {
        Some(league) => app.state::<Site>().listings(&item, &league).await,
        None => Err("리그 이름을 확인하지 못했습니다. 잠시 뒤에 시세 검색을 눌러 주세요.".into()),
    };
    session.end_search(&item, found, now());
    let _ = app.emit("data-changed", ());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex as Sync};
    use tauri::async_runtime::block_on;

    fn ring() -> Item {
        let text = "아이템 종류: 반지\n아이템 희귀도: 희귀\n시험\n루비 반지\n--------\n아이템 레벨: 80\n--------\n생명력 최대치 +100\n화염 저항 +40%";
        item_parser::parse(text).unwrap()
    }

    /// A trade site that answers `search` with the given numbers of results,
    /// one after the other. Returns what was asked.
    fn site(found: &[usize], headers: &str) -> (Site, Arc<Sync<Vec<String>>>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/api/trade2/", server.local_addr().unwrap());
        let asked = Arc::new(Sync::new(Vec::new()));
        let (log, headers) = (asked.clone(), headers.to_owned());
        let mut found = found.to_vec();
        found.reverse();
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let (mut first, mut length) = (String::new(), 0);
                stream.read_line(&mut first).unwrap();
                loop {
                    let mut line = String::new();
                    stream.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                let path = first.split(' ').nth(1).unwrap().to_owned();
                let (status, answer) = if path.contains("/search/") {
                    match found.pop() {
                        Some(n) => {
                            let ids: Vec<_> = (0..n).map(|i| format!("i{i}")).collect();
                            ("200 OK", json!({"id": "q1", "total": n, "result": ids}))
                        }
                        None => ("429 Too Many", json!({"error": {"message": "slow down"}})),
                    }
                } else {
                    let ids = path.split("/fetch/").nth(1).unwrap();
                    let ids = ids.split('?').next().unwrap().split(',');
                    let all: Vec<_> = ids
                        .map(|id| {
                            json!({"id": id, "listing": {"account": {"name": format!("{id}#1")},
                                "price": {"amount": 5, "currency": "exalted"}},
                                "item": {"frameType": 2, "name": "A", "typeLine": "Ruby Ring", "ilvl": 80, "identified": true,
                                    "properties": [{"name": "[Ring|Ring]", "values": []}],
                                    "explicitMods": ["+98 to maximum [Life|Life]", "+41% to [Resistances|Fire Resistance]"]}})
                        })
                        .collect();
                    ("200 OK", json!({"result": all}))
                };
                log.lock()
                    .unwrap()
                    .push(format!("{path} {}", String::from_utf8_lossy(&body)));
                let answer = answer.to_string();
                write!(
                    stream.get_mut(),
                    "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n{answer}",
                    answer.len()
                )
                .unwrap();
            }
        });
        let _ = crate::prices::client();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        (Site::at(Some(client), address), asked)
    }

    #[test]
    fn english_listings_price_a_korean_item() {
        let (site, asked) = site(&[14], "");
        let found = block_on(site.listings(&ring(), "Rise of A")).unwrap();
        let price = market::compare(&ring(), &found, &market::Rates::default(), 0);
        assert_eq!((price.similar, price.seen), (14, 14));
        assert_eq!(price.estimate.unwrap().text(), "5 엑잘티드 오브");
        let asked = asked.lock().unwrap();
        // One search, and ten at a time.
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert!(asked[0].starts_with("/api/trade2/search/Rise%20of%20A {"));
        assert!(asked[0].contains(r#""sort":{"price":"asc"}"#));
        assert!(asked[2].starts_with("/api/trade2/fetch/i10,i11,i12,i13?query=q1"));
    }

    #[test]
    fn few_results_are_searched_for_once_more() {
        let (site, asked) = site(&[2, 5], "");
        let found = block_on(site.listings(&ring(), "A")).unwrap();
        assert_eq!((found.len(), asked.lock().unwrap().len()), (5, 3));
    }

    #[test]
    fn a_full_limit_is_told_and_not_tried_again() {
        let (site, asked) = site(&[], "Retry-After: 90\r\n");
        for _ in 0..2 {
            let told = block_on(site.listings(&ring(), "A")).unwrap_err();
            assert!(told.contains("검색 제한"), "{told}");
        }
        assert_eq!(asked.lock().unwrap().len(), 1);
    }

    #[test]
    fn one_request_is_left_for_the_player() {
        let headers = |used: u32, blocked: u32| {
            let mut all = HeaderMap::new();
            all.insert("x-rate-limit-rules", "Ip".parse().unwrap());
            all.insert("x-rate-limit-ip", "5:10:60,15:60:300".parse().unwrap());
            let state = format!("{used}:10:{blocked},{used}:60:0");
            all.insert("x-rate-limit-ip-state", state.parse().unwrap());
            pause_after(&all).as_secs()
        };
        assert_eq!(headers(3, 0), 0);
        assert_eq!(headers(4, 0), 10);
        assert_eq!(headers(14, 0), 60);
        assert_eq!(headers(1, 45), 45);
        assert_eq!(pause_after(&HeaderMap::new()), Duration::ZERO);
    }
}
