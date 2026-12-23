//! The kinds of flasks and charms. Names and levels are those of game
//! version 1.0; how urgent a charm is, is this project's own guess.

use domain::{Item, ItemClass};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    /// Leaves the character helpless.
    Helpless,
    /// Hurts or hinders for a while.
    Ailment,
    /// Only adds a resistance, named by its stat.
    Resistance(&'static str),
    /// Protects from nothing.
    Reward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charm {
    /// What it is for, in a few words.
    pub purpose: &'static str,
    pub guard: Guard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlaskBase {
    pub class: ItemClass,
    pub ko: &'static str,
    pub en: &'static str,
    /// The character level it needs.
    pub level: u32,
    pub charm: Option<Charm>,
}

const fn life(level: u32, ko: &'static str, en: &'static str) -> FlaskBase {
    flask(ItemClass::LifeFlask, level, ko, en)
}

const fn mana(level: u32, ko: &'static str, en: &'static str) -> FlaskBase {
    flask(ItemClass::ManaFlask, level, ko, en)
}

const fn flask(class: ItemClass, level: u32, ko: &'static str, en: &'static str) -> FlaskBase {
    FlaskBase {
        class,
        ko,
        en,
        level,
        charm: None,
    }
}

const fn charm(
    level: u32,
    ko: &'static str,
    en: &'static str,
    purpose: &'static str,
    guard: Guard,
) -> FlaskBase {
    FlaskBase {
        class: ItemClass::Charm,
        ko,
        en,
        level,
        charm: Some(Charm { purpose, guard }),
    }
}

/// Flasks of one class are in rising order.
const BASES: [FlaskBase; 31] = [
    life(1, "하위 생명력 플라스크", "Lesser Life Flask"),
    life(4, "중형 생명력 플라스크", "Medium Life Flask"),
    life(10, "대용량 생명력 플라스크", "Greater Life Flask"),
    life(16, "거대 생명력 플라스크", "Grand Life Flask"),
    life(23, "초거대 생명력 플라스크", "Giant Life Flask"),
    life(30, "초대형 생명력 플라스크", "Colossal Life Flask"),
    life(40, "가르강튀아 생명력 플라스크", "Gargantuan Life Flask"),
    life(50, "초월한 생명력 플라스크", "Transcendent Life Flask"),
    life(60, "극한의 생명력 플라스크", "Ultimate Life Flask"),
    mana(1, "하위 마나 플라스크", "Lesser Mana Flask"),
    mana(4, "중형 마나 플라스크", "Medium Mana Flask"),
    mana(10, "대용량 마나 플라스크", "Greater Mana Flask"),
    mana(16, "거대 마나 플라스크", "Grand Mana Flask"),
    mana(23, "초거대 마나 플라스크", "Giant Mana Flask"),
    mana(30, "초대형 마나 플라스크", "Colossal Mana Flask"),
    mana(40, "가르강튀아 마나 플라스크", "Gargantuan Mana Flask"),
    mana(50, "초월한 마나 플라스크", "Transcendent Mana Flask"),
    mana(60, "극한의 마나 플라스크", "Ultimate Mana Flask"),
    charm(8, "돌 호신부", "Stone Charm", "기절 대비", Guard::Helpless),
    charm(
        12,
        "해동 호신부",
        "Thawing Charm",
        "동결 대비",
        Guard::Helpless,
    ),
    charm(10, "은 호신부", "Silver Charm", "감속 대비", Guard::Ailment),
    charm(
        18,
        "지혈 호신부",
        "Staunching Charm",
        "출혈 대비",
        Guard::Ailment,
    ),
    charm(
        24,
        "해독 호신부",
        "Antidote Charm",
        "중독 대비",
        Guard::Ailment,
    ),
    charm(
        32,
        "소화 호신부",
        "Dousing Charm",
        "점화 대비",
        Guard::Ailment,
    ),
    charm(
        32,
        "접지 호신부",
        "Grounding Charm",
        "감전 대비",
        Guard::Ailment,
    ),
    charm(
        40,
        "정화의 호신부",
        "Cleansing Charm",
        "저주 대비",
        Guard::Ailment,
    ),
    charm(
        5,
        "루비 호신부",
        "Ruby Charm",
        "화염 피해 대비",
        Guard::Resistance("fire_resistance"),
    ),
    charm(
        5,
        "사파이어 호신부",
        "Sapphire Charm",
        "냉기 피해 대비",
        Guard::Resistance("cold_resistance"),
    ),
    charm(
        5,
        "토파즈 호신부",
        "Topaz Charm",
        "번개 피해 대비",
        Guard::Resistance("lightning_resistance"),
    ),
    charm(
        40,
        "자수정 호신부",
        "Amethyst Charm",
        "카오스 피해 대비",
        Guard::Resistance("chaos_resistance"),
    ),
    charm(
        50,
        "황금 호신부",
        "Golden Charm",
        "아이템 희귀도 증가",
        Guard::Reward,
    ),
];

/// Which kind it is. A magic one has the names of its modifiers around it.
pub fn base(item: &Item) -> Option<&'static FlaskBase> {
    let has = |name: &str| {
        // "초거대 …" must not pass for "거대 …".
        item.base
            .match_indices(name)
            .any(|(at, _)| at == 0 || item.base[..at].ends_with(' '))
    };
    BASES
        .iter()
        .find(|b| b.class == item.class && (has(b.ko) || has(b.en)))
}

/// The highest life or mana flask a character of that level can use.
pub fn highest(class: ItemClass, level: u32) -> Option<&'static FlaskBase> {
    BASES
        .iter()
        .rfind(|b| b.class == class && b.charm.is_none() && b.level <= level)
}
