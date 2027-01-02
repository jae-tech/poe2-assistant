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

/// A belt that a player had appraised by hand. The modifiers are as told; the
/// headers are not, and were filled in.
const GOLEM_BOND: &str = "아이템 종류: 허리띠
아이템 희귀도: 희귀
골렘 유대
특수 허리띠
--------
아이템 레벨: 71
--------
{ 고정 속성 부여 }
플라스크 회복량의 20%를 즉시 회복
{ 고정 속성 부여 — 호신부 }
호신부 슬롯 2(1-2)개 보유
--------
{ 접두어 속성 부여 \"a\" }
생명력 최대치 +177
{ 접두어 속성 부여 \"b\" }
마나 최대치 +74
{ 접두어 속성 부여 \"c\" }
방어도 +281
{ 접미어 속성 부여 \"d\" }
냉기 저항 +27%
{ 접미어 속성 부여 \"e\" }
기절 한계치 +195";

#[test]
fn a_belt_is_more_than_life_and_resistances() {
    let r = judge(GOLEM_BOND);
    assert_eq!(r.demand, Demand::High, "{r:?}");
    assert_eq!(r.found[0], "생명력 177");
    for found in ["방어도 281", "기절 한계치 195", "호신부 슬롯 2"] {
        assert!(r.found.iter().any(|f| f == found), "{found}: {r:?}");
    }
    assert_eq!(r.lacking, ["원소 저항 합계 27%"]);
}

#[test]
fn what_only_some_builds_want_is_not_worthless() {
    let r = judge(&item("Belts", "+340 to Armour"));
    assert_eq!(r.demand, Demand::Some);
    assert_eq!(r.reason, "특정 빌드만 찾는 옵션입니다");
    // What the base brings along is no reason.
    let base = "아이템 종류: 허리띠\n아이템 희귀도: 희귀\n시험\n허리띠\n--------\n아이템 레벨: 80\n--------\n{ 고정 속성 부여 }\n호신부 슬롯 2개 보유\n--------\n{ 접미어 속성 부여 \"a\" }\n화염 저항 +12%";
    assert_eq!(judge(base).demand, Demand::None);
}

fn bow(low: u32, high: u32) -> String {
    format!(
        "Item Class: Bows\nRarity: Rare\nArc\nBow\n--------\nPhysical Damage: {low}-{high}\nAttacks per Second: 1.20\n--------\nItem Level: 82\n--------\n140% increased Physical Damage\nAdds 20 to 30 Physical Damage\n"
    )
}

/// The same modifiers on a poor and on a good base.
#[test]
fn a_weapon_sells_by_its_damage_and_not_by_its_modifiers() {
    let poor = judge(&bow(60, 90));
    assert_eq!(poor.demand, Demand::None, "{poor:?}");
    assert_eq!(poor.lacking, ["물리 DPS 90"]);
    let good = judge(&bow(220, 360));
    assert_eq!(good.demand, Demand::Some, "{good:?}");
    assert_eq!(good.found, ["물리 DPS 348"]);
}

#[test]
fn armour_sells_by_its_printed_defences() {
    let body = |armour: u32| {
        format!(
            "Item Class: Body Armours\nRarity: Rare\nShell\nPlate\n--------\nArmour: {armour}\n--------\nItem Level: 82\n--------\n105% increased Armour\n+185 to maximum Life\n"
        )
    };
    assert_eq!(judge(&body(1500)).demand, Demand::High);
    let low = judge(&body(300));
    assert_eq!(low.demand, Demand::Some);
    assert_eq!(low.lacking, ["방어도 300"]);
}
