//! Compares flasks and charms with the worn ones.
//!
//! The weights are a starting guess and are not validated. As elsewhere, a
//! score of 1 is about what one good modifier adds.

use crate::{NOTICEABLE, Outlook, SlotComparison, StatDelta};
use data_catalog::Catalog;
use data_catalog::flasks::{self, Charm, Guard};
use domain::*;
use std::collections::BTreeMap;

/// A number of the item and how much a change of it counts.
struct Row {
    stat: &'static str,
    label: &'static str,
    percent: bool,
    weight: Weight,
}

enum Weight {
    /// This much for twice the number.
    Doubled(f64),
    /// This much for one step of the catalog's scale.
    Step(f64),
}

const fn row(stat: &'static str, label: &'static str, weight: Weight) -> Row {
    Row {
        stat,
        label,
        percent: matches!(weight, Weight::Step(_)),
        weight,
    }
}

/// Printed numbers first. They already contain the local modifiers.
const ROWS: [Row; 15] = [
    row("flask_amount", "회복량", Weight::Doubled(2.0)),
    row("flask_per_second", "초당 회복량", Weight::Doubled(0.7)),
    row("charm_seconds", "지속시간(초)", Weight::Doubled(2.0)),
    row("flask_uses", "연속 사용 횟수", Weight::Doubled(1.0)),
    row("flask_charges_gained", "충전량", Weight::Step(1.0)),
    Row {
        percent: false,
        ..row(
            "flask_charges_per_second",
            "1초마다 충전",
            Weight::Step(1.0),
        )
    },
    row(
        "flask_charge_on_kill",
        "처치 시 충전 확률",
        Weight::Step(0.7),
    ),
    row(
        "flask_low_life",
        "낮은 생명력일 때 회복 증폭",
        Weight::Step(0.7),
    ),
    row(
        "flask_low_mana",
        "낮은 마나일 때 회복 증폭",
        Weight::Step(0.7),
    ),
    row("flask_instant", "즉시 회복", Weight::Step(0.8)),
    row("flask_costs_mana", "회복 시 마나 감소", Weight::Step(-0.4)),
    row(
        "flask_costs_life",
        "회복 시 생명력 감소",
        Weight::Step(-0.6),
    ),
    Row {
        percent: false,
        ..row("charm_life", "사용 시 생명력", Weight::Step(0.6))
    },
    Row {
        percent: false,
        ..row("charm_mana", "사용 시 마나", Weight::Step(0.4))
    },
    Row {
        percent: false,
        ..row("charm_guard", "사용 시 가호도", Weight::Step(0.6))
    },
];

/// One place in the order of dangers is worth more than any modifier.
const KIND_STEP: f64 = 3.0;

fn numbers(item: &Item, catalog: &Catalog) -> BTreeMap<String, f64> {
    let mut out = catalog.totals(item);
    let Some(f) = &item.properties.flask else {
        return out;
    };
    let mut put = |id: &str, value: Option<f64>| {
        if let Some(v) = value.filter(|v| v.is_finite()) {
            out.insert(id.to_owned(), v);
        }
    };
    put("flask_amount", f.amount);
    match f.amount {
        Some(amount) => put("flask_per_second", f.seconds.map(|s| (amount / s).round())),
        None => put("charm_seconds", f.seconds),
    }
    let uses = f.capacity.zip(f.used).map(|(all, one)| (all / one).floor());
    put("flask_uses", uses);
    let all_at_once = |l: &ModLine| l.stat.as_deref() == Some("flask_fully_instant");
    if item.mods.iter().flat_map(|m| &m.lines).any(all_at_once) {
        put("flask_instant", Some(100.0));
    }
    out
}

/// The changed numbers with what each adds to the score.
fn changes(worn: &Item, new: &Item, catalog: &Catalog) -> Vec<(StatDelta, f64)> {
    let (before, after) = (numbers(worn, catalog), numbers(new, catalog));
    let mut out: Vec<(StatDelta, f64)> = ROWS
        .iter()
        .filter_map(|row| {
            let of = |all: &BTreeMap<String, f64>| all.get(row.stat).copied();
            let (b, a) = (of(&before), of(&after));
            let (before, after) = (b.unwrap_or(0.0), a.unwrap_or(0.0));
            if before == after {
                return None;
            }
            let score = match row.weight {
                // Without both numbers there is nothing to say.
                Weight::Doubled(w) => w * (a? / b?).log2(),
                Weight::Step(w) => {
                    let scale = catalog.stat(row.stat).map_or(1.0, |s| s.scale);
                    w * (after - before) / scale
                }
            };
            let delta = StatDelta {
                stat: row.stat.to_owned(),
                label: row.label.to_owned(),
                percent: row.percent,
                before,
                after,
                matters: true,
            };
            score.is_finite().then_some((delta, score))
        })
        .collect();
    out.sort_by(|(_, a), (_, b)| b.abs().total_cmp(&a.abs()));
    out
}

fn is_readable(item: &Item) -> bool {
    let flask = item.properties.flask.as_ref();
    flask.is_some_and(|f| match item.class {
        ItemClass::Charm => f.seconds.is_some(),
        _ => f.amount.is_some() && f.seconds.is_some(),
    })
}

/// Lines no number above stands for.
fn left_out(item: &Item) -> Vec<&str> {
    let lines = item.mods.iter().flat_map(|m| &m.lines);
    lines
        .filter(|l| l.stat.is_none())
        .map(|l| l.text.as_str())
        .collect()
}

/// 2 for what leaves the character helpless, down to 0.
fn urgency(charm: Charm, profile: Option<&Profile>) -> f64 {
    let stat = match charm.guard {
        Guard::Helpless => return 2.0,
        Guard::Ailment => return 1.0,
        Guard::Reward => return 0.0,
        Guard::Resistance(stat) => stat,
    };
    let Some(p) = profile else { return 1.0 };
    let (now, target) = match stat {
        "fire_resistance" => (p.stats.fire_resistance, p.targets.fire_resistance),
        "cold_resistance" => (p.stats.cold_resistance, p.targets.cold_resistance),
        "lightning_resistance" => (p.stats.lightning_resistance, p.targets.lightning_resistance),
        _ => (p.stats.chaos_resistance, p.targets.chaos_resistance),
    };
    // Above the limit more resistance does nothing.
    let enough = now.is_some_and(|now| now >= target.unwrap_or(75));
    if enough { 0.0 } else { 1.0 }
}

pub(crate) fn compare(
    new: &Item,
    slot: EquipSlot,
    profile: Option<&Profile>,
    equipment: &Equipment,
    catalog: &Catalog,
) -> SlotComparison {
    let worn = equipment.get(&slot);
    let mut out = SlotComparison {
        slot,
        slot_label: slot.label_ko().to_owned(),
        replaces: worn.iter().map(|i| i.title().to_owned()).collect(),
        outlook: Outlook::Unknown,
        score: 0.0,
        deltas: Vec::new(),
        weapon_dps: None,
        skill_damage: Vec::new(),
        wants: Vec::new(),
        recommended: false,
        below_target: Vec::new(),
        reasons: Vec::new(),
        warnings: Vec::new(),
        missing: Vec::new(),
    };
    let level = profile.and_then(|p| p.stats.level);
    let kind = flasks::base(new);
    let highest = level.and_then(|l| flasks::highest(new.class, l));
    // The worn one may already be the highest.
    let known = worn.and_then(flasks::base).map(|k| k.level);
    if let (Some(kind), Some(highest)) = (kind, highest)
        && highest.level > known.unwrap_or(0).max(kind.level)
    {
        out.reasons.push(format!(
            "지금 레벨에서는 더 높은 {}도 쓸 수 있습니다",
            highest.ko
        ));
    }
    let Some(worn) = worn else {
        out.missing.push(format!("착용 중인 {}", slot.label_ko()));
        return out;
    };
    if same_text(&worn.raw) == same_text(&new.raw) {
        out.outlook = Outlook::Same;
        return out;
    }

    for (whose, item) in [("", new), ("착용 중인 장비에서 ", worn)] {
        let lines = left_out(item);
        if !lines.is_empty() {
            let lines = lines.join(", ");
            out.warnings
                .push(format!("{whose}비교에 포함되지 않은 옵션: {lines}"));
        }
    }
    let unique = [new, worn].iter().any(|i| i.rarity == Rarity::Unique);
    if unique {
        out.warnings
            .push("고유 아이템의 특수 효과는 비교에 포함되지 않았습니다.".to_owned());
    }
    let judged = !unique && new.identified && is_readable(new) && is_readable(worn);

    let worn_kind = flasks::base(worn);
    if let (Some(a), Some(b)) = (worn_kind.and_then(|k| k.charm), kind.and_then(|k| k.charm))
        && a != b
    {
        let elsewhere = EquipSlot::CHARMS.iter().filter(|s| **s != slot);
        let twice = elsewhere
            .filter_map(|s| equipment.get(s))
            .any(|i| flasks::base(i) == kind);
        if twice {
            out.score = -KIND_STEP;
            out.reasons
                .push("같은 종류의 호신부를 이미 착용 중입니다".to_owned());
        } else {
            out.score = KIND_STEP * (urgency(b, profile) - urgency(a, profile));
            out.reasons.push(format!(
                "지금 호신부는 {}용, 새 호신부는 {}용입니다",
                a.purpose, b.purpose
            ));
            if (a.guard == Guard::Helpless) != (b.guard == Guard::Helpless) {
                out.reasons.push(
                    "기절과 동결은 움직일 수 없게 하므로 먼저 대비하는 편이 좋습니다".to_owned(),
                );
            }
        }
    } else {
        let changes = changes(worn, new, catalog);
        out.score = changes.iter().map(|(_, score)| score).sum();
        out.deltas = changes.into_iter().map(|(delta, _)| delta).collect();
        // A charm of a kind this version does not know.
        if new.class == ItemClass::Charm && kind != worn_kind {
            return out;
        }
    }
    if judged {
        out.outlook = if out.score >= NOTICEABLE {
            Outlook::Better
        } else if out.score <= -NOTICEABLE {
            Outlook::Worse
        } else {
            Outlook::Similar
        };
    } else if !unique && new.identified {
        out.missing.push("회복량이나 지속시간".to_owned());
    }
    out
}

/// Whether the worn charm in that slot is of the same kind.
pub(crate) fn same_kind(new: &Item, slot: EquipSlot, equipment: &Equipment) -> bool {
    let kind = flasks::base(new);
    kind.is_some_and(|k| {
        let worn = equipment.get(&slot).and_then(flasks::base);
        k.charm.is_some() && worn == Some(k)
    })
}
