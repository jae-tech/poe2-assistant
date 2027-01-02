//! Whether a rare item is worth looking up on the trade site, whoever wears
//! it. It is not a price: `data/resale.json` lists what buyers look for on
//! each kind of item and from which number on, and this counts how many of
//! those one buyer would find together.
//!
//! What a weapon or an armour prints, its damage and its defences, counts in
//! place of the modifiers that are contained in it, so a good modifier on a
//! weak base does not pass for a good item.
//!
//! The numbers are tier floors of the game data. Which modifiers sell is a
//! hypothesis that has not been compared with real listings.

use data_catalog::tops;
use domain::{Item, ItemClass, Mod, ModOrigin, Rarity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Demand {
    /// Worth looking up on the trade site.
    High,
    Some,
    None,
    /// The text does not say enough.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Resale {
    pub demand: Demand,
    /// The verdict in the player's words.
    pub label: String,
    /// What buyers look for on this item, the best first: "생명력 118".
    pub found: Vec<String>,
    /// What buyers look for and the item has too little of: "원소 저항 합계 27%".
    pub lacking: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Use {
    Attack,
    Spell,
    Minion,
}

/// A number the item shows for itself. `good` and `great` are then shares of
/// what its kind can reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Printed {
    PhysicalDps,
    ElementalDps,
    Defences,
}

/// What the printed numbers of an item contain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Within {
    Damage,
    Defences,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Want {
    pub(crate) label: String,
    percent: bool,
    /// How often each stat counts towards the number.
    pub(crate) stats: BTreeMap<String, f64>,
    /// The highest of the stats counts, where buyers have no use for the sum.
    #[serde(default)]
    best: bool,
    pub(crate) good: f64,
    great: Option<f64>,
    /// Who looks for it. Everyone when missing.
    #[serde(rename = "use")]
    wanted_by: Option<Use>,
    printed: Option<Printed>,
    /// Left out where the item prints the number that contains it.
    within: Option<Within>,
    /// Only some builds look for it. It adds half as much, and alone it is a
    /// reason not to call the item worthless.
    #[serde(default)]
    pub(crate) minor: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Group {
    pub(crate) classes: Vec<ItemClass>,
    /// Without at least one of these the item seldom sells.
    #[serde(default)]
    pub(crate) needs: Vec<String>,
    pub(crate) wants: Vec<Want>,
}

#[derive(Deserialize)]
struct File {
    groups: Vec<Group>,
}

/// A good number counts two, a great one four and a minor one one.
const HIGH_POINTS: u32 = 6;
const LACKING: usize = 3;

pub(crate) fn groups() -> &'static [Group] {
    static GROUPS: OnceLock<Vec<Group>> = OnceLock::new();
    GROUPS.get_or_init(|| {
        let file: File = serde_json::from_str(include_str!("../data/resale.json"))
            .expect("embedded resale data is valid");
        file.groups
    })
}

struct Hit<'a> {
    want: &'a Want,
    points: u32,
    text: String,
}

fn told(label: &str, value: f64, percent: bool) -> String {
    let unit = if percent { "%" } else { "" };
    let number = format!("{value:.1}");
    let number = number.strip_suffix(".0").unwrap_or(&number);
    format!("{label} {number}{unit}")
}

/// What the player's item filter points the item out for.
#[derive(Debug, Clone, Copy)]
pub enum Pointed<'a> {
    /// By their place in `item.mods`.
    Mods(&'a [usize]),
    Base,
}

/// `None` for anything but rare equipment, whose price is looked up by name
/// or which nobody buys. What a filter hides does not count against the item:
/// it hides nearly everything the player has identified.
pub fn resale(item: &Item, pointed: Option<Pointed>) -> Option<Resale> {
    if item.rarity != Rarity::Rare {
        return None;
    }
    let group = groups().iter().find(|g| g.classes.contains(&item.class))?;
    if !item.identified {
        return Some(verdict(Demand::Unknown, vec![], "미확인 아이템입니다"));
    }

    // What such a jewel is worth depends on the passives around it.
    let mut lines = item.mods.iter().flat_map(|m| &m.lines);
    if lines.any(|l| l.per_passive.is_some()) {
        let reason = "반경에 따라 가치가 달라지니 거래소에서 확인해 보세요";
        return Some(verdict(Demand::Unknown, vec![], reason));
    }

    let seen = |w: &&Want| !w.within.is_some_and(|w| prints(item, w));
    let wants = group.wants.iter().filter(seen);
    let amounts: Vec<(&Want, Amount)> = wants.filter_map(|w| Some((w, amount(item, w)?))).collect();
    let mut hits: Vec<Hit> = amounts.iter().filter_map(|(w, a)| hit(w, a)).collect();
    // What every item of its base has does not make this one better.
    if !amounts.iter().any(|(w, a)| a.rolled && hit(w, a).is_some()) {
        hits.clear();
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.points));
    // One buyer wants one kind of damage, so an attack modifier does not add
    // to a spell modifier.
    let buyer = [Use::Attack, Use::Spell, Use::Minion]
        .into_iter()
        .max_by_key(|u| (points(&hits, *u), std::cmp::Reverse(*u as u8)))
        .expect("the list is not empty");
    hits.retain(|h| h.want.wanted_by.is_none_or(|u| u == buyer));
    let mut points = points(&hits, buyer);
    let mut found: Vec<String> = hits.iter().map(|h| h.text.clone()).collect();
    let short = amounts.iter().filter(|(w, a)| !w.minor && a.share < w.good);
    let short = short.filter(|(w, _)| w.wanted_by.is_none_or(|u| u == buyer));
    let lacking: Vec<String> = short.map(|(_, a)| a.text.clone()).take(LACKING).collect();
    let verdict = |demand, found, reason: &str| Resale {
        lacking: lacking.clone(),
        ..verdict(demand, found, reason)
    };
    if let Some(Pointed::Mods(at)) = pointed {
        // Filters only name modifiers that sell on their own.
        let counted = |m: &Mod| {
            let mut stats = m.lines.iter().filter_map(|l| l.stat.as_ref());
            stats.any(|s| hits.iter().any(|h| h.want.stats.contains_key(s)))
        };
        let mods = at.iter().filter_map(|i| item.mods.get(*i));
        let more = mods.filter(|m| !counted(m)).flat_map(|m| &m.lines);
        found.splice(0..0, more.map(|l| l.text.clone()));
        let reason = "필터가 강조하는 옵션이 있습니다";
        return Some(verdict(Demand::High, found, reason));
    }
    // One good modifier does not sell a rare item, whatever its base.
    let good_base = matches!(pointed, Some(Pointed::Base)) && hits.len() > 1;
    points += 2 * u32::from(good_base);

    let unknown = unknown_lines(item);
    let missing =
        !group.needs.is_empty() && !hits.iter().any(|h| group.needs.contains(&h.want.label));
    Some(if points >= HIGH_POINTS && !missing {
        let reason = match good_base {
            true => "필터가 강조하는 베이스에 많이 찾는 옵션이 있습니다",
            false => "많이 찾는 옵션이 함께 있습니다",
        };
        verdict(Demand::High, found, reason)
    } else if points == 0 && unknown > 0 {
        let reason = format!("인식하지 못한 옵션이 {unknown}개 있습니다");
        verdict(Demand::Unknown, found, &reason)
    } else if points == 0 {
        verdict(Demand::None, found, "많이 찾는 옵션이 없습니다")
    } else if missing {
        // Weapons list their printed numbers first.
        let reason = match group.needs.as_slice() {
            [one] => format!("{one} 수치가 없거나 낮습니다"),
            _ => "피해를 올리는 주요 옵션이 없거나 낮습니다".to_owned(),
        };
        verdict(Demand::Some, found, &reason)
    } else if hits.iter().all(|h| h.want.minor) {
        verdict(Demand::Some, found, "특정 빌드만 찾는 옵션입니다")
    } else {
        verdict(Demand::Some, found, "함께 찾는 다른 옵션이 부족합니다")
    })
}

fn verdict(demand: Demand, found: Vec<String>, reason: &str) -> Resale {
    let label = match demand {
        Demand::High => "팔아 볼 만함",
        Demand::Some => "보통",
        // Not "throw it away": the player may still want to wear it.
        Demand::None => "팔기 어려움",
        Demand::Unknown => "판단 보류",
    };
    Resale {
        demand,
        label: label.to_owned(),
        found,
        lacking: vec![],
        reason: reason.to_owned(),
    }
}

fn points(hits: &[Hit], buyer: Use) -> u32 {
    hits.iter()
        .filter(|h| h.want.wanted_by.is_none_or(|u| u == buyer))
        .map(|h| h.points)
        .sum()
}

/// How much of a want the item has.
struct Amount {
    /// What `good` is compared with.
    share: f64,
    /// Not only from the base.
    rolled: bool,
    text: String,
}

fn prints(item: &Item, what: Within) -> bool {
    match what {
        Within::Damage => item.properties.weapon_dps().is_some(),
        Within::Defences => !tops::defences(item).is_empty(),
    }
}

/// `None` when it has nothing of it.
fn amount(item: &Item, want: &Want) -> Option<Amount> {
    let Some(what) = want.printed else {
        return rolled(item, want);
    };
    let one = |p: tops::Printed| (p.share, told(&want.label, p.value.round(), false));
    let (share, text) = match what {
        Printed::PhysicalDps => tops::physical_dps(item).map(one)?,
        Printed::ElementalDps => tops::elemental_dps(item).map(one)?,
        Printed::Defences => {
            let all = tops::defences(item);
            let texts = all.iter().map(|(name, p)| told(name, p.value, false));
            let share = all.iter().map(|(_, p)| p.share).sum();
            (share, texts.reduce(|a, b| format!("{a}·{b}"))?)
        }
    };
    Some(Amount {
        share,
        rolled: true,
        text,
    })
}

fn rolled(item: &Item, want: &Want) -> Option<Amount> {
    let counts = |m: &&Mod| m.is_explicit() || m.origin == ModOrigin::Implicit;
    let mut total = 0.0_f64;
    let mut rolled = false;
    for m in item.mods.iter().filter(counts) {
        for line in &m.lines {
            let times = line.stat.as_ref().and_then(|s| want.stats.get(s));
            let Some(times) = times.filter(|_| !line.values.is_empty()) else {
                continue;
            };
            let sum: f64 = line.values.iter().map(|v| v.value).sum();
            // "Adds 3 to 7" counts as its average.
            let value = sum / line.values.len() as f64 * times;
            total = if want.best {
                total.max(value)
            } else {
                total + value
            };
            rolled |= m.is_explicit();
        }
    }
    (total > 0.0).then(|| Amount {
        share: total,
        rolled,
        text: told(&want.label, total, want.percent),
    })
}

fn hit<'a>(want: &'a Want, amount: &Amount) -> Option<Hit<'a>> {
    // Something minor may come with the base.
    if amount.share < want.good || !(amount.rolled || want.minor) {
        return None;
    }
    let points = match want.great {
        _ if want.minor => 1,
        Some(great) if amount.share >= great => 4,
        _ => 2,
    };
    Some(Hit {
        want,
        points,
        text: amount.text.clone(),
    })
}

fn unknown_lines(item: &Item) -> usize {
    let lines = item.explicit_mods().flat_map(|m| &m.lines);
    lines.filter(|l| l.stat.is_none()).count() + super::loose_unknown(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use data_catalog::Catalog;

    #[test]
    fn the_data_only_names_what_exists() {
        for g in groups() {
            for need in &g.needs {
                assert!(g.wants.iter().any(|w| w.label == *need), "{need}");
            }
            for w in &g.wants {
                assert!(w.great.is_none_or(|great| great >= w.good), "{}", w.label);
                for stat in w.stats.keys() {
                    assert!(Catalog::embedded().stat(stat).is_some(), "{stat}");
                }
            }
        }
    }

    #[test]
    fn every_kind_of_equipment_is_listed_once() {
        use ItemClass::*;
        for class in [
            Ring,
            Amulet,
            Belt,
            Helmet,
            BodyArmour,
            Gloves,
            Boots,
            Shield,
            Buckler,
            Focus,
            Quiver,
            Bow,
            Crossbow,
            OneHandMace,
            TwoHandMace,
            OneHandSword,
            TwoHandSword,
            OneHandAxe,
            TwoHandAxe,
            Quarterstaff,
            Spear,
            Flail,
            Dagger,
            Claw,
            Talisman,
            Trap,
            Wand,
            Staff,
            Sceptre,
            Jewel,
        ] {
            let n = groups()
                .iter()
                .filter(|g| g.classes.contains(&class))
                .count();
            assert_eq!(n, 1, "{class:?}");
        }
    }
}
