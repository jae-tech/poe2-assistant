use build_fit::*;
use data_catalog::Catalog;
use domain::*;

fn life(base: &str, amount: u32, seconds: f64, charges: (u32, u32), mods: &str) -> Item {
    let (used, capacity) = charges;
    let text = format!(
        "Item Class: Life Flasks\nRarity: Magic\n{base}\n--------\nRecovers {amount} Life over {seconds:.2} Seconds\nConsumes {used} of {capacity} Charges on use\nCurrently has 3 Charges\n--------\nItem Level: 60\n--------\n{mods}"
    );
    item_parser::parse(&text).unwrap()
}

fn charm(base: &str, seconds: f64, mods: &str) -> Item {
    let text = format!(
        "Item Class: Charms\nRarity: Magic\n{base}\n--------\nLasts {seconds:.2} Seconds\nConsumes 20 of 40 Charges on use\nCurrently has 0 Charges\nSome Effect\n--------\nItem Level: 60\n--------\n{mods}"
    );
    item_parser::parse(&text).unwrap()
}

fn at_level(level: u32) -> Profile {
    let mut p = Profile::named("나");
    p.stats.level = Some(level);
    p
}

fn fit(item: &Item, profile: &Profile, worn: Vec<(EquipSlot, Item)>) -> BuildFitResult {
    let worn = worn.into_iter().collect();
    evaluate(item, Some(profile), &worn, Catalog::embedded(), None)
}

fn swap(old: Item, new: &Item) -> SlotComparison {
    let slot = old.class.slots()[0];
    fit(new, &at_level(60), vec![(slot, old)]).slots.remove(0)
}

fn giant() -> Item {
    life("Giant Life Flask", 340, 4.0, (10, 75), "")
}

#[test]
fn a_flask_that_recovers_more_is_better_and_the_old_one_worse() {
    let ultimate = life("Ultimate Life Flask", 920, 3.0, (10, 75), "");
    let up = swap(giant(), &ultimate);
    assert_eq!(up.outlook, Outlook::Better);
    let first = &up.deltas[0];
    assert_eq!(
        (first.label.as_str(), first.before, first.after),
        ("회복량", 340.0, 920.0)
    );
    assert_eq!(up.missing, Vec::<String>::new());
    assert_eq!(swap(ultimate, &giant()).outlook, Outlook::Worse);
}

#[test]
fn how_full_it_was_does_not_matter() {
    let mut full = giant();
    full.raw = full.raw.replace("has 3 Charges", "has 75 Charges");
    assert_eq!(swap(giant(), &full).outlook, Outlook::Same);
}

#[test]
fn charges_can_make_up_for_a_little_recovery() {
    let plain = life("Ultimate Life Flask", 920, 3.0, (10, 75), "");
    let steady = life(
        "Ultimate Life Flask of the Eternal",
        920,
        3.0,
        (10, 75),
        "68% increased Charges gained",
    );
    let s = swap(plain.clone(), &steady);
    assert_eq!(s.outlook, Outlook::Better);
    assert_eq!(s.deltas[0].label, "충전량");
    let frugal = life(
        "Ultimate Life Flask",
        920,
        3.0,
        (7, 75),
        "30% reduced Charges per use",
    );
    let s = swap(plain, &frugal);
    let uses = s.deltas.iter().find(|d| d.stat == "flask_uses").unwrap();
    assert_eq!((uses.before, uses.after), (7.0, 10.0));
}

#[test]
fn what_the_numbers_leave_out_is_told() {
    let odd = life(
        "Giant Life Flask",
        340,
        4.0,
        (10, 75),
        "{ Prefix Modifier \"x\" }\nRemoves Curses on use",
    );
    let s = swap(giant(), &odd);
    assert!(
        s.warnings
            .iter()
            .any(|w| w.contains("Removes Curses on use")),
        "{:?}",
        s.warnings
    );
}

#[test]
fn a_higher_flask_the_level_allows_is_named() {
    let hint = |level, item: &Item| {
        fit(item, &at_level(level), vec![]).slots[0]
            .reasons
            .join(" ")
    };
    assert!(hint(62, &giant()).contains("극한의 생명력 플라스크"));
    assert_eq!(hint(25, &giant()), "");
    let best = life("Dense Ultimate Life Flask", 920, 3.0, (10, 75), "");
    assert_eq!(hint(90, &best), "");
}

#[test]
fn nothing_is_judged_without_a_worn_flask() {
    let s = &fit(&giant(), &at_level(23), vec![]).slots[0];
    assert_eq!(s.outlook, Outlook::Unknown);
    assert_eq!(s.missing, ["착용 중인 생명력 플라스크"]);
}

#[test]
fn a_charm_is_compared_with_the_worn_one_of_its_kind_first() {
    let worn = vec![
        (EquipSlot::Charm1, charm("Thawing Charm", 3.0, "")),
        (EquipSlot::Charm2, charm("Stone Charm", 3.0, "")),
    ];
    let longer = charm("Analyst's Stone Charm", 4.2, "40% increased Duration");
    let r = fit(&longer, &at_level(60), worn);
    assert_eq!(r.slots[0].slot, EquipSlot::Charm2);
    assert_eq!(r.slots[0].outlook, Outlook::Better);
    // Two of a kind protect from nothing new.
    let other = r
        .slots
        .iter()
        .find(|s| s.slot == EquipSlot::Charm1)
        .unwrap();
    assert_eq!(other.outlook, Outlook::Worse);
}

#[test]
fn stun_and_freeze_come_before_other_dangers() {
    let ruby = || charm("Ruby Charm", 4.0, "");
    let stone = charm("Stone Charm", 3.0, "");
    let s = swap(ruby(), &stone);
    assert_eq!(s.outlook, Outlook::Better);
    assert!(s.reasons[0].contains("기절"), "{:?}", s.reasons);
    assert_eq!(swap(stone.clone(), &ruby()).outlook, Outlook::Worse);
    assert_eq!(
        swap(charm("Thawing Charm", 3.0, ""), &stone).outlook,
        Outlook::Similar
    );
}

#[test]
fn a_resistance_that_is_already_enough_needs_no_charm() {
    let mut p = at_level(60);
    p.stats.fire_resistance = Some(75);
    p.stats.cold_resistance = Some(20);
    let worn = vec![(EquipSlot::Charm1, charm("Ruby Charm", 4.0, ""))];
    let r = fit(&charm("Sapphire Charm", 4.0, ""), &p, worn);
    assert_eq!(r.slots[0].outlook, Outlook::Better);
}

#[test]
fn korean_names_with_similar_endings_are_told_apart() {
    let kind = |name: &str| {
        let text = format!("아이템 종류: 호신부\n아이템 희귀도: 마법\n{name}\n--------\n3초 지속");
        let item = item_parser::parse(&text).unwrap();
        data_catalog::flasks::base(&item).unwrap().ko
    };
    assert_eq!(kind("긴 은 호신부 - 의사"), "은 호신부");
    assert_eq!(kind("돌 호신부"), "돌 호신부");
    let text = "아이템 종류: 생명력 플라스크\n아이템 희귀도: 일반\n초거대 생명력 플라스크\n--------\n4초 동안 340 생명력 회복";
    let item = item_parser::parse(text).unwrap();
    assert_eq!(data_catalog::flasks::base(&item).unwrap().level, 23);
}
