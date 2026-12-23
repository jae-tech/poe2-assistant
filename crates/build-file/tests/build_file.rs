use build_file::*;
use domain::EquipSlot;

const SMALL: &str = include_str!("fixtures/small.build");

fn file() -> BuildFile {
    BuildFile::parse(SMALL).unwrap()
}

#[test]
fn keeps_what_is_in_use_at_a_level() {
    let early = file().at_level(20);
    assert_eq!(early["passives"].as_array().unwrap().len(), 1);
    assert_eq!(
        early["skills"][0]["id"],
        "Metadata/Items/Gems/SkillGemRollingSlam"
    );
    assert!(early["skills"][0].get("level_interval").is_none());

    let late = file().at_level(50);
    let supports = late["skills"][0]["support_skills"].as_array().unwrap();
    assert_eq!(supports.len(), 2);
    assert_eq!(
        supports[0]["id"],
        "Metadata/Items/Gems/SupportGemAftershockTwo"
    );
}

#[test]
fn skills_come_with_their_supports_and_levels() {
    let skills = file().skills(|id| id.ends_with("Sunder").then(|| "산산조각".to_owned()));
    assert_eq!(skills.len(), 2);
    assert_eq!(skills[0].gem.name, "Rolling Slam");
    assert_eq!((skills[0].gem.min_level, skills[0].gem.max_level), (1, 30));
    assert!(skills[0].supports.is_empty());
    assert_eq!(skills[1].gem.name, "산산조각");
    let supports: Vec<_> = skills[1]
        .supports
        .iter()
        .map(|s| (s.name.as_str(), s.min_level, s.max_level))
        .collect();
    assert_eq!(
        supports,
        [
            ("Aftershock", 31, 44),
            ("Aftershock Two", 45, 100),
            ("Brutality Two", 1, 100)
        ]
    );
}

#[test]
fn slot_notes_become_ordered_wants() {
    let guides = file().guides();
    assert_eq!(guides.len(), 3, "the flask note is not about equipment");
    let boots = guide_at(&guides, EquipSlot::Boots, 7).unwrap();
    assert_eq!(boots.note, "이동 속도 최우선, 생명력, 원소 저항, 방어도.");
    assert_eq!(
        boots.wants,
        ["movementSpeed", "life", "elementalResistance", "armour"]
    );
    let weapon = |level| guide_at(&guides, EquipSlot::MainHand, level).unwrap();
    assert_eq!(
        weapon(37).wants,
        ["weaponDamage", "attackSpeed", "meleeLevel"]
    );
    assert!(weapon(38).wants.is_empty());
    assert!(guide_at(&guides, EquipSlot::Belt, 38).is_none());
}

/// Sentences as the author of a real build file wrote them.
#[test]
fn reads_real_notes() {
    for (note, wants) in [
        (
            "퀘촐리(Quecholli) 추천: 물리 피해 증가 145% 근처, 2홈 우선. 현재 후보 137~169 물리/1.10 APS=168.3 물리 DPS, 힘68 필요. 치명타 피해 보너스가 없으므로 치명타 피해 배율 투자 금지.",
            &["physicalPct", "weaponDamage"][..],
        ),
        (
            "힘 기반 갑옷. 생명력, 방어도, 원소 및 카오스 저항, 필요한 정신력. 저항 부족 시 해당 원소 저항 룬.",
            &[
                "life",
                "armour",
                "elementalResistance",
                "chaosResistance",
                "spirit",
            ],
        ),
        (
            "모든 근접 스킬 레벨, 생명력, 힘, 저항, 필요한 정신력/민첩/지능.",
            &[
                "meleeLevel",
                "life",
                "strength",
                "elementalResistance",
                "spirit",
                "dexterity",
                "intelligence",
            ],
        ),
        (
            "생명력, 화염/냉기/번개 저항, 카오스 저항, 방어도.",
            &["life", "elementalResistance", "chaosResistance", "armour"],
        ),
        ("현재 레벨 최고 회복량", &[]),
    ] {
        assert_eq!(read_note(note), wants, "{note}");
    }
}

#[test]
fn other_files_are_refused() {
    for text in ["", "{}", "[1]", "<PathOfBuilding2/>", r#"{"passives": 3}"#] {
        assert!(BuildFile::parse(text).is_err(), "{text}");
    }
    assert!(BuildFile::parse(&format!("\u{feff}{SMALL}")).is_ok());
    assert!(BuildFile::parse(&" ".repeat(3_000_000)).is_err());
}

#[test]
fn every_want_names_known_stats() {
    let catalog = data_catalog::Catalog::embedded();
    for w in WANTS {
        for id in w.stats {
            assert!(catalog.stat(id).is_some(), "{} names {id}", w.id);
        }
    }
}
