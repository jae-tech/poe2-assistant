//! The labels are the game's; the items are made up.

use analysis::*;
use domain::*;
use market::{GlobalPrice, OrbCosts};

struct Player {
    profile: Profile,
    equipment: Equipment,
    gems: Vec<PlannedGem>,
}

impl Player {
    fn new() -> Self {
        let gem = |name: &str, min_level, max_level, supports: Option<&str>| PlannedGem {
            name: name.into(),
            min_level,
            max_level,
            supports: supports.map(str::to_owned),
        };
        let mut profile = Profile {
            build_type: Some("physical_attack".into()),
            ..Default::default()
        };
        profile.stats.level = Some(50);
        Self {
            profile,
            equipment: Equipment::new(),
            gems: vec![
                gem("시험 타격", 40, 100, None),
                gem("옛 타격", 1, 20, None),
                gem("시험 보조 II", 60, 100, Some("시험 타격")),
            ],
        }
    }

    fn look(&self, class: &str, rest: &str, global: Option<GlobalPrice>) -> Analysis {
        let raw = format!("아이템 종류: {class}\n아이템 희귀도: 화폐\n{rest}\n");
        let context = Context {
            profile: Some(&self.profile),
            equipment: &self.equipment,
            guide: None,
            gems: Some(&self.gems),
            global,
            filter: None,
            orbs: None,
            listed: None,
        };
        analyze(&raw, &context, |_| Vec::new()).unwrap()
    }
}

#[test]
fn a_stack_is_worth_all_of_it() {
    let price = GlobalPrice {
        amount: 0.5,
        currency: "엑잘티드 오브".into(),
        league: "x".into(),
        listings: None,
        at: 0,
    };
    let text = "시험용 오브\n--------\n중첩 개수: 12/20\n--------\n시험 효과";
    let a = Player::new().look("중첩 가능 화폐", text, Some(price));
    let usage = a.usage.unwrap();
    assert_eq!(usage.total.as_deref(), Some("12개 합계 6 엑잘티드 오브"));
    assert_eq!(a.advice.reasons[0], "시험 효과");
    assert!(a.advice.reasons[1].contains("12개 합계"));
    assert!(a.enhance.is_none() && a.fit.slots.is_empty());
}

#[test]
fn a_gem_is_looked_up_in_the_build_file() {
    let me = Player::new();
    let label = |class: &str, name: &str| me.look(class, name, None).advice.label;
    assert_eq!(label("스킬 젬", "시험 타격"), "내 빌드에 사용");
    assert_eq!(label("스킬 젬", "옛 타격"), "내 빌드에서 쓰던 젬");
    assert_eq!(label("스킬 젬", "다른 타격"), "내 빌드에는 쓰지 않음");
    let support = me.look("보조 젬", "시험 보조 I", None).advice;
    assert_eq!(support.label, "나중에 쓸 젬");
    assert_eq!(support.reasons[0], "레벨 60부터 쓰는 젬입니다");
    assert_eq!(support.reasons[1], "빌드 파일에 있는 젬: 시험 보조 II");
}

#[test]
fn an_unread_gem_name_is_not_taken_for_a_missing_gem() {
    let mut me = Player::new();
    me.gems[0].name = "Test Strike".into();
    let advice = me.look("스킬 젬", "다른 타격", None).advice;
    assert_eq!(advice.label, "판단 보류");
}

#[test]
fn an_uncut_gem_names_what_to_make() {
    let a = Player::new().look("미가공 스킬 젬", "미가공 스킬 젬 (레벨 9)", None);
    assert_eq!(a.advice.reasons[0], "빌드에서 쓰는 젬: 시험 타격");
}

#[test]
fn a_rune_names_the_registered_item_it_suits() {
    let mut me = Player::new();
    let mace = "아이템 종류: 양손 철퇴\n아이템 희귀도: 희귀\n시험\n시험용 철퇴\n--------\n물리 피해: 100-200\n초당 공격 횟수: 1.00\n--------\n홈: S S\n";
    let mace = item_parser::parse(mace).unwrap();
    let rune = "완벽한 철 룬\n--------\n무기: 물리 피해 20% 증가";
    assert_eq!(
        me.look("증강물", rune, None).advice.action,
        Action::Undecided
    );
    me.equipment.insert(EquipSlot::MainHand, mace);
    let a = me.look("증강물", rune, None);
    assert_eq!(a.advice.label, "내 장비에 사용 추천");
    assert_eq!(a.advice.reasons[0], "추천 부위: 주무기");
    let lower = me.look("증강물", "상위 철 룬", None).advice;
    assert_eq!(lower.label, "더 높은 등급 추천");
    assert!(lower.reasons[1].contains("완벽한 철 룬"));
    let other = me.look("증강물", "모르는 룬", None);
    assert_eq!(other.advice.action, Action::Undecided);
}

#[test]
fn a_waystone_warns_of_what_kills() {
    let me = Player::new();
    let text = "길\n경로석 (15등급)\n--------\n경로석 등급: 15\n--------\n{ 접미어 속성 부여 \"가\" (등급: 1) }\n플레이어 저항 최대치 -4(-4--3)%\n지역에서 발견하는 경로석 25% 증폭\n{ 접두어 속성 부여 \"나\" (등급: 1) }\n몬스터가 피해의 9(5-9)%를 추가 화염 피해로 줌\n";
    let raw = format!("아이템 종류: 경로석\n아이템 희귀도: 희귀\n{text}");
    let context = Context {
        profile: Some(&me.profile),
        equipment: &me.equipment,
        guide: None,
        gems: None,
        global: None,
        filter: None,
        orbs: None,
        listed: None,
    };
    let a = analyze(&raw, &context, |_| Vec::new()).unwrap();
    assert_eq!(a.advice.label, "주의해서 입장");
    assert_eq!(
        a.advice.reasons[0],
        "위험한 옵션: 저항 최대치 감소, 몬스터 피해 증가"
    );
}

#[test]
fn a_quest_item_is_never_thrown_away() {
    let a = Player::new().look("퀘스트 아이템", "시험용 열쇠", None);
    assert_eq!(a.advice.label, "버리지 마세요");
    assert!(!a.advice.reasons.iter().any(|r| r.contains("시세")));
}

fn waystone(rarity: &str, tier: u32, mods: &[&str], orbs: Option<OrbCosts>) -> Advice {
    let me = Player::new();
    let mods: String = mods
        .iter()
        .map(|m| format!("{{ 접두어 속성 부여 \"가\" (등급: 1) }}\n{m}\n무리 규모 8% 증폭\n"))
        .collect();
    let raw = format!(
        "아이템 종류: 경로석\n아이템 희귀도: {rarity}\n경로석 ({tier}등급)\n--------\n경로석 등급: {tier}\n--------\n아이템 레벨: 70\n--------\n{mods}"
    );
    let context = Context {
        profile: Some(&me.profile),
        equipment: &me.equipment,
        guide: None,
        gems: None,
        global: None,
        filter: None,
        orbs,
        listed: None,
    };
    analyze(&raw, &context, |_| Vec::new()).unwrap().advice
}

const ORBS: OrbCosts = OrbCosts {
    two_mods: 0.5,
    augmentation: 0.24,
    alchemy: 1.23,
};
const HARMLESS: &str = "지역에 얼음 지대 존재";

#[test]
fn a_white_waystone_gets_the_cheapest_useful_orbs() {
    let a = waystone("일반", 8, &[], Some(ORBS));
    assert_eq!(a.label, "진화 + 확장의 오브 추천");
    assert_eq!(a.reasons[0], "옵션 2개가 붙습니다 (약 0.5엑잘)");
    assert!(a.reasons[1].ends_with("연금술의 오브 (약 1.2엑잘)"));
    let cheap = OrbCosts {
        alchemy: 0.4,
        ..ORBS
    };
    assert_eq!(
        waystone("일반", 8, &[], Some(cheap)).label,
        "연금술의 오브 추천"
    );
    // Without prices the advice stays, without numbers.
    let a = waystone("일반", 8, &[], None);
    assert_eq!(a.reasons[0], "옵션 2개가 붙습니다");
}

#[test]
fn a_blue_waystone_is_filled_or_used() {
    let label = |mods: &[&str]| waystone("마법", 8, mods, Some(ORBS)).label;
    assert_eq!(label(&[HARMLESS]), "확장의 오브 추천");
    assert_eq!(label(&[HARMLESS, HARMLESS]), "그대로 사용");
}

#[test]
fn exalted_orbs_are_only_for_the_highest_tier() {
    let why = |tier| waystone("희귀", tier, &[HARMLESS; 4], Some(ORBS)).reasons;
    assert!(why(10)[0].contains("아끼세요"));
    assert!(why(15)[0].contains("옵션 6개를 채우면"));
    let full = waystone("희귀", 15, &[HARMLESS; 6], Some(ORBS));
    assert!(full.reasons[0].contains("부활할 수 없습니다"));
}

#[test]
fn a_tablet_says_that_its_price_leaves_the_modifiers_out() {
    let me = Player::new();
    let look = |rarity: &str, global: Option<GlobalPrice>| {
        let raw = format!(
            "아이템 종류: 서판\n아이템 희귀도: {rarity}\n시험용 의식 서판\n--------\n아이템 레벨: 80\n--------\n지도에서 발견하는 골드 20% 증가"
        );
        let context = Context {
            profile: Some(&me.profile),
            equipment: &me.equipment,
            guide: None,
            gems: None,
            global,
            filter: None,
            orbs: None,
            listed: None,
        };
        let analysis = analyze(&raw, &context, |_| Vec::new()).unwrap();
        analysis.advice.reasons
    };
    let price = GlobalPrice {
        amount: 80.0,
        currency: "엑잘티드 오브".into(),
        league: "x".into(),
        listings: None,
        at: 0,
    };
    let magic = look("마법", Some(price.clone()));
    assert!(magic[0].starts_with("옵션이 좋으면"), "{magic:?}");
    assert_eq!(magic[1], "글로벌 시세는 80 엑잘티드 오브입니다");
    assert!(!look("일반", Some(price))[0].starts_with("옵션이"));
    assert!(!look("마법", None)[0].starts_with("옵션이"));
}
