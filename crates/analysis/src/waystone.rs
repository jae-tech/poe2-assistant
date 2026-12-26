//! Which orbs to use on a waystone before running it.
//!
//! docs/adr/0023-endgame.md says where the rules come from.

use crate::{Action, goods::Told};
use domain::{Item, ModOrigin, Rarity};
use market::OrbCosts;

/// Words of modifiers that kill characters, whatever they are built for.
const DANGERS: [(&[&str], &str); 7] = [
    (
        &["플레이어 저항 최대치", "maximum Player Resistances"],
        "저항 최대치 감소",
    ),
    (&["원소 저항 관통", "Penetrates"], "저항 관통"),
    (
        &["몬스터의 치명타", "increased Critical Hit Chance"],
        "몬스터 치명타",
    ),
    (
        &[
            "생명력 및 에너지 보호막 회복 속도",
            "less Recovery Rate of Life",
        ],
        "회복 속도 감소",
    ),
    (
        &["공격, 시전 및 이동 속도", "Attack, Cast and Movement Speed"],
        "몬스터 속도 증가",
    ),
    (
        &[
            "피해로 줌",
            "몬스터 피해 ",
            "of Damage as Extra",
            "increased Monster Damage",
        ],
        "몬스터 피해 증가",
    ),
    (
        &["플라스크 충전량", "reduced Flask Charges"],
        "플라스크 충전 감소",
    ),
];

fn dangers(item: &Item) -> Vec<&'static str> {
    let lines = item.mods.iter().flat_map(|m| &m.lines);
    let lines: Vec<&str> = lines.map(|l| l.text.as_str()).collect();
    DANGERS
        .iter()
        .filter(|(words, _)| lines.iter().any(|l| words.iter().any(|w| l.contains(w))))
        .map(|(_, name)| *name)
        .collect()
}

/// `None` when the text does not say where one modifier ends: each has several
/// lines.
fn count(item: &Item) -> Option<usize> {
    let unclear = |m: &domain::Mod| m.origin == ModOrigin::Unspecified;
    (!item.mods.iter().any(unclear)).then(|| item.explicit_mods().count())
}

fn tier(item: &Item) -> Option<u32> {
    let labels = ["경로석 등급", "Waystone Tier"];
    let line = item
        .details
        .iter()
        .find(|d| labels.contains(&d.label.as_str()))?;
    line.value.split_whitespace().next()?.parse().ok()
}

fn cost(amount: Option<f64>) -> String {
    amount.map_or(String::new(), |a| format!(" (약 {a:.1}엑잘)"))
}

/// The highest tier that drops. More orbs are worth it only there.
const TOP_TIER: u32 = 15;
const MAX_MODS: usize = 6;

pub(crate) fn advise(item: &Item, orbs: Option<&OrbCosts>) -> Told {
    if !item.identified {
        let why = "감정하지 않아 위험한 옵션이 있는지 알 수 없습니다".to_owned();
        return (Action::Undecided, "감정 먼저", vec![why]);
    }
    let found = dangers(item);
    let danger = (!found.is_empty()).then(|| format!("위험한 옵션: {}", found.join(", ")));
    let alchemy = cost(orbs.map(|o| o.alchemy));
    let mods = count(item);
    let (label, mut reasons) = match item.rarity {
        _ if item.corrupted => (
            "그대로 사용",
            vec!["타락한 경로석에는 오브를 쓸 수 없습니다".to_owned()],
        ),
        Rarity::Normal if orbs.is_some_and(|o| o.alchemy <= o.two_mods) => (
            "연금술의 오브 추천",
            vec![format!(
                "진화와 확장의 오브보다 싸게 옵션 4개가 붙습니다{alchemy}"
            )],
        ),
        Rarity::Normal => (
            "진화 + 확장의 오브 추천",
            vec![
                format!("옵션 2개가 붙습니다{}", cost(orbs.map(|o| o.two_mods))),
                format!("서판 2개를 쓰거나 등급을 올릴 지도에는 연금술의 오브{alchemy}"),
            ],
        ),
        Rarity::Magic if mods == Some(1) => (
            "확장의 오브 추천",
            vec![format!(
                "옵션이 하나 더 붙습니다{}",
                cost(orbs.map(|o| o.augmentation))
            )],
        ),
        Rarity::Magic if danger.is_some() => (
            "그대로 사용",
            vec![format!(
                "연금술의 오브를 쓰면 옵션이 모두 바뀝니다{alchemy}"
            )],
        ),
        Rarity::Magic => (
            "그대로 사용",
            vec![format!(
                "서판 2개를 쓰거나 등급을 올릴 지도에는 연금술의 오브{alchemy}"
            )],
        ),
        Rarity::Rare if mods.is_some_and(|n| n >= MAX_MODS) => (
            "그대로 사용",
            vec!["서판 3개를 쓸 수 있지만 부활할 수 없습니다".to_owned()],
        ),
        Rarity::Rare if tier(item) == Some(TOP_TIER) && danger.is_none() => (
            "그대로 사용",
            vec![
                "엑잘티드 오브로 옵션 6개를 채우면 서판 3개를 쓰지만 부활할 수 없습니다".to_owned(),
            ],
        ),
        Rarity::Rare => (
            "그대로 사용",
            vec!["엑잘티드 오브는 15등급 경로석까지 아끼세요".to_owned()],
        ),
        _ => ("지도 입장", Vec::new()),
    };
    let (action, label) = match found.len() {
        0 => (Action::Keep, label),
        1 => (Action::Undecided, label),
        _ => (Action::Undecided, "주의해서 입장"),
    };
    if let Some(danger) = danger {
        reasons.insert(0, danger);
    }
    (action, label, reasons)
}
