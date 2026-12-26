//! Turns the text the game copies with Ctrl+C into an [`Item`].
//!
//! The text is split into sections by dashed lines, and every line is placed
//! somewhere: a property, a modifier, flavour text or `unknown_lines`.

mod flask;
mod lines;
mod price_note;
pub mod site;
mod words;

use data_catalog::Catalog;
use domain::*;
pub use price_note::{with_price, without_price};
use words::{Key, Words};

/// Raise when the same text would now give a different [`Item`].
pub const PARSER_VERSION: u32 = 6;

/// Far above any real item, and small enough to parse instantly.
const MAX_CHARS: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("아이템 정보가 아닙니다. 게임에서 아이템에 마우스를 올리고 Ctrl+C로 복사해 주세요.")]
    NotAnItem,
    #[error("내용이 너무 길어 아이템으로 인식하지 못했습니다.")]
    TooLong,
}

pub fn parse(raw: &str) -> Result<Item, ParseError> {
    if raw.chars().nth(MAX_CHARS).is_some() {
        return Err(ParseError::TooLong);
    }
    let raw = without_price(raw);
    let mut sections = split_sections(raw);
    let words = sections
        .first()
        .and_then(|s| Words::detect(s))
        .ok_or(ParseError::NotAnItem)?;

    let first = sections.remove(0);
    let mut class_text = String::new();
    let mut rarity = None;
    let mut names = Vec::new();
    for line in first {
        match words.property(line) {
            Some((Key::Class, v)) => class_text = v.to_owned(),
            Some((Key::Rarity, v)) => rarity = Some(words.rarity(v)),
            _ if words.is_cannot_use(line) => {}
            _ => names.push(line),
        }
    }
    let rarity = rarity.ok_or(ParseError::NotAnItem)?;
    // The "cannot use" warning pushes the name into its own section.
    if names.is_empty() && !sections.is_empty() {
        names = sections.remove(0);
    }
    let (name, base) = match names[..] {
        [] => return Err(ParseError::NotAnItem),
        [base] => (None, base),
        [name, base, ..] => (Some(name.to_owned()), base),
    };

    let mut item = Item {
        raw: raw.to_owned(),
        parser_version: PARSER_VERSION,
        locale: words.locale,
        class: words.class(&class_text),
        goods: words.goods(&class_text),
        class_text,
        rarity,
        name,
        base: words.strip_quality_prefix(base).to_owned(),
        item_level: None,
        properties: Properties::default(),
        requirements: Requirements::default(),
        mods: Vec::new(),
        granted_skills: Vec::new(),
        identified: true,
        corrupted: false,
        mirrored: false,
        note: None,
        flavour: Vec::new(),
        details: Vec::new(),
        about: Vec::new(),
        unknown_lines: names.iter().skip(2).map(|s| s.to_string()).collect(),
    };
    item.properties.flask = item.class.is_flask().then(Flask::default);
    let has_headers = sections.iter().flatten().any(|l| l.starts_with('{'));
    for section in sections {
        read_section(&mut item, words, &section, has_headers);
    }
    Ok(item)
}

fn split_sections(raw: &str) -> Vec<Vec<&str>> {
    let mut sections = vec![Vec::new()];
    for line in raw.lines().map(str::trim) {
        if line.len() >= 4 && line.bytes().all(|b| b == b'-') {
            sections.push(Vec::new());
        } else if !line.is_empty() {
            sections.last_mut().expect("never empty").push(line);
        }
    }
    sections.retain(|s| !s.is_empty());
    sections
}

fn read_section(item: &mut Item, words: &Words, section: &[&str], has_headers: bool) {
    let mut under_header = false;
    let effects = item.class.is_flask() && flask::is_printed(section);
    let takes_effects = !has_headers && takes_unique_effects(item);
    for &line in section {
        if let Some(header) = lines::modifier_header(line, words) {
            item.mods.push(header);
            under_header = true;
        } else if under_header {
            let (parsed, marks) = lines::mod_line(line, item.locale, item.class);
            let current = item.mods.last_mut().expect("a header was just read");
            current.desecrated |= marks.desecrated;
            current.fractured |= marks.fractured;
            current.crafted |= marks.crafted;
            current.lines.push(parsed);
        } else if !read_property(item, words, line) {
            match &mut item.properties.flask {
                Some(flask) if effects => flask.effect.push(line.to_owned()),
                _ => read_loose_line(item, line, has_headers, takes_effects),
            }
        }
    }
}

/// Written on every item of a kind, whatever it does.
const MANUAL: [&str; 4] = [
    "Shift + 클릭으로 아이템 나누기",
    "Shift click to unstack",
    "패시브 스킬 트리에서 포인트를 할당한 주얼 슬롯에 장착",
    "Place into an allocated Jewel Socket",
];

/// `중첩 개수: 3/20`. A sentence with a colon in it is not one.
fn detail(line: &str) -> Option<(&str, &str)> {
    let (label, value) = line.split_once(": ")?;
    (label.chars().count() <= MAX_LABEL).then(|| (label.trim(), value.trim()))
}

const MAX_LABEL: usize = 24;

/// Whether the next section without headers can hold a unique's own effects.
/// They come first; what follows them is flavour text.
fn takes_unique_effects(item: &Item) -> bool {
    let effect =
        |m: &Mod| m.origin == ModOrigin::Unique && !(m.fractured || m.desecrated || m.crafted);
    item.rarity == Rarity::Unique && item.identified && !item.mods.iter().any(effect)
}

/// What the parser has no field for, though it is not a modifier either.
fn is_state(item: &Item, line: &str) -> bool {
    ["축성", "Sanctified"].contains(&line)
        || ["퀄리티", "Quality"].iter().any(|q| line.starts_with(q))
        // Unknown properties are printed above the item level.
        || (item.item_level.is_none() && detail(line).is_some())
}

/// A line outside any modifier header that is not a property.
fn read_loose_line(item: &mut Item, line: &str, has_headers: bool, takes_effects: bool) {
    if MANUAL.iter().any(|m| line.starts_with(m)) {
        return;
    }
    if matches!(item.class, ItemClass::Jewel | ItemClass::Other)
        && let Some((label, value)) = detail(line)
    {
        item.details.push(Detail {
            label: label.to_owned(),
            value: value.to_owned(),
        });
        return;
    }
    // Nothing on these is measured, and the wording explains itself.
    if item.class == ItemClass::Other {
        if item.rarity == Rarity::Unique && has_headers {
            item.flavour.push(line.to_owned());
        } else {
            item.about.push(line.to_owned());
        }
        return;
    }
    let (parsed, marks) = lines::mod_line(line, item.locale, item.class);
    let unique = item.rarity == Rarity::Unique;
    // Most effects of uniques are in no dictionary, so the place tells.
    let effect = unique && !has_headers && !is_state(item, line);
    let marked = marks.fractured || marks.desecrated || marks.crafted;
    if marks.origin.is_some()
        || (parsed.stat.is_some() && !has_headers)
        || (effect && (takes_effects || marked))
    {
        let plain = if unique {
            ModOrigin::Unique
        } else {
            ModOrigin::Unspecified
        };
        item.mods.push(Mod {
            origin: marks.origin.unwrap_or(plain),
            name: None,
            tier: None,
            fractured: marks.fractured,
            desecrated: marks.desecrated,
            crafted: marks.crafted,
            lines: vec![parsed],
        });
    } else if unique && (has_headers || effect) {
        item.flavour.push(line.to_owned());
    } else {
        item.unknown_lines.push(line.to_owned());
    }
}

/// Returns false when the line is not a property, flag or note.
fn read_property(item: &mut Item, words: &Words, line: &str) -> bool {
    let flask = item.properties.flask.as_mut();
    if flask.is_some_and(|f| flask::read(f, line)) {
        // One line can hold several numbers.
    } else if words.is_corrupted(line) {
        item.corrupted = true;
    } else if words.is_mirrored(line) {
        item.mirrored = true;
    } else if words.is_unidentified(line) {
        item.identified = false;
    } else if words.is_fractured_item(line) {
        // Each fractured modifier already says so.
    } else if let Some((key, value)) = words.property(line) {
        return set_property(item, words, key, value);
    } else {
        return false;
    }
    true
}

fn set_property(item: &mut Item, words: &Words, key: Key, value: &str) -> bool {
    let p = &mut item.properties;
    let number = lines::first_number(value);
    match key {
        Key::ItemLevel => item.item_level = number.map(|n| n as u32),
        Key::Requires => item.requirements = words.requirements(value),
        Key::GrantsSkill => item.granted_skills.push(value.to_owned()),
        Key::Note => item.note = Some(value.to_owned()),
        Key::Sockets => p.sockets = value.split_whitespace().count() as u32,
        Key::Socketed => p.socketed.extend(value.split(", ").map(str::to_owned)),
        Key::Quality => p.quality = number,
        Key::Physical => p.physical = lines::damage_ranges(value).first().copied(),
        Key::Elemental => p.elemental.extend(lines::damage_ranges(value)),
        Key::Chaos => p.chaos = lines::damage_ranges(value).first().copied(),
        Key::CriticalChance => p.critical_chance = number,
        Key::AttacksPerSecond => p.attacks_per_second = number,
        Key::ReloadTime => p.reload_time = number,
        Key::Armour => p.armour = number,
        Key::Evasion => p.evasion = number,
        Key::EnergyShield => p.energy_shield = number,
        Key::BlockChance => p.block_chance = number,
        Key::Spirit => p.spirit = number,
        Key::Class | Key::Rarity => return false,
    }
    true
}

pub(crate) fn catalog() -> &'static Catalog {
    Catalog::embedded()
}
