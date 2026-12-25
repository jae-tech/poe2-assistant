use build_fit::{Outlook, SlotComparison};
use data_catalog::{BuildType, Catalog};
use domain::*;
use enhance::*;

macro_rules! ko {
    ($name:literal) => {
        include_str!(concat!("../../item-parser/tests/fixtures/ko/", $name))
    };
}
const MACE: &str = include_str!("../../item-parser/tests/fixtures/en/mace_two_hand_rare.txt");

fn run(raw: &str, now: &Situation) -> Enhancement {
    advise(&item_parser::parse(raw).unwrap(), now, Catalog::embedded()).unwrap()
}

fn build(id: &str) -> Option<&'static BuildType> {
    Catalog::embedded().rules.build_type(id)
}

fn kinds(e: &Enhancement) -> Vec<EnhanceKind> {
    e.steps.iter().map(|s| s.kind).collect()
}

fn found(e: &Enhancement, kind: EnhanceKind) -> &EnhanceStep {
    e.steps.iter().find(|s| s.kind == kind).unwrap()
}

fn slot(outlook: Outlook) -> SlotComparison {
    SlotComparison {
        slot: EquipSlot::Body,
        slot_label: "갑옷".into(),
        replaces: vec!["낡은 갑옷".into()],
        outlook,
        score: 0.0,
        deltas: Vec::new(),
        weapon_dps: None,
        skill_damage: Vec::new(),
        wants: Vec::new(),
        recommended: false,
        below_target: Vec::new(),
        reasons: Vec::new(),
        warnings: Vec::new(),
        missing: Vec::new(),
    }
}

fn level(level: u32) -> Profile {
    let mut p = Profile::named("나");
    p.stats.level = Some(level);
    p
}

/// An ordinary two-hander: 100 mean physical damage at one attack a second.
fn mace(quality: &str, sockets: &str, runes: &str) -> String {
    format!(
        "Item Class: Two Hand Maces\nRarity: Rare\nTest\nForge Maul\n--------\n{quality}Physical Damage: 80-120\nAttacks per Second: 1.00\n--------\nRequires: Level 45, 104 Str\n--------\n{sockets}Item Level: 60\n--------\n{runes}{{ Prefix Modifier \"a\" (Tier: 3) }}\n100(90-110)% increased Physical Damage\n"
    )
}

#[test]
fn a_plain_weapon_gets_every_step_in_order() {
    let e = run(
        &mace("", "", ""),
        &Situation {
            build: build("physical_attack"),
            ..Default::default()
        },
    );
    use EnhanceKind::*;
    assert_eq!(kinds(&e), [Modifiers, Quality, Sockets, Augments]);
    assert!(e.steps[0].title.contains("5개"));
    assert!(e.steps[1].details[1].contains("100 → 약 120"));
    assert!(e.steps[2].title.contains("2개"));
}

#[test]
fn a_physical_build_gets_the_rune_that_adds_the_most_damage() {
    let now = Situation {
        build: build("physical_attack"),
        ..Default::default()
    };
    // 10.5 flat doubled by the item's 100% beats 18% on top of 100%.
    let e = run(&mace("", "", ""), &now);
    let runes = &found(&e, EnhanceKind::Augments).choices;
    assert_eq!(runes[0].name, "상위 단조 룬");
    assert_eq!(runes[0].why.as_deref(), Some("무기 DPS 약 +21"));
    assert_eq!(runes[1].name, "상위 철 룬");
    assert_eq!(runes[1].why.as_deref(), Some("무기 DPS 약 +9"));
}

#[test]
fn what_gives_far_less_than_the_best_is_not_listed() {
    // As a build file's note that only asks for physical damage.
    let noted = BuildType {
        id: "buildFile".into(),
        label: String::new(),
        weights: [("physical_pct".into(), 1.0), ("physical_flat".into(), 1.0)].into(),
        baseline: 0.3,
    };
    let now = Situation {
        build: Some(&noted),
        ..Default::default()
    };
    let e = run(&mace("", "", ""), &now);
    let names: Vec<_> = found(&e, EnhanceKind::Augments)
        .choices
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["상위 단조 룬", "상위 철 룬"]);
}

#[test]
fn finished_parts_are_not_repeated() {
    let e = run(
        &mace(
            "Quality: +20% (augmented)\n",
            "Sockets: S S\n--------\n",
            "",
        ),
        &Situation::default(),
    );
    assert_eq!(kinds(&e), [EnhanceKind::Modifiers, EnhanceKind::Augments]);
    assert!(e.steps[1].title.contains("빈 홈 2개"));
}

#[test]
fn a_corrupted_item_only_takes_runes() {
    let e = run(MACE, &Situation::default());
    assert_eq!(kinds(&e), [EnhanceKind::Augments]);
    assert!(e.summary.contains("타락한"));
    assert!(e.corruption.verdict.contains("이미"));
    // One line of runes does not say whether both sockets are used.
    assert!(e.steps[0].title.contains("빈 홈이 있으면"));
}

#[test]
fn named_runes_tell_which_sockets_are_empty() {
    let two = |names: &str| {
        let sockets = format!("Sockets: S S\nSocketed: {names}\n--------\n");
        run(&mace("", &sockets, ""), &Situation::default())
    };
    let one = two("Iron Rune");
    let step = found(&one, EnhanceKind::Augments);
    assert!(step.title.contains("빈 홈 1개"), "{}", step.title);
    let full = two("Iron Rune, Iron Rune");
    let titles = full.steps.iter().map(|s| s.title.as_str());
    assert!(!titles.collect::<String>().contains("빈 홈"));
}

#[test]
fn a_copy_and_a_sanctified_item_are_left_alone() {
    let mirrored = mace("", "Sockets: S S\n--------\n", "") + "--------\nMirrored\n";
    let e = run(&mirrored, &Situation::default());
    assert!(e.steps.is_empty() && e.summary.contains("복제된"));

    let sanctified = mace("", "", "") + "--------\nSanctified\n";
    let e = run(&sanctified, &Situation::default());
    assert!(e.steps.is_empty() && e.summary.contains("축성된"));
}

#[test]
fn a_full_socket_only_asks_for_a_clearly_better_rune() {
    let gloves = |rune: &str| {
        format!(
            "Item Class: Gloves\nRarity: Rare\nTest\nGloves\n--------\nQuality: +20% (augmented)\nArmour: 100\n--------\nSockets: S\n--------\nItem Level: 60\n--------\n{rune} (rune)\n--------\n{{ Prefix Modifier \"a\" (Tier: 3) }}\n+50 to maximum Life\n--------\nCorrupted\n"
        )
    };
    let me = level(90);
    let now = Situation {
        profile: Some(&me),
        ..Default::default()
    };
    let weak = run(&gloves("+30 to maximum Life"), &now);
    assert!(found(&weak, EnhanceKind::Augments).title.contains("바꾸기"));
    let strong = run(&gloves("+90 to maximum Life"), &now);
    assert!(strong.steps.is_empty());
    // What the app does not know it does not call worse.
    let strange = run(&gloves("Something the catalog lacks"), &now);
    assert!(strange.steps.is_empty());
}

#[test]
fn the_resistance_below_its_target_comes_first() {
    let mut me = level(40);
    me.stats.fire_resistance = Some(75);
    me.stats.cold_resistance = Some(40);
    me.stats.lightning_resistance = Some(75);
    let now = Situation {
        profile: Some(&me),
        ..Default::default()
    };
    let e = run(ko!("body_rare_evasion.txt"), &now);
    let runes = &found(&e, EnhanceKind::Augments).choices;
    assert_eq!(runes[0].name, "상위 빙하 룬");
    assert!(runes[0].why.as_deref().unwrap().contains("35%"));
    assert!(runes.iter().all(|r| !r.name.contains("사막")));
}

#[test]
fn unknown_resistances_share_one_line() {
    let me = level(40);
    let now = Situation {
        profile: Some(&me),
        ..Default::default()
    };
    let e = run(ko!("body_rare_evasion.txt"), &now);
    let runes = &found(&e, EnhanceKind::Augments).choices;
    let shared: Vec<_> = runes
        .iter()
        .filter(|r| r.name.contains("중 하나"))
        .collect();
    assert_eq!(shared.len(), 1);
    assert!(!runes.iter().any(|r| r.name == "상위 사막 룬"));
}

#[test]
fn a_worse_item_is_not_worth_the_currency() {
    let worse = slot(Outlook::Worse);
    let now = Situation {
        slot: Some(&worse),
        ..Default::default()
    };
    let e = run(ko!("body_rare_evasion.txt"), &now);
    assert!(!e.worthwhile);
    assert!(!kinds(&e).contains(&EnhanceKind::Modifiers));
    assert!(e.corruption.verdict.contains("잃어도 되는"));
}

#[test]
fn gear_in_use_is_not_corrupted() {
    for outlook in [Outlook::Same, Outlook::Better, Outlook::Mixed] {
        let used = slot(outlook);
        let now = Situation {
            slot: Some(&used),
            ..Default::default()
        };
        let e = run(ko!("body_rare_evasion.txt"), &now);
        assert_eq!(e.corruption.verdict, "타락시키지 마세요");
    }
}

#[test]
fn jewellery_gets_a_catalyst_and_no_socket() {
    let e = run(ko!("ring_rare_ruby.txt"), &Situation::default());
    assert!(!kinds(&e).contains(&EnhanceKind::Sockets));
    assert!(!kinds(&e).contains(&EnhanceKind::Augments));
    assert!(found(&e, EnhanceKind::Quality).details[0].contains("기폭제"));
    assert!(!e.corruption.reasons[0].contains("홈 추가"));
}

#[test]
fn an_unidentified_item_is_identified_first() {
    let raw = include_str!("../../item-parser/tests/fixtures/en/boots_unidentified.txt");
    let e = run(raw, &Situation::default());
    assert_eq!(kinds(&e), [EnhanceKind::Identify]);
}

#[test]
fn numbers_are_rerolled_only_for_lasting_gear() {
    let mods: String = (0..6)
        .map(|i| {
            let kind = if i < 3 { "Prefix" } else { "Suffix" };
            format!("{{ {kind} Modifier \"m{i}\" (Tier: 1) }}\n+101(100-120) to maximum Life\n")
        })
        .collect();
    let raw = format!(
        "Item Class: Belts\nRarity: Rare\nTest\nBelt\n--------\nItem Level: 80\n--------\n{mods}"
    );
    let at = |l| {
        let me = level(l);
        let now = Situation {
            profile: Some(&me),
            ..Default::default()
        };
        kinds(&run(&raw, &now))
    };
    assert_eq!(at(90), [EnhanceKind::Modifiers]);
    assert!(at(30).is_empty());
}

#[test]
fn what_cannot_be_worn_has_no_advice() {
    let raw =
        "Item Class: Stackable Currency\nRarity: Currency\nVaal Orb\n--------\nStack Size: 1/20\n";
    let item = item_parser::parse(raw).unwrap();
    assert!(advise(&item, &Situation::default(), Catalog::embedded()).is_none());
}
