//! Which address of the official trade site to show. The page asks for the
//! listings itself, in the player's own signed-in window, and the app reads
//! nothing back.

use crate::portal;
use crate::session::Session;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use domain::Item;
use flate2::{Compression, write::GzEncoder};
use market::trade::Likeness;
use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, Url};

pub const HOST: &str = "poe2.kakaogames.com";
const SEARCH: [&str; 3] = ["trade", "search", "poe2"];

/// Signing in forgets which search the player came for, so the window goes
/// back to it once afterwards. By the label of the window.
#[derive(Default)]
pub struct Trade(Mutex<HashMap<&'static str, Wanted>>);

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
        self.0.lock().unwrap().insert(window, wanted);
    }

    /// Where to go from a page that finished loading, if anywhere.
    pub fn loaded(&self, window: &'static str, at: &Url) -> Option<Url> {
        let mut windows = self.0.lock().unwrap();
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
    portal::show_trade(app, address)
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
    portal::open_inside(app, address).await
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
}
