use best_mods::{BestMods, Pool, RankedMod, Situation, best};
use build_file::want;
use build_fit::SlotGuidance;
use data_catalog::Catalog;
use domain::{EquipSlot, Item, Profile, Resistances};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

fn guidance(wants: &[&str]) -> SlotGuidance {
    let wants = wants.iter().filter_map(|id| want(id));
    SlotGuidance {
        wants: wants
            .map(|w| {
                let stats = w.stats.iter().map(|s| (*s).to_owned()).collect();
                (w.label.to_owned(), stats)
            })
            .collect(),
        ..SlotGuidance::default()
    }
}

fn item(class: &str, base: &str, properties: &str, mods: &[&str]) -> Item {
    let mods: String = mods
        .iter()
        .map(|m| format!("{{ 접미어 속성 부여 \"가\" (등급: 5) }}\n{m}\n"))
        .collect();
    let text = format!(
        "아이템 종류: {class}\n아이템 희귀도: 희귀\n시험\n{base}\n--------\n{properties}\n--------\n아이템 레벨: 60\n--------\n{mods}"
    );
    item_parser::parse(&text).unwrap()
}

fn judge(
    slot: EquipSlot,
    worn: &Item,
    profile: &Profile,
    wants: &[&str],
    damage: impl FnMut(&Item) -> Option<Vec<f64>>,
) -> BestMods {
    let situation = Situation {
        slot,
        worn,
        item_level: 60,
        profile,
        guidance: &guidance(wants),
    };
    best(&situation, Pool::embedded(), Catalog::embedded(), damage)
}

fn place(list: &[RankedMod], line: &str) -> Option<usize> {
    list.iter().position(|m| m.lines[0].starts_with(line))
}

fn sum(item: &Item, stat: &str) -> f64 {
    let lines = item.explicit_mods().flat_map(|m| &m.lines);
    let lines = lines.filter(|l| l.stat.as_deref() == Some(stat));
    lines.map(|l| l.values[0].value).sum()
}

/// Physical damage and speed multiply each other; nothing else counts.
fn swings(item: &Item) -> Option<Vec<f64>> {
    let hit = 1.0 + sum(item, "physical_pct") / 100.0;
    Some(vec![hit * (1.0 + sum(item, "attack_speed") / 100.0)])
}

#[test]
fn the_set_takes_what_raises_the_damage_together() {
    let worn = item(
        "양손 철퇴",
        "사원 대형 망치",
        "공격 속도: 1.1",
        &["공격 속도 10% 증가"],
    );
    let found = judge(
        EquipSlot::MainHand,
        &worn,
        &Profile::named("가"),
        &["weaponDamage"],
        swings,
    );
    assert_eq!(place(&found.prefixes, "물리 피해"), Some(0));
    assert_eq!(place(&found.suffixes, "공격 속도"), Some(0));
    assert!(found.suffixes[0].worn);
    assert!((found.suffixes[0].damage.unwrap() - 0.24).abs() < 1e-9);
    // 144% and 49% more physical damage, 24% more speed.
    assert!((found.set_damage.unwrap() - (2.93 * 1.24 - 1.0)).abs() < 1e-9);
    assert!(found.set.len() <= 6);
}

#[test]
fn only_missing_resistance_counts() {
    let worn = item(
        "허리띠",
        "가죽 허리띠",
        "아이템 레벨: 60",
        &["화염 저항 +30%"],
    );
    let mut profile = Profile::named("가");
    // Taking the belt off leaves 60% fire, 100% cold and 20% lightning.
    profile.stats.fill(Resistances {
        fire: 90,
        cold: 100,
        lightning: 20,
        chaos: 0,
    });
    let wants = ["life", "elementalResistance"];
    let found = judge(EquipSlot::Belt, &worn, &profile, &wants, |_| None);
    let fire = place(&found.suffixes, "화염 저항").unwrap();
    let lightning = place(&found.suffixes, "번개 저항").unwrap();
    assert!(lightning < fire);
    assert_eq!(place(&found.suffixes, "냉기 저항"), None);
    assert_eq!(found.suffixes[lightning].place, Some(2));
    assert_eq!(found.set_damage, None);
    assert_eq!(found.prefixes[0].damage, None);
}

#[test]
fn a_set_fits_on_one_item() {
    let worn = item("반지", "루비 반지", "아이템 레벨: 60", &[]);
    let wants = ["life", "elementalResistance", "chaosResistance"];
    let found = judge(
        EquipSlot::RingLeft,
        &worn,
        &Profile::named("가"),
        &wants,
        |_| None,
    );
    let lines: HashSet<_> = found.set.iter().map(|m| &m.lines).collect();
    assert_eq!(lines.len(), found.set.len());
    let count = |list: &[RankedMod]| found.set.iter().filter(|m| list.contains(m)).count();
    // More suffixes would help, but there is no room for them.
    assert!(found.suffixes.len() > 3);
    assert_eq!(count(&found.suffixes), 3);
    // Without a damage calculation no other prefix does much for this build.
    assert_eq!(count(&found.prefixes), 1);
}

#[test]
#[ignore = "needs engine/build.sh"]
fn path_of_building_judges_a_whole_slot() {
    let platform = if cfg!(windows) { "windows" } else { "linux" };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/engine");
    let calculator = pob::Calculator::new(root.join(platform));
    let file = include_str!("../../build-file/tests/fixtures/small.build");
    let build = build_file::BuildFile::parse(file).unwrap().at_level(40);
    let mace = item("양손 철퇴", "사원 대형 망치", "공격 속도: 1.1", &["힘 +5"]);
    let equipment = BTreeMap::from([(EquipSlot::MainHand, mace.clone())]);
    let loadout = pob::Loadout {
        level: 40,
        build: &build,
        equipment: &equipment,
    };
    let found = judge(
        EquipSlot::MainHand,
        &mace,
        &Profile::named("가"),
        &["weaponDamage"],
        |item| {
            let swap = calculator.swap(&loadout, EquipSlot::MainHand, item);
            let damage = swap.expect("the swap is calculated").damage;
            Some(damage.iter().map(|d| d.after / d.before).collect())
        },
    );
    assert_eq!(place(&found.prefixes, "물리 피해"), Some(0));
    assert!(found.prefixes[0].damage.unwrap() > 0.5);
    assert!(found.set_damage.unwrap() > found.prefixes[0].damage.unwrap());
}
