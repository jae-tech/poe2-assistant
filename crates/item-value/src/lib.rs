//! What an item is worth on its own, without a character or a price.
//!
//! A modifier counts by how much some build wants it times where its number
//! stands among all its kind of item can roll, so a low roll of a wanted
//! modifier and a high roll of an unwanted one are both worth little.
//!
//! The weights are a hypothesis and not validated yet, so a result never
//! claims more than medium confidence and is withheld when the text does not
//! give enough to go on.

use data_catalog::pool::Pool;
use data_catalog::{BuildType, Catalog, tops};
use domain::{Item, ItemClass, Mod, ModOrigin, Rarity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

mod craft;
mod resale;
mod stash;
pub use craft::{Craft, Potential, craft};
pub use resale::{Demand, Pointed, Resale, resale};
pub use stash::{StashSearch, stash_searches};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Grade {
    A,
    B,
    C,
    D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    Low,
    Medium,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildMatch {
    pub id: String,
    pub label: String,
    /// 0 to 1.
    pub strength: f64,
}

/// The four parts of the score, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Components {
    pub quality: f64,
    pub effective: f64,
    pub synergy: f64,
    /// The weapon's damage or the armour's defences as printed. `None` for what
    /// shows neither; the other parts then make up the score.
    pub base: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "status")]
#[ts(export)]
pub enum ItemValueResult {
    #[serde(rename_all = "camelCase")]
    Scored {
        score: f64,
        grade: Grade,
        confidence: Confidence,
        components: Components,
        /// Build types that could use the item, best first.
        builds: Vec<BuildMatch>,
        strengths: Vec<String>,
        concerns: Vec<String>,
        rules_version: String,
    },
    /// Not enough to judge. The reason is shown instead of a number.
    Withheld { reason: String },
}

/// Affixes that would fill the "effective" part completely.
const FULL_EFFECTIVE: f64 = 2.5;
const FULL_SYNERGY: f64 = 2.0;
/// A number below this does not make a pair worth having.
const PAIRS_FROM: f64 = 0.35;
/// A modifier nobody wants still takes one of the six places.
const WASTED_PLACE: f64 = 0.3;
/// From here on a number is high for its kind of item.
const HIGH: f64 = 0.6;
/// From here on few others of its kind have as much.
const RARE: f64 = 0.85;
/// Above this share of unknown lines a score would be a guess.
const MAX_UNKNOWN_SHARE: f64 = 1.0 / 3.0;
const EFFECTIVE_WEIGHT: f64 = 0.5;

pub fn evaluate(item: &Item, catalog: &Catalog) -> ItemValueResult {
    let withheld = |reason: &str| ItemValueResult::Withheld {
        reason: reason.to_owned(),
    };
    if !item.identified {
        return withheld("미확인 아이템입니다.");
    }
    if item.class == ItemClass::Other {
        return withheld("아직 점수를 매길 수 없는 종류입니다.");
    }
    if item.class.is_flask() && item.rarity != Rarity::Unique {
        return withheld("플라스크와 호신부는 점수 없이 지금 것과 비교만 합니다.");
    }
    if item.class == ItemClass::Jewel && item.rarity != Rarity::Unique {
        return withheld("주얼은 점수 없이 내 빌드에 맞는지와 판매 가치만 봅니다.");
    }
    match item.rarity {
        Rarity::Rare => {}
        Rarity::Unique => return withheld("고유 아이템은 아직 점수를 매기지 않습니다."),
        _ => return withheld("희귀 장비만 점수를 매깁니다."),
    }

    let affixes: Vec<&Mod> = item.explicit_mods().collect();
    let lines = affixes.iter().flat_map(|m| &m.lines);
    let known = lines.clone().filter(|l| l.stat.is_some()).count();
    let unknown = lines.count() - known + loose_unknown(item);
    if known == 0 {
        return withheld("인식할 수 있는 옵션이 없습니다.");
    }
    if unknown as f64 / (known + unknown) as f64 > MAX_UNKNOWN_SHARE {
        return withheld("인식하지 못한 옵션이 많아 점수를 매기지 않았습니다.");
    }
    let judged: Vec<Judged> = affixes.iter().map(|m| Judged::new(item, m)).collect();
    let known = judged.iter().filter(|j| j.standing.is_some()).count();
    if known * 2 < affixes.len() {
        return withheld("복사한 정보에 옵션 등급과 범위가 없어 점수를 매기지 않았습니다.");
    }

    let rules = &catalog.rules;
    let stats: BTreeSet<&str> = judged
        .iter()
        .filter(|j| j.height() >= PAIRS_FROM)
        .flat_map(|j| &j.of.lines)
        .filter_map(|l| l.stat.as_deref())
        .collect();
    let mut builds: Vec<BuildMatch> = rules
        .build_types
        .iter()
        .map(|b| BuildMatch {
            id: b.id.clone(),
            label: b.label.clone(),
            strength: effective(&judged, Some(b), catalog),
        })
        .collect();
    builds.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    let best = rules.build_type(&builds[0].id);

    let synergies: Vec<&str> = rules
        .synergies
        .iter()
        .filter(|s| {
            s.all
                .iter()
                .all(|group| group.iter().any(|id| stats.contains(id.as_str())))
        })
        .map(|s| s.label.as_str())
        .collect();
    let components = Components {
        quality: quality(&judged, best, catalog),
        effective: builds[0].strength,
        synergy: (synergies.len() as f64 / FULL_SYNERGY).min(1.0),
        // The item level only says what can still be added: see `craft`.
        base: tops::performance(item),
    };
    let w = rules.component_weights;
    let parts = [
        (Some(components.quality), w.quality),
        (Some(components.effective), w.effective),
        (Some(components.synergy), w.synergy),
        (components.base, w.base),
    ];
    let parts = parts.iter().filter_map(|(part, w)| Some(((*part)?, w)));
    let (sum, whole) = parts.fold((0.0, 0.0), |(sum, whole), (part, w)| {
        (sum + part * w, whole + w)
    });
    let score = 100.0 * sum / whole;

    let baseline_only = effective(&judged, None, catalog);
    builds.retain(|b| b.strength >= 0.4 && b.strength > baseline_only);
    ItemValueResult::Scored {
        score,
        grade: grade(score),
        confidence: if unknown == 0 {
            Confidence::Medium
        } else {
            Confidence::Low
        },
        components,
        builds,
        strengths: strengths(&judged, best, &synergies, catalog),
        concerns: concerns(&judged, unknown, catalog),
        rules_version: rules.version.clone(),
    }
}

fn grade(score: f64) -> Grade {
    match score {
        s if s >= 75.0 => Grade::A,
        s if s >= 55.0 => Grade::B,
        s if s >= 35.0 => Grade::C,
        _ => Grade::D,
    }
}

/// Unplaced lines may be modifiers when the text had no modifier headers.
fn loose_unknown(item: &Item) -> usize {
    let headerless = item.mods.iter().any(|m| m.origin == ModOrigin::Unspecified);
    if headerless {
        item.unknown_lines.len()
    } else {
        0
    }
}

/// A modifier and where its number stands, from 0 to 1. `None` when neither
/// the game data nor the text says what it could have been.
struct Judged<'a> {
    of: &'a Mod,
    standing: Option<f64>,
}

impl<'a> Judged<'a> {
    fn new(item: &Item, of: &'a Mod) -> Self {
        let standing = Pool::embedded().standing(item, of);
        Self {
            of,
            standing: standing.or_else(|| printed_standing(of)),
        }
    }

    /// In the middle when nothing is known.
    fn height(&self) -> f64 {
        self.standing.unwrap_or(0.5)
    }

    /// What it does for the build.
    fn worth(&self, build: Option<&BuildType>, catalog: &Catalog) -> f64 {
        weight(self.of, build, catalog) * self.height()
    }
}

/// For modifiers that do not roll by themselves, such as desecrated ones. How
/// many tiers they have is not known, so only the best tier says something.
fn printed_standing(m: &Mod) -> Option<f64> {
    let rolls: Vec<f64> = m
        .lines
        .iter()
        .flat_map(|l| &l.values)
        .filter_map(|v| {
            let (min, max) = (v.min?, v.max?);
            (max > min).then(|| ((v.value - min) / (max - min)).clamp(0.0, 1.0))
        })
        .collect();
    let roll = (!rolls.is_empty()).then(|| rolls.iter().sum::<f64>() / rolls.len() as f64);
    match m.tier {
        Some(1) => Some(0.75 + 0.25 * roll.unwrap_or(0.5)),
        Some(_) => Some(0.5),
        None => roll,
    }
}

/// How high the modifiers are, each counted by how much the build wants it.
fn quality(affixes: &[Judged], build: Option<&BuildType>, catalog: &Catalog) -> f64 {
    let places = affixes.iter().map(|j| weight(j.of, build, catalog));
    let places: f64 = places.map(|w| w.max(WASTED_PLACE)).sum();
    let worth: f64 = affixes.iter().map(|j| j.worth(build, catalog)).sum();
    worth / places
}

fn weight(m: &Mod, build: Option<&BuildType>, catalog: &Catalog) -> f64 {
    m.lines
        .iter()
        .filter_map(|l| l.stat.as_deref())
        .map(|id| catalog.rules.weight(build, id))
        .fold(0.0, f64::max)
}

/// The most that any build wants it.
fn any_weight(m: &Mod, catalog: &Catalog) -> f64 {
    let builds = catalog.rules.build_types.iter();
    builds
        .map(|b| weight(m, Some(b), catalog))
        .fold(0.0, f64::max)
}

/// The modifiers near the top of their kind that some build wants, and the
/// fractured ones, the best first. They are a reason
/// to look twice before the item goes, whatever else it has.
pub fn rare_finds(item: &Item, catalog: &Catalog) -> Vec<String> {
    let all = item.explicit_mods();
    let finds = all
        .filter(|m| any_weight(m, catalog) >= EFFECTIVE_WEIGHT)
        .map(|m| Judged::new(item, m))
        .filter(|j| j.of.fractured || j.height() >= RARE);
    let mut finds: Vec<Judged> = finds.collect();
    finds.sort_by(|a, b| b.height().total_cmp(&a.height()));
    finds.iter().map(|j| names(j.of, catalog)).collect()
}

/// Where a unique's rolls stand in their ranges on average, from 0 to 1.
/// `None` when nothing on it varies. Its price is for an average one.
pub fn unique_roll(item: &Item) -> Option<f64> {
    if item.rarity != Rarity::Unique {
        return None;
    }
    let rolls: Vec<f64> = item
        .explicit_mods()
        .filter_map(|m| printed_standing(m).filter(|_| m.tier.is_none()))
        .collect();
    (!rolls.is_empty()).then(|| rolls.iter().sum::<f64>() / rolls.len() as f64)
}

fn effective(affixes: &[Judged], build: Option<&BuildType>, catalog: &Catalog) -> f64 {
    let sum: f64 = affixes.iter().map(|j| j.worth(build, catalog)).sum();
    (sum / FULL_EFFECTIVE).min(1.0)
}

fn names(m: &Mod, catalog: &Catalog) -> String {
    m.lines
        .iter()
        .filter_map(|l| catalog.stat(l.stat.as_deref()?))
        .map(|s| s.label.as_str())
        .collect::<Vec<_>>()
        .join("·")
}

fn strengths(
    affixes: &[Judged],
    build: Option<&BuildType>,
    synergies: &[&str],
    catalog: &Catalog,
) -> Vec<String> {
    let mut good: Vec<&Judged> = affixes
        .iter()
        .filter(|j| weight(j.of, build, catalog) >= EFFECTIVE_WEIGHT)
        .filter(|j| j.standing.is_some_and(|s| s >= HIGH))
        .collect();
    good.sort_by(|a, b| b.height().total_cmp(&a.height()));
    let lines = good.iter().map(|j| match j.of.tier {
        Some(t) => format!("{} {t}등급", names(j.of, catalog)),
        None => format!("{} 수치 높음", names(j.of, catalog)),
    });
    lines
        .chain(synergies.iter().map(|s| format!("시너지: {s}")))
        .collect()
}

fn concerns(affixes: &[Judged], unknown: usize, catalog: &Catalog) -> Vec<String> {
    let mut out = Vec::new();
    // Weak means weak for every build type, not just the best match.
    let weak: Vec<String> = affixes
        .iter()
        .map(|j| j.of)
        .filter(|m| m.lines.iter().any(|l| l.stat.is_some()))
        .filter(|m| any_weight(m, catalog) < 0.3)
        .map(|m| names(m, catalog))
        .collect();
    if !weak.is_empty() {
        out.push(format!("활용도가 낮은 옵션: {}", weak.join(", ")));
    }
    let low = affixes
        .iter()
        .filter(|j| j.standing.is_some_and(|s| s < 0.3))
        .count();
    if low > 0 {
        out.push(format!("수치가 낮은 옵션 {low}개"));
    }
    if unknown > 0 {
        out.push(format!("인식하지 못한 옵션 {unknown}개"));
    }
    out
}
