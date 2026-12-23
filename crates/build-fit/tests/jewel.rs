use build_fit::*;
use data_catalog::Catalog;
use domain::*;
use std::collections::BTreeMap;

fn parse(text: &str) -> Item {
    item_parser::parse(text).unwrap()
}

fn jewel(name: &str, mods: &str) -> Item {
    parse(&format!(
        "아이템 종류: 주얼\n아이템 희귀도: 희귀\n{name}\n루비\n--------\n{mods}\n"
    ))
}

fn mace() -> Item {
    parse("아이템 종류: 양손 철퇴\n아이템 희귀도: 희귀\n가\n거대 대형 망치\n--------\n힘 +5\n")
}

fn wants(list: &[&[&str]]) -> SlotGuidance {
    let want = |stats: &&[&str]| {
        let stats = stats.iter().map(|s| (*s).to_owned()).collect();
        ("".to_owned(), stats)
    };
    SlotGuidance {
        wants: list.iter().map(want).collect(),
        ..SlotGuidance::default()
    }
}

/// Like a build file for a two-handed mace.
fn guide() -> Guide {
    Guide {
        build_name: "철퇴".into(),
        overall: overall(&[
            wants(&[&["physical_pct"], &["attack_speed"], &["melee_level"]]),
            wants(&[&["life"], &["fire_resistance"]]),
        ]),
        hand_notes: "희귀 양손 철퇴 우선".into(),
        skills: vec!["산산조각".into(), "재의 전령".into()],
        ..Guide::default()
    }
}

fn fit(new: &Item, worn: &Equipment, guide: &Guide) -> BuildFitResult {
    let profile = Profile::default();
    evaluate(new, Some(&profile), worn, Catalog::embedded(), Some(guide))
}

fn verdict<'a>(fit: &'a BuildFitResult, words: &str) -> &'a JewelLine {
    let lines = &fit.jewel.as_ref().unwrap().lines;
    lines.iter().find(|l| l.text.contains(words)).unwrap()
}

const GOOD: &str = "철퇴 사용 시 피해 12% 증가\n공격 속도 4% 증가\n근접 피해 12% 증가";
const POOR: &str = "주문 피해 12% 증가\n소환수 최대 생명력 12% 증가";

#[test]
fn each_line_says_whether_it_helps_the_build() {
    let new = jewel(
        "나",
        "철퇴 사용 시 피해 11% 증가\n주문 피해 12% 증가\n활 사용 시 피해 12% 증가\n토템 피해 16% 증가\n전령 스킬로 주는 피해 24% 증가\n알 수 없는 옵션 5% 증가 (crafted)",
    );
    let fit = fit(&new, &Equipment::new(), &guide());
    // No weapon is registered, but the build file's note names it.
    assert_eq!(verdict(&fit, "철퇴").verdict, JewelUse::Helps);
    assert_eq!(verdict(&fit, "주문").verdict, JewelUse::Little);
    let bow = verdict(&fit, "활 사용");
    assert_eq!(bow.verdict, JewelUse::Conditional);
    assert_eq!(bow.when.as_deref(), Some("활을 쓸 때"));
    assert_eq!(verdict(&fit, "토템").verdict, JewelUse::Conditional);
    // The build file has a herald.
    assert_eq!(verdict(&fit, "전령").verdict, JewelUse::Helps);
    assert_eq!(fit.slots.len(), 1);
    assert_eq!(fit.slots[0].outlook, Outlook::Unknown);
}

#[test]
fn the_weakest_worn_jewel_is_the_one_to_replace() {
    let worn = Equipment::from([
        (EquipSlot::MainHand, mace()),
        (EquipSlot::Jewel1, jewel("강한 것", GOOD)),
        (EquipSlot::Jewel3, jewel("약한 것", POOR)),
    ]);
    let new = jewel(
        "새것",
        "철퇴 사용 시 피해 12% 증가\n일반 물리 피해 12% 증가",
    );
    let result = fit(&new, &worn, &guide());
    assert_eq!(result.slots.len(), 2);
    assert_eq!(result.slots[0].slot, EquipSlot::Jewel3);
    assert_eq!(result.slots[0].outlook, Outlook::Better);
    assert_eq!(result.slots[0].replaces, ["약한 것"]);
    assert_eq!(result.slots[1].outlook, Outlook::Worse);

    let again = fit(&jewel("강한 것", GOOD), &worn, &guide());
    assert_eq!(again.slots[0].slot, EquipSlot::Jewel1);
    assert_eq!(again.slots[0].outlook, Outlook::Same);
}

#[test]
fn calculated_damage_takes_the_place_of_the_weights() {
    // The notes do not ask for fire damage, yet the skill turns out to deal it.
    let mut guide = guide();
    guide.line_damage = BTreeMap::from([
        ("화염 피해 12% 증가".to_owned(), 0.025),
        ("근접 피해 12% 증가".to_owned(), 0.0),
    ]);
    let damage = |after: f64| {
        vec![SkillDamage {
            skill: "산산조각".into(),
            boss: false,
            before: 100.0,
            after,
        }]
    };
    guide.slots.insert(
        EquipSlot::Jewel1,
        SlotGuidance {
            damage: damage(103.0),
            ..SlotGuidance::default()
        },
    );
    let worn = Equipment::from([
        (EquipSlot::MainHand, mace()),
        (EquipSlot::Jewel1, jewel("가", "근접 피해 12% 증가")),
    ]);
    let new = jewel("나", "화염 피해 12% 증가\n근접 피해 12% 증가");
    let result = fit(&new, &worn, &guide);
    assert_eq!(verdict(&result, "화염").verdict, JewelUse::Helps);
    assert_eq!(verdict(&result, "화염").damage, Some(0.025));
    assert_eq!(verdict(&result, "근접").verdict, JewelUse::Little);
    assert!((result.slots[0].score - 1.0).abs() < 1e-9);
}

#[test]
fn a_radius_is_explained_and_not_added_up() {
    let worn = Equipment::from([
        (EquipSlot::MainHand, mace()),
        (EquipSlot::Jewel1, jewel("가", POOR)),
    ]);
    let new = jewel(
        "나",
        "반경 내 소형 패시브 스킬이 철퇴 사용 시 피해 2% 증가도 부여",
    );
    let result = fit(&new, &worn, &guide());
    let line = verdict(&result, "철퇴");
    assert!(line.per_passive);
    assert_eq!(line.verdict, JewelUse::Helps);
    assert_eq!(result.jewel.as_ref().unwrap().worth, 0.0);
    assert_eq!(result.slots[0].outlook, Outlook::Unknown);
    assert_eq!(result.slots[0].missing, ["반경 안에 있는 패시브 수"]);
}

#[test]
fn a_lost_resistance_below_the_target_is_a_warning() {
    let worn = Equipment::from([
        (EquipSlot::MainHand, mace()),
        (EquipSlot::Jewel1, jewel("가", "화염 저항 +8%")),
    ]);
    let profile = Profile {
        stats: CharacterStats {
            fire_resistance: Some(75),
            ..Default::default()
        },
        targets: Targets {
            fire_resistance: Some(75),
            ..Default::default()
        },
        ..Default::default()
    };
    let result = evaluate(
        &jewel("나", GOOD),
        Some(&profile),
        &worn,
        Catalog::embedded(),
        Some(&guide()),
    );
    assert_eq!(result.slots[0].outlook, Outlook::Mixed);
    assert!(result.slots[0].warnings[0].contains("화염 저항"));
}
