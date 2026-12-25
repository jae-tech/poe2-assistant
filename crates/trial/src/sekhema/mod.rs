//! The rooms of the Trial of the Sekhemas: what the trial map says about the
//! next ones, and which of them costs the least honour.
//!
//! The data is in `data/sekhema.json`. Names and texts are the game's; how bad
//! or good each one is, is a guess that no play has confirmed.

mod read;
mod run;
mod weigh;

pub use read::{Seen, SeenRoom, read};
pub use run::{Honour, SekhemaAdded, SekhemaRoom, SekhemaRun};
pub use weigh::{SekhemaVerdict, WeighedRoom, weigh};

use crate::Adjust;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use ts_rs::TS;

/// An affliction that the map shows without its name.
pub const UNKNOWN: &str = "unknown";

#[derive(Debug, Clone, Deserialize)]
pub struct Kind {
    pub id: String,
    pub name: String,
    danger: f64,
    tip: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reward {
    pub id: String,
    pub name: String,
    /// What the game calls the thing in the room.
    titles: Vec<String>,
    texts: Vec<String>,
    /// With much, some and little honour left.
    value: [f64; 3],
    why: String,
    /// The afflictions that leave nothing of it.
    #[serde(default)]
    useless_with: Vec<String>,
}

impl Reward {
    fn is_shrine(&self) -> bool {
        self.id.starts_with("shrine")
    }
}

/// A boon or an affliction.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Effect {
    pub id: String,
    pub name: String,
    pub major: bool,
    pub text: String,
    /// From 0 to 10 for the rest of the trial. Boons have none.
    #[serde(default)]
    danger: f64,
    #[serde(default)]
    tip: String,
    #[serde(default)]
    adjust: Vec<Adjust>,
    /// What it adds to the danger of a kind of room.
    #[serde(default)]
    rooms: BTreeMap<String, f64>,
    /// The boons that undo it.
    #[serde(default)]
    cancelled_by: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Sekhema {
    /// The game version the rooms are from.
    pub patch: String,
    pub checked: String,
    pub rooms: Vec<Kind>,
    pub rewards: Vec<Reward>,
    pub afflictions: Vec<Effect>,
    pub boons: Vec<Effect>,
}

impl Sekhema {
    pub fn embedded() -> &'static Self {
        static DATA: LazyLock<Sekhema> = LazyLock::new(|| {
            serde_json::from_str(include_str!("../../data/sekhema.json"))
                .expect("sekhema.json is checked by the tests")
        });
        &DATA
    }

    pub fn room(&self, id: &str) -> Option<&Kind> {
        self.rooms.iter().find(|r| r.id == id)
    }

    pub fn reward(&self, id: &str) -> Option<&Reward> {
        self.rewards.iter().find(|r| r.id == id)
    }

    pub fn affliction(&self, id: &str) -> Option<&Effect> {
        self.afflictions.iter().find(|a| a.id == id)
    }

    /// Any boon or affliction.
    pub fn effect(&self, id: &str) -> Option<&Effect> {
        let boon = self.boons.iter().find(|b| b.id == id);
        boon.or_else(|| self.affliction(id))
    }
}

/// One entry for the lists the player corrects a reading with.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SekhemaName {
    pub id: String,
    pub name: String,
    /// The game's words, where it has some.
    pub text: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SekhemaKnown {
    pub rooms: Vec<SekhemaName>,
    pub rewards: Vec<SekhemaName>,
    /// The first one stands for an affliction the map does not name.
    pub afflictions: Vec<SekhemaName>,
    pub boons: Vec<SekhemaName>,
}

pub fn known() -> SekhemaKnown {
    let data = Sekhema::embedded();
    let entry = |id: &str, name: &str, text: &str| SekhemaName {
        id: id.into(),
        name: name.into(),
        text: text.into(),
    };
    let effects = |all: &[Effect]| {
        let mut all: Vec<_> = all.iter().map(|e| entry(&e.id, &e.name, &e.text)).collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        all
    };
    let mut afflictions = effects(&data.afflictions);
    afflictions.insert(0, entry(UNKNOWN, "미확인 고난", ""));
    let rooms = data.rooms.iter().map(|r| entry(&r.id, &r.name, ""));
    let rewards = data.rewards.iter().map(|r| entry(&r.id, &r.name, ""));
    SekhemaKnown {
        rooms: rooms.collect(),
        rewards: rewards.collect(),
        afflictions,
        boons: effects(&data.boons),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_data_is_whole() {
        let data = Sekhema::embedded();
        let effects = || data.afflictions.iter().chain(&data.boons);
        let ids: BTreeSet<_> = effects().map(|e| &e.id).collect();
        assert_eq!(ids.len(), data.afflictions.len() + data.boons.len());
        let names: BTreeSet<_> = effects().map(|e| &e.name).collect();
        assert_eq!(names.len(), ids.len());
        for e in effects() {
            assert!(e.rooms.keys().all(|r| data.room(r).is_some()), "{}", e.id);
            assert!(e.cancelled_by.iter().all(|b| ids.contains(b)), "{}", e.id);
        }
        for a in &data.afflictions {
            assert!((0.5..=10.0).contains(&a.danger), "{}", a.id);
            assert!(!a.tip.is_empty(), "{}", a.id);
        }
        for r in &data.rewards {
            let known = |id| data.affliction(id).is_some();
            assert!(r.useless_with.iter().all(|a| known(a)), "{}", r.id);
        }
    }
}
