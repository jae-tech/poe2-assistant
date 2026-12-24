use crate::affixes;
use crate::parse::{Block, Condition, Group, Op};
use crate::{Picked, Why};
use domain::{Item, ItemClass, ModOrigin, Rarity, base_names};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// The item's text does not say.
    Maybe,
}

impl From<bool> for Answer {
    fn from(yes: bool) -> Self {
        if yes { Self::Yes } else { Self::No }
    }
}

/// What the item's text says about the things filters ask for.
pub struct Facts<'a> {
    item: &'a Item,
    /// What its class can be called.
    classes: &'static [&'static str],
    base: Option<&'a str>,
    /// The explicit modifiers: the place in the item and the possible names.
    mods: Vec<(usize, Vec<&'a str>)>,
}

impl<'a> Facts<'a> {
    pub fn of(item: &'a Item, base: Option<&'a str>) -> Option<Self> {
        let classes = classes(item)?;
        let explicit = item
            .mods
            .iter()
            .enumerate()
            .filter(|(_, m)| m.is_explicit());
        Some(Self {
            item,
            classes,
            base,
            mods: explicit
                .map(|(i, m)| (i, affixes::english(m, item.locale)))
                .collect(),
        })
    }

    /// The likeliest reason why there is no answer.
    pub fn missing(&self) -> &'static str {
        if !self.item.identified {
            "미확인 아이템"
        } else if self.base.is_none() {
            "베이스 이름을 인식하지 못함"
        } else if self.mods.iter().any(|(_, names)| names.len() != 1) {
            "옵션 이름을 인식하지 못함"
        } else {
            "복사한 정보에 없는 조건이 있음"
        }
    }

    pub fn meets(&self, block: &Block) -> Answer {
        let mut all = Answer::Yes;
        for condition in &block.conditions {
            match self.meets_one(condition) {
                Answer::No => return Answer::No,
                Answer::Maybe => all = Answer::Maybe,
                Answer::Yes => {}
            }
        }
        all
    }

    /// What about this item the rule asks for.
    pub fn why(&self, block: &Block) -> Why {
        let asks = |key: &str| block.conditions.iter().find(|c| c.key == key);
        if let Group::RareBase(n) = block.group {
            return Why::RankedBase(n);
        }
        // More than that is about how many there are, and names none.
        let few = |c: &&Condition| c.count.is_none_or(|n| n <= 2.0);
        if let Some(c) = asks("HasExplicitMod").filter(few) {
            let named = |(at, names): &(usize, Vec<&str>)| {
                let hit = names
                    .iter()
                    .any(|n| c.values.iter().any(|v| is_called(n, v)));
                hit.then_some(*at)
            };
            return Why::Picked(Picked::Mods(self.mods.iter().filter_map(named).collect()));
        }
        // While levelling even poor bases are pointed out.
        let levelling = asks("AreaLevel").is_some_and(|c| matches!(c.op, Op::Less | Op::AtMost));
        match asks("BaseType") {
            Some(_) if !levelling && block.group == Group::Unnamed => Why::Picked(Picked::Base),
            _ => Why::Other,
        }
    }

    fn meets_one(&self, c: &Condition) -> Answer {
        let item = self.item;
        let known = |n: Option<f64>| n.map_or(Answer::Maybe, |n| number(c, n));
        match &*c.key {
            "Class" => self.class(c),
            "BaseType" => self.base_type(c),
            "Rarity" => rarity(c, item.rarity),
            // An item's level is close to that of the area it dropped in.
            "AreaLevel" | "ItemLevel" => known(item.item_level.map(f64::from)),
            "Identified" => yes_no(c, item.identified),
            "UnidentifiedItemTier" if item.identified => number(c, 0.0),
            "Corrupted" => yes_no(c, item.corrupted),
            // Twice is not told apart.
            "TwiceCorrupted" if !item.corrupted => yes_no(c, false),
            "Mirrored" => yes_no(c, item.mirrored),
            // Set by what dropped it. The item itself is like any other.
            "AlwaysShow" => yes_no(c, false),
            "AnyEnchantment" => {
                let enchanted = item.mods.iter().any(|m| m.origin == ModOrigin::Enchant);
                yes_no(c, enchanted)
            }
            "Quality" => number(c, item.properties.quality.unwrap_or(0.0)),
            "Sockets" => number(c, f64::from(item.properties.sockets)),
            "StackSize" => number(c, 1.0),
            "Width" => known(size(item.class).map(|s| s.0)),
            "Height" => known(size(item.class).map(|s| s.1)),
            "BaseArmour" => defence(c, item.properties.armour),
            "BaseEvasion" => defence(c, item.properties.evasion),
            "BaseEnergyShield" => defence(c, item.properties.energy_shield),
            "IsVaalUnique" | "HasVaalUniqueMod" => yes_no(c, false),
            "HasExplicitMod" => self.has_mod(c),
            _ => Answer::Maybe,
        }
    }

    fn class(&self, c: &Condition) -> Answer {
        let listed = |class: &&str| match c.op {
            Op::Exact => c.values.iter().any(|v| v.eq_ignore_ascii_case(class)),
            _ => c.values.iter().any(|v| contains(class, v)),
        };
        let hits = self.classes.iter().filter(|class| listed(class)).count();
        let answer = match hits {
            0 => Answer::No,
            n if n == self.classes.len() => Answer::Yes,
            _ => Answer::Maybe,
        };
        negated(c, answer)
    }

    fn base_type(&self, c: &Condition) -> Answer {
        let Some(base) = self.base else {
            return Answer::Maybe;
        };
        let listed = match c.op {
            Op::Exact => base_names(base).any(|b| c.values.iter().any(|v| v == b)),
            _ => c.values.iter().any(|v| contains(base, v)),
        };
        negated(c, listed.into())
    }

    fn has_mod(&self, c: &Condition) -> Answer {
        let (mut sure, mut maybe) = (0.0, 0.0);
        for (_, names) in &self.mods {
            let asked = |n: &&&str| c.values.iter().any(|v| is_called(n, v));
            match names.iter().filter(asked).count() {
                0 if !names.is_empty() => {}
                n if n == names.len() && n > 0 => sure += 1.0,
                _ => maybe += 1.0,
            }
        }
        if !self.item.identified {
            // How many there will be is not known either.
            maybe = 6.0;
        }
        let (op, wanted) = match c.count {
            Some(n) => (c.op, n),
            None if c.op == Op::Not => (Op::Less, 1.0),
            None => (Op::AtLeast, 1.0),
        };
        match (op.holds(sure, wanted), op.holds(sure + maybe, wanted)) {
            (true, true) => Answer::Yes,
            (false, false) if op != Op::Equal && op != Op::Exact || maybe == 0.0 => Answer::No,
            _ => Answer::Maybe,
        }
    }
}

/// A part of the name is enough for the game. Where the filter writes a whole
/// name it means that one: `of War` is not about `of Warmth`.
fn is_called(name: &str, word: &str) -> bool {
    match affixes::is_name(word) {
        true => name.eq_ignore_ascii_case(word),
        false => contains(name, word),
    }
}

fn contains(name: &str, part: &str) -> bool {
    name.to_lowercase().contains(&part.to_lowercase())
}

fn negated(c: &Condition, answer: Answer) -> Answer {
    match answer {
        Answer::Yes if c.op == Op::Not => Answer::No,
        Answer::No if c.op == Op::Not => Answer::Yes,
        answer => answer,
    }
}

fn number(c: &Condition, value: f64) -> Answer {
    let wanted: Option<Vec<f64>> = c.values.iter().map(|v| v.parse().ok()).collect();
    match wanted.as_deref() {
        None | Some([]) => Answer::Maybe,
        // None of them, not one that differs.
        Some(all) if c.op == Op::Not => all.iter().all(|n| c.op.holds(value, *n)).into(),
        Some(all) => all.iter().any(|n| c.op.holds(value, *n)).into(),
    }
}

/// `printed` contains modifiers, so of the base it only says whether it has any.
fn defence(c: &Condition, printed: Option<f64>) -> Answer {
    let zero = c.values.iter().all(|v| v == "0");
    match (printed, c.op) {
        (None, _) => number(c, 0.0),
        (Some(_), Op::More | Op::Not) if zero => Answer::Yes,
        (Some(_), Op::Equal | Op::Exact | Op::AtMost) if zero => Answer::No,
        _ => Answer::Maybe,
    }
}

fn yes_no(c: &Condition, value: bool) -> Answer {
    let wanted = !matches!(c.values.first(), Some(v) if v.eq_ignore_ascii_case("false"));
    negated(c, (wanted == value).into())
}

fn rarity(c: &Condition, rarity: Rarity) -> Answer {
    let rank = |r: &str| {
        let all = ["normal", "magic", "rare", "unique"];
        Some(all.iter().position(|a| r.eq_ignore_ascii_case(a))? as f64)
    };
    let own = match rarity {
        Rarity::Normal => 0.0,
        Rarity::Magic => 1.0,
        Rarity::Rare => 2.0,
        Rarity::Unique => 3.0,
        Rarity::Other => return Answer::Maybe,
    };
    let mut wanted = c.values.iter().filter_map(|v| rank(v));
    match c.op {
        Op::Not => wanted.all(|w| own != w).into(),
        op => wanted.any(|w| op.holds(own, w)).into(),
    }
}

/// The width and height where they are the same for all bases.
fn size(class: ItemClass) -> Option<(f64, f64)> {
    use ItemClass::*;
    Some(match class {
        Ring | Amulet | Jewel | Charm => (1.0, 1.0),
        Belt => (2.0, 1.0),
        LifeFlask | ManaFlask => (1.0, 2.0),
        Dagger => (1.0, 3.0),
        Spear | Staff => (1.0, 4.0),
        Helmet | Gloves | Boots | Buckler | Claw | Trap | Talisman => (2.0, 2.0),
        BodyArmour | Focus | Quiver | Sceptre => (2.0, 3.0),
        OneHandSword | OneHandAxe | OneHandMace | Flail => (2.0, 3.0),
        TwoHandSword | TwoHandAxe | TwoHandMace | Quarterstaff | Bow | Crossbow => (2.0, 4.0),
        Shield | Wand | Other => return None,
    })
}

fn classes(item: &Item) -> Option<&'static [&'static str]> {
    Some(match item.class {
        ItemClass::Ring => &["Rings"],
        ItemClass::Amulet => &["Amulets"],
        ItemClass::Belt => &["Belts"],
        ItemClass::Helmet => &["Helmets"],
        ItemClass::BodyArmour => &["Body Armours"],
        ItemClass::Gloves => &["Gloves"],
        ItemClass::Boots => &["Boots"],
        // The app counts these as one, the text does not.
        ItemClass::Shield => match item.class_text.as_str() {
            "거대 방패" | "Tower Shields" => &["Tower Shields"],
            "문양 방패" | "Crest Shields" => &["Crest Shields"],
            "타지" | "Targes" => &["Targes"],
            _ => &["Shields", "Targes", "Tower Shields", "Crest Shields"],
        },
        ItemClass::Buckler => &["Bucklers"],
        ItemClass::Focus => &["Foci"],
        ItemClass::Quiver => &["Quivers"],
        ItemClass::Bow => &["Bows"],
        ItemClass::Crossbow => &["Crossbows"],
        ItemClass::OneHandMace => &["One Hand Maces"],
        ItemClass::TwoHandMace => &["Two Hand Maces"],
        ItemClass::OneHandSword => &["One Hand Swords"],
        ItemClass::TwoHandSword => &["Two Hand Swords"],
        ItemClass::OneHandAxe => &["One Hand Axes"],
        ItemClass::TwoHandAxe => &["Two Hand Axes"],
        ItemClass::Quarterstaff => &["Quarterstaves"],
        ItemClass::Spear => &["Spears"],
        ItemClass::Flail => &["Flails"],
        ItemClass::Dagger => &["Daggers"],
        ItemClass::Claw => &["Claws"],
        ItemClass::Talisman => &["Talismans"],
        ItemClass::Trap => &["Traps"],
        ItemClass::Wand => &["Wands"],
        ItemClass::Staff => &["Staves"],
        ItemClass::Sceptre => &["Sceptres"],
        ItemClass::LifeFlask => &["Life Flasks"],
        ItemClass::ManaFlask => &["Mana Flasks"],
        ItemClass::Charm => &["Charms"],
        ItemClass::Jewel => &["Jewels"],
        ItemClass::Other => return None,
    })
}
