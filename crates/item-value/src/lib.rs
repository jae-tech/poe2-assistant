//! What an item is worth on its own, without a character or a price.
//!
//! The weights are the plan's starting hypothesis (30/30/25/15) and are not
//! validated yet, so a result never claims more than medium confidence and is
//! withheld when the text does not give enough to go on.

use data_catalog::{BuildType, Catalog};
use domain::{Item, ItemClass, Mod, ModOrigin, Rarity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

mod resale;
mod stash;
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
    pub base: f64,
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
const FULL_EFFECTIVE: f64 = 4.0;
const FULL_SYNERGY: f64 = 2.0;
/// The highest useful item level for modifier tiers.
const FULL_ITEM_LEVEL: f64 = 82.0;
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
    let qualities: Vec<f64> = affixes.iter().filter_map(|m| quality(m)).collect();
    if qualities.len() * 2 < affixes.len() {
        return withheld("복사한 정보에 옵션 등급과 범위가 없어 점수를 매기지 않았습니다.");
    }

    let rules = &catalog.rules;
    let stats: BTreeSet<&str> = affixes
        .iter()
        .flat_map(|m| &m.lines)
        .filter_map(|l| l.stat.as_deref())
        .collect();
    let mut builds: Vec<BuildMatch> = rules
        .build_types
        .iter()
        .map(|b| BuildMatch {
            id: b.id.clone(),
            label: b.label.clone(),
            strength: effective(&affixes, Some(b), catalog),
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
        quality: qualities.iter().sum::<f64>() / qualities.len() as f64,
        effective: builds[0].strength,
        synergy: (synergies.len() as f64 / FULL_SYNERGY).min(1.0),
        base: item
            .item_level
            .map_or(0.5, |l| (f64::from(l) / FULL_ITEM_LEVEL).min(1.0)),
    };
    let w = rules.component_weights;
    let score = 100.0
        * (components.quality * w.quality
            + components.effective * w.effective
            + components.synergy * w.synergy
            + components.base * w.base);

    let baseline_only = effective(&affixes, None, catalog);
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
        strengths: strengths(&affixes, best, &synergies, catalog),
        concerns: concerns(&affixes, unknown, catalog),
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

/// Tier first, position inside the roll range second. Tier 1 is the best;
/// how many tiers a modifier has is not known, so ten is assumed.
fn quality(m: &Mod) -> Option<f64> {
    let tier = m
        .tier
        .map(|t| (1.0 - f64::from(t.saturating_sub(1)) / 9.0).max(0.0));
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
    match (tier, roll) {
        (Some(t), Some(r)) => Some(0.75 * t + 0.25 * r),
        (t, r) => t.or(r),
    }
}

fn weight(m: &Mod, build: Option<&BuildType>, catalog: &Catalog) -> f64 {
    m.lines
        .iter()
        .filter_map(|l| l.stat.as_deref())
        .map(|id| catalog.rules.weight(build, id))
        .fold(0.0, f64::max)
}

fn effective(affixes: &[&Mod], build: Option<&BuildType>, catalog: &Catalog) -> f64 {
    let sum: f64 = affixes.iter().map(|m| weight(m, build, catalog)).sum();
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
    affixes: &[&Mod],
    build: Option<&BuildType>,
    synergies: &[&str],
    catalog: &Catalog,
) -> Vec<String> {
    let mut good: Vec<(&&Mod, f64)> = affixes
        .iter()
        .filter(|m| weight(m, build, catalog) >= EFFECTIVE_WEIGHT)
        .filter_map(|m| Some((m, quality(m)?)))
        .filter(|(_, q)| *q >= 0.6)
        .collect();
    good.sort_by(|a, b| b.1.total_cmp(&a.1));
    let lines = good.iter().map(|(m, _)| match m.tier {
        Some(t) => format!("{} {t}등급", names(m, catalog)),
        None => format!("{} 수치 높음", names(m, catalog)),
    });
    lines
        .chain(synergies.iter().map(|s| format!("시너지: {s}")))
        .collect()
}

fn concerns(affixes: &[&Mod], unknown: usize, catalog: &Catalog) -> Vec<String> {
    let mut out = Vec::new();
    // Weak means weak for every build type, not just the best match.
    let any_build = |m: &Mod| {
        let builds = catalog.rules.build_types.iter();
        builds
            .map(|b| weight(m, Some(b), catalog))
            .fold(0.0, f64::max)
    };
    let weak: Vec<String> = affixes
        .iter()
        .filter(|m| m.lines.iter().any(|l| l.stat.is_some()))
        .filter(|m| any_build(m) < 0.3)
        // No build needs it, yet players look for it: see `resale`.
        .filter(|m| {
            !m.lines
                .iter()
                .any(|l| l.stat.as_deref() == Some("item_rarity"))
        })
        .map(|m| names(m, catalog))
        .collect();
    if !weak.is_empty() {
        out.push(format!("활용도가 낮은 옵션: {}", weak.join(", ")));
    }
    let low = affixes
        .iter()
        .filter(|m| quality(m).is_some_and(|q| q < 0.4))
        .count();
    if low > 0 {
        out.push(format!("등급이 낮은 옵션 {low}개"));
    }
    if unknown > 0 {
        out.push(format!("인식하지 못한 옵션 {unknown}개"));
    }
    out
}
