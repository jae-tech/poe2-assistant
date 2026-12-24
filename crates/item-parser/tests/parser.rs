//! Fixtures in `ko/` were copied from the Korean client by the player.
//! Fixtures in `en/` are invented items in the English client's format.

use domain::*;
use item_parser::{ParseError, parse};

macro_rules! fixture {
    ($path:literal) => {
        parse(include_str!(concat!("fixtures/", $path))).expect($path)
    };
}

fn line<'a>(item: &'a Item, stat: &str) -> &'a ModLine {
    item.mods
        .iter()
        .flat_map(|m| &m.lines)
        .find(|l| l.stat.as_deref() == Some(stat))
        .unwrap_or_else(|| panic!("no {stat} on {}", item.title()))
}

#[test]
fn every_kind_of_shield_is_a_shield() {
    for (class, rarity) in [
        ("아이템 종류: 거대 방패", "아이템 희귀도: 일반"),
        ("아이템 종류: 문양 방패", "아이템 희귀도: 일반"),
        ("아이템 종류: 타지", "아이템 희귀도: 일반"),
        ("Item Class: Tower Shields", "Rarity: Normal"),
        ("Item Class: Crest Shields", "Rarity: Normal"),
    ] {
        let item = parse(&format!("{class}\n{rarity}\n이름")).unwrap();
        assert_eq!(item.class, ItemClass::Shield, "{class}");
    }
}

#[test]
fn reads_the_korean_header() {
    let i = fixture!("ko/amulet_rare_jade.txt");
    assert_eq!(i.locale, Locale::Ko);
    assert_eq!(i.class, ItemClass::Amulet);
    assert_eq!(i.rarity, Rarity::Rare);
    assert_eq!(i.name.as_deref(), Some("종말의 묵주"));
    assert_eq!(i.base, "비취 목걸이");
    assert_eq!(i.item_level, Some(21));
    assert_eq!(i.requirements.level.unwrap().value, 16);
}

#[test]
fn reads_modifier_name_tier_and_origin() {
    let i = fixture!("ko/amulet_rare_jade.txt");
    assert_eq!(i.mods[0].origin, ModOrigin::Implicit);
    let mana = &i.mods[1];
    assert_eq!(mana.origin, ModOrigin::Prefix);
    assert_eq!(mana.name.as_deref(), Some("코발트색"));
    assert_eq!(mana.tier, Some(12));
    let leech = i.mods.last().unwrap();
    assert_eq!(leech.origin, ModOrigin::Suffix);
    assert_eq!(leech.tier, Some(7));
}

#[test]
fn reads_value_and_roll_range() {
    let i = fixture!("ko/ring_rare_ruby.txt");
    let v = &line(&i, "life_leech").values[0];
    assert_eq!((v.value, v.min, v.max), (6.87, Some(6.0), Some(6.9)));
    assert_eq!(line(&i, "life").text, "생명력 최대치 +20");
}

#[test]
fn reads_two_number_lines() {
    let i = fixture!("ko/ring_rare_amethyst.txt");
    let v = &line(&i, "attack_fire_flat").values;
    assert_eq!((v[0].value, v[1].value), (6.0, 13.0));
    assert_eq!((v[1].min, v[1].max), (Some(10.0), Some(13.0)));
}

#[test]
fn reads_negative_rolls() {
    let i = fixture!("ko/ring_unique_blistering_bond.txt");
    let v = &line(&i, "cold_resistance").values[0];
    assert_eq!((v.value, v.min, v.max), (-10.0, Some(-15.0), Some(-10.0)));
}

#[test]
fn keeps_unknown_modifiers_and_flavour_apart() {
    let i = fixture!("ko/ring_unique_blistering_bond.txt");
    let unknown: Vec<_> = i
        .mods
        .iter()
        .flat_map(|m| &m.lines)
        .filter(|l| l.stat.is_none())
        .collect();
    assert_eq!(unknown.len(), 3);
    assert_eq!(unknown[0].text, "출혈을 물리 피해 대신 화염 피해로 받음");
    assert_eq!(i.flavour.len(), 2);
    assert!(i.unknown_lines.is_empty());
}

#[test]
fn one_modifier_can_hold_two_lines() {
    let i = fixture!("ko/body_rare_energy_shield.txt");
    let hybrid = i
        .mods
        .iter()
        .find(|m| m.name.as_deref() == Some("사제의"))
        .unwrap();
    assert_eq!(hybrid.lines.len(), 2);
    assert_eq!(hybrid.lines[1].stat.as_deref(), Some("energy_shield_pct"));
}

#[test]
fn reads_unmet_requirements() {
    let r = fixture!("ko/body_rare_energy_shield.txt").requirements;
    assert_eq!(
        r.level,
        Some(Requirement {
            value: 33,
            unmet: false
        })
    );
    assert_eq!(
        r.intelligence,
        Some(Requirement {
            value: 54,
            unmet: true
        })
    );
    assert_eq!(r.strength, None);
}

#[test]
fn reads_korean_weapon_numbers() {
    let i = fixture!("ko/crossbow_rare_alloy.txt");
    assert_eq!(i.class, ItemClass::Crossbow);
    let p = &i.properties;
    assert_eq!(
        p.physical,
        Some(DamageRange {
            min: 23.0,
            max: 80.0
        })
    );
    assert_eq!(p.elemental, [DamageRange { min: 1.0, max: 9.0 }]);
    assert_eq!(p.attacks_per_second, Some(1.65));
    assert_eq!(p.reload_time, Some(0.70));
    assert_eq!(p.critical_chance, Some(5.0));
    assert!((p.weapon_dps().unwrap() - 93.225).abs() < 1e-9);
}

#[test]
fn marks_lines_the_printed_numbers_already_contain() {
    let bow = fixture!("ko/crossbow_rare_alloy.txt");
    assert!(line(&bow, "physical_pct").local);
    assert!(!line(&bow, "dexterity").local);
    let ring = fixture!("ko/ring_rare_ruby.txt");
    assert!(!line(&ring, "fire_pct").local);
}

#[test]
fn reads_a_fractured_korean_modifier() {
    let i = fixture!("ko/crossbow_rare_fractured.txt");
    assert!(i.mods[0].fractured);
    assert_eq!(i.mods[0].origin, ModOrigin::Prefix);
    assert!(i.unknown_lines.is_empty());
}

#[test]
fn reads_granted_skills() {
    let i = fixture!("ko/staff_rare.txt");
    assert_eq!(i.granted_skills, ["9레벨 힘의 부적"]);
}

#[test]
fn reads_the_quiver_and_keeps_its_note() {
    let i = fixture!("ko/quiver_rare.txt");
    assert_eq!(i.class, ItemClass::Quiver);
    assert_eq!(i.unknown_lines, ["활 장착 시에만 장착할 수 있습니다."]);
}

#[test]
fn every_korean_rare_modifier_is_recognised_or_reported() {
    let known = |i: &Item| {
        let l: Vec<_> = i.mods.iter().flat_map(|m| &m.lines).collect();
        (l.iter().filter(|l| l.stat.is_some()).count(), l.len())
    };
    assert_eq!(known(&fixture!("ko/ring_rare_amethyst.txt")), (5, 5));
    assert_eq!(known(&fixture!("ko/ring_rare_ruby.txt")), (7, 7));
    assert_eq!(known(&fixture!("ko/gloves_rare_hybrid.txt")), (4, 4));
    assert_eq!(known(&fixture!("ko/body_rare_evasion.txt")), (4, 4));
    assert_eq!(known(&fixture!("ko/body_rare_energy_shield.txt")), (7, 7));
}

#[test]
fn reads_the_english_advanced_format() {
    let i = fixture!("en/ring_rare_advanced.txt");
    assert_eq!(i.locale, Locale::En);
    assert_eq!(i.name.as_deref(), Some("Test Coil"));
    assert!(i.mods[3].desecrated);
    assert_eq!(i.mods[3].origin, ModOrigin::Suffix);
    assert_eq!(line(&i, "all_elemental_resistances").values[0].value, 12.0);
    assert_eq!(i.open_affixes(), Some((2, 1)));
}

#[test]
fn reads_a_copy_without_modifier_headers() {
    let i = fixture!("en/ring_rare_basic.txt");
    assert_eq!(i.mods[0].origin, ModOrigin::Implicit);
    assert_eq!(i.mods[1].origin, ModOrigin::Unspecified);
    assert_eq!(line(&i, "life").values[0].max, None);
    assert_eq!(i.unknown_lines, ["Test line that nobody has ever seen 5"]);
    assert_eq!(i.open_affixes(), None);
}

#[test]
fn reads_english_weapon_flags_and_note() {
    let i = fixture!("en/mace_two_hand_rare.txt");
    assert_eq!(i.class, ItemClass::TwoHandMace);
    assert_eq!(
        i.properties.physical,
        Some(DamageRange {
            min: 414.0,
            max: 1043.0
        })
    );
    assert_eq!(i.properties.quality, Some(20.0));
    assert_eq!(i.properties.sockets, 2);
    assert_eq!(
        i.requirements.strength,
        Some(Requirement {
            value: 104,
            unmet: true
        })
    );
    assert!(i.corrupted);
    assert_eq!(i.note.as_deref(), Some("~b/o 5 exalted"));
    assert_eq!(i.mods[0].origin, ModOrigin::Rune);
    assert_eq!(line(&i, "attribute_requirements").values[0].value, -20.0);
    assert!(i.unknown_lines.is_empty(), "{:?}", i.unknown_lines);
}

#[test]
fn an_unidentified_item_has_a_base_and_no_name() {
    let i = fixture!("en/boots_unidentified.txt");
    assert!(!i.identified);
    assert_eq!(i.name, None);
    assert_eq!(i.base, "Test Sandals");
    assert_eq!(
        i.requirements.intelligence,
        Some(Requirement {
            value: 78,
            unmet: true
        })
    );
}

#[test]
fn finds_the_name_after_a_cannot_use_warning() {
    let i = fixture!("en/helmet_cannot_use.txt");
    assert_eq!(i.name.as_deref(), Some("Test Crown"));
    assert_eq!(i.base, "Iron Crown");
    assert_eq!(i.properties.armour, Some(80.0));
    assert_eq!(i.flavour, ["A crown for tests."]);
}

#[test]
fn windows_line_endings_change_nothing_but_the_raw_text() {
    let text = include_str!("fixtures/ko/ring_rare_ruby.txt");
    let mut crlf = parse(&text.replace('\n', "\r\n")).unwrap();
    let lf = parse(text).unwrap();
    crlf.raw = lf.raw.clone();
    assert_eq!(crlf, lf);
}

#[test]
fn other_clipboard_text_is_not_an_item() {
    assert_eq!(parse("안녕하세요"), Err(ParseError::NotAnItem));
    assert_eq!(parse(""), Err(ParseError::NotAnItem));
    assert_eq!(parse(&"가".repeat(100_000)), Err(ParseError::TooLong));
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn never_panics(text in "\\PC{0,400}") {
            let _ = parse(&text);
        }

        #[test]
        fn an_unknown_line_is_never_dropped(extra in "[가-힣]{4,12}( [가-힣]{2,8}){1,3}") {
            let text = format!("{}\n--------\n{extra}\n", include_str!("fixtures/ko/ring_rare_ruby.txt").trim_end());
            let item = parse(&text).unwrap();
            prop_assert!(item.unknown_lines.contains(&extra) || item.mods.iter().flat_map(|m| &m.lines).any(|l| l.raw == extra));
        }
    }
}

#[test]
fn knows_every_line_of_the_items_players_reported() {
    let unknown: Vec<String> = [
        fixture!("ko/talisman_rare.txt"),
        fixture!("ko/helmet_rare_deflection.txt"),
        fixture!("ko/body_rare_bleed_duration.txt"),
        fixture!("ko/belt_rare_utility.txt"),
    ]
    .iter()
    .flat_map(|i| {
        let lines = i.mods.iter().flat_map(|m| &m.lines);
        let unread = lines.filter(|l| l.stat.is_none()).map(|l| l.text.clone());
        unread.chain(i.unknown_lines.clone()).collect::<Vec<_>>()
    })
    .collect();
    assert_eq!(unknown, Vec::<String>::new());
}

#[test]
fn a_number_in_the_wording_is_not_a_roll() {
    let staff = |line: &str| {
        let text = format!(
            "아이템 종류: 지팡이\n아이템 희귀도: 희귀\n이름\n베이스\n--------\n{{ 접미어 속성 부여 \"-\" (등급: 1) }}\n{line}"
        );
        let item = parse(&text).unwrap();
        item.mods[0].lines[0].clone()
    };
    let known = staff("주문 스킬이 14(10-15)%의 확률로 투사체 2개 추가 발사");
    assert_eq!(known.stat.as_deref(), Some("spell_projectile_chance"));
    let values: Vec<_> = known.values.iter().map(|v| v.value).collect();
    assert_eq!(values, [14.0]);
    assert_eq!(
        staff("주문 스킬이 14%의 확률로 투사체 3개 추가 발사").stat,
        None
    );
}

#[test]
fn effects_of_a_unique_without_headers_are_its_own() {
    let i = parse(
        "아이템 종류: 양손 철퇴\n아이템 희귀도: 고유\n이름\n베이스\n--------\n\
         퀄리티(공격 속성 부여): +20% (augmented)\n물리 피해: 43-72\n--------\n\
         아이템 레벨: 70\n--------\n\
         기절 축적 30% 증가 (implicit)\n--------\n\
         물리 피해 120% 증가\n\
         이 무기로 명중한 모든 피해가 냉각 강도에 반영\n\
         희귀 및 고유 적 강력 기절 시 닻 낙하 스킬 발동\n--------\n\
         깊은 바다는 아무것도 돌려주지 않는다.\n--------\n축성\n--------\n타락",
    )
    .unwrap();
    let own: Vec<_> = i
        .mods
        .iter()
        .filter(|m| m.origin == ModOrigin::Unique)
        .flat_map(|m| &m.lines)
        .map(|l| (l.text.as_str(), l.stat.as_deref()))
        .collect();
    assert_eq!(
        own,
        [
            ("물리 피해 120% 증가", Some("physical_pct")),
            ("이 무기로 명중한 모든 피해가 냉각 강도에 반영", None),
            ("희귀 및 고유 적 강력 기절 시 닻 낙하 스킬 발동", None),
        ]
    );
    assert_eq!(i.flavour, ["깊은 바다는 아무것도 돌려주지 않는다."]);
    // The property has no field, and "sanctified" is looked for elsewhere.
    assert_eq!(
        i.unknown_lines,
        ["퀄리티(공격 속성 부여): +20% (augmented)", "축성"]
    );
    assert!(i.corrupted);
}

#[test]
fn an_unidentified_unique_has_no_effects() {
    let i = parse(
        "아이템 종류: 반지\n아이템 희귀도: 고유\n루비 반지\n--------\n아이템 레벨: 17\n\
         --------\n미확인\n--------\n알 수 없는 이야기",
    )
    .unwrap();
    assert!(!i.identified);
    assert_eq!(i.mods, []);
    assert_eq!(i.flavour, ["알 수 없는 이야기"]);
}
