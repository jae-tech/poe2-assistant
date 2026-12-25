//! Finds the trial's choices in text read from the screen.
//!
//! Such text has wrong letters, lost spaces and everything else that was on
//! the screen. Only the known choices are looked for, by their whole text, so
//! a few wrong letters do no harm. What stays doubtful is marked.

use crate::{Modifier, Trial};
use domain::ScreenLine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub id: String,
    /// Counts from 1.
    pub step: usize,
    /// The step, and not just the name, could be told.
    pub sure: bool,
}

/// How much of a description has to be there.
const ENOUGH: f64 = 0.72;
/// And of a name.
const NAME: f64 = 0.8;
/// Shorter descriptions, such as "원소 저항 -15%", also occur elsewhere on the
/// screen, so they count only below their name.
const TELLING: usize = 14;
/// Wordings of two steps closer than this cannot be told apart.
const SAME: f64 = 0.02;
/// Wordings further apart than this are not mistaken for each other.
const APART: f64 = 0.08;
/// A description read this well leaves no doubt about its wording.
const CLEAN: f64 = 0.97;

/// A letter, or a whole number as `#`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Token {
    letter: char,
    number: String,
}

pub(crate) fn tokens(text: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        let digit = c.is_ascii_digit();
        match out.last_mut() {
            Some(last) if digit && last.letter == '#' => last.number.push(c),
            // The dot of 2.5 is easily lost.
            Some(last) if c == '.' && last.letter == '#' => {}
            _ if digit => out.push(Token {
                letter: '#',
                number: c.into(),
            }),
            _ if c.is_alphanumeric() || c == '|' => out.push(Token {
                letter: c,
                number: String::new(),
            }),
            _ => {}
        }
    }
    out
}

pub(crate) fn letters(tokens: &[Token]) -> Vec<char> {
    tokens.iter().map(|t| t.letter).collect()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    pub score: f64,
    pub start: usize,
    pub end: usize,
}

/// Where `text` comes closest to `pattern`, by edit distance.
pub(crate) fn closest(pattern: &[char], text: &[char]) -> Option<Place> {
    // For each prefix of the pattern: the distance, and where it started.
    let mut row: Vec<(usize, usize)> = (0..=pattern.len()).map(|i| (i, 0)).collect();
    let mut best = (pattern.len(), 0, 0);
    for (at, c) in text.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = (0, at + 1);
        for (i, p) in pattern.iter().enumerate() {
            let swap = (diagonal.0 + usize::from(p != c), diagonal.1);
            let skip = (row[i + 1].0 + 1, row[i + 1].1);
            let lose = (row[i].0 + 1, row[i].1);
            diagonal = row[i + 1];
            row[i + 1] = [swap, skip, lose].into_iter().min_by_key(|x| x.0)?;
        }
        let (distance, start) = row[pattern.len()];
        if distance < best.0 {
            best = (distance, start, at + 1);
        }
    }
    let score = 1.0 - best.0 as f64 / pattern.len() as f64;
    (score > 0.0).then_some(Place {
        score,
        start: best.1,
        end: best.2,
    })
}

/// Lines that belong together, such as one tooltip.
pub(crate) fn blocks(lines: &[ScreenLine]) -> Vec<Vec<&ScreenLine>> {
    let near = |a: &ScreenLine, b: &ScreenLine| {
        let height = a.height.max(b.height);
        let down = a.y.max(b.y) - (a.y + a.height).min(b.y + b.height);
        let across = a.x.max(b.x) - (a.x + a.width).min(b.x + b.width);
        let below = down < height * 1.8 && across < -0.3 * a.width.min(b.width);
        let beside = down < -0.5 * a.height.min(b.height) && across < height * 2.0;
        below || beside
    };
    let mut group: Vec<usize> = (0..lines.len()).collect();
    for i in 0..lines.len() {
        for j in 0..i {
            if group[i] != group[j] && near(&lines[i], &lines[j]) {
                let (from, to) = (group[i], group[j]);
                group
                    .iter_mut()
                    .filter(|g| **g == from)
                    .for_each(|g| *g = to);
            }
        }
    }
    let mut out = Vec::new();
    for g in 0..lines.len() {
        let mut block: Vec<&ScreenLine> = (0..lines.len())
            .filter(|i| group[*i] == g)
            .map(|i| &lines[i])
            .collect();
        if block.is_empty() {
            continue;
        }
        block.sort_by(|a, b| a.y.total_cmp(&b.y));
        // Parts of one row go from left to right.
        let mut rows: Vec<Vec<&ScreenLine>> = Vec::new();
        for line in block {
            match rows.last_mut() {
                Some(row) if line.y < row[0].y + row[0].height * 0.5 => row.push(line),
                _ => rows.push(vec![line]),
            }
        }
        for row in &mut rows {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
        }
        out.push(rows.concat());
    }
    out
}

/// The number after a name, which is often misread: `ll`, `|I`, `11`.
/// `Some(0)` when there is nothing.
fn roman(rest: &[Token]) -> Option<usize> {
    let mut text = String::new();
    for t in rest {
        match t.letter {
            '#' if t.number.chars().all(|c| c == '1') => text.extend(t.number.chars().map(|_| 'I')),
            'I' | 'l' | 'i' | '|' | 'Ⅰ' => text.push('I'),
            'Ⅱ' => text.push_str("II"),
            'Ⅲ' => text.push_str("III"),
            'Ⅳ' => text.push_str("IV"),
            'V' | 'v' | 'Ⅴ' => text.push('V'),
            _ => return None,
        }
    }
    match text.as_str() {
        "" => Some(0),
        "I" => Some(1),
        "II" => Some(2),
        "III" => Some(3),
        "IV" => Some(4),
        "V" => Some(5),
        _ => None,
    }
}

/// A name standing on a line of its own, and what follows it.
#[derive(Debug, Clone, Copy)]
struct Named {
    score: f64,
    roman: Option<usize>,
}

fn named(m: &Modifier, lines: &[Vec<Token>]) -> Option<Named> {
    let name = letters(&tokens(&m.name));
    // Names as short as "가뭄" have to stand alone.
    let is_short = name.len() < 4;
    lines
        .iter()
        .filter(|l| l.len() <= name.len() + 5)
        .filter_map(|line| {
            let place = closest(&name, &letters(line))?;
            let fits = if is_short {
                place.score == 1.0 && place.start == 0
            } else {
                place.score >= NAME
            };
            fits.then(|| Named {
                score: place.score,
                roman: roman(&line[place.end..]),
            })
        })
        .filter(|n| !is_short || n.roman.is_some())
        .max_by(|a, b| a.score.total_cmp(&b.score))
}

/// Whether a number on the screen is `wanted`. The percent sign behind it is
/// often taken for more digits.
fn is_number(read: &str, wanted: &str, loose: bool) -> bool {
    match read.strip_prefix(wanted) {
        Some("") => true,
        Some(rest) => loose && matches!(rest, "0" | "6" | "9" | "00" | "90" | "96" | "99"),
        None => false,
    }
}

struct Found<'a> {
    modifier: &'a Modifier,
    score: f64,
    start: usize,
    end: usize,
    reading: Reading,
}

fn described<'a>(m: &'a Modifier, block: &[Token], name: Option<Named>) -> Option<Found<'a>> {
    let text = letters(block);
    let places: Vec<(usize, Vec<Token>, Place)> = m
        .steps
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let wanted = tokens(&s.text);
            let place = closest(&letters(&wanted), &text)?;
            Some((i + 1, wanted, place))
        })
        .collect();
    let best = places
        .iter()
        .max_by(|a, b| a.2.score.total_cmp(&b.2.score))?;
    let (length, place) = (best.1.len(), best.2);
    let alone = name.is_some_and(|n| n.roman.is_some());
    if place.score < ENOUGH || (length < TELLING && !alone) {
        return None;
    }
    let worded: Vec<_> = places
        .iter()
        .filter(|p| p.2.score > place.score - SAME)
        .collect();
    let runner_up = places
        .iter()
        .filter(|p| p.0 != best.0)
        .map(|p| p.2.score)
        .fold(0.0, f64::max);
    let clear = place.score >= CLEAN || place.score - runner_up >= APART;
    let numbered = |loose: bool| -> Vec<usize> {
        let fits = |(_, wanted, place): &&&(usize, Vec<Token>, Place)| {
            let wanted: Vec<_> = wanted.iter().filter(|t| t.letter == '#').collect();
            let read = block[place.start..place.end]
                .iter()
                .filter(|t| t.letter == '#');
            let read: Vec<_> = read.collect();
            !wanted.is_empty()
                && wanted.len() == read.len()
                && wanted
                    .iter()
                    .zip(&read)
                    .all(|(w, r)| is_number(&r.number, &w.number, loose))
        };
        worded.iter().filter(fits).map(|p| p.0).collect()
    };
    let by_number = match numbered(false)[..] {
        [one] => Some(one),
        _ => match numbered(true)[..] {
            [one] => Some(one),
            _ => None,
        },
    };
    let roman = name.and_then(|n| n.roman).filter(|_| m.numbered);
    let by_roman = roman.filter(|r| *r > 0 && *r <= m.steps.len());
    let (step, sure) = match (&worded[..], by_number, by_roman) {
        _ if m.steps.len() == 1 => (1, true),
        // A lost II is common, another number is not.
        (_, Some(n), r) => (n, r.is_none_or(|r| r == n)),
        (some, None, Some(r)) if some.iter().any(|p| p.0 == r) => (r, true),
        ([one], None, None) => (one.0, clear || (one.0 == 1 && roman == Some(0))),
        (some, None, _) => (some[0].0, false),
    };
    Some(Found {
        modifier: m,
        // The name decides between descriptions that are much alike.
        score: place.score + name.map_or(0.0, |n| n.score * 0.2),
        start: place.start,
        end: place.end,
        reading: Reading {
            id: m.id.clone(),
            step,
            sure,
        },
    })
}

/// Every choice in the text, from top to bottom of each part of the screen.
pub fn read(lines: &[ScreenLine]) -> Vec<Reading> {
    let mut out: Vec<Reading> = Vec::new();
    let mut only_names = Vec::new();
    for block in blocks(lines) {
        let lines: Vec<Vec<Token>> = block.iter().map(|l| tokens(&l.text)).collect();
        let all = lines.concat();
        let mut found: Vec<Found> = Vec::new();
        for m in &Trial::embedded().modifiers {
            let name = named(m, &lines);
            match described(m, &all, name) {
                Some(f) => found.push(f),
                None => only_names.extend(name.and_then(|n| Some((m, n.roman?)))),
            }
        }
        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut kept: Vec<Found> = Vec::new();
        for f in found {
            // One piece of text is one choice.
            let taken = |k: &Found| f.start < k.end && k.start < f.end;
            if !kept.iter().any(taken) {
                kept.push(f);
            }
        }
        kept.sort_by_key(|f| f.start);
        for f in kept {
            debug_assert_eq!(f.modifier.id, f.reading.id);
            if !out.iter().any(|r| r.id == f.reading.id) {
                out.push(f.reading);
            }
        }
    }
    // Wagers share names, so a name alone does not tell which one it is.
    for (m, roman) in only_names.into_iter().filter(|(m, _)| !m.wager) {
        if !out.iter().any(|r| r.id == m.id) {
            let step = roman.clamp(1, m.steps.len());
            out.push(Reading {
                id: m.id.clone(),
                step,
                sure: false,
            });
        }
    }
    out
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

    /// A tooltip whose text wraps before `wrap` letters.
    fn tooltip(name: &str, text: &str, wrap: usize) -> Vec<ScreenLine> {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            match lines.last_mut() {
                Some(l) if !l.is_empty() && l.chars().count() + word.chars().count() < wrap => {
                    l.push(' ');
                    l.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        lines[0] = name.to_owned();
        (0..)
            .zip(&lines)
            .map(|(i, l)| at(600.0, 400.0 + 28.0 * f64::from(i), l))
            .collect()
    }

    fn reading(id: &str, step: usize, sure: bool) -> Reading {
        Reading {
            id: id.into(),
            step,
            sure,
        }
    }

    fn noise() -> Vec<ScreenLine> {
        vec![
            at(20.0, 20.0, "혼돈의 사원"),
            at(20.0, 60.0, "원소 저항 +75%"),
            at(2000.0, 1300.0, "생명력 1,532/1,532"),
            at(1100.0, 120.0, "라운드 3/10"),
        ]
    }

    #[test]
    fn every_choice_is_found_as_itself() {
        for m in &Trial::embedded().modifiers {
            for step in 1..=m.steps.len() {
                let name = match m.numbered && step > 1 {
                    true => m.label(step),
                    false => m.name.clone(),
                };
                let mut lines = noise();
                lines.extend(tooltip(&name, &m.step(step).text, 24));
                let got = read(&lines);
                assert_eq!(got.len(), 1, "{name}: {got:?}");
                assert_eq!((got[0].id.as_str(), got[0].step), (&*m.id, step), "{name}");
                // Only these read the same at every step.
                let alike = m.steps.len() > 1 && m.steps[0].text == m.steps[1].text;
                assert!(got[0].sure || (alike && step == 1), "{name}: {got:?}");
            }
        }
    }

    #[test]
    fn a_few_wrong_letters_do_no_harm() {
        let lines = tooltip(
            "흔돈의 몬스더 ll",
            "몬스터 가 피해의 1196를 추가 카오스 피헤로 획독",
            15,
        );
        assert_eq!(read(&lines), [reading("chaotic_monsters", 2, true)]);
    }

    #[test]
    fn a_number_that_contradicts_the_name_is_doubtful() {
        let lines = tooltip(
            "혼돈의 몬스터 III",
            "몬스터가 피해의 5%를 추가 카오스 피해로 획득",
            40,
        );
        assert_eq!(read(&lines), [reading("chaotic_monsters", 1, false)]);
    }

    #[test]
    fn a_clear_wording_needs_no_name() {
        let globules = &Trial::embedded().find("blood_globules").unwrap().steps;
        let lines = tooltip("?", &globules[0].text, 24);
        assert_eq!(read(&lines), [reading("blood_globules", 1, true)]);
        let numbers = "몬스터의 치명타 명중 확률 증가";
        assert!(!read(&tooltip("?", numbers, 24)).iter().any(|r| r.sure));
    }

    #[test]
    fn a_name_alone_is_doubtful() {
        let lines = [at(10.0, 10.0, "거리 감폭 II")];
        assert_eq!(read(&lines), [reading("lessened_reach", 2, false)]);
    }

    #[test]
    fn three_tooltips_side_by_side_are_three_choices() {
        let shift = |lines: Vec<ScreenLine>, by: f64| -> Vec<ScreenLine> {
            let moved = |l: ScreenLine| ScreenLine { x: l.x + by, ..l };
            lines.into_iter().map(moved).collect()
        };
        let mut lines = tooltip(
            "가뭄",
            "몬스터가 사망 시 부여하는 플라스크 및 호신부 충전 20% 감소",
            14,
        );
        lines.extend(shift(tooltip("저항 감소", "원소 저항 -15%", 14), 400.0));
        lines.extend(shift(
            tooltip(
                "피 안개",
                "도전 구역이 피 안개에 휩싸입니다. 피 안개 안의 몬스터들은 피해에 면역이 됩니다.",
                14,
            ),
            800.0,
        ));
        let ids: Vec<_> = read(&lines).into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["drought", "reduced_resistances", "blood_mist"]);
    }

    #[test]
    fn other_text_is_no_choice() {
        assert_eq!(read(&noise()), []);
        let item = "저항 감소 부적\n원소 저항 +15%\n몬스터 처치 시 생명력 회복\n받는 피해 10% 감소";
        assert_eq!(read(&tooltip("고대의 반지", item, 40)), []);
        assert_eq!(read(&[]), []);
    }
}
