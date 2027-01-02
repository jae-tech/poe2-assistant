//! The search for items like one item, in the form the official trade site
//! takes in its address. Nothing is sent from here: the player's own window
//! opens the page.

use crate::tablets;
use data_catalog::{Catalog, flasks};
use domain::{Item, ItemClass, Locale, ModOrigin, Rarity};
use serde_json::{Value, json};
use std::collections::BTreeMap;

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
        ("life_on_hit", true) => "explicit.stat_821021828",
        ("life_on_hit", false) => "explicit.stat_2797971005",
        ("life_pct", _) => "explicit.stat_983749596",
        ("mana_pct", _) => "explicit.stat_2748665614",
        ("extra_fire", _) => "explicit.stat_3015669065",
        ("extra_cold", _) => "explicit.stat_2505884597",
        ("extra_lightning", _) => "explicit.stat_3278136794",
        ("bow_damage", _) => "explicit.stat_1241625305",
        ("extra_arrow", _) => "explicit.stat_2463230181",
        ("max_fire_resistance", _) => "explicit.stat_4095671657",
        ("max_cold_resistance", _) => "explicit.stat_3676141501",
        ("max_lightning_resistance", _) => "explicit.stat_1011760251",
        ("max_chaos_resistance", _) => "explicit.stat_1301765461",
        ("max_elemental_resistances", _) => "explicit.stat_1978899297",
        ("max_all_resistances", _) => "explicit.stat_569299859",
        ("deflection", _) => "explicit.stat_3033371881",
        ("charm_effect_duration", _) => "explicit.stat_1389754388",
        ("belt_flask_charges_per_second", _) => "explicit.stat_731781020",
        ("belt_life_flask_speed", _) => "explicit.stat_51994685",
        ("belt_mana_flask_speed", _) => "explicit.stat_1412217137",
        ("belt_flask_charges_gained", _) => "explicit.stat_1836676211",
        ("belt_charm_charges_gained", _) => "explicit.stat_3585532255",
        ("belt_life_flask_recovery", _) => "explicit.stat_821241191",
        ("belt_mana_flask_recovery", _) => "explicit.stat_2222186378",
        ("armour_to_elemental", _) => "explicit.stat_3362812763",
        ("life_recoup", _) => "explicit.stat_1444556985",
        ("mana_recoup", _) => "explicit.stat_472520716",
        ("energy_shield_recharge", _) => "explicit.stat_2339757871",
        ("max_energy_shield_pct", _) => "explicit.stat_2482852589",
        ("physical_thorns", _) => "explicit.stat_2881298780",
        ("thorns_pct", _) => "explicit.stat_1315743832",
        ("grenade_projectiles", _) => "explicit.stat_1980802737",
        ("grenade_cooldown", _) => "explicit.stat_1544773869",
        ("extra_fissure", _) => "explicit.stat_2544540062",
        ("aftershock_chance", _) => "explicit.stat_2045949233",
        ("armour_break", _) => "explicit.stat_1776411443",
        ("pierce_chance", _) => "explicit.stat_2321178454",
        ("extra_endurance_charge", _) => "explicit.stat_1228682002",
        ("extra_frenzy_charge", _) => "explicit.stat_2916861134",
        ("extra_power_charge", _) => "explicit.stat_3537994888",
        ("curse_magnitude", _) => "explicit.stat_2353576063",
        ("damaging_ailment_magnitude", _) => "explicit.stat_1381474422",
        ("decay", _) => "explicit.stat_3659499601",
        ("wither_magnitude", _) => "explicit.stat_3973629633",
        ("shapeshift_bonus", _) => "explicit.stat_1745542449",
        ("exposure_effect", _) => "explicit.stat_2074866941",
        ("trap_level", _) => "explicit.stat_239953100",
        ("trap_limit", _) => "explicit.stat_1010044143",
        ("trap_cooldown", _) => "explicit.stat_3417757416",
        ("flammability", _) => "explicit.stat_2968503605",
        ("shock_chance", _) => "explicit.stat_293638271",
        ("max_infusions", _) => "explicit.stat_4097212302",
        ("max_rage", _) => "explicit.stat_1181501418",
        ("minion_life", _) => "explicit.stat_770672621",
        ("presence_area", _) => "explicit.stat_101878827",
        ("spell_projectile_chance", _) => "explicit.stat_2910761524",
        ("allies_physical_flat", _) => "explicit.stat_1574590649",
        ("allies_fire_flat", _) => "explicit.stat_849987426",
        ("allies_cold_flat", _) => "explicit.stat_2347036682",
        ("allies_lightning_flat", _) => "explicit.stat_2854751904",
        ("allies_damage", _) => "explicit.stat_1798257884",
        ("allies_elemental_resistances", _) => "explicit.stat_3850614073",
        ("allies_critical_damage", _) => "explicit.stat_3057012405",
        ("allies_critical_chance", _) => "explicit.stat_1250712710",
        ("allies_attack_speed", _) => "explicit.stat_1998951374",
        ("allies_cast_speed", _) => "explicit.stat_289128254",
        ("allies_life_regeneration", _) => "explicit.stat_4010677958",
        ("extra_arrows", _) => "explicit.stat_3885405204",
        ("damage_pct", _) => "explicit.stat_2154246560",
        ("terrain_chain", _) => "explicit.stat_4081947835",
        ("fire_penetration", _) => "explicit.stat_2653955271",
        ("cold_penetration", _) => "explicit.stat_3417711605",
        ("lightning_penetration", _) => "explicit.stat_818778753",
        ("all_skill_level", _) => "explicit.stat_4283407333",
        ("skill_speed", _) => "explicit.stat_970213192",
        ("life_regeneration_pct", _) => "explicit.stat_44972811",
        ("max_block", _) => "explicit.stat_480796730",
        ("max_endurance_charges", _) => "explicit.stat_1515657623",
        ("max_frenzy_charges", _) => "explicit.stat_4078695",
        ("max_power_charges", _) => "explicit.stat_227523295",
        ("strength_dexterity", _) => "explicit.stat_538848803",
        ("strength_intelligence", _) => "explicit.stat_1535626285",
        ("dexterity_intelligence", _) => "explicit.stat_2300185227",
        ("stun_threshold_pct", _) => "explicit.stat_680068163",
        ("freeze_threshold_pct", _) => "explicit.stat_3780644166",
        ("gold_found", _) => "explicit.stat_3175163625",
        _ => return None,
    })
}

/// One wording, but the site keeps one for each kind of caster item.
fn spell_more(class: ItemClass) -> Option<&'static str> {
    Some(match class {
        ItemClass::Focus => "explicit.stat_3217704906",
        ItemClass::Staff => "explicit.stat_2886964002",
        ItemClass::Wand => "explicit.stat_586295982",
        _ => return None,
    })
}

/// Any mix of fire, cold and lightning is as good as another when searching.
const ELEMENTAL_RESISTANCE: &str = "pseudo.pseudo_total_elemental_resistance";

const CHAOS_RESISTANCE: &str = "pseudo.pseudo_total_chaos_resistance";

/// What a line counts as, and how often its number counts.
fn wanted(stat: &str, class: ItemClass) -> Vec<(&'static str, f64)> {
    match stat {
        "fire_resistance" | "cold_resistance" | "lightning_resistance" => {
            vec![(ELEMENTAL_RESISTANCE, 1.0)]
        }
        "all_elemental_resistances" => vec![(ELEMENTAL_RESISTANCE, 3.0)],
        "fire_cold_resistance" | "fire_lightning_resistance" | "cold_lightning_resistance" => {
            vec![(ELEMENTAL_RESISTANCE, 2.0)]
        }
        "chaos_resistance" => vec![(CHAOS_RESISTANCE, 1.0)],
        "fire_chaos_resistance" | "cold_chaos_resistance" | "lightning_chaos_resistance" => {
            vec![(ELEMENTAL_RESISTANCE, 1.0), (CHAOS_RESISTANCE, 1.0)]
        }
        "spell_more" => spell_more(class).map(|id| (id, 1.0)).into_iter().collect(),
        _ => {
            let id = stat_id(stat, class.is_weapon());
            id.map(|id| (id, 1.0)).into_iter().collect()
        }
    }
}

/// One step less of these is another item at another price, so they are
/// searched with what the item has and may not be missing.
fn is_exact(stat: &str) -> bool {
    stat.ends_with("_level")
        || stat.starts_with("max_") && !stat.ends_with("_pct")
        || matches!(
            stat,
            "movement_speed" | "extra_arrow" | "extra_arrows" | "grenade_projectiles"
        )
}

/// Too little for any build to pay for it.
const UNWANTED: f64 = 0.3;

/// The most that any build wants it.
fn weight(stat: &str) -> f64 {
    let rules = &Catalog::embedded().rules;
    let builds = rules.build_types.iter();
    builds
        .map(|b| rules.weight(Some(b), stat))
        .fold(0.0, f64::max)
}

/// How much like the item the listings have to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Likeness {
    Close,
    /// For when there is nothing close: lower numbers, and half of them do.
    Loose,
}

impl Likeness {
    /// Similar means at least this much of each number.
    fn share(self) -> f64 {
        match self {
            Likeness::Close => 0.8,
            Likeness::Loose => 0.65,
        }
    }

    /// Asking for every line would seldom find anything.
    fn needed(self, lines: usize) -> usize {
        match self {
            Likeness::Close if lines < 3 => lines,
            Likeness::Close => lines - lines / 3,
            Likeness::Loose => lines.div_ceil(2),
        }
    }
}

/// Rounded down, with one decimal where a whole number would lose too much.
fn at_least(value: f64, share: f64) -> f64 {
    let least = value * share;
    if least >= 10.0 || (value.fract() == 0.0 && value < 10.0) {
        least.floor().max(1.0)
    } else {
        (least * 10.0).floor() / 10.0
    }
}

/// What the item is searched by: the lines that must match, and the others.
#[derive(Default)]
struct Lines {
    exact: Vec<Value>,
    others: Vec<Value>,
}

/// A number that an item is bought for, by the site's id.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Feature {
    pub id: &'static str,
    pub value: f64,
    /// One step less of it is another item.
    pub exact: bool,
    pub weight: f64,
}

/// Everything about the item that makes its price, as far as it is known.
pub(crate) fn features(item: &Item) -> Vec<Feature> {
    let printed = numbers(item).map(|(id, value)| Feature {
        id,
        value,
        exact: false,
        weight: 1.0,
    });
    printed.chain(rolled(item)).collect()
}

fn rolled(item: &Item) -> Vec<Feature> {
    let equipment = item.class != ItemClass::Jewel && !item.class.is_flask();
    let jewel = |stat: &str| {
        let using = Catalog::embedded().on_jewel(stat);
        let using = using.filter(|_| item.class == ItemClass::Jewel)?;
        Some(vec![(using.trade.as_deref()?, 1.0)])
    };
    let mut sums: BTreeMap<&str, Feature> = BTreeMap::new();
    for of in &item.mods {
        // The site's sums count what the base brings along.
        let implicit = of.origin == ModOrigin::Implicit;
        if !implicit && !of.is_explicit() {
            continue;
        }
        for line in &of.lines {
            // A flask's printed numbers cannot be searched for.
            if line.local && !item.class.is_flask() || line.values.is_empty() {
                continue;
            }
            // The site knows these by another id than the same line on its own.
            if line.per_passive.is_some() {
                continue;
            }
            let Some(stat) = line.stat.as_deref() else {
                continue;
            };
            // "Adds 3 to 7" is searched by its average.
            let value: f64 = line.values.iter().map(|v| v.value).sum();
            let value = value / line.values.len() as f64;
            for (id, times) in jewel(stat).unwrap_or_else(|| wanted(stat, item.class)) {
                if implicit && !id.starts_with("pseudo.") {
                    continue;
                }
                let sum = sums.entry(id).or_insert(Feature {
                    id,
                    value: 0.0,
                    exact: false,
                    weight: 0.0,
                });
                sum.value += value * times;
                sum.exact |= equipment && is_exact(stat);
                let weight = if equipment { weight(stat) } else { 1.0 };
                sum.weight = sum.weight.max(weight);
            }
        }
    }
    let mut out: Vec<_> = sums.into_values().filter(|s| s.value > 0.0).collect();
    // What nobody pays for only hides the items that cost the same.
    let wanted = |s: &Feature| s.weight >= UNWANTED;
    if out.iter().filter(|s| wanted(s)).count() >= 2 {
        out.retain(wanted);
    }
    out
}

fn lines(item: &Item, likeness: Likeness) -> Lines {
    let mut out = Lines::default();
    for sum in rolled(item) {
        let (list, share) = match sum.exact {
            true => (&mut out.exact, 1.0),
            false => (&mut out.others, likeness.share()),
        };
        list.push(json!({"id": sum.id, "value": {"min": at_least(sum.value, share)}}));
    }
    out
}

/// A weapon that does nearly all its damage in one way is bought for that.
const ONE_KIND: f64 = 0.7;

fn damage(item: &Item) -> Option<(&'static str, f64)> {
    let p = &item.properties;
    let dps = (p.weapon_dps()).filter(|d| *d > 0.0 && item.class.is_attack_weapon())?;
    let of = |part: Option<f64>| part.filter(|d| *d >= dps * ONE_KIND);
    let kinds = [
        ("pdps", of(p.physical_dps())),
        ("edps", of(p.elemental_dps())),
    ];
    let kind = kinds.into_iter().find_map(|(key, d)| Some((key, d?)));
    Some(kind.unwrap_or(("dps", dps)))
}

/// The numbers printed on the item, which contain its local modifiers.
fn numbers(item: &Item) -> impl Iterator<Item = (&'static str, f64)> {
    let p = &item.properties;
    let (key, dps) = damage(item).unzip();
    [
        (key.unwrap_or("dps"), dps),
        ("ar", p.armour),
        ("ev", p.evasion),
        ("es", p.energy_shield),
        ("spirit", p.spirit),
    ]
    .into_iter()
    .filter_map(|(key, value)| Some((key, value.filter(|v| *v > 0.0)?)))
}

fn printed(item: &Item, likeness: Likeness) -> serde_json::Map<String, Value> {
    let least = |value| json!({"min": at_least(value, likeness.share())});
    numbers(item)
        .map(|(key, value)| (key.to_owned(), least(value)))
        .collect()
}

fn groups(lines: Lines, likeness: Likeness) -> Value {
    let Lines { exact, others } = lines;
    let (n, needed) = (others.len(), likeness.needed(others.len()));
    let mut out = Vec::new();
    if !exact.is_empty() {
        out.push(json!({"type": "and", "filters": exact}));
    }
    if needed < n {
        out.push(json!({"type": "count", "value": {"min": needed}, "filters": others}));
    } else if n > 0 || out.is_empty() {
        out.push(json!({"type": "and", "filters": others}));
    }
    json!(out)
}

/// Uniques and materials are searched by name, equipment by its class and
/// what it rolled. The base and the exact rolls hardly change a price.
pub fn similar(item: &Item, likeness: Likeness) -> Value {
    let mut query = json!({"status": {"option": "available"}});
    if let Some(base) = tablets::base(item) {
        query["type"] = json!(base);
        let others = tablets::mods(item).into_iter().map(|(id, n)| match n {
            Some(n) if n > 0.0 => {
                json!({"id": id, "value": {"min": at_least(n, likeness.share())}})
            }
            _ => json!({"id": id}),
        });
        let lines = Lines {
            exact: Vec::new(),
            others: others.collect(),
        };
        query["stats"] = groups(lines, likeness);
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
            query["stats"] = groups(lines(item, likeness), likeness);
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
            let printed = printed(item, likeness);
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
        similar(&item_parser::parse(raw).unwrap(), Likeness::Close)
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
        assert!(numbers["pdps"]["min"].as_f64().unwrap() > 60.0);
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

    /// A caster item is paid for its levels, a pair of boots for its speed.
    #[test]
    fn levels_and_speed_are_searched_as_they_are() {
        let boots = |likeness| {
            let text = "Item Class: Boots\nRarity: Rare\nA\nB\n--------\nItem Level: 80\n--------\n30% increased Movement Speed\n+100 to maximum Life\n+40% to Fire Resistance\n+20% to Chaos Resistance\n";
            similar(&item_parser::parse(text).unwrap(), likeness)["stats"].clone()
        };
        let speed = json!({"type": "and", "filters": [
            {"id": "explicit.stat_2250533757", "value": {"min": 30.0}},
        ]});
        let close = boots(Likeness::Close);
        assert_eq!(close[0], speed);
        assert_eq!(close[1]["value"]["min"], 2);
        assert_eq!(close[1]["filters"][0]["value"]["min"], 80.0);
        let loose = boots(Likeness::Loose);
        assert_eq!(loose[0], speed);
        assert_eq!(loose[1]["value"]["min"], 2);
        assert_eq!(loose[1]["filters"][0]["value"]["min"], 65.0);
    }

    #[test]
    fn what_no_build_wants_is_not_searched_for() {
        let q = ring("+50 to maximum Life\n+20% to Fire Resistance\nGain 20 Mana per Enemy Killed");
        assert!(!q.to_string().contains("1368271171"), "{q}");
        // Alone it is all there is to search for.
        let q = ring("Gain 20 Mana per Enemy Killed");
        assert!(q.to_string().contains("1368271171"), "{q}");
    }

    #[test]
    fn the_resistance_of_the_base_counts_too() {
        let q = search(
            "아이템 종류: 반지\n아이템 희귀도: 희귀\n시험\n루비 반지\n--------\n아이템 레벨: 80\n--------\n{ 고정 속성 부여 }\n화염 저항 +20%\n--------\n{ 접미어 속성 부여 \"a\" }\n냉기 저항 +30%",
        );
        let least = &q["stats"][0]["filters"][0]["value"]["min"];
        assert_eq!(*least, json!(40.0));
    }

    #[test]
    fn a_weapon_of_one_kind_of_damage_is_searched_by_that() {
        let weapon = |lines: &str| {
            let q = search(&format!(
                "Item Class: Bows\nRarity: Rare\nA\nB\n--------\n{lines}Attacks per Second: 1.00\n--------\nItem Level: 80\n"
            ));
            q["filters"]["equipment_filters"]["filters"].clone()
        };
        let physical = "Physical Damage: 100-300\n";
        assert_eq!(weapon(physical), json!({"pdps": {"min": 160.0}}));
        let mixed = format!("{physical}Lightning Damage: 1-399\n");
        assert_eq!(weapon(&mixed), json!({"dps": {"min": 320.0}}));
    }

    #[test]
    fn small_numbers_are_not_rounded_away() {
        assert_eq!(at_least(1.0, 0.8), 1.0);
        assert_eq!(at_least(4.7, 0.8), 3.7);
        assert_eq!(at_least(17.0, 0.8), 13.0);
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
            let casters = [ItemClass::Focus, ItemClass::Staff, ItemClass::Wand];
            let casters = casters.map(|c| spell_more(c).filter(|_| stat.id == "spell_more"));
            for id in ids.into_iter().chain(casters).flatten() {
                let quoted = format!("\"{id}\"");
                let known = entries.iter().any(|(ids, wordings)| {
                    ids.contains(&quoted) && stat.ko.iter().any(|k| wordings.contains(k))
                });
                assert!(known, "{} {id}", stat.id);
                checked += 1;
            }
        }
        assert!(checked > 100, "{checked}");
        assert!(list.contains(ELEMENTAL_RESISTANCE) && list.contains(CHAOS_RESISTANCE));
    }
}
