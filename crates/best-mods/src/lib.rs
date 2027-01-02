//! Which modifiers do the most for the active build in a slot, one by one and
//! together.
//!
//! Every modifier is put on the worn item in place of its own ones and judged
//! with the weights of `build-fit`, so that this page and the advice on a
//! copied item agree. The skill damage comes from outside.

mod pool;

use build_fit::{SlotGuidance, damage_weight, is_damage, wanted};
use data_catalog::Catalog;
pub use data_catalog::pool::{Pool, Rollable, Side};
use domain::{EquipSlot, Item, Profile};
pub use pool::with_mods;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use ts_rs::TS;

/// Prefixes and suffixes a rare item has room for, each.
const ROOM: usize = 3;
/// Less than this is as good as nothing.
const NOTHING: f64 = 0.02;
/// A place in the set stays open for less than this.
const WORTH_A_PLACE: f64 = 0.15;
/// How often the finished set is searched for a better choice in one place.
const PASSES: usize = 2;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RankedMod {
    /// The game's wording with the roll ranges of the best tier.
    pub lines: Vec<String>,
    /// The item level that tier needs.
    pub item_level: u32,
    /// What it alone adds to the skill damage. 0.05 is five percent. `None`
    /// when nothing could be calculated.
    pub damage: Option<f64>,
    /// Its place among what the build file wants in this slot, from 1.
    pub place: Option<u32>,
    /// The worn item has it already, in whatever tier.
    pub worn: bool,
    /// Resistances the character has enough of without it.
    pub enough: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BestMods {
    /// The best first. Those that do nothing for the build are left out.
    pub prefixes: Vec<RankedMod>,
    pub suffixes: Vec<RankedMod>,
    /// The best ones together, prefixes first. Fewer than six when nothing
    /// else is worth looking for.
    pub set: Vec<RankedMod>,
    /// The skill damage with the whole set, compared with the worn item.
    pub set_damage: Option<f64>,
}

pub struct Situation<'a> {
    pub slot: EquipSlot,
    pub worn: &'a Item,
    pub item_level: u32,
    /// With calculated resistances, where they are known.
    pub profile: &'a Profile,
    pub guidance: &'a SlotGuidance,
}

/// `damage` gives, for an item in the slot, the damage of each skill as a
/// share of what it is now. `None` when it cannot be calculated.
pub fn best(
    s: &Situation,
    pool: &Pool,
    catalog: &Catalog,
    damage: impl FnMut(&Item) -> Option<Vec<f64>>,
) -> BestMods {
    let mods = pool.at(s.worn, s.item_level);
    let mut search = Search::new(s, catalog, &mods, damage);
    let order = search.ranking();
    let set = search.set();
    let row = |i: &usize| search.row(*i);
    let side = |side| {
        let on = order.iter().filter(|i| mods[**i].side == side);
        on.map(row).collect()
    };
    BestMods {
        prefixes: side(Side::Prefix),
        suffixes: side(Side::Suffix),
        set_damage: search.known(&set).map(|d| mean(d) - 1.0),
        set: set.iter().map(row).collect(),
    }
}

fn mean(all: &[f64]) -> f64 {
    all.iter().sum::<f64>() / all.len() as f64
}

/// The four resistances whose surplus is worth nothing.
const RESISTANCES: [&str; 4] = [
    "fire_resistance",
    "cold_resistance",
    "lightning_resistance",
    "chaos_resistance",
];

struct Search<'a, D> {
    s: &'a Situation<'a>,
    mods: &'a [Rollable],
    /// What each one adds, by stat.
    adds: Vec<BTreeMap<String, f64>>,
    /// Weight by stat, already divided by what counts as one good modifier.
    weights: BTreeMap<String, f64>,
    /// What is missing to the target without the worn item's own modifiers.
    needs: BTreeMap<&'static str, f64>,
    worn: BTreeMap<String, f64>,
    calculate: D,
    /// The damage by the modifiers in it that change any.
    damages: HashMap<Vec<usize>, Option<Vec<f64>>>,
    /// Whether the modifier changes the damage.
    active: Vec<bool>,
    damage_weight: f64,
}

impl<'a, D: FnMut(&Item) -> Option<Vec<f64>>> Search<'a, D> {
    fn new(s: &'a Situation, catalog: &Catalog, mods: &'a [Rollable], calculate: D) -> Self {
        let build = wanted(s.guidance);
        let adds: Vec<_> = mods
            .iter()
            .map(|m| rolled_stats(&with_mods(s.worn, &[m]), catalog))
            .collect();
        let worn = rolled_stats(s.worn, catalog);
        let (now, target) = (&s.profile.stats, &s.profile.targets);
        let needs = [
            (now.fire_resistance, target.fire_resistance),
            (now.cold_resistance, target.cold_resistance),
            (now.lightning_resistance, target.lightning_resistance),
            (now.chaos_resistance, target.chaos_resistance),
        ];
        let needs = RESISTANCES.into_iter().zip(needs);
        let needs = needs.filter_map(|(id, (now, target))| {
            let without = f64::from(now?) - worn.get(id).copied().unwrap_or(0.0);
            Some((id, (f64::from(target?) - without).max(0.0)))
        });
        let mut search = Self {
            needs: needs.collect(),
            weights: catalog
                .stats()
                .iter()
                .map(|d| {
                    let weight = catalog.rules.weight(Some(&build), &d.id);
                    (d.id.clone(), weight / d.scale)
                })
                .collect(),
            damage_weight: damage_weight(s.slot, s.guidance),
            active: vec![true; mods.len()],
            damages: HashMap::new(),
            s,
            mods,
            adds,
            worn,
            calculate,
        };
        if let Some(bare) = search.damage(&[]).cloned() {
            for i in 0..mods.len() {
                let alone = search.damage(&[i]);
                let same =
                    alone.is_none_or(|d| d.iter().zip(&bare).all(|(a, b)| (a - b).abs() < 1e-6));
                search.active[i] = !same;
            }
        }
        search
    }

    /// The part of the set that the damage depends on.
    fn key(&self, set: &[usize]) -> Vec<usize> {
        let mut key: Vec<usize> = set.iter().copied().filter(|i| self.active[*i]).collect();
        key.sort_unstable();
        key
    }

    fn damage(&mut self, set: &[usize]) -> Option<&Vec<f64>> {
        let key = self.key(set);
        if !self.damages.contains_key(&key) {
            // Without the bare item's damage there is nothing to add to.
            let hopeless = matches!(self.damages.get(&Vec::new()), Some(None));
            let mods: Vec<&Rollable> = key.iter().map(|i| &self.mods[*i]).collect();
            let answer = match hopeless {
                true => None,
                false => (self.calculate)(&with_mods(self.s.worn, &mods)),
            };
            let answer = answer.filter(|d| !d.is_empty());
            self.damages.insert(key.clone(), answer);
        }
        self.damages[&key].as_ref()
    }

    /// Damage that was asked for before.
    fn known(&self, set: &[usize]) -> Option<&Vec<f64>> {
        self.damages.get(&self.key(set))?.as_ref()
    }

    /// What the set is worth in the units of `build-fit`.
    fn score(&mut self, set: &[usize]) -> f64 {
        let damage = self.damage(set).map(|d| mean(d));
        let mut totals: BTreeMap<&str, f64> = BTreeMap::new();
        for (stat, value) in set.iter().flat_map(|i| &self.adds[*i]) {
            *totals.entry(stat).or_default() += value;
        }
        let stats: f64 = totals
            .into_iter()
            .filter(|(stat, _)| damage.is_none() || !is_damage(stat))
            .map(|(stat, value)| {
                let need = self.needs.get(stat).copied().unwrap_or(f64::INFINITY);
                self.weights.get(stat).copied().unwrap_or(0.0) * value.min(need)
            })
            .sum();
        stats + self.damage_weight * damage.unwrap_or(0.0)
    }

    /// All that are worth something, the best first.
    fn ranking(&mut self) -> Vec<usize> {
        let nothing = self.score(&[]);
        let mut scored: Vec<(usize, f64)> = (0..self.mods.len())
            .map(|i| (i, self.score(&[i]) - nothing))
            .filter(|(_, score)| *score >= NOTHING)
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.into_iter().map(|(i, _)| i).collect()
    }

    fn fits(&self, set: &[usize], new: usize) -> bool {
        let new = &self.mods[new];
        let beside = |i: &&usize| self.mods[**i].side == new.side;
        set.iter().filter(beside).count() < ROOM
            && set.iter().all(|i| self.mods[*i].group != new.group)
    }

    /// The best one that fits beside `set`, if it adds anything.
    fn next(&mut self, set: &[usize]) -> Option<usize> {
        let before = self.score(set);
        let mut best = None;
        for i in (0..self.mods.len())
            .filter(|i| self.fits(set, *i))
            .collect::<Vec<_>>()
        {
            let gain = self.score(&[set, &[i]].concat()) - before;
            if gain >= WORTH_A_PLACE && best.is_none_or(|(_, most)| gain > most) {
                best = Some((i, gain));
            }
        }
        best.map(|(i, _)| i)
    }

    /// One after the other, then each once more beside the finished rest,
    /// because damage modifiers multiply each other.
    fn set(&mut self) -> Vec<usize> {
        let mut set = Vec::new();
        while let Some(i) = self.next(&set) {
            set.push(i);
        }
        for _ in 0..PASSES {
            let before = set.clone();
            for old in before.iter() {
                let rest: Vec<usize> = set.iter().copied().filter(|i| i != old).collect();
                if let Some(new) = self.next(&rest) {
                    let candidate = [&rest[..], &[new]].concat();
                    if self.score(&candidate) > self.score(&set) + 1e-9 {
                        set = candidate;
                    }
                }
            }
            if set == before {
                break;
            }
        }
        let nothing = self.score(&[]);
        let mut scored: Vec<(usize, f64)> = set
            .iter()
            .map(|i| (*i, self.score(&[*i]) - nothing))
            .collect();
        scored.sort_by(|a, b| {
            let suffix = |i: usize| self.mods[i].side == Side::Suffix;
            suffix(a.0).cmp(&suffix(b.0)).then(b.1.total_cmp(&a.1))
        });
        // Asked for again, so that `known` has it.
        self.damage(&set);
        scored.into_iter().map(|(i, _)| i).collect()
    }

    fn row(&self, i: usize) -> RankedMod {
        let stats = &self.adds[i];
        let places = self.s.guidance.wants.iter();
        let place = places
            .enumerate()
            .find(|(_, (_, wants))| wants.iter().any(|w| stats.contains_key(w)));
        let damage = self.known(&[]).zip(self.known(&[i])).map(|(bare, with)| {
            let changes = with.iter().zip(bare).filter(|(_, b)| **b > 0.0);
            let changes: Vec<f64> = changes.map(|(w, b)| w / b - 1.0).collect();
            if changes.is_empty() {
                0.0
            } else {
                mean(&changes)
            }
        });
        let resists: Vec<&f64> = stats
            .keys()
            .filter_map(|id| self.needs.get(id.as_str()))
            .collect();
        RankedMod {
            lines: self.mods[i].lines.clone(),
            item_level: self.mods[i].level,
            damage,
            place: place.map(|(n, _)| n as u32 + 1),
            worn: !stats.is_empty() && stats.keys().all(|id| self.worn.contains_key(id)),
            enough: !resists.is_empty() && resists.iter().all(|n| **n <= 0.0),
        }
    }
}

/// What the item's own modifiers add by stat, those in its printed numbers
/// included. Two-number lines count their mean.
fn rolled_stats(item: &Item, catalog: &Catalog) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for line in item.explicit_mods().flat_map(|m| &m.lines) {
        let Some(def) = line.stat.as_deref().and_then(|id| catalog.stat(id)) else {
            continue;
        };
        if line.values.is_empty() {
            continue;
        }
        let value = line.values.iter().map(|v| v.value).sum::<f64>() / line.values.len() as f64;
        let own = std::slice::from_ref(&def.id);
        let ids = if def.grants.is_empty() {
            own
        } else {
            &def.grants
        };
        for id in ids {
            *out.entry(id.clone()).or_default() += value;
        }
    }
    out
}
