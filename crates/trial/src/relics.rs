//! Which of the player's relics to put on the altar together.
//!
//! The altar has 18 cells, of which 6 are open at first, and relics cannot be
//! turned. Honour resistance counts by what it is worth: 10% more of it is
//! nothing past the limit and much just below it. Everything else is added up
//! with weights that are a guess; see docs/adr/0021-sekhemas.md.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ts_rs::TS;

pub const COLUMNS: usize = 5;
const ROWS: usize = 4;
/// Every trial floor opens cells, and there are four.
pub const FLOORS: usize = 4;
/// Enough for the best ones; the search has to stay quick.
pub const MOST: usize = 60;

const RESISTANCE_LIMIT: f64 = 75.0;
/// What raises the limit cannot raise it past this.
const LIMIT_OF_LIMIT: f64 = 90.0;
const RESISTANCES: usize = 91;

#[derive(Debug, Deserialize)]
struct Base {
    id: String,
    name: String,
    width: usize,
    height: usize,
}

#[derive(Debug, Deserialize)]
struct Known {
    id: String,
    /// The game's words with `#` for the number.
    text: String,
    /// What one of it is worth, in percent more honour.
    weight: f64,
}

#[derive(Debug, Deserialize)]
struct Data {
    /// The cells each number of finished floors opens.
    cells: Vec<Vec<[usize; 2]>>,
    bases: Vec<Base>,
    mods: Vec<Known>,
}

fn data() -> &'static Data {
    static DATA: LazyLock<Data> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../data/relics.json"))
            .expect("relics.json is checked by the tests")
    });
    &DATA
}

const SHAPES: usize = 7;

fn shape(base: &str) -> Option<usize> {
    data().bases.iter().position(|b| b.id == base)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RelicMod {
    pub id: String,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Relic {
    /// One of the seven bases, by id.
    pub base: String,
    pub name: String,
    pub unique: bool,
    pub mods: Vec<RelicMod>,
    /// The lines as the game writes them, without the ranges.
    pub lines: Vec<String>,
    /// Those of them that the app does not know.
    pub unknown: Vec<String>,
}

/// The relics the player has, and how much of the altar is open.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Altar {
    pub relics: Vec<Relic>,
    /// The trial floors finished so far, from 0 to 4.
    pub floors: usize,
}

impl Altar {
    /// Drops what this version does not know.
    pub fn checked(mut self) -> Self {
        self.relics.retain(|r| shape(&r.base).is_some());
        self.relics.truncate(MOST);
        self.floors = self.floors.min(FLOORS);
        self
    }
}

/// `7(6-10)%` is `7%`.
fn without_ranges(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('(') {
        let Some(length) = rest[open..].find(')') else {
            break;
        };
        let inside = &rest[open + 1..open + length];
        let is_range = inside.contains('-')
            && inside
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '-' | '.'));
        out.push_str(&rest[..open]);
        if !is_range {
            out.push_str(&rest[open..=open + length]);
        }
        rest = &rest[open + length + 1..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

fn joined(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn known_mod(line: &str) -> Option<RelicMod> {
    let line = joined(line);
    data().mods.iter().find_map(|m| {
        let text = joined(&m.text);
        let (before, after) = text.split_once('#')?;
        let number = line.strip_prefix(before)?.strip_suffix(after)?;
        let value = number.parse().ok()?;
        Some(RelicMod {
            id: m.id.clone(),
            value,
        })
    })
}

/// One item as the game copies it. `None` if it is no relic.
fn one(text: &str) -> Option<Relic> {
    let mut parts = text
        .split("--------")
        .map(|p| p.lines().map(str::trim).filter(|l| !l.is_empty()));
    let head: Vec<_> = parts.next()?.collect();
    let name = (*head.last()?).to_owned();
    let bases = data().bases.iter().filter(|b| {
        let mut words = name.match_indices(&b.name);
        // "향 유물" is also the end of longer words.
        words.any(|(at, _)| at == 0 || name[..at].ends_with(' '))
    });
    let base = bases.max_by_key(|b| b.name.len())?;
    let is_text = |l: &str| {
        l.starts_with('{')
            || l.contains("유물 제단에")
            || l.starts_with("아이템 레벨")
            || l == "타락"
    };
    let lines: Vec<String> = parts
        .flatten()
        .filter(|l| !is_text(l))
        .map(without_ranges)
        .collect();
    let mut mods = Vec::new();
    let mut unknown = Vec::new();
    for line in &lines {
        // The kind of a line that Alt adds, as in "(implicit)".
        let bare = line.split(" (").next().unwrap_or(line);
        match known_mod(bare) {
            Some(m) => mods.push(m),
            None => unknown.push(line.clone()),
        }
    }
    Some(Relic {
        base: base.id.clone(),
        unique: head.iter().any(|l| l.ends_with(": 고유")),
        name,
        mods,
        lines,
        unknown,
    })
}

const FIRST_LINE: &str = "아이템 종류:";

/// Every relic in the text, which may be several copies in a row, and how many
/// other items were in it.
pub fn parse(text: &str) -> (Vec<Relic>, usize) {
    let mut items: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with(FIRST_LINE) || items.is_empty() {
            items.push(String::new());
        }
        if let Some(item) = items.last_mut() {
            item.push_str(line);
            item.push('\n');
        }
    }
    items.retain(|i| !i.trim().is_empty());
    let relics: Vec<_> = items.iter().filter_map(|i| one(i)).collect();
    let others = items.len() - relics.len();
    (relics, others)
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Placed {
    /// Which of the player's relics.
    pub relic: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RelicPlan {
    pub placed: Vec<Placed>,
    /// The open cells.
    pub open: Vec<[usize; 2]>,
    /// All its effects together, the most useful first.
    pub totals: Vec<String>,
    /// What to know about it.
    pub notes: Vec<String>,
}

type Counts = [u8; SHAPES];

fn cell(x: usize, y: usize) -> usize {
    y * COLUMNS + x
}

fn open_cells(floors: usize) -> impl Iterator<Item = [usize; 2]> {
    data().cells.iter().take(floors + 1).flatten().copied()
}

/// The cells each shape covers when its first one is at `at`. Bit `n` is cell
/// `n`. `None` where it would stick out.
fn cover(shape: usize, at: usize) -> Option<u32> {
    let b = &data().bases[shape];
    let (x, y) = (at % COLUMNS, at / COLUMNS);
    if x + b.width > COLUMNS || y + b.height > ROWS {
        return None;
    }
    let cells = (0..b.height).flat_map(|h| (0..b.width).map(move |w| cell(x + w, y + h)));
    Some(cells.fold(0, |all, c| all | 1 << c))
}

/// Where each shape can start at `at` without covering what is taken.
fn starts(at: usize, taken: u32) -> impl Iterator<Item = (usize, u32)> {
    (0..SHAPES)
        .filter_map(move |s| Some((s, cover(s, at)?)))
        .filter(move |(_, c)| c & taken == 0)
}

/// How many of each shape fit together, for every way to fill the altar.
fn layouts(open: u32, most: &Counts) -> Vec<Counts> {
    let closed = !open;
    let mut states: HashSet<(u32, Counts)> = HashSet::from([(0, [0; SHAPES])]);
    for at in 0..COLUMNS * ROWS {
        let mut next = HashSet::with_capacity(states.len() * 2);
        for (taken, counts) in states {
            // What lies behind makes no difference any more.
            let ahead = |t: u32| t & !(1 << at);
            next.insert((ahead(taken), counts));
            for (s, cells) in starts(at, taken | closed) {
                if counts[s] < most[s] {
                    let mut counts = counts;
                    counts[s] += 1;
                    next.insert((ahead(taken | cells), counts));
                }
            }
        }
        states = next;
    }
    let all: HashSet<Counts> = states.into_iter().map(|s| s.1).collect();
    all.into_iter().collect()
}

/// Places for `counts`, which `layouts` says there are.
fn places(open: u32, counts: Counts) -> Vec<(usize, usize)> {
    fn go(
        at: usize,
        taken: u32,
        left: Counts,
        out: &mut Vec<(usize, usize)>,
        failed: &mut HashSet<(usize, u32, Counts)>,
    ) -> bool {
        if left == [0; SHAPES] {
            return true;
        }
        if at == COLUMNS * ROWS || failed.contains(&(at, taken, left)) {
            return false;
        }
        for (s, cells) in starts(at, taken) {
            if left[s] > 0 {
                let mut fewer = left;
                fewer[s] -= 1;
                out.push((s, at));
                if go(at + 1, taken | cells, fewer, out, failed) {
                    return true;
                }
                out.pop();
            }
        }
        if go(at + 1, taken, left, out, failed) {
            return true;
        }
        failed.insert((at, taken, left));
        false
    }
    let mut out = Vec::new();
    go(0, !open, counts, &mut out, &mut HashSet::new());
    out
}

fn sum(relic: &Relic, id: &str) -> f64 {
    let of = relic.mods.iter().filter(|m| m.id == id);
    of.map(|m| m.value).sum()
}

fn resistance(relic: &Relic) -> usize {
    sum(relic, "honour_resistance").round().max(0.0) as usize
}

/// Everything but the resistance.
fn added(relic: &Relic) -> f64 {
    let weight = |id: &str| data().mods.iter().find(|m| m.id == id).map(|m| m.weight);
    let worth = |m: &RelicMod| Some(m.value * weight(&m.id)?);
    relic.mods.iter().filter_map(worth).sum()
}

fn limit(relics: &[&Relic]) -> f64 {
    let more: f64 = relics.iter().map(|r| sum(r, "max_honour_resistance")).sum();
    (RESISTANCE_LIMIT + more).min(LIMIT_OF_LIMIT)
}

/// How many percent longer the honour lasts, on the scale of the weights.
fn worth_of_resistance(resistance: f64) -> f64 {
    -(1.0 - resistance / 100.0).ln() * 100.0
}

#[derive(Clone, Copy)]
struct Best {
    value: f64,
    /// Bit `n` is relic `n`.
    relics: u64,
}

/// The best set of relics for the open cells.
fn choose(relics: &[Relic], open: u32) -> (Vec<usize>, Counts) {
    let usable = |r: &Relic| !r.unique && (added(r) > 0.0 || resistance(r) > 0);
    let mut most: Counts = [0; SHAPES];
    for r in relics.iter().take(MOST).filter(|r| usable(r)) {
        if let Some(s) = shape(&r.base) {
            most[s] += 1;
        }
    }
    let mut layouts = layouts(open, &most);
    // Fuller ones first, so that each relic is used once.
    layouts.sort_by_key(|c| std::cmp::Reverse(c.iter().map(|n| u32::from(*n)).sum::<u32>()));
    let index: HashMap<Counts, usize> = layouts.iter().copied().zip(0..).collect();
    // For each layout and resistance, the best of the rest. Resistance past
    // what any limit allows is not told apart.
    let mut table: Vec<[Option<Best>; RESISTANCES]> = vec![[None; RESISTANCES]; layouts.len()];
    table[index[&[0; SHAPES]]][0] = Some(Best {
        value: 0.0,
        relics: 0,
    });
    for (n, relic) in relics.iter().enumerate().take(MOST) {
        let Some(s) = shape(&relic.base).filter(|_| usable(relic)) else {
            continue;
        };
        let (value, resists) = (added(relic), resistance(relic));
        for (at, counts) in layouts.iter().enumerate() {
            let mut fewer = *counts;
            if fewer[s] == 0 {
                continue;
            }
            fewer[s] -= 1;
            // Without one of its pieces a layout still fits.
            let from = table[index[&fewer]];
            for (r, best) in from.iter().enumerate() {
                let Some(best) = best else { continue };
                let to = &mut table[at][(r + resists).min(RESISTANCES - 1)];
                let value = best.value + value;
                if to.is_none_or(|t| value > t.value + 1e-9) {
                    *to = Some(Best {
                        value,
                        relics: best.relics | 1 << n,
                    });
                }
            }
        }
    }
    let picked = |best: Best| -> Vec<usize> {
        let has = |n: &usize| best.relics & (1 << n) != 0;
        (0..relics.len().min(MOST)).filter(has).collect()
    };
    let mut top = (0.0, Vec::new(), [0; SHAPES]);
    for (counts, row) in layouts.iter().zip(&table) {
        for (r, best) in row.iter().enumerate() {
            let Some(best) = *best else { continue };
            let set: Vec<&Relic> = picked(best).iter().map(|n| &relics[*n]).collect();
            let score = best.value + worth_of_resistance((r as f64).min(limit(&set)));
            if score > top.0 + 1e-9 {
                top = (score, picked(best), *counts);
            }
        }
    }
    (top.1, top.2)
}

fn number(value: f64) -> String {
    format!("{}", (value * 10.0).round() / 10.0)
}

fn totals(relics: &[&Relic]) -> Vec<String> {
    let mut all: Vec<(f64, String)> = Vec::new();
    for m in &data().mods {
        let total: f64 = relics.iter().map(|r| sum(r, &m.id)).sum();
        if total > 0.0 {
            let worth = match m.id.as_str() {
                "honour_resistance" => f64::MAX,
                _ => total * m.weight,
            };
            all.push((worth, m.text.replacen('#', &number(total), 1)));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().map(|t| t.1).collect()
}

/// Three of a base become one at the bench. Tapestries cannot be put there.
const FOR_ONE: usize = 3;
const NOT_REFORGED: &str = "tapestry";

fn notes(altar: &Altar, chosen: &[usize]) -> Vec<String> {
    let mut out = Vec::new();
    let set: Vec<&Relic> = chosen.iter().map(|n| &altar.relics[*n]).collect();
    let total: f64 = set.iter().map(|r| sum(r, "honour_resistance")).sum();
    let limit = limit(&set);
    if total > limit {
        out.push(format!(
            "명예 저항은 {}%까지만 적용됩니다. {}%가 남으니 다른 옵션의 유물로 바꿔도 됩니다.",
            number(limit),
            number(total - limit)
        ));
    } else if !set.is_empty() && total < limit {
        out.push(format!(
            "명예 저항을 {}%까지 올리는 것이 가장 효과가 큽니다. 지금은 {}%입니다.",
            number(limit),
            number(total)
        ));
    }
    for b in data().bases.iter().filter(|b| b.id != NOT_REFORGED) {
        let left = altar.relics.iter().enumerate();
        let left = left.filter(|(n, r)| r.base == b.id && !r.unique && !chosen.contains(n));
        let left = left.count();
        if left >= FOR_ONE {
            out.push(format!(
                "쓰지 않는 {}이 {left}개 있습니다. 재련대에서 3개를 1개로 합칠 수 있습니다.",
                b.name
            ));
        }
    }
    if altar.relics.iter().any(|r| r.unique) {
        out.push("고유 유물은 시련에 쓰면 사라지므로 조합에 넣지 않습니다.".to_owned());
    }
    if altar.relics.iter().any(|r| !r.unknown.is_empty()) {
        out.push("모르는 옵션이 있는 유물은 아는 옵션만 계산합니다.".to_owned());
    }
    out
}

pub fn plan(altar: &Altar) -> RelicPlan {
    let open: Vec<_> = open_cells(altar.floors).collect();
    let mask = open.iter().fold(0, |all, [x, y]| all | 1 << cell(*x, *y));
    let (chosen, counts) = choose(&altar.relics, mask);
    let mut left = chosen.clone();
    let placed = places(mask, counts).into_iter().filter_map(|(s, at)| {
        let is = |n: &usize| shape(&altar.relics[*n].base) == Some(s);
        let relic = left.remove(left.iter().position(is)?);
        let b = &data().bases[s];
        Some(Placed {
            relic,
            x: at % COLUMNS,
            y: at / COLUMNS,
            width: b.width,
            height: b.height,
        })
    });
    let placed = placed.collect();
    let set: Vec<&Relic> = chosen.iter().map(|n| &altar.relics[*n]).collect();
    RelicPlan {
        placed,
        open,
        totals: totals(&set),
        notes: notes(altar, &chosen),
    }
}

/// What a copied relic is worth next to those the player has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judged {
    /// It belongs to the best set, in place of these.
    Used {
        instead_of: Vec<String>,
    },
    Unused,
    /// Only on the altar of a trial with four floors, and gone afterwards.
    Unique,
}

pub fn judge(altar: &Altar, relic: &Relic) -> Judged {
    if relic.unique {
        return Judged::Unique;
    }
    let mut with = altar.clone();
    let at = match with.relics.iter().position(|r| r == relic) {
        Some(at) => at,
        None => {
            // The new one has to be among those that are looked at.
            with.relics.truncate(MOST - 1);
            with.relics.push(relic.clone());
            with.relics.len() - 1
        }
    };
    let used =
        |altar: &Altar| -> Vec<usize> { plan(altar).placed.iter().map(|p| p.relic).collect() };
    let after = used(&with);
    if !after.iter().any(|n| with.relics[*n] == *relic) {
        return Judged::Unused;
    }
    let is_new = at >= altar.relics.len();
    let before = if is_new { used(altar) } else { Vec::new() };
    let gone = before.iter().filter(|n| !after.contains(n));
    Judged::Used {
        instead_of: gone.map(|n| altar.relics[*n].name.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three relics the way a player pasted them, one right after the other.
    const URN: &str = "아이템 종류: 유물\n아이템 희귀도: 마법\n되살아나는 단지 유물\n--------\n아이템 레벨: 24\n--------\n{ 접두어 속성 부여 \"되살아나는\" (등급: 5) }\n명예 회복량 7(6-10)% 증가\n--------\n세케마의 시련을 시작할 때 유물 제단에 이 아이템을 놓으십시오\n";

    fn relic(base: &str, mods: &[(&str, f64)]) -> Relic {
        let mods = mods.iter().map(|(id, value)| RelicMod {
            id: (*id).into(),
            value: *value,
        });
        Relic {
            base: base.into(),
            name: base.into(),
            unique: false,
            mods: mods.collect(),
            lines: Vec::new(),
            unknown: Vec::new(),
        }
    }

    fn altar(relics: Vec<Relic>, floors: usize) -> Altar {
        Altar { relics, floors }
    }

    fn used(altar: &Altar) -> Vec<usize> {
        let mut all: Vec<_> = plan(altar).placed.iter().map(|p| p.relic).collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn the_data_is_whole() {
        assert_eq!(data().bases.len(), SHAPES);
        let open = |floors| open_cells(floors).collect::<HashSet<_>>().len();
        assert_eq!([0, 1, 2, 3, 4].map(open), [6, 9, 12, 15, 18]);
        assert!(open_cells(FLOORS).all(|[x, y]| x < COLUMNS && y < ROWS));
        for m in &data().mods {
            let line = m.text.replacen('#', "12", 1);
            let read = known_mod(&line).unwrap();
            assert_eq!((read.id, read.value), (m.id.clone(), 12.0));
        }
    }

    #[test]
    fn copies_in_a_row_are_read_one_by_one() {
        let (relics, others) = parse(&format!("{0}{0}{0}이건 안돼?", URN));
        assert_eq!((relics.len(), others), (3, 0));
        let r = &relics[0];
        assert_eq!((r.base.as_str(), &*r.name), ("urn", "되살아나는 단지 유물"));
        assert_eq!(r.lines, ["명예 회복량 7% 증가"]);
        assert_eq!(sum(r, "honour_restored"), 7.0);
        assert!(r.unknown.is_empty() && !r.unique);
    }

    #[test]
    fn other_items_are_counted_and_left_out() {
        let ring = "아이템 종류: 반지\n아이템 희귀도: 일반\n루비 반지\n--------\n아이템 레벨: 3\n";
        let (relics, others) = parse(&format!("{ring}{URN}"));
        assert_eq!((relics.len(), others), (1, 1));
        assert_eq!(parse("  \n"), (Vec::new(), 0));
    }

    #[test]
    fn every_base_is_told_apart() {
        for b in &data().bases {
            let text = URN.replace("단지 유물", &format!("{} - 가치", b.name));
            assert_eq!(parse(&text).0[0].base, b.id);
        }
    }

    #[test]
    fn unknown_lines_and_uniques_are_marked() {
        let text = URN.replace("마법", "고유").replace(
            "명예 회복량 7(6-10)% 증가",
            "최대 명예가 1\n회피 구르기 거리 +0.4(0.3-0.4)미터",
        );
        let r = &parse(&text).0[0];
        assert!(r.unique);
        assert_eq!(r.unknown, ["최대 명예가 1"]);
        assert_eq!(sum(r, "dodge_distance"), 0.4);
    }

    #[test]
    fn three_urns_fill_the_first_altar() {
        let (relics, _) = parse(&URN.repeat(3));
        let p = plan(&altar(relics, 0));
        let mut at: Vec<_> = p.placed.iter().map(|p| (p.x, p.y)).collect();
        at.sort_unstable();
        assert_eq!(at, [(1, 1), (2, 1), (3, 1)]);
        assert_eq!(p.totals, ["명예 회복량 21% 증가"]);
    }

    #[test]
    fn relics_never_overlap_or_leave_the_open_cells() {
        let bases = data().bases.iter().map(|b| b.id.as_str());
        let bases: Vec<_> = bases.cycle().take(MOST).collect();
        let relics = (0..).zip(&bases).map(|(i, b)| {
            let part = f64::from(i % 9) + 3.0;
            relic(
                b,
                &[("honour_resistance", part), ("max_honour", 15.0 - part)],
            )
        });
        let relics: Vec<_> = relics.collect();
        for floors in 0..=FLOORS {
            let p = plan(&altar(relics.clone(), floors));
            let mut taken = HashSet::new();
            for r in &p.placed {
                for x in r.x..r.x + r.width {
                    for y in r.y..r.y + r.height {
                        assert!(p.open.contains(&[x, y]) && taken.insert([x, y]));
                    }
                }
            }
            assert!(taken.len() >= p.open.len() - 1, "{floors}");
        }
    }

    #[test]
    fn a_long_relic_needs_a_long_place() {
        let one = || vec![relic("incense", &[("monsters_deal_less", 6.0)])];
        assert!(used(&altar(one(), 1)).is_empty());
        assert_eq!(used(&altar(one(), 2)), [0]);
    }

    #[test]
    fn resistance_counts_only_up_to_its_limit() {
        // Three tapestries of 40% would waste 45%.
        let tapestry = |r: f64| relic("tapestry", &[("honour_resistance", r)]);
        let honour = relic("tapestry", &[("max_honour", 20.0)]);
        let all = vec![tapestry(40.0), tapestry(40.0), tapestry(40.0), honour];
        assert_eq!(used(&altar(all.clone(), 0)).len(), 2);
        let four = altar(all, FLOORS);
        assert!(used(&four).contains(&3));
        let p = plan(&altar(vec![tapestry(40.0), tapestry(40.0)], 0));
        assert!(p.notes[0].contains("75%") && p.notes[0].contains("5%"));
    }

    #[test]
    fn a_higher_limit_makes_more_resistance_count() {
        let more = relic("incense", &[("max_honour_resistance", 5.0)]);
        let set = [&more];
        assert_eq!(limit(&set), 80.0);
        assert_eq!(limit(&[&more; 4]), 90.0);
        let full = relic("coffer", &[("honour_resistance", 80.0)]);
        assert_eq!(used(&altar(vec![more, full], FLOORS)), [0, 1]);
    }

    #[test]
    fn the_search_finds_what_trying_everything_finds() {
        let mut seed = 7_u64;
        let mut next = |most: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % most
        };
        for _ in 0..12 {
            let relics: Vec<Relic> = (0..8)
                .map(|_| {
                    let base = &data().bases[next(SHAPES as u64) as usize].id;
                    let (r, h) = (next(41) as f64, next(30) as f64);
                    relic(base, &[("honour_resistance", r), ("max_honour", h)])
                })
                .collect();
            let floors = next(5) as usize;
            let open = open_cells(floors).fold(0_u32, |all, [x, y]| all | 1 << cell(x, y));
            let score = |set: &[usize]| {
                let set: Vec<_> = set.iter().map(|n| &relics[*n]).collect();
                let total: f64 = set.iter().map(|r| sum(r, "honour_resistance")).sum();
                let rest: f64 = set.iter().map(|r| added(r)).sum();
                rest + worth_of_resistance(total.min(limit(&set)))
            };
            let mut best = 0.0_f64;
            let mut fits: HashMap<Counts, bool> = HashMap::new();
            for bits in 0_u32..1 << relics.len() {
                let set: Vec<_> = (0..relics.len()).filter(|n| bits & 1 << n != 0).collect();
                let mut counts = [0; SHAPES];
                for n in &set {
                    counts[shape(&relics[*n].base).unwrap()] += 1;
                }
                let cells = |s: usize| data().bases[s].width * data().bases[s].height;
                let needed: usize = (0..SHAPES).map(|s| cells(s) * usize::from(counts[s])).sum();
                let fit = needed <= open.count_ones() as usize
                    && *fits
                        .entry(counts)
                        .or_insert_with(|| places(open, counts).len() == set.len());
                if fit {
                    best = best.max(score(&set));
                }
            }
            let found = score(&used(&altar(relics.clone(), floors)));
            assert!((found - best).abs() < 1e-6, "{found} {best}");
        }
    }

    #[test]
    fn a_copied_relic_is_judged_against_the_others() {
        let good = relic("coffer", &[("honour_resistance", 30.0)]);
        let weak = relic("coffer", &[("honour_restored", 7.0)]);
        // Only one coffer fits at first.
        let mine = altar(vec![weak.clone()], 0);
        let instead_of = vec!["coffer".to_owned()];
        assert_eq!(judge(&mine, &good), Judged::Used { instead_of });
        let mine = altar(vec![good.clone()], 0);
        assert_eq!(judge(&mine, &weak), Judged::Unused);
        let instead_of = Vec::new();
        assert_eq!(judge(&mine, &good), Judged::Used { instead_of });
        let unique = Relic {
            unique: true,
            ..weak
        };
        assert_eq!(judge(&mine, &unique), Judged::Unique);
    }

    #[test]
    fn what_is_left_over_can_be_reforged() {
        let urn = || relic("urn", &[("honour_restored", 7.0)]);
        let notes = |n: usize| plan(&altar((0..n).map(|_| urn()).collect(), 0)).notes;
        assert!(!notes(5).iter().any(|n| n.contains("재련대")));
        assert!(notes(6).iter().any(|n| n.contains("단지 유물이 3개")));
    }
}
