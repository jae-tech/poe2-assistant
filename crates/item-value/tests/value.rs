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

#[test]
fn text_without_tiers_or_ranges_is_withheld() {
    let text = ring(82, "+118 to maximum Life\n+44% to Fire Resistance");
    assert!(reason_of(judge(&text)).contains("등급과 범위"));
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
