//! Finds rooms of the trial map in text read from the screen.
//!
//! The map describes the room under the mouse: its kind, what waits in it and
//! `입장 시 … 고난 획득`. No capture of the real screen was at hand, so nothing
//! here relies on where these stand; see docs/adr/0021-sekhemas.md.

use super::{Effect, Reward, Sekhema, UNKNOWN};
use crate::read::{blocks, closest, letters, tokens};
use domain::ScreenLine;

/// One room as far as it could be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeenRoom {
    pub kind: Option<String>,
    pub reward: Option<String>,
    pub affliction: Option<String>,
    pub sure: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    pub rooms: Vec<SeenRoom>,
    /// The boons and afflictions of the list of those in effect.
    pub held: Vec<String>,
    /// What is left of the honour, from 0 to 1.
    pub honour: Option<f64>,
}

impl Seen {
    pub fn is_empty(&self) -> bool {
        self.rooms.is_empty() && self.held.is_empty() && self.honour.is_none()
    }
}

/// How much of a text has to be there.
const ENOUGH: f64 = 0.75;
/// Below this a reading is doubtful even when nothing else comes close.
const CLEAR: f64 = 0.85;
/// The next best has to be this much worse.
const APART: f64 = 0.08;
/// How much of a line has to be a part of what was found.
const EXPLAINED: f64 = 0.6;
/// Descriptions shorter than this also occur elsewhere, as on relics.
const TELLING: usize = 14;

struct Block {
    lines: Vec<Vec<char>>,
    all: Vec<char>,
    x: f64,
    y: f64,
}

fn plain(text: &str) -> Vec<char> {
    letters(&tokens(text))
}

fn score(pattern: &str, text: &[char]) -> f64 {
    closest(&plain(pattern), text).map_or(0.0, |p| p.score)
}

/// The best of `all`, and whether it stands out. Of two that fit equally, one
/// contains the other, and the longer one is meant.
fn best<'a, T>(all: impl Iterator<Item = (&'a T, f64, usize)>) -> Option<(&'a T, bool)> {
    let mut fits: Vec<_> = all.filter(|f| f.1 >= ENOUGH).collect();
    fits.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)));
    let first = fits.first()?;
    let rival = fits.iter().skip(1).find(|f| f.2 >= first.2);
    let stands_out = rival.is_none_or(|r| first.1 - r.1 >= APART);
    Some((first.0, first.1 >= CLEAR && stands_out))
}

/// How well a line consists of `name` and nothing else.
fn as_line(name: &str, block: &Block) -> f64 {
    let name = plain(name);
    let fits = |line: &&Vec<char>| line.len() <= name.len() + 1;
    let scores = block.lines.iter().filter(fits).map(|line| {
        let score = closest(&name, line).map_or(0.0, |p| p.score);
        // One wrong letter of a short name makes another word.
        if name.len() < 4 && score < 1.0 {
            0.0
        } else {
            score
        }
    });
    scores.fold(0.0, f64::max)
}

fn kind(block: &Block) -> Option<(String, bool)> {
    let rooms = &Sekhema::embedded().rooms;
    let scored = rooms.iter().map(|r| {
        let name = plain(&r.name);
        let inside = block.all.windows(name.len()).any(|w| w == name);
        let score = if inside { 1.0 } else { as_line(&r.name, block) };
        (r, score, name.len())
    });
    // The names share half of their letters: one wrong letter is no doubt,
    // two are.
    let mut fits: Vec<_> = scored.filter(|f| f.1 >= ENOUGH).collect();
    fits.sort_by(|a, b| b.1.total_cmp(&a.1));
    let first = fits.first()?;
    let clear = fits.get(1).is_none_or(|r| first.1 - r.1 >= APART);
    Some((first.0.id.clone(), clear))
}

fn reward(block: &Block) -> Option<(String, bool)> {
    let of = |r: &Reward| {
        let titles = r.titles.iter().map(|t| (as_line(t, block), t));
        let texts = r.texts.iter().map(|t| (score(t, &block.all), t));
        let all = titles.chain(texts).map(|(s, t)| (s, plain(t).len()));
        all.max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let rewards = &Sekhema::embedded().rewards;
    let scored = rewards.iter().filter_map(|r| {
        let (score, length) = of(r)?;
        // As short as "상인 등장", nothing may be missing.
        (length >= 5 || score == 1.0).then_some((r, score, length))
    });
    best(scored).map(|(r, sure)| (r.id.clone(), sure))
}

/// `입장 시 … 고난 획득`, or a name or description on its own.
fn affliction(block: &Block) -> Option<(String, bool)> {
    let all = &Sekhema::embedded().afflictions;
    let entry = |name: &str| format!("입장 시 {name} 고난 획득");
    let from = block.all.windows(3).position(|w| w == ['입', '장', '시']);
    let is_entry = from.is_some_and(|at| score("고난 획득", &block.all[at..]) >= ENOUGH);
    if is_entry {
        let hidden = score(&entry("미확인"), &block.all);
        let scored = all
            .iter()
            .map(|a| (a, score(&entry(&a.name), &block.all), a.name.len()));
        let found = best(scored.filter(|s| s.1 > hidden));
        return Some(match found {
            Some((a, sure)) => (a.id.clone(), sure),
            None => (UNKNOWN.to_owned(), hidden >= CLEAR),
        });
    }
    effect(all, block)
}

fn described(e: &Effect, block: &Block) -> f64 {
    let text = plain(&e.text);
    if text.len() < TELLING {
        return 0.0;
    }
    closest(&text, &block.all).map_or(0.0, |p| p.score)
}

fn effect(all: &[Effect], block: &Block) -> Option<(String, bool)> {
    let scored = all.iter().map(|e| {
        let (name, text) = (as_line(&e.name, block), described(e, block));
        (e, name.max(text), plain(&e.name).len())
    });
    best(scored).map(|(e, sure)| (e.id.clone(), sure))
}

/// Every boon and affliction named in the list of those in effect.
fn listed(blocks: &[Block]) -> Vec<String> {
    let data = Sekhema::embedded();
    let all = data.boons.iter().chain(&data.afflictions);
    let there = |e: &&Effect| {
        let on = |b: &Block| as_line(&e.name, b) >= CLEAR || described(e, b) >= CLEAR;
        blocks.iter().any(on)
    };
    all.filter(there).map(|e| e.id.clone()).collect()
}

/// Whether the box of a room has a line that is none of what was found in it.
/// Without this a reward or affliction that was read badly would look like none.
fn unexplained(block: &Block, room: &SeenRoom) -> bool {
    let data = Sekhema::embedded();
    let is = |id: &str, found: &Option<String>| found.as_deref() == Some(id);
    let mut known: Vec<Vec<char>> = Vec::new();
    for k in data.rooms.iter().filter(|k| is(&k.id, &room.kind)) {
        known.push(plain(&k.name));
    }
    for r in data.rewards.iter().filter(|r| is(&r.id, &room.reward)) {
        known.extend(r.titles.iter().chain(&r.texts).map(|t| plain(t)));
    }
    for a in data.afflictions.iter() {
        if is(&a.id, &room.affliction) {
            known.push(plain(&format!("입장 시 {} 고난 획득", a.name)));
            known.push(plain(&a.text));
        }
    }
    if is(UNKNOWN, &room.affliction) {
        known.push(plain("입장 시 미확인 고난 획득"));
    }
    let part_of =
        |line: &[char], text: &Vec<char>| closest(line, text).is_some_and(|p| p.score >= EXPLAINED);
    let mut lines = block.lines.iter().filter(|l| l.len() >= 3);
    lines.any(|line| !known.iter().any(|text| part_of(line, text)))
}

/// `명예: 812/1,340`.
fn honour(text: &str) -> Option<f64> {
    let rest = text.split_once("명예")?.1;
    let rest = rest.trim_start_matches([':', ' ', '.']);
    let (left, most) = rest.split_once('/')?;
    let number = |t: &str| -> Option<f64> {
        let digits: String = t
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | ' '))
            .filter(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    };
    let clean = |c: char| c.is_ascii_digit() || matches!(c, ',' | '.' | ' ');
    if !left.chars().all(clean) {
        return None;
    }
    let (left, most) = (number(left)?, number(most)?);
    (most > 0.0 && left <= most).then(|| left / most)
}

pub fn read(lines: &[ScreenLine]) -> Seen {
    let all: Vec<Block> = blocks(lines)
        .into_iter()
        .map(|block| {
            let lines: Vec<_> = block.iter().map(|l| plain(&l.text)).collect();
            Block {
                all: lines.concat(),
                lines,
                x: block[0].x,
                y: block[0].y,
            }
        })
        .collect();
    let mut seen = Seen {
        honour: lines.iter().find_map(|l| honour(&l.text)),
        ..Seen::default()
    };
    let is_list = |b: &Block| score("적용 중인", &b.all) == 1.0;
    let has_list = all.iter().any(is_list);
    if has_list {
        seen.held = listed(&all);
    }

    let mut rooms: Vec<(&Block, SeenRoom)> = Vec::new();
    for block in &all {
        if let Some((id, sure)) = kind(block) {
            let room = SeenRoom {
                kind: Some(id),
                sure,
                ..SeenRoom::default()
            };
            rooms.push((block, room));
        }
    }
    let kinds = rooms.len();
    for block in all.iter().filter(|b| !is_list(b)) {
        // With the list open, only a room says "on entry".
        let affliction = affliction(block).filter(|_| !has_list || kinds > 0);
        let reward = reward(block);
        if affliction.is_none() && reward.is_none() {
            continue;
        }
        let far = |b: &Block| (b.x - block.x).hypot(b.y - block.y);
        let nearest = (0..rooms.len()).min_by(|a, b| far(rooms[*a].0).total_cmp(&far(rooms[*b].0)));
        let at = nearest.unwrap_or_else(|| {
            // Without a kind the player has to look at it.
            rooms.push((block, SeenRoom::default()));
            0
        });
        let room = &mut rooms[at].1;
        let mut take = |part: fn(&mut SeenRoom) -> &mut Option<String>,
                        found: Option<(String, bool)>| {
            let Some((id, sure)) = found else { return };
            let had = part(room);
            // Two different ones around one room: one of them is not its own.
            let clash = had.as_ref().is_some_and(|h| *h != id);
            if had.is_none() {
                *had = Some(id);
            }
            room.sure &= sure && !clash;
        };
        take(|r| &mut r.reward, reward);
        take(|r| &mut r.affliction, affliction);
    }
    for (block, room) in &mut rooms {
        room.sure &= !unexplained(block, room);
    }
    seen.rooms = rooms.into_iter().map(|r| r.1).collect();
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64, text: &str) -> ScreenLine {
        ScreenLine {
            text: text.into(),
            x,
            y,
            width: text.chars().count() as f64 * 18.0,
            height: 20.0,
        }
    }

    fn tooltip(x: f64, lines: &[&str]) -> Vec<ScreenLine> {
        (0..)
            .zip(lines)
            .map(|(i, l)| at(x, 400.0 + 28.0 * f64::from(i), l))
            .collect()
    }

    fn room(kind: &str, reward: &str, affliction: &str, sure: bool) -> SeenRoom {
        let some = |id: &str| (!id.is_empty()).then(|| id.to_owned());
        SeenRoom {
            kind: some(kind),
            reward: some(reward),
            affliction: some(affliction),
            sure,
        }
    }

    fn noise() -> Vec<ScreenLine> {
        vec![
            at(900.0, 20.0, "세케마의 시련"),
            at(900.0, 60.0, "힘의 시험"),
            at(20.0, 900.0, "이 지도는 지금 위치한 세케마의 시련 층에서의"),
            at(2000.0, 1300.0, "생명력 1,532/1,532"),
        ]
    }

    #[test]
    fn every_part_is_found_as_itself() {
        let data = Sekhema::embedded();
        for k in &data.rooms {
            for r in &data.rewards {
                let mut lines = noise();
                lines.extend(tooltip(600.0, &[&k.name, &r.texts[0]]));
                let got = read(&lines).rooms;
                assert_eq!(got, [room(&k.id, &r.id, "", true)]);
            }
        }
        for a in &data.afflictions {
            let entry = format!("입장 시 {} 고난 획득", a.name);
            let mut lines = noise();
            lines.extend(tooltip(600.0, &["성배 시련", "금 열쇠 등장", &entry]));
            let got = read(&lines).rooms;
            assert_eq!(got, [room("chalice", "key_gold", &a.id, true)]);
        }
    }

    #[test]
    fn a_wrapped_entry_line_is_one() {
        let lines = [
            "건틀릿 시련",
            "명예를 회복하고 은혜를",
            "부여하는 성소 등장",
            "입장 시 날카로운",
            "화살촉 고난 획득",
        ];
        let want = room("gauntlet", "shrine_boon", "sharpened_arrowhead", true);
        assert_eq!(read(&tooltip(600.0, &lines)).rooms, [want]);
    }

    #[test]
    fn a_wrong_letter_does_no_harm_unless_it_decides() {
        let ok = ["성베 시련", "입장 시 뭉특한 검 고난 획득"];
        let want = room("chalice", "", "blunt_sword", true);
        assert_eq!(read(&tooltip(600.0, &ok)).rooms, [want]);
        // Bronze, silver or gold: the wrong letter is the one that tells.
        let key = read(&tooltip(600.0, &["성배 시련", "룸 열쇠 등장"])).rooms;
        assert!(!key[0].sure);
    }

    #[test]
    fn a_line_read_badly_is_not_taken_for_nothing() {
        let entry = "입장 시 가려진 눈 고난 획득";
        // As Windows read "상인 등장" from a drawn screen.
        for garbled in ["사이 드가", "사이 드X卜", "사이 트자"] {
            let got = read(&tooltip(600.0, &["탈출 시련", garbled, entry])).rooms;
            assert_eq!(got, [room("escape", "", "veiled_sight", false)]);
        }
        let got = read(&tooltip(
            600.0,
            &["탈출 시련", "상인 등장", "임즈 서 가러지"],
        ))
        .rooms;
        assert_eq!(got, [room("escape", "merchant", "", false)]);
    }

    #[test]
    fn a_hidden_affliction_is_unknown() {
        let lines = ["의식 시련", "입장 시 미확인 고난 획득"];
        let want = room("ritual", "", UNKNOWN, true);
        assert_eq!(read(&tooltip(600.0, &lines)).rooms, [want]);
    }

    #[test]
    fn parts_in_separate_boxes_belong_to_the_only_room() {
        let mut lines = tooltip(600.0, &["탈출 시련"]);
        lines.push(at(600.0, 560.0, "상인 등장"));
        lines.push(at(1000.0, 400.0, "교역 관세"));
        lines.push(at(1000.0, 428.0, "상인 가격 50% 증가"));
        let want = room("escape", "merchant", "trade_tariff", true);
        assert_eq!(read(&lines).rooms, [want]);
    }

    #[test]
    fn two_rooms_at_once_keep_their_own_parts() {
        let mut lines = tooltip(300.0, &["의식 시련", "동 열쇠 등장"]);
        lines.extend(tooltip(1200.0, &["모래시계 시련", "은 열쇠 등장"]));
        let want = [
            room("ritual", "key_bronze", "", true),
            room("hourglass", "key_silver", "", true),
        ];
        assert_eq!(read(&lines).rooms, want);
    }

    #[test]
    fn the_list_of_effects_is_not_a_room() {
        let lines = tooltip(
            600.0,
            &[
                "적용 중인 보조 고난",
                "해진 안대",
                "적용 중인 주요 은혜",
                "전시안",
            ],
        );
        let seen = read(&lines);
        assert_eq!(seen.held, ["all_seeing_eye", "tattered_blindfold"]);
        assert_eq!(seen.rooms, []);
    }

    #[test]
    fn a_part_without_a_kind_is_doubtful() {
        let got = read(&tooltip(600.0, &["입장 시 해진 안대 고난 획득"])).rooms;
        assert_eq!(got, [room("", "", "tattered_blindfold", false)]);
    }

    #[test]
    fn honour_is_read_with_its_most() {
        assert_eq!(honour("명예: 600/1,200"), Some(0.5));
        assert_eq!(honour("명예 저항 +75%"), None);
        assert_eq!(honour("최대 명예 1/2 어쩌고"), Some(0.5));
        assert_eq!(honour("명예: 1,300/1,200"), None);
    }

    #[test]
    fn other_text_is_no_room() {
        assert!(read(&noise()).is_empty());
        assert!(read(&[]).is_empty());
        let chaos = ["저항 감소 II", "원소 저항 -25%", "몬스터의 이동 속도 증가"];
        assert!(read(&tooltip(600.0, &chaos)).is_empty());
        let relic = [
            "되살아나는 단지 유물",
            "명예 회복량 7% 증가",
            "이동 속도 4% 증가",
        ];
        assert!(read(&tooltip(600.0, &relic)).is_empty());
    }

    #[test]
    fn neither_trial_is_taken_for_the_other() {
        for m in &crate::Trial::embedded().modifiers {
            for s in &m.steps {
                let seen = read(&tooltip(600.0, &[&m.name, &s.text]));
                assert!(seen.is_empty(), "{}: {seen:?}", m.id);
            }
        }
        for a in &Sekhema::embedded().afflictions {
            let entry = format!("입장 시 {} 고난 획득", a.name);
            let lines = tooltip(600.0, &["성배 시련", "상인 등장", &entry]);
            assert_eq!(crate::read(&lines), [], "{}", a.id);
        }
    }
}
