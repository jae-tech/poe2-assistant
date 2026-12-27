//! The passives a character has, as the game's log tells, next to the ones of
//! the build file.

use build_file::BuildPassive;
use game_log::Happening;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The first point comes with this level, so a log that has it has them all.
const FIRST_POINT: u32 = 2;
/// Nobody leaves more points than this unused. The log must have a gap.
const MOST_UNSPENT: u32 = 10;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Taken {
    pub ids: BTreeSet<String>,
    /// The lowest level-up the log had.
    pub since: Option<u32>,
}

impl Taken {
    /// Brings it up to date. The same history can be told again: what counts
    /// is what happened to a passive last. A log that was emptied goes on from
    /// what is known. True if anything changed.
    pub fn learn(&mut self, history: &[Happening]) -> bool {
        let before = self.clone();
        for happening in history {
            match happening {
                Happening::Level(FIRST_POINT) => {
                    // A new character, maybe under the name of an old one.
                    self.ids.clear();
                    self.since = Some(FIRST_POINT);
                }
                Happening::Level(n) => {
                    self.since = Some(self.since.map_or(*n, |s| s.min(*n)));
                }
                Happening::Passive { id, taken: true } => {
                    self.ids.insert(id.clone());
                }
                Happening::Passive { id, taken: false } => {
                    self.ids.remove(id);
                }
                _ => {}
            }
        }
        *self != before
    }

    /// How many are not ascendancy passives.
    pub fn ordinary(&self) -> u32 {
        self.ids.iter().filter(|id| !is_ascendancy(id)).count() as u32
    }

    /// How many more there are than `points` can have bought. They were given
    /// back unnoticed, or belong to one weapon set only.
    pub fn surplus(&self, points: u32) -> u32 {
        self.ordinary().saturating_sub(points)
    }

    /// The points left, out of `points` that the character has had at least.
    /// `None` when passives seem to be missing in the log.
    pub fn unspent(&self, points: u32) -> Option<u32> {
        let used = self.ordinary();
        let left = points.saturating_sub(used);
        let whole = self.since.is_some_and(|n| n <= FIRST_POINT);
        (whole && used > 0 && left <= MOST_UNSPENT).then_some(left)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Compared<'a> {
    /// What the points spent outside the build should have bought.
    pub missing: Vec<&'a BuildPassive>,
    /// What comes after that.
    pub next: Vec<&'a BuildPassive>,
    /// Taken, but not part of the build.
    pub extra: Vec<&'a str>,
}

/// Goes by the build's order, as the levels in a build file can be ahead of the
/// points a character really gets. The order itself is up to the player: as long
/// as every passive taken is part of the build, none is missing. Neither is one
/// for each of the `surplus` passives, which cost no point.
pub fn compare<'a>(
    build: &'a [BuildPassive],
    taken: &'a BTreeSet<String>,
    level: u32,
    surplus: u32,
) -> Compared<'a> {
    let mut plan: Vec<&BuildPassive> = Vec::new();
    for p in build.iter().filter(|p| p.max_level >= level) {
        if !plan.iter().any(|known| known.id == p.id) {
            plan.push(p);
        }
    }
    // Stable, so the author's order stays within a level.
    plan.sort_by_key(|p| p.min_level);

    let extra = taken.iter().map(String::as_str);
    let extra: Vec<_> = extra
        .filter(|id| !plan.iter().any(|p| p.id == *id))
        .collect();
    let (mut missing, mut next) = (Vec::new(), Vec::new());
    for ascendancy in [false, true] {
        let astray = extra.iter().filter(|id| is_ascendancy(id) == ascendancy);
        let free = if ascendancy { 0 } else { surplus as usize };
        let astray = astray.count().saturating_sub(free);
        let plan = plan.iter().filter(|p| p.ascendancy == ascendancy);
        let left = plan.filter(|p| !taken.contains(&p.id));
        for (at, p) in left.enumerate() {
            let list = if at < astray { &mut missing } else { &mut next };
            list.push(*p);
        }
    }
    Compared {
        extra,
        missing,
        next,
    }
}

fn is_ascendancy(id: &str) -> bool {
    id.starts_with("Ascendancy")
}
