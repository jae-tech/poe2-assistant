use build_fit::*;
use data_catalog::Catalog;
use domain::*;
use std::collections::BTreeMap;

fn item(class: &str, name: &str, body: &str) -> Item {
    let text = format!("Item Class: {class}\nRarity: Rare\n{name}\nSome Base\n--------\n{body}\n");
    item_parser::parse(&text).unwrap()
}

fn ring(name: &str, mods: &str) -> Item {
    item("Rings", name, mods)
}

fn profile() -> Profile {
    Profile {
        name: "시험".into(),
        build_type: Some("physical_attack".into()),
        stats: CharacterStats {
            level: Some(45),
            strength: Some(100),
            dexterity: Some(60),
            intelligence: Some(30),
            spirit: Some(100),
            spirit_reserved: Some(90),
            fire_resistance: Some(75),
            cold_resistance: Some(60),
            ..Default::default()
        },
        targets: Targets {
            fire_resistance: Some(75),
            cold_resistance: Some(60),
            lightning_resistance: Some(75),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn worn(items: impl IntoIterator<Item = (EquipSlot, Item)>) -> Equipment {
    items.into_iter().collect()
}

fn fit(candidate: &Item, p: &Profile, e: &Equipment) -> BuildFitResult {
    evaluate(candidate, Some(p), e, Catalog::embedded(), None)
}

#[test]
fn shows_the_example_from_the_plan() {
    let e = worn([
        (
            EquipSlot::RingLeft,
            ring("Old", "+45 to maximum Life\n+20% to Fire Resistance"),
        ),
        (
            EquipSlot::RingRight,
            ring("Great", "+100 to maximum Life\n+40% to Fire Resistance"),
        ),
    ]);
    let new = ring(
        "New",
        "+70 to maximum Life\n+12% to Fire Resistance\n+18% to Cold Resistance",
    );
    let r = fit(&new, &profile(), &e);
    let best = &r.slots[0];
    assert_eq!(best.slot, EquipSlot::RingLeft);
    let change = |id: &str| best.deltas.iter().find(|d| d.stat == id).unwrap().change();
    assert_eq!(
        (
            change("life"),
            change("fire_resistance"),
            change("cold_resistance")
        ),
        (25.0, -8.0, 18.0)
    );
    assert_eq!(best.outlook, Outlook::Mixed);
    assert!(
        best.warnings
            .contains(&"화염 저항 75% → 67%, 목표 75% 미달".to_owned())
    );
}

#[test]
fn a_target_without_a_current_value_asks_for_it() {
    let e = worn([(
        EquipSlot::RingLeft,
        ring("Old", "+20% to Lightning Resistance"),
    )]);
    let r = fit(&ring("New", "+90 to maximum Life"), &profile(), &e);
    let left = r
        .slots
        .iter()
        .find(|s| s.slot == EquipSlot::RingLeft)
        .unwrap();
    assert!(left.missing.contains(&"현재 번개 저항".to_owned()));
    assert!(left.warnings.is_empty());
}

#[test]
fn an_empty_slot_gives_no_outlook() {
    let r = fit(
        &ring("New", "+90 to maximum Life"),
        &profile(),
        &Equipment::new(),
    );
    assert_eq!(r.slots[0].outlook, Outlook::Unknown);
    assert!(
        r.slots[0]
            .missing
            .iter()
            .any(|m| m == "착용 중인 왼쪽 반지")
    );
}

#[test]
fn without_a_character_nothing_is_decided() {
    let r = evaluate(
        &ring("New", "+90 to maximum Life"),
        None,
        &Equipment::new(),
        Catalog::embedded(),
        None,
    );
    assert!(r.slots[0].missing.contains(&"캐릭터".to_owned()));
    assert_eq!(r.slots[0].outlook, Outlook::Unknown);
}

#[test]
fn copying_the_worn_item_is_recognised() {
    let old = ring("Old", "+45 to maximum Life");
    let r = fit(
        &old,
        &profile(),
        &worn([(EquipSlot::RingRight, old.clone())]),
    );
    assert_eq!(
        (r.slots[0].slot, r.slots[0].outlook),
        (EquipSlot::RingRight, Outlook::Same)
    );
}

fn mace(name: &str, hands: &str, low: u32, high: u32) -> Item {
    item(
        &format!("{hands} Hand Maces"),
        name,
        &format!(
            "Physical Damage: {low}-{high}\nAttacks per Second: 1.00\n--------\nRequires: Level 40, 90 Str"
        ),
    )
}

#[test]
fn weapons_of_a_kind_are_compared_by_printed_dps() {
    let e = worn([(EquipSlot::MainHand, mace("Old", "Two", 100, 100))]);
    let r = fit(&mace("New", "Two", 150, 150), &profile(), &e);
    let dps = r.slots[0].weapon_dps.as_ref().unwrap();
    assert_eq!((dps.before, dps.after), (100.0, 150.0));
    assert_eq!(r.slots[0].outlook, Outlook::Better);
}

#[test]
fn a_two_handed_weapon_takes_the_shield_off() {
    let shield = item(
        "Shields",
        "Wall",
        "Armour: 100\n--------\n+50 to maximum Life",
    );
    let e = worn([
        (EquipSlot::MainHand, mace("Old", "One", 50, 50)),
        (EquipSlot::OffHand, shield),
    ]);
    let r = fit(&mace("New", "Two", 150, 150), &profile(), &e);
    let s = &r.slots[0];
    assert_eq!(s.replaces, ["Old", "Wall"]);
    assert!(s.warnings[0].starts_with("양손 무기라서 Wall"));
    assert_eq!(
        s.deltas.iter().find(|d| d.stat == "life").unwrap().change(),
        -50.0
    );
}

#[test]
fn a_quiver_stays_with_a_bow() {
    let bow = |n: &str| {
        item(
            "Bows",
            n,
            "Physical Damage: 10-20\nAttacks per Second: 1.20",
        )
    };
    let e = worn([
        (EquipSlot::MainHand, bow("Old")),
        (
            EquipSlot::OffHand,
            item("Quivers", "Arrows", "+10 to Dexterity"),
        ),
    ]);
    assert_eq!(fit(&bow("New"), &profile(), &e).slots[0].replaces, ["Old"]);
}

#[test]
fn losing_spirit_below_the_reservation_warns() {
    let armour = |n: &str, m: &str| item("Body Armours", n, m);
    let e = worn([(EquipSlot::Body, armour("Old", "+30 to Spirit"))]);
    let r = fit(&armour("New", "+90 to maximum Life"), &profile(), &e);
    assert!(r.slots[0].warnings[0].starts_with("정신력 100 → 70, 점유량 90"));
}

#[test]
fn entered_attributes_decide_what_can_be_worn() {
    let heavy = item("Helmets", "Heavy", "Requires: Level 45, 110 Str");
    let r = fit(&heavy, &profile(), &Equipment::new());
    assert_eq!(r.wearable, Wearable::No);
    assert_eq!(r.wear_notes, ["힘 110 필요 (교체 후 100)"]);
}

#[test]
fn strength_on_the_old_item_does_not_count_for_the_new_one() {
    let e = worn([(EquipSlot::Helmet, item("Helmets", "Old", "+20 to Strength"))]);
    let r = fit(
        &item("Helmets", "New", "Requires: Level 10, 95 Str"),
        &profile(),
        &e,
    );
    assert_eq!(r.wear_notes, ["힘 95 필요 (교체 후 80)"]);
}

#[test]
fn a_swap_that_disables_other_gear_warns() {
    let e = worn([
        (EquipSlot::Belt, item("Belts", "Old", "+20 to Strength")),
        (EquipSlot::MainHand, mace("Crusher", "Two", 100, 100)),
    ]);
    let r = fit(&item("Belts", "New", "+90 to maximum Life"), &profile(), &e);
    assert_eq!(
        r.slots[0].warnings,
        ["힘 100 → 80, Crusher 요구 수치 90에 미달"]
    );
}

#[test]
fn the_games_unmet_mark_is_used_when_nothing_is_entered() {
    let p = Profile::default();
    let no = item("Helmets", "New", "Requires: Level 10, 95 (unmet) Str");
    assert_eq!(fit(&no, &p, &Equipment::new()).wearable, Wearable::No);
    let yes = item("Helmets", "New", "Requires: Level 10, 95 Str");
    let r = fit(&yes, &p, &Equipment::new());
    assert_eq!(r.wearable, Wearable::Yes);
    assert_eq!(r.wear_notes.len(), 1);
}

#[test]
fn a_unique_item_is_never_called_better() {
    let e = worn([(EquipSlot::RingLeft, ring("Old", "+5 to maximum Life"))]);
    let unique = item_parser::parse(include_str!(
        "../../item-parser/tests/fixtures/ko/ring_unique_blistering_bond.txt"
    ))
    .unwrap();
    let r = fit(&unique, &profile(), &e);
    assert!(r.slots.iter().all(|s| s.outlook == Outlook::Unknown));
}

#[test]
fn a_registered_slot_comes_before_an_empty_one() {
    let e = worn([(EquipSlot::RingLeft, ring("Old", "+90 to maximum Life"))]);
    let r = fit(&ring("New", "+10 to maximum Life"), &profile(), &e);
    assert_eq!(r.slots[0].slot, EquipSlot::RingLeft);
    assert_eq!(r.slots[0].outlook, Outlook::Worse);
    assert_eq!(r.slots[1].outlook, Outlook::Unknown);
}

fn guide(slot: EquipSlot, guidance: SlotGuidance) -> Guide {
    Guide {
        build_name: "Test".to_owned(),
        slots: BTreeMap::from([(slot, guidance)]),
        ..Guide::default()
    }
}

fn want(label: &str, stats: &[&str]) -> (String, Vec<String>) {
    (
        label.to_owned(),
        stats.iter().map(|s| (*s).to_owned()).collect(),
    )
}

fn damage(before: f64, after: f64, boss: bool) -> SkillDamage {
    SkillDamage {
        skill: "산산조각".to_owned(),
        boss,
        before,
        after,
    }
}

#[test]
fn the_build_file_decides_what_a_slot_wants() {
    let worn = ring("Worn", "+60 to maximum Life");
    let candidate = ring("New", "+60 to maximum Mana");
    let equipment = Equipment::from([
        (EquipSlot::RingLeft, worn.clone()),
        (EquipSlot::RingRight, worn),
    ]);
    let profile = profile();
    let judge = |wants| {
        let g = guide(
            EquipSlot::RingLeft,
            SlotGuidance {
                wants,
                note: "New 반지를 찾으세요".to_owned(),
                ..SlotGuidance::default()
            },
        );
        evaluate(
            &candidate,
            Some(&profile),
            &equipment,
            Catalog::embedded(),
            Some(&g),
        )
    };
    let mana = judge(vec![want("마나", &["mana"])]);
    assert_eq!(mana.slots[0].outlook, Outlook::Better);
    assert_eq!(mana.slots[0].wants, ["마나"]);
    assert!(mana.slots[0].recommended);
    assert!(!mana.slots[1].recommended);
    let life = judge(vec![want("생명력", &["life"])]);
    assert_eq!(life.slots[0].outlook, Outlook::Worse);
}

#[test]
fn calculated_damage_is_not_counted_twice() {
    let worn = ring("Worn", "Adds 1 to 2 Fire damage to Attacks");
    let candidate = ring("New", "Adds 20 to 30 Fire damage to Attacks");
    let equipment = Equipment::from([(EquipSlot::RingLeft, worn)]);
    let profile = profile();
    let judge = |damage, ignored| {
        let g = guide(
            EquipSlot::RingLeft,
            SlotGuidance {
                wants: vec![want("공격 추가 피해", &["attack_fire_flat"])],
                damage,
                ignored,
                ..SlotGuidance::default()
            },
        );
        let mut r = evaluate(
            &candidate,
            Some(&profile),
            &equipment,
            Catalog::embedded(),
            Some(&g),
        );
        r.slots.remove(0)
    };
    // The build gains nothing from it, whatever the line promises.
    let same = judge(vec![damage(100.0, 100.0, false)], vec![]);
    assert_eq!(same.outlook, Outlook::Similar);
    let more = judge(vec![damage(100.0, 110.0, false)], vec!["모름".to_owned()]);
    assert_eq!(more.outlook, Outlook::Better);
    assert!(more.warnings.iter().any(|w| w.contains("모름")));
    let split = judge(
        vec![damage(100.0, 110.0, false), damage(100.0, 90.0, true)],
        vec![],
    );
    assert_eq!(split.outlook, Outlook::Similar);
    assert!(split.warnings.iter().any(|w| w.contains("늘거나")));
}

/// Boots compared under a note that asks for movement speed first, then life,
/// elemental resistances and armour.
fn swap_boots(old: &str, new: &str) -> SlotComparison {
    let wants = [
        ("이동 속도", vec!["movement_speed"]),
        ("생명력", vec!["life"]),
        (
            "원소 저항",
            vec!["fire_resistance", "cold_resistance", "lightning_resistance"],
        ),
        ("방어도", vec!["armour"]),
    ];
    let guidance = SlotGuidance {
        wants: wants
            .into_iter()
            .map(|(l, s)| (l.to_owned(), s.into_iter().map(str::to_owned).collect()))
            .collect(),
        ..Default::default()
    };
    let guide = Guide {
        build_name: "시험".into(),
        slots: [(EquipSlot::Boots, guidance)].into(),
        ..Guide::default()
    };
    let e = worn([(EquipSlot::Boots, item("Boots", "Old", old))]);
    let new = item("Boots", "New", new);
    evaluate(
        &new,
        Some(&profile()),
        &e,
        Catalog::embedded(),
        Some(&guide),
    )
    .slots
    .remove(0)
}

const FAST: &str = "20% increased Movement Speed";

#[test]
fn slower_boots_need_more_than_some_armour() {
    let armoured = |speed: u32| format!("Armour: 150\n--------\n{speed}% increased Movement Speed");
    assert_eq!(swap_boots(FAST, &armoured(20)).outlook, Outlook::Better);
    assert_eq!(swap_boots(FAST, &armoured(15)).outlook, Outlook::Similar);
}

#[test]
fn boots_without_movement_speed_do_not_win_on_armour() {
    let r = swap_boots(FAST, "Armour: 373\n--------\n+30% to Fire Resistance");
    assert_eq!(r.outlook, Outlook::Worse);
}

#[test]
fn lost_movement_speed_leads_the_changes() {
    let r = swap_boots(
        FAST,
        "+20% to Fire Resistance\n15% increased Movement Speed",
    );
    assert_eq!(r.deltas[0].stat, "movement_speed");
}

/// Helmets of equal armour, the new one with fire instead of cold resistance.
fn swap_resistance(fire: i32, cold: i32, new: &str) -> SlotComparison {
    let mut p = Profile::named("시험");
    p.stats.fire_resistance = Some(fire);
    p.stats.cold_resistance = Some(cold);
    let old = item("Helmets", "Old", "+28% to Cold Resistance");
    let new = item("Helmets", "New", &format!("+90 to maximum Life\n{new}"));
    fit(&new, &p, &worn([(EquipSlot::Helmet, old)]))
        .slots
        .remove(0)
}

#[test]
fn another_short_resistance_makes_up_for_a_lost_one() {
    let r = swap_resistance(40, 40, "+29% to Fire Resistance");
    assert_eq!(r.outlook, Outlook::Better);
    assert_eq!(r.warnings, ["냉기 저항 40% → 12%, 목표 75% 미달"]);
    let below = &r.below_target[0];
    assert_eq!((below.before, below.after), (40.0, 12.0));
}

#[test]
fn a_resistance_above_its_target_makes_up_for_nothing() {
    let r = swap_resistance(75, 40, "+29% to Fire Resistance");
    assert_eq!(r.outlook, Outlook::Mixed);
    // Only 5 of the 29 points are of use.
    let r = swap_resistance(70, 40, "+29% to Fire Resistance");
    assert_eq!(r.outlook, Outlook::Mixed);
    let r = swap_resistance(40, 103, "+29% to Fire Resistance");
    assert_eq!(r.outlook, Outlook::Better);
    assert!(r.below_target.is_empty());
}

#[test]
fn losing_resistance_above_the_target_costs_nothing() {
    let score = |cold: Option<i32>, old: &str, new: &str| {
        let mut p = Profile::named("시험");
        p.stats.cold_resistance = cold;
        let worn = worn([(EquipSlot::Helmet, item("Helmets", "Old", old))]);
        let slot = fit(&item("Helmets", "New", new), &p, &worn).slots.remove(0);
        let cold = slot.deltas.iter().find(|d| d.stat == "cold_resistance");
        (slot.score, cold.unwrap().matters)
    };
    const COLD: &str = "+28% to Cold Resistance";
    const NONE: &str = "+1 to maximum Mana";
    let (whole, _) = score(None, COLD, NONE);
    assert!(whole < 0.0);
    assert_eq!(score(Some(75), COLD, NONE), (whole, true));
    // 7 of the 28 points are missed.
    let (part, _) = score(Some(96), COLD, NONE);
    assert!((part - whole / 4.0).abs() < 1e-9);
    assert_eq!(score(Some(103), COLD, NONE), (0.0, false));
}
