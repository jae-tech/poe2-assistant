//! What the player has chosen in the running trial, and what is on offer.

use crate::{Reading, Trial};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The game always offers this many.
pub const OFFERS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Choice {
    pub id: String,
    /// Counts from 1.
    pub step: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Offered {
    pub id: String,
    pub step: usize,
    /// Read without doubt, or confirmed by the player.
    pub sure: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Run {
    /// In the order they were first chosen.
    pub taken: Vec<Choice>,
    pub offered: Vec<Offered>,
}

/// What became of the choices read with one press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    Nothing,
    /// They were added to the ones on offer.
    Joined,
    /// They are the next room's: the last room's choice was not recorded.
    Replaced,
    /// Every one of them is in effect already.
    InEffect,
    /// More than the game offers, so it was some other list.
    TooMany,
}

impl Run {
    pub fn step_of(&self, id: &str) -> Option<usize> {
        self.taken.iter().find(|t| t.id == id).map(|t| t.step)
    }

    /// Drops what this version does not know.
    pub fn checked(mut self) -> Self {
        let known = |id: &str, step: usize| {
            let steps = Trial::embedded().find(id).map_or(0, |m| m.steps.len());
            (1..=steps).contains(&step)
        };
        let mut seen = Vec::new();
        self.taken.retain(|t| {
            let new = !seen.contains(&t.id);
            seen.push(t.id.clone());
            new && known(&t.id, t.step)
        });
        seen.clear();
        self.offered.retain(|o| {
            let new = !seen.contains(&o.id);
            seen.push(o.id.clone());
            new && known(&o.id, o.step)
        });
        self.offered.truncate(OFFERS);
        self
    }

    /// Takes what one press has read. The game shows each choice's text only
    /// under the mouse, so three presses may be needed.
    pub fn add(&mut self, read: &[Reading]) -> Added {
        if read.is_empty() {
            return Added::Nothing;
        }
        let offers: Vec<Offered> = read
            .iter()
            // The game offers only a higher step of what is in effect.
            .filter(|r| self.step_of(&r.id).is_none_or(|have| r.step > have))
            .map(|r| Offered {
                id: r.id.clone(),
                step: r.step,
                sure: r.sure,
            })
            .collect();
        if offers.is_empty() {
            return Added::InEffect;
        }
        if offers.len() > OFFERS {
            return Added::TooMany;
        }
        let is_new = |o: &&Offered| self.offered.iter().all(|old| old.id != o.id);
        if self.offered.len() + offers.iter().filter(is_new).count() > OFFERS {
            self.offered = offers;
            return Added::Replaced;
        }
        for o in offers {
            match self.offered.iter_mut().find(|old| old.id == o.id) {
                // A doubtful reading does not undo what the player confirmed.
                Some(old) if o.sure || !old.sure => *old = o,
                Some(_) => {}
                None => self.offered.push(o),
            }
        }
        Added::Joined
    }

    /// Records the player's own choice in the game.
    pub fn choose(&mut self, index: usize) -> Result<(), String> {
        let chosen = self
            .offered
            .get(index)
            .cloned()
            .ok_or("선택지를 찾을 수 없습니다.")?;
        // These raise everything chosen before.
        if ["wager_current", "wager_chaos_all"].contains(&chosen.id.as_str()) {
            for t in &mut self.taken {
                let steps = Trial::embedded().find(&t.id).map_or(1, |m| m.steps.len());
                t.step = (t.step + 1).min(steps);
            }
        }
        match self.taken.iter_mut().find(|t| t.id == chosen.id) {
            Some(t) => t.step = chosen.step,
            None => self.taken.push(Choice {
                id: chosen.id,
                step: chosen.step,
            }),
        }
        self.offered.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(id: &str, step: usize) -> Reading {
        Reading {
            id: id.into(),
            step,
            sure: true,
        }
    }

    fn offered(run: &Run) -> Vec<(&str, usize)> {
        run.offered.iter().map(|o| (&*o.id, o.step)).collect()
    }

    #[test]
    fn three_presses_gather_the_three_choices() {
        let mut run = Run::default();
        assert_eq!(run.add(&[]), Added::Nothing);
        for id in ["drought", "blood_mist", "drought", "deadly_monsters"] {
            assert_eq!(run.add(&[seen(id, 1)]), Added::Joined);
        }
        assert_eq!(
            offered(&run),
            [("drought", 1), ("blood_mist", 1), ("deadly_monsters", 1)]
        );
        run.choose(0).unwrap();
        assert_eq!(run.step_of("drought"), Some(1));
        assert!(run.offered.is_empty());
        assert!(run.choose(0).is_err());
    }

    #[test]
    fn a_fourth_choice_belongs_to_the_next_room() {
        let mut run = Run::default();
        run.add(&["drought", "blood_mist", "deadly_monsters"].map(|id| seen(id, 1)));
        assert_eq!(run.add(&[seen("temple_traps", 1)]), Added::Replaced);
        assert_eq!(offered(&run), [("temple_traps", 1)]);
    }

    #[test]
    fn what_is_in_effect_is_offered_only_at_a_higher_step() {
        let mut run = Run::default();
        run.add(&[seen("drought", 2)]);
        run.choose(0).unwrap();
        assert_eq!(run.add(&[seen("drought", 2)]), Added::InEffect);
        assert_eq!(run.add(&[seen("drought", 3)]), Added::Joined);
        run.choose(0).unwrap();
        assert_eq!(run.taken.len(), 1);
        assert_eq!(run.step_of("drought"), Some(3));
    }

    #[test]
    fn a_long_list_is_not_an_offer() {
        let mut run = Run::default();
        let all = ["drought", "blood_mist", "deadly_monsters", "temple_traps"];
        assert_eq!(run.add(&all.map(|id| seen(id, 1))), Added::TooMany);
        assert!(run.offered.is_empty());
    }

    #[test]
    fn a_doubtful_reading_does_not_undo_a_confirmed_one() {
        let mut run = Run::default();
        run.add(&[seen("drought", 3)]);
        let doubtful = Reading {
            sure: false,
            ..seen("drought", 1)
        };
        run.add(&[doubtful]);
        assert_eq!(offered(&run), [("drought", 3)]);
    }

    #[test]
    fn a_wager_can_raise_everything() {
        let mut run = Run::default();
        for id in ["drought", "blood_mist", "wager_current"] {
            run.add(&[seen(id, 1)]);
            run.choose(0).unwrap();
        }
        assert_eq!(run.step_of("drought"), Some(2));
        assert_eq!(run.step_of("blood_mist"), Some(1));
    }

    #[test]
    fn a_stored_run_from_another_version_stays_usable() {
        let stored = r#"{"taken":[{"id":"gone","step":1},{"id":"drought","step":9},
            {"id":"blood_mist","step":1},{"id":"blood_mist","step":1}],"offered":[{"id":"drought","step":0,"sure":true}]}"#;
        let run: Run = serde_json::from_str(stored).unwrap();
        let run = run.checked();
        assert_eq!(run.taken.len(), 1);
        assert!(run.offered.is_empty());
    }
}
