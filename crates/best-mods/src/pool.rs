//! Puts modifiers from the pool on an item.

use data_catalog::pool::{RANGE, Rollable, Side};
use domain::{Item, Rarity};
use regex::Captures;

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
