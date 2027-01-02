//! The modifier dictionary and the scoring rules, embedded at build time.
//!
//! The files are written by hand. `koEvidence` says how sure each Korean
//! wording is; it is not a statement about the game's current patch.

pub mod flasks;
pub mod jewels;
pub mod pool;
pub mod tops;

use domain::{Item, ItemClass, Locale};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Evidence {
    /// Seen in text a player copied from the Korean client.
    CopiedItem,
    /// Compared with another public tool's wording.
    Reference,
    Unconfirmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LocalOn {
    Weapon,
    Armour,
    Both,
    /// What a flask's or charm's printed numbers already contain.
    Flask,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatDef {
    pub id: String,
    pub label: String,
    /// The change that counts as "one good modifier" when builds are compared.
    pub scale: f64,
    pub percent: bool,
    pub local: Option<LocalOn>,
    pub ko: Vec<String>,
    pub en: Vec<String>,
    pub ko_evidence: Evidence,
    /// Stats this line raises instead of itself, such as all resistances.
    #[serde(default)]
    pub grants: Vec<String>,
}

impl StatDef {
    pub fn is_local_on(&self, class: ItemClass) -> bool {
        match self.local {
            Some(LocalOn::Weapon) => class.is_weapon(),
            Some(LocalOn::Armour) => class.is_armour(),
            Some(LocalOn::Both) => class.is_weapon() || class.is_armour(),
            Some(LocalOn::Flask) => class.is_flask(),
            None => false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildType {
    pub id: String,
    pub label: String,
    pub weights: BTreeMap<String, f64>,
    /// How much the shared baseline still counts beside `weights`.
    #[serde(default = "whole")]
    pub baseline: f64,
}

fn whole() -> f64 {
    1.0
}

/// Holds when every group has at least one of its stats on the item.
#[derive(Debug, Clone, Deserialize)]
pub struct Synergy {
    pub label: String,
    pub all: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct ComponentWeights {
    pub quality: f64,
    pub effective: f64,
    pub synergy: f64,
    pub base: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub version: String,
    pub component_weights: ComponentWeights,
    /// What nearly every build wants.
    pub baseline: BTreeMap<String, f64>,
    pub build_types: Vec<BuildType>,
    pub synergies: Vec<Synergy>,
}

impl Rules {
    pub fn build_type(&self, id: &str) -> Option<&BuildType> {
        self.build_types.iter().find(|b| b.id == id)
    }

    /// How much a build wants a stat, from 0 to 1. Without a build type only
    /// the baseline counts.
    pub fn weight(&self, build_type: Option<&BuildType>, stat: &str) -> f64 {
        let own = build_type.and_then(|b| b.weights.get(stat)).copied();
        let base = self.baseline.get(stat).copied();
        let share = build_type.map_or(1.0, |b| b.baseline);
        own.unwrap_or(0.0).max(base.unwrap_or(0.0) * share)
    }
}

#[derive(Deserialize)]
struct StatFile {
    version: String,
    stats: Vec<StatDef>,
}

pub struct Catalog {
    pub version: String,
    pub rules: Rules,
    /// How jewels are judged, by stat.
    jewels: BTreeMap<String, jewels::Use>,
    stats: Vec<StatDef>,
    by_id: HashMap<String, usize>,
    by_template: HashMap<(Locale, String), Template>,
}

struct Template {
    stat: usize,
    fixed: Vec<Fixed>,
}

/// A number that belongs to the wording, such as the 2 in "#% chance to fire
/// 2 additional Projectiles". `place` counts all numbers of the line from 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fixed {
    pub place: usize,
    pub number: f64,
}

/// Turns a written template into the form the parser looks up, where every
/// number is a `#`. "1초마다" and "1회당" stay as the parser leaves them.
fn read_template(written: &str) -> (String, Vec<Fixed>) {
    let mut key = String::new();
    let mut fixed = Vec::new();
    let mut place = 0;
    let mut rest = written;
    while let Some(at) = rest.find(|c: char| c == '#' || c.is_ascii_digit()) {
        key.push_str(&rest[..at]);
        rest = &rest[at..];
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (text, after) = rest.split_at(digits.max(1));
        rest = after;
        if text != "#" && (after.starts_with("초마다") || after.starts_with("회당")) {
            key.push_str(text);
            continue;
        }
        if let Ok(number) = text.parse() {
            fixed.push(Fixed { place, number });
        }
        key.push('#');
        place += 1;
    }
    key.push_str(rest);
    (key.to_lowercase(), fixed)
}

/// A matched line. `negated` means the text said "reduced" where the
/// dictionary says "increased".
#[derive(Debug, Clone, Copy)]
pub struct Match<'a> {
    pub stat: &'a StatDef,
    pub negated: bool,
    /// Numbers that are wording and not the modifier's value.
    pub fixed: &'a [Fixed],
}

const OPPOSITES: [(&str, &str); 5] = [
    (" 감소", " 증가"),
    (" 감폭", " 증폭"),
    (" 상실", " 획득"),
    ("reduced", "increased"),
    ("less", "more"),
];

impl Catalog {
    /// The embedded data. It is checked by tests, so it always loads.
    pub fn embedded() -> &'static Catalog {
        static CATALOG: OnceLock<Catalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Catalog::from_json(
                include_str!("../data/stats.json"),
                include_str!("../data/jewel-stats.json"),
                include_str!("../data/rules.json"),
            )
            .expect("embedded catalog data is valid")
        })
    }

    pub fn from_json(stats: &str, jewels: &str, rules: &str) -> Result<Self, serde_json::Error> {
        let mut file: StatFile = serde_json::from_str(stats)?;
        let jewels: jewels::File = serde_json::from_str(jewels)?;
        file.stats.extend(jewels.stats);
        let mut by_id = HashMap::new();
        let mut by_template = HashMap::new();
        for (i, s) in file.stats.iter().enumerate() {
            by_id.insert(s.id.clone(), i);
            let ko = s.ko.iter().map(|t| (Locale::Ko, t));
            for (locale, written) in ko.chain(s.en.iter().map(|t| (Locale::En, t))) {
                let (key, fixed) = read_template(written);
                by_template.insert((locale, key), Template { stat: i, fixed });
            }
        }
        Ok(Self {
            version: file.version,
            rules: serde_json::from_str(rules)?,
            jewels: jewels.uses,
            stats: file.stats,
            by_id,
            by_template,
        })
    }

    pub fn stats(&self) -> &[StatDef] {
        &self.stats
    }

    pub fn stat(&self, id: &str) -> Option<&StatDef> {
        self.by_id.get(id).map(|&i| &self.stats[i])
    }

    /// `None` for a stat that jewels do not have, or that says nothing.
    pub fn on_jewel(&self, stat: &str) -> Option<&jewels::Use> {
        self.jewels.get(stat)
    }

    /// Looks up a line whose numbers were replaced by `#`.
    pub fn find(&self, locale: Locale, template: &str) -> Option<Match<'_>> {
        let get = |t: &str, negated| {
            let found = self.by_template.get(&(locale, t.to_lowercase()))?;
            Some(Match {
                stat: &self.stats[found.stat],
                negated,
                fixed: &found.fixed,
            })
        };
        if let Some(found) = get(template, false) {
            return Some(found);
        }
        OPPOSITES
            .iter()
            .filter(|(from, _)| template.contains(from))
            .find_map(|(from, to)| get(&template.replace(from, to), true))
    }

    /// What wearing the item adds, by stat. Lines already contained in the
    /// printed item numbers are left out, and so are those that depend on the
    /// passives around a jewel; two-number lines count their mean.
    pub fn totals(&self, item: &Item) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let lines = item.mods.iter().flat_map(|m| &m.lines);
        for line in lines.filter(|l| !l.local && l.per_passive.is_none()) {
            let Some(def) = line.stat.as_deref().and_then(|id| self.stat(id)) else {
                continue;
            };
            if line.values.is_empty() {
                continue;
            }
            let mean = line.values.iter().map(|v| v.value).sum::<f64>() / line.values.len() as f64;
            if def.grants.is_empty() {
                *out.entry(def.id.clone()).or_default() += mean;
            }
            for id in &def.grants {
                *out.entry(id.clone()).or_default() += mean;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn stat_ids_and_templates_are_unique() {
        let c = Catalog::embedded();
        let ids: HashSet<_> = c.stats().iter().map(|s| &s.id).collect();
        assert_eq!(ids.len(), c.stats().len());
        let templates: usize = c.stats().iter().map(|s| s.ko.len() + s.en.len()).sum();
        assert_eq!(c.by_template.len(), templates);
    }

    #[test]
    fn rules_only_name_known_stats() {
        let c = Catalog::embedded();
        let named = c
            .rules
            .build_types
            .iter()
            .flat_map(|b| b.weights.keys())
            .chain(c.rules.baseline.keys())
            .chain(
                c.rules
                    .synergies
                    .iter()
                    .flat_map(|s| s.all.iter().flatten()),
            )
            .chain(c.stats().iter().flat_map(|s| &s.grants))
            .chain(c.jewels.keys())
            .chain(c.jewels.values().flat_map(|u| u.like.keys()));
        for id in named {
            assert!(c.stat(id).is_some(), "unknown stat {id}");
        }
    }

    #[test]
    fn component_weights_add_up_to_one() {
        let w = Catalog::embedded().rules.component_weights;
        assert!((w.quality + w.effective + w.synergy + w.base - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_reduced_line_is_the_negated_increase() {
        let m = Catalog::embedded()
            .find(Locale::En, "#% reduced Attribute Requirements")
            .unwrap();
        assert_eq!(m.stat.id, "attribute_requirements");
        assert!(m.negated);
    }

    #[test]
    fn unknown_text_is_not_guessed() {
        assert!(
            Catalog::embedded()
                .find(Locale::Ko, "알 수 없는 문장 #")
                .is_none()
        );
    }
}
