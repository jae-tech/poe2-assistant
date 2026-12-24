use item_value::{Demand, Resale, resale};

macro_rules! ko {
    ($name:literal) => {
        include_str!(concat!("../../item-parser/tests/fixtures/ko/", $name))
    };
}

fn judge(text: &str) -> Resale {
    resale(&item_parser::parse(text).unwrap(), None).unwrap()
}

fn item(class: &str, mods: &str) -> String {
    format!(
        "Item Class: {class}\nRarity: Rare\nCoil\nBase\n--------\nItem Level: 80\n--------\n{mods}\n"
    )
}

#[test]
fn a_ring_nobody_looks_for_is_hard_to_sell() {
    let r = judge(ko!("ring_rare_gold.txt"));
    assert_eq!(r.demand, Demand::None);
    assert_eq!(r.found, Vec::<String>::new());
}

#[test]
fn item_rarity_is_added_up_but_does_not_sell_alone() {
    let r = judge(ko!("ring_rare_unset.txt"));
    assert_eq!(r.demand, Demand::Some);
    assert_eq!(r.found, ["아이템 희귀도 29%"]);
}

#[test]
fn life_and_resistances_together_sell() {
    let r = judge(&item(
        "Rings",
        "+118 to maximum Life\n+34% to Fire Resistance\n+38% to Cold Resistance\n+36% to Lightning Resistance",
    ));
    assert_eq!(r.demand, Demand::High);
    assert_eq!(r.found, ["원소 저항 합계 108%", "생명력 118"]);
}

#[test]
fn all_resistances_count_for_each_element() {
    let r = judge(&item(
        "Rings",
        "+16% to all Elemental Resistances\n+42% to Fire Resistance",
    ));
    assert_eq!(r.found, ["원소 저항 합계 90%"]);
}

#[test]
fn boots_without_movement_speed_do_not_sell() {
    let rest = "+120 to maximum Life\n+42% to Fire Resistance\n+42% to Cold Resistance\n+36% to Lightning Resistance";
    let slow = judge(&item("Boots", rest));
    assert_eq!(slow.demand, Demand::Some);
    assert!(slow.reason.starts_with("이동 속도"));
    let fast = judge(&item(
        "Boots",
        &format!("30% increased Movement Speed\n{rest}"),
    ));
    assert_eq!(fast.demand, Demand::High);
}

#[test]
fn attack_and_spell_modifiers_do_not_add_up() {
    let mixed = judge(&item(
        "Rings",
        "Adds 12 to 24 Physical Damage to Attacks\n20% increased Cast Speed",
    ));
    assert_eq!(mixed.demand, Demand::Some);
    assert_eq!(mixed.found.len(), 1);
}

#[test]
fn different_elements_do_not_add_up() {
    let r = judge(&item(
        "Rings",
        "20% increased Fire Damage\n20% increased Cold Damage",
    ));
    assert_eq!(r.demand, Demand::None);
}

#[test]
fn a_base_modifier_alone_is_not_a_reason() {
    let text = "Item Class: Rings\nRarity: Rare\nCoil\nBase\n--------\nItem Level: 80\n--------\n{ Implicit Modifier }\n+20% to Chaos Resistance\n--------\n{ Suffix Modifier \"a\" (Tier: 8) }\n+5(5-8) to Dexterity\n";
    assert_eq!(judge(text).demand, Demand::None);
}

#[test]
fn an_unknown_modifier_may_be_the_valuable_one() {
    let r = judge(&item("Rings", "+10 to maximum Life\nNever seen before"));
    assert_eq!(r.demand, Demand::Unknown);
}

#[test]
fn korean_caster_weapons_are_read() {
    let r = judge(
        "아이템 종류: 마법봉\n아이템 희귀도: 희귀\n시험\n마법봉\n--------\n아이템 레벨: 80\n--------\n주문 피해 53% 증폭\n모든 화염 주문 스킬 레벨 +3\n피해의 29%를 추가 화염 피해로 획득",
    );
    assert_eq!(r.demand, Demand::High, "{r:?}");
    assert_eq!(r.found.len(), 3);
}

#[test]
fn uniques_have_no_verdict() {
    let unique = item_parser::parse(ko!("ring_unique_polcirkeln.txt")).unwrap();
    assert_eq!(resale(&unique, None), None);
}
