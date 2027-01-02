//! What listings on the trade site say about an item. They are
//! what sellers ask, and mostly the cheapest ones, so this is a range with
//! little certainty and never a price.

use crate::trade::{Feature, features};
use domain::Item;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone)]
pub struct Listing {
    /// Tells sellers apart without naming them.
    pub seller: u32,
    pub amount: f64,
    /// As the site writes it, such as `exalted`.
    pub currency: String,
    pub item: Item,
}

/// What one of each currency is worth in exalted orbs, by the site's names.
#[derive(Debug, Clone)]
pub struct Rates(BTreeMap<&'static str, f64>);

const EXALTED: &str = "exalted";
const DIVINE: &str = "divine";
const ORBS: [(&str, &str); 12] = [
    (DIVINE, "Divine Orb"),
    ("chaos", "Chaos Orb"),
    ("annul", "Orb of Annulment"),
    ("vaal", "Vaal Orb"),
    ("regal", "Regal Orb"),
    ("alch", "Orb of Alchemy"),
    ("chance", "Orb of Chance"),
    ("aug", "Orb of Augmentation"),
    ("transmute", "Orb of Transmutation"),
    ("mirror", "Mirror of Kalandra"),
    ("gcp", "Gemcutter's Prism"),
    ("bauble", "Glassblower's Bauble"),
];

impl Default for Rates {
    /// Without published prices only an exalted orb is known.
    fn default() -> Self {
        Self([(EXALTED, 1.0)].into())
    }
}

impl Rates {
    pub fn read(table: &crate::PriceTable) -> Self {
        let mut out = Self::default();
        let known = ORBS.iter();
        out.0
            .extend(known.filter_map(|(id, name)| Some((*id, table.in_exalted(name)?))));
        out
    }

    fn in_exalted(&self, amount: f64, currency: &str) -> Option<f64> {
        Some(amount * self.0.get(currency)?)
    }

    /// In divine orbs when even the lower end is worth one.
    fn told(&self, low: f64, high: f64) -> (f64, f64, &'static str) {
        match self.0.get(DIVINE).filter(|d| low >= **d) {
            Some(divine) => (low / divine, high / divine, "신성한 오브"),
            None => (low, high, "엑잘티드 오브"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PriceConfidence {
    Low,
    Medium,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Estimate {
    pub low: f64,
    pub high: f64,
    pub currency: String,
    pub confidence: PriceConfidence,
    /// The lower end in exalted orbs.
    pub low_exalted: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListedPrice {
    /// The search is still going on.
    pub searching: bool,
    /// `None` when too few are like the item.
    pub estimate: Option<Estimate>,
    /// How many sellers have one like it.
    pub similar: u32,
    /// How many listings were read.
    pub seen: u32,
    /// What the player should know about it.
    pub note: String,
    /// When they were seen, in seconds since 1970.
    #[ts(type = "number")]
    pub at: i64,
}

impl Estimate {
    pub fn text(&self) -> String {
        let number = |n: f64| {
            let text = format!("{:.*}", if n < 1.0 { 2 } else { 1 }, n);
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        let (low, high) = (number(self.low), number(self.high));
        match low == high {
            true => format!("{low} {}", self.currency),
            false => format!("{low}~{high} {}", self.currency),
        }
    }
}

/// From here on a listing is an item like this one.
const ALIKE: f64 = 0.6;
/// What the listing has besides costs something too, but less is known of it.
const BESIDES: f64 = 0.5;
/// Fewer sellers say nothing.
const ENOUGH: usize = 3;
/// A price this many times off the middle is a lure or a wish.
const ODD: f64 = 4.0;

/// How much alike two items are, from 0 to 1. The same number counts fully, and
/// half or double of it counts half.
fn likeness(own: &[Feature], other: &[Feature]) -> f64 {
    let find = |id: &str| other.iter().find(|f| f.id == id);
    let mut alike = 0.0;
    let mut whole = 0.0;
    for f in own {
        let value = find(f.id).map_or(0.0, |o| o.value);
        // One level less is another item.
        if f.exact && value < f.value {
            return 0.0;
        }
        whole += f.weight;
        if value > 0.0 {
            alike += f.weight * (value / f.value).min(f.value / value);
        }
    }
    let besides = other.iter().filter(|o| own.iter().all(|f| f.id != o.id));
    whole += besides.map(|o| o.weight * BESIDES).sum::<f64>();
    if whole > 0.0 { alike / whole } else { 0.0 }
}

fn is_no_worse(other: &[Feature], own: &[Feature]) -> bool {
    own.iter()
        .all(|f| other.iter().any(|o| o.id == f.id && o.value >= f.value))
}

struct Alike {
    price: f64,
    likeness: f64,
    no_worse: bool,
}

impl ListedPrice {
    /// While nothing is known, with the reason.
    pub fn without(note: &str, searching: bool, at: i64) -> Self {
        Self {
            searching,
            estimate: None,
            similar: 0,
            seen: 0,
            note: note.to_owned(),
            at,
        }
    }
}

/// `listings` in any order.
pub fn compare(item: &Item, listings: &[Listing], rates: &Rates, at: i64) -> ListedPrice {
    let own = features(item);
    let mut unknown = 0;
    // The cheapest of each seller: many of one say no more than one.
    let mut sellers: BTreeMap<u32, Alike> = BTreeMap::new();
    for l in listings.iter().filter(|l| l.item.class == item.class) {
        let other = features(&l.item);
        let likeness = likeness(&own, &other);
        if likeness < ALIKE {
            continue;
        }
        let Some(price) = rates.in_exalted(l.amount, &l.currency) else {
            unknown += 1;
            continue;
        };
        let new = Alike {
            price,
            likeness,
            no_worse: is_no_worse(&other, &own),
        };
        match sellers.get(&l.seller) {
            Some(known) if known.price <= price => {}
            _ => {
                sellers.insert(l.seller, new);
            }
        }
    }
    let mut all: Vec<Alike> = sellers.into_values().collect();
    all.sort_by(|a, b| a.price.total_cmp(&b.price));
    if all.len() > ENOUGH {
        let middle = all[all.len() / 2].price;
        all.retain(|a| a.price * ODD >= middle && a.price <= middle * ODD);
    }
    let n = all.len();
    let estimate = (n >= ENOUGH).then(|| {
        let quarter = (n - 1) / 4;
        let (low, high) = (all[quarter].price, all[n - 1 - quarter].price);
        // Nobody pays more for this one than for a better one.
        let better = all.iter().find(|a| a.no_worse).map_or(high, |a| a.price);
        let high = high.min(better);
        let low = low.min(high);
        let likeness = all.iter().map(|a| a.likeness).sum::<f64>() / n as f64;
        let sure = n >= 8 && high <= low * 2.5 && likeness >= 0.8;
        let (told_low, told_high, currency) = rates.told(low, high);
        Estimate {
            low: told_low,
            high: told_high,
            currency: currency.to_owned(),
            confidence: if sure {
                PriceConfidence::Medium
            } else {
                PriceConfidence::Low
            },
            low_exalted: low,
        }
    });
    let note = match (&estimate, unknown) {
        (Some(_), 0) => "판매자가 적은 가격이며 실제 거래가가 아닙니다.".to_owned(),
        (Some(_), n) => {
            format!(
                "판매자가 적은 가격이며 실제 거래가가 아닙니다. 환율을 모르는 매물 {n}개는 뺐습니다."
            )
        }
        (None, 0) => "비슷한 매물이 적어 시세 판단을 보류합니다.".to_owned(),
        (None, n) => {
            format!(
                "비슷한 매물이 적어 시세 판단을 보류합니다. 환율을 모르는 매물이 {n}개 있습니다."
            )
        }
    };
    ListedPrice {
        searching: false,
        estimate,
        similar: n as u32,
        seen: listings.len() as u32,
        note,
        at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(life: u32, fire: u32) -> Item {
        item_parser::parse(&format!(
            "Item Class: Rings\nRarity: Rare\nCoil\nSapphire Ring\n--------\nItem Level: 80\n--------\n+{life} to maximum Life\n+{fire}% to Fire Resistance\n"
        ))
        .unwrap()
    }

    fn listing(n: u32, amount: f64, currency: &str, item: Item) -> Listing {
        Listing {
            seller: n,
            amount,
            currency: currency.into(),
            item,
        }
    }

    fn rates() -> Rates {
        Rates([(EXALTED, 1.0), (DIVINE, 300.0)].into())
    }

    fn of(listings: &[Listing]) -> ListedPrice {
        compare(&ring(100, 40), listings, &rates(), 7)
    }

    #[test]
    fn few_listings_are_no_price() {
        assert_eq!(of(&[]).estimate, None);
        let two = [1, 2].map(|n| listing(n, 5.0, EXALTED, ring(100, 40)));
        let p = of(&two);
        assert_eq!((p.estimate, p.similar, p.seen), (None, 2, 2));
        assert!(p.note.contains("보류"));
    }

    #[test]
    fn one_seller_counts_once() {
        let mut all = [1, 2, 3, 4].map(|n| listing(n, 5.0, EXALTED, ring(100, 40)));
        all.iter_mut().for_each(|l| l.seller = 1);
        assert_eq!(of(&all).similar, 1);
    }

    #[test]
    fn currencies_become_one() {
        let all = [
            listing(1, 1.0, DIVINE, ring(100, 40)),
            listing(2, 330.0, EXALTED, ring(95, 41)),
            listing(3, 360.0, EXALTED, ring(95, 38)),
            listing(4, 9.0, "unheard-of", ring(100, 40)),
        ];
        let p = of(&all);
        assert!(p.note.contains("1개는 뺐습니다"), "{p:?}");
        let e = p.estimate.unwrap();
        assert_eq!((e.low, e.currency.as_str()), (1.0, "신성한 오브"));
        assert_eq!(e.low_exalted, 300.0);
    }

    #[test]
    fn other_items_and_odd_prices_do_not_count() {
        let mut all: Vec<_> = (0..8)
            .map(|n| listing(n, 10.0 + f64::from(n), EXALTED, ring(95, 38)))
            .collect();
        let plain = of(&all).estimate.unwrap();
        assert_eq!(plain.confidence, PriceConfidence::Medium);
        all.push(listing(20, 1.0, EXALTED, ring(100, 40)));
        all.push(listing(21, 900.0, EXALTED, ring(95, 40)));
        all.push(listing(22, 2.0, EXALTED, ring(20, 5)));
        let p = of(&all);
        assert_eq!((p.similar, p.seen), (8, 11));
        assert_eq!(p.estimate.unwrap(), plain);
    }

    #[test]
    fn a_better_one_caps_the_price() {
        let mut all: Vec<_> = (0..5)
            .map(|n| listing(n, 20.0, EXALTED, ring(95, 38)))
            .collect();
        all.push(listing(9, 12.0, EXALTED, ring(110, 44)));
        let e = of(&all).estimate.unwrap();
        assert_eq!((e.low, e.high), (12.0, 12.0));
        assert_eq!(e.text(), "12 엑잘티드 오브");
    }

    #[test]
    fn a_level_less_is_another_item() {
        let boots = |speed: u32| {
            item_parser::parse(&format!(
                "Item Class: Boots\nRarity: Rare\nA\nB\n--------\nItem Level: 80\n--------\n{speed}% increased Movement Speed\n+100 to maximum Life\n"
            ))
            .unwrap()
        };
        let all = [1, 2, 3].map(|n| listing(n, 5.0, EXALTED, boots(25)));
        assert_eq!(compare(&boots(30), &all, &rates(), 0).similar, 0);
        assert_eq!(compare(&boots(25), &all, &rates(), 0).similar, 3);
    }
}
