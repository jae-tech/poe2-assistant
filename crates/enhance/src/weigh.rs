//! How much this character gains from a stat on this item.

use crate::augments::Augment;
use crate::{AugmentChoice, Situation};
use data_catalog::{BuildType, Catalog};
use domain::*;

/// How many good modifiers a doubled weapon DPS is worth, as in `build-fit`.
const DPS_WEIGHT: f64 = 4.0;
/// A resistance below its target goes before what is merely good to have.
const SHORT_WEIGHT: f64 = 2.0;

const ELEMENTS: [&str; 3] = ["fire_resistance", "cold_resistance", "lightning_resistance"];

pub struct Weigh<'a> {
    item: &'a Item,
    catalog: &'a Catalog,
    build: Option<&'a BuildType>,
    profile: Option<&'a Profile>,
    /// How far each resistance is from its target once the item is worn.
    short: Vec<(&'static str, Option<f64>)>,
}

pub struct Ranked {
    pub score: f64,
    pub choice: AugmentChoice,
}

struct Worth {
    score: f64,
    why: Option<String>,
}

impl<'a> Weigh<'a> {
    pub fn new(item: &'a Item, now: &Situation<'a>, catalog: &'a Catalog) -> Self {
        let change = |id: &str| {
            let slot = now.slot.filter(|s| !s.replaces.is_empty());
            let delta = slot.and_then(|s| s.deltas.iter().find(|d| d.stat == id));
            delta.map_or(0.0, |d| d.change())
        };
        let short = |id: &'static str, value: Option<i32>, target: Option<i32>| {
            let short = value
                .zip(target)
                .map(|(v, t)| f64::from(t) - f64::from(v) - change(id));
            (id, short)
        };
        let short = now.profile.map_or_else(Vec::new, |p| {
            let (s, t) = (&p.stats, &p.targets);
            vec![
                short("fire_resistance", s.fire_resistance, t.fire_resistance),
                short("cold_resistance", s.cold_resistance, t.cold_resistance),
                short(
                    "lightning_resistance",
                    s.lightning_resistance,
                    t.lightning_resistance,
                ),
                short("chaos_resistance", s.chaos_resistance, t.chaos_resistance),
            ]
        });
        Self {
            item,
            catalog,
            build: now.build,
            profile: now.profile,
            short,
        }
    }

    fn short_of(&self, stat: &str) -> Option<f64> {
        self.short.iter().find(|(id, _)| *id == stat)?.1
    }

    fn weight(&self, stat: &str) -> f64 {
        // Without a build, a weapon is taken for its damage.
        let default = matches!(
            stat,
            "physical_pct"
                | "physical_flat"
                | "fire_flat"
                | "cold_flat"
                | "lightning_flat"
                | "spell_pct"
        );
        if self.build.is_none() && default {
            return 1.0;
        }
        let weight = |id: &str| self.catalog.rules.weight(self.build, id);
        if stat != "all_defences_pct" {
            return weight(stat);
        }
        // Raises only the defences the item has.
        let p = &self.item.properties;
        [
            (p.armour, "armour", "armour_pct"),
            (p.evasion, "evasion", "evasion_pct"),
            (p.energy_shield, "energy_shield", "energy_shield_pct"),
        ]
        .into_iter()
        .filter(|(printed, ..)| printed.is_some())
        .map(|(_, flat, percent)| weight(flat).max(weight(percent)))
        .fold(0.0, f64::max)
    }

    fn worth(&self, stat: &str, value: f64) -> Worth {
        if let Some(share) = self.dps_share(stat, value) {
            let dps = self.item.properties.weapon_dps().unwrap_or(0.0) * share;
            return Worth {
                score: DPS_WEIGHT * share * self.weight(stat),
                why: Some(format!("무기 DPS 약 +{dps:.0}")),
            };
        }
        let def = self.catalog.stat(stat);
        let grants = def.map_or(&[][..], |d| &d.grants);
        if !grants.is_empty() {
            let parts = grants.iter().map(|id| self.worth(id, value).score);
            return Worth {
                score: parts.sum(),
                why: None,
            };
        }
        let scale = def.map_or(1.0, |d| d.scale);
        if let Some(short) = self.short_of(stat) {
            // Beyond the target a resistance does nothing.
            let used = value.min(short).max(0.0);
            let label = def.map_or("", |d| d.label.as_str());
            return Worth {
                score: self.weight(stat).max(SHORT_WEIGHT) * used / scale,
                why: (short > 0.0).then(|| format!("{label}이 목표보다 {short:.0}% 부족")),
            };
        }
        Worth {
            score: self.weight(stat) * value / scale,
            why: None,
        }
    }

    /// The share of its printed damage the weapon gains.
    fn dps_share(&self, stat: &str, value: f64) -> Option<f64> {
        if !self.item.class.is_attack_weapon() {
            return None;
        }
        let p = &self.item.properties;
        let mean = |r: &DamageRange| (r.min + r.max) / 2.0;
        let physical = p.physical.as_ref().map_or(0.0, mean);
        let other: f64 = p.elemental.iter().chain(&p.chaos).map(mean).sum();
        let total = physical + other;
        if total <= 0.0 {
            return None;
        }
        let lines = self.item.mods.iter().flat_map(|m| &m.lines);
        let increased: f64 = lines
            .filter(|l| l.local && l.stat.as_deref() == Some("physical_pct"))
            .flat_map(|l| l.values.first())
            .map(|v| v.value / 100.0)
            .sum();
        let quality = p.quality.unwrap_or(0.0) / 100.0;
        let gain = match stat {
            "physical_pct" => physical * value / 100.0 / (1.0 + increased),
            "physical_flat" => value * (1.0 + increased) * (1.0 + quality),
            "fire_flat" | "cold_flat" | "lightning_flat" => value,
            _ => return None,
        };
        Some(gain / total)
    }

    /// A line of a rune that is already in. `None` when the catalog does not
    /// know it.
    pub fn line(&self, line: &ModLine) -> Option<f64> {
        let stat = line.stat.as_deref()?;
        let mean = line.values.iter().map(|v| v.value).sum::<f64>() / line.values.len() as f64;
        mean.is_finite().then(|| self.worth(stat, mean).score)
    }

    /// Only what the character gains from, the best first.
    pub fn rank(&self, usable: Vec<&Augment>) -> Vec<Ranked> {
        let mut out: Vec<(bool, &Augment, Worth)> = usable
            .into_iter()
            .map(|a| {
                let damage = self.dps_share(&a.stat, a.value).is_some();
                (damage, a, self.worth(&a.stat, a.value))
            })
            .filter(|(.., w)| w.score > 0.0)
            .collect();
        // A weapon's own damage goes before what a rune adds beside it.
        out.sort_by(|a, b| b.0.cmp(&a.0).then(b.2.score.total_cmp(&a.2.score)));

        // Nobody can say which resistance is missing, so they share one line.
        let element = |a: &Augment| ELEMENTS.contains(&a.stat.as_str());
        let unknown = ELEMENTS.iter().all(|e| self.short_of(e).is_none());
        let same: Vec<&Augment> = out
            .iter()
            .map(|(_, a, _)| *a)
            .filter(|a| element(a))
            .collect();
        let merge = unknown && same.len() == ELEMENTS.len();
        let mut merged = false;
        out.into_iter()
            .filter_map(|(_, a, worth)| {
                let limited = |text: &str| match a.limited {
                    true => format!("{text} (캐릭터당 1개)"),
                    false => text.to_owned(),
                };
                let choice = if merge && element(a) {
                    if std::mem::replace(&mut merged, true) {
                        return None;
                    }
                    let names: Vec<&str> = same.iter().map(|a| a.name.as_str()).collect();
                    AugmentChoice {
                        name: format!("{} 중 하나", names.join(", ")),
                        effect: format!("부족한 원소 저항 +{}%", a.value),
                        why: self
                            .profile
                            .map(|_| "캐릭터에 저항을 입력하면 하나를 골라 줍니다".to_owned()),
                    }
                } else {
                    AugmentChoice {
                        name: a.name.clone(),
                        effect: limited(&a.text),
                        why: worth.why,
                    }
                };
                Some(Ranked {
                    score: worth.score,
                    choice,
                })
            })
            .collect()
    }

    /// Where the rolls of the wanted modifiers lie in their ranges, 0 to 1.
    pub fn mean_roll(&self) -> Option<f64> {
        let lines = self
            .item
            .explicit_mods()
            .filter(|m| !m.fractured)
            .flat_map(|m| &m.lines);
        let rolls: Vec<f64> = lines
            .filter(|l| l.stat.as_deref().is_some_and(|s| self.weight(s) > 0.0))
            .flat_map(|l| &l.values)
            .filter_map(|v| {
                let (min, max) = v.min.zip(v.max).filter(|(min, max)| min < max)?;
                Some(((v.value - min) / (max - min)).clamp(0.0, 1.0))
            })
            .collect();
        (!rolls.is_empty()).then(|| rolls.iter().sum::<f64>() / rolls.len() as f64)
    }

    /// The catalyst that raises the most wanted modifier, and that modifier's
    /// label.
    pub fn catalyst(&self) -> Option<(&'static str, &'a str)> {
        let lines = self.item.explicit_mods().flat_map(|m| &m.lines);
        lines
            .filter_map(|l| {
                let id = l.stat.as_deref()?;
                let def = self.catalog.stat(id)?;
                let value = l.values.first()?.value;
                let score = self.weight(id) * value / def.scale;
                (score > 0.0).then_some((score, catalyst_for(id)?, def.label.as_str()))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name, label)| (name, label))
    }
}

fn catalyst_for(stat: &str) -> Option<&'static str> {
    Some(match stat {
        "life" | "life_regeneration" => "육체 기폭제",
        "mana" | "mana_regeneration" => "신경 기폭제",
        "armour" | "evasion" | "energy_shield" | "armour_pct" | "evasion_pct"
        | "energy_shield_pct" => "갑각 기폭제",
        "attack_physical_flat" => "울네톨의 기폭제",
        "fire_resistance" | "fire_pct" | "attack_fire_flat" => "조프의 기폭제",
        "cold_resistance" | "cold_pct" | "attack_cold_flat" => "툴의 기폭제",
        "lightning_resistance" | "lightning_pct" | "attack_lightning_flat" => "에쉬의 기폭제",
        "chaos_resistance" | "chaos_pct" => "차율라의 기폭제",
        "accuracy" | "attack_elemental_pct" | "melee_level" | "projectile_level" => "강탈자 기폭제",
        "spell_pct" | "spell_level" => "쇳소리 기폭제",
        "attack_speed" | "cast_speed" => "달리는 기폭제",
        "strength" | "dexterity" | "intelligence" | "all_attributes" => "적응형 기폭제",
        "minion_level" | "minion_damage" => "괴사의 기폭제",
        _ => return None,
    })
}
