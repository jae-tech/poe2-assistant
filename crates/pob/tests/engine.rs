//! Needs `engine/build.sh` to have run, so these only run when asked for:
//! `cargo test -p pob -- --ignored`

use build_file::BuildFile;
use domain::{EquipSlot, Item, Resistances};
use pob::{Calculator, Character, Enemy, EngineError, Loadout, Swap};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn calculator() -> Calculator {
    let platform = if cfg!(windows) { "windows" } else { "linux" };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    Calculator::new(root.join("target/engine").join(platform))
}

fn korean(name: &str) -> Item {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../item-parser/tests/fixtures/ko")
        .join(format!("{name}.txt"));
    item_parser::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn mace(name: &str, base: &str, mods: &str) -> Item {
    let text = format!(
        "아이템 종류: 양손 철퇴\n아이템 희귀도: 희귀\n{name}\n{base}\n--------\n아이템 레벨: 40\n--------\n{mods}\n"
    );
    item_parser::parse(&text).unwrap()
}

const GOOD: &str = "{ 접두어 속성 부여 \"가\" (등급: 5) }\n물리 피해 90(85-109)% 증가\n{ 접미어 속성 부여 \"나\" (등급: 5) }\n공격 속도 12(11-13)% 증가";
const BAD: &str = "{ 접미어 속성 부여 \"다\" (등급: 5) }\n힘 +5(5-8)";

fn build() -> serde_json::Value {
    BuildFile::parse(include_str!("../../build-file/tests/fixtures/small.build"))
        .unwrap()
        .at_level(40)
}

fn change(swap: &Swap, enemy: Enemy) -> f64 {
    let d = swap.damage.iter().find(|d| d.enemy == enemy).unwrap();
    d.after / d.before - 1.0
}

#[test]
#[ignore = "needs engine/build.sh"]
fn a_better_weapon_raises_the_damage_of_the_build() {
    let calculator = calculator();
    let build = build();
    let equipment = BTreeMap::from([
        (EquipSlot::MainHand, mace("가", "사원 대형 망치", BAD)),
        (EquipSlot::RingLeft, korean("ring_rare_ruby")),
    ]);
    let loadout = Loadout {
        level: 40,
        build: &build,
        equipment: &equipment,
    };
    assert_eq!(calculator.load(&loadout).unwrap().skills, ["Sunder"]);
    assert_eq!(calculator.words().unwrap().gem("Sunder"), "산산조각");

    let better = mace("나", "사원 대형 망치", GOOD);
    let swap = calculator
        .swap(&loadout, EquipSlot::MainHand, &better)
        .unwrap();
    assert!(change(&swap, Enemy::Normal) > 0.5, "{swap:?}");
    assert!(change(&swap, Enemy::Boss) > 0.5, "{swap:?}");
    assert!(swap.ignored.is_empty());

    let same = calculator
        .swap(
            &loadout,
            EquipSlot::MainHand,
            &equipment[&EquipSlot::MainHand],
        )
        .unwrap();
    assert!(change(&same, Enemy::Normal).abs() < 1e-9, "{same:?}");

    // What cannot be calculated is named in the words of the copied text.
    let unique = calculator
        .swap(
            &loadout,
            EquipSlot::RingLeft,
            &korean("ring_unique_polcirkeln"),
        )
        .unwrap();
    assert_eq!(
        unique.ignored,
        ["플레이어에게 명중되어 냉각된 적이 동결된 것처럼 산산이 조각남"]
    );
    assert!(unique.ignored_worn.is_empty());
}

#[test]
#[ignore = "needs engine/build.sh"]
fn every_copied_sample_is_read_quickly() {
    let calculator = calculator();
    let build = build();
    let equipment = BTreeMap::from([(EquipSlot::MainHand, mace("가", "사원 대형 망치", GOOD))]);
    let loadout = Loadout {
        level: 40,
        build: &build,
        equipment: &equipment,
    };
    let start = Instant::now();
    calculator.load(&loadout).unwrap();
    println!("start and load: {:?}", start.elapsed());
    let mut slowest = Duration::ZERO;
    for name in [
        "amulet_rare_jade",
        "body_rare_energy_shield",
        "body_rare_evasion",
        "crossbow_rare_alloy",
        "crossbow_rare_fractured",
        "gloves_rare_hybrid",
        "quiver_rare",
        "ring_rare_amethyst",
        "ring_rare_ruby",
        "ring_unique_blistering_bond",
        "ring_unique_polcirkeln",
        "staff_rare",
    ] {
        let item = korean(name);
        let start = Instant::now();
        let swap = calculator
            .swap(&loadout, item.class.slots()[0], &item)
            .unwrap();
        slowest = slowest.max(start.elapsed());
        assert_eq!(swap.damage.len(), 2, "{name}");
        let limit = usize::from(name.starts_with("ring_unique"));
        assert!(swap.ignored.len() <= limit, "{name}: {:?}", swap.ignored);
    }
    println!("slowest swap: {slowest:?}");
    assert!(slowest < Duration::from_secs(2), "{slowest:?}");
}

#[test]
#[ignore = "needs engine/build.sh"]
fn the_passives_of_a_build_have_names() {
    let calculator = calculator();
    let strength = calculator.passive("strength34");
    assert_eq!(strength.name, "Attribute");
    let small = calculator.passive("two_handed17");
    assert_eq!(small.name, "Two Handed Damage");
    assert!(small.near.is_some());
    assert_eq!(calculator.passive("no_such_id").name, "no_such_id");
}

#[test]
fn a_missing_engine_is_an_error_and_not_a_crash() {
    let calculator = Calculator::new(PathBuf::from("nowhere"));
    let build = build();
    let loadout = Loadout {
        level: 40,
        build: &build,
        equipment: &BTreeMap::new(),
    };
    assert_eq!(calculator.load(&loadout), Err(EngineError::Missing));
}

fn jewel(base: &str, mods: &str) -> Item {
    let text = format!(
        "아이템 종류: 주얼\n아이템 희귀도: 희귀\n시험용 정수\n{base}\n--------\n아이템 레벨: 80\n--------\n{mods}\n"
    );
    item_parser::parse(&text).unwrap()
}

#[test]
#[ignore = "needs engine/build.sh"]
fn a_jewel_counts_in_whatever_socket_it_is() {
    let calculator = calculator();
    let build = build();
    let mace = || (EquipSlot::MainHand, mace("가", "사원 대형 망치", GOOD));
    let swap = |equipment: &BTreeMap<EquipSlot, Item>, slot, item: &Item| {
        let loadout = Loadout {
            level: 40,
            build: &build,
            equipment,
        };
        calculator.swap(&loadout, slot, item).unwrap()
    };
    let good = jewel("루비", "철퇴 사용 시 피해 12% 증가\n공격 속도 4% 증가");
    let none = jewel("사파이어", "주문 피해 12% 증가");

    let bare = BTreeMap::from([mace()]);
    let gained = change(&swap(&bare, EquipSlot::Jewel1, &good), Enemy::Normal);
    assert!((0.03..0.25).contains(&gained), "{gained}");
    let nothing = swap(&bare, EquipSlot::Jewel1, &none);
    assert!(nothing.ignored.is_empty(), "{nothing:?}");
    assert!(change(&nothing, Enemy::Normal).abs() < 1e-9);

    let worn = BTreeMap::from([mace(), (EquipSlot::Jewel2, good.clone())]);
    // Beside the worn one it adds, in its place it changes nothing.
    assert!(change(&swap(&worn, EquipSlot::Jewel1, &good), Enemy::Normal) > 0.02);
    let same = swap(&worn, EquipSlot::Jewel2, &good);
    assert!(change(&same, Enemy::Normal).abs() < 1e-9);
    assert!(change(&swap(&worn, EquipSlot::Jewel2, &none), Enemy::Normal) < -0.02);
    // Another piece of equipment is compared with the jewel in place.
    let weapon = swap(&worn, EquipSlot::MainHand, &worn[&EquipSlot::MainHand]);
    assert!(change(&weapon, Enemy::Normal).abs() < 1e-9);
}

#[test]
#[ignore = "needs engine/build.sh"]
fn the_word_list_knows_where_pictures_are() {
    let words = calculator().words().unwrap();
    for name in [
        "ring_rare_ruby",
        "ring_unique_polcirkeln",
        "crossbow_rare_alloy",
    ] {
        let picture = words.picture(&korean(name)).unwrap();
        assert!(picture.starts_with("https://web.poecdn.com/"), "{picture}");
    }
}

#[test]
#[ignore = "needs engine/build.sh"]
fn resistances_add_up_and_the_build_comes_back() {
    let calculator = calculator();
    let build = build();
    let worn = BTreeMap::from([(EquipSlot::MainHand, mace("가", "사원 대형 망치", GOOD))]);
    let loadout = Loadout {
        level: 40,
        build: &build,
        equipment: &worn,
    };
    let slot = EquipSlot::MainHand;
    let better = mace("나", "사원 대형 망치", BAD);
    let before = calculator.swap(&loadout, slot, &better).unwrap();

    let ring = "아이템 종류: 반지\n아이템 희귀도: 희귀\n가\n루비 반지\n--------\n아이템 레벨: 40\n--------\n화염 저항 +25(20-30)% (implicit)\n--------\n{ 접미어 속성 부여 \"나\" (등급: 5) }\n모든 원소 저항 +7(5-8)%\n{ 접미어 속성 부여 \"다\" (등급: 5) }\n모르는 저항 3% 증가";
    let mut character = Character {
        level: 40,
        penalty: -30,
        rewards: Resistances {
            cold: 10,
            ..Resistances::default()
        },
        // +5% to Cold Resistance, far from the start of the tree.
        passives: ["shaman4".to_owned()].into(),
        equipment: BTreeMap::from([
            (EquipSlot::RingLeft, item_parser::parse(ring).unwrap()),
            (EquipSlot::Jewel1, jewel("루비", "카오스 저항 +5%")),
        ]),
    };
    let got = calculator.resistances(&character).unwrap();
    let expected = Resistances {
        fire: -30 + 25 + 7,
        cold: -30 + 10 + 5 + 7,
        lightning: -30 + 7,
        chaos: 5,
    };
    assert_eq!(got.resistances, expected);
    assert_eq!(got.ignored, ["모르는 저항 3% 증가"]);
    assert!(got.unknown_items.is_empty());

    // Nothing is cut off at the limit.
    character.rewards.fire = 100;
    let got = calculator.resistances(&character).unwrap();
    assert_eq!(got.resistances.fire, expected.fire + 100);

    assert_eq!(calculator.swap(&loadout, slot, &better).unwrap(), before);
    let other = mace("다", "사원 대형 망치", GOOD);
    let same = calculator.swap(&loadout, slot, &other).unwrap();
    assert!(change(&same, Enemy::Normal).abs() < 1e-9, "{same:?}");
}
