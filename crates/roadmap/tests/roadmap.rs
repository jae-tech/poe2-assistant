use build_file::{BuildFile, SlotGuide};
use data_catalog::Catalog;
use domain::*;
use roadmap::*;

const BUILD: &str = r#"{
 "passives": [
  {"id": "a", "level_interval": [2, 100]},
  {"id": "b", "level_interval": [40, 100]},
  {"id": "c", "level_interval": [44, 100]},
  {"id": "AscendancyMercenary2Small1", "level_interval": [44, 100]}
 ],
 "skills": [
  {"id": "x/SkillGemSlam", "level_interval": [1, 30]},
  {"id": "x/SkillGemSunder", "level_interval": [31, 100], "support_skills": [
   {"id": "x/SupportGemAftershock", "level_interval": [31, 44]},
   {"id": "x/SupportGemUpheaval", "level_interval": [45, 100]}
  ]}
 ],
 "inventory_slots": [
  {"inventory_id": "Weapon1", "additional_text": "Quake 추천. 물리 DPS, 공격 속도, 근접 스킬 레벨."},
  {"inventory_id": "Offhand1", "additional_text": "생명력"},
  {"inventory_id": "Boots1", "additional_text": "이동 속도 최우선, 생명력, 원소 저항, 방어도."},
  {"inventory_id": "Belt1", "additional_text": "생명력, 원소 저항."}
 ]
}"#;

const DONE: Confirmed = Confirmed {
    gems: Some(45),
    passives: Some(45),
};

fn item(class: &str, rarity: &str, name: &str, level: u32, mods: &str) -> Item {
    let text = format!(
        "Item Class: {class}\nRarity: {rarity}\n{name}\nSome Base\n--------\nRequires: Level {level}\n--------\nItem Level: 50\n--------\n{mods}\n"
    );
    item_parser::parse(&text).unwrap()
}

fn hammer(rarity: &str, name: &str, level: u32) -> Item {
    let mods = "100% increased Physical Damage\n10% increased Attack Speed\n+2 to Level of all Melee Skills";
    item("Two Hand Maces", rarity, name, level, mods)
}

fn boots(mods: &str) -> Item {
    item("Boots", "Rare", "Old Boots", 44, mods)
}

fn belt() -> Item {
    let mods = "+60 to maximum Life\n+20% to Fire Resistance";
    item("Belts", "Rare", "Good Belt", 44, mods)
}

const GOOD_BOOTS: &str = "20% increased Movement Speed\n+60 to maximum Life\n+20% to Lightning Resistance\n+30 to Armour";

fn good() -> Equipment {
    Equipment::from([
        (EquipSlot::MainHand, hammer("Rare", "Good Hammer", 44)),
        (EquipSlot::Boots, boots(GOOD_BOOTS)),
        (EquipSlot::Belt, belt()),
    ])
}

fn at(level: u32, profile: &Profile, equipment: &Equipment, confirmed: Confirmed) -> Vec<Step> {
    let file = BuildFile::parse(BUILD).unwrap();
    let guides: Vec<SlotGuide> = file.guides();
    let situation = Situation {
        level,
        profile,
        equipment,
        guides: &guides,
        skills: &file.skills(|_| None),
        passives: &file.passives(),
        confirmed,
        taken: None,
    };
    steps(&situation, Catalog::embedded(), Vec::new())
}

fn gear(equipment: &Equipment) -> Vec<Step> {
    at(45, &Profile::named("나"), equipment, DONE)
}

#[test]
fn good_gear_needs_nothing() {
    assert_eq!(gear(&good()), []);
}

#[test]
fn boots_without_movement_speed_are_named_with_what_they_lack() {
    let mut worn = good();
    worn.insert(EquipSlot::Boots, boots("+60 to maximum Life"));
    let steps = gear(&worn);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].text, "장화 교체: Old Boots");
    assert_eq!(
        steps[0].details,
        ["없는 추천 옵션: 이동 속도, 원소 저항, 방어도"]
    );
}

#[test]
fn an_outdated_weapon_is_named_although_its_modifiers_fit() {
    let mut worn = good();
    worn.insert(EquipSlot::MainHand, hammer("Rare", "Old Hammer", 16));
    let steps = gear(&worn);
    assert_eq!(steps[0].text, "주무기 교체: Old Hammer");
    assert_eq!(steps[0].details, ["16레벨부터 착용할 수 있는 장비입니다."]);
}

#[test]
fn a_unique_the_note_names_stays() {
    let mut worn = good();
    worn.insert(EquipSlot::MainHand, hammer("Unique", "Quake", 16));
    assert_eq!(gear(&worn), []);
    worn.insert(EquipSlot::MainHand, hammer("Unique", "Other", 16));
    assert!(gear(&worn)[0].details[1].contains("고유 아이템"));
}

#[test]
fn an_unread_line_is_admitted() {
    let mut worn = good();
    let headed = "{ Prefix Modifier \"New\" (Tier: 1) }\nSomething new 5\n{ Prefix Modifier \"Hale\" (Tier: 1) }\n+60 to maximum Life";
    worn.insert(EquipSlot::Boots, boots(headed));
    let details = &gear(&worn)[0].details;
    assert!(
        details.last().unwrap().contains("인식하지 못한"),
        "{details:?}"
    );
}

#[test]
fn an_empty_slot_leads_but_not_the_one_beside_a_two_handed_weapon() {
    let mut worn = good();
    worn.remove(&EquipSlot::Belt);
    let steps = gear(&worn);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].text, "빈 부위 채우기: 허리띠");
    assert_eq!(steps[0].details[0], "추천 옵션: 생명력, 원소 저항");
}

#[test]
fn a_bow_still_wants_its_quiver() {
    let mut worn = good();
    let mods = "100% increased Physical Damage\n10% increased Attack Speed\n+2 to Level of all Melee Skills";
    let bow = item("Bows", "Rare", "Good Bow", 44, mods);
    worn.insert(EquipSlot::MainHand, bow);
    assert_eq!(gear(&worn)[0].text, "빈 부위 채우기: 보조 장비");
}

#[test]
fn resistances_name_the_gear_without_them_and_unknown_ones_are_not_guessed() {
    let mut p = Profile::named("나");
    p.stats.lightning_resistance = Some(20);
    p.stats.cold_resistance = Some(65);
    let steps = at(45, &p, &good(), DONE);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].text, "번개 저항 올리기");
    assert_eq!(
        steps[0].details,
        [
            "목표까지 부족한 저항: 번개 55%, 냉기 10%",
            "번개 저항이 없는 장비: 허리띠"
        ]
    );
}

#[test]
fn unconfirmed_gems_and_passives_are_only_questions() {
    let steps = at(45, &Profile::named("나"), &good(), Confirmed::default());
    assert_eq!(steps[0].text, "스킬과 보조 젬이 빌드 파일과 같은지 확인");
    assert_eq!(
        steps[0].details,
        [
            "가장 최근 변경은 45레벨입니다.",
            "Sunder: Upheaval 추가, Aftershock 빼기"
        ]
    );
    assert_eq!(steps[1].text, "찍은 패시브가 빌드 파일과 같은지 확인");
    assert_eq!(
        steps[1].details,
        ["빌드 파일 기준 45레벨까지 패시브 3개, 전직 패시브 1개"]
    );
}

#[test]
fn only_what_changed_since_the_confirmed_level_comes_up() {
    let p = Profile::named("나");
    let since = |level| {
        let confirmed = Confirmed {
            gems: Some(level),
            passives: Some(level),
        };
        at(45, &p, &good(), confirmed)
    };
    let steps = since(30);
    assert_eq!(
        steps[0].details,
        ["Slam 빼기", "Sunder 장착, 보조 젬: Upheaval"]
    );
    assert_eq!(steps[1].text, "패시브 2개, 전직 패시브 1개 찍기");
    assert!(steps[1].details[1].contains("전직 시험"));
    let steps = since(44);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].details, ["Sunder: Upheaval 추가, Aftershock 빼기"]);
}

#[test]
fn three_steps_at_most_the_most_urgent_first() {
    let mut p = Profile::named("나");
    p.stats.fire_resistance = Some(70);
    let steps = at(45, &p, &Equipment::new(), Confirmed::default());
    let kinds: Vec<_> = steps.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [StepKind::Gear, StepKind::Gems, StepKind::Passives]);
    assert!(steps[0].text.starts_with("빈 부위 채우기: 주무기"));
}

fn with_taken(ids: &[&str], unspent: u32) -> Vec<Step> {
    let file = BuildFile::parse(BUILD).unwrap();
    let ids = ids.iter().map(|id| (*id).to_owned()).collect();
    let situation = Situation {
        level: 45,
        profile: &Profile::named("나"),
        equipment: &good(),
        guides: &file.guides(),
        skills: &file.skills(|_| None),
        passives: &file.passives(),
        confirmed: DONE,
        taken: Some(TakenPassives {
            ids: &ids,
            unspent,
            surplus: 0,
            name: &|id| format!("[{id}]"),
        }),
    };
    steps(&situation, Catalog::embedded(), Vec::new())
}

#[test]
fn passives_from_the_log_are_named_without_asking_the_player() {
    assert_eq!(with_taken(&["a", "b"], 0), []);

    // Another order than the build's is fine.
    assert_eq!(with_taken(&["a", "c"], 0), []);

    let swapped = &with_taken(&["a", "x"], 0)[0];
    assert_eq!(swapped.text, "빠뜨린 패시브 1개 확인");
    assert_eq!(swapped.details[0], "[b]");
    assert_eq!(
        swapped.details[1],
        "대신 빌드에 없는 패시브를 1개 찍었습니다."
    );

    let unspent = &with_taken(&["a", "b"], 2)[0];
    assert_eq!(unspent.text, "패시브 포인트 2점 쓰기");
    // The build has only one more; ascendancy points are something else.
    assert_eq!(unspent.details, ["다음 추천: [c]"]);
}
