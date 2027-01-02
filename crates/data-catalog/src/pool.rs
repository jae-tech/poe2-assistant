//! What a rare item can roll by itself, by kind of item and item level, and
//! how good a roll is among all that its kind can have.

use crate::Catalog;
use domain::{Item, ItemClass, Locale, Mod, ModOrigin};
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::sync::{LazyLock, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Prefix,
    Suffix,
}

#[derive(Deserialize)]
struct Tier {
    level: u32,
    lines: Vec<String>,
}

#[derive(Deserialize)]
struct Family {
    side: Side,
    group: String,
    on: Vec<String>,
    tiers: Vec<Tier>,
}

/// Made by `data/make-pool.mjs`.
#[derive(Deserialize)]
pub struct Pool {
    pub patch: String,
    families: Vec<Family>,
    /// The same families as numbers, filled in after reading.
    #[serde(skip)]
    ladders: Vec<Ladder>,
}

/// The tiers of a family, the lowest first.
#[derive(Debug)]
struct Ladder {
    side: Side,
    group: String,
    on: Vec<String>,
    /// Sorted. Families with a line the dictionary does not know are left out.
    stats: Vec<String>,
    /// For each tier the item level it needs and, for each of `stats`, the
    /// ends of its range. Two-number lines count their mean, like elsewhere.
    steps: Vec<(u32, Vec<(f64, f64)>)>,
}

/// A modifier that an item has room for.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub side: Side,
    pub stats: Vec<String>,
    /// The item level is high enough for the best tier of its kind.
    pub full: bool,
}

/// The best tier of a modifier at some item level.
#[derive(Debug, Clone, PartialEq)]
pub struct Rollable {
    pub side: Side,
    /// An item has at most one modifier of a group.
    pub group: String,
    /// The game's wording with the roll ranges: `물리 피해 (110-134)% 증가`.
    pub lines: Vec<String>,
    /// The item level the tier needs.
    pub level: u32,
}

/// `(110-134)`, the range of a roll.
pub static RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((\d+(?:\.\d+)?)-(\d+(?:\.\d+)?)\)").expect("valid pattern"));
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").expect("valid pattern"));

impl Pool {
    /// The embedded data. It is checked by tests, so it always loads.
    pub fn embedded() -> &'static Pool {
        static POOL: OnceLock<Pool> = OnceLock::new();
        POOL.get_or_init(|| {
            let mut pool: Pool = serde_json::from_str(include_str!("../data/pool.json"))
                .expect("embedded pool is valid");
            let catalog = Catalog::embedded();
            let ladders = pool.families.iter().filter_map(|f| ladder(f, catalog));
            pool.ladders = ladders.collect();
            pool
        })
    }

    /// What an item like `worn` can roll. Empty for kinds without data.
    pub fn at(&self, worn: &Item, item_level: u32) -> Vec<Rollable> {
        let Some(key) = key(worn) else {
            return Vec::new();
        };
        let mut out: Vec<(Rollable, Vec<String>)> = Vec::new();
        for family in self.families.iter().filter(|f| f.on.contains(&key)) {
            let tiers = family.tiers.iter().filter(|t| t.level <= item_level);
            let Some(best) = tiers.max_by_key(|t| t.level) else {
                continue;
            };
            let wording = wording(&best.lines);
            let new = Rollable {
                side: family.side,
                group: family.group.clone(),
                lines: best.lines.clone(),
                level: best.level,
            };
            // The higher tiers of some modifiers are only for some items, so
            // they stand as a family of their own.
            let same = |(r, w): &&mut (Rollable, Vec<String>)| {
                r.side == new.side && r.group == new.group && *w == wording
            };
            match out.iter_mut().find(same) {
                Some((known, _)) if known.level < new.level => *known = new,
                Some(_) => {}
                None => out.push((new, wording)),
            }
        }
        out.into_iter().map(|(r, _)| r).collect()
    }

    fn ladders(&self, item: &Item) -> impl Iterator<Item = &Ladder> {
        let keys = keys(item);
        let fits = move |l: &&Ladder| l.on.iter().any(|on| keys.contains(on));
        self.ladders.iter().filter(fits)
    }

    /// Whether it is known what such an item can roll.
    pub fn covers(&self, item: &Item) -> bool {
        self.ladders(item).next().is_some()
    }

    /// Where a modifier stands among all rolls its kind of item can have: 0 for
    /// the lowest roll of the lowest tier, 1 for the highest of the best one.
    /// `None` for what does not roll by itself.
    pub fn standing(&self, item: &Item, m: &Mod) -> Option<f64> {
        let side = side(m);
        let mut lines: Vec<(&str, f64)> = Vec::new();
        for line in m.lines.iter().filter(|l| !l.values.is_empty()) {
            let sum: f64 = line.values.iter().map(|v| v.value).sum();
            lines.push((line.stat.as_deref()?, sum / line.values.len() as f64));
        }
        lines.sort_by(|a, b| a.0.cmp(b.0));
        let same = |l: &&Ladder| {
            side.is_none_or(|s| s == l.side)
                && l.stats.len() == lines.len()
                && l.stats.iter().zip(&lines).all(|(a, b)| a == b.0)
        };
        let mut steps: Vec<_> = self
            .ladders(item)
            .filter(same)
            .flat_map(|l| &l.steps)
            .collect();
        steps.sort_by_key(|(level, _)| *level);
        let (first, last) = (steps.first()?, steps.last()?);
        let places = lines.iter().enumerate().map(|(i, (_, value))| {
            let (low, high) = (first.1[i], last.1[i]);
            // Some get better as the number falls.
            let (worst, best) = if low.0 + low.1 <= high.0 + high.1 {
                (low.0, high.1)
            } else {
                (low.1, high.0)
            };
            if worst == best {
                return 1.0;
            }
            ((value - worst) / (best - worst)).clamp(0.0, 1.0)
        });
        Some(places.sum::<f64>() / lines.len() as f64)
    }

    /// What could still be added at the item's level, one entry for each kind
    /// of modifier. Empty when the text does not tell prefixes from suffixes.
    pub fn room(&self, item: &Item) -> Vec<Room> {
        let Some((prefixes, suffixes)) = item.open_affixes() else {
            return Vec::new();
        };
        let all: Vec<&Ladder> = self.ladders(item).collect();
        let has = |m: &Mod| {
            let stats: BTreeSet<&str> = m.lines.iter().filter_map(|l| l.stat.as_deref()).collect();
            let (side, stats) = (side(m), stats);
            all.iter()
                .filter(|l| side.is_none_or(|s| s == l.side))
                .filter(|l| l.stats.iter().map(String::as_str).collect::<BTreeSet<_>>() == stats)
                .map(|l| (l.side, l.group.as_str()))
                .collect::<Vec<_>>()
        };
        let taken: Vec<(Side, &str)> = item.explicit_mods().flat_map(has).collect();
        let level = item.item_level.unwrap_or(0);
        let mut out: Vec<(Room, u32, u32)> = Vec::new();
        for l in &all {
            let open = match l.side {
                Side::Prefix => prefixes,
                Side::Suffix => suffixes,
            };
            if open == 0 || taken.contains(&(l.side, l.group.as_str())) {
                continue;
            }
            let levels = l.steps.iter().map(|(level, _)| *level);
            let (Some(lowest), Some(highest)) = (levels.clone().min(), levels.max()) else {
                continue;
            };
            let known = out
                .iter_mut()
                .find(|(r, ..)| r.side == l.side && r.stats == l.stats);
            if let Some((_, low, high)) = known {
                (*low, *high) = ((*low).min(lowest), (*high).max(highest));
            } else {
                let room = Room {
                    side: l.side,
                    stats: l.stats.clone(),
                    full: false,
                };
                out.push((room, lowest, highest));
            }
        }
        let fits = out.into_iter().filter(|(_, lowest, _)| *lowest <= level);
        fits.map(|(room, _, highest)| Room {
            full: highest <= level,
            ..room
        })
        .collect()
    }
}

fn side(m: &Mod) -> Option<Side> {
    match m.origin {
        ModOrigin::Prefix => Some(Side::Prefix),
        ModOrigin::Suffix => Some(Side::Suffix),
        _ => None,
    }
}

fn ladder(family: &Family, catalog: &Catalog) -> Option<Ladder> {
    let mut stats: Vec<String> = Vec::new();
    let mut steps = Vec::new();
    for tier in &family.tiers {
        let mut lines = Vec::new();
        for line in &tier.lines {
            // A line without numbers says the same in every tier.
            if let Some(read) = read_line(line, catalog)? {
                lines.push(read);
            }
        }
        lines.sort_by(|a, b| a.0.cmp(&b.0));
        let (names, ranges): (Vec<String>, Vec<(f64, f64)>) = lines
            .into_iter()
            .map(|(s, low, high)| (s, (low, high)))
            .unzip();
        if stats.is_empty() {
            stats = names;
        } else if stats != names {
            return None;
        }
        steps.push((tier.level, ranges));
    }
    (!stats.is_empty()).then(|| Ladder {
        side: family.side,
        group: family.group.clone(),
        on: family.on.clone(),
        stats,
        steps,
    })
}

/// The stat of a line and the ends of its range. The outer `None` is for a
/// line the dictionary does not know, the inner one for one without numbers.
#[expect(clippy::option_option, reason = "both mean something else")]
fn read_line(line: &str, catalog: &Catalog) -> Option<Option<(String, f64, f64)>> {
    let mut ranges: Vec<(f64, f64)> = Vec::new();
    let marked = RANGE.replace_all(line, |c: &regex::Captures| {
        let (a, b): (f64, f64) = (c[1].parse().unwrap_or(0.0), c[2].parse().unwrap_or(0.0));
        format!("<{}|{}>", a.min(b), a.max(b))
    });
    let mut template = String::new();
    let mut rest = marked.as_ref();
    while let Some(at) = rest.find(|c: char| c == '<' || c.is_ascii_digit()) {
        let (before, from) = rest.split_at(at);
        template.push_str(before.strip_suffix(['+', '-']).unwrap_or(before));
        let (range, after) = if let Some(inner) = from.strip_prefix('<') {
            let (range, after) = inner.split_once('>')?;
            let (low, high) = range.split_once('|')?;
            ((low.parse().ok()?, high.parse().ok()?), after)
        } else {
            let end = from.find(|c: char| !(c.is_ascii_digit() || c == '.'));
            let (number, after) = from.split_at(end.unwrap_or(from.len()));
            if after.starts_with("초마다") || after.starts_with("회당") {
                template.push_str(number);
                rest = after;
                continue;
            }
            let number: f64 = number.parse().ok()?;
            ((number, number), after)
        };
        ranges.push(range);
        template.push('#');
        rest = after;
    }
    template.push_str(rest);
    let found = catalog.find(Locale::Ko, &template)?;
    for f in found.fixed.iter().rev() {
        if ranges.get(f.place)?.0 != f.number {
            return None;
        }
        ranges.remove(f.place);
    }
    if ranges.is_empty() {
        return Some(None);
    }
    let n = ranges.len() as f64;
    let mean = |end: fn(&(f64, f64)) -> f64| ranges.iter().map(end).sum::<f64>() / n;
    let (low, high) = (mean(|r| r.0), mean(|r| r.1));
    let (low, high) = if found.negated {
        (-high, -low)
    } else {
        (low, high)
    };
    Some(Some((found.stat.id.clone(), low, high)))
}

/// The lines without their numbers.
fn wording(lines: &[String]) -> Vec<String> {
    let plain = |l: &String| {
        let ranges = RANGE.replace_all(l, "#");
        NUMBER.replace_all(&ranges, "#").into_owned()
    };
    lines.iter().map(plain).collect()
}

/// Like `key`, with every kind of armour where the text does not show which.
fn keys(item: &Item) -> Vec<String> {
    if let Some(key) = key(item) {
        return vec![key];
    }
    let plain = match item.class {
        ItemClass::Helmet => "helmet",
        ItemClass::BodyArmour => "bodyArmour",
        ItemClass::Gloves => "gloves",
        ItemClass::Boots => "boots",
        ItemClass::Shield => "shield",
        _ => return Vec::new(),
    };
    let all = [
        "str",
        "dex",
        "int",
        "str_dex",
        "str_int",
        "dex_int",
        "str_dex_int",
    ];
    all.iter().map(|a| format!("{plain}_{a}")).collect()
}

/// The name of the item's pool in the data.
fn key(item: &Item) -> Option<String> {
    let p = &item.properties;
    // An armour's own numbers tell which attributes its base is for.
    let attributes: Vec<&str> = [
        (p.armour, "str"),
        (p.evasion, "dex"),
        (p.energy_shield, "int"),
    ]
    .into_iter()
    .filter_map(|(printed, name)| printed.map(|_| name))
    .collect();
    let attributes = attributes.join("_");
    let plain = match item.class {
        ItemClass::Helmet => "helmet",
        ItemClass::BodyArmour => "bodyArmour",
        ItemClass::Gloves => "gloves",
        ItemClass::Boots => "boots",
        ItemClass::Shield => "shield",
        ItemClass::Ring => return Some("ring".into()),
        ItemClass::Amulet => return Some("amulet".into()),
        ItemClass::Belt => return Some("belt".into()),
        ItemClass::Quiver => return Some("quiver".into()),
        ItemClass::Focus => return Some("focus".into()),
        ItemClass::Buckler => return Some("buckler".into()),
        class if class.is_weapon() => {
            let name = serde_json::to_value(class).ok()?;
            return Some(name.as_str()?.to_owned());
        }
        _ => return None,
    };
    (!attributes.is_empty()).then(|| format!("{plain}_{attributes}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A family that cannot be read counts as unknown, so none may be lost
    /// without notice.
    #[test]
    fn nearly_every_family_is_read() {
        let pool = Pool::embedded();
        let unread = pool.families.iter().filter(|f| {
            let read = pool
                .ladders
                .iter()
                .any(|l| l.group == f.group && l.on == f.on);
            !read
                && f.tiers
                    .iter()
                    .flat_map(|t| &t.lines)
                    .any(|l| NUMBER.is_match(l))
        });
        let unread: Vec<_> = unread.map(|f| &f.tiers[0].lines).collect();
        assert!(unread.len() <= 1, "{unread:#?}");
    }
}
