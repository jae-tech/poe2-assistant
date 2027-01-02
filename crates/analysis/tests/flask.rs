use analysis::*;
use domain::*;

fn life(base: &str, amount: u32, level: u32) -> String {
    format!(
        "아이템 종류: 생명력 플라스크\n아이템 희귀도: 마법\n{base}\n--------\n4초 동안 {amount} 생명력 회복\n사용 시 충전 75 중 10 소모\n현재 충전량: 3\n--------\n요구 사항: 레벨 {level}"
    )
}

fn charm(base: &str) -> String {
    format!(
        "아이템 종류: 호신부\n아이템 희귀도: 일반\n{base}\n--------\n3초 지속\n사용 시 충전 40 중 20 소모\n현재 충전량: 0"
    )
}

fn advise(raw: &str, level: u32, worn: &[(EquipSlot, String)]) -> Analysis {
    let mut me = Profile::named("나");
    me.stats.level = Some(level);
    let worn = worn.iter();
    let equipment = worn
        .map(|(slot, raw)| (*slot, item_parser::parse(raw).unwrap()))
        .collect();
    let context = Context {
        profile: Some(&me),
        equipment: &equipment,
        guide: None,
        gems: None,
        global: None,
        filter: None,
        orbs: None,
        listed: None,
    };
    analyze(raw, &context, |_| Vec::new()).unwrap()
}

fn giant() -> String {
    life("초거대 생명력 플라스크", 340, 23)
}

fn ultimate() -> String {
    life("극한의 생명력 플라스크", 920, 60)
}

#[test]
fn a_better_flask_is_recommended() {
    let a = advise(&ultimate(), 62, &[(EquipSlot::LifeFlask, giant())]);
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.advice.reasons[0], "회복량 +580");
    assert!(a.enhance.is_none());
}

#[test]
fn a_better_flask_for_later_is_kept() {
    let a = advise(&ultimate(), 45, &[(EquipSlot::LifeFlask, giant())]);
    assert_eq!(a.advice.action, Action::Keep);
    assert_eq!(a.advice.label, "보관 추천");
}

#[test]
fn a_worse_flask_says_to_keep_the_worn_one() {
    let a = advise(&giant(), 62, &[(EquipSlot::LifeFlask, ultimate())]);
    assert_eq!(a.advice.label, "지금 것 유지");
    assert_eq!(a.advice.reasons, ["지금 장비보다 나쁩니다"]);
    assert_eq!(a.advice.losses[0], "회복량 −580");
}

#[test]
fn the_worn_flask_tells_that_a_higher_one_exists() {
    let a = advise(&giant(), 62, &[(EquipSlot::LifeFlask, giant())]);
    assert_eq!(a.advice.label, "착용 중");
    assert!(a.advice.reasons[1].contains("극한의 생명력 플라스크"));
}

#[test]
fn without_a_worn_flask_it_asks_for_one() {
    let a = advise(&ultimate(), 62, &[]);
    assert_eq!(a.advice.action, Action::Undecided);
    assert_eq!(
        a.advice.reasons,
        ["비교에 필요한 정보: 착용 중인 생명력 플라스크"]
    );
}

#[test]
fn another_kind_of_charm_comes_with_the_reason() {
    let worn = [(EquipSlot::Charm1, charm("루비 호신부"))];
    let a = advise(&charm("돌 호신부"), 62, &worn);
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(
        a.advice.reasons,
        [
            "지금 호신부는 화염 피해 대비용, 새 호신부는 기절 대비용입니다",
            "기절과 동결은 움직일 수 없게 하므로 먼저 대비하는 편이 좋습니다"
        ]
    );
    let worn = [(EquipSlot::Charm1, charm("해동 호신부"))];
    let a = advise(&charm("돌 호신부"), 62, &worn);
    assert_eq!(a.advice.label, "지금 것 유지");
}
