use best_mods::{Pool, Rollable, Side, with_mods};
use domain::{Item, ItemClass, ModOrigin};
use std::path::PathBuf;

fn worn(name: &str) -> Item {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../item-parser/tests/fixtures/ko")
        .join(format!("{name}.txt"));
    item_parser::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn item(class: &str, base: &str, properties: &str) -> Item {
    let text = format!(
        "아이템 종류: {class}\n아이템 희귀도: 희귀\n시험\n{base}\n--------\n{properties}\n--------\n아이템 레벨: 60\n"
    );
    item_parser::parse(&text).unwrap()
}

fn starting<'a>(all: &'a [Rollable], line: &str) -> Vec<&'a Rollable> {
    all.iter()
        .filter(|m| m.lines[0].starts_with(line))
        .collect()
}

#[test]
fn a_kind_of_modifier_is_listed_once_in_its_best_tier() {
    let mace = item("양손 철퇴", "사원 대형 망치", "공격 속도: 1.1");
    assert_eq!(mace.class, ItemClass::TwoHandMace);
    let at = |level| Pool::embedded().at(&mace, level);
    let speed = |level| {
        let all = at(level);
        let found = starting(&all, "공격 속도");
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].lines[0].clone()
    };
    assert_eq!(speed(37), "공격 속도 (17-19)% 증가");
    assert_eq!(speed(60), "공격 속도 (23-25)% 증가");
    // Not on a two-handed mace.
    assert!(starting(&at(80), "이동 속도").is_empty());
}

#[test]
fn an_armours_numbers_tell_what_it_rolls() {
    let helmet = item("투구", "녹슨 대투구", "방어도: 90");
    let all = Pool::embedded().at(&helmet, 60);
    assert!(!starting(&all, "방어도").is_empty());
    assert!(starting(&all, "회피").is_empty());
    let unknown = item("투구", "녹슨 대투구", "아이템 레벨: 60");
    assert!(Pool::embedded().at(&unknown, 60).is_empty());
}

#[test]
fn rolled_modifiers_replace_the_worn_ones() {
    let ring = worn("ring_rare_ruby");
    let all = Pool::embedded().at(&ring, 80);
    let life = starting(&all, "생명력 최대치")[0];
    assert_eq!(life.side, Side::Prefix);
    let new = with_mods(&ring, &[life]);
    let explicit: Vec<_> = new.explicit_mods().collect();
    assert_eq!(explicit.len(), 1);
    assert_eq!(explicit[0].lines[0].stat.as_deref(), Some("life"));
    let roll = &explicit[0].lines[0].values[0];
    assert!(roll.min.unwrap() < roll.value && roll.value < roll.max.unwrap());
    // The base's own line stays.
    assert!(new.mods.iter().any(|m| m.origin == ModOrigin::Implicit));
}

#[test]
fn the_dictionary_knows_nearly_every_line() {
    let classes = ["ring_rare_ruby", "amulet_rare_jade", "belt_rare_utility"];
    for name in classes {
        let item = worn(name);
        for m in Pool::embedded().at(&item, 82) {
            let rolled = with_mods(&item, &[&m]);
            let explicit = rolled.explicit_mods().next();
            let lines = &explicit.expect("the modifier is there").lines;
            assert_eq!(lines.len(), m.lines.len(), "{m:?}");
            for line in lines {
                assert!(line.stat.is_some(), "{name}: {}", line.raw);
            }
        }
    }
}
