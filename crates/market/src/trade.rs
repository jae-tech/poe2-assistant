//! The search for items like one item, in the form the official trade site
//! takes in its address. Nothing is sent from here: the player's own window
//! opens the page.

use crate::tablets;
use data_catalog::{Catalog, flasks};
use domain::{Item, ItemClass, Locale, Rarity};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Similar means at least this much of each number.
const SHARE: f64 = 0.8;

fn category(class: ItemClass) -> Option<&'static str> {
    use ItemClass::*;
    Some(match class {
        Ring => "accessory.ring",
        Amulet => "accessory.amulet",
        Belt => "accessory.belt",
        Helmet => "armour.helmet",
        BodyArmour => "armour.chest",
        Gloves => "armour.gloves",
        Boots => "armour.boots",
        Shield => "armour.shield",
        Buckler => "armour.buckler",
        Focus => "armour.focus",
        Quiver => "armour.quiver",
        Bow => "weapon.bow",
        Crossbow => "weapon.crossbow",
        OneHandMace => "weapon.onemace",
        TwoHandMace => "weapon.twomace",
        OneHandSword => "weapon.onesword",
        TwoHandSword => "weapon.twosword",
        OneHandAxe => "weapon.oneaxe",
        TwoHandAxe => "weapon.twoaxe",
        Quarterstaff => "weapon.warstaff",
        Spear => "weapon.spear",
        Flail => "weapon.flail",
        Dagger => "weapon.dagger",
        Claw => "weapon.claw",
        Talisman => "weapon.talisman",
        Trap => "weapon.trap",
        Wand => "weapon.wand",
        Staff => "weapon.staff",
        Sceptre => "weapon.sceptre",
        LifeFlask | ManaFlask => "flask",
        Charm => "flask.charm",
        Jewel => "jewel",
        Other => return None,
    })
}

/// The trade site's id for a stat of the catalog. Weapons have their own
/// version of some. What the printed numbers already contain, and what nobody
/// searches for, is left out. The ids come from the word list of Exiled
/// Exchange 2 that `engine/build.sh` fetches; a test compares them.
fn stat_id(stat: &str, weapon: bool) -> Option<&'static str> {
    Some(match (stat, weapon) {
        ("accuracy", true) => "explicit.stat_691932474",
        ("critical_damage", true) => "explicit.stat_2694482655",
        ("life_leech", true) => "explicit.stat_55876295",
        ("mana_leech", true) => "explicit.stat_669069897",
        ("stun_buildup", true) => "explicit.stat_791928121",
        ("accuracy", false) => "explicit.stat_803737631",
        ("critical_damage", false) => "explicit.stat_3556824919",
        ("life_leech", false) => "explicit.stat_2557965901",
        ("mana_leech", false) => "explicit.stat_707457662",
        ("stun_buildup", false) => "explicit.stat_239367161",
        ("life", _) => "explicit.stat_3299347043",
        ("mana", _) => "explicit.stat_1050105434",
        ("energy_shield", _) => "explicit.stat_3489782002",
        ("armour", _) => "explicit.stat_809229260",
        ("evasion", _) => "explicit.stat_2144192055",
        ("spirit", _) => "explicit.stat_3981240776",
        ("armour_pct", _) => "explicit.stat_2866361420",
        ("evasion_pct", _) => "explicit.stat_2106365538",
        ("chaos_resistance", _) => "explicit.stat_2923486259",
        ("strength", _) => "explicit.stat_4080418644",
        ("dexterity", _) => "explicit.stat_3261801346",
        ("intelligence", _) => "explicit.stat_328541901",
        ("all_attributes", _) => "explicit.stat_1379411836",
        ("movement_speed", _) => "explicit.stat_2250533757",
        ("life_regeneration", _) => "explicit.stat_3325883026",
        ("mana_regeneration", _) => "explicit.stat_789117908",
        ("life_on_kill", _) => "explicit.stat_3695891184",
        ("mana_on_kill", _) => "explicit.stat_1368271171",
        ("accuracy_pct", _) => "explicit.stat_624954515",
        ("attack_physical_flat", _) => "explicit.stat_3032590688",
        ("attack_fire_flat", _) => "explicit.stat_1573130764",
        ("attack_cold_flat", _) => "explicit.stat_4067062424",
        ("attack_lightning_flat", _) => "explicit.stat_1754445556",
        ("fire_pct", _) => "explicit.stat_3962278098",
        ("cold_pct", _) => "explicit.stat_3291658075",
        ("lightning_pct", _) => "explicit.stat_2231156303",
        ("chaos_pct", _) => "explicit.stat_736967255",
        ("attack_elemental_pct", _) => "explicit.stat_387439868",
        ("spell_pct", _) => "explicit.stat_2974417149",
        ("attack_speed", _) => "explicit.stat_681332047",
        ("cast_speed", _) => "explicit.stat_2891184298",
        ("critical_chance_pct", _) => "explicit.stat_587431675",
        ("attack_critical_chance", _) => "explicit.stat_2194114101",
        ("attack_critical_damage", _) => "explicit.stat_3714003708",
        ("spell_critical_chance", _) => "explicit.stat_737908626",
        ("spell_critical_damage", _) => "explicit.stat_274716455",
        ("melee_level", _) => "explicit.stat_9187492",
        ("projectile_level", _) => "explicit.stat_1202301673",
        ("spell_level", _) => "explicit.stat_124131830",
        ("minion_level", _) => "explicit.stat_2162097452",
        ("fire_spell_level", _) => "explicit.stat_591105508",
        ("cold_spell_level", _) => "explicit.stat_2254480358",
        ("lightning_spell_level", _) => "explicit.stat_1545858329",
        ("chaos_spell_level", _) => "explicit.stat_4226189338",
        ("physical_spell_level", _) => "explicit.stat_1600707273",
        ("minion_damage", _) => "explicit.stat_1589917703",
        ("freeze_buildup", _) => "explicit.stat_473429811",
        ("stun_threshold", _) => "explicit.stat_915769802",
        ("projectile_speed", _) => "explicit.stat_3759663284",
        ("flask_recovery_pct", _) => "explicit.stat_700317374",
        ("flask_recovery_speed", _) => "explicit.stat_173226756",
        ("flask_max_charges", _) => "explicit.stat_1366840608",
        ("flask_charges_gained", _) => "explicit.stat_3196823591",
        ("flask_charges_per_second", _) => "explicit.stat_1873752457",
        ("flask_charge_on_kill", _) => "explicit.stat_828533480",
        ("flask_low_life", _) => "explicit.stat_886931978",
        ("flask_low_mana", _) => "explicit.stat_3276224428",
        ("charm_life", _) => "explicit.stat_2365392475",
        ("charm_mana", _) => "explicit.stat_1120862500",
        ("charm_guard", _) => "explicit.stat_2676834156",
        ("item_rarity", _) => "explicit.stat_3917489142",
        _ => return None,
    })
}

/// Any mix of fire, cold and lightning is as good as another when searching.
const ELEMENTAL_RESISTANCE: &str = "pseudo.pseudo_total_elemental_resistance";

/// What a line counts as, and how often its number counts.
fn wanted(stat: &str, weapon: bool) -> Option<(&'static str, f64)> {
    match stat {
        "fire_resistance" | "cold_resistance" | "lightning_resistance" => {
            Some((ELEMENTAL_RESISTANCE, 1.0))
        }
        "all_elemental_resistances" => Some((ELEMENTAL_RESISTANCE, 3.0)),
        _ => Some((stat_id(stat, weapon)?, 1.0)),
    }
}

/// Rounded down, with one decimal where a whole number would lose too much.
fn at_least(value: f64) -> f64 {
    let least = value * SHARE;
    if least >= 10.0 || (value.fract() == 0.0 && value < 10.0) {
        least.floor().max(1.0)
    } else {
        (least * 10.0).floor() / 10.0
    }
}

fn stats(item: &Item) -> Vec<Value> {
    let weapon = item.class.is_weapon();
    let jewel = |stat: &str| {
        let using = Catalog::embedded().on_jewel(stat);
        let using = using.filter(|_| item.class == ItemClass::Jewel)?;
        Some((using.trade.as_deref()?, 1.0))
    };
    let mut sums: BTreeMap<&str, f64> = BTreeMap::new();
    for line in item.explicit_mods().flat_map(|m| &m.lines) {
        // A flask's printed numbers cannot be searched for.
        if line.local && !item.class.is_flask() || line.values.is_empty() {
            continue;
        }
        // The site knows these by another id than the same line on its own.
        if line.per_passive.is_some() {
            continue;
        }
        let id = line.stat.as_deref();
        let Some((id, times)) = id.and_then(|s| jewel(s).or_else(|| wanted(s, weapon))) else {
            continue;
        };
        // "Adds 3 to 7" is searched by its average.
        let sum: f64 = line.values.iter().map(|v| v.value).sum();
        *sums.entry(id).or_default() += sum / line.values.len() as f64 * times;
    }
    sums.into_iter()
        .filter(|(_, v)| *v > 0.0)
        .map(|(id, v)| json!({"id": id, "value": {"min": at_least(v)}}))
        .collect()
}

/// The numbers printed on the item, which contain its local modifiers.
fn printed(item: &Item) -> serde_json::Map<String, Value> {
    let p = &item.properties;
    let dps = p.weapon_dps().filter(|_| item.class.is_attack_weapon());
    [
        ("dps", dps),
        ("ar", p.armour),
        ("ev", p.evasion),
        ("es", p.energy_shield),
        ("spirit", p.spirit),
    ]
    .into_iter()
    .filter_map(|(key, value)| Some((key, value.filter(|v| *v > 0.0)?)))
    .map(|(key, value)| (key.to_owned(), json!({"min": at_least(value)})))
    .collect()
}

fn wanted_stats(filters: Vec<Value>) -> Value {
    let n = filters.len();
    if n < 3 {
        json!([{"type": "and", "filters": filters}])
    } else {
        // Asking for every line would seldom find anything.
        json!([{"type": "count", "value": {"min": n - n / 3}, "filters": filters}])
    }
}

/// Uniques and materials are searched by name, equipment by its class and
/// what it rolled. The base and the exact rolls hardly change a price.
pub fn similar(item: &Item) -> Value {
    let mut query = json!({"status": {"option": "available"}});
    if let Some(base) = tablets::base(item) {
        query["type"] = json!(base);
        query["stats"] = wanted_stats(
            tablets::mods(item)
                .into_iter()
                .map(|(id, number)| match number {
                    Some(n) if n > 0.0 => json!({"id": id, "value": {"min": at_least(n)}}),
                    _ => json!({"id": id}),
                })
                .collect(),
        );
        query["filters"] =
            json!({"type_filters": {"filters": {"rarity": {"option": "nonunique"}}}});
        return query;
    }
    match category(item.class).filter(|_| item.rarity != Rarity::Unique) {
        None => {
            query["type"] = json!(item.base);
            if let Some(name) = item.name.as_ref().filter(|_| item.rarity == Rarity::Unique) {
                query["name"] = json!(name);
            }
            query["stats"] = json!([{"type": "and", "filters": []}]);
        }
        Some(category) => {
            query["stats"] = wanted_stats(stats(item));
            query["filters"] = json!({
                "type_filters": {"filters": {
                    "category": {"option": category},
                    "rarity": {"option": "nonunique"},
                }},
            });
            // For these the kind matters most.
            if let Some(base) = flasks::base(item) {
                query["type"] = json!(match item.locale {
                    Locale::Ko => base.ko,
                    Locale::En => base.en,
                });
            }
            let printed = printed(item);
            if !printed.is_empty() {
                query["filters"]["equipment_filters"] = json!({"filters": printed});
            }
        }
    }
    query
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(raw: &str) -> Value {
        similar(&item_parser::parse(raw).unwrap())
    }

    macro_rules! ko {
        ($name:literal) => {
            include_str!(concat!("../../item-parser/tests/fixtures/ko/", $name))
        };
    }

    fn ring(mods: &str) -> Value {
        search(&format!(
            "Item Class: Rings\nRarity: Rare\nCoil\nSapphire Ring\n--------\nItem Level: 80\n--------\n{mods}\n"
        ))
    }

    #[test]
    fn a_unique_is_searched_by_name() {
        let q = search(ko!("ring_unique_polcirkeln.txt"));
        let item = item_parser::parse(ko!("ring_unique_polcirkeln.txt")).unwrap();
        assert_eq!(q["name"], json!(item.name.unwrap()));
        assert_eq!(q["type"], json!(item.base));
        assert_eq!(q["filters"], Value::Null);
    }

    #[test]
    fn resistances_are_searched_as_one_sum() {
        let q = ring(
            "+20% to Fire Resistance\n+30% to Cold Resistance\n+10% to all Elemental Resistances\n+50 to maximum Life",
        );
        assert_eq!(
            q["stats"],
            json!([{"type": "and", "filters": [
                {"id": "explicit.stat_3299347043", "value": {"min": 40.0}},
                {"id": ELEMENTAL_RESISTANCE, "value": {"min": 64.0}},
            ]}])
        );
        let filters = &q["filters"]["type_filters"]["filters"];
        assert_eq!(filters["category"]["option"], "accessory.ring");
    }

    #[test]
    fn many_modifiers_need_not_all_match() {
        let q = ring(
            "+50 to maximum Life\n+40 to maximum Mana\n+20 to Strength\n+20 to Dexterity\n+20 to Intelligence",
        );
        assert_eq!(q["stats"][0]["type"], "count");
        assert_eq!(q["stats"][0]["value"]["min"], 4);
        assert_eq!(q["stats"][0]["filters"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn weapons_and_armour_are_searched_by_their_printed_numbers() {
        let q = search(ko!("crossbow_rare_alloy.txt"));
        let numbers = &q["filters"]["equipment_filters"]["filters"];
        assert!(numbers["dps"]["min"].as_f64().unwrap() > 60.0);
        // The increased physical damage is already in the damage per second.
        let searched = q["stats"].to_string();
        assert!(!searched.contains("1509134228") && !searched.contains("3336890334"));
        let q = search(ko!("body_rare_evasion.txt"));
        assert_eq!(
            q["filters"]["equipment_filters"]["filters"],
            json!({"ev": {"min": 185.0}})
        );
        assert!(!q["stats"].to_string().contains("2144192055"));
    }

    #[test]
    fn a_flask_is_searched_by_its_kind_and_modifiers() {
        let q = search(
            "아이템 종류: 생명력 플라스크\n아이템 희귀도: 마법\n농축된 극한의 생명력 플라스크\n--------\n3초 동안 1,564 생명력 회복\n--------\n{ 접두어 속성 부여 \"농축된\" }\n회복량 70(66-70)% 증가",
        );
        assert_eq!(q["type"], "극한의 생명력 플라스크");
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["category"]["option"],
            "flask"
        );
        assert_eq!(
            q["stats"][0]["filters"],
            json!([{"id": "explicit.stat_700317374", "value": {"min": 56.0}}])
        );
    }

    #[test]
    fn a_jewel_is_searched_by_its_modifiers() {
        let q = search(
            "아이템 종류: 주얼\n아이템 희귀도: 희귀\n시험용 정수\n루비\n--------\n철퇴 사용 시 피해 11% 증가\n공격 속도 4% 증가",
        );
        let filters = &q["filters"]["type_filters"]["filters"];
        assert_eq!(filters["category"]["option"], "jewel");
        assert_eq!(
            q["stats"][0]["filters"],
            json!([
                {"id": "explicit.stat_1181419800", "value": {"min": 8.8}},
                {"id": "explicit.stat_681332047", "value": {"min": 3.0}},
            ])
        );
    }

    #[test]
    fn a_tablet_is_searched_by_its_kind_and_modifiers() {
        let q = search(
            "아이템 종류: 서판\n아이템 희귀도: 마법\n시험용 의식 서판\n--------\n아이템 레벨: 80\n--------\n지도에서 발견하는 골드 20% 증가\n지도 내 의식 제단이 헌정품 무작위 변경 추가 1회 허용",
        );
        assert_eq!(q["type"], "의식 서판");
        assert_eq!(
            q["stats"],
            json!([{"type": "and", "filters": [
                {"id": "explicit.stat_1133965702", "value": {"min": 16.0}},
                {"id": "explicit.stat_120737942", "value": {"min": 1.0}},
            ]}])
        );
    }

    #[test]
    fn small_numbers_are_not_rounded_away() {
        assert_eq!(at_least(1.0), 1.0);
        assert_eq!(at_least(4.7), 3.7);
        assert_eq!(at_least(17.0), 13.0);
    }

    /// `cargo test -p market -- --ignored` after `engine/build.sh`.
    #[test]
    #[ignore = "needs engine/build.sh"]
    fn every_id_is_the_one_in_the_word_list() {
        let platform = if cfg!(windows) { "windows" } else { "linux" };
        let list = format!(
            "{}/../../target/engine/{platform}/words/stats.ndjson",
            env!("CARGO_MANIFEST_DIR")
        );
        let list = std::fs::read_to_string(list).unwrap();
        let entries: Vec<(String, Vec<String>)> = list
            .lines()
            .flat_map(|l| {
                let line: Value = serde_json::from_str(l).unwrap();
                match line["stats"].as_array() {
                    Some(several) => several.clone(),
                    None => vec![line],
                }
            })
            .map(|e| {
                let wordings = e["matchers"].as_array().unwrap().iter();
                let wordings = wordings.map(|m| m["string"].as_str().unwrap().trim().to_owned());
                (e["trade"]["ids"].to_string(), wordings.collect())
            })
            .collect();
        let mut checked = 0;
        for stat in Catalog::embedded().stats() {
            let jewel = Catalog::embedded().on_jewel(&stat.id);
            let jewel = jewel.and_then(|j| j.trade.as_deref());
            let ids = [stat_id(&stat.id, true), stat_id(&stat.id, false), jewel];
            for id in ids.into_iter().flatten() {
                let quoted = format!("\"{id}\"");
                let known = entries.iter().any(|(ids, wordings)| {
                    ids.contains(&quoted) && stat.ko.iter().any(|k| wordings.contains(k))
                });
                assert!(known, "{} {id}", stat.id);
                checked += 1;
            }
        }
        assert!(checked > 100, "{checked}");
        assert!(list.contains(ELEMENTAL_RESISTANCE));
    }
}
