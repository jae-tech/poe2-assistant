//! What each room is likely to cost this character, and which one is best.

use super::{Effect, Honour, Sekhema, SekhemaRoom, SekhemaRun, UNKNOWN};
use crate::{Build, Risk};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WeighedRoom {
    pub label: String,
    pub reward: Option<String>,
    /// The affliction's name and the game's words for it.
    pub affliction: Option<String>,
    pub affliction_text: String,
    pub sure: bool,
    pub risk: Risk,
    pub reasons: Vec<String>,
    pub best: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SekhemaVerdict {
    pub headline: String,
    /// In the order they were read.
    pub rooms: Vec<WeighedRoom>,
}

/// Two rooms closer than this are called equal.
const CLOSE: f64 = 0.7;
/// A room or affliction the map does not name may be any of them.
const HIDDEN_ROOM: f64 = 3.8;
const HIDDEN_AFFLICTION: f64 = 4.0;
/// What a random minor boon is worth.
const MINOR_BOON: f64 = 2.5;
/// What a random minor affliction costs.
const MINOR_AFFLICTION: f64 = 3.5;

/// The danger of the room itself, with what is and will be in effect there.
fn room_danger(room: &SekhemaRoom, run: &SekhemaRun, reasons: &mut Vec<String>) -> f64 {
    let data = Sekhema::embedded();
    let Some(kind) = room.kind.as_deref().and_then(|k| data.room(k)) else {
        reasons.push("방의 종류를 알 수 없습니다.".to_owned());
        return HIDDEN_ROOM;
    };
    reasons.push(kind.tip.clone());
    let mut danger = kind.danger;
    for e in run.held.iter().filter_map(|h| data.effect(h)) {
        if cancelled(e, run) {
            continue;
        }
        if let Some(more) = e.rooms.get(&kind.id) {
            danger += more;
            let how = if *more > 0.0 {
                "더 위험"
            } else {
                "더 안전"
            };
            reasons.push(format!("적용 중인 {}: 이 방이 {how}합니다.", e.name));
        }
    }
    danger.max(0.5)
}

fn cancelled(e: &Effect, run: &SekhemaRun) -> bool {
    e.cancelled_by.iter().any(|b| run.holds(b))
}

fn affliction_cost(
    room: &SekhemaRoom,
    run: &SekhemaRun,
    build: &Build,
    reasons: &mut Vec<String>,
) -> f64 {
    let data = Sekhema::embedded();
    let Some(id) = room.affliction.as_deref() else {
        return 0.0;
    };
    let known = data.affliction(id);
    let is_minor = known.is_some_and(|a| !a.major);
    if is_minor && run.holds("dekharas_necklace") {
        reasons.push("데카라의 목걸이가 있어 이 고난을 받지 않습니다.".to_owned());
        return 0.0;
    }
    if run.holds("crystal_shard") {
        reasons.push("수정 파편이 있어 이 고난이 보조 은혜로 바뀝니다.".to_owned());
        return -MINOR_BOON;
    }
    let doubled = if run.holds("myriad_aspersions") {
        reasons.push("중상모략 때문에 보조 고난을 하나 더 받습니다.".to_owned());
        MINOR_AFFLICTION
    } else {
        0.0
    };
    let Some(a) = known else {
        debug_assert_eq!(id, UNKNOWN);
        reasons.push("어떤 고난인지 알 수 없습니다.".to_owned());
        return HIDDEN_AFFLICTION + doubled;
    };
    if run.holds(&a.id) {
        reasons.push(format!("{}: 이미 적용 중입니다.", a.name));
        return doubled;
    }
    if cancelled(a, run) {
        reasons.push(format!(
            "{}: 가진 은혜 덕분에 영향이 거의 없습니다.",
            a.name
        ));
        return doubled;
    }
    reasons.push(format!("{}: {}", a.name, a.tip));
    let mut cost = a.danger;
    for x in a.adjust.iter().filter(|x| build.has(x.when)) {
        cost *= x.times;
        reasons.push(x.why.clone());
    }
    // It is in effect in this very room too.
    let here = room.kind.as_ref().and_then(|k| a.rooms.get(k));
    cost.min(10.0) + here.copied().unwrap_or(0.0) + doubled
}

fn reward_value(room: &SekhemaRoom, run: &SekhemaRun, reasons: &mut Vec<String>) -> f64 {
    let data = Sekhema::embedded();
    let Some(r) = room.reward.as_deref().and_then(|r| data.reward(r)) else {
        return 0.0;
    };
    let held = |id: &&String| run.holds(id) || room.affliction.as_ref() == Some(*id);
    let spoiled = r.useless_with.iter().find(held);
    if let Some(a) = spoiled.and_then(|id| data.affliction(id)) {
        reasons.push(format!("{}: {} 때문에 쓸모가 없습니다.", r.name, a.name));
        return 0.0;
    }
    reasons.push(format!("{}: {}", r.name, r.why));
    let value = r.value[match run.honour {
        Honour::Much => 0,
        Honour::Some => 1,
        Honour::Little => 2,
    }];
    if r.is_shrine() && run.holds("costly_aid") && !run.holds("dekharas_necklace") {
        reasons.push("비싼 원조 때문에 성소를 쓰면 보조 고난을 받습니다.".to_owned());
        return value - MINOR_AFFLICTION;
    }
    value
}

fn risk(danger: f64) -> Risk {
    match danger {
        d if d < 4.0 => Risk::Low,
        d if d < 7.5 => Risk::Medium,
        d if d < 11.0 => Risk::High,
        _ => Risk::Extreme,
    }
}

pub fn weigh(run: &SekhemaRun, build: &Build) -> SekhemaVerdict {
    let data = Sekhema::embedded();
    let mut order = Vec::new();
    let mut rooms = Vec::new();
    for (index, room) in run.offered.iter().enumerate() {
        let mut reasons = Vec::new();
        // The less honour is left, the more the next room matters.
        let pressing = match run.honour {
            Honour::Much => 0.9,
            Honour::Some => 1.1,
            Honour::Little => 1.5,
        };
        let danger = room_danger(room, run, &mut reasons) * pressing
            + affliction_cost(room, run, build, &mut reasons);
        let value = reward_value(room, run, &mut reasons);
        order.push((index, danger - value));
        let affliction = room.affliction.as_deref();
        let named = affliction.and_then(|a| data.affliction(a));
        let kind = room.kind.as_deref().and_then(|k| data.room(k));
        let reward = room.reward.as_deref().and_then(|r| data.reward(r));
        rooms.push(WeighedRoom {
            label: kind.map_or("알 수 없는 방".to_owned(), |k| k.name.clone()),
            reward: reward.map(|r| r.name.clone()),
            affliction: affliction
                .map(|_| named.map_or("미확인 고난".to_owned(), |a| a.name.clone())),
            affliction_text: named.map_or(String::new(), |a| a.text.clone()),
            sure: room.sure,
            risk: risk(danger),
            reasons,
            best: false,
        });
    }
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let headline = match order[..] {
        [] => "읽은 방이 없습니다.".to_owned(),
        _ if rooms.iter().any(|r| !r.sure) => "확인이 필요한 방이 있습니다.".to_owned(),
        [_] => "방 1개를 읽었습니다.".to_owned(),
        [(first, a), (second, b), ..] => {
            rooms[first].best = true;
            if b - a < CLOSE {
                rooms[second].best = true;
                format!(
                    "추천: {} 또는 {}",
                    title(&rooms, first),
                    title(&rooms, second)
                )
            } else {
                format!("추천: {}", title(&rooms, first))
            }
        }
    };
    SekhemaVerdict { headline, rooms }
}

/// Rooms of the same kind are told apart by what is in them.
fn title(rooms: &[WeighedRoom], index: usize) -> String {
    let room = &rooms[index];
    let alike = rooms.iter().filter(|r| r.label == room.label).count() > 1;
    let what = match (&room.affliction, &room.reward) {
        (Some(a), _) => a.as_str(),
        (None, Some(r)) => r.as_str(),
        (None, None) => "고난 없음",
    };
    if alike {
        format!("{} ({what})", room.label)
    } else {
        room.label.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{EquipSlot, Equipment};

    fn room(kind: &str, reward: Option<&str>, affliction: Option<&str>) -> SekhemaRoom {
        SekhemaRoom {
            kind: Some(kind.into()),
            reward: reward.map(str::to_owned),
            affliction: affliction.map(str::to_owned),
            sure: true,
        }
    }

    fn run(offered: Vec<SekhemaRoom>, held: &[&str]) -> SekhemaRun {
        SekhemaRun {
            offered,
            held: held.iter().map(|h| (*h).to_owned()).collect(),
            honour: Honour::Much,
        }
    }

    fn best(run: &SekhemaRun) -> Vec<usize> {
        let rooms = weigh(run, &Build::default()).rooms;
        let best = rooms.iter().enumerate().filter(|r| r.1.best);
        best.map(|r| r.0).collect()
    }

    fn plain() -> Vec<SekhemaRoom> {
        ["gauntlet", "chalice", "ritual"]
            .map(|k| room(k, None, None))
            .into()
    }

    #[test]
    fn a_gauntlet_is_the_last_choice_unless_its_traps_are_off() {
        let all = run(plain(), &[]);
        assert!(!best(&all).contains(&0) && best(&all).contains(&2));
        let two = || vec![room("gauntlet", None, None), room("hourglass", None, None)];
        assert_eq!(best(&run(two(), &[])), [1]);
        assert_eq!(best(&run(two(), &["imperial_seal"])), [0]);
    }

    #[test]
    fn a_ruinous_affliction_outweighs_the_room() {
        let rooms = vec![
            room("ritual", Some("key_gold"), Some("orb_of_negation")),
            room("gauntlet", None, None),
        ];
        let v = weigh(&run(rooms, &[]), &Build::default());
        assert!(v.rooms[1].best && !v.rooms[0].best);
        assert_eq!(v.headline, "추천: 건틀릿 시련");
        assert!(v.rooms[0].reasons.iter().any(|r| r.contains("유물")));
    }

    #[test]
    fn little_honour_makes_a_shrine_worth_more_than_a_key() {
        let rooms = vec![
            room("chalice", Some("key_gold"), None),
            room("chalice", Some("shrine_heal"), None),
        ];
        let mut r = run(rooms, &[]);
        assert_eq!(best(&r), [0]);
        r.honour = Honour::Little;
        assert_eq!(best(&r), [1]);
        let v = weigh(&r, &Build::default());
        assert_eq!(v.headline, "추천: 성배 시련 (명예 회복 성소)");
        // Nothing can be restored with this one.
        r.held.push("branded_balbalakh".into());
        assert!(best(&r).contains(&0));
    }

    #[test]
    fn boons_that_stop_afflictions_count() {
        let rooms = || {
            vec![
                room("ritual", None, Some("blunt_sword")),
                room("escape", None, None),
            ]
        };
        assert_eq!(best(&run(rooms(), &[])), [1]);
        assert_eq!(best(&run(rooms(), &["dekharas_necklace"])), [0]);
        assert_eq!(best(&run(rooms(), &["crystal_shard"])), [0]);
    }

    #[test]
    fn a_defence_the_character_does_not_use_can_go() {
        const BODY: &str = "Item Class: Body Armours\nRarity: Normal\nIron Cuirass\n--------\nArmour: 300\n--------\nItem Level: 60\n";
        let body = item_parser::parse(BODY).unwrap();
        let worn = Equipment::from([(EquipSlot::Body, body)]);
        let build = Build::of(None, &worn);
        assert_eq!(build.sekhema_labels(), ["방어도 위주"]);
        let rooms = vec![
            room("chalice", None, Some("sharpened_arrowhead")),
            room("chalice", None, Some("iron_manacles")),
        ];
        let v = weigh(&run(rooms, &[]), &build);
        assert!(v.rooms[1].best && !v.rooms[0].best);
        assert_eq!(v.headline, "추천: 성배 시련 (철제 수갑)");
    }

    #[test]
    fn nothing_is_recommended_from_one_room_or_a_doubtful_one() {
        assert!(best(&run(vec![room("ritual", None, None)], &[])).is_empty());
        let mut r = run(plain(), &[]);
        r.offered[1].sure = false;
        assert!(best(&r).is_empty());
        assert!(best(&run(Vec::new(), &[])).is_empty());
    }
}
