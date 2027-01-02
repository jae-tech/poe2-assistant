//! Texts for the search box of the game's stash, which lights up what
//! matches. They pick out rare equipment that may be worth selling by the
//! same numbers as `resale`; the verdict still comes from the copied item.
//!
//! The box takes regular expressions: every quoted part has to be found, and
//! a dot stands for a space too. `data/searches.json` has the wording. Only
//! the Korean client is covered.

use crate::resale::{Group, Want, groups};
use domain::ItemClass;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use ts_rs::TS;

/// How much the box takes, according to public sources.
const LONGEST: usize = 250;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StashSearch {
    pub label: String,
    /// More than one where a single text would be too long for the box.
    pub texts: Vec<String>,
}

#[derive(Deserialize)]
struct Slot {
    /// One of its group in `resale.json`.
    class: ItemClass,
    label: String,
    text: String,
}

#[derive(Deserialize)]
struct Line {
    /// They share the wording. A want that has the first one uses the line.
    stats: Vec<String>,
    /// `#` stands for the number.
    text: String,
    /// The part of the wanted number that one line has to reach: half where
    /// buyers add lines up, more than all where only the upper end of a range
    /// is looked at and its average is wanted.
    #[serde(default = "whole")]
    share: f64,
}

fn whole() -> f64 {
    1.0
}

#[derive(Deserialize)]
struct File {
    slots: Vec<Slot>,
    lines: Vec<Line>,
}

fn file() -> &'static File {
    static FILE: OnceLock<File> = OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!("../data/searches.json"))
            .expect("embedded search data is valid")
    })
}

impl Line {
    fn least(&self, want: &Want) -> Option<u32> {
        let times = want.stats.get(&self.stats[0])?;
        Some((want.good * self.share / times).ceil() as u32)
    }

    fn search(&self, want: &Want) -> Option<String> {
        Some(self.text.replace('#', &at_least(self.least(want)?)))
    }
}

/// Matches the whole numbers from `n` on, up to one digit more than `n` has.
fn at_least(n: u32) -> String {
    let digits: Vec<u32> = n.to_string().bytes().map(|b| u32::from(b - b'0')).collect();
    let mut ways = Vec::new();
    for (i, digit) in digits.iter().enumerate().rev() {
        let last = i + 1 == digits.len();
        let from = if last { *digit } else { digit + 1 };
        let class = match from {
            10.. => continue,
            9 => "9".to_owned(),
            0 => r"\d".to_owned(),
            8 => "[89]".to_owned(),
            _ => format!("[{from}-9]"),
        };
        let same: String = digits[..i].iter().map(u32::to_string).collect();
        ways.push(format!(
            "{same}{class}{}",
            r"\d".repeat(digits.len() - i - 1)
        ));
    }
    if digits.len() < 3 {
        ways.push(r"\d".repeat(digits.len() + 1));
    }
    match ways.as_slice() {
        [one] => one.clone(),
        _ => format!("({})", ways.join("|")),
    }
}

fn any_of<'a>(wants: impl Iterator<Item = &'a Want>) -> Vec<String> {
    let mut found = Vec::new();
    for want in wants {
        for text in file().lines.iter().filter_map(|l| l.search(want)) {
            if !found.contains(&text) {
                found.push(text);
            }
        }
    }
    found
}

/// As few texts as fit the box, each looking for one of `ways`.
fn split(start: &str, ways: Vec<String>) -> Vec<String> {
    let whole = |part: &str| format!("{start} \"{part}\"");
    let mut out = Vec::new();
    let mut part = String::new();
    for way in ways {
        let longer = if part.is_empty() {
            way.clone()
        } else {
            format!("{part}|{way}")
        };
        if whole(&longer).chars().count() > LONGEST {
            out.push(whole(&part));
            part = way;
        } else {
            part = longer;
        }
    }
    out.push(whole(&part));
    out
}

/// No text can ask for two modifiers of a list, so each asks for what most
/// of the rare items in a stash do not have.
fn texts(slot: &Slot, group: &Group) -> Vec<String> {
    let start = format!("\"종류:.{}\" \"도:.희귀\"", slot.text);
    let only = |chosen: &dyn Fn(&Want) -> bool| {
        any_of(group.wants.iter().filter(|w| !w.minor && chosen(w)))
    };
    let needed = |w: &Want| group.needs.contains(&w.label);
    match group.needs.len() {
        // The one it needs does not sell the item alone either.
        1 => {
            let start = format!("{start} \"{}\"", only(&needed).join("|"));
            split(&start, only(&|w| !needed(w)))
        }
        // Two of these can sell it together, so nothing else is asked for.
        2.. => split(&start, only(&needed)),
        // Nearly everything has some resistance. It counts next to something
        // else, which is found by itself, or as elemental and chaos together.
        0 => {
            let elemental = |w: &Want| w.stats.contains_key("fire_resistance");
            let chaos = |w: &Want| w.stats.contains_key("chaos_resistance");
            let mut out = split(&start, only(&|w| !elemental(w) && !chaos(w)));
            let (elemental, chaos) = (only(&elemental), only(&chaos));
            if !elemental.is_empty() && !chaos.is_empty() {
                let start = format!("{start} \"{}\"", chaos.join("|"));
                out.extend(split(&start, elemental));
            }
            out
        }
    }
}

/// One for each kind of equipment, for the Korean client. Jewels are left
/// out: nearly every one has a modifier that some buyer wants.
pub fn stash_searches() -> Vec<StashSearch> {
    let slots = file().slots.iter();
    slots
        .filter_map(|slot| {
            let group = groups().iter().find(|g| g.classes.contains(&slot.class))?;
            Some(StashSearch {
                label: slot.label.clone(),
                texts: texts(slot, group),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Demand, resale};
    use data_catalog::Catalog;
    use regex::Regex;

    /// Looks for them the way the game's box is described.
    fn finds(search: &str, item: &str) -> bool {
        let parts = search.trim_matches('"').split("\" \"");
        let mut parts = parts.map(|p| Regex::new(p).unwrap());
        parts.all(|p| p.is_match(item))
    }

    fn found(item: &str) -> bool {
        let searches = stash_searches();
        let mut texts = searches.iter().flat_map(|s| &s.texts);
        texts.any(|t| finds(t, item))
    }

    #[test]
    fn numbers_match_from_the_least_on() {
        for n in 1..=250 {
            let least = Regex::new(&format!("^{}$", at_least(n))).unwrap();
            let end = if n < 10 { 100 } else { 1000 };
            for v in 0..end {
                assert_eq!(least.is_match(&v.to_string()), v >= n, "{v} for {n}");
            }
        }
    }

    #[test]
    fn every_kind_but_jewels_has_a_search_that_fits_the_box() {
        let groups = groups().iter();
        let kinds = groups.filter(|g| !g.classes.contains(&ItemClass::Jewel));
        let searches = stash_searches();
        assert_eq!(searches.len(), kinds.count());
        for text in searches.iter().flat_map(|s| &s.texts) {
            assert!(text.chars().count() <= LONGEST, "{text}");
            assert!(!text.contains("\"\""), "{text}");
        }
    }

    /// The game writes a plus in front of what is not an increase.
    fn written(template: &str, n: u32) -> String {
        if template.contains("#~#") {
            return template.replacen('#', "1", 1).replace('#', &n.to_string());
        }
        let plus = template.ends_with('#') || template.ends_with("#%");
        let sign = if plus { "+" } else { "" };
        template.replace('#', &format!("{sign}{n}"))
    }

    #[test]
    fn every_wanted_modifier_is_found_from_its_number_on() {
        let catalog = Catalog::embedded();
        for group in groups() {
            if group.classes.contains(&ItemClass::Jewel) {
                continue;
            }
            for want in group.wants.iter().filter(|w| !w.minor) {
                let mut covered = Vec::new();
                for line in &file().lines {
                    let Some(least) = line.least(want) else {
                        continue;
                    };
                    covered.extend(&line.stats);
                    let search = Regex::new(&line.search(want).unwrap()).unwrap();
                    for stat in line.stats.iter().filter(|s| want.stats.contains_key(*s)) {
                        for text in &catalog.stat(stat).unwrap().ko {
                            let enough = written(text, least);
                            assert!(search.is_match(&enough), "{search} misses {enough}");
                            let less = written(text, least - 1);
                            assert!(!search.is_match(&less), "{search} finds {less}");
                        }
                    }
                }
                for stat in want.stats.keys() {
                    // Half of these two is chaos, which has its own line.
                    let half = want.label == "원소 저항 합계" && stat.contains("_chaos_");
                    assert!(half || covered.contains(&stat), "{}: {stat}", want.label);
                }
            }
        }
    }

    fn rare(class: &str, mods: &str) -> String {
        format!(
            "아이템 종류: {class}\n아이템 희귀도: 희귀\n폭풍 걸음\n베이스\n--------\n아이템 레벨: 80\n--------\n{mods}\n"
        )
    }

    #[test]
    fn what_the_verdict_recommends_is_found() {
        for (class, mods) in [
            ("반지", "생명력 최대치 +125\n화염 저항 +34%\n냉기 저항 +38%"),
            ("반지", "화염 저항 +45%\n번개 저항 +45%\n카오스 저항 +20%"),
            ("목걸이", "모든 근접 스킬 레벨 +3\n정신력 +40"),
            (
                "허리띠",
                "생명력 최대치 +165\n번개 저항 +40%\n냉기 저항 +30%",
            ),
            ("장화", "이동 속도 35% 증가\n생명력 최대치 +120"),
            ("한손 철퇴", "물리 피해 172% 증가\n물리 피해 20~34 추가"),
            ("양손 철퇴", "물리 피해 172% 증가\n공격 속도 21% 증가"),
            ("지팡이", "모든 냉기 주문 스킬 레벨 +5\n시전 속도 40% 증가"),
        ] {
            let text = rare(class, mods);
            let item = item_parser::parse(&text).unwrap();
            assert_eq!(resale(&item, None).unwrap().demand, Demand::High, "{text}");
            assert!(found(&text), "{text}");
        }
    }

    #[test]
    fn one_resistance_alone_is_not_found() {
        for class in ["반지", "투구", "장갑"] {
            assert!(!found(&rare(class, "화염 저항 +40%\n마나 최대치 +30")));
        }
    }

    #[test]
    fn boots_need_speed_and_something_else() {
        let good = "이동 속도 30% 증가\n생명력 최대치 +120";
        assert!(found(&rare("장화", good)));
        assert!(!found(&rare(
            "장화",
            "이동 속도 30% 증가\n생명력 최대치 +20"
        )));
        assert!(!found(&rare(
            "장화",
            "이동 속도 10% 증가\n생명력 최대치 +120"
        )));
        assert!(!found(
            &rare("장화", good).replace("희귀도: 희귀", "희귀도: 고유")
        ));
    }
}
