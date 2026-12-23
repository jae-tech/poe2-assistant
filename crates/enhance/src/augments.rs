//! The runes and soul cores the app can recommend.
//!
//! `data/augments.json` holds only what gives a stat from the catalog. The
//! rest of the game's runes change how a skill works, which the app cannot
//! weigh.

use domain::ItemClass;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum On {
    /// Weapons that attack.
    Weapon,
    /// Wands and staves.
    Caster,
    Armour,
    Gloves,
    Boots,
    Any,
}

impl On {
    pub fn fits(self, class: ItemClass) -> bool {
        match self {
            Self::Weapon => class.is_attack_weapon(),
            Self::Caster => matches!(class, ItemClass::Wand | ItemClass::Staff),
            Self::Armour => class.is_armour(),
            Self::Gloves => class == ItemClass::Gloves,
            Self::Boots => class == ItemClass::Boots,
            Self::Any => true,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Augment {
    pub name: String,
    /// The same for every tier of one rune.
    pub family: String,
    pub on: On,
    /// The character level it needs.
    pub level: u32,
    /// Only one can be worn.
    pub limited: bool,
    /// Id in the catalog.
    pub stat: String,
    /// The mean, for lines with two numbers.
    pub value: f64,
    /// The game's words for what it gives.
    pub text: String,
}

#[derive(Deserialize)]
struct File {
    augments: Vec<Augment>,
}

static ALL: LazyLock<Vec<Augment>> = LazyLock::new(|| {
    let file: File = serde_json::from_str(include_str!("../data/augments.json"))
        .expect("embedded augment data is valid");
    file.augments
});

pub fn all() -> &'static [Augment] {
    &ALL
}

/// The best tier of each family that a character of this level can use.
pub fn usable(class: ItemClass, level: u32) -> Vec<&'static Augment> {
    let mut out: Vec<&Augment> = Vec::new();
    for a in all()
        .iter()
        .filter(|a| a.on.fits(class) && a.level <= level)
    {
        match out.iter_mut().find(|o| o.family == a.family) {
            Some(known) if known.level < a.level => *known = a,
            Some(_) => {}
            None => out.push(a),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use data_catalog::Catalog;

    #[test]
    fn every_augment_gives_a_known_stat() {
        for a in all() {
            assert!(Catalog::embedded().stat(&a.stat).is_some(), "{}", a.name);
            assert!(a.value > 0.0 && a.level >= 1, "{}", a.name);
        }
    }

    #[test]
    fn a_better_tier_needs_a_higher_level_and_gives_more() {
        for a in all() {
            for b in all()
                .iter()
                .filter(|b| a.family == b.family && a.on == b.on && a.level < b.level)
            {
                assert!(a.value < b.value, "{} and {}", a.name, b.name);
            }
        }
    }

    #[test]
    fn a_character_gets_the_best_tier_it_can_use() {
        let name = |level| {
            let found = usable(ItemClass::TwoHandMace, level);
            let iron = found.iter().find(|a| a.family == "runeEnhance").unwrap();
            iron.name.as_str()
        };
        assert_eq!(name(14), "하위 철 룬");
        assert_eq!(name(15), "철 룬");
        assert_eq!(name(49), "상위 철 룬");
        assert_eq!(name(90), "완벽한 철 룬");
    }
}
