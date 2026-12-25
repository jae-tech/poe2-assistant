//! The three choices before each room of the Trial of Chaos: finding them in
//! text read from the screen, and weighing them for the player's build.
//!
//! The choices are in `data/trial.json`. How dangerous each one is, is a
//! guess that no play has confirmed; see docs/adr/0011-trial-choices.md.
//!
//! The rooms and relics of the Trial of the Sekhemas are in modules of their
//! own; see docs/adr/0021-sekhemas.md.

mod read;
pub mod relics;
mod run;
pub mod sekhema;
mod weigh;

pub use read::{Reading, read};
pub use run::{Added, Choice, Offered, Run};
pub use weigh::{Build, Offer, Risk, Trait, Verdict, weigh};

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use ts_rs::TS;

#[derive(Debug, Clone, Deserialize)]
pub struct Step {
    /// The game's own grade, which skips numbers where there are few steps.
    pub tier: u32,
    /// The words on the screen.
    pub text: String,
    /// From 0 to 10.
    danger: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct Adjust {
    when: Trait,
    times: f64,
    why: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Modifier {
    pub id: String,
    pub name: String,
    /// A bargain that changes the rewards too.
    #[serde(default)]
    pub wager: bool,
    /// Whether the game writes II and so on after the name.
    #[serde(default = "yes")]
    numbered: bool,
    pub steps: Vec<Step>,
    tip: String,
    #[serde(default)]
    adjust: Vec<Adjust>,
}

fn yes() -> bool {
    true
}

/// `step` counts from 1.
const ROMAN: [&str; 5] = ["I", "II", "III", "IV", "V"];

impl Modifier {
    pub fn label(&self, step: usize) -> String {
        if self.steps.len() < 2 {
            return self.name.clone();
        }
        format!("{} {}", self.name, ROMAN[step - 1])
    }

    fn step(&self, step: usize) -> &Step {
        &self.steps[step - 1]
    }
}

#[derive(Debug, Deserialize)]
struct Pair {
    both: [String; 2],
    more: f64,
    why: String,
}

#[derive(Debug, Deserialize)]
pub struct Trial {
    /// The game version the choices are from.
    pub patch: String,
    pub checked: String,
    pub modifiers: Vec<Modifier>,
    pairs: Vec<Pair>,
}

impl Trial {
    pub fn embedded() -> &'static Self {
        static DATA: LazyLock<Trial> = LazyLock::new(|| {
            serde_json::from_str(include_str!("../data/trial.json"))
                .expect("trial.json is checked by the tests")
        });
        &DATA
    }

    pub fn find(&self, id: &str) -> Option<&Modifier> {
        self.modifiers.iter().find(|m| m.id == id)
    }
}

/// One modifier for the lists the player corrects a reading with.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub wager: bool,
    /// The label of each step.
    pub steps: Vec<String>,
}

pub fn known() -> Vec<Known> {
    let known = |m: &Modifier| Known {
        id: m.id.clone(),
        name: m.name.clone(),
        wager: m.wager,
        steps: (1..=m.steps.len()).map(|s| m.label(s)).collect(),
    };
    Trial::embedded().modifiers.iter().map(known).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_data_is_whole() {
        let data = Trial::embedded();
        let ids: BTreeSet<_> = data.modifiers.iter().map(|m| &m.id).collect();
        assert_eq!(ids.len(), data.modifiers.len());
        assert_eq!(data.modifiers.iter().filter(|m| !m.wager).count(), 33);
        for m in &data.modifiers {
            assert!((1..=ROMAN.len()).contains(&m.steps.len()), "{}", m.id);
            assert!(m.steps.is_sorted_by(|a, b| a.tier < b.tier), "{}", m.id);
            assert!(m.steps.is_sorted_by(|a, b| a.danger < b.danger), "{}", m.id);
            assert!(m.steps.iter().all(|s| (0.0..=10.0).contains(&s.danger)));
        }
        for p in &data.pairs {
            assert!(p.both.iter().all(|id| ids.contains(id)), "{:?}", p.both);
        }
    }
}
