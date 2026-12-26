//! What to do after the campaign, and how to prepare maps.
//!
//! The facts are in `data/endgame.json`; docs/adr/0023-endgame.md says how
//! they were checked.

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use ts_rs::TS;

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct EndgameStep {
    pub id: String,
    /// The waystone tier to come with.
    pub tier: u32,
    pub goal: String,
    pub how: Vec<String>,
}

/// What so many modifiers on a waystone mean.
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct StoneRule {
    pub mods: String,
    pub revives: String,
    pub tablets: String,
}

/// A waystone and the tablets that go with it.
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Combo {
    pub goal: String,
    pub stone: String,
    pub tablets: String,
    pub why: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Endgame {
    /// The game version the facts are for.
    pub patch: String,
    pub checked: String,
    /// In the order to do them.
    pub steps: Vec<EndgameStep>,
    pub stones: Vec<StoneRule>,
    pub combos: Vec<Combo>,
    pub tablet_tip: String,
}

impl Endgame {
    pub fn embedded() -> &'static Self {
        static DATA: LazyLock<Endgame> = LazyLock::new(|| {
            serde_json::from_str(include_str!("../data/endgame.json"))
                .expect("endgame.json is checked by the tests")
        });
        &DATA
    }

    /// The first step after the last one done.
    pub fn next(&self, done: Option<&str>) -> Option<&EndgameStep> {
        let at = done.and_then(|id| self.steps.iter().position(|s| s.id == id));
        self.steps.get(at.map_or(0, |i| i + 1))
    }
}
