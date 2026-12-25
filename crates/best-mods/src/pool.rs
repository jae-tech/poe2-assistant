//! What a rare item can roll by itself, by kind of item and item level.

use domain::{Item, ItemClass, Rarity};
use regex::{Captures, Regex};
use serde::Deserialize;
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

/// Made by `data/make.mjs`.
#[derive(Deserialize)]
pub struct Pool {
    pub patch: String,
    families: Vec<Family>,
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

static RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((\d+(?:\.\d+)?)-(\d+(?:\.\d+)?)\)").expect("valid pattern"));
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").expect("valid pattern"));

impl Pool {
    /// The embedded data. It is checked by tests, so it always loads.
    pub fn embedded() -> &'static Pool {
        static POOL: OnceLock<Pool> = OnceLock::new();
        POOL.get_or_init(|| {
            serde_json::from_str(include_str!("../data/pool.json")).expect("embedded pool is valid")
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
}

/// The lines without their numbers.
fn wording(lines: &[String]) -> Vec<String> {
    let plain = |l: &String| {
        let ranges = RANGE.replace_all(l, "#");
        NUMBER.replace_all(&ranges, "#").into_owned()
    };
    lines.iter().map(plain).collect()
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

/// `110-134` as the game copies a roll in the middle: `122(110-134)`.
fn rolled(line: &str) -> String {
    let middle = |c: &Captures| {
        let (low, high) = (&c[1], &c[2]);
        let mean = [low, high]
            .iter()
            .filter_map(|n| n.parse::<f64>().ok())
            .sum::<f64>()
            / 2.0;
        let value = if low.contains('.') || high.contains('.') {
            format!("{mean:.1}")
        } else {
            format!("{}", mean.floor())
        };
        format!("{value}({low}-{high})")
    };
    RANGE.replace_all(line, middle).into_owned()
}

/// The worn item as a rare one that rolled `mods` instead of its own. Its
/// base, quality, runes and implicit stay.
pub fn with_mods(worn: &Item, mods: &[&Rollable]) -> Item {
    let mut text = format!(
        "아이템 종류: {}\n아이템 희귀도: 희귀\n옵션\n{}\n--------\n",
        worn.class_text, worn.base
    );
    for m in mods {
        let side = match m.side {
            Side::Prefix => "접두어",
            Side::Suffix => "접미어",
        };
        text.push_str(&format!("{{ {side} 속성 부여 \"옵션\" (등급: 1) }}\n"));
        for line in &m.lines {
            text.push_str(&rolled(line));
            text.push('\n');
        }
    }
    let mut item = worn.clone();
    item.rarity = Rarity::Rare;
    item.name = Some("옵션".to_owned());
    item.mods.retain(|m| !m.is_explicit());
    if let Ok(new) = item_parser::parse(&text) {
        item.mods.extend(new.mods);
    }
    item.raw = text;
    item
}
