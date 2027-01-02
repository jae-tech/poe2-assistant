//! The items are made up from the game's own lines.

use analysis::*;
use build_fit::Guide;
use domain::*;

fn jewel(name: &str, lines: &[&str]) -> String {
    let head = "아이템 종류: 주얼\n아이템 희귀도: 희귀\n";
    let mods: String = lines
        .iter()
        .map(|l| format!("{{ 접두어 속성 부여 \"가\" (등급: 1) }}\n{l}\n"))
        .collect();
    format!("{head}{name}\n루비\n--------\n아이템 레벨: 80\n--------\n{mods}")
}

fn run(raw: &str, worn: &[(EquipSlot, &str)]) -> Analysis {
    let mut equipment: Equipment = worn
        .iter()
        .map(|(slot, raw)| (*slot, item_parser::parse(raw).unwrap()))
        .collect();
    let mace = "아이템 종류: 양손 철퇴\n아이템 희귀도: 일반\n시험용 철퇴\n--------\n물리 피해: 10-20\n초당 공격 횟수: 1.00\n";
    equipment.insert(EquipSlot::MainHand, item_parser::parse(mace).unwrap());
    let profile = Profile {
        build_type: Some("physical_attack".into()),
        ..Default::default()
    };
    let guide = Guide::default();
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
    analyze(raw, &context, |_| Vec::new()).unwrap()
}

const STRONG: [&str; 3] = [
    "철퇴 피해 15(6-16)% 증가",
    "공격 속도 4(2-4)% 증가",
    "공격 피해 14(5-15)% 증가",
];
const USELESS: [&str; 2] = ["활 사용 시 피해 6(6-16)% 증가", "시전 속도 2(2-4)% 증가"];

#[test]
fn a_useful_jewel_can_be_worn_without_a_comparison() {
    let a = run(&jewel("새 주얼", &STRONG), &[]);
    assert_eq!(a.advice.label, "끼워 볼 만함", "{:?}", a.advice);
    assert!(a.advice.reasons[0].contains("철퇴 피해") || a.advice.reasons[0].contains("공격"));
    assert!(a.enhance.is_none());
}

#[test]
fn the_weakest_registered_jewel_is_named() {
    let weak = jewel("약한 주얼", &USELESS);
    let good = jewel("좋은 주얼", &STRONG[..2]);
    let a = run(
        &jewel("새 주얼", &STRONG),
        &[(EquipSlot::Jewel1, &good), (EquipSlot::Jewel2, &weak)],
    );
    assert_eq!(a.advice.action, Action::Wear);
    assert_eq!(a.advice.reasons[0], "교체할 주얼: 약한 주얼");
    assert!(a.advice.losses.is_empty(), "nobody here uses a bow");
}

#[test]
fn a_useless_jewel_goes_but_a_registered_one_stays() {
    let weak = jewel("약한 주얼", &USELESS);
    let a = run(&weak, &[]);
    assert_eq!(
        a.advice.action,
        Action::Discard,
        "{:?} {:?} {:?}",
        a.advice,
        a.fit.jewel,
        a.resale
    );
    let same = run(&weak, &[(EquipSlot::Jewel1, &weak)]);
    assert_eq!(same.advice.label, "착용 중");
}
