use data_catalog::Catalog;
use item_value::*;

fn judge(text: &str) -> ItemValueResult {
    evaluate(&item_parser::parse(text).unwrap(), Catalog::embedded())
}

/// A ring with the given modifier lines.
fn ring(level: u32, mods: &str) -> String {
    format!(
        "Item Class: Rings\nRarity: Rare\nTest Coil\nSapphire Ring\n--------\nItem Level: {level}\n--------\n{mods}\n"
    )
}

const GOOD: &str = r#"{ Prefix Modifier "a" (Tier: 1) — Life }
+118(100-119) to maximum Life
{ Prefix Modifier "b" (Tier: 1) }
Adds 9(6-9) to 15(11-16) Physical Damage to Attacks
{ Suffix Modifier "c" (Tier: 1) }
+44(41-45)% to Fire Resistance
{ Suffix Modifier "d" (Tier: 2) }
+38(36-40)% to Cold Resistance
{ Suffix Modifier "e" (Tier: 2) }
+37(36-40)% to Lightning Resistance"#;

const BAD: &str = r#"{ Prefix Modifier "a" (Tier: 9) }
+12(10-19) to maximum Mana
{ Suffix Modifier "b" (Tier: 9) }
Gain 2(2-3) Mana per Enemy Killed
{ Suffix Modifier "c" (Tier: 9) }
5% increased Light Radius"#;

fn grade_of(r: &ItemValueResult) -> Grade {
    match r {
        ItemValueResult::Scored { grade, .. } => *grade,
        ItemValueResult::Withheld { reason } => panic!("withheld: {reason}"),
    }
}

fn reason_of(r: ItemValueResult) -> String {
    match r {
        ItemValueResult::Withheld { reason } => reason,
        other => panic!("scored: {other:?}"),
    }
}

#[test]
fn top_tier_useful_modifiers_grade_a() {
    assert_eq!(grade_of(&judge(&ring(82, GOOD))), Grade::A);
}

#[test]
fn low_tier_unused_modifiers_grade_d() {
    assert_eq!(grade_of(&judge(&ring(20, BAD))), Grade::D);
}

#[test]
fn a_better_tier_never_lowers_the_score() {
    let score = |tier: u32| {
        let text = ring(
            60,
            &GOOD.replace("\"a\" (Tier: 1)", &format!("\"a\" (Tier: {tier})")),
        );
        match judge(&text) {
            ItemValueResult::Scored { score, .. } => score,
            r => panic!("{r:?}"),
        }
    };
    for t in 1..12 {
        assert!(score(t) >= score(t + 1), "tier {t}");
    }
}

#[test]
fn names_the_build_that_could_use_it() {
    let text = ring(
        80,
        r#"{ Prefix Modifier "a" (Tier: 1) }
29(27-30)% increased Spell Damage
{ Suffix Modifier "b" (Tier: 1) }
20(19-21)% increased Cast Speed
{ Suffix Modifier "c" (Tier: 2) }
+30(28-32) to Intelligence"#,
    );
    match judge(&text) {
        ItemValueResult::Scored { builds, .. } => assert_eq!(builds[0].id, "spell"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn an_unknown_line_lowers_confidence() {
    let text = ring(
        82,
        &format!("{GOOD}\n{{ Suffix Modifier \"z\" (Tier: 1) }}\nNever seen before"),
    );
    match judge(&text) {
        ItemValueResult::Scored {
            confidence,
            concerns,
            ..
        } => {
            assert_eq!(confidence, Confidence::Low);
            assert!(concerns.contains(&"인식하지 못한 옵션 1개".to_owned()));
        }
        r => panic!("{r:?}"),
    }
}

#[test]
fn mostly_unknown_items_are_withheld() {
    let text = ring(
        82,
        "{ Suffix Modifier \"a\" (Tier: 1) }\nNever seen\n{ Suffix Modifier \"b\" (Tier: 1) }\n+44(41-45)% to Fire Resistance",
    );
    assert!(reason_of(judge(&text)).contains("인식하지 못한"));
}

/// The game data says what each number is worth, so the account's gear and a
/// plain copy get the same score as the detailed text.
#[test]
fn the_numbers_are_enough_without_tiers_and_ranges() {
    let score = |text: &str| match judge(text) {
        ItemValueResult::Scored { score, .. } => score,
        r => panic!("{r:?}"),
    };
    let lines = GOOD.lines().filter(|l| !l.starts_with('{'));
    let plain = lines.collect::<Vec<_>>().join("\n");
    let plain = regex::Regex::new(r"\(\d+-\d+\)")
        .unwrap()
        .replace_all(&plain, "");
    assert!((score(&ring(82, &plain)) - score(&ring(82, GOOD))).abs() < 0.01);
}

/// The same modifiers at both ends of what gloves can roll.
#[test]
fn low_rolls_of_wanted_modifiers_are_worth_little() {
    let gloves = |speed: u32, life: u32, fire: u32| {
        let text = format!(
            "아이템 종류: 장갑\n아이템 희귀도: 희귀\n시험\n장갑\n--------\n아이템 레벨: 82\n--------\n\
             {{ 접미어 속성 부여 \"a\" }}\n공격 속도 {speed}% 증가\n\
             {{ 접두어 속성 부여 \"b\" }}\n생명력 최대치 +{life}\n\
             {{ 접미어 속성 부여 \"c\" }}\n화염 저항 +{fire}%"
        );
        match judge(&text) {
            ItemValueResult::Scored { components, .. } => components,
            r => panic!("{r:?}"),
        }
    };
    let (low, high) = (gloves(5, 30, 8), gloves(16, 150, 40));
    assert!(low.effective < 0.1, "{low:?}");
    assert!(high.effective > 0.7, "{high:?}");
    assert!(low.quality < 0.2 && high.quality > 0.8);
}

#[test]
fn a_high_roll_nobody_wants_does_not_help() {
    let junk = r#"{ Suffix Modifier "z" (Tier: 1) }
Gain 27(21-27) Mana per Enemy Killed"#;
    let quality = |text: &str| match judge(text) {
        ItemValueResult::Scored { components, .. } => components.quality,
        r => panic!("{r:?}"),
    };
    assert!(quality(&ring(82, &format!("{GOOD}\n{junk}"))) < quality(&ring(82, GOOD)));
}

#[test]
fn the_item_level_does_not_change_the_score() {
    let score = |level| match judge(&ring(level, GOOD)) {
        ItemValueResult::Scored {
            score, components, ..
        } => (score.to_bits(), components.base),
        r => panic!("{r:?}"),
    };
    assert_eq!(score(20), score(82));
    assert_eq!(score(20).1, None);
}

#[test]
fn builds_that_live_off_one_thing_are_told() {
    for (kind, mods, build) in [
        (
            "허리띠",
            "생명력 최대치 +150\n방어도 +300\n101~180 물리 가시 피해",
            "thorns",
        ),
        ("반지", "마나 최대치 +120\n지능 +33", "mana_stacking"),
        ("반지", "힘 +33\n민첩 +33\n지능 +33", "attribute_stacking"),
    ] {
        let text = format!(
            "아이템 종류: {kind}\n아이템 희귀도: 희귀\n시험\n{kind}\n--------\n아이템 레벨: 82\n--------\n{mods}"
        );
        match judge(&text) {
            ItemValueResult::Scored { builds, .. } => assert_eq!(builds[0].id, build, "{builds:?}"),
            r => panic!("{r:?}"),
        }
    }
}

#[test]
fn unidentified_and_unique_items_are_withheld() {
    let text = "Item Class: Rings\nRarity: Rare\nSapphire Ring\n--------\nUnidentified\n";
    assert!(reason_of(judge(text)).contains("미확인"));
    let unique = include_str!("../../item-parser/tests/fixtures/ko/ring_unique_polcirkeln.txt");
    assert!(reason_of(judge(unique)).contains("고유"));
}

#[test]
fn a_modifier_some_build_wants_is_not_called_useless() {
    let crossbow = include_str!("../../item-parser/tests/fixtures/ko/crossbow_rare_alloy.txt");
    match judge(crossbow) {
        ItemValueResult::Scored { concerns, .. } => {
            assert_eq!(concerns[0], "활용도가 낮은 옵션: 처치 시 마나");
        }
        r => panic!("{r:?}"),
    }
}
