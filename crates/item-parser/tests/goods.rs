//! The labels and sentences are the game's; the items are made up.

use domain::*;
use item_parser::parse;

fn detail<'a>(item: &'a Item, label: &str) -> Option<&'a str> {
    let found = item.details.iter().find(|d| d.label == label);
    found.map(|d| d.value.as_str())
}

#[test]
fn currency_keeps_its_stack_and_what_it_does() {
    let item = parse(
        "아이템 종류: 중첩 가능 화폐\n아이템 희귀도: 화폐\n시험용 오브\n--------\n중첩 개수: 1,203/20\n--------\n희귀 아이템에 무작위 속성 부여 추가\n--------\n해당 아이템을 우클릭한 다음 희귀 아이템을 좌클릭하면 적용됩니다.\nShift + 클릭으로 아이템 나누기\n",
    )
    .unwrap();
    assert_eq!(item.goods, Some(GoodsKind::Currency));
    assert_eq!(item.rarity, Rarity::Other);
    assert_eq!(item.stack(), 1203);
    assert_eq!(item.about.len(), 2);
    assert!(item.mods.is_empty() && item.unknown_lines.is_empty());
}

#[test]
fn an_augment_says_what_it_does_where() {
    let item = parse(
        "아이템 종류: 증강물\n아이템 희귀도: 화폐\n철 룬\n--------\n중첩 개수: 2/10\n--------\n무기: 물리 피해 16% 증가\n방어구: 방어도, 회피, 에너지 보호막 16% 증가\n--------\n무기나 방어구에 있는 빈 증강물 홈에 장착하여 그 아이템에 효과를 적용할 수 있습니다.\n",
    )
    .unwrap();
    assert_eq!(item.goods, Some(GoodsKind::Augment));
    assert_eq!(detail(&item, "무기"), Some("물리 피해 16% 증가"));
    assert_eq!(item.about.len(), 1);
}

#[test]
fn a_waystone_keeps_its_modifiers() {
    let item = parse(
        "아이템 종류: 경로석\n아이템 희귀도: 희귀\n시험용 길\n경로석 (15등급)\n--------\n경로석 등급: 15\n경로석 출현 확률: +45% (augmented)\n--------\n아이템 레벨: 80\n--------\n{ 접미어 속성 부여 \"가\" (등급: 1) }\n플레이어 저항 최대치 -4(-4--3)%\n--------\n지도 장치에서 사용하면 지도 안으로 이동할 수 있습니다. 경로석은 한 번만 사용할 수 있습니다.\n",
    )
    .unwrap();
    assert_eq!(item.goods, Some(GoodsKind::Waystone));
    assert_eq!(detail(&item, "경로석 등급"), Some("15"));
    assert_eq!(item.mods[0].lines[0].text, "플레이어 저항 최대치 -4%");
}

#[test]
fn every_class_has_a_kind() {
    let kind = |head: &str| parse(&format!("{head}\n가\n")).unwrap().goods;
    let ko = |class: &str| kind(&format!("아이템 종류: {class}\n아이템 희귀도: 일반"));
    let en = |class: &str| kind(&format!("Item Class: {class}\nRarity: Normal"));
    assert_eq!(ko("소형 유물"), Some(GoodsKind::Relic));
    assert_eq!(en("Small Relics"), Some(GoodsKind::Relic));
    assert_eq!(en("Uncut Support Gems"), Some(GoodsKind::UncutSupportGem));
    assert_eq!(ko("퀘스트 아이템"), Some(GoodsKind::Quest));
    assert_eq!(ko("처음 보는 종류"), Some(GoodsKind::Unknown));
    assert_eq!(ko("장화"), None);
    assert_eq!(ko("주얼"), None);
}
