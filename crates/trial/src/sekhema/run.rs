//! The rooms on offer and what is in effect in the running trial.

use super::{Seen, SeenRoom, Sekhema, UNKNOWN};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The map never leads from one room to more than this.
pub const MOST: usize = 4;

/// How much honour is left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Honour {
    #[default]
    Much,
    Some,
    Little,
}

impl Honour {
    fn of(part: f64) -> Self {
        match part {
            p if p >= 0.65 => Self::Much,
            p if p >= 0.35 => Self::Some,
            _ => Self::Little,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SekhemaRoom {
    /// `None` when the map does not say.
    pub kind: Option<String>,
    pub reward: Option<String>,
    pub affliction: Option<String>,
    /// Read without doubt, or confirmed by the player.
    pub sure: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SekhemaRun {
    pub offered: Vec<SekhemaRoom>,
    /// The boons and afflictions in effect.
    pub held: Vec<String>,
    pub honour: Honour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SekhemaAdded {
    Joined,
    /// They are the next rooms: the last choice was not recorded.
    Replaced,
    /// Only the list of what is in effect was on the screen.
    HeldOnly,
}

impl SekhemaRun {
    pub fn holds(&self, id: &str) -> bool {
        self.held.iter().any(|h| h == id)
    }

    /// Drops what this version does not know.
    pub fn checked(mut self) -> Self {
        let data = Sekhema::embedded();
        for r in &mut self.offered {
            r.kind.take_if(|k| data.room(k).is_none());
            r.reward.take_if(|w| data.reward(w).is_none());
            r.affliction
                .take_if(|a| a != UNKNOWN && data.affliction(a).is_none());
        }
        self.offered.truncate(MOST);
        let mut seen = Vec::new();
        self.held.retain(|h| {
            let new = !seen.contains(h);
            seen.push(h.clone());
            new && data.effect(h).is_some()
        });
        self
    }

    /// Takes what one press has read. The map describes only the room under
    /// the mouse, so there is a press for each.
    pub fn add(&mut self, seen: Seen) -> SekhemaAdded {
        self.honour = seen.honour.map_or(self.honour, Honour::of);
        for h in seen.held {
            if !self.holds(&h) {
                self.held.push(h);
            }
        }
        if seen.rooms.is_empty() {
            return SekhemaAdded::HeldOnly;
        }
        // Nothing is wrong with a room whose kind the smoke hides.
        let hides = self.holds("red_smoke") || self.holds("veiled_sight");
        let mut added = SekhemaAdded::Joined;
        for room in seen.rooms {
            let room = SekhemaRoom {
                sure: room.sure && (room.kind.is_some() || hides),
                ..SekhemaRoom::from(room)
            };
            let same = |old: &&mut SekhemaRoom| {
                let is = (&old.kind, &old.reward, &old.affliction)
                    == (&room.kind, &room.reward, &room.affliction);
                // A second look at what was not clear the first time.
                is || (!old.sure && old.kind == room.kind && old.reward == room.reward)
            };
            if let Some(old) = self.offered.iter_mut().find(same) {
                if room.sure || !old.sure {
                    *old = room;
                }
                continue;
            }
            if self.offered.len() == MOST {
                self.offered.clear();
                added = SekhemaAdded::Replaced;
            }
            self.offered.push(room);
        }
        added
    }

    /// Records the player's own choice in the game: its affliction is in
    /// effect from now on.
    pub fn choose(&mut self, index: usize) -> Result<(), String> {
        let chosen = self
            .offered
            .get(index)
            .cloned()
            .ok_or("방을 찾을 수 없습니다.")?;
        let affliction = chosen.affliction.filter(|a| a != UNKNOWN);
        if let Some(a) = affliction.and_then(|a| Sekhema::embedded().affliction(&a)) {
            if !a.major && self.holds("dekharas_necklace") {
                // The necklace keeps it away.
            } else if self.holds("crystal_shard") {
                self.held.retain(|h| h != "crystal_shard");
            } else if !self.holds(&a.id) {
                self.held.push(a.id.clone());
            }
        }
        self.offered.clear();
        Ok(())
    }
}

impl From<SeenRoom> for SekhemaRoom {
    fn from(r: SeenRoom) -> Self {
        Self {
            kind: r.kind,
            reward: r.reward,
            affliction: r.affliction,
            sure: r.sure,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(kind: &str, affliction: Option<&str>) -> Seen {
        Seen {
            rooms: vec![SeenRoom {
                kind: Some(kind.into()),
                reward: None,
                affliction: affliction.map(str::to_owned),
                sure: true,
            }],
            ..Seen::default()
        }
    }

    #[test]
    fn each_press_adds_a_room_once() {
        let mut run = SekhemaRun::default();
        for kind in ["ritual", "chalice", "ritual"] {
            assert_eq!(run.add(seen(kind, None)), SekhemaAdded::Joined);
        }
        assert_eq!(run.offered.len(), 2);
        // Another room of the same kind is another room.
        run.add(seen("ritual", Some("blunt_sword")));
        assert_eq!(run.offered.len(), 3);
        run.add(seen("escape", None));
        let added = run.add(seen("gauntlet", None));
        assert_eq!((added, run.offered.len()), (SekhemaAdded::Replaced, 1));
    }

    #[test]
    fn a_second_look_replaces_a_doubtful_room() {
        let mut run = SekhemaRun::default();
        let mut blurred = seen("ritual", Some("blunt_sword"));
        blurred.rooms[0].sure = false;
        run.add(blurred.clone());
        run.add(seen("ritual", Some("honed_claws")));
        assert_eq!(run.offered.len(), 1);
        assert_eq!(run.offered[0].affliction.as_deref(), Some("honed_claws"));
        // But not the other way round.
        blurred.rooms[0].affliction = Some("honed_claws".into());
        run.add(blurred);
        assert!(run.offered[0].sure);
    }

    #[test]
    fn a_chosen_rooms_affliction_stays() {
        let mut run = SekhemaRun::default();
        run.add(seen("ritual", Some("blunt_sword")));
        run.choose(0).unwrap();
        assert_eq!(run.held, ["blunt_sword"]);
        assert!(run.offered.is_empty() && run.choose(0).is_err());
        run.add(seen("ritual", Some(UNKNOWN)));
        run.choose(0).unwrap();
        assert_eq!(run.held.len(), 1);
    }

    #[test]
    fn boons_keep_afflictions_away() {
        let mut run = SekhemaRun {
            held: vec!["dekharas_necklace".into(), "crystal_shard".into()],
            ..SekhemaRun::default()
        };
        run.add(seen("ritual", Some("blunt_sword")));
        run.choose(0).unwrap();
        assert_eq!(run.held.len(), 2);
        run.add(seen("ritual", Some("orb_of_negation")));
        run.choose(0).unwrap();
        assert_eq!(run.held, ["dekharas_necklace"]);
    }

    #[test]
    fn a_kind_the_smoke_hides_is_no_doubt() {
        let hidden = || {
            let mut s = seen("", Some("blunt_sword"));
            s.rooms[0].kind = None;
            s
        };
        let mut run = SekhemaRun::default();
        run.add(hidden());
        assert!(!run.offered[0].sure);
        run = SekhemaRun::default();
        run.held.push("red_smoke".into());
        run.add(hidden());
        assert!(run.offered[0].sure);
    }

    #[test]
    fn honour_and_the_list_are_taken_over() {
        let mut run = SekhemaRun::default();
        let list = Seen {
            held: vec!["red_smoke".into()],
            honour: Some(0.2),
            ..Seen::default()
        };
        assert_eq!(run.add(list), SekhemaAdded::HeldOnly);
        assert!(run.holds("red_smoke") && run.honour == Honour::Little);
    }

    #[test]
    fn a_stored_run_from_another_version_stays_usable() {
        let stored = r#"{"offered":[{"kind":"gone","reward":"merchant","affliction":"unknown","sure":true}],
            "held":["gone","red_smoke","red_smoke"],"honour":"some"}"#;
        let run: SekhemaRun = serde_json::from_str(stored).unwrap();
        let run = run.checked();
        assert_eq!(run.held, ["red_smoke"]);
        assert_eq!(run.offered[0].kind, None);
        assert_eq!(run.offered[0].affliction.as_deref(), Some(UNKNOWN));
    }
}
