//! Picks what the character should change next to follow the build file.
//!
//! Worn items are known, so they are judged, and so are passives when the
//! game's log has all of them. Otherwise, and for gems always, the player says
//! up to which level they are done, and only what the build file changes after
//! that is brought up.
//!
//! The weights are a starting hypothesis and only order the list. They are
//! never shown.

mod passives;

use build_file::{BuildPassive, BuildSkill, SlotGuide, guide_at, want};
use data_catalog::Catalog;
use domain::{EquipSlot, Equipment, Item, Profile, Rarity};
pub use passives::{Compared, Taken, compare};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StepKind {
    Gear,
    Resistance,
    Gems,
    Passives,
    Rewards,
    Trial,
    Endgame,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Step {
    pub kind: StepKind,
    pub text: String,
    /// Why, or what exactly. One line each.
    pub details: Vec<String>,
    #[serde(skip)]
    #[ts(skip)]
    pub urgency: f64,
}

/// The level up to which the player says to have followed the build file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Confirmed {
    pub gems: Option<u32>,
    pub passives: Option<u32>,
}

pub struct Situation<'a> {
    pub level: u32,
    pub profile: &'a Profile,
    pub equipment: &'a Equipment,
    pub guides: &'a [SlotGuide],
    pub skills: &'a [BuildSkill],
    pub passives: &'a [BuildPassive],
    pub confirmed: Confirmed,
    /// `None` when the game's log does not have them all.
    pub taken: Option<TakenPassives<'a>>,
}

pub struct TakenPassives<'a> {
    pub ids: &'a BTreeSet<String>,
    /// Points that are known to be left, at least.
    pub unspent: u32,
    /// Passives beyond the points there were.
    pub surplus: u32,
    /// What to call a passive.
    pub name: &'a dyn Fn(&str) -> String,
}

const MAX_STEPS: usize = 3;
/// Gear below this is good enough to leave alone.
const WORTH_CHANGING: f64 = 0.35;
/// One item cannot have everything a note lists, so only the first few count.
const JUDGED_WANTS: usize = 4;
const WANT_WEIGHTS: [f64; JUDGED_WANTS] = [1.0, 0.6, 0.4, 0.3];
/// An item made for so many levels below the character is still fine.
const FRESH_LEVELS: f64 = 5.0;
/// So many levels after that it is completely outdated.
const OUTDATED_LEVELS: f64 = 30.0;
/// Bases hardly improve above this level.
const LAST_BASE_LEVEL: u32 = 75;
/// A resistance this far below its target is as urgent as it gets.
const WIDE_RESISTANCE_GAP: f64 = 40.0;

/// The most urgent first, three at most. `others` come from outside the build
/// file and compete for the same places.
pub fn steps(s: &Situation, catalog: &Catalog, others: Vec<Step>) -> Vec<Step> {
    let mut all: Vec<Step> = EquipSlot::ALL
        .into_iter()
        .filter_map(|slot| worn_item(s, slot, catalog))
        .chain(empty_slots(s))
        .chain(resistances(s, catalog))
        .chain(gems(s))
        .chain(match &s.taken {
            Some(taken) => known_passives(s, taken),
            None => passives(s),
        })
        .chain(others)
        .collect();
    // Stable, so equal ones keep the order above.
    all.sort_by(|a, b| b.urgency.total_cmp(&a.urgency));
    all.truncate(MAX_STEPS);
    all
}

fn slot_weight(slot: EquipSlot) -> f64 {
    match slot {
        EquipSlot::MainHand => 1.4,
        EquipSlot::RingLeft | EquipSlot::RingRight => 0.8,
        _ => 1.0,
    }
}

fn has(item: &Item, stat: &str, catalog: &Catalog) -> bool {
    let p = &item.properties;
    let printed = match stat {
        "armour" => p.armour,
        "evasion" => p.evasion,
        "energy_shield" => p.energy_shield,
        "spirit" => p.spirit,
        _ => None,
    };
    // Lines that only change the item's own numbers count here as well.
    let mut lines = item.mods.iter().flat_map(|m| &m.lines);
    printed.is_some_and(|v| v > 0.0)
        || lines.any(|l| {
            let positive = l.values.iter().all(|v| v.value > 0.0);
            let def = l.stat.as_deref().and_then(|id| catalog.stat(id));
            positive && def.is_some_and(|d| d.id == stat || d.grants.iter().any(|g| g == stat))
        })
}

fn labels(wants: &[String]) -> String {
    let labels = wants.iter().filter_map(|id| want(id)).map(|w| w.label);
    labels.collect::<Vec<_>>().join(", ")
}

fn worn_item(s: &Situation, slot: EquipSlot, catalog: &Catalog) -> Option<Step> {
    let item = s.equipment.get(&slot)?;
    let guide = guide_at(s.guides, slot, s.level)?;
    let unique = item.rarity == Rarity::Unique;
    if unique && item.name.as_ref().is_some_and(|n| guide.note.contains(n)) {
        return None;
    }

    let mut details = Vec::new();
    let mut outdated = 0.0;
    if let Some(made_for) = item.requirements.level.map(|r| r.value) {
        let behind = f64::from(s.level.min(LAST_BASE_LEVEL)) - f64::from(made_for);
        outdated = ((behind - FRESH_LEVELS) / OUTDATED_LEVELS).clamp(0.0, 1.0);
        if outdated > 0.0 {
            details.push(format!("{made_for}레벨부터 착용할 수 있는 장비입니다."));
        }
    }

    let mut lacking = 0.0;
    if unique {
        // Its worth lies in effects that no list of wants describes.
        details.push("고유 아이템의 특수 효과는 고려하지 않았습니다.".to_owned());
    } else {
        let judged = guide.wants.iter().take(JUDGED_WANTS).zip(WANT_WEIGHTS);
        let (mut missing, mut total) = (Vec::new(), 0.0);
        for (id, weight) in judged {
            let Some(w) = want(id) else { continue };
            total += weight;
            if !w.stats.iter().any(|stat| has(item, stat, catalog)) {
                missing.push(id.clone());
                lacking += weight;
            }
        }
        if !missing.is_empty() {
            lacking /= total;
            details.push(format!("없는 추천 옵션: {}", labels(&missing)));
            let unread = item.explicit_mods().flat_map(|m| &m.lines);
            if unread.filter(|l| l.stat.is_none()).count() > 0 {
                details.push("인식하지 못한 옵션이 있어 직접 확인해 보세요.".to_owned());
            }
        }
    }

    let urgency = slot_weight(slot) * (0.6 * lacking + 0.5 * outdated);
    (urgency >= WORTH_CHANGING).then(|| Step {
        kind: StepKind::Gear,
        text: format!("{} 교체: {}", slot.label_ko(), item.title()),
        details,
        urgency,
    })
}

/// Slots the build file describes and nothing is registered for.
fn empty_slots(s: &Situation) -> Option<Step> {
    let filled = s
        .equipment
        .get(&EquipSlot::MainHand)
        .is_some_and(|i| i.class.fills_off_hand());
    let empty: Vec<EquipSlot> = EquipSlot::ALL
        .into_iter()
        .filter(|slot| !s.equipment.contains_key(slot))
        .filter(|slot| !(filled && *slot == EquipSlot::OffHand))
        .filter(|slot| guide_at(s.guides, *slot, s.level).is_some())
        .collect();
    let most = empty.iter().map(|slot| slot_weight(*slot));
    let urgency = 1.2 * most.reduce(f64::max)?;
    let names: Vec<_> = empty.iter().map(|slot| slot.label_ko()).collect();
    let mut details = vec!["이미 착용 중이라면 앱에 등록하세요.".to_owned()];
    if let [slot] = empty[..]
        && let Some(guide) = guide_at(s.guides, slot, s.level)
        && !guide.wants.is_empty()
    {
        details.insert(0, format!("추천 옵션: {}", labels(&guide.wants)));
    }
    Some(Step {
        kind: StepKind::Gear,
        text: format!("빈 부위 채우기: {}", names.join(", ")),
        details,
        urgency,
    })
}

fn resistances(s: &Situation, catalog: &Catalog) -> Option<Step> {
    let (now, target) = (&s.profile.stats, &s.profile.targets);
    let mut short: Vec<(&str, &str, i32)> = [
        (
            "fire_resistance",
            "화염",
            now.fire_resistance,
            target.fire_resistance,
        ),
        (
            "cold_resistance",
            "냉기",
            now.cold_resistance,
            target.cold_resistance,
        ),
        (
            "lightning_resistance",
            "번개",
            now.lightning_resistance,
            target.lightning_resistance,
        ),
        (
            "chaos_resistance",
            "카오스",
            now.chaos_resistance,
            target.chaos_resistance,
        ),
    ]
    .into_iter()
    .filter_map(|(id, label, now, target)| Some((id, label, target? - now?)))
    .filter(|(.., gap)| *gap > 0)
    .collect();
    short.sort_by_key(|(.., gap)| std::cmp::Reverse(*gap));
    let (widest, label, gap) = *short.first()?;

    let without: Vec<_> = s
        .equipment
        .iter()
        .filter(|(slot, item)| {
            let guide = guide_at(s.guides, **slot, s.level);
            let wanted = guide.is_some_and(|g| {
                let mut wants = g.wants.iter().filter_map(|id| want(id));
                wants.any(|w| w.stats.contains(&widest))
            });
            wanted && !has(item, widest, catalog)
        })
        .map(|(slot, _)| slot.label_ko())
        .collect();
    let gaps: Vec<_> = short
        .iter()
        .map(|(_, label, gap)| format!("{label} {gap}%"))
        .collect();
    let mut details = vec![format!("목표까지 부족한 저항: {}", gaps.join(", "))];
    if !without.is_empty() {
        details.push(format!("{label} 저항이 없는 장비: {}", without.join(", ")));
    }
    Some(Step {
        kind: StepKind::Resistance,
        text: format!("{label} 저항 올리기"),
        details,
        urgency: 1.2 * (f64::from(gap) / WIDE_RESISTANCE_GAP).min(1.0),
    })
}

/// What differs in one skill between two levels.
struct Change {
    text: String,
    whole_skill: bool,
}

/// The gem changes from level `from` to level `to`, in the file's order.
fn gem_changes(skills: &[BuildSkill], from: u32, to: u32) -> Vec<Change> {
    let used = |s: &BuildSkill, level: u32| -> Option<Vec<String>> {
        let supports = s.supports.iter().filter(|g| g.used_at(level));
        s.gem
            .used_at(level)
            .then(|| supports.map(|g| g.name.clone()).collect())
    };
    let missing_in = |all: &[String], other: &[String]| {
        let left = all.iter().filter(|name| !other.contains(name));
        left.cloned().collect::<Vec<_>>().join(", ")
    };
    skills
        .iter()
        .filter_map(|s| {
            let name = &s.gem.name;
            let (text, whole_skill) = match (used(s, from), used(s, to)) {
                (None, None) => return None,
                (Some(_), None) => (format!("{name} 빼기"), true),
                (None, Some(new)) if new.is_empty() => (format!("{name} 장착"), true),
                (None, Some(new)) => (format!("{name} 장착, 보조 젬: {}", new.join(", ")), true),
                (Some(old), Some(new)) => {
                    let parts = [
                        (missing_in(&new, &old), "추가"),
                        (missing_in(&old, &new), "빼기"),
                    ];
                    let parts: Vec<_> = parts
                        .iter()
                        .filter(|(names, _)| !names.is_empty())
                        .map(|(names, what)| format!("{names} {what}"))
                        .collect();
                    if parts.is_empty() {
                        return None;
                    }
                    (format!("{name}: {}", parts.join(", ")), false)
                }
            };
            Some(Change { text, whole_skill })
        })
        .collect()
}

fn gems(s: &Situation) -> Option<Step> {
    if let Some(done) = s.confirmed.gems {
        let changes = gem_changes(s.skills, done, s.level);
        let whole = changes.iter().any(|c| c.whole_skill);
        return (!changes.is_empty()).then(|| Step {
            kind: StepKind::Gems,
            text: "스킬과 보조 젬 바꾸기".to_owned(),
            details: changes.into_iter().map(|c| c.text).collect(),
            urgency: if whole { 1.1 } else { 0.8 },
        });
    }
    if !s.skills.iter().any(|skill| skill.gem.used_at(s.level)) {
        return None;
    }
    // Nothing is known about the gems yet, so name what changed last.
    let bounds: BTreeSet<u32> = s
        .skills
        .iter()
        .flat_map(|skill| std::iter::once(&skill.gem).chain(&skill.supports))
        .flat_map(|g| [g.min_level, g.max_level.saturating_add(1)])
        .filter(|n| (2..=s.level).contains(n))
        .collect();
    let latest = bounds.into_iter().rev().find_map(|n| {
        let changes = gem_changes(s.skills, n - 1, n);
        (!changes.is_empty()).then_some((n, changes))
    });
    let mut details = Vec::new();
    if let Some((n, changes)) = latest {
        details.push(format!("가장 최근 변경은 {n}레벨입니다."));
        details.extend(changes.into_iter().map(|c| c.text));
    }
    Some(Step {
        kind: StepKind::Gems,
        text: "스킬과 보조 젬이 빌드 파일과 같은지 확인".to_owned(),
        details,
        urgency: 0.8,
    })
}

/// "패시브 3개, 전직 패시브 2개", or `None` for none at all.
fn counted(passives: &[&BuildPassive]) -> Option<String> {
    let ascendancy = passives.iter().filter(|p| p.ascendancy).count();
    let parts = [
        (passives.len() - ascendancy, "패시브"),
        (ascendancy, "전직 패시브"),
    ];
    let parts: Vec<_> = parts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{what} {n}개"))
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn passives(s: &Situation) -> Option<Step> {
    let used_at = |level: u32| {
        let used = s.passives.iter().filter(move |p| p.used_at(level));
        used.collect::<Vec<_>>()
    };
    let all = used_at(s.level);
    let total = format!("빌드 파일 기준 {}레벨까지 {}", s.level, counted(&all)?);
    let Some(done) = s.confirmed.passives else {
        return Some(Step {
            kind: StepKind::Passives,
            text: "찍은 패시브가 빌드 파일과 같은지 확인".to_owned(),
            details: vec![total],
            urgency: 0.7,
        });
    };
    let new: Vec<_> = all.into_iter().filter(|p| !p.used_at(done)).collect();
    let text = format!("{} 찍기", counted(&new)?);
    let mut details = vec![total];
    if new.iter().any(|p| p.ascendancy) {
        details.push("전직 패시브는 전직 시험을 마쳐야 찍을 수 있습니다.".to_owned());
    }
    Some(Step {
        kind: StepKind::Passives,
        text,
        details,
        urgency: (0.4 + 0.1 * new.len() as f64).min(1.0),
    })
}

const NAMED: usize = 5;

/// "힘 2개, 양손 피해"
fn named(passives: &[&BuildPassive], name: &dyn Fn(&str) -> String) -> String {
    let mut names: Vec<(String, usize)> = Vec::new();
    for p in passives {
        let name = name(&p.id);
        match names.iter_mut().find(|(n, _)| *n == name) {
            Some((_, count)) => *count += 1,
            None => names.push((name, 1)),
        }
    }
    let names: Vec<_> = names
        .into_iter()
        .map(|(name, count)| match count {
            1 => name,
            _ => format!("{name} {count}개"),
        })
        .collect();
    names.join(", ")
}

fn known_passives(s: &Situation, taken: &TakenPassives) -> Option<Step> {
    let compared = compare(s.passives, taken.ids, s.level, taken.surplus);
    let unspent = taken.unspent as usize;
    let missing = &compared.missing;
    let mut details = Vec::new();
    let (text, count) = if !missing.is_empty() {
        let shown = &missing[..missing.len().min(NAMED)];
        let more = match missing.len() - shown.len() {
            0 => String::new(),
            n => format!(" 외 {n}개"),
        };
        details.push(format!("{}{more}", named(shown, taken.name)));
        if unspent > 0 {
            details.push(format!("쓰지 않은 포인트가 {unspent}점 있는 것 같습니다."));
        } else {
            let astray = missing.len();
            details.push(format!("대신 빌드에 없는 패시브를 {astray}개 찍었습니다."));
        }
        let text = format!("빠뜨린 패시브 {}개 확인", missing.len());
        (text, missing.len())
    } else {
        // Ascendancy points come from elsewhere.
        let next = compared.next.iter().filter(|p| !p.ascendancy);
        let next: Vec<_> = next.copied().take(unspent.min(NAMED)).collect();
        if next.is_empty() {
            return None;
        }
        details.push(format!("다음 추천: {}", named(&next, taken.name)));
        (format!("패시브 포인트 {unspent}점 쓰기"), unspent)
    };
    Some(Step {
        kind: StepKind::Passives,
        text,
        details,
        urgency: (0.4 + 0.1 * count as f64).min(1.0),
    })
}
