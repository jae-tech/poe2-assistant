//! Equipment as the official site's character page has it, turned into the
//! text the game would copy, so that everything after it stays the same.

use crate::words::{Key, Words};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use domain::{EquipSlot, GoodsKind};
use serde_json::Value;
use std::collections::BTreeMap;

/// The site's `frameType` of a unique.
const UNIQUE: u64 = 3;

/// The text of everything a character wears. What the app has no slot for,
/// such as skill gems and the second weapon set, is left out.
pub fn all_worn(items: &[Value]) -> BTreeMap<EquipSlot, String> {
    let mut out: BTreeMap<_, _> = items.iter().filter_map(worn).collect();
    let mut belt: Vec<&Value> = items
        .iter()
        .filter(|i| i["inventoryId"] == "Flask")
        .collect();
    belt.sort_by_key(|i| i["x"].as_u64());
    for item in belt {
        let free = flask_slots(item).iter().find(|s| !out.contains_key(s));
        if let Some(&slot) = free
            && let Some(text) = copied(item, slot)
        {
            out.insert(slot, text);
        }
    }
    out
}

/// The addresses of the pictures, by the name of a unique or the base of
/// anything else.
pub fn pictures(items: &[Value]) -> impl Iterator<Item = (String, &str)> {
    items.iter().filter_map(|item| {
        let text = |key: &str| item[key].as_str().map(plain).filter(|t| !t.is_empty());
        let name = match item["frameType"].as_u64() {
            Some(UNIQUE) => text("name"),
            _ => text("baseType").or_else(|| text("typeLine")),
        };
        Some((name?, item["icon"].as_str()?))
    })
}

/// The text of an item listed on the trade site, which is in no slot.
pub fn listed(item: &Value) -> Option<String> {
    written(item, |words| {
        by_picture(item, words)
            .or_else(|| words.slot_label(*flask_slots(item).first()?))
            .or_else(|| goods(item, words))
    })
}

/// The site's `frameType` of gems and of what stacks.
const GEM: u64 = 4;
const CURRENCY: u64 = 5;

fn goods(item: &Value, words: &Words) -> Option<&'static str> {
    let text = |key: &str| item[key].as_str().map(plain).unwrap_or_default();
    let name = text("baseType") + " " + &text("typeLine");
    let named = [
        ("경로석", "Waystone", GoodsKind::Waystone),
        ("서판", "Tablet", GoodsKind::Tablet),
        ("유물", "Relic", GoodsKind::Relic),
    ];
    let named = named.iter().find(|(ko, en, _)| {
        name.contains(ko) || name.split(' ').any(|w| w.eq_ignore_ascii_case(en))
    });
    let kind = match (item["frameType"].as_u64()?, named) {
        (GEM, _) => GoodsKind::SkillGem,
        (CURRENCY, _) => GoodsKind::Currency,
        (_, Some((_, _, kind))) => *kind,
        _ => return None,
    };
    Some(words.goods_label(kind))
}

/// The address of a picture holds the path of its file, whose folders are
/// named after the classes: `2DItems/Weapons/OneHandWeapons/Wands/...`.
fn by_picture(item: &Value, words: &Words) -> Option<&'static str> {
    let address = item["icon"].as_str()?;
    let coded = address.split("/image/").nth(1)?.split('/').next()?;
    let json = BASE64_URL_SAFE_NO_PAD
        .decode(coded.trim_end_matches('='))
        .ok()?;
    let json: Value = serde_json::from_slice(&json).ok()?;
    let file = list(&json).iter().find_map(|v| v["f"].as_str())?;
    let folders = file.rsplit('/').skip(1);
    folders.into_iter().find_map(|f| words.class_label(f))
}

/// The site keeps flasks and charms in one place, so the words tell which is
/// which. A unique flask may only say so in its numbers.
fn flask_slots(item: &Value) -> &'static [EquipSlot] {
    let names = list(&item["properties"]).iter().map(|p| &p["name"]);
    let texts = [&item["typeLine"], &item["baseType"]].into_iter();
    let texts: Vec<String> = texts
        .chain(names)
        .filter_map(|t| t.as_str().map(plain))
        .collect();
    let says = |words: [&str; 4]| {
        let has = |t: &String| words.iter().any(|w| t.contains(w));
        texts.iter().any(has)
    };
    if says(["생명력 플라스크", "Life Flask", "생명력 회복", "Life over"]) {
        &[EquipSlot::LifeFlask]
    } else if says(["마나 플라스크", "Mana Flask", "마나 회복", "Mana over"]) {
        &[EquipSlot::ManaFlask]
    } else if says(["호신부", "Charm", "초 지속", "Lasts "]) {
        &EquipSlot::CHARMS
    } else {
        &[]
    }
}

fn worn(item: &Value) -> Option<(EquipSlot, String)> {
    let slot = slot(item["inventoryId"].as_str()?)?;
    Some((slot, copied(item, slot)?))
}

fn slot(id: &str) -> Option<EquipSlot> {
    Some(match id {
        "Weapon" => EquipSlot::MainHand,
        "Offhand" => EquipSlot::OffHand,
        "Helm" => EquipSlot::Helmet,
        "BodyArmour" => EquipSlot::Body,
        "Gloves" => EquipSlot::Gloves,
        "Boots" => EquipSlot::Boots,
        "Amulet" => EquipSlot::Amulet,
        "Ring" => EquipSlot::RingLeft,
        "Ring2" => EquipSlot::RingRight,
        "Belt" => EquipSlot::Belt,
        _ => return None,
    })
}

fn copied(item: &Value, slot: EquipSlot) -> Option<String> {
    written(item, |words| words.slot_label(slot))
}

/// `class` answers where the item's own numbers do not name its class.
fn written(item: &Value, class: impl Fn(&Words) -> Option<&'static str>) -> Option<String> {
    let words = Words::of(is_korean(item));
    let properties = list(&item["properties"]);
    let own = properties
        .iter()
        .filter(|p| list(&p["values"]).is_empty())
        .find_map(|p| {
            let (tag, text) = tagged(p["name"].as_str()?);
            words.class_label(&text).or_else(|| words.class_label(tag?))
        });
    let class = own.or_else(|| class(words)).unwrap_or("-");
    let mut head = vec![
        words.line(Key::Class, class),
        words.line(Key::Rarity, words.rarity_label(item["frameType"].as_u64()?)),
    ];
    for key in ["name", "typeLine"] {
        head.extend(item[key].as_str().map(plain).filter(|t| !t.is_empty()));
    }
    // Rarity and class alone do not make an item.
    if head.len() < 3 {
        return None;
    }

    let mut sections = vec![head];
    sections.push(properties.iter().filter_map(property).collect());
    let requires: Vec<_> = list(&item["requirements"])
        .iter()
        .filter_map(requirement)
        .collect();
    if !requires.is_empty() {
        sections.push(vec![words.line(Key::Requires, &requires.join(", "))]);
    }
    // Sockets for gems and jewels take no runes.
    let holds_runes = |s: &&Value| s["type"].as_str().is_none_or(|t| t == "rune");
    let sockets = list(&item["sockets"]).iter().filter(holds_runes).count();
    let socketed = socketed(item);
    let mut held = Vec::new();
    if sockets.max(socketed.len()) > 0 {
        let sockets = vec!["S"; sockets.max(socketed.len())].join(" ");
        held.push(words.line(Key::Sockets, &sockets));
    }
    if !socketed.is_empty() {
        held.push(words.line(Key::Socketed, &socketed.join(", ")));
    }
    sections.push(held);
    if let Some(level) = item["ilvl"].as_u64().filter(|l| *l > 0) {
        sections.push(vec![words.line(Key::ItemLevel, &level.to_string())]);
    }
    for (key, mark) in [
        ("enchantMods", " (enchant)"),
        ("runeMods", " (rune)"),
        ("implicitMods", " (implicit)"),
        ("fracturedMods", " (fractured)"),
        ("explicitMods", ""),
        ("desecratedMods", " (desecrated)"),
        ("craftedMods", " (crafted)"),
    ] {
        let lines = list(&item[key]).iter().filter_map(modifier);
        let lines = lines.flat_map(|text| {
            let lines: Vec<_> = text
                .lines()
                .map(|l| format!("{}{mark}", l.trim()))
                .collect();
            lines
        });
        sections.push(lines.collect());
    }
    if item["identified"] == false {
        sections.push(vec![words.unidentified_label().to_owned()]);
    }
    if item["corrupted"] == true {
        sections.push(vec![words.corrupted_label().to_owned()]);
    }
    if item["duplicated"] == true || item["mirrored"] == true {
        sections.push(vec![words.mirrored_label().to_owned()]);
    }
    sections.retain(|s| !s.is_empty());
    let sections: Vec<_> = sections.iter().map(|s| s.join("\n")).collect();
    Some(sections.join("\n--------\n"))
}

/// The names of the runes and soul cores in the item, in the sockets' order.
fn socketed(item: &Value) -> Vec<String> {
    let sockets = list(&item["sockets"]);
    let in_rune_socket = |i: &&Value| {
        let socket = i["socket"].as_u64().and_then(|n| sockets.get(n as usize));
        let kind = socket.and_then(|s| s["type"].as_str());
        kind.is_none_or(|t| t == "rune")
    };
    let mut held: Vec<_> = list(&item["socketedItems"])
        .iter()
        .filter(in_rune_socket)
        .collect();
    held.sort_by_key(|i| i["socket"].as_u64());
    let name = |i: &Value| {
        let text = |key: &str| i[key].as_str().map(plain).filter(|t| !t.is_empty());
        text("baseType").or_else(|| text("typeLine"))
    };
    held.into_iter().filter_map(name).collect()
}

fn is_korean(item: &Value) -> bool {
    let hangul = |t: &str| t.chars().any(|c| ('가'..='힣').contains(&c));
    match item {
        Value::String(t) => hangul(t),
        Value::Array(all) => all.iter().any(is_korean),
        Value::Object(all) => all.values().any(is_korean),
        _ => false,
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The site writes `[Tag|shown words]` or `[shown words]`.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((inner, behind)) = after.split_once(']') else {
            break;
        };
        out.push_str(before);
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = behind;
    }
    out.push_str(rest);
    out.trim().to_owned()
}

fn tagged(text: &str) -> (Option<&str>, String) {
    let tag = text
        .strip_prefix('[')
        .and_then(|t| t.split_once('|'))
        .map(|(tag, _)| tag);
    (tag, plain(text))
}

/// The first part of every `["value", colour]` pair.
fn values(of: &Value) -> Vec<String> {
    list(&of["values"])
        .iter()
        .filter_map(|v| v[0].as_str().map(plain))
        .collect()
}

fn property(p: &Value) -> Option<String> {
    let name = plain(p["name"].as_str()?);
    let values = values(p);
    if values.is_empty() {
        return None;
    }
    if !name.contains("{0}") {
        return Some(format!("{name}: {}", values.join(", ")));
    }
    let fill = |text: String, (i, v): (usize, &String)| text.replace(&format!("{{{i}}}"), v);
    Some(values.iter().enumerate().fold(name, fill))
}

/// `레벨 33` but `54 지능`, as the game writes them.
fn requirement(r: &Value) -> Option<String> {
    let name = plain(r["name"].as_str()?);
    let value = values(r).into_iter().next()?;
    Some(if ["레벨", "Level"].contains(&name.as_str()) {
        format!("{name} {value}")
    } else {
        format!("{value} {name}")
    })
}

fn modifier(m: &Value) -> Option<String> {
    let text = m.as_str().or_else(|| m["description"].as_str())?;
    Some(plain(text)).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{ItemClass, ModOrigin, Rarity};
    use serde_json::json;

    fn crossbow() -> Value {
        json!({
            "inventoryId": "Weapon", "frameType": 2, "ilvl": 26, "identified": true,
            "name": "경악의 중심부", "typeLine": "합금 석궁",
            "properties": [
                {"name": "[Crossbow|쇠뇌]", "values": []},
                {"name": "[Quality|퀄리티]", "values": [["+8%", 1]]},
                {"name": "[Physical|물리] 피해", "values": [["23-80", 1]]},
                {"name": "초당 공격 횟수", "values": [["1.65", 0]]}
            ],
            "requirements": [
                {"name": "레벨", "values": [["26", 0]]},
                {"name": "[Strength|힘]", "values": [["28", 0]]}
            ],
            "runeMods": ["[Physical|물리] 피해 20% 증가"],
            "explicitMods": ["[Dexterity|민첩] +14", {"description": "[Fire|화염] 저항 +16%"}],
            "corrupted": true
        })
    }

    #[test]
    fn a_worn_weapon_reads_like_a_copied_one() {
        let (slot, text) = worn(&crossbow()).unwrap();
        assert_eq!(slot, EquipSlot::MainHand);
        let item = crate::parse(&text).unwrap();
        assert_eq!(item.class, ItemClass::Crossbow);
        assert_eq!(item.rarity, Rarity::Rare);
        assert_eq!(item.name.as_deref(), Some("경악의 중심부"));
        assert_eq!(item.base, "합금 석궁");
        assert_eq!(item.item_level, Some(26));
        assert_eq!(item.properties.quality, Some(8.0));
        assert_eq!(item.properties.physical.unwrap().max, 80.0);
        assert_eq!(item.requirements.level.unwrap().value, 26);
        assert_eq!(item.requirements.strength.unwrap().value, 28);
        assert!(item.corrupted);
        assert_eq!(item.mods.len(), 3);
        assert_eq!(item.mods[0].origin, ModOrigin::Rune);
        assert!(item.mods.iter().all(|m| m.lines[0].stat.is_some()));
        assert_eq!(item.unknown_lines, Vec::<String>::new());
    }

    #[test]
    fn sockets_and_the_runes_in_them_are_read() {
        let mut item = crossbow();
        item["sockets"] = json!([
            {"group": 0, "type": "rune", "item": "rune"},
            {"group": 1, "type": "rune", "item": "rune"},
            {"group": 2, "type": "jewel", "item": "ruby"}
        ]);
        item["socketedItems"] = json!([
            {"typeLine": "루비", "baseType": "루비", "socket": 2},
            {"typeLine": "상위 철 룬", "baseType": "상위 철 룬", "socket": 1},
            {"typeLine": "[Rune|철 룬]", "socket": 0}
        ]);
        let parsed = crate::parse(&worn(&item).unwrap().1).unwrap();
        assert_eq!(parsed.properties.sockets, 2);
        assert_eq!(parsed.properties.socketed, ["철 룬", "상위 철 룬"]);
        assert_eq!(parsed.mods[0].origin, ModOrigin::Rune);
        assert_eq!(parsed.unknown_lines, Vec::<String>::new());

        item["socketedItems"] = json!([]);
        let parsed = crate::parse(&worn(&item).unwrap().1).unwrap();
        assert_eq!(parsed.properties.sockets, 2);
        assert!(parsed.properties.socketed.is_empty());
    }

    #[test]
    fn effects_of_a_worn_unique_are_its_own() {
        let mut item = crossbow();
        item["frameType"] = json!(3);
        item["explicitMods"] = json!([
            "이 무기로 [Hit|명중]한 [DamageTypes|모든 피해]가 [Chill|냉각] [BuffMagnitude|강도]에 [Contributes|반영]",
            "[Rarity|희귀 및 고유] 적 [HeavyStun|강력 기절] 시 닻 낙하 스킬 [Trigger|발동]"
        ]);
        let parsed = crate::parse(&worn(&item).unwrap().1).unwrap();
        let own = parsed.mods.iter().filter(|m| m.origin == ModOrigin::Unique);
        assert_eq!(own.count(), 2);
        assert_eq!(parsed.unknown_lines, Vec::<String>::new());
        assert_eq!(parsed.flavour, Vec::<String>::new());
    }

    #[test]
    fn english_items_work_too() {
        let item = json!({
            "inventoryId": "Weapon", "frameType": 1, "name": "", "typeLine": "Heavy Warhammer",
            "properties": [{"name": "[TwoHandMace|Two Hand Mace]", "values": []}],
            "explicitMods": ["+45 to maximum [Life|Life]"]
        });
        let parsed = crate::parse(&worn(&item).unwrap().1).unwrap();
        assert_eq!(parsed.class, ItemClass::TwoHandMace);
        assert_eq!(parsed.base, "Heavy Warhammer");
        assert_eq!(parsed.mods.len(), 1);
    }

    #[test]
    fn the_slot_names_the_class_where_it_can() {
        for (id, class) in [
            ("Ring2", ItemClass::Ring),
            ("BodyArmour", ItemClass::BodyArmour),
            ("Belt", ItemClass::Belt),
        ] {
            let item = json!({"inventoryId": id, "frameType": 0, "typeLine": "무엇"});
            let parsed = crate::parse(&worn(&item).unwrap().1).unwrap();
            assert_eq!(parsed.class, class, "{id}");
        }
    }

    #[test]
    fn flasks_and_charms_find_their_slots() {
        let charm = |x: u32, base: &str| {
            json!({"inventoryId": "Flask", "x": x, "frameType": 0, "typeLine": base,
                "properties": [{"name": "{0}초 지속", "values": [["3.00", 0]]}]})
        };
        let items = [
            charm(3, "해동 호신부"),
            charm(2, "돌 호신부"),
            json!({"inventoryId": "Flask", "x": 1, "frameType": 3, "name": "이름", "typeLine": "빈혈 플라스크",
                "properties": [{"name": "{1}초 동안 {0} 마나 회복", "values": [["333", 1], ["3.00", 0]]}]}),
            json!({"inventoryId": "Flask", "x": 0, "frameType": 1, "typeLine": "농축된 극한의 생명력 플라스크",
                "properties": [
                    {"name": "[Flask|플라스크]", "values": []},
                    {"name": "{1}초 동안 {0} 생명력 회복", "values": [["1,564", 1], ["3.00", 0]]},
                    {"name": "사용 시 충전 {1} 중 {0} 소모", "values": [["10", 0], ["75", 0]]}
                ],
                "explicitMods": ["회복량 70% 증가"]}),
            json!({"inventoryId": "Flask", "x": 5, "frameType": 0, "typeLine": "무엇"}),
        ];
        let worn = all_worn(&items);
        assert_eq!(worn.len(), 4);
        let read = |slot| crate::parse(&worn[&slot]).unwrap();
        let life = read(EquipSlot::LifeFlask);
        assert_eq!(life.class, ItemClass::LifeFlask);
        let flask = life.properties.flask.unwrap();
        assert_eq!((flask.amount, flask.used), (Some(1564.0), Some(10.0)));
        assert!(life.mods[0].lines[0].local);
        assert_eq!(read(EquipSlot::ManaFlask).base, "빈혈 플라스크");
        assert_eq!(read(EquipSlot::Charm1).base, "돌 호신부");
        assert_eq!(read(EquipSlot::Charm2).class, ItemClass::Charm);
    }

    #[test]
    fn a_worn_item_is_the_same_as_its_copy() {
        let mut belt = json!({
            "inventoryId": "Belt", "frameType": 2, "ilvl": 56, "identified": true,
            "name": "괴로운 실타래", "typeLine": "이중 허리띠",
            "requirements": [{"name": "레벨", "values": [["44", 0]]}],
            "implicitMods": ["[Charm|호신부] 충전량 24% 증가", "[Charm|호신부] 슬롯 2개 보유"],
            "explicitMods": [
                "[Armour|방어도] +159", "마나 최대치 +55", "생명력 최대치 +33",
                "[Lightning|번개] 저항 +24%", "플라스크 충전량 15% 증가", "[Cold|냉기] 저항 +21%"
            ]
        });
        let copy = crate::parse(include_str!("../tests/fixtures/ko/belt_rare_double.txt")).unwrap();
        let same = |belt: &Value| crate::parse(&worn(belt).unwrap().1).unwrap().is_same(&copy);
        assert!(same(&belt));
        belt["explicitMods"][2] = json!("생명력 최대치 +34");
        assert!(!same(&belt));
    }

    fn icon(file: &str) -> Value {
        let path = json!([25, 14, {"f": file, "w": 1, "h": 1}]).to_string();
        let coded = BASE64_URL_SAFE_NO_PAD.encode(path);
        json!(format!(
            "https://web.poecdn.com/gen/image/{coded}/0a1b/x.png"
        ))
    }

    #[test]
    fn a_listed_item_is_known_by_its_picture() {
        for (file, class) in [
            ("2DItems/Rings/Basetypes/RubyRing", ItemClass::Ring),
            ("2DItems/Amulets/AzureAmulet", ItemClass::Amulet),
            ("2DItems/Armours/BodyArmours/BodyStr", ItemClass::BodyArmour),
            ("2DItems/Armours/Helmets/HelmetDex", ItemClass::Helmet),
            (
                "2DItems/Weapons/TwoHandWeapons/TwoHandMaces/M",
                ItemClass::TwoHandMace,
            ),
            (
                "2DItems/Weapons/OneHandWeapons/Scepters/S",
                ItemClass::Sceptre,
            ),
            ("2DItems/Jewels/Ruby", ItemClass::Jewel),
        ] {
            let item = json!({"icon": icon(file), "frameType": 2, "ilvl": 80, "identified": true,
                "name": "이름", "typeLine": "무엇", "explicitMods": ["생명력 최대치 +33"]});
            let parsed = crate::parse(&listed(&item).unwrap()).unwrap();
            assert_eq!(
                (parsed.class, parsed.rarity),
                (class, Rarity::Rare),
                "{file}"
            );
        }
    }

    #[test]
    fn listed_goods_keep_their_kind_and_stack() {
        let orb = json!({"icon": icon("2DItems/Currency/Orb"), "frameType": 5, "typeLine": "신성한 오브",
            "baseType": "신성한 오브", "stackSize": 12,
            "properties": [{"name": "[StackSize|중첩 개수]", "values": [["12/20", 0]]}],
            "explicitMods": ["무작위 수치 재설정"]});
        let parsed = crate::parse(&listed(&orb).unwrap()).unwrap();
        assert_eq!(parsed.goods, Some(GoodsKind::Currency));
        assert_eq!((parsed.rarity, parsed.stack()), (Rarity::Other, 12));
        assert_eq!(parsed.base, "신성한 오브");
        let named = |frame: u64, name: &str| {
            let item = json!({"frameType": frame, "typeLine": name, "ilvl": 80});
            crate::parse(&listed(&item).unwrap()).unwrap()
        };
        assert_eq!(named(2, "경로석(15등급)").goods, Some(GoodsKind::Waystone));
        assert_eq!(named(1, "Breach Tablet").goods, Some(GoodsKind::Tablet));
        assert_eq!(named(0, "돌 호신부").class, ItemClass::Charm);
        assert_eq!(named(9, "무엇").rarity, Rarity::Unique);
    }

    #[test]
    fn a_picture_that_says_nothing_leaves_the_class_open() {
        for icon in [
            json!("https://web.poecdn.com/x.png"),
            json!("a/image/!!/b"),
            json!(null),
        ] {
            let item = json!({"icon": icon, "frameType": 2, "name": "이름", "typeLine": "무엇"});
            let parsed = crate::parse(&listed(&item).unwrap()).unwrap();
            assert_eq!(parsed.class, ItemClass::Other);
        }
    }

    #[test]
    fn everything_else_is_left_out() {
        for id in ["Weapon2", "Offhand2", "MainInventory"] {
            assert_eq!(
                worn(&json!({"inventoryId": id, "frameType": 0, "typeLine": "x"})),
                None
            );
        }
        for odd in [json!(null), json!([]), json!({"inventoryId": "Ring"})] {
            assert_eq!(worn(&odd), None);
        }
    }

    #[test]
    fn the_site_says_what_items_look_like() {
        let items = [
            json!({"frameType": 2, "name": "경악의 중심부", "typeLine": "합금 석궁", "baseType": "합금 석궁", "icon": "a"}),
            json!({"frameType": 1, "name": "", "typeLine": "건강한 루비 반지", "baseType": "루비 반지", "icon": "b"}),
            json!({"frameType": 3, "name": "[X|이름]", "typeLine": "루비 반지", "baseType": "루비 반지", "icon": "c"}),
            json!({"frameType": 0, "typeLine": "그림 없음"}),
        ];
        let all: Vec<_> = pictures(&items).collect();
        let expected = [("합금 석궁", "a"), ("루비 반지", "b"), ("이름", "c")];
        assert_eq!(all, expected.map(|(name, at)| (name.to_owned(), at)));
    }
}
