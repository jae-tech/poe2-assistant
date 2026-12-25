//! Compares an item with what the active character wears.
//!
//! Only entered numbers are used. Anything missing is listed in `missing`.
//! Skill damage is never worked out here; it comes from outside through
//! [`Guide`] when the player has imported a build file.

mod flask;
mod jewel;

use data_catalog::{BuildType, Catalog};
use domain::*;
pub use jewel::{JewelFit, JewelLine, JewelUse};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Outlook {
    Better,
    /// Better overall, but further from the targets.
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
    /// Whether this build gains or loses by it.
    pub matters: bool,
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

/// Damage per second of one skill of the imported build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillDamage {
    pub skill: String,
    /// Against a pinnacle boss instead of an ordinary enemy.
    pub boss: bool,
    pub before: f64,
    pub after: f64,
}

impl SkillDamage {
    /// 0.1 is ten percent more. `None` when there was no damage before.
    pub fn change(&self) -> Option<f64> {
        (self.before > 0.0).then(|| self.after / self.before - 1.0)
    }
}

/// What the imported build file says about one slot.
#[derive(Debug, Clone, Default)]
pub struct SlotGuidance {
    /// Each want as its label and catalog stats, the most wanted first.
    pub wants: Vec<(String, Vec<String>)>,
    pub note: String,
    /// Empty when nothing could be calculated.
    pub damage: Vec<SkillDamage>,
    /// Lines of the new item the damage leaves out.
    pub ignored: Vec<String>,
    /// The same for the worn item.
    pub ignored_worn: Vec<String>,
    /// Why there is no calculated damage.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Guide {
    pub build_name: String,
    pub slots: BTreeMap<EquipSlot, SlotGuidance>,
    /// What the notes of all slots want together, for jewels.
    pub overall: Option<BuildType>,
    /// The notes about both hands.
    pub hand_notes: String,
    /// Names of the skills in use.
    pub skills: Vec<String>,
    /// What each line of a jewel adds to the skill damage on its own, by its
    /// text. 0.03 is three percent. Empty when nothing was calculated.
    pub line_damage: BTreeMap<String, f64>,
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
    pub skill_damage: Vec<SkillDamage>,
    /// What the build file wants here, the most wanted first.
    pub wants: Vec<String>,
    /// The build file's note names this item.
    pub recommended: bool,
    /// Resistances the swap lowers to below their target, as the character's
    /// totals.
    pub below_target: Vec<StatDelta>,
    /// What speaks for or against it beside the numbers.
    pub reasons: Vec<String>,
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
    /// For jewels only.
    pub jewel: Option<JewelFit>,
}

/// A summed change of about half a good modifier.
const NOTICEABLE: f64 = 0.4;
/// How many good modifiers a doubled weapon DPS is worth.
const DPS_WEIGHT: f64 = 4.0;
/// Other slots add far less damage than a weapon, so a smaller gain already
/// is a good modifier there.
const OTHER_SLOT_DPS_WEIGHT: f64 = 12.0;
/// How much a slot's calculated damage counts when its note asks for no
/// damage at all.
const UNWANTED_DPS_SHARE: f64 = 0.5;
/// Skills or enemies that move this much in opposite directions are pointed out.
const DISAGREEMENT: f64 = 0.05;
/// Share of the general baseline for stats the build file does not name.
const UNNAMED_SHARE: f64 = 0.3;

/// Boots that lose this much movement speed, about one tier, lose a whole good
/// modifier. Measured against the best roll like other stats, a slower pair
/// would win on armour alone.
const SLOWER_STEP: f64 = 5.0;

/// Everything that calculated skill damage already contains.
const DAMAGE_STATS: &[&str] = &[
    "accuracy",
    "accuracy_pct",
    "physical_pct",
    "physical_flat",
    "fire_flat",
    "cold_flat",
    "lightning_flat",
    "attack_physical_flat",
    "attack_fire_flat",
    "attack_cold_flat",
    "attack_lightning_flat",
    "fire_pct",
    "cold_pct",
    "lightning_pct",
    "chaos_pct",
    "attack_elemental_pct",
    "chaos_flat",
    "damage_pct",
    "fire_penetration",
    "cold_penetration",
    "lightning_penetration",
    "skill_speed",
    "all_skill_level",
    "spell_pct",
    "attack_speed",
    "cast_speed",
    "critical_chance_pct",
    "critical_chance_flat",
    "critical_damage",
    "attack_critical_chance",
    "attack_critical_damage",
    "spell_critical_chance",
    "spell_critical_damage",
    "melee_level",
    "projectile_level",
    "spell_level",
    "minion_level",
    "fire_spell_level",
    "cold_spell_level",
    "lightning_spell_level",
    "chaos_spell_level",
    "physical_spell_level",
    "minion_damage",
];

/// Whether calculated skill damage already contains the stat.
pub fn is_damage(stat: &str) -> bool {
    DAMAGE_STATS.contains(&stat)
}

/// The weight falls with every place in the list and never below 0.4.
fn place_weight(place: usize) -> f64 {
    (1.0 - 0.12 * place as f64).max(0.4)
}

/// How many good modifiers a doubled skill damage is worth in the slot.
pub fn damage_weight(slot: EquipSlot, guidance: &SlotGuidance) -> f64 {
    if slot == EquipSlot::MainHand {
        return DPS_WEIGHT;
    }
    let mut wants = guidance.wants.iter();
    let asked = wants.position(|(_, stats)| stats.iter().any(|s| is_damage(s)));
    OTHER_SLOT_DPS_WEIGHT * asked.map_or(UNWANTED_DPS_SHARE, place_weight)
}

/// The note of a slot in the form the rules use.
pub fn wanted(guidance: &SlotGuidance) -> BuildType {
    let mut weights = BTreeMap::new();
    for (place, (_, stats)) in guidance.wants.iter().enumerate() {
        for stat in stats {
            weights
                .entry(stat.clone())
                .or_insert_with(|| place_weight(place));
        }
    }
    BuildType {
        id: "buildFile".to_owned(),
        label: String::new(),
        weights,
        baseline: UNNAMED_SHARE,
    }
}

/// The notes of several slots as one: each stat as much as the slot that wants
/// it most. `None` when no note names a stat.
pub fn overall(slots: &[SlotGuidance]) -> Option<BuildType> {
    let mut all = wanted(&SlotGuidance::default());
    for (stat, weight) in slots.iter().flat_map(|s| wanted(s).weights) {
        let most = all.weights.entry(stat).or_insert(0.0);
        *most = most.max(weight);
    }
    (!all.weights.is_empty()).then_some(all)
}

/// `guide` holds what an imported build file says; it takes the place of the
/// chosen build type in every slot it describes.
pub fn evaluate(
    candidate: &Item,
    profile: Option<&Profile>,
    equipment: &Equipment,
    catalog: &Catalog,
    guide: Option<&Guide>,
) -> BuildFitResult {
    let build = profile
        .and_then(|p| p.build_type.as_deref())
        .and_then(|id| catalog.rules.build_type(id));
    let stats = profile.map(|p| p.stats.clone()).unwrap_or_default();

    let jewel = (candidate.class == ItemClass::Jewel)
        .then(|| jewel::Judge::new(build, equipment, guide, catalog));
    let mut fits: Vec<EquipSlot> = candidate.class.slots().to_vec();
    if jewel.is_some() {
        // One empty socket is like another, and there may be none.
        fits.retain(|s| equipment.contains_key(s));
        if fits.is_empty() {
            fits.push(EquipSlot::JEWELS[0]);
        }
    }
    let mut slots: Vec<SlotComparison> = fits
        .into_iter()
        .map(|slot| {
            if let Some(judge) = &jewel {
                return judge.compare(candidate, slot, profile, equipment);
            }
            if slot.is_flask() {
                return flask::compare(candidate, slot, profile, equipment, catalog);
            }
            let guidance = guide.and_then(|g| g.slots.get(&slot));
            compare(
                candidate, slot, profile, build, equipment, catalog, guidance,
            )
        })
        .collect();
    let registered = |s: &SlotComparison| equipment.contains_key(&s.slot);
    slots.sort_by(|a, b| {
        let same_kind = |s: &SlotComparison| flask::same_kind(candidate, s.slot, equipment);
        registered(b)
            .cmp(&registered(a))
            .then(same_kind(b).cmp(&same_kind(a)))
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
        build_label: guide
            .map(|g| format!("빌드 파일 \"{}\"", g.build_name))
            .or_else(|| build.map(|b| format!("{} 빌드", b.label))),
        slots,
        jewel: jewel.map(|j| j.fit(candidate)),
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
        "화살통은 활과 함께만 착용할 수 있어"
    } else {
        "양손 무기라서"
    };
    let note = format!(
        "{why} {} 장비도 해제해야 합니다. 패시브에 따라 예외가 있을 수 있습니다.",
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
    guidance: Option<&SlotGuidance>,
) -> SlotComparison {
    let from_file = guidance.filter(|g| !g.wants.is_empty()).map(wanted);
    let build = from_file.as_ref().or(build);
    let no_damage = SlotGuidance::default();
    let guided = guidance.unwrap_or(&no_damage);
    let calculated = !guided.damage.is_empty();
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
                matters: true,
            })
        })
        .collect();
    for d in &mut deltas {
        d.matters = counted_change(profile, d) != 0.0;
    }
    let impact = |d: &StatDelta| {
        // Calculated damage counts these once already.
        if calculated && is_damage(&d.stat) {
            return 0.0;
        }
        let slower = slot == EquipSlot::Boots && d.stat == "movement_speed" && d.change() < 0.0;
        let scale = if slower {
            SLOWER_STEP
        } else {
            catalog.stat(&d.stat).map_or(1.0, |s| s.scale)
        };
        catalog.rules.weight(build, &d.stat) * counted_change(profile, d) / scale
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
    let mut warnings: Vec<String> = hand_note.into_iter().collect();
    let mut missing = Vec::new();
    let changes: Vec<f64> = guided
        .damage
        .iter()
        .filter_map(SkillDamage::change)
        .collect();
    if !changes.is_empty() {
        let mean = changes.iter().sum::<f64>() / changes.len() as f64;
        score += damage_weight(slot, guided) * mean;
        if changes.iter().any(|c| *c >= DISAGREEMENT) && changes.iter().any(|c| *c <= -DISAGREEMENT)
        {
            warnings.push("스킬이나 적에 따라 피해가 늘거나 줄어듭니다.".to_owned());
        }
    } else if let (Some(d), true) = (&weapon_dps, attacks) {
        score += DPS_WEIGHT * (d.after / d.before - 1.0);
    }
    for (whose, lines) in [
        ("", &guided.ignored),
        ("착용 중인 장비에서 ", &guided.ignored_worn),
    ] {
        if calculated && !lines.is_empty() {
            let lines = lines.join(", ");
            warnings.push(format!("{whose}피해 계산에서 제외된 옵션: {lines}"));
        }
    }
    if let (Some(problem), true) = (&guided.problem, worn.is_some()) {
        warnings.push(format!("{problem} 이번에는 옵션만 비교했습니다."));
    }
    let change =
        |id: &str| after.get(id).copied().unwrap_or(0.0) - before.get(id).copied().unwrap_or(0.0);
    let mut targeted = Targeted::default();
    if let Some(p) = profile {
        targeted = check_targets(p, &change, &mut warnings, &mut missing);
        check_other_gear(p, &off, equipment, &change, &mut warnings);
        if build.is_none() {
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
        warnings.push("무기 종류가 달라 지금 쓰는 스킬을 사용하지 못할 수 있습니다.".to_owned());
    }
    let unique =
        candidate.rarity == Rarity::Unique || off.iter().any(|i| i.rarity == Rarity::Unique);
    if unique && !calculated {
        warnings.push("고유 아이템의 특수 효과는 계산에 포함되지 않았습니다.".to_owned());
    }

    let outlook = if worn.is_some_and(|w| w.raw.trim() == candidate.raw.trim()) {
        Outlook::Same
    } else if worn.is_none()
        || !candidate.identified
        || (!calculated && (unique || different_weapon))
    {
        Outlook::Unknown
    } else if score >= NOTICEABLE && targeted.missed {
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
        skill_damage: guided.damage.clone(),
        wants: guided.wants.iter().map(|(l, _)| l.clone()).collect(),
        recommended: [candidate.name.as_deref(), Some(candidate.base.as_str())]
            .into_iter()
            .flatten()
            .any(|name| guided.note.contains(name)),
        below_target: targeted.below,
        reasons: Vec::new(),
        warnings,
        missing,
    }
}

/// What a swap does to the player's targets.
#[derive(Default)]
struct Targeted {
    /// Speaks against the swap.
    missed: bool,
    /// Resistances the swap lowers to below their target, as totals.
    below: Vec<StatDelta>,
}

/// Each resistance with the character's total and its target.
fn resistances(p: &Profile) -> [(&'static str, &'static str, Option<i32>, Option<i32>); 4] {
    let (s, t) = (&p.stats, &p.targets);
    [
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
    ]
}

/// The change as the score counts it. Losing resistance above its target costs
/// nothing. Without the total or a target all of it counts.
fn counted_change(profile: Option<&Profile>, d: &StatDelta) -> f64 {
    let change = d.change();
    let known = profile.filter(|_| change < 0.0).and_then(|p| {
        let of_stat = resistances(p).into_iter().find(|(id, ..)| *id == d.stat);
        let (_, _, now, target) = of_stat?;
        Some((f64::from(now?), f64::from(target?)))
    });
    known.map_or(change, |(now, target)| {
        (now + change).min(target) - now.min(target)
    })
}

/// Resistance targets and reserved spirit. The elemental resistances count
/// together: one may fall as long as the others make up for it. Points above a
/// target make up for nothing.
fn check_targets(
    p: &Profile,
    change: &impl Fn(&str) -> f64,
    warnings: &mut Vec<String>,
    missing: &mut Vec<String>,
) -> Targeted {
    let s = &p.stats;
    let mut out = Targeted::default();
    // By how much the elemental resistances fall further short of their targets.
    let mut elemental = 0.0;
    for (id, label, now, target) in resistances(p) {
        let delta = change(id);
        let (Some(target), true) = (target, delta != 0.0) else {
            continue;
        };
        let Some(now) = now else {
            if delta < 0.0 {
                missing.push(format!("현재 {label}"));
            }
            continue;
        };
        let (before, target) = (f64::from(now), f64::from(target));
        let after = before + delta;
        let short = |value: f64| (target - value).max(0.0);
        let shorter = short(after) - short(before);
        if id == "chaos_resistance" {
            out.missed |= shorter > 0.0;
        } else {
            elemental += shorter;
        }
        if shorter > 0.0 {
            warnings.push(format!("{label} {now}% → {after:.0}%, 목표 {target}% 미달"));
            out.below.push(StatDelta {
                stat: id.to_owned(),
                label: label.to_owned(),
                percent: true,
                before,
                after,
                matters: true,
            });
        }
    }
    out.missed |= elemental > 0.0;
    let spirit = change("spirit");
    if spirit < 0.0 {
        match (s.spirit, s.spirit_reserved) {
            (Some(total), Some(reserved)) => {
                let after = f64::from(total) + spirit;
                if after < f64::from(reserved) {
                    out.missed = true;
                    warnings.push(format!(
                        "정신력 {total} → {after:.0}, 점유량 {reserved}보다 적어 일부 스킬이 비활성화됩니다"
                    ));
                }
            }
            _ => missing.push("정신력과 정신력 점유량".to_owned()),
        }
    }
    out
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
                    "{label} {now} → {after:.0}, {} 요구 수치 {}에 미달",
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
            vec!["착용할 수 있는 아이템이 아닙니다.".to_owned()],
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
                    short.push(format!("{label} {} 필요 (현재 부족)", need.value));
                }
            }
        }
    }
    if !short.is_empty() {
        return (Wearable::No, short);
    }
    let note = "입력하지 않은 능력치는 복사한 아이템 정보의 요구 사항 표시로 판단했습니다.";
    (
        Wearable::Yes,
        if from_text {
            vec![note.to_owned()]
        } else {
            Vec::new()
        },
    )
}
