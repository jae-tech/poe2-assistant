//! Which address of the official trade site to show. The page asks for the
//! listings itself, in the player's own signed-in window, and the app reads
//! nothing back.

use crate::portal;
use crate::session::Session;
use domain::Item;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, Url};

const HOST: &str = "poe2.kakaogames.com";
const SEARCH: [&str; 3] = ["trade", "search", "poe2"];

/// Signing in forgets which search the player came for, so the window goes
/// back to it once afterwards.
#[derive(Default)]
pub struct Trade(Mutex<Wanted>);

#[derive(Default)]
struct Wanted {
    search: Option<Url>,
    /// Another page, such as the sign-in, came in between.
    away: bool,
}

fn on_trade_site(url: &Url) -> bool {
    url.host_str() == Some(HOST) && url.path().starts_with("/trade")
}

/// More than a league: a search in the address or one the site has stored.
fn has_search(url: &Url) -> bool {
    let parts = url.path_segments().into_iter().flatten();
    url.query_pairs().any(|(k, _)| k == "q")
        || parts.filter(|p| !p.is_empty()).count() > SEARCH.len() + 1
}

impl Trade {
    fn want(&self, search: Url) {
        *self.0.lock().unwrap() = Wanted {
            search: Some(search),
            away: false,
        };
    }

    /// Where to go from a page that finished loading, if anywhere.
    pub fn loaded(&self, at: &Url) -> Option<Url> {
        let mut wanted = self.0.lock().unwrap();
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

/// Without a league the site picks its own and forgets the search, so it is
/// only left out when there is none to name.
fn address(league: &str, item: Option<&Item>) -> Url {
    let mut url: Url = format!("https://{HOST}/{}", SEARCH.join("/"))
        .parse()
        .expect("a fixed address");
    let league = league.trim();
    if league.is_empty() {
        return url;
    }
    if let Ok(mut path) = url.path_segments_mut() {
        path.push(league);
    }
    if let Some(item) = item {
        let search = market::trade::similar(item).to_string();
        url.query_pairs_mut().append_pair("q", &search);
        // A plus sign means a space only to some readers of an address.
        let query = url.query().unwrap_or_default().replace('+', "%20");
        url.set_query(Some(&query));
    }
    url
}

/// The active character's league, or the current one.
pub async fn open(app: &AppHandle, session: &Session, item: Option<&Item>) -> tauri::Result<()> {
    let league = session.trade_league().await;
    let address = address(&league, item);
    app.state::<Trade>().want(address.clone());
    portal::show_trade(app, address)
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
        let url = address("Conquerors of Wraeclast", Some(&item));
        assert_eq!(url.path(), "/trade/search/poe2/Conquerors%20of%20Wraeclast");
        assert!(!url.query().unwrap().contains('+'));
        let (key, search) = url.query_pairs().next().unwrap();
        assert_eq!(key, "q");
        let search: serde_json::Value = serde_json::from_str(&search).unwrap();
        assert_eq!(search, market::trade::similar(&item));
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
        let search = url("https://poe2.kakaogames.com/trade/search/poe2/A?q=1");
        let front = url("https://poe2.kakaogames.com/trade/search");
        let sign_in = url("https://accounts.kakao.com/login");
        trade.want(search.clone());
        assert_eq!(trade.loaded(&front), None);
        assert_eq!(trade.loaded(&sign_in), None);
        assert_eq!(trade.loaded(&front), Some(search.clone()));
        trade.loaded(&sign_in);
        assert_eq!(trade.loaded(&front), None);
        trade.want(search.clone());
        trade.loaded(&sign_in);
        assert_eq!(trade.loaded(&search), None);
    }
}
