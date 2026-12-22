//! Compares an item with what the active character wears.
//!
//! Only entered numbers are used. Anything missing is listed in `missing`,
//! and no skill damage or final character DPS is ever worked out here.

use data_catalog::{BuildType, Catalog};
use domain::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Outlook {
    Better,
    /// Better overall, but a target would be missed.
    Mixed,
    Similar,
    Worse,
    /// The same text as the registered item.
    Same,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Wearable {
    Yes,
    No,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StatDelta {
    pub stat: String,
    pub label: String,
    pub percent: bool,
    pub before: f64,
    pub after: f64,
}

impl StatDelta {
    pub fn change(&self) -> f64 {
        self.after - self.before
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DpsChange {
    pub before: f64,
    pub after: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SlotComparison {
    pub slot: EquipSlot,
    pub slot_label: String,
    /// Titles of the registered items that would come off.
    pub replaces: Vec<String>,
    pub outlook: Outlook,
    /// Weighted sum of the changes. Only for ordering, never shown as a price.
    pub score: f64,
    pub deltas: Vec<StatDelta>,
    pub weapon_dps: Option<DpsChange>,
    pub warnings: Vec<String>,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildFitResult {
    pub wearable: Wearable,
    pub wear_notes: Vec<String>,
    pub build_label: Option<String>,
    /// Slots with a registered item come first, the best of them leading. Empty when the item cannot be equipped at all.
    pub slots: Vec<SlotComparison>,
}

/// A summed change of about half a good modifier.
const NOTICEABLE: f64 = 0.4;
/// How many good modifiers a doubled weapon DPS is worth.
const DPS_WEIGHT: f64 = 4.0;

pub fn evaluate(
    candidate: &Item,
    profile: Option<&Profile>,
    equipment: &Equipment,
    catalog: &Catalog,
) -> BuildFitResult {
    let build = profile
        .and_then(|p| p.build_type.as_deref())
        .and_then(|id| catalog.rules.build_type(id));
    let stats = profile.map(|p| p.stats.clone()).unwrap_or_default();

    let mut slots: Vec<SlotComparison> = candidate
        .class
        .slots()
        .iter()
        .map(|&slot| compare(candidate, slot, profile, build, equipment, catalog))
        .collect();
    let registered = |s: &SlotComparison| equipment.contains_key(&s.slot);
    slots.sort_by(|a, b| {
        registered(b)
            .cmp(&registered(a))
            .then(rank(b).total_cmp(&rank(a)))
    });

    let taken_off = slots
        .first()
        .map(|s| taken_off(candidate, s.slot, equipment).0)
        .unwrap_or_default();
    let (wearable, wear_notes) = check_wear(candidate, &stats, &taken_off, catalog);
    BuildFitResult {
        wearable,
        wear_notes,
        build_label: build.map(|b| b.label.clone()),
        slots,
    }
}

/// The registered copy of the same item leads, then the slot that gains the most.
fn rank(s: &SlotComparison) -> f64 {
    if s.outlook == Outlook::Same {
        f64::INFINITY
    } else {
        s.score
    }
}

/// What has to come off, with a note when it is more than the slot itself.
fn taken_off<'a>(
    candidate: &Item,
    slot: EquipSlot,
    equipment: &'a Equipment,
) -> (Vec<&'a Item>, Option<String>) {
    let mut off: Vec<&Item> = equipment.get(&slot).into_iter().collect();
    let other = match slot {
        EquipSlot::MainHand => equipment.get(&EquipSlot::OffHand),
        EquipSlot::OffHand => equipment.get(&EquipSlot::MainHand),
        _ => None,
    };
    let Some(other) = other else {
        return (off, None);
    };
    let (weapon, off_hand) = if slot == EquipSlot::MainHand {
        (candidate, other)
    } else {
        (other, candidate)
    };
    let fits = if off_hand.class == ItemClass::Quiver {
        weapon.class == ItemClass::Bow
    } else {
        !weapon.class.is_two_handed()
    };
    if fits {
        return (off, None);
    }
    off.push(other);
    let why = if off_hand.class == ItemClass::Quiver {
        "화살통은 활과만 낄 수 있어"
    } else {
        "양손 무기라서"
    };
    let note = format!(
        "{why} {} 장비도 빼야 합니다. 패시브에 따라 예외가 있을 수 있습니다.",
        other.title()
    );
    (off, Some(note))
}

/// Everything wearing the item adds, printed defences included.
fn contribution(item: &Item, catalog: &Catalog) -> BTreeMap<String, f64> {
    let mut out = catalog.totals(item);
    let p = &item.properties;
    for (id, value) in [
        ("armour", p.armour),
        ("evasion", p.evasion),
        ("energy_shield", p.energy_shield),
    ] {
        if let Some(v) = value {
            *out.entry(id.to_owned()).or_default() += v;
        }
    }
    // A printed spirit number already contains the item's own spirit line.
    if let Some(v) = p.spirit {
        out.insert("spirit".to_owned(), v);
    }
    out
}

fn sum(items: &[&Item], catalog: &Catalog) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for item in items {
        for (id, v) in contribution(item, catalog) {
            *out.entry(id).or_default() += v;
        }
    }
    out
}

fn compare(
    candidate: &Item,
    slot: EquipSlot,
    profile: Option<&Profile>,
    build: Option<&BuildType>,
    equipment: &Equipment,
    catalog: &Catalog,
) -> SlotComparison {
    let (off, hand_note) = taken_off(candidate, slot, equipment);
    let before = sum(&off, catalog);
    let after = contribution(candidate, catalog);

    let mut deltas: Vec<StatDelta> = catalog
        .stats()
        .iter()
        .filter_map(|def| {
            let b = before.get(&def.id).copied().unwrap_or(0.0);
            let a = after.get(&def.id).copied().unwrap_or(0.0);
            (a != b).then(|| StatDelta {
                stat: def.id.clone(),
                label: def.label.clone(),
                percent: def.percent,
                before: b,
                after: a,
            })
        })
        .collect();
    let impact = |d: &StatDelta| {
        let scale = catalog.stat(&d.stat).map_or(1.0, |s| s.scale);
        catalog.rules.weight(build, &d.stat) * d.change() / scale
    };
    let mut score: f64 = deltas.iter().map(impact).sum();
    deltas.sort_by(|a, b| impact(b).abs().total_cmp(&impact(a).abs()));

    let worn = equipment.get(&slot);
    let weapon_dps = worn.and_then(|w| {
        (w.class.is_attack_weapon() && candidate.class.is_attack_weapon())
            .then_some(())
            .and_then(|()| {
                Some(DpsChange {
                    before: w.properties.weapon_dps()?,
                    after: candidate.properties.weapon_dps()?,
                })
            })
    });
    let attacks = !build.is_some_and(|b| matches!(b.id.as_str(), "spell" | "minion"));
    if let (Some(d), true) = (&weapon_dps, attacks) {
        score += DPS_WEIGHT * (d.after / d.before - 1.0);
    }

    let mut warnings: Vec<String> = hand_note.into_iter().collect();
    let mut missing = Vec::new();
    let change =
        |id: &str| after.get(id).copied().unwrap_or(0.0) - before.get(id).copied().unwrap_or(0.0);
    let mut target_missed = false;
    if let Some(p) = profile {
        target_missed = check_targets(p, &change, &mut warnings, &mut missing);
        check_other_gear(p, &off, equipment, &change, &mut warnings);
        if p.build_type.is_none() {
            missing.push("빌드 유형".to_owned());
        }
    } else {
        missing.push("캐릭터".to_owned());
    }
    if worn.is_none() {
        missing.push(format!("착용 중인 {}", slot.label_ko()));
    }
    let different_weapon = worn.is_some_and(|w| w.class.is_weapon() && w.class != candidate.class);
    if different_weapon {
        warnings.push("무기 종류가 달라 쓰던 스킬을 못 쓸 수 있습니다.".to_owned());
    }
    let unique =
        candidate.rarity == Rarity::Unique || off.iter().any(|i| i.rarity == Rarity::Unique);
    if unique {
        warnings.push("고유 아이템의 특수 효과는 계산하지 않았습니다.".to_owned());
    }

    let outlook = if worn.is_some_and(|w| w.raw.trim() == candidate.raw.trim()) {
        Outlook::Same
    } else if worn.is_none() || unique || different_weapon || !candidate.identified {
        Outlook::Unknown
    } else if score >= NOTICEABLE && target_missed {
        Outlook::Mixed
    } else if score >= NOTICEABLE {
        Outlook::Better
    } else if score <= -NOTICEABLE {
        Outlook::Worse
    } else {
        Outlook::Similar
    };
    SlotComparison {
        slot,
        slot_label: slot.label_ko().to_owned(),
        replaces: off.iter().map(|i| i.title().to_owned()).collect(),
        outlook,
        score,
        deltas,
        weapon_dps,
        warnings,
        missing,
    }
}

/// Resistance targets and reserved spirit. Returns whether one is missed
/// because of this swap.
fn check_targets(
    p: &Profile,
    change: &impl Fn(&str) -> f64,
    warnings: &mut Vec<String>,
    missing: &mut Vec<String>,
) -> bool {
    let (s, t) = (&p.stats, &p.targets);
    let mut missed = false;
    for (id, label, now, target) in [
        (
            "fire_resistance",
            "화염 저항",
            s.fire_resistance,
            t.fire_resistance,
        ),
        (
            "cold_resistance",
            "냉기 저항",
            s.cold_resistance,
            t.cold_resistance,
        ),
        (
            "lightning_resistance",
            "번개 저항",
            s.lightning_resistance,
            t.lightning_resistance,
        ),
        (
            "chaos_resistance",
            "카오스 저항",
            s.chaos_resistance,
            t.chaos_resistance,
        ),
    ] {
        let delta = change(id);
        let (Some(target), true) = (target, delta < 0.0) else {
            continue;
        };
        let Some(now) = now else {
            missing.push(format!("현재 {label}"));
            continue;
        };
        let after = f64::from(now) + delta;
        if after < f64::from(target) {
            missed = true;
            warnings.push(format!("{label} {now}% → {after:.0}%, 목표 {target}% 미달"));
        }
    }
    let spirit = change("spirit");
    if spirit < 0.0 {
        match (s.spirit, s.spirit_reserved) {
            (Some(total), Some(reserved)) => {
                let after = f64::from(total) + spirit;
                if after < f64::from(reserved) {
                    missed = true;
                    warnings.push(format!(
                        "정신력 {total} → {after:.0}, 점유 {reserved}보다 적어 일부 스킬이 꺼집니다"
                    ));
                }
            }
            _ => missing.push("정신력과 점유량".to_owned()),
        }
    }
    missed
}

/// Losing an attribute can make another worn item unusable.
fn check_other_gear(
    p: &Profile,
    off: &[&Item],
    equipment: &Equipment,
    change: &impl Fn(&str) -> f64,
    warnings: &mut Vec<String>,
) {
    let staying = || {
        equipment
            .values()
            .filter(|i| !off.iter().any(|o| std::ptr::eq(*o, *i)))
    };
    for (id, label, now, need) in attributes(&p.stats) {
        let (Some(now), true) = (now, change(id) < 0.0) else {
            continue;
        };
        let after = f64::from(now) + change(id);
        for item in staying() {
            if let Some(r) = need(&item.requirements)
                && after < f64::from(r.value)
                && now >= r.value
            {
                warnings.push(format!(
                    "{label} {now} → {after:.0}, {}에 필요한 {}보다 적습니다",
                    item.title(),
                    r.value
                ));
            }
        }
    }
}

type Need = fn(&Requirements) -> Option<Requirement>;

fn attributes(s: &CharacterStats) -> [(&'static str, &'static str, Option<u32>, Need); 3] {
    [
        ("strength", "힘", s.strength, |r| r.strength),
        ("dexterity", "민첩", s.dexterity, |r| r.dexterity),
        ("intelligence", "지능", s.intelligence, |r| r.intelligence),
    ]
}

/// Entered numbers win. Without them the game's own "(unmet)" mark is used.
/// An item never helps with its own requirement.
fn check_wear(
    item: &Item,
    stats: &CharacterStats,
    off: &[&Item],
    catalog: &Catalog,
) -> (Wearable, Vec<String>) {
    if item.class.slots().is_empty() {
        return (
            Wearable::Unknown,
            vec!["착용하는 아이템이 아닙니다.".to_owned()],
        );
    }
    let lost = sum(off, catalog);
    let level = (None, "레벨", stats.level, item.requirements.level);
    let rest = attributes(stats)
        .map(|(id, label, now, need)| (Some(id), label, now, need(&item.requirements)));
    let mut short = Vec::new();
    let mut from_text = false;
    for (id, label, now, need) in std::iter::once(level).chain(rest) {
        let Some(need) = need else { continue };
        match now {
            Some(now) => {
                let gone = id.and_then(|id| lost.get(id)).copied().unwrap_or(0.0);
                let left = f64::from(now) - gone;
                if left < f64::from(need.value) {
                    short.push(format!("{label} {} 필요 (교체 후 {left:.0})", need.value));
                }
            }
            None => {
                from_text = true;
                if need.unmet {
                    short.push(format!("{label} {} 필요 (복사할 때 부족)", need.value));
                }
            }
        }
    }
    if !short.is_empty() {
        return (Wearable::No, short);
    }
    let note = "입력하지 않은 능력치는 복사한 글의 부족 표시로 판단했습니다.";
    (
        Wearable::Yes,
        if from_text {
            vec![note.to_owned()]
        } else {
            Vec::new()
        },
    )
}
