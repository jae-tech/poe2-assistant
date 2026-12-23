//! What makes a line on a jewel useful, from `data/jewel-stats.json`.
//!
//! Which lines help which build is a hypothesis written by hand. The numbers
//! are the best rolls of the game data.

use crate::{BuildType, Rules, StatDef};
use domain::ItemClass;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(crate) struct File {
    pub stats: Vec<StatDef>,
    pub uses: BTreeMap<String, Use>,
}

/// Without any field but `scale`, the line is wanted as much as on other
/// equipment.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Use {
    /// The best roll on a jewel, which counts as one good modifier.
    pub scale: f64,
    /// Stats that say the same about a build, and how much of their weight
    /// this one has.
    #[serde(default)]
    pub like: BTreeMap<String, f64>,
    /// What it is worth to everyone, or to whoever meets the condition.
    #[serde(default)]
    pub base: f64,
    /// Does nothing without one of these in either hand.
    #[serde(default)]
    pub weapon: Vec<ItemClass>,
    /// Does nothing without a skill whose name contains one of these.
    #[serde(default)]
    pub skill: Vec<String>,
    /// The condition in words: "토템을 쓸 때".
    pub when: Option<String>,
    /// The trade site's id, where jewels have a stat of their own.
    pub trade: Option<String>,
    /// Calculated skill damage already contains it.
    #[serde(default)]
    pub damage: bool,
}

impl Use {
    /// From 0 to 1, for a build that meets the condition.
    pub fn weight(&self, stat: &str, build: Option<&BuildType>, rules: &Rules) -> f64 {
        if self.like.is_empty() && self.base == 0.0 && self.when.is_none() {
            return rules.weight(build, stat);
        }
        let like = self.like.iter();
        like.map(|(id, share)| share * rules.weight(build, id))
            .fold(self.base, f64::max)
    }

    /// Whether the app can tell if the condition is met.
    pub fn is_checked(&self) -> bool {
        !self.weapon.is_empty() || !self.skill.is_empty()
    }
}
