//! Prices the player saw and typed in. This crate never talks to a network
//! and never estimates: with no observation the answer is "unknown".
//! `global` reads published prices, `trade` words a search for the player, and
//! `listings` compares what the player then sees.

mod global;
mod listings;
pub mod tablets;
pub mod trade;

pub use global::{EnglishName, GlobalPrice, OrbCosts, PriceTable};
pub use listings::{Estimate, ListedPrice, Listing, PriceConfidence, Rates, compare};

use domain::{Item, Rarity};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PriceKind {
    /// What a seller asks for.
    Asking,
    /// What was actually paid.
    Sold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PriceObservation {
    #[ts(type = "number")]
    pub id: i64,
    pub item_key: String,
    pub kind: PriceKind,
    pub amount: f64,
    pub currency: String,
    pub league: String,
    /// Seconds since 1970.
    #[ts(type = "number")]
    pub observed_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PriceSummary {
    pub kind: PriceKind,
    pub currency: String,
    pub league: String,
    pub low: f64,
    pub median: f64,
    pub high: f64,
    pub count: u32,
    #[ts(type = "number")]
    pub latest_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "status")]
#[ts(export)]
pub enum MarketPriceResult {
    Unknown,
    /// Entered by the player. Kinds, currencies and leagues stay apart.
    Observed {
        summaries: Vec<PriceSummary>,
    },
}

/// Which observations belong to an item: a unique by its name, anything else
/// only by its exact text, because no two rare items are alike.
pub fn item_key(item: &Item) -> String {
    if item.rarity == Rarity::Unique {
        return format!("unique:{}|{}", item.title(), item.base);
    }
    let digest = Sha256::digest(domain::same_text(&item.raw));
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("item:{hex}")
}

pub fn summarize(observations: &[PriceObservation]) -> MarketPriceResult {
    let mut groups: BTreeMap<_, Vec<&PriceObservation>> = BTreeMap::new();
    for o in observations {
        let key = (
            o.league.clone(),
            o.kind == PriceKind::Asking,
            o.currency.clone(),
        );
        groups.entry(key).or_default().push(o);
    }
    if groups.is_empty() {
        return MarketPriceResult::Unknown;
    }
    let mut summaries: Vec<PriceSummary> = groups
        .into_values()
        .map(|group| {
            let mut amounts: Vec<f64> = group.iter().map(|o| o.amount).collect();
            amounts.sort_by(f64::total_cmp);
            let n = amounts.len();
            PriceSummary {
                kind: group[0].kind,
                currency: group[0].currency.clone(),
                league: group[0].league.clone(),
                low: amounts[0],
                median: (amounts[(n - 1) / 2] + amounts[n / 2]) / 2.0,
                high: amounts[n - 1],
                count: n as u32,
                latest_at: group.iter().map(|o| o.observed_at).max().unwrap_or(0),
            }
        })
        .collect();
    summaries.sort_by_key(|s| std::cmp::Reverse(s.latest_at));
    MarketPriceResult::Observed { summaries }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(amount: f64, currency: &str, at: i64) -> PriceObservation {
        PriceObservation {
            id: 0,
            item_key: "k".into(),
            kind: PriceKind::Asking,
            amount,
            currency: currency.into(),
            league: "리그".into(),
            observed_at: at,
        }
    }

    #[test]
    fn no_observation_means_unknown() {
        assert_eq!(summarize(&[]), MarketPriceResult::Unknown);
    }

    #[test]
    fn currencies_are_never_mixed() {
        let all = [
            seen(1.0, "엑잘티드", 1),
            seen(3.0, "엑잘티드", 5),
            seen(2.0, "디바인", 9),
        ];
        let MarketPriceResult::Observed { summaries } = summarize(&all) else {
            panic!()
        };
        assert_eq!(summaries.len(), 2);
        assert_eq!(
            (summaries[0].currency.as_str(), summaries[0].count),
            ("디바인", 1)
        );
        let ex = &summaries[1];
        assert_eq!(
            (ex.low, ex.median, ex.high, ex.latest_at),
            (1.0, 2.0, 3.0, 5)
        );
    }

    #[test]
    fn asking_and_sold_prices_are_never_mixed() {
        let mut sold = seen(1.0, "엑잘티드", 1);
        sold.kind = PriceKind::Sold;
        let MarketPriceResult::Observed { summaries } =
            summarize(&[sold, seen(9.0, "엑잘티드", 1)])
        else {
            panic!()
        };
        assert_eq!(summaries.len(), 2);
    }
}
