use domain::Item;
use loot_filter::{Filter, FilterError, FilterVerdict, Picked, Shown};

macro_rules! ko {
    ($name:literal) => {
        include_str!(concat!("../../item-parser/tests/fixtures/ko/", $name))
    };
}

fn item(raw: &str) -> Item {
    item_parser::parse(raw).unwrap()
}

fn boots(level: u32, affix: &str, line: &str) -> Item {
    item(&format!(
        "아이템 종류: 장화\n아이템 희귀도: 희귀\n죽음 걸음\n낡은 장화\n--------\n아이템 레벨: {level}\n--------\n{{ 접두어 속성 부여 \"{affix}\" (등급: 1) }}\n{line}"
    ))
}

fn by(text: &str, item: &Item, base: Option<&str>) -> FilterVerdict {
    Filter::read("내 필터", text)
        .unwrap()
        .judge(item, base)
        .unwrap()
}

fn shown(text: &str) -> Shown {
    let boots = boots(80, "헬리온의", "이동 속도 35% 증가");
    by(text, &boots, Some("Rawhide Boots")).shown
}

#[test]
fn the_first_rule_that_fits_decides() {
    assert_eq!(shown("Hide\nRarity Rare\nShow\nClass Boots"), Shown::Hidden);
    assert_eq!(shown("Hide\nRarity <= Magic\nShow"), Shown::Plain);
    assert_eq!(shown("Hide\nClass \"Rings\""), Shown::Plain);
    assert_eq!(shown("Show\nPlayEffect Red Temp"), Shown::Emphasized);
}

#[test]
fn continue_keeps_the_look_and_goes_on() {
    let beam = "Show\nPlayEffect Red\nContinue\n";
    assert_eq!(shown(beam), Shown::Emphasized);
    assert_eq!(shown(&format!("{beam}Show")), Shown::Emphasized);
    assert_eq!(shown(&format!("{beam}Hide")), Shown::Hidden);
    assert_eq!(shown(&format!("{beam}Show\nPlayEffect None")), Shown::Plain);
}

#[test]
fn conditions_are_read_as_the_game_writes_them() {
    for (condition, fits) in [
        ("Class == \"Boots\"", true),
        ("Class == \"Boot\"", false),
        ("Class \"boot\"", true),
        ("Class != \"Boots\" \"Rings\"", false),
        ("BaseType == \"Rawhide\"", false),
        ("BaseType \"Rawhide\" # comment", true),
        ("Rarity Normal Magic Rare", true),
        ("Rarity >= Rare", true),
        ("Rarity > Rare", false),
        ("ItemLevel >=80", true),
        ("ItemLevel < 80", false),
        ("Corrupted False", true),
        ("Mirrored True", false),
        ("Quality 0", true),
        ("Sockets > 0", false),
        ("Width <= 2", true),
        ("UnidentifiedItemTier >= 1", false),
        ("BaseEvasion 0", true),
        ("HasExplicitMod \"Hellion's\"", true),
        ("HasExplicitMod \"ellion\"", true),
        ("HasExplicitMod >=2 \"e\" \"o\"", false),
        ("HasExplicitMod \"Runner's\"", false),
        ("#Corrupted True", true),
    ] {
        let text = format!("Hide\n\t{condition}\r\nShow");
        let wanted = if fits { Shown::Hidden } else { Shown::Plain };
        assert_eq!(shown(&text), wanted, "{condition}");
    }
}

#[test]
fn what_is_not_known_is_not_guessed() {
    let rule = "Hide\nBaseType == \"Rawhide Boots\"\n";
    let boots = boots(80, "헬리온의", "이동 속도 35% 증가");
    let verdict = by(rule, &boots, None);
    assert_eq!(verdict.shown, Shown::Unknown);
    assert_eq!(verdict.reason.unwrap(), "베이스 이름을 인식하지 못함");
    // It does not matter when it would end the same way.
    assert_eq!(
        by(&format!("{rule}Hide"), &boots, None).shown,
        Shown::Hidden
    );
    // A condition of a later version.
    assert_eq!(shown("Hide\nSomethingNew 3"), Shown::Unknown);
    assert_eq!(shown("Hide\nSomethingNew 3\nClass \"Rings\""), Shown::Plain);
}

#[test]
fn neversink_points_out_a_modifier_that_sells() {
    let text = "이동 속도 35(35-35)% 증가";
    let verdict = Filter::neversink()
        .judge(&boots(81, "헬리온의", text), Some("Rawhide Boots"))
        .unwrap();
    assert_eq!(verdict.shown, Shown::Emphasized, "{verdict:?}");
    assert_eq!(verdict.picked, Some(Picked::Mods(vec![0])));
    assert_eq!(verdict.reason.unwrap(), "이동 속도 35% 증가");
    let slower = boots(81, "주자의", "이동 속도 10% 증가");
    let verdict = Filter::neversink().judge(&slower, Some("Rawhide Boots"));
    assert_eq!(verdict.unwrap().shown, Shown::Plain);
}

/// Two names of the game are the same in Korean.
#[test]
fn a_shared_korean_name_is_told_apart_by_its_number() {
    let bow = |level: u32| {
        item(&format!(
            "아이템 종류: 활\n아이템 희귀도: 희귀\n죽음 노래\n활\n--------\n아이템 레벨: 81\n--------\n{{ 접미어 속성 부여 \"- 저격수\" (등급: 1) }}\n모든 투사체 스킬 레벨 +{level}"
        ))
    };
    let shown = |level| {
        let verdict = Filter::neversink().judge(&bow(level), Some("Crude Bow"));
        verdict.unwrap().shown
    };
    assert_eq!(shown(4), Shown::Emphasized);
    assert_eq!(shown(2), Shown::Plain);
    assert_eq!(shown(9), Shown::Unknown);
}

/// It lights up every ring, so only its best bases count.
#[test]
fn neversink_ranks_bases() {
    let raw = ko!("ring_rare_gold.txt").replace("아이템 레벨: 52", "아이템 레벨: 82");
    let judge = |base| Filter::neversink().judge(&item(&raw), Some(base)).unwrap();
    let best = judge("Amethyst Ring");
    assert_eq!(best.picked, Some(Picked::Base));
    assert_eq!(best.reason.unwrap(), "1등급 베이스");
    let gold = judge("Gold Ring");
    assert_eq!((gold.shown, gold.picked), (Shown::Emphasized, None));
    assert_eq!(gold.reason.unwrap(), "2등급 베이스");
}

#[test]
fn a_base_counts_where_the_filter_points_it_out() {
    let boots = boots(80, "헬리온의", "이동 속도 35% 증가");
    let base = "Show\nBaseType \"Rawhide Boots\"\n";
    let picked = |text: &str| by(text, &boots, Some("Rawhide Boots")).picked;
    assert_eq!(picked(&format!("{base}PlayEffect Red")), Some(Picked::Base));
    assert_eq!(picked(base), None);
    assert_eq!(picked("Show\nRarity Rare\nPlayEffect Red"), None);
    let levelling = format!("{base}AreaLevel <= 81\nPlayEffect Red");
    assert_eq!(picked(&levelling), None);
}

#[test]
fn a_filter_says_nothing_about_uniques() {
    let unique = item(ko!("ring_unique_polcirkeln.txt"));
    assert_eq!(Filter::neversink().judge(&unique, None), None);
}

#[test]
fn other_files_are_refused() {
    for text in ["", "hello", "{\"a\": 1}", "# Show"] {
        assert_eq!(
            Filter::read("x", text).unwrap_err(),
            FilterError::NotAFilter
        );
    }
    let import = Filter::read("x", "Import \"other.filter\"\nShow");
    assert_eq!(import.unwrap_err(), FilterError::Import);
}

#[test]
fn every_copied_item_gets_an_answer() {
    for raw in [
        ko!("amulet_rare_jade.txt"),
        ko!("belt_rare_utility.txt"),
        ko!("body_rare_evasion.txt"),
        ko!("boots_rare_armour.txt"),
        ko!("crossbow_rare_alloy.txt"),
        ko!("crossbow_rare_fractured.txt"),
        ko!("gloves_rare_hybrid.txt"),
        ko!("helmet_rare_deflection.txt"),
        ko!("quiver_rare.txt"),
        ko!("staff_rare.txt"),
        ko!("talisman_rare.txt"),
        ko!("trap_rare_lead.txt"),
    ] {
        let item = item(raw);
        let verdict = Filter::neversink().judge(&item, Some("Some Base")).unwrap();
        assert_ne!(verdict.shown, Shown::Unknown, "{raw}");
    }
}
