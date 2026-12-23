//! Flasks and charms. The lines use the Korean client's own wording, but no
//! item here was copied from the game.

use domain::*;
use item_parser::parse;

const LIFE: &str = r#"아이템 종류: 생명력 플라스크
아이템 희귀도: 마법
농축된 극한의 생명력 플라스크 - 끝없음
--------
퀄리티: +10% (augmented)
3초 동안 1,564 (augmented) 생명력 회복
사용 시 충전 75 중 10 소모
현재 충전량: 40
--------
요구 사항: 레벨 60
--------
아이템 레벨: 70
--------
{ 접두어 속성 부여 "농축된" (등급: 3) }
회복량 68(66-70)% 증가
{ 접미어 속성 부여 "- 끝없음" (등급: 4) }
충전량 42(39-46)% 증가
--------
마시려면 우클릭하십시오. 허리띠에 장착 중일 때만 충전이 유지됩니다. 우물에서 충전하거나 몬스터를 처치해서 충전할 수 있습니다."#;

const CHARM: &str = r#"Item Class: Charms
Rarity: Magic
Analyst's Stone Charm of the Brewer
--------
Lasts 3.70 (augmented) Seconds
Consumes 14 (augmented) of 40 Charges on use
Currently has 1 Charge
Cannot be Stunned
--------
Requires: Level 8
--------
Item Level: 65
--------
{ Implicit Modifier }
Used when you become Stunned
--------
{ Prefix Modifier "Analyst's" (Tier: 4) }
23(21-25)% increased Duration
{ Suffix Modifier "of the Brewer" (Tier: 2) }
28(27-29)% reduced Charges per use
--------
Used automatically when condition is met. Can only hold charges while in belt. Refill at Wells or by killing monsters."#;

fn stats(item: &Item) -> Vec<(&str, bool)> {
    let lines = item.mods.iter().flat_map(|m| &m.lines);
    lines
        .map(|l| (l.stat.as_deref().unwrap_or("?"), l.local))
        .collect()
}

#[test]
fn a_life_flask_has_its_printed_numbers() {
    let item = parse(LIFE).unwrap();
    assert_eq!(item.class, ItemClass::LifeFlask);
    let flask = item.properties.flask.clone().unwrap();
    assert_eq!((flask.amount, flask.seconds), (Some(1564.0), Some(3.0)));
    assert_eq!((flask.used, flask.capacity), (Some(10.0), Some(75.0)));
    assert_eq!(item.properties.quality, Some(10.0));
    assert_eq!(item.unknown_lines, Vec::<String>::new());
    assert_eq!(
        stats(&item),
        [
            ("flask_recovery_pct", true),
            ("flask_charges_gained", false)
        ]
    );
}

#[test]
fn a_charm_has_its_duration_and_effect() {
    let item = parse(CHARM).unwrap();
    assert_eq!(item.class, ItemClass::Charm);
    let flask = item.properties.flask.clone().unwrap();
    assert_eq!((flask.amount, flask.seconds), (None, Some(3.7)));
    assert_eq!((flask.used, flask.capacity), (Some(14.0), Some(40.0)));
    assert_eq!(flask.effect, ["Cannot be Stunned"]);
    assert_eq!(item.unknown_lines, Vec::<String>::new());
    assert_eq!(
        stats(&item),
        [
            ("charm_trigger", false),
            ("charm_duration", true),
            ("flask_charges_used", true)
        ]
    );
    assert_eq!(item.mods[2].lines[0].values[0].value, -28.0);
}

#[test]
fn a_mana_flask_without_modifiers_reads_in_both_languages() {
    for text in [
        "아이템 종류: 마나 플라스크\n아이템 희귀도: 일반\n대용량 마나 플라스크\n--------\n2.50초 동안 90 마나 회복\n사용 시 충전 70 중 10 소모\n현재 충전량: 70\n--------\n요구 사항: 레벨 10",
        "Item Class: Mana Flasks\nRarity: Normal\nGreater Mana Flask\n--------\nRecovers 90 Mana over 2.50 Seconds\nConsumes 10 of 70 Charges on use\nCurrently has 70 Charges\n--------\nRequires: Level 10",
    ] {
        let item = parse(text).unwrap();
        assert_eq!(item.class, ItemClass::ManaFlask);
        let flask = item.properties.flask.unwrap();
        assert_eq!((flask.amount, flask.seconds), (Some(90.0), Some(2.5)));
        assert_eq!((flask.used, flask.capacity), (Some(10.0), Some(70.0)));
        assert_eq!(item.unknown_lines, Vec::<String>::new());
    }
}

#[test]
fn once_per_use_is_wording_and_not_a_roll() {
    let text = CHARM_KO;
    let item = parse(text).unwrap();
    let used = &item.mods[1].lines[0];
    assert_eq!(used.stat.as_deref(), Some("flask_charges_used"));
    assert_eq!(used.values.len(), 1);
    assert_eq!(used.values[0].value, -28.0);
    assert_eq!(item.mods[0].lines[0].stat.as_deref(), Some("charm_trigger"));
}

const CHARM_KO: &str = r#"아이템 종류: 호신부
아이템 희귀도: 마법
해동 호신부 - 양조업자
--------
3초 지속
사용 시 충전 40 중 28 (augmented) 소모
현재 충전량: 0
동결에 면역
--------
아이템 레벨: 65
--------
{ 고정 속성 부여 }
플레이어 동결 시 사용
--------
{ 접미어 속성 부여 "- 양조업자" (등급: 2) }
사용 1회당 충전 소모량 28(27-29)% 감소"#;

#[test]
fn the_charges_of_the_moment_do_not_make_another_item() {
    let full = LIFE.replace("현재 충전량: 40", "현재 충전량: 75");
    assert_eq!(same_text(LIFE), same_text(&full));
    assert_ne!(same_text(LIFE), same_text(CHARM));
}
