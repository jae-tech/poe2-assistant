use data_catalog::Catalog;
use item_value::*;

fn judge(text: &str) -> Craft {
    craft(&item_parser::parse(text).unwrap(), Catalog::embedded()).unwrap()
}

fn ring(level: u32, mods: &str) -> String {
    format!(
        "아이템 종류: 반지\n아이템 희귀도: 희귀\n시험\n루비 반지\n--------\n아이템 레벨: {level}\n--------\n{mods}\n"
    )
}

const LIFE: &str = "{ 접두어 속성 부여 \"a\" (등급: 1) }\n생명력 최대치 +130";
const FIRE: &str = "{ 접미어 속성 부여 \"b\" (등급: 1) }\n화염 저항 +43%";
const COLD: &str = "{ 접미어 속성 부여 \"c\" (등급: 1) }\n냉기 저항 +43%";
const LIGHTNING: &str = "{ 접미어 속성 부여 \"d\" (등급: 1) }\n번개 저항 +43%";
const ACCURACY: &str = "{ 접두어 속성 부여 \"e\" (등급: 8) }\n정확도 +12";

#[test]
fn good_modifiers_and_free_places_are_worth_more_work() {
    let c = judge(&ring(82, &[LIFE, FIRE, COLD].join("\n")));
    assert_eq!(c.potential, Potential::High, "{c:?}");
    assert_eq!(
        c.reason,
        "수치가 높은 유효 옵션 3개, 빈 접두어 2개, 빈 접미어 1개"
    );
    // It has these already, and another of their kind does not fit.
    for had in ["생명력", "화염 저항", "냉기 저항"] {
        assert!(!c.addable.iter().any(|a| a == had), "{c:?}");
    }
    assert!(!c.addable.is_empty());
}

#[test]
fn only_what_fits_the_free_side_is_named() {
    let c = judge(&ring(82, &[LIFE, FIRE, COLD, LIGHTNING].join("\n")));
    assert!(c.reason.contains("빈 접두어 2개"), "{c:?}");
    assert!(!c.reason.contains("접미어"), "{c:?}");
    assert!(c.addable.iter().all(|a| !a.contains("저항")), "{c:?}");
}

#[test]
fn a_low_item_level_is_told() {
    let c = judge(&ring(20, &[LIFE, FIRE].join("\n")));
    assert!(c.reason.ends_with("대부분 붙지 않습니다"), "{c:?}");
    let c = judge(&ring(82, &[LIFE, FIRE].join("\n")));
    assert!(!c.reason.contains("최고 등급"), "{c:?}");
}

#[test]
fn free_places_alone_are_not_enough() {
    assert_eq!(judge(&ring(82, ACCURACY)).potential, Potential::None);
}

#[test]
fn a_corrupted_item_is_finished() {
    let c = judge(&format!("{}--------\n타락\n", ring(82, LIFE)));
    assert_eq!(c.potential, Potential::None);
    assert!(c.reason.starts_with("타락"), "{c:?}");
}

#[test]
fn a_text_without_sides_is_not_guessed_at() {
    let c = judge(&ring(82, "생명력 최대치 +130\n화염 저항 +43%"));
    assert_eq!(c.potential, Potential::Unknown);
}
