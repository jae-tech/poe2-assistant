//! How the campaign's bosses fight and what to do about it.
//!
//! The facts are in `data/bosses.json`; docs/adr/0018-bosses.md says how they
//! were checked.

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use ts_rs::TS;

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Attack {
    /// What the player sees.
    pub what: String,
    /// What to do then.
    pub answer: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Phase {
    /// `None` where the whole fight is one phase.
    #[serde(default)]
    pub name: Option<String>,
    pub attacks: Vec<Attack>,
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Boss {
    pub name: String,
    pub act: u32,
    /// The area's level.
    pub level: u32,
    pub area: String,
    /// The story does not go on without it.
    pub required: bool,
    /// The id of the lasting reward that needs this boss.
    #[serde(default)]
    pub reward: Option<String>,
    /// Damage it deals. Empty where the sources do not say.
    #[serde(default)]
    pub deals: Vec<String>,
    #[serde(default)]
    pub resists: Vec<String>,
    #[serde(default)]
    pub weak: Vec<String>,
    /// What to do before the fight.
    #[serde(default)]
    pub prepare: Option<String>,
    /// The one thing to remember.
    pub key: String,
    #[serde(default)]
    pub note: Option<String>,
    pub phases: Vec<Phase>,
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct BossGuide {
    /// The game version the facts are for.
    pub patch: String,
    pub checked: String,
    pub bosses: Vec<Boss>,
}

impl BossGuide {
    pub fn embedded() -> &'static Self {
        static DATA: LazyLock<BossGuide> = LazyLock::new(|| {
            serde_json::from_str(include_str!("../data/bosses.json"))
                .expect("bosses.json is checked by the tests")
        });
        &DATA
    }
}
