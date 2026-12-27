//! The fixed words of each client language.
//!
//! Korean labels seen in copied items: class, rarity, item level,
//! requirements, damage, defences, granted skills. The rest are compared with
//! public sources only; a wrong one leaves the line in `unknown_lines`.

use domain::*;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Class,
    Rarity,
    ItemLevel,
    Requires,
    GrantsSkill,
    Note,
    Sockets,
    /// The app's own label, for what the site says and the game does not.
    Socketed,
    Quality,
    Physical,
    Elemental,
    Chaos,
    CriticalChance,
    AttacksPerSecond,
    ReloadTime,
    Armour,
    Evasion,
    EnergyShield,
    BlockChance,
    Spirit,
}

pub struct Words {
    pub locale: Locale,
    keys: &'static [(&'static str, Key)],
    classes: &'static [(&'static str, ItemClass)],
    goods: &'static [(&'static str, GoodsKind)],
    rarities: [&'static str; 4],
    quality_prefixes: &'static [&'static str],
    corrupted: &'static [&'static str],
    mirrored: &'static [&'static str],
    unidentified: &'static str,
    fractured_item: &'static str,
    cannot_use: &'static str,
    /// Prefix, suffix, implicit, unique, enchant.
    origins: [(&'static str, ModOrigin); 5],
    fractured: &'static str,
    desecrated: &'static str,
    crafted: &'static str,
}

static KO: Words = Words {
    locale: Locale::Ko,
    keys: &[
        ("아이템 종류", Key::Class),
        ("아이템 희귀도", Key::Rarity),
        ("아이템 레벨", Key::ItemLevel),
        ("요구 사항", Key::Requires),
        ("요구사항", Key::Requires),
        ("스킬 부여", Key::GrantsSkill),
        ("메모", Key::Note),
        ("홈", Key::Sockets),
        ("홈에 장착됨", Key::Socketed),
        ("퀄리티", Key::Quality),
        ("물리 피해", Key::Physical),
        ("원소 피해", Key::Elemental),
        ("화염 피해", Key::Elemental),
        ("냉기 피해", Key::Elemental),
        ("번개 피해", Key::Elemental),
        ("카오스 피해", Key::Chaos),
        ("치명타 명중 확률", Key::CriticalChance),
        ("초당 공격 횟수", Key::AttacksPerSecond),
        ("재장전 시간", Key::ReloadTime),
        ("방어도", Key::Armour),
        ("회피", Key::Evasion),
        ("에너지 보호막", Key::EnergyShield),
        ("막기 확률", Key::BlockChance),
        ("정신력", Key::Spirit),
    ],
    classes: &[
        ("반지", ItemClass::Ring),
        ("목걸이", ItemClass::Amulet),
        ("허리띠", ItemClass::Belt),
        ("투구", ItemClass::Helmet),
        ("갑옷", ItemClass::BodyArmour),
        ("장갑", ItemClass::Gloves),
        ("장화", ItemClass::Boots),
        ("방패", ItemClass::Shield),
        ("거대 방패", ItemClass::Shield),
        ("문양 방패", ItemClass::Shield),
        ("타지", ItemClass::Shield),
        ("버클러", ItemClass::Buckler),
        ("집중구", ItemClass::Focus),
        ("화살통", ItemClass::Quiver),
        ("활", ItemClass::Bow),
        ("쇠뇌", ItemClass::Crossbow),
        ("석궁", ItemClass::Crossbow),
        ("한손 철퇴", ItemClass::OneHandMace),
        ("양손 철퇴", ItemClass::TwoHandMace),
        ("한손 검", ItemClass::OneHandSword),
        ("양손 검", ItemClass::TwoHandSword),
        ("한손 도끼", ItemClass::OneHandAxe),
        ("양손 도끼", ItemClass::TwoHandAxe),
        ("육척봉", ItemClass::Quarterstaff),
        ("창", ItemClass::Spear),
        ("도리깨", ItemClass::Flail),
        ("단검", ItemClass::Dagger),
        ("클로", ItemClass::Claw),
        ("부적", ItemClass::Talisman),
        ("덫", ItemClass::Trap),
        ("마법봉", ItemClass::Wand),
        ("지팡이", ItemClass::Staff),
        ("셉터", ItemClass::Sceptre),
        ("생명력 플라스크", ItemClass::LifeFlask),
        ("마나 플라스크", ItemClass::ManaFlask),
        ("호신부", ItemClass::Charm),
        ("주얼", ItemClass::Jewel),
    ],
    goods: &[
        ("중첩 가능 화폐", GoodsKind::Currency),
        ("화폐", GoodsKind::Currency),
        ("징조", GoodsKind::Omen),
        ("증강물", GoodsKind::Augment),
        ("스킬 젬", GoodsKind::SkillGem),
        ("보조 젬", GoodsKind::SupportGem),
        ("미가공 스킬 젬", GoodsKind::UncutSkillGem),
        ("미가공 보조 젬", GoodsKind::UncutSupportGem),
        ("미가공 정신력 젬", GoodsKind::UncutSpiritGem),
        ("경로석", GoodsKind::Waystone),
        ("서판", GoodsKind::Tablet),
        ("지도 조각", GoodsKind::MapFragment),
        ("기타 지도 아이템", GoodsKind::MapFragment),
        ("최종 열쇠", GoodsKind::PinnacleKey),
        ("금고실 열쇠", GoodsKind::VaultKey),
        ("균열석", GoodsKind::Breachstone),
        ("탐험 일지", GoodsKind::Logbook),
        ("새겨진 결전", GoodsKind::TrialKey),
        ("시련 주화", GoodsKind::TrialKey),
        ("유물", GoodsKind::Relic),
        ("축성된 유물", GoodsKind::Relic),
        ("퀘스트 아이템", GoodsKind::Quest),
        ("생명의 결실", GoodsKind::Wombgift),
        ("인큐베이터", GoodsKind::Incubator),
        ("점술 카드", GoodsKind::DivinationCard),
        ("조각", GoodsKind::Piece),
    ],
    rarities: ["일반", "마법", "희귀", "고유"],
    quality_prefixes: &["상급 ", "특출난 "],
    corrupted: &["타락", "두 번 타락"],
    mirrored: &["복제"],
    unidentified: "미확인",
    fractured_item: "분열된 아이템",
    cannot_use: "아이템 착용 불가",
    origins: [
        ("접두어", ModOrigin::Prefix),
        ("접미어", ModOrigin::Suffix),
        ("고정", ModOrigin::Implicit),
        ("고유", ModOrigin::Unique),
        ("향상", ModOrigin::Enchant),
    ],
    fractured: "분열된",
    desecrated: "훼손된",
    crafted: "제작된",
};

static EN: Words = Words {
    locale: Locale::En,
    keys: &[
        ("Item Class", Key::Class),
        ("Rarity", Key::Rarity),
        ("Item Level", Key::ItemLevel),
        ("Requires", Key::Requires),
        ("Grants Skill", Key::GrantsSkill),
        ("Note", Key::Note),
        ("Sockets", Key::Sockets),
        ("Socketed", Key::Socketed),
        ("Quality", Key::Quality),
        ("Physical Damage", Key::Physical),
        ("Elemental Damage", Key::Elemental),
        ("Fire Damage", Key::Elemental),
        ("Cold Damage", Key::Elemental),
        ("Lightning Damage", Key::Elemental),
        ("Chaos Damage", Key::Chaos),
        ("Critical Hit Chance", Key::CriticalChance),
        ("Attacks per Second", Key::AttacksPerSecond),
        ("Reload Time", Key::ReloadTime),
        ("Armour", Key::Armour),
        ("Evasion Rating", Key::Evasion),
        ("Evasion", Key::Evasion),
        ("Energy Shield", Key::EnergyShield),
        ("Block chance", Key::BlockChance),
        ("Block Chance", Key::BlockChance),
        ("Spirit", Key::Spirit),
    ],
    classes: &[
        ("Rings", ItemClass::Ring),
        ("Amulets", ItemClass::Amulet),
        ("Belts", ItemClass::Belt),
        ("Helmets", ItemClass::Helmet),
        ("Body Armours", ItemClass::BodyArmour),
        ("Gloves", ItemClass::Gloves),
        ("Boots", ItemClass::Boots),
        ("Shields", ItemClass::Shield),
        ("Targes", ItemClass::Shield),
        ("Tower Shields", ItemClass::Shield),
        ("Crest Shields", ItemClass::Shield),
        ("Bucklers", ItemClass::Buckler),
        ("Foci", ItemClass::Focus),
        ("Quivers", ItemClass::Quiver),
        ("Bows", ItemClass::Bow),
        ("Crossbows", ItemClass::Crossbow),
        ("One Hand Maces", ItemClass::OneHandMace),
        ("Two Hand Maces", ItemClass::TwoHandMace),
        ("One Hand Swords", ItemClass::OneHandSword),
        ("Two Hand Swords", ItemClass::TwoHandSword),
        ("One Hand Axes", ItemClass::OneHandAxe),
        ("Two Hand Axes", ItemClass::TwoHandAxe),
        ("Quarterstaves", ItemClass::Quarterstaff),
        ("Spears", ItemClass::Spear),
        ("Flails", ItemClass::Flail),
        ("Daggers", ItemClass::Dagger),
        ("Claws", ItemClass::Claw),
        ("Talismans", ItemClass::Talisman),
        ("Traps", ItemClass::Trap),
        ("Wands", ItemClass::Wand),
        ("Staves", ItemClass::Staff),
        ("Sceptres", ItemClass::Sceptre),
        ("Life Flasks", ItemClass::LifeFlask),
        ("Mana Flasks", ItemClass::ManaFlask),
        ("Charms", ItemClass::Charm),
        ("Jewels", ItemClass::Jewel),
    ],
    goods: &[
        ("Stackable Currency", GoodsKind::Currency),
        ("Currency", GoodsKind::Currency),
        ("Omen", GoodsKind::Omen),
        ("Augment", GoodsKind::Augment),
        ("Skill Gems", GoodsKind::SkillGem),
        ("Support Gems", GoodsKind::SupportGem),
        ("Uncut Skill Gems", GoodsKind::UncutSkillGem),
        ("Uncut Support Gems", GoodsKind::UncutSupportGem),
        ("Uncut Spirit Gems", GoodsKind::UncutSpiritGem),
        ("Waystones", GoodsKind::Waystone),
        ("Tablet", GoodsKind::Tablet),
        ("Map Fragments", GoodsKind::MapFragment),
        ("Misc Map Items", GoodsKind::MapFragment),
        ("Pinnacle Keys", GoodsKind::PinnacleKey),
        ("Vault Keys", GoodsKind::VaultKey),
        ("Breachstones", GoodsKind::Breachstone),
        ("Expedition Logbook", GoodsKind::Logbook),
        ("Expedition Logbooks", GoodsKind::Logbook),
        ("Inscribed Ultimatum", GoodsKind::TrialKey),
        ("Trial Coins", GoodsKind::TrialKey),
        ("Relics", GoodsKind::Relic),
        ("Sanctified Relics", GoodsKind::Relic),
        ("Quest Items", GoodsKind::Quest),
        ("Wombgifts", GoodsKind::Wombgift),
        ("Incubators", GoodsKind::Incubator),
        ("Divination Cards", GoodsKind::DivinationCard),
        ("Pieces", GoodsKind::Piece),
    ],
    rarities: ["Normal", "Magic", "Rare", "Unique"],
    quality_prefixes: &["Superior ", "Exceptional "],
    corrupted: &["Corrupted", "Twice Corrupted"],
    mirrored: &["Mirrored"],
    unidentified: "Unidentified",
    fractured_item: "Fractured Item",
    cannot_use: "You cannot use this item",
    origins: [
        ("Prefix", ModOrigin::Prefix),
        ("Suffix", ModOrigin::Suffix),
        ("Implicit", ModOrigin::Implicit),
        ("Unique", ModOrigin::Unique),
        ("Enhancement", ModOrigin::Enchant),
    ],
    fractured: "Fractured",
    desecrated: "Desecrated",
    crafted: "Crafted",
};

pub struct ModifierKind {
    pub origin: Option<ModOrigin>,
    pub fractured: bool,
    pub desecrated: bool,
    pub crafted: bool,
}

static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        (?:(?:레벨|Level)\s+(?P<level>\d+) | (?P<value>\d+))
        (?P<marks>(?:\s*\((?:unmet|augmented)\))*)
        \s*(?P<name>힘|민첩|지능|Str(?:ength)?|Dex(?:terity)?|Int(?:elligence)?)?
        (?P<after>(?:\s*\((?:unmet|augmented)\))*)",
    )
    .expect("valid pattern")
});

impl Words {
    /// An item always names its rarity in the first section.
    pub fn detect(first_section: &[&str]) -> Option<&'static Words> {
        [&KO, &EN].into_iter().find(|w| {
            first_section
                .iter()
                .any(|l| matches!(w.property(l), Some((Key::Rarity, _))))
        })
    }

    pub fn of(korean: bool) -> &'static Words {
        if korean { &KO } else { &EN }
    }

    /// The first label of the key is the one the game copies.
    pub fn line(&self, key: Key, value: &str) -> String {
        let label = self.keys.iter().find(|(_, k)| *k == key);
        format!("{}: {value}", label.map_or("", |(l, _)| l))
    }

    /// The label of the class that a word or an English tag such as
    /// `TwoHandMace` names.
    pub fn class_label(&self, word: &str) -> Option<&'static str> {
        let squeeze = |t: &str| t.replace(' ', "").replace("Handed", "Hand");
        let word = match squeeze(word).as_str() {
            "Staff" => "Staves".to_owned(),
            "Quarterstaff" => "Quarterstaves".to_owned(),
            "Focus" => "Foci".to_owned(),
            // How the site's folders of pictures spell them.
            "Scepters" => "Sceptres".to_owned(),
            "Warstaves" => "Quarterstaves".to_owned(),
            other => other.to_owned(),
        };
        let find = |words: &Words| {
            let found = words.classes.iter().find(|(label, _)| {
                let label = squeeze(label);
                label == word || label.strip_suffix('s') == Some(&word)
            });
            found.map(|(_, class)| *class)
        };
        let class = find(self).or_else(|| find(&EN))?;
        self.label_of(class)
    }

    /// For the slots that only one class fits.
    pub fn slot_label(&self, slot: EquipSlot) -> Option<&'static str> {
        self.label_of(match slot {
            EquipSlot::Helmet => ItemClass::Helmet,
            EquipSlot::Body => ItemClass::BodyArmour,
            EquipSlot::Gloves => ItemClass::Gloves,
            EquipSlot::Boots => ItemClass::Boots,
            EquipSlot::Amulet => ItemClass::Amulet,
            EquipSlot::RingLeft | EquipSlot::RingRight => ItemClass::Ring,
            EquipSlot::Belt => ItemClass::Belt,
            EquipSlot::LifeFlask => ItemClass::LifeFlask,
            EquipSlot::ManaFlask => ItemClass::ManaFlask,
            EquipSlot::Charm1 | EquipSlot::Charm2 | EquipSlot::Charm3 => ItemClass::Charm,
            EquipSlot::MainHand | EquipSlot::OffHand => return None,
            _ => ItemClass::Jewel,
        })
    }

    fn label_of(&self, class: ItemClass) -> Option<&'static str> {
        let found = self.classes.iter().find(|(_, c)| *c == class);
        found.map(|(label, _)| *label)
    }

    /// The site counts rarities from 0. Gems, currency, cards and quest items
    /// follow, and after them uniques in another colour.
    pub fn rarity_label(&self, frame: u64) -> &'static str {
        match frame {
            4..=8 => self.goods_label(GoodsKind::Currency),
            _ => self.rarities[frame.min(3) as usize],
        }
    }

    /// The first label of the kind is the one the game copies.
    pub fn goods_label(&self, kind: GoodsKind) -> &'static str {
        let found = self.goods.iter().find(|(_, k)| *k == kind);
        found.map_or("-", |(label, _)| label)
    }

    pub fn corrupted_label(&self) -> &'static str {
        self.corrupted[0]
    }

    pub fn mirrored_label(&self) -> &'static str {
        self.mirrored[0]
    }

    pub fn unidentified_label(&self) -> &'static str {
        self.unidentified
    }

    pub fn property<'a>(&self, line: &'a str) -> Option<(Key, &'a str)> {
        let (label, value) = line.split_once(':')?;
        self.keys
            .iter()
            .find(|(k, _)| *k == label)
            .map(|(_, key)| (*key, value.trim()))
    }

    pub fn class(&self, text: &str) -> ItemClass {
        self.classes
            .iter()
            .find(|(k, _)| *k == text)
            .map_or(ItemClass::Other, |(_, c)| *c)
    }

    /// `None` for what is worn.
    pub fn goods(&self, text: &str) -> Option<GoodsKind> {
        if self.class(text) != ItemClass::Other {
            return None;
        }
        // Relics come in sizes: "소형 유물", "Small Relics".
        let known = self
            .goods
            .iter()
            .find(|(k, _)| *k == text)
            .or_else(|| self.goods.iter().find(|(_, g)| *g == GoodsKind::Relic))
            .filter(|(k, _)| text.ends_with(k));
        Some(known.map_or(GoodsKind::Unknown, |(_, g)| *g))
    }

    pub fn rarity(&self, text: &str) -> Rarity {
        const ORDER: [Rarity; 4] = [Rarity::Normal, Rarity::Magic, Rarity::Rare, Rarity::Unique];
        self.rarities
            .iter()
            .position(|r| *r == text)
            .map_or(Rarity::Other, |i| ORDER[i])
    }

    pub fn strip_quality_prefix<'a>(&self, base: &'a str) -> &'a str {
        self.quality_prefixes
            .iter()
            .find_map(|p| base.strip_prefix(p))
            .unwrap_or(base)
    }

    pub fn is_corrupted(&self, line: &str) -> bool {
        self.corrupted.contains(&line)
    }

    pub fn is_mirrored(&self, line: &str) -> bool {
        self.mirrored.contains(&line)
    }

    /// The line may name a tier: `Unidentified (Tier 3)`.
    pub fn is_unidentified(&self, line: &str) -> bool {
        line.strip_prefix(self.unidentified)
            .is_some_and(|rest| rest.is_empty() || rest.trim_start().starts_with('('))
    }

    pub fn is_fractured_item(&self, line: &str) -> bool {
        line == self.fractured_item
    }

    pub fn is_cannot_use(&self, line: &str) -> bool {
        line.starts_with(self.cannot_use)
    }

    pub fn modifier_kind(&self, text: &str) -> ModifierKind {
        ModifierKind {
            origin: self
                .origins
                .iter()
                .find(|(w, _)| text.contains(w))
                .map(|(_, o)| *o),
            fractured: text.contains(self.fractured),
            desecrated: text.contains(self.desecrated),
            crafted: text.contains(self.crafted),
        }
    }

    /// `레벨 33, 54 (unmet) 지능` or `Level 45, 104 (unmet) Str`
    pub fn requirements(&self, text: &str) -> Requirements {
        let mut out = Requirements::default();
        for c in ATTRIBUTE.captures_iter(text) {
            let number = c.name("level").or(c.name("value"));
            let Some(value) = number.and_then(|m| m.as_str().parse().ok()) else {
                continue;
            };
            let unmet = c["marks"].contains("unmet") || c["after"].contains("unmet");
            let requirement = Some(Requirement { value, unmet });
            match c.name("name").map(|n| n.as_str()) {
                _ if c.name("level").is_some() => out.level = requirement,
                Some(n) if n == "힘" || n.starts_with("Str") => out.strength = requirement,
                Some(n) if n == "민첩" || n.starts_with("Dex") => out.dexterity = requirement,
                Some(n) if n == "지능" || n.starts_with("Int") => out.intelligence = requirement,
                _ => {}
            }
        }
        out
    }
}
