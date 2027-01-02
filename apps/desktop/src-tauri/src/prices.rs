//! Asks poe.ninja what uniques and materials cost on the global realm.
//! https://poe.ninja/docs/api allows its economy addresses to be used.
//!
//! Nothing is asked for until the player looks at such an item, and then each
//! list at most once an hour, which is how often they change.

use domain::{GoodsKind, Item, ItemClass, Rarity};
use market::{EnglishName, GlobalPrice, OrbCosts, PriceTable, Rates};
use persistence::now;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::Url;
use tauri::async_runtime::spawn;
use tokio::sync::Mutex;

const SITE: &str = "https://poe.ninja/poe2/api/economy";
const FRESH: Duration = Duration::from_secs(60 * 60);
/// How long to leave the site alone after an answer that was no use.
const RETRY: Duration = Duration::from_secs(5 * 60);
const TIMEOUT: Duration = Duration::from_secs(15);

const STASH_PATH: &str = "stash/current/item/overview";
const EXCHANGE_PATH: &str = "exchange/current/overview";
const EXCHANGE: &[&str] = &[
    "Currency",
    "Runes",
    "Essences",
    "Ritual",
    "UncutGems",
    "Breach",
    "Delirium",
    "SoulCores",
    "Fragments",
    "Abyss",
    "Expedition",
    "Idols",
    "LineageSupportGems",
    "Verisium",
    "Forgemarks",
];

/// Rare equipment has no published price: each one is different.
pub fn has_one(item: &Item) -> bool {
    match item.rarity {
        Rarity::Unique => item.identified,
        // These have one for each kind and rarity.
        _ if item.goods == Some(GoodsKind::Tablet) => item.identified,
        Rarity::Other | Rarity::Normal => item.class == ItemClass::Other,
        _ => false,
    }
}

/// The lists that can hold the item, the likeliest first.
fn lists(item: &Item) -> (&'static str, &'static [&'static str]) {
    if item.rarity != Rarity::Unique {
        return match item.goods {
            Some(GoodsKind::Tablet) => (STASH_PATH, &["PrecursorTablets"]),
            _ => (EXCHANGE_PATH, EXCHANGE),
        };
    }
    let lists: &[&str] = match item.class {
        ItemClass::Ring | ItemClass::Amulet | ItemClass::Belt => &["UniqueAccessories"],
        ItemClass::Quiver => &["UniqueArmours", "UniqueWeapons", "UniqueAccessories"],
        ItemClass::LifeFlask | ItemClass::ManaFlask => &["UniqueFlasks"],
        ItemClass::Charm => &["UniqueCharms"],
        ItemClass::Jewel => &["UniqueJewels"],
        ItemClass::Other => &["UniqueSanctumRelics", "UniqueTablets"],
        class if class.is_weapon() => &["UniqueWeapons"],
        _ => &["UniqueArmours"],
    };
    (STASH_PATH, lists)
}

#[derive(Deserialize)]
struct League {
    id: String,
    name: String,
}

/// The character's league, or the current one when poe.ninja does not know
/// it. The first in the list is the current one.
fn league<'a>(all: &'a [League], own: &str) -> Option<&'a str> {
    let own = own.trim().to_lowercase();
    all.iter()
        .find(|l| [&l.id, &l.name].iter().any(|n| n.to_lowercase() == own))
        .or(all.first())
        .map(|l| l.id.as_str())
}

/// An answer, or that there was none, and when.
struct Kept<T> {
    value: Option<T>,
    asked: Instant,
    at: i64,
}

impl<T> Kept<T> {
    fn is_current(&self) -> bool {
        let good_for = if self.value.is_some() { FRESH } else { RETRY };
        self.asked.elapsed() < good_for
    }
}

#[derive(Default)]
struct Lists {
    leagues: Option<Kept<Vec<League>>>,
    prices: HashMap<(String, &'static str), Kept<PriceTable>>,
}

struct Site {
    client: Option<reqwest::Client>,
    /// Held while asking, so that nobody asks for the same thing twice.
    lists: Mutex<Lists>,
}

impl Site {
    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Option<String> {
        let mut url: Url = format!("{SITE}/{path}").parse().ok()?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let answer = self.client.as_ref()?.get(url).send().await.ok()?;
        answer.error_for_status().ok()?.text().await.ok()
    }

    async fn league(&self, own: &str) -> Option<String> {
        let mut lists = self.lists.lock().await;
        if !lists.leagues.as_ref().is_some_and(Kept::is_current) {
            let text = self.get("leagues", &[]).await;
            let value = text.and_then(|t| serde_json::from_str(&t).ok());
            lists.leagues = Some(Kept {
                value,
                asked: Instant::now(),
                at: now(),
            });
        }
        let all = lists.leagues.as_ref()?.value.as_ref()?;
        league(all, own).map(str::to_owned)
    }

    async fn find(&self, item: &Item, asked: &EnglishName, own: &str) -> Option<GlobalPrice> {
        let league = self.league(own).await?;
        let price = |table: &PriceTable, at| table.find(asked, &league, at);
        self.search(item, &league, price).await
    }

    /// The first answer that a list with the item gives.
    async fn search<T>(
        &self,
        item: &Item,
        league: &str,
        find: impl Fn(&PriceTable, i64) -> Option<T>,
    ) -> Option<T> {
        let (path, names) = lists(item);
        for &name in names {
            if let Some(found) = self.look(path, name, league, &find).await {
                return Some(found);
            }
        }
        None
    }

    /// Looks into one list, which is asked for if it is not here.
    async fn look<T>(
        &self,
        path: &str,
        name: &'static str,
        league: &str,
        find: impl Fn(&PriceTable, i64) -> Option<T>,
    ) -> Option<T> {
        let mut lists = self.lists.lock().await;
        let key = (league.to_owned(), name);
        if !lists.prices.get(&key).is_some_and(Kept::is_current) {
            let query = [("league", league), ("type", name)];
            let text = self.get(path, &query).await;
            let kept = Kept {
                value: text.and_then(|t| PriceTable::read(&t).ok()),
                asked: Instant::now(),
                at: now(),
            };
            lists.prices.insert(key.clone(), kept);
        }
        let kept = &lists.prices[&key];
        find(kept.value.as_ref()?, kept.at)
    }

    async fn rates(&self, own: &str) -> Option<Rates> {
        let league = self.league(own).await?;
        let read = |table: &PriceTable, _| Some(Rates::read(table));
        self.look(EXCHANGE_PATH, "Currency", &league, read).await
    }

    async fn orbs(&self, own: &str) -> Option<OrbCosts> {
        let league = self.league(own).await?;
        let read = |table: &PriceTable, _| OrbCosts::read(table);
        self.look(EXCHANGE_PATH, "Currency", &league, read).await
    }
}

/// Asks sites on the internet. `None` if that is not possible here.
pub fn client() -> Option<reqwest::Client> {
    // The updater does the same, with the same library. Whoever comes first
    // decides.
    #[expect(
        deprecated,
        reason = "the other library does not build for Windows here"
    )]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .user_agent(concat!("POE2-Companion/", env!("CARGO_PKG_VERSION")))
        .timeout(TIMEOUT)
        .build();
    client.ok()
}

pub struct Prices {
    site: Arc<Site>,
    /// Called when a price arrives that somebody stopped waiting for.
    ready: Arc<dyn Fn() + Send + Sync>,
}

impl Prices {
    pub fn new(ready: impl Fn() + Send + Sync + 'static) -> Self {
        Self::with(client(), ready)
    }

    /// Knows no prices and asks nobody.
    #[cfg(test)]
    pub fn offline() -> Self {
        Self::with(None, || ())
    }

    fn with(client: Option<reqwest::Client>, ready: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            site: Arc::new(Site {
                client,
                lists: Mutex::default(),
            }),
            ready: Arc::new(ready),
        }
    }

    /// Empty when poe.ninja does not say in time.
    pub async fn current_league(&self, patience: Duration) -> String {
        let asked = tokio::time::timeout(patience, self.site.league("")).await;
        asked.ok().flatten().unwrap_or_default()
    }

    /// The league by the name that poe.ninja and the official site share.
    pub async fn league(&self, own: &str, patience: Duration) -> Option<String> {
        let asked = tokio::time::timeout(patience, self.site.league(own)).await;
        asked.ok().flatten()
    }

    /// The address of a unique's picture.
    pub async fn picture(&self, item: &Item, asked: &EnglishName, league: &str) -> Option<String> {
        let league = self.site.league(league).await?;
        let picture = |table: &PriceTable, _| table.picture(&asked.name).map(str::to_owned);
        self.site.search(item, &league, picture).await
    }

    /// What is not here by `deadline` arrives later through a refresh.
    pub async fn of(
        &self,
        item: &Item,
        asked: EnglishName,
        league: &str,
        deadline: Instant,
    ) -> Option<GlobalPrice> {
        let (site, item, league) = (self.site.clone(), item.clone(), league.to_owned());
        self.within(
            deadline,
            async move { site.find(&item, &asked, &league).await },
        )
        .await
    }

    /// What the orbs for maps cost. Late answers arrive like those of `of`.
    /// What currencies are worth in each other.
    pub async fn rates(&self, league: &str, deadline: Instant) -> Option<Rates> {
        let (site, league) = (self.site.clone(), league.to_owned());
        self.within(deadline, async move { site.rates(&league).await })
            .await
    }

    pub async fn orbs(&self, league: &str, deadline: Instant) -> Option<OrbCosts> {
        let (site, league) = (self.site.clone(), league.to_owned());
        self.within(deadline, async move { site.orbs(&league).await })
            .await
    }

    async fn within<T: Send + 'static>(
        &self,
        deadline: Instant,
        search: impl Future<Output = Option<T>> + Send + 'static,
    ) -> Option<T> {
        let mut search = spawn(search);
        if let Ok(found) = tokio::time::timeout_at(deadline.into(), &mut search).await {
            return found.ok().flatten();
        }
        let ready = self.ready.clone();
        spawn(async move {
            if let Ok(Some(_)) = search.await {
                ready();
            }
        });
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leagues() -> Vec<League> {
        serde_json::from_str(
            r#"[{"id":"Conquerors of Wraeclast","name":"Conquerors of Wraeclast"},
                {"id":"Standard","name":"Standard"}]"#,
        )
        .unwrap()
    }

    #[test]
    fn an_unknown_league_means_the_current_one() {
        let all = leagues();
        assert_eq!(league(&all, "standard"), Some("Standard"));
        assert_eq!(league(&all, ""), Some("Conquerors of Wraeclast"));
        assert_eq!(league(&all, "표준"), Some("Conquerors of Wraeclast"));
        assert_eq!(league(&[], "Standard"), None);
    }

    fn item(text: &str) -> Item {
        item_parser::parse(text).unwrap()
    }

    #[test]
    fn rare_equipment_is_never_asked_about() {
        assert!(!has_one(&item(include_str!(
            "../../../../crates/item-parser/tests/fixtures/ko/ring_rare_ruby.txt"
        ))));
        let unique = item(include_str!(
            "../../../../crates/item-parser/tests/fixtures/ko/ring_unique_polcirkeln.txt"
        ));
        assert!(has_one(&unique));
        assert_eq!(lists(&unique).1, ["UniqueAccessories"]);
    }

    #[test]
    fn tablets_of_every_rarity_are_asked_about() {
        for (rarity, names) in [
            ("일반", "의식 서판"),
            ("마법", "시험용 의식 서판"),
            ("희귀", "시험용 길\n의식 서판"),
        ] {
            let tablet = item(&format!(
                "아이템 종류: 서판\n아이템 희귀도: {rarity}\n{names}\n--------\n아이템 레벨: 80"
            ));
            assert!(has_one(&tablet), "{rarity}");
            assert_eq!(lists(&tablet).1, ["PrecursorTablets"]);
        }
    }

    /// `cargo test -p poe2-companion real_prices -- --ignored --nocapture`
    #[test]
    #[ignore = "asks poe.ninja"]
    fn real_prices() {
        let prices = Prices::new(|| ());
        let ring = item(include_str!(
            "../../../../crates/item-parser/tests/fixtures/ko/ring_unique_polcirkeln.txt"
        ));
        let asked = EnglishName {
            name: "Polcirkeln".into(),
            base: "Sapphire Ring".into(),
            variant: None,
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        let found = tauri::async_runtime::block_on(prices.of(&ring, asked, "", deadline));
        println!("{found:?}");
        assert!(found.is_some());
    }
}
