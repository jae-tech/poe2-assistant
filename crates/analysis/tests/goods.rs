//! The labels are the game's; the items are made up.

use analysis::*;
use domain::*;
use market::GlobalPrice;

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
