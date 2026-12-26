//! Prices of the global realm as poe.ninja publishes them. This reads its
//! answers and finds an item in them; who asks for them is up to the caller.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GlobalPrice {
    pub amount: f64,
    pub currency: String,
    pub league: String,
    /// How many listings it rests on. Exchange prices have none.
    pub listings: Option<u32>,
    /// When it was asked for, in seconds since 1970.
    #[ts(type = "number")]
    pub at: i64,
}

impl GlobalPrice {
    pub fn text(&self) -> String {
        // Cheap things cost a fraction of the smallest currency told here.
        let digits = if self.amount < 1.0 { 2 } else { 1 };
        let amount = format!("{:.digits$}", self.amount);
        let amount = match amount.contains('.') {
            true => amount.trim_end_matches('0').trim_end_matches('.'),
            false => &amount,
        };
        format!("{amount} {}", self.currency)
    }

    /// For a text that is read outside the app. `each` is for things that
    /// come in stacks, and `clock` is when the price was asked for.
    pub fn told_elsewhere(&self, each: bool, clock: &str) -> String {
        let each = if each { "1개당 " } else { "" };
        let listings = self
            .listings
            .map_or(String::new(), |n| format!(", 매물 {n}개"));
        let (price, league) = (self.text(), &self.league);
        format!("{each}약 {price} (poe.ninja 글로벌 시세, {league}{listings}, {clock} 기준)")
    }
}

/// What the orbs that prepare a map cost, in exalted orbs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrbCosts {
    /// An orb of transmutation and one of augmentation together.
    pub two_mods: f64,
    pub augmentation: f64,
    pub alchemy: f64,
}

impl OrbCosts {
    /// `None` when any of them has no price.
    pub fn read(table: &PriceTable) -> Option<Self> {
        let augmentation = table.in_exalted("Orb of Augmentation")?;
        Some(Self {
            two_mods: table.in_exalted("Orb of Transmutation")? + augmentation,
            augmentation,
            alchemy: table.in_exalted("Orb of Alchemy")?,
        })
    }
}

/// An item by its English names, which is what poe.ninja uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnglishName {
    pub name: String,
    pub base: String,
    /// Which of several prices is meant, for tablets their rarity.
    pub variant: Option<&'static str>,
}

#[derive(Deserialize)]
struct Answer {
    core: Core,
    lines: Vec<Line>,
    #[serde(default)]
    items: Vec<Named>,
}

#[derive(Deserialize)]
struct Core {
    primary: String,
    /// How much of a currency one of the primary currency buys.
    #[serde(default)]
    rates: HashMap<String, f64>,
    #[serde(default)]
    items: Vec<Named>,
}

#[derive(Deserialize)]
struct Named {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    /// Text on the exchange, where the name is in `items`. A number for uniques.
    id: serde_json::Value,
    name: Option<String>,
    base_type: Option<String>,
    variant: Option<String>,
    icon: Option<String>,
    primary_value: Option<f64>,
    listing_count: Option<u32>,
}

#[derive(Debug, Clone)]
struct Quote {
    base: Option<String>,
    variant: Option<String>,
    /// In the primary currency.
    value: f64,
    listings: Option<u32>,
}

/// One category of one league.
#[derive(Debug, Clone, Default)]
pub struct PriceTable {
    primary: String,
    rates: HashMap<String, f64>,
    quotes: HashMap<String, Vec<Quote>>,
    /// Where the pictures of uniques are, also of those without a price.
    pictures: HashMap<String, String>,
}

const DIVINE: &str = "divine";
const EXALTED: &str = "exalted";

fn korean(currency: &str) -> &str {
    match currency {
        DIVINE => "신성한 오브",
        EXALTED => "엑잘티드 오브",
        "chaos" => "카오스 오브",
        other => other,
    }
}

impl PriceTable {
    pub fn read(json: &str) -> serde_json::Result<Self> {
        let answer: Answer = serde_json::from_str(json)?;
        let names: HashMap<&str, &str> = answer
            .items
            .iter()
            .chain(&answer.core.items)
            .map(|n| (n.id.as_str(), n.name.as_str()))
            .collect();
        let mut quotes: HashMap<String, Vec<Quote>> = HashMap::new();
        let mut pictures = HashMap::new();
        for line in answer.lines {
            let listed = line.id.as_str().and_then(|id| names.get(id).copied());
            let name = line.name.as_deref().or(listed);
            if let (Some(name), Some(icon)) = (name, line.icon) {
                pictures.insert(name.to_owned(), icon);
            }
            let (Some(name), Some(value)) = (name, line.primary_value.filter(|v| *v > 0.0)) else {
                continue;
            };
            quotes.entry(name.to_owned()).or_default().push(Quote {
                base: line.base_type,
                variant: line.variant,
                value,
                listings: line.listing_count,
            });
        }
        // The primary currency is worth one of itself and may have no line.
        if let Some(name) = names.get(answer.core.primary.as_str()) {
            quotes.entry((*name).to_owned()).or_insert_with(|| {
                vec![Quote {
                    base: None,
                    variant: None,
                    value: 1.0,
                    listings: None,
                }]
            });
        }
        Ok(Self {
            primary: answer.core.primary,
            rates: answer.core.rates,
            quotes,
            pictures,
        })
    }

    fn rate(&self, currency: &str) -> Option<f64> {
        if currency == self.primary {
            return Some(1.0);
        }
        self.rates.get(currency).copied().filter(|r| *r > 0.0)
    }

    /// In divine orbs from one upwards, and in exalted orbs below that. A
    /// divine orb itself is told in exalted orbs.
    fn told(&self, value: f64, is_divine: bool) -> (f64, &str) {
        let divine = self.rate(DIVINE).map(|r| value * r);
        if let Some(amount) = divine.filter(|a| *a >= 1.0 && !is_divine) {
            return (amount, DIVINE);
        }
        match self.rate(EXALTED) {
            Some(rate) => (value * rate, EXALTED),
            None => (value, &self.primary),
        }
    }

    /// What one of something without versions costs in exalted orbs.
    pub fn in_exalted(&self, name: &str) -> Option<f64> {
        let quote = self.quotes.get(name)?.first()?;
        Some(quote.value * self.rate(EXALTED)?)
    }

    /// The address of a unique's picture. Its versions look the same.
    pub fn picture(&self, name: &str) -> Option<&str> {
        self.pictures.get(name).map(String::as_str)
    }

    /// `None` also when several versions exist and none has this base.
    pub fn find(&self, item: &EnglishName, league: &str, at: i64) -> Option<GlobalPrice> {
        let quotes = self.quotes.get(&item.name)?.iter();
        let quotes: Vec<&Quote> = quotes
            .filter(|q| item.variant.is_none() || q.variant.as_deref() == item.variant)
            .collect();
        let quote = match quotes.as_slice() {
            // The exchange knows no bases.
            [only] if only.base.as_ref().is_none_or(|b| *b == item.base) => only,
            many => many
                .iter()
                .find(|q| q.base.as_deref() == Some(item.base.as_str()))?,
        };
        let (amount, currency) = self.told(quote.value, item.name == "Divine Orb");
        Some(GlobalPrice {
            amount,
            currency: korean(currency).to_owned(),
            league: league.to_owned(),
            listings: quote.listings,
            at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIQUES: &str = r#"{"core":{"primary":"divine","rates":{"exalted":300.0,"chaos":27.0},
        "items":[{"id":"divine","name":"Divine Orb"}]},"lines":[
        {"id":1,"name":"Quecholli","baseType":"Crumbling Maul","primaryValue":0.01,"listingCount":1113},
        {"id":2,"name":"Quecholli","baseType":"Runeforged Crumbling Maul","primaryValue":2.5,"listingCount":26},
        {"id":3,"name":"Temporalis","baseType":"Silk Robe","primaryValue":2216,"listingCount":33},
        {"id":4,"name":"Unsold","baseType":"Silk Robe","primaryValue":null,"listingCount":0}]}"#;
    const EXCHANGE: &str = r#"{"core":{"primary":"divine","rates":{"exalted":300.0},
        "items":[{"id":"divine","name":"Divine Orb"},{"id":"exalted","name":"Exalted Orb"}]},
        "items":[{"id":"alch","name":"Orb of Alchemy"}],
        "lines":[{"id":"alch","primaryValue":0.004},{"id":"exalted","primaryValue":0.0033333333}]}"#;

    fn price(table: &str, name: &str, base: &str) -> Option<(f64, String, Option<u32>)> {
        let item = EnglishName {
            name: name.into(),
            base: base.into(),
            variant: None,
        };
        let found = PriceTable::read(table).unwrap().find(&item, "리그", 7)?;
        assert_eq!((found.league.as_str(), found.at), ("리그", 7));
        let rounded = (found.amount * 100.0).round() / 100.0;
        Some((rounded, found.currency, found.listings))
    }

    #[test]
    fn versions_of_a_unique_keep_their_own_price() {
        assert_eq!(
            price(UNIQUES, "Quecholli", "Crumbling Maul"),
            Some((3.0, "엑잘티드 오브".into(), Some(1113)))
        );
        assert_eq!(
            price(UNIQUES, "Quecholli", "Runeforged Crumbling Maul"),
            Some((2.5, "신성한 오브".into(), Some(26)))
        );
    }

    #[test]
    fn a_price_says_where_it_is_from() {
        let mut price = GlobalPrice {
            amount: 2.5,
            currency: "신성한 오브".into(),
            league: "Standard".into(),
            listings: Some(26),
            at: 7,
        };
        assert_eq!(
            price.told_elsewhere(false, "14:05"),
            "약 2.5 신성한 오브 (poe.ninja 글로벌 시세, Standard, 매물 26개, 14:05 기준)"
        );
        price.listings = None;
        assert_eq!(
            price.told_elsewhere(true, "14:05"),
            "1개당 약 2.5 신성한 오브 (poe.ninja 글로벌 시세, Standard, 14:05 기준)"
        );
    }

    #[test]
    fn a_version_without_a_price_gets_none() {
        assert_eq!(price(UNIQUES, "Quecholli", "Temple Maul"), None);
        assert_eq!(price(UNIQUES, "Temporalis", "Runeforged Silk Robe"), None);
        assert_eq!(price(UNIQUES, "Unsold", "Silk Robe"), None);
    }

    #[test]
    fn a_tablet_has_the_price_of_its_rarity() {
        let table = r#"{"core":{"primary":"divine","rates":{"exalted":300.0}},"lines":[
            {"id":1,"name":"Ritual Tablet","baseType":"Ritual Tablet","variant":"Rare","primaryValue":0.2},
            {"id":2,"name":"Ritual Tablet","baseType":"Ritual Tablet","variant":"Magic","primaryValue":0.1}]}"#;
        let table = PriceTable::read(table).unwrap();
        let amount = |variant| {
            let (name, base) = ("Ritual Tablet".to_owned(), "Ritual Tablet".to_owned());
            let asked = EnglishName {
                name,
                base,
                variant: Some(variant),
            };
            Some(table.find(&asked, "리그", 7)?.amount.round())
        };
        assert_eq!(amount("Rare"), Some(60.0));
        assert_eq!(amount("Magic"), Some(30.0));
        assert_eq!(amount("Normal"), None);
    }

    #[test]
    fn currency_is_told_in_exalted_orbs() {
        let ex = |n: f64| Some((n, "엑잘티드 오브".to_owned(), None));
        assert_eq!(price(EXCHANGE, "Orb of Alchemy", "Orb of Alchemy"), ex(1.2));
        assert_eq!(price(EXCHANGE, "Exalted Orb", "Exalted Orb"), ex(1.0));
        assert_eq!(price(EXCHANGE, "Divine Orb", "Divine Orb"), ex(300.0));
    }

    #[test]
    fn orbs_for_maps_are_told_only_together() {
        let table = |lines: &str| {
            let text = format!(
                r#"{{"core":{{"primary":"divine","rates":{{"exalted":300.0}}}},
                "items":[{{"id":"t","name":"Orb of Transmutation"}},{{"id":"a","name":"Orb of Augmentation"}},
                {{"id":"alch","name":"Orb of Alchemy"}}],"lines":[{lines}]}}"#
            );
            OrbCosts::read(&PriceTable::read(&text).unwrap())
        };
        let two = r#"{"id":"t","primaryValue":0.001},{"id":"a","primaryValue":0.002}"#;
        assert_eq!(table(two), None);
        let all = table(&format!(r#"{two},{{"id":"alch","primaryValue":0.004}}"#)).unwrap();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(all.two_mods, 0.9) && near(all.augmentation, 0.6) && near(all.alchemy, 1.2));
    }

    #[test]
    fn a_unique_has_the_picture_the_site_shows() {
        let table = r#"{"core":{"primary":"divine"},"lines":[
            {"id":1,"name":"Temporalis","baseType":"Silk Robe","icon":"https://web.poecdn.com/a.png"},
            {"id":2,"name":"Plain","baseType":"Silk Robe","primaryValue":1}]}"#;
        let table = PriceTable::read(table).unwrap();
        assert_eq!(
            table.picture("Temporalis"),
            Some("https://web.poecdn.com/a.png")
        );
        assert_eq!(table.picture("Plain"), None);
    }
}
