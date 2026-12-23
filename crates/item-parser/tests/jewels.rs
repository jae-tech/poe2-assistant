use domain::*;
use item_parser::parse;

fn ko(base: &str, mods: &str) -> Item {
    parse(&format!(
        "아이템 종류: 주얼\n아이템 희귀도: 희귀\n사나운 정수\n{base}\n--------\n아이템 레벨: 78\n--------\n{mods}\n--------\n패시브 스킬 트리에서 포인트를 할당한 주얼 슬롯에 장착하십시오. 우클릭하면 슬롯에서 제거됩니다.\n"
    ))
    .unwrap()
}

fn stats(item: &Item) -> Vec<(&str, f64)> {
    let lines = item.mods.iter().flat_map(|m| &m.lines);
    lines
        .map(|l| {
            let value = l.values.first().map_or(0.0, |v| v.value);
            (l.stat.as_deref().unwrap_or("?"), value)
        })
        .collect()
}

#[test]
fn a_jewel_is_read_with_its_modifiers() {
    let item = ko(
        "루비",
        "{ 접두어 속성 부여 \"철퇴의\" (등급: 1) — 피해, 공격 }\n철퇴 사용 시 피해 11(9-12)% 증가\n{ 접미어 속성 부여 \"숙련의\" (등급: 1) — 공격, 속도 }\n공격 속도 3(2-4)% 증가\n{ 접두어 속성 부여 \"가\" (등급: 1) }\n최근 8초 이내 투사체 공격 명중 시 근접 피해 15(12-18)% 증가",
    );
    assert_eq!(item.class, ItemClass::Jewel);
    assert_eq!(item.base, "루비");
    assert_eq!(
        stats(&item),
        [
            ("jewel_mace_damage", 11.0),
            ("attack_speed", 3.0),
            ("jewel_melee_damage_if_projectile_hit_recently", 15.0)
        ]
    );
    // Two prefixes and two suffixes at most.
    assert_eq!(item.open_affixes(), Some((0, 1)));
    // How to use it is no modifier.
    assert!(item.unknown_lines.is_empty(), "{:?}", item.unknown_lines);
}

#[test]
fn lines_for_the_passives_in_its_radius_say_so() {
    let item = ko(
        "오래된 루비",
        "{ 접두어 속성 부여 \"가\" (등급: 1) }\n반경 내 소형 패시브 스킬이 철퇴 사용 시 피해 2(1-2)% 증가도 부여\n{ 접미어 속성 부여 \"나\" (등급: 1) }\n반경 내 주요 패시브 스킬이 추가로 공격 속도 1(1-2)% 증가 부여",
    );
    let lines: Vec<_> = item.mods.iter().flat_map(|m| &m.lines).collect();
    assert_eq!(lines[0].per_passive, Some(PassiveKind::Small));
    assert_eq!(lines[0].stat.as_deref(), Some("jewel_mace_damage"));
    assert_eq!(
        lines[0].text,
        "반경 내 소형 패시브 스킬이 철퇴 사용 시 피해 2% 증가도 부여"
    );
    assert_eq!(lines[1].per_passive, Some(PassiveKind::Notable));
    assert_eq!(lines[1].stat.as_deref(), Some("attack_speed"));
    let totals = data_catalog::Catalog::embedded().totals(&item);
    assert!(totals.is_empty(), "{totals:?}");
}

#[test]
fn english_jewels_are_read_too() {
    let item = parse(
        "Item Class: Jewels\nRarity: Rare\nGale Essence\nTime-Lost Emerald\n--------\nRadius: Medium\n--------\nItem Level: 80\n--------\nSmall Passive Skills in Radius also grant 2% increased Damage with Bows\n--------\nPlace into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n",
    )
    .unwrap();
    assert_eq!(item.class, ItemClass::Jewel);
    assert_eq!(stats(&item), [("jewel_bow_damage", 2.0)]);
    assert!(item.unknown_lines.is_empty(), "{:?}", item.unknown_lines);
}
