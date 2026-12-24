//! What an item filter of the game does with an item: the filter the player
//! chose, or NeverSink's when there is none.
//!
//! A filter is written for items on the ground, and the copied text does not
//! say everything it asks for. What is not known is never guessed: when the
//! answer depends on it, the result is [`Shown::Unknown`].
//! The rules are in docs/adr/0019-item-filter.md.

mod affixes;
mod facts;
mod parse;

use domain::{Item, Rarity};
use facts::{Answer, Facts};
use parse::Block;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use ts_rs::TS;

pub use parse::FilterError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Shown {
    /// With a beam, a sound or an icon on the map.
    Emphasized,
    Plain,
    Hidden,
    Unknown,
}

/// What the filter thinks is good about an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// These modifiers, by their place in `item.mods`.
    Mods(Vec<usize>),
    Base,
}

/// What the rule that decided is about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Why {
    Picked(Picked),
    /// See [`parse::Group::RareBase`].
    RankedBase(u8),
    /// All items of a kind, or something that does not make one better.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FilterVerdict {
    pub shown: Shown,
    /// In the player's words.
    pub label: String,
    /// What the filter looked at, or why its answer is not known.
    pub reason: Option<String>,
    /// The name of the filter.
    pub filter: String,
    #[serde(skip)]
    #[ts(skip)]
    pub picked: Option<Picked>,
}

#[derive(Debug)]
pub struct Filter {
    name: String,
    blocks: Vec<Block>,
}

/// The rule that decides, as far as it matters here.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    shown: Shown,
    why: Why,
}

/// What the rules so far that say `Continue` have set.
#[derive(Debug, Clone, Default, PartialEq)]
struct Style {
    signals: [bool; 3],
    outcome: Option<Outcome>,
}

impl Style {
    fn with(&self, block: &Block, facts: &Facts) -> Self {
        let mut signals = self.signals;
        for (old, new) in signals.iter_mut().zip(block.signals) {
            *old = new.unwrap_or(*old);
        }
        let shown = match () {
            () if !block.show => Shown::Hidden,
            () if signals.contains(&true) => Shown::Emphasized,
            () => Shown::Plain,
        };
        // NeverSink's ranks count also where they only change the colours.
        let why = match (facts.why(block), shown) {
            (Why::Picked(_), Shown::Plain) | (_, Shown::Hidden) => Why::Other,
            (why, _) => why,
        };
        Self {
            signals,
            outcome: Some(Outcome { shown, why }),
        }
    }
}

impl Filter {
    pub fn read(name: &str, text: &str) -> Result<Self, FilterError> {
        Ok(Self {
            name: name.to_owned(),
            blocks: parse::blocks(text)?,
        })
    }

    /// NeverSink's least strict one: a stricter one hides nearly every
    /// identified item, as it expects a look at those before the pickup.
    pub fn neversink() -> &'static Self {
        static FILTER: OnceLock<Filter> = OnceLock::new();
        FILTER.get_or_init(|| {
            Self::read("NeverSink", include_str!("../data/neversink-soft.filter"))
                .expect("embedded filter is valid")
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn rules(&self) -> usize {
        self.blocks.len()
    }

    /// `base` is the English name of the item's base. `None` for uniques, as
    /// a filter only sees their base, and for what nobody wears.
    pub fn judge(&self, item: &Item, base: Option<&str>) -> Option<FilterVerdict> {
        if item.rarity == Rarity::Unique {
            return None;
        }
        let facts = Facts::of(item, base)?;
        let outcomes = self.outcomes(&facts);
        let first = &outcomes[0];
        let sure = outcomes.iter().all(|o| o.shown == first.shown);
        let shown = if sure { first.shown } else { Shown::Unknown };
        // Pointed out either way, but maybe for another reason.
        let same = sure && outcomes.iter().all(|o| o.why == first.why);
        let why = if same { &first.why } else { &Why::Other };
        let picked = match why {
            Why::Picked(picked) => Some(picked.clone()),
            Why::RankedBase(1) => Some(Picked::Base),
            _ => None,
        };
        let label = match shown {
            Shown::Emphasized => "강조됨",
            Shown::Plain => "표시됨",
            Shown::Hidden => "숨김",
            Shown::Unknown => "알 수 없음",
        };
        let reason = match (why, shown) {
            (Why::Picked(Picked::Mods(at)), _) => {
                let lines = at.iter().flat_map(|i| &item.mods[*i].lines);
                let lines: Vec<&str> = lines.map(|l| l.text.as_str()).collect();
                Some(lines.join(", "))
            }
            (Why::Picked(Picked::Base), _) => Some("베이스".to_owned()),
            (Why::RankedBase(n), _) => Some(format!("{n}등급 베이스")),
            (Why::Other, Shown::Unknown) => Some(facts.missing().to_owned()),
            (Why::Other, Shown::Emphasized) => Some("옵션과 관계없음".to_owned()),
            (Why::Other, _) => None,
        };
        Some(FilterVerdict {
            shown,
            label: label.to_owned(),
            reason,
            filter: self.name.clone(),
            picked,
        })
    }

    /// Everything that can happen, given what is not known. Never empty.
    fn outcomes(&self, facts: &Facts) -> Vec<Outcome> {
        let mut found = Vec::new();
        let mut styles = vec![Style::default()];
        for block in &self.blocks {
            let answer = facts.meets(block);
            if answer == Answer::No {
                continue;
            }
            let styled = styles.iter().map(|s| s.with(block, facts));
            let mut next: Vec<Style> = styled.collect();
            if block.goes_on {
                if answer == Answer::Maybe {
                    next.append(&mut styles);
                }
                next.dedup();
                styles = next;
                continue;
            }
            for outcome in next.into_iter().filter_map(|s| s.outcome) {
                if !found.contains(&outcome) {
                    found.push(outcome);
                }
            }
            if answer == Answer::Yes {
                return found;
            }
        }
        // The game shows what no rule is about.
        let plain = Outcome {
            shown: Shown::Plain,
            why: Why::Other,
        };
        let rest = styles
            .into_iter()
            .map(|s| s.outcome.unwrap_or(plain.clone()));
        found.extend(rest);
        found
    }
}
