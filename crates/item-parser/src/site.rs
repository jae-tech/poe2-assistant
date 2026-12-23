//! Equipment as the official site's character page has it, turned into the
//! text the game would copy, so that everything after it stays the same.

use crate::words::{Key, Words};
use domain::EquipSlot;
use serde_json::Value;

/// The slot and the text of one worn item. `None` for what the app has no
/// slot for: flasks, charms, skill gems and the second weapon set.
pub fn worn(item: &Value) -> Option<(EquipSlot, String)> {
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
    let words = Words::of(is_korean(item));
    let properties = list(&item["properties"]);
    let class = properties
        .iter()
        .filter(|p| list(&p["values"]).is_empty())
        .find_map(|p| {
            let (tag, text) = tagged(p["name"].as_str()?);
            words.class_label(&text).or_else(|| words.class_label(tag?))
        })
        .or_else(|| words.slot_label(slot))
        .unwrap_or("-");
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
    fn everything_else_is_left_out() {
        for id in ["Flask", "Weapon2", "Offhand2", "MainInventory"] {
            assert_eq!(
                worn(&json!({"inventoryId": id, "frameType": 0, "typeLine": "x"})),
                None
            );
        }
        for odd in [json!(null), json!([]), json!({"inventoryId": "Ring"})] {
            assert_eq!(worn(&odd), None);
        }
    }
}
