use analysis::*;
use domain::*;
use item_value::Demand;

macro_rules! ko {
    ($name:literal) => {
        include_str!(concat!("../../item-parser/tests/fixtures/ko/", $name))
    };
}

fn run(raw: &str, profile: Option<&Profile>, equipment: &Equipment) -> Analysis {
    analyze(
        raw,
        &Context {
            profile,
            equipment,
            guide: None,
            gems: None,
            global: None,
            filter: None,
            orbs: None,
            listed: None,
        },
        |_| Vec::new(),
    )
    .unwrap()
}

fn ring(mods: &str) -> String {
    format!(
        "Item Class: Rings\nRarity: Rare\nCoil\nSapphire Ring\n--------\nItem Level: 80\n--------\n{mods}\n"
    )
}

fn wearing(raw: &str) -> Equipment {
    let item = item_parser::parse(raw).unwrap();
    [
        (EquipSlot::RingLeft, item.clone()),
        (EquipSlot::RingRight, item),
    ]
    .into()
}

fn me() -> Profile {
    Profile {
        name: "나".into(),
        build_type: Some("physical_attack".into()),
        ..Default::default()
    }
}

const WEAK: &str = r#"{ Prefix Modifier "a" (Tier: 9) }
+12(10-19) to maximum Life"#;
const STRONG: &str = r#"{ Prefix Modifier "a" (Tier: 1) }
+118(100-119) to maximum Life
{ Prefix Modifier "b" (Tier: 1) }
Adds 9(6-9) to 15(11-16) Physical Damage to Attacks
{ Suffix Modifier "c" (Tier: 1) }
+44(41-45)% to Fire Resistance
{ Suffix Modifier "d" (Tier: 1) }
+44(41-45)% to Cold Resistance
{ Suffix Modifier "e" (Tier: 1) }
+44(41-45)% to Lightning Resistance"#;

#[test]
fn a_better_wearable_item_is_worn() {
    let a = run(&ring(STRONG), Some(&me()), &wearing(&ring(WEAK)));
    assert_eq!(a.advice.action, Action::Wear);
    assert!(a.advice.reasons.len() <= 3 && !a.advice.reasons.is_empty());
}

#[test]
fn a_better_item_that_cannot_be_worn_yet_is_kept() {
    let text = ring(STRONG).replace(
        "Item Level",
        "Requires: Level 60 (unmet)\n--------\nItem Level",
    );
    let a = run(&text, Some(&me()), &wearing(&ring(WEAK)));
    assert_eq!(a.advice.action, Action::Keep);
    assert!(a.advice.reasons[0].starts_with("레벨 60"));
}

#[test]
fn a_good_item_worse_than_the_worn_one_is_for_sale_without_a_price() {
    let better = STRONG.replace("+118(100-119)", "+178(100-179)");
    let a = run(&ring(STRONG), Some(&me()), &wearing(&ring(&better)));
    assert_eq!(a.advice.action, Action::SellReview);
    assert!(
        a.advice
            .reasons
            .last()
            .unwrap()
            .starts_with("시세 정보가 없으니")
    );
}

#[test]
fn a_weak_item_is_only_discarded_after_a_comparison() {
    let none = run(&ring(WEAK), None, &Equipment::new());
    assert_eq!(none.advice.action, Action::Undecided);
    let bad = r#"{ Prefix Modifier "a" (Tier: 9) }
+12(10-19) to maximum Mana
{ Suffix Modifier "b" (Tier: 9) }
Gain 2(2-3) Mana per Enemy Killed"#;
    let compared = run(
        &ring(bad).replace("80", "10"),
        Some(&me()),
        &wearing(&ring(STRONG)),
    );
    assert_eq!(compared.advice.action, Action::Discard);
}

#[test]
fn a_unique_item_stays_undecided_with_the_price_unknown() {
    let a = run(
        ko!("ring_unique_polcirkeln.txt"),
        Some(&me()),
        &Equipment::new(),
    );
    assert_eq!(a.advice.action, Action::Undecided);
    assert_eq!(a.market, market::MarketPriceResult::Unknown);
    assert!(
        a.advice
            .reasons
            .iter()
            .any(|r| r.starts_with("시세 정보가 없으니"))
    );
}

#[test]
fn every_real_item_gets_an_answer_with_a_reason() {
    for raw in [
        ko!("amulet_rare_jade.txt"),
        ko!("body_rare_energy_shield.txt"),
        ko!("body_rare_evasion.txt"),
        ko!("crossbow_rare_alloy.txt"),
        ko!("crossbow_rare_fractured.txt"),
        ko!("gloves_rare_hybrid.txt"),
        ko!("quiver_rare.txt"),
        ko!("ring_rare_amethyst.txt"),
        ko!("ring_rare_ruby.txt"),
        ko!("ring_unique_blistering_bond.txt"),
        ko!("staff_rare.txt"),
    ] {
        let a = run(raw, Some(&me()), &Equipment::new());
        println!(
            "{} | {} | {:?} | {:?}",
            a.item.title(),
            a.advice.label,
            a.advice.reasons,
            a.value
        );
        assert!(!a.advice.reasons.is_empty(), "{}", a.item.title());
    }
}

#[test]
fn a_better_crossbow_wins_on_weapon_dps() {
    let old = item_parser::parse(ko!("crossbow_rare_fractured.txt")).unwrap();
    let a = run(
        ko!("crossbow_rare_alloy.txt"),
        Some(&me()),
        &[(EquipSlot::MainHand, old)].into(),
    );
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.advice.reasons[0], "무기 DPS 54 → 93");
}

#[test]
fn a_matching_set_of_low_tiers_is_not_called_sellable() {
    let a = run(
        ko!("crossbow_rare_fractured.txt"),
        Some(&me()),
        &Equipment::new(),
    );
    assert_eq!(a.advice.action, Action::Undecided);
}

#[test]
fn a_recommended_swap_names_what_gets_worse() {
    let old = r#"{ Suffix Modifier "z" (Tier: 9) }
+13(12-15)% to Chaos Resistance"#;
    let a = run(&ring(STRONG), Some(&me()), &wearing(&ring(old)));
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.advice.losses, ["카오스 저항 −13%"]);
    let none = run(&ring(STRONG), Some(&me()), &wearing(&ring(WEAK)));
    assert!(none.advice.losses.is_empty());
}

#[test]
fn a_lower_weapon_dps_is_a_loss() {
    let bow = |low: u32, mods: &str| {
        format!(
            "Item Class: Bows\nRarity: Rare\nArc\nWarmonger Bow\n--------\nPhysical Damage: {low}-{low}\nAttacks per Second: 1.00\n--------\nItem Level: 80\n--------\n{mods}\n"
        )
    };
    let e: Equipment = [(
        EquipSlot::MainHand,
        item_parser::parse(&bow(100, WEAK)).unwrap(),
    )]
    .into();
    let a = run(&bow(95, STRONG), Some(&me()), &e);
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.advice.losses[0], "무기 DPS 100 → 95");
    assert!(a.advice.reasons.iter().all(|r| !r.contains("DPS")));
}

#[test]
fn skill_damage_replaces_the_printed_weapon_numbers() {
    use build_fit::{Guide, SkillDamage, SlotGuidance};
    let worn = item_parser::parse(&ring("+10 to maximum Mana")).unwrap();
    let equipment = Equipment::from([(EquipSlot::RingLeft, worn)]);
    let profile = Profile {
        name: "나".into(),
        ..Default::default()
    };
    let judge = |after: f64| {
        let guidance = SlotGuidance {
            damage: vec![SkillDamage {
                skill: "산산조각".into(),
                boss: false,
                before: 100.0,
                after,
            }],
            ..Default::default()
        };
        let guide = Guide {
            build_name: "시험".into(),
            slots: [(EquipSlot::RingLeft, guidance)].into(),
            ..Guide::default()
        };
        let context = Context {
            profile: Some(&profile),
            equipment: &equipment,
            guide: Some(&guide),
            gems: None,
            global: None,
            filter: None,
            orbs: None,
            listed: None,
        };
        analyze(&ring("+12 to maximum Mana"), &context, |_| Vec::new())
            .unwrap()
            .advice
    };
    let better = judge(120.0);
    assert_eq!(better.action, Action::Wear);
    assert_eq!(better.reasons[0], "산산조각 피해 +20%");
    assert!(judge(80.0).reasons[0].contains("나쁩니다"));
}

const SPEED: (&str, &[&str]) = ("이동 속도", &["movement_speed"]);
/// What the notes of a mace build ask of armour, in their order.
const SURVIVAL: [(&str, &[&str]); 3] = [
    ("생명력", &["life"]),
    (
        "원소 저항",
        &["fire_resistance", "cold_resistance", "lightning_resistance"],
    ),
    ("방어도", &["armour", "armour_pct"]),
];

fn guide(slot: EquipSlot, wants: &[(&str, &[&str])]) -> build_fit::Guide {
    let guidance = build_fit::SlotGuidance {
        wants: wants
            .iter()
            .map(|(l, s)| {
                let stats = s.iter().map(|s| (*s).to_owned()).collect();
                ((*l).to_owned(), stats)
            })
            .collect(),
        ..Default::default()
    };
    build_fit::Guide {
        build_name: "시험".into(),
        slots: [(slot, guidance)].into(),
        ..Default::default()
    }
}

fn swap_boots(old: &str, new: &str) -> Analysis {
    swap_boots_at(None, old, new)
}

fn swap_boots_at(lightning: Option<i32>, old: &str, new: &str) -> Analysis {
    let mut profile = Profile::named("나");
    profile.build_type = me().build_type;
    profile.stats.lightning_resistance = lightning;
    let equipment = [(EquipSlot::Boots, item_parser::parse(old).unwrap())].into();
    let wants = [&[SPEED], &SURVIVAL[..]].concat();
    let context = Context {
        profile: Some(&profile),
        equipment: &equipment,
        guide: Some(&guide(EquipSlot::Boots, &wants)),
        gems: None,
        global: None,
        filter: None,
        orbs: None,
        listed: None,
    };
    analyze(new, &context, |_| Vec::new()).unwrap()
}

#[test]
fn much_better_boots_are_worn_and_tell_the_lost_movement_speed() {
    let a = swap_boots(ko!("boots_rare_evasion.txt"), ko!("boots_rare_armour.txt"));
    println!("{:?} {}", a.advice, a.fit.slots[0].score);
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.advice.speed_loss.as_deref(), Some("이동 속도 −5%"));
    // It is told once.
    assert!(a.advice.losses.iter().all(|l| !l.contains("이동 속도")));
}

#[test]
fn equally_fast_boots_have_no_movement_speed_to_tell() {
    let new = ko!("boots_rare_armour.txt").replace("이동 속도 15%", "이동 속도 20%");
    let a = swap_boots(ko!("boots_rare_evasion.txt"), &new);
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.advice.speed_loss, None);
}

#[test]
fn a_unique_is_told_with_its_global_price() {
    let price = market::GlobalPrice {
        amount: 3.04,
        currency: "엑잘티드 오브".into(),
        league: "리그".into(),
        listings: Some(9),
        at: 0,
    };
    let context = Context {
        profile: None,
        equipment: &Equipment::new(),
        guide: None,
        gems: None,
        global: Some(price.clone()),
        filter: None,
        orbs: None,
        listed: None,
    };
    let a = analyze(ko!("ring_unique_polcirkeln.txt"), &context, |_| Vec::new()).unwrap();
    assert_eq!(a.global, Some(price));
    let told = "글로벌 시세는 3 엑잘티드 오브입니다";
    assert!(a.advice.reasons.iter().any(|r| r == told), "{:?}", a.advice);
}

#[test]
fn what_nobody_buys_can_only_go_when_it_is_not_better() {
    let gold = ko!("ring_rare_gold.txt");
    let label = |a: Analysis| a.resale.unwrap().label;
    let alone = run(gold, Some(&me()), &Equipment::new());
    assert_eq!(label(alone), "팔기 어려움");
    let compared = run(gold, Some(&me()), &wearing(&ring(STRONG)));
    assert_eq!(compared.advice.action, Action::Discard);
    assert_eq!(label(compared), "버려도 됨");
}

/// The account's gear has neither tiers nor roll ranges.
#[test]
fn the_worn_item_is_known_without_its_modifier_details() {
    let copy = ko!("belt_rare_double.txt");
    let lines = copy.lines().filter(|l| !l.starts_with('{'));
    let plain = lines.collect::<Vec<_>>().join("\n");
    let on = |worn: &str| [(EquipSlot::Belt, item_parser::parse(worn).unwrap())].into();
    let a = run(copy, Some(&me()), &on(&plain));
    assert_eq!(a.advice.label, "착용 중");
    assert_eq!(a.resale.unwrap().label, "팔기 어려움");

    let other = plain.replace("괴로운 실타래", "다른 실타래");
    let a = run(copy, Some(&me()), &on(&other));
    assert_eq!(a.resale.unwrap().label, "버려도 됨");
}

#[test]
fn an_upgrade_is_worn_and_still_shows_its_resale() {
    let a = run(&ring(STRONG), Some(&me()), &wearing(&ring(WEAK)));
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.resale.unwrap().demand, Demand::High);
}

#[test]
fn a_trap_says_why_it_is_not_compared_with_a_mace() {
    let mace = "아이템 종류: 양손 철퇴\n아이템 희귀도: 일반\n시험용 철퇴\n--------\n물리 피해: 150-250\n초당 공격 횟수: 1.10\n";
    let worn = [(EquipSlot::MainHand, item_parser::parse(mace).unwrap())].into();
    let a = run(ko!("trap_rare_lead.txt"), Some(&me()), &worn);
    assert_eq!(a.item.class, ItemClass::Trap);
    assert!(a.item.unknown_lines.is_empty());
    assert_eq!(a.advice.action, Action::Undecided);
    assert!(a.advice.reasons[0].contains("무기 종류가 달라"));
}

/// The filter only ever raises the sale value.
#[test]
fn the_players_filter_counts_towards_the_sale_value() {
    let raw = "아이템 종류: 장화\n아이템 희귀도: 희귀\n죽음 걸음\n낡은 장화\n--------\n아이템 레벨: 80\n--------\n{ 접두어 속성 부여 \"헬리온의\" (등급: 1) }\n이동 속도 35% 증가";
    let judged = |raw: &str, text: &str| {
        let item = item_parser::parse(raw).unwrap();
        let filter = loot_filter::Filter::read("내 필터", text).unwrap();
        let context = Context {
            profile: None,
            equipment: &Equipment::new(),
            guide: None,
            gems: None,
            global: None,
            filter: filter.judge(&item, Some("Rawhide Boots")),
            orbs: None,
            listed: None,
        };
        analyze(raw, &context, |_| Vec::new()).unwrap()
    };
    let with = |text: &str| judged(raw, text);
    let alone = with("Show").resale.unwrap();
    assert_eq!(alone.demand, Demand::Some);
    assert_eq!(with("Hide").resale.unwrap(), alone);

    let named = with("Show\nHasExplicitMod \"Hellion's\"\nPlayEffect Red");
    assert_eq!(named.advice.action, Action::SellReview);
    let resale = named.resale.unwrap();
    assert_eq!(resale.demand, Demand::High);
    assert_eq!(resale.found, alone.found);

    // A base only helps where good modifiers come together.
    let base = "Show\nBaseType \"Rawhide\"\nPlayEffect Red";
    assert_eq!(with(base).resale.unwrap(), alone);
    let two = raw.replace("35%", "25%")
        + "\n{ 접두어 속성 부여 \"건강한\" (등급: 3) }\n생명력 최대치 +105";
    let demand = |text| judged(&two, text).resale.unwrap().demand;
    assert_eq!(demand("Show"), Demand::Some);
    assert_eq!(demand(base), Demand::High);
}

/// Two helmets a player compared: much more armour, and fire instead of cold
/// resistance.
fn swap_helmets(fire: i32, cold: i32) -> Advice {
    let old = item_parser::parse(ko!("helmet_rare_cold.txt")).unwrap();
    let mut profile = Profile::named("나");
    profile.stats.fire_resistance = Some(fire);
    profile.stats.cold_resistance = Some(cold);
    let context = Context {
        profile: Some(&profile),
        equipment: &[(EquipSlot::Helmet, old)].into(),
        guide: Some(&guide(EquipSlot::Helmet, &SURVIVAL)),
        gems: None,
        global: None,
        filter: None,
        orbs: None,
        listed: None,
    };
    analyze(ko!("helmet_rare_fire.txt"), &context, |_| Vec::new())
        .unwrap()
        .advice
}

#[test]
fn a_resistance_that_another_makes_up_for_is_told_beside_the_advice() {
    let a = swap_helmets(40, 40);
    assert_eq!(a.action, Action::Wear);
    assert_eq!(a.resistance_loss.as_deref(), Some("냉기 저항 40% → 12%"));
    // It is told once.
    assert!(a.losses.iter().all(|l| !l.contains("냉기 저항")));
}

#[test]
fn a_swap_away_from_the_targets_is_not_recommended() {
    let a = swap_helmets(75, 40);
    assert_eq!(a.action, Action::Undecided);
    assert_eq!(a.reasons[0], "냉기 저항 40% → 12%, 목표 75% 미달");
    assert_eq!(a.resistance_loss, None);
    assert_eq!(swap_helmets(40, 103).resistance_loss, None);
}

/// Faster boots without the lightning resistance of the worn ones.
#[test]
fn a_worse_item_that_may_sell_leaves_no_doubt_about_wearing_it() {
    let (old, new) = (
        ko!("boots_rare_lightning.txt"),
        ko!("boots_rare_hybrid.txt"),
    );
    for lightning in [None, Some(40), Some(75)] {
        let a = swap_boots_at(lightning, old, new).advice;
        assert_eq!(a.action, Action::Keep);
        assert_eq!(a.label, "지금 장비 유지");
        assert_eq!(a.reasons[0], "지금 장비보다 나쁩니다");
    }
    let spare = swap_boots_at(Some(110), old, new).advice;
    assert_ne!(spare.label, "지금 장비 유지");
    assert_eq!(spare.reasons[0], "지금 장비와 비슷합니다");
}

/// Nothing says that many want it, but one build may be made of it.
#[test]
fn a_rare_roll_is_looked_up_before_it_goes() {
    let junk = "{ Prefix Modifier \"a\" (Tier: 9) }\n+12(10-19) to maximum Life\n";
    let find = "{ Prefix Modifier \"b\" (Tier: 1) }\n+178(165-179) to maximum Mana\n";
    let worn = wearing(&ring(STRONG));
    let plain = run(&ring(junk), Some(&me()), &worn);
    assert_eq!(plain.advice.action, Action::Discard, "{:?}", plain.advice);
    let a = run(&ring(&format!("{junk}{find}")), Some(&me()), &worn);
    assert_ne!(a.advice.action, Action::Discard, "{:?}", a.advice);
    assert_ne!(a.resale.unwrap().label, "버려도 됨");
}

#[test]
fn what_has_a_recorded_price_is_not_thrown_away() {
    let junk = ring("{ Prefix Modifier \"a\" (Tier: 9) }\n+12(10-19) to maximum Life");
    let context = Context {
        profile: Some(&me()),
        equipment: &wearing(&ring(STRONG)),
        guide: None,
        gems: None,
        global: None,
        filter: None,
        orbs: None,
        listed: None,
    };
    let seen = |key: &str| {
        vec![market::PriceObservation {
            item_key: key.to_owned(),
            amount: 5.0,
            currency: "exalted".into(),
            league: "리그".into(),
            id: 1,
            kind: market::PriceKind::Asking,
            observed_at: 0,
        }]
    };
    let a = analyze(&junk, &context, seen).unwrap();
    assert_eq!(a.advice.action, Action::Keep, "{:?}", a.advice);
    let why = "기록해 둔 가격이 있습니다";
    assert!(a.advice.reasons.iter().any(|r| r == why));
}

#[test]
fn good_modifiers_with_free_places_are_worth_more_work() {
    let a = run(
        &ring(
            "{ Prefix Modifier \"a\" (Tier: 1) }\n+75(70-79) to maximum Energy Shield\n{ Suffix Modifier \"b\" (Tier: 1) }\n24(22-24)% increased Cast Speed",
        ),
        None,
        &Equipment::new(),
    );
    println!("{:?} {:?} {:?}", a.advice, a.craft, a.resale);
    assert_eq!(a.advice.action, Action::CraftReview);
    assert!(a.advice.reasons[0].contains("빈 접두어 2개"));
}

#[test]
fn a_unique_with_high_rolls_may_cost_more_than_the_others() {
    let raw = ko!("ring_unique_polcirkeln.txt");
    let high = raw.replace("27(20-30)", "30(20-30)").replace("+53", "+60");
    let low = raw.replace("27(20-30)", "20(20-30)");
    let low = low.replace("+53", "+41").replace("+15", "+10");
    let told = |raw: &str, what: &str| {
        let a = run(raw, None, &Equipment::new());
        a.advice.reasons.iter().any(|r| r.contains(what))
    };
    assert!(told(&high, "시세보다 비쌀 수"));
    assert!(told(&low, "시세보다 쌀 수"));
}

fn listed(low: f64) -> market::ListedPrice {
    market::ListedPrice {
        searching: false,
        estimate: Some(market::Estimate {
            low,
            high: low * 2.0,
            currency: "엑잘티드 오브".into(),
            confidence: market::PriceConfidence::Low,
            low_exalted: low,
        }),
        similar: 5,
        seen: 10,
        note: String::new(),
        at: 0,
    }
}

/// What sellers ask says more than a guess about what is wanted.
#[test]
fn similar_listings_decide_what_can_go() {
    let junk = ring("{ Prefix Modifier \"a\" (Tier: 9) }\n+12(10-19) to maximum Life");
    let with = |low: f64| {
        let context = Context {
            profile: Some(&me()),
            equipment: &wearing(&ring(STRONG)),
            guide: None,
            gems: None,
            global: None,
            filter: None,
            orbs: None,
            listed: Some(listed(low)),
        };
        analyze(&junk, &context, |_| Vec::new()).unwrap().advice
    };
    let sells = with(4.0);
    assert_eq!(sells.action, Action::Keep, "{sells:?}");
    let why = "비슷한 매물의 판매 희망가: 4~8 엑잘티드 오브";
    assert!(sells.reasons.iter().any(|r| r == why), "{sells:?}");
    assert_eq!(with(0.2).action, Action::Discard);
}
