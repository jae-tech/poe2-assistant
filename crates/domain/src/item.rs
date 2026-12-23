use serde::{Deserialize, Serialize};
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
}

impl EquipSlot {
    pub const ALL: [EquipSlot; 15] = [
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
    ];

    pub const CHARMS: [EquipSlot; 3] = [Self::Charm1, Self::Charm2, Self::Charm3];

    /// Holds a flask or a charm, which no build file or calculation covers.
    pub fn is_flask(self) -> bool {
        matches!(self, Self::LifeFlask | Self::ManaFlask) || Self::CHARMS.contains(&self)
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
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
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
    Wand,
    Staff,
    Sceptre,
    LifeFlask,
    ManaFlask,
    Charm,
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
                | Self::Staff
        )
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
    /// Set for flasks and charms only.
    pub flask: Option<Flask>,
}

impl Properties {
    pub fn physical_dps(&self) -> Option<f64> {
        let r = self.physical?;
        Some(crate::dps(r.min, r.max, self.attacks_per_second?))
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
    /// Lines the parser could not place. Never dropped.
    pub unknown_lines: Vec<String>,
}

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

impl Item {
    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.base)
    }

    pub fn explicit_mods(&self) -> impl Iterator<Item = &Mod> {
        self.mods.iter().filter(|m| m.is_explicit())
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
        let count = |o| self.mods.iter().filter(|m| m.origin == o).count() as u32;
        Some((
            3u32.saturating_sub(count(ModOrigin::Prefix)),
            3u32.saturating_sub(count(ModOrigin::Suffix)),
        ))
    }
}
