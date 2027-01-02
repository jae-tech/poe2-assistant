use crate::goods::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Locale {
    Ko,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    /// Currency, gems, quest items and anything not listed above.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EquipSlot {
    MainHand,
    OffHand,
    Helmet,
    Body,
    Gloves,
    Boots,
    Amulet,
    RingLeft,
    RingRight,
    Belt,
    LifeFlask,
    ManaFlask,
    Charm1,
    Charm2,
    Charm3,
    Jewel1,
    Jewel2,
    Jewel3,
    Jewel4,
    Jewel5,
    Jewel6,
    Jewel7,
    Jewel8,
}

impl EquipSlot {
    pub const ALL: [EquipSlot; 23] = [
        Self::MainHand,
        Self::OffHand,
        Self::Helmet,
        Self::Body,
        Self::Gloves,
        Self::Boots,
        Self::Amulet,
        Self::RingLeft,
        Self::RingRight,
        Self::Belt,
        Self::LifeFlask,
        Self::ManaFlask,
        Self::Charm1,
        Self::Charm2,
        Self::Charm3,
        Self::Jewel1,
        Self::Jewel2,
        Self::Jewel3,
        Self::Jewel4,
        Self::Jewel5,
        Self::Jewel6,
        Self::Jewel7,
        Self::Jewel8,
    ];

    pub const CHARMS: [EquipSlot; 3] = [Self::Charm1, Self::Charm2, Self::Charm3];

    /// Sockets of the passive tree. Which one is which is not known.
    pub const JEWELS: [EquipSlot; 8] = [
        Self::Jewel1,
        Self::Jewel2,
        Self::Jewel3,
        Self::Jewel4,
        Self::Jewel5,
        Self::Jewel6,
        Self::Jewel7,
        Self::Jewel8,
    ];

    /// Holds a flask or a charm, which no build file or calculation covers.
    pub fn is_flask(self) -> bool {
        matches!(self, Self::LifeFlask | Self::ManaFlask) || Self::CHARMS.contains(&self)
    }

    pub fn is_jewel(self) -> bool {
        Self::JEWELS.contains(&self)
    }

    /// Stable name used in the database.
    pub fn key(self) -> &'static str {
        match self {
            Self::MainHand => "mainHand",
            Self::OffHand => "offHand",
            Self::Helmet => "helmet",
            Self::Body => "body",
            Self::Gloves => "gloves",
            Self::Boots => "boots",
            Self::Amulet => "amulet",
            Self::RingLeft => "ringLeft",
            Self::RingRight => "ringRight",
            Self::Belt => "belt",
            Self::LifeFlask => "lifeFlask",
            Self::ManaFlask => "manaFlask",
            Self::Charm1 => "charm1",
            Self::Charm2 => "charm2",
            Self::Charm3 => "charm3",
            Self::Jewel1 => "jewel1",
            Self::Jewel2 => "jewel2",
            Self::Jewel3 => "jewel3",
            Self::Jewel4 => "jewel4",
            Self::Jewel5 => "jewel5",
            Self::Jewel6 => "jewel6",
            Self::Jewel7 => "jewel7",
            Self::Jewel8 => "jewel8",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }

    pub fn label_ko(self) -> &'static str {
        match self {
            Self::MainHand => "주무기",
            Self::OffHand => "보조 장비",
            Self::Helmet => "투구",
            Self::Body => "갑옷",
            Self::Gloves => "장갑",
            Self::Boots => "장화",
            Self::Amulet => "목걸이",
            Self::RingLeft => "왼쪽 반지",
            Self::RingRight => "오른쪽 반지",
            Self::Belt => "허리띠",
            Self::LifeFlask => "생명력 플라스크",
            Self::ManaFlask => "마나 플라스크",
            Self::Charm1 => "호신부 1",
            Self::Charm2 => "호신부 2",
            Self::Charm3 => "호신부 3",
            Self::Jewel1 => "주얼 1",
            Self::Jewel2 => "주얼 2",
            Self::Jewel3 => "주얼 3",
            Self::Jewel4 => "주얼 4",
            Self::Jewel5 => "주얼 5",
            Self::Jewel6 => "주얼 6",
            Self::Jewel7 => "주얼 7",
            Self::Jewel8 => "주얼 8",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ItemClass {
    Ring,
    Amulet,
    Belt,
    Helmet,
    BodyArmour,
    Gloves,
    Boots,
    Shield,
    Buckler,
    Focus,
    Quiver,
    Bow,
    Crossbow,
    OneHandMace,
    TwoHandMace,
    OneHandSword,
    TwoHandSword,
    OneHandAxe,
    TwoHandAxe,
    Quarterstaff,
    Spear,
    Flail,
    Dagger,
    Claw,
    Talisman,
    /// Thrown, with both hands.
    Trap,
    Wand,
    Staff,
    Sceptre,
    LifeFlask,
    ManaFlask,
    Charm,
    Jewel,
    /// Known text, but nothing this app can equip or judge.
    Other,
}

impl ItemClass {
    pub fn slots(self) -> &'static [EquipSlot] {
        use EquipSlot::*;
        match self {
            Self::Ring => &[RingLeft, RingRight],
            Self::Amulet => &[Amulet],
            Self::Belt => &[Belt],
            Self::Helmet => &[Helmet],
            Self::BodyArmour => &[Body],
            Self::Gloves => &[Gloves],
            Self::Boots => &[Boots],
            Self::Shield | Self::Buckler | Self::Focus | Self::Quiver => &[OffHand],
            Self::LifeFlask => &[LifeFlask],
            Self::ManaFlask => &[ManaFlask],
            Self::Charm => &EquipSlot::CHARMS,
            Self::Jewel => &EquipSlot::JEWELS,
            Self::Other => &[],
            _ => &[MainHand],
        }
    }

    pub fn is_weapon(self) -> bool {
        self.slots() == [EquipSlot::MainHand]
    }

    /// Weapons whose printed damage matters to the player. Wands, staves and
    /// sceptres are carried for their modifiers.
    pub fn is_attack_weapon(self) -> bool {
        self.is_weapon() && !matches!(self, Self::Wand | Self::Staff | Self::Sceptre)
    }

    pub fn is_armour(self) -> bool {
        matches!(
            self,
            Self::Helmet
                | Self::BodyArmour
                | Self::Gloves
                | Self::Boots
                | Self::Shield
                | Self::Buckler
                | Self::Focus
        )
    }

    /// Flasks and charms.
    pub fn is_flask(self) -> bool {
        matches!(self, Self::LifeFlask | Self::ManaFlask | Self::Charm)
    }

    pub fn is_two_handed(self) -> bool {
        matches!(
            self,
            Self::Bow
                | Self::Crossbow
                | Self::TwoHandMace
                | Self::TwoHandSword
                | Self::TwoHandAxe
                | Self::Quarterstaff
                | Self::Talisman
                | Self::Trap
                | Self::Staff
        )
    }

    /// Nothing is missing beside this weapon. A bow takes a quiver.
    pub fn fills_off_hand(self) -> bool {
        self.is_two_handed() && self != Self::Bow
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DamageRange {
    pub min: f64,
    pub max: f64,
}

/// The numbers printed on a flask or a charm.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Flask {
    /// Life or mana one use recovers. Charms have none.
    pub amount: Option<f64>,
    /// How long the recovery or the charm's effect takes.
    pub seconds: Option<f64>,
    /// Charges one use takes.
    pub used: Option<f64>,
    pub capacity: Option<f64>,
    /// What a charm does, as the game wrote it.
    pub effect: Vec<String>,
}

/// The numbers printed on the item. Local modifiers are already included.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Properties {
    pub quality: Option<f64>,
    pub physical: Option<DamageRange>,
    pub elemental: Vec<DamageRange>,
    pub chaos: Option<DamageRange>,
    pub critical_chance: Option<f64>,
    pub attacks_per_second: Option<f64>,
    pub reload_time: Option<f64>,
    pub armour: Option<f64>,
    pub evasion: Option<f64>,
    pub energy_shield: Option<f64>,
    pub block_chance: Option<f64>,
    pub spirit: Option<f64>,
    pub sockets: u32,
    /// The names of what is in the sockets, when the text says so. The game's own
    /// text only has the modifiers they give.
    pub socketed: Vec<String>,
    /// Set for flasks and charms only.
    pub flask: Option<Flask>,
}

impl Properties {
    pub fn physical_dps(&self) -> Option<f64> {
        let r = self.physical?;
        Some(crate::dps(r.min, r.max, self.attacks_per_second?))
    }

    /// `None` when nothing but physical damage is shown.
    pub fn elemental_dps(&self) -> Option<f64> {
        let rate = self.attacks_per_second?;
        let ranges = self.elemental.iter();
        let total: f64 = ranges.map(|r| crate::dps(r.min, r.max, rate)).sum();
        (total > 0.0).then_some(total)
    }

    /// Weapon damage only: no skill multipliers, critical hits or penetration.
    pub fn weapon_dps(&self) -> Option<f64> {
        let rate = self.attacks_per_second?;
        let ranges = self
            .physical
            .iter()
            .chain(&self.elemental)
            .chain(&self.chaos);
        let total: f64 = ranges.map(|r| crate::dps(r.min, r.max, rate)).sum();
        (total > 0.0).then_some(total)
    }
}

impl Properties {
    /// The numbers that tell two items with the same modifiers apart, in
    /// hundredths.
    fn printed(&self) -> (Vec<Option<i64>>, u32) {
        let flask = self.flask.clone().unwrap_or_default();
        let numbers = [
            self.quality,
            self.weapon_dps(),
            self.armour,
            self.evasion,
            self.energy_shield,
            flask.amount,
            flask.seconds,
            flask.used,
            flask.capacity,
        ];
        let numbers = numbers.map(|n| n.map(hundredths));
        (numbers.to_vec(), self.sockets)
    }
}

fn hundredths(value: f64) -> i64 {
    (value * 100.0).round() as i64
}

/// A requirement and whether the game marked it as unmet for the character
/// that was being played when the text was copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Requirement {
    pub value: u32,
    pub unmet: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Requirements {
    pub level: Option<Requirement>,
    pub strength: Option<Requirement>,
    pub dexterity: Option<Requirement>,
    pub intelligence: Option<Requirement>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ModOrigin {
    Implicit,
    Prefix,
    Suffix,
    Unique,
    Rune,
    Enchant,
    /// An explicit line copied without its modifier header.
    Unspecified,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RolledValue {
    pub value: f64,
    /// The roll range, when the copied text shows it. `min <= max` always.
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// The passives a jewel with a radius adds a line to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PassiveKind {
    Small,
    Notable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModLine {
    /// The line as the game wrote it.
    pub raw: String,
    /// The line without roll ranges, for display.
    pub text: String,
    /// `None` when the catalog does not know the line. The text is kept.
    pub stat: Option<String>,
    pub values: Vec<RolledValue>,
    /// The printed item numbers already contain this line.
    pub local: bool,
    /// Counts once for each such passive in the jewel's radius. How many there
    /// are is not known.
    pub per_passive: Option<PassiveKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Mod {
    pub origin: ModOrigin,
    pub name: Option<String>,
    /// 1 is the best tier.
    pub tier: Option<u32>,
    pub fractured: bool,
    pub desecrated: bool,
    pub crafted: bool,
    pub lines: Vec<ModLine>,
}

impl Mod {
    /// Counts towards what the item rolled, as opposed to its base or sockets.
    pub fn is_explicit(&self) -> bool {
        matches!(
            self.origin,
            ModOrigin::Prefix | ModOrigin::Suffix | ModOrigin::Unique | ModOrigin::Unspecified
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Item {
    pub raw: String,
    pub parser_version: u32,
    pub locale: Locale,
    pub class: ItemClass,
    /// The class exactly as written, also when `class` is `Other`.
    pub class_text: String,
    /// What it is for, when `class` is `Other`.
    pub goods: Option<GoodsKind>,
    pub rarity: Rarity,
    pub name: Option<String>,
    pub base: String,
    pub item_level: Option<u32>,
    pub properties: Properties,
    pub requirements: Requirements,
    pub mods: Vec<Mod>,
    pub granted_skills: Vec<String>,
    pub identified: bool,
    pub corrupted: bool,
    pub mirrored: bool,
    /// The trade note typed by the player.
    pub note: Option<String>,
    pub flavour: Vec<String>,
    /// The stack, the tier and other numbers without a place of their own.
    pub details: Vec<Detail>,
    /// What it does and how to use it, as the game wrote it.
    pub about: Vec<String>,
    /// Lines the parser could not place. Never dropped.
    pub unknown_lines: Vec<String>,
}

const STACK: [&str; 2] = ["중첩 개수", "Stack Size"];

/// Says how full a flask was when it was copied, which changes all the time.
pub fn is_charge_state(line: &str) -> bool {
    ["현재 충전량:", "현재 용량:", "Currently has "]
        .iter()
        .any(|start| line.starts_with(start))
}

/// The copied text in the form that is equal for the same item.
pub fn same_text(raw: &str) -> String {
    let lines = raw.lines().map(str::trim);
    let lines = lines.filter(|l| !l.is_empty() && !is_charge_state(l));
    lines.collect::<Vec<_>>().join("\n")
}

/// What the base of an item may be called, the likeliest first. A magic item
/// has the names of its modifiers around it: `건강한 루비 반지 - 끝없음`,
/// `Hale Ruby Ring of the Brewer`.
pub fn base_names(name: &str) -> impl Iterator<Item = &str> {
    let cut = [" - ", " of "].iter().find_map(|s| name.split_once(s));
    let ends = |text| {
        let words = str::match_indices(text, ' ');
        std::iter::once(text).chain(words.map(move |(i, _)| &text[i + 1..]))
    };
    // Some bases have an "of" of their own.
    let before = cut.into_iter().flat_map(move |(before, _)| ends(before));
    std::iter::once(name).chain(before).chain(ends(name))
}

impl Item {
    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.base)
    }

    pub fn explicit_mods(&self) -> impl Iterator<Item = &Mod> {
        self.mods.iter().filter(|m| m.is_explicit())
    }

    /// Whether both texts describe one item. The account's gear and a plain copy
    /// have neither tiers nor roll ranges, so other text alone means nothing.
    pub fn is_same(&self, other: &Item) -> bool {
        let named = |i: &Item| {
            let state = (i.identified, i.corrupted, i.mirrored);
            (i.name.clone(), i.base.clone(), i.item_level, state)
        };
        same_text(&self.raw) == same_text(&other.raw)
            || ((self.class, self.rarity) == (other.class, other.rarity)
                && named(self) == named(other)
                && self.properties.printed() == other.properties.printed()
                && self.rolled() == other.rolled())
    }

    /// Every modifier with its numbers, in hundredths. A plain text adds up the
    /// modifiers that say the same, so they are added up here too.
    fn rolled(&self) -> BTreeMap<(&str, Option<PassiveKind>), Vec<i64>> {
        let mut out = BTreeMap::new();
        for line in self.mods.iter().flat_map(|m| &m.lines) {
            let what = line.stat.as_deref().unwrap_or(&line.text);
            let sums: &mut Vec<i64> = out.entry((what, line.per_passive)).or_default();
            sums.resize(sums.len().max(line.values.len()), 0);
            for (sum, v) in sums.iter_mut().zip(&line.values) {
                *sum += hundredths(v.value);
            }
        }
        out
    }

    /// How many of them were copied together.
    pub fn stack(&self) -> u32 {
        let stack = self.details.iter().find(|d| STACK.contains(&&*d.label));
        let size = stack.and_then(|d| d.value.split('/').next());
        let size = size.and_then(|s| s.replace(',', "").trim().parse().ok());
        size.unwrap_or(1)
    }

    /// Empty prefix and suffix places on a rare item, when the copied text
    /// says which modifier is which.
    pub fn open_affixes(&self) -> Option<(u32, u32)> {
        if self.rarity != Rarity::Rare
            || !self.identified
            || self.mods.iter().any(|m| m.origin == ModOrigin::Unspecified)
        {
            return None;
        }
        let most = if self.class == ItemClass::Jewel {
            2
        } else {
            3u32
        };
        let count = |o| self.mods.iter().filter(|m| m.origin == o).count() as u32;
        Some((
            most.saturating_sub(count(ModOrigin::Prefix)),
            most.saturating_sub(count(ModOrigin::Suffix)),
        ))
    }
}
