//! Which address of the official trade site to show. The page asks for the
//! listings itself, in the player's own signed-in window. For rare items the
//! app then reads the prices of what that page loaded, and never asks the site
//! for anything more (ADR-007).

use crate::portal;
use crate::session::Session;
use crate::update::Updates;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use domain::{Item, ItemClass, Rarity};
use flate2::{Compression, write::GzEncoder};
use market::Listing;
use market::trade::Likeness;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Url};

pub const HOST: &str = "poe2.kakaogames.com";
const SEARCH: [&str; 3] = ["trade", "search", "poe2"];

/// Signing in forgets which search the player came for, so the window goes
/// back to it once afterwards. By the label of the window.
#[derive(Default)]
pub struct Trade {
    windows: Mutex<HashMap<&'static str, Wanted>>,
    /// Counts searches, so that reading for the last one ends.
    turn: AtomicU32,
}

#[derive(Default)]
struct Wanted {
    search: Option<Url>,
    /// Another page, such as the sign-in, came in between.
    away: bool,
}

pub fn on_trade_site(url: &Url) -> bool {
    url.host_str() == Some(HOST) && url.path().starts_with("/trade")
}

/// More than a league: the address holds a search too.
fn has_search(url: &Url) -> bool {
    let parts = url.path_segments().into_iter().flatten();
    parts.filter(|p| !p.is_empty()).count() > SEARCH.len() + 1
}

/// A search the way the site writes it into its own addresses: compressed,
/// after the league. It ignores the older `?q=`.
fn search_id(query: &serde_json::Value) -> std::io::Result<String> {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
    gzip.write_all(query.to_string().as_bytes())?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(gzip.finish()?))
}

impl Trade {
    fn want(&self, window: &'static str, search: Url) {
        let wanted = Wanted {
            search: Some(search),
            away: false,
        };
        self.windows.lock().unwrap().insert(window, wanted);
    }

    /// Where to go from a page that finished loading, if anywhere.
    pub fn loaded(&self, window: &'static str, at: &Url) -> Option<Url> {
        let mut windows = self.windows.lock().unwrap();
        let wanted = windows.entry(window).or_default();
        if !on_trade_site(at) {
            wanted.away = true;
            return None;
        }
        let came_back = std::mem::take(&mut wanted.away);
        // Only once: a site that drops the search would load for ever.
        if came_back && !has_search(at) {
            return wanted.search.take();
        }
        None
    }
}

/// The front page of a league, from which the player's stash is read.
pub fn front(league: &str) -> Url {
    address(league, None)
}

/// Without a league the site picks its own and forgets the search, so it is
/// only left out when there is none to name.
fn address(league: &str, item: Option<(&Item, Likeness)>) -> Url {
    let mut url: Url = format!("https://{HOST}/{}", SEARCH.join("/"))
        .parse()
        .expect("a fixed address");
    let league = league.trim();
    if league.is_empty() {
        return url;
    }
    let search =
        item.and_then(|(i, likeness)| search_id(&market::trade::similar(i, likeness)).ok());
    if let Ok(mut path) = url.path_segments_mut() {
        path.push(league).extend(search);
    }
    url
}

/// Shows the search over the game, in the active character's league or the
/// current one.
pub async fn open(
    app: &AppHandle,
    session: &Session,
    item: Option<&Item>,
    likeness: Likeness,
) -> tauri::Result<()> {
    let league = session.trade_league().await;
    let address = address(&league, item.map(|i| (i, likeness)));
    app.state::<Trade>().want(portal::TRADE, address.clone());
    let turn = forget_page(app, portal::TRADE);
    portal::show_trade(app, address)?;
    watch(app, portal::TRADE, turn, item);
    Ok(())
}

/// The same inside the app's own window. Without an item it is the front page.
pub async fn open_inside(
    app: &AppHandle,
    session: &Session,
    item: Option<&Item>,
    likeness: Likeness,
) -> tauri::Result<()> {
    let league = session.trade_league().await;
    let address = address(&league, item.map(|i| (i, likeness)));
    app.state::<Trade>().want(portal::INSIDE, address.clone());
    let turn = forget_page(app, portal::INSIDE);
    portal::open_inside(app, address).await?;
    watch(app, portal::INSIDE, turn, item);
    Ok(())
}

/// Runs in the page before its own scripts.
pub fn keep_listings() -> String {
    let host = serde_json::json!(HOST).to_string();
    include_str!("listings.js").replace("$HOST", &host)
}

const LOOK_EVERY: Duration = Duration::from_millis(1500);
const PATIENCE: Duration = Duration::from_secs(5);
/// Nobody looks at one search for longer.
const WATCHED: Duration = Duration::from_secs(600);

/// What `listings.js` kept, if it is not what was read before.
#[derive(Deserialize)]
struct Kept {
    version: u32,
    listings: Vec<OnPage>,
}

#[derive(Deserialize)]
struct OnPage {
    id: String,
    seller: u32,
    amount: f64,
    currency: String,
    item: serde_json::Value,
}

/// Only these have no published price.
fn is_read(item: &Item) -> bool {
    matches!(item.rarity, Rarity::Rare | Rarity::Magic)
        && item.goods.is_none()
        && item.class != ItemClass::Other
}

fn understood(listings: Vec<OnPage>) -> Vec<Listing> {
    let read = listings.into_iter().filter_map(|l| {
        let raw = item_parser::site::listed(&l.item)?;
        Some(Listing {
            item: item_parser::parse(&raw).ok()?,
            id: l.id,
            seller: l.seller,
            amount: l.amount,
            currency: l.currency,
        })
    });
    read.collect()
}

/// Ends the reading for the last search. Its page is still there for a moment
/// and must not be taken for the new one.
fn forget_page(app: &AppHandle, label: &str) -> u32 {
    if let Some(window) = portal::trade_page(app, label) {
        let _ = window.eval("window.__poe2Listings = null");
    }
    app.state::<Trade>().turn.fetch_add(1, Ordering::SeqCst) + 1
}

/// `null` while there is nothing new.
fn look(seen: Option<u32>) -> String {
    let seen = seen.map_or(-1, i64::from);
    format!(
        "(() => {{ const k = window.__poe2Listings; return k && k.version !== {seen} ? {{ version: k.version, listings: [...k.listings.values()] }} : null; }})()"
    )
}

/// Reads what the page shows for this item until another search is opened.
fn watch(app: &AppHandle, label: &'static str, turn: u32, item: Option<&Item>) {
    let Some(key) = item.filter(|i| is_read(i)).map(market::item_key) else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        let is_on = || app.state::<Trade>().turn.load(Ordering::SeqCst) == turn;
        let mut seen = None;
        let began = Instant::now();
        while began.elapsed() < WATCHED {
            std::thread::sleep(LOOK_EVERY);
            if !is_on() {
                return;
            }
            let Some(window) = portal::trade_page(&app, label) else {
                continue;
            };
            let (send, receive) = mpsc::channel();
            let _ = window.eval_with_callback(look(seen), move |answer| {
                let _ = send.send(answer);
            });
            let answer = receive.recv_timeout(PATIENCE).ok();
            let Some(kept) = answer.and_then(|a| serde_json::from_str::<Kept>(&a).ok()) else {
                continue;
            };
            seen = Some(kept.version);
            app.state::<Updates>().used();
            let all = kept.listings.len();
            let listings = understood(kept.listings);
            if listings.len() < all {
                let unread = all - listings.len();
                crate::report::note(&format!(
                    "trade: {unread} of {all} listings were not understood"
                ));
            }
            if is_on() && app.state::<Session>().saw_listings(&key, listings) {
                let _ = app.emit("data-changed", ());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: &str =
        include_str!("../../../../crates/item-parser/tests/fixtures/ko/ring_unique_polcirkeln.txt");

    fn url(text: &str) -> Url {
        text.parse().unwrap()
    }

    #[test]
    fn the_search_survives_the_way_into_the_address() {
        let item = item_parser::parse(RING).unwrap();
        let url = address("Conquerors of Wraeclast", Some((&item, Likeness::Close)));
        assert_eq!(url.query(), None);
        let (front, id) = url.path().rsplit_once('/').unwrap();
        assert_eq!(front, "/trade/search/poe2/Conquerors%20of%20Wraeclast");
        // How the site's own searches begin.
        assert!(id.starts_with("H4sI"), "{id}");
        let gzip = BASE64_URL_SAFE_NO_PAD.decode(id).unwrap();
        let search: serde_json::Value =
            serde_json::from_reader(flate2::read::GzDecoder::new(&gzip[..])).unwrap();
        assert_eq!(search, market::trade::similar(&item, Likeness::Close));
        assert!(has_search(&url));
        assert!(crate::start::allowed(&url));
    }

    #[test]
    fn a_league_cannot_leave_its_place_in_the_address() {
        let url = address("a/../../b?q=1", None);
        assert_eq!(url.host_str(), Some(HOST));
        assert_eq!(url.query(), None);
        assert!(url.path().starts_with("/trade/search/poe2/a%2F"));
    }

    #[test]
    fn signing_in_leads_back_to_the_search_once() {
        let trade = Trade::default();
        let search = url("https://poe2.kakaogames.com/trade/search/poe2/A/H4sI1");
        let front = url("https://poe2.kakaogames.com/trade/search");
        let sign_in = url("https://accounts.kakao.com/login");
        trade.want("a", search.clone());
        assert_eq!(trade.loaded("a", &front), None);
        assert_eq!(trade.loaded("a", &sign_in), None);
        assert_eq!(trade.loaded("a", &front), Some(search.clone()));
        trade.loaded("a", &sign_in);
        assert_eq!(trade.loaded("a", &front), None);
        trade.want("a", search.clone());
        trade.loaded("a", &sign_in);
        assert_eq!(trade.loaded("a", &search), None);
    }

    #[test]
    fn each_window_goes_back_to_its_own_search() {
        let trade = Trade::default();
        let search = |n| url(&format!("https://{HOST}/trade/search/poe2/A/H4sI{n}"));
        let front = url("https://poe2.kakaogames.com/trade/search");
        trade.want("a", search(1));
        trade.want("b", search(2));
        trade.loaded("a", &url("https://accounts.kakao.com/login"));
        assert_eq!(trade.loaded("b", &front), None);
        assert_eq!(trade.loaded("a", &front), Some(search(1)));
    }

    /// As the page keeps them, up to the price of the item they are like.
    #[test]
    fn listings_on_the_page_become_a_price() {
        let listing = |n: u32, amount: f64| {
            serde_json::json!({"id": n.to_string(), "seller": n, "amount": amount, "currency": "exalted",
                "item": {"frameType": 2, "name": "이름", "typeLine": "루비 반지", "ilvl": 80, "identified": true,
                    "properties": [{"name": "[Ring|반지]", "values": []}],
                    "explicitMods": ["생명력 최대치 +100", "[Resistances|화염 저항] +40%"]}})
        };
        let all = [listing(1, 4.0), listing(2, 5.0), listing(3, 6.0)];
        let kept = serde_json::json!({"version": 2, "listings": all}).to_string();
        let kept: Kept = serde_json::from_str(&kept).unwrap();
        let listings = understood(kept.listings);
        assert_eq!(listings.len(), 3);
        let text = "아이템 종류: 반지\n아이템 희귀도: 희귀\n시험\n루비 반지\n--------\n아이템 레벨: 80\n--------\n생명력 최대치 +100\n화염 저항 +40%";
        let item = item_parser::parse(text).unwrap();
        assert!(is_read(&item));
        let price = market::compare(&item, &listings, &market::Rates::default(), 0).unwrap();
        assert_eq!((price.similar, price.estimate.unwrap().low), (3, 4.0));
        // Nothing new is `null` and not an empty page.
        assert!(serde_json::from_str::<Kept>("null").is_err());
        assert!(!is_read(&item_parser::parse(RING).unwrap()));
    }
}
