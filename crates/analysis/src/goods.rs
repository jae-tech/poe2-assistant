//! What an item that nobody wears is good for.
//!
//! The game already says on the item what it does, so that text is shown as
//! it is. The app adds only what the item cannot know: the build and the
//! registered equipment.

use crate::{Action, Advice, Context, advice, enhance_advice, waystone};
use data_catalog::Catalog;
use domain::*;
use enhance::EnhanceKind;
use market::GlobalPrice;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A gem of the build file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlannedGem {
    pub name: String,
    pub min_level: u32,
    pub max_level: u32,
    /// The skill it supports, for support gems.
    pub supports: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Usage {
    pub kind: GoodsKind,
    /// The game's words: numbers of the item, then what it does.
    pub effects: Vec<String>,
    /// What the whole stack costs. `None` for a single item.
    pub total: Option<String>,
}

pub fn usage(item: &Item, kind: GoodsKind, global: Option<&GlobalPrice>) -> Usage {
    let details = item.details.iter();
    Usage {
        kind,
        effects: details
            .map(|d| format!("{}: {}", d.label, d.value))
            .chain(item.about.iter().cloned())
            .collect(),
        total: global.filter(|_| item.stack() > 1).map(|g| {
            let all = GlobalPrice {
                amount: g.amount * f64::from(item.stack()),
                ..g.clone()
            };
            format!("{}개 합계 {}", item.stack(), all.text())
        }),
    }
}

pub fn advise(
    item: &Item,
    kind: GoodsKind,
    usage: &Usage,
    context: &Context,
    price_note: &str,
) -> Advice {
    let (action, label, mut reasons) = match kind {
        GoodsKind::Currency => (Action::Keep, "제작 또는 거래에 사용", does(item)),
        GoodsKind::Omen => (Action::Keep, "제작 또는 사냥에 사용", does(item)),
        GoodsKind::Augment => augment(item, context),
        GoodsKind::SkillGem | GoodsKind::SupportGem => gem(item, context),
        GoodsKind::UncutSkillGem | GoodsKind::UncutSpiritGem => uncut(context, false),
        GoodsKind::UncutSupportGem => uncut(context, true),
        GoodsKind::Waystone => waystone::advise(item, context.orbs.as_ref()),
        GoodsKind::Tablet => (
            Action::Keep,
            "지도에 효과를 더할 때 사용",
            tablet(item, context),
        ),
        GoodsKind::MapFragment | GoodsKind::PinnacleKey | GoodsKind::Breachstone => {
            (Action::Keep, "특별한 전투에 입장", does(item))
        }
        GoodsKind::VaultKey => (Action::Keep, "금고실 열기", does(item)),
        GoodsKind::Logbook => (Action::Keep, "탐험 지역에 입장", does(item)),
        GoodsKind::TrialKey => (Action::Keep, "전직 시련에 입장", does(item)),
        GoodsKind::Relic => (
            Action::Keep,
            "세케마의 시련에서 사용",
            vec!["유물 제단에 올리면 시련 안에서만 효과가 있습니다".to_owned()],
        ),
        GoodsKind::Quest => (
            Action::Keep,
            "버리지 마세요",
            std::iter::once("퀘스트에 쓰는 아이템입니다".to_owned())
                .chain(does(item))
                .collect(),
        ),
        GoodsKind::Piece => (Action::Keep, "모아서 사용", does(item)),
        GoodsKind::Wombgift | GoodsKind::Incubator | GoodsKind::DivinationCard => {
            (Action::Keep, "보상으로 교환", does(item))
        }
        GoodsKind::Unknown => (
            Action::Undecided,
            "모르는 종류",
            vec!["앱이 아직 모르는 종류라 아이템 설명만 보여 드립니다".to_owned()],
        ),
    };
    // A quest item cannot be traded, and what to use on a waystone needs the room.
    if kind != GoodsKind::Quest && (kind != GoodsKind::Waystone || context.global.is_some()) {
        reasons.truncate(2);
        reasons.push(match &usage.total {
            Some(total) => format!("글로벌 시세는 {total}입니다"),
            None => price_note.to_owned(),
        });
    }
    Advice {
        label: label.to_owned(),
        ..advice(action, reasons)
    }
}

pub(crate) type Told = (Action, &'static str, Vec<String>);

/// The first sentence is the effect; how to use it comes after.
fn does(item: &Item) -> Vec<String> {
    item.about.iter().take(1).cloned().collect()
}

/// The published price is that of the kind, whatever is on this one.
fn tablet(item: &Item, context: &Context) -> Vec<String> {
    let rolled = matches!(item.rarity, Rarity::Magic | Rarity::Rare);
    if rolled && context.global.is_some() {
        return vec![
            "옵션이 좋으면 시세보다 비싸니 거래소에서 비슷한 매물을 확인하세요".to_owned(),
        ];
    }
    does(item)
}

/// Asks the enhancement of every registered item whether it wants this one.
fn augment(item: &Item, context: &Context) -> Told {
    let label = "장비 홈에 사용";
    let Some(family) = enhance::augment_family(&item.base) else {
        let why = "효과를 수치로 비교할 수 없는 증강물입니다".to_owned();
        return (Action::Undecided, label, vec![why]);
    };
    if context.equipment.is_empty() {
        let why = "착용 중인 장비를 등록하면 어디에 넣을지 알려 드립니다".to_owned();
        return (Action::Undecided, label, vec![why]);
    }
    let catalog = Catalog::embedded();
    let (mut places, mut better) = (Vec::new(), None);
    for (slot, worn) in context.equipment {
        let value = item_value::evaluate(worn, catalog);
        let fit = build_fit::evaluate(
            worn,
            context.profile,
            context.equipment,
            catalog,
            context.guide,
        );
        let enhance = enhance_advice(worn, context, &value, &fit);
        let steps = enhance.into_iter().flat_map(|e| e.steps);
        let choices = steps
            .filter(|s| s.kind == EnhanceKind::Augments)
            .flat_map(|s| s.choices);
        // Equal ones share a choice: "가, 나 중 하나".
        let names: Vec<String> = choices
            .flat_map(|c| {
                let all = c.name.trim_end_matches(" 중 하나").split(", ");
                all.map(str::to_owned).collect::<Vec<_>>()
            })
            .collect();
        if names.contains(&item.base) {
            places.push(slot.label_ko());
        } else if let Some(name) = names
            .into_iter()
            .find(|n| enhance::augment_family(n) == Some(family))
        {
            places.push(slot.label_ko());
            better = Some(name);
        }
    }
    if places.is_empty() {
        let why = "등록한 장비에는 더 어울리는 룬이 있거나 넣을 홈이 없습니다".to_owned();
        return (Action::Undecided, "지금 장비에는 추천하지 않음", vec![why]);
    }
    let places = format!("추천 부위: {}", places.join(", "));
    match better {
        // Putting this one in would waste the socket.
        Some(name) => {
            let why = format!("지금 레벨에는 {name}까지 쓸 수 있습니다");
            (Action::Undecided, "더 높은 등급 추천", vec![places, why])
        }
        None => {
            let care = "한 번 넣으면 뺄 수 없습니다".to_owned();
            (Action::Wear, "내 장비에 사용 추천", vec![places, care])
        }
    }
}

/// Without the tier at the end: `잔혹함 II` is the same family as `잔혹함 I`.
fn family(name: &str) -> &str {
    let tier = |t: &str| !t.is_empty() && t.chars().all(|c| matches!(c, 'I' | 'V' | 'X'));
    match name.rsplit_once(' ') {
        Some((rest, last)) if tier(last) => rest,
        _ => name,
    }
}

fn is_korean(text: &str) -> bool {
    text.chars().any(|c| ('가'..='힣').contains(&c))
}

fn gem(item: &Item, context: &Context) -> Told {
    let Some(gems) = context.gems.filter(|g| !g.is_empty()) else {
        let why = "빌드 파일을 등록하면 내 빌드에 쓰는 젬인지 알려 드립니다".to_owned();
        return (Action::Undecided, "판단 보류", vec![why]);
    };
    let name = item.base.trim();
    let exact: Vec<&PlannedGem> = gems.iter().filter(|g| g.name == name).collect();
    let related = gems.iter().filter(|g| family(&g.name) == family(name));
    let found: Vec<&PlannedGem> = if exact.is_empty() {
        related.collect()
    } else {
        exact
    };
    let Some(first) = found.first() else {
        // A name the word list does not have cannot be looked for.
        if gems.iter().any(|g| is_korean(&g.name) != is_korean(name)) {
            let why = "빌드 파일에 이름을 읽지 못한 젬이 있어 확인하지 못했습니다".to_owned();
            return (Action::Undecided, "판단 보류", vec![why]);
        }
        let why = "빌드 파일에 없는 젬입니다".to_owned();
        return (Action::Undecided, "내 빌드에는 쓰지 않음", vec![why]);
    };

    let mut reasons = Vec::new();
    if first.name != name {
        reasons.push(format!("빌드 파일에 있는 젬: {}", first.name));
    }
    let mut skills: Vec<&str> = found.iter().filter_map(|g| g.supports.as_deref()).collect();
    skills.dedup();
    if !skills.is_empty() {
        reasons.push(format!("연결할 스킬: {}", skills.join(", ")));
    }
    let level = context.profile.and_then(|p| p.stats.level);
    let now = level.map(|l| {
        let used = |g: &&PlannedGem| (g.min_level..=g.max_level).contains(&l);
        (l, found.iter().any(used))
    });
    match now {
        Some((_, true)) => {
            reasons.insert(0, "지금 레벨에 쓰는 젬입니다".to_owned());
            (Action::Wear, "내 빌드에 사용", reasons)
        }
        Some((l, false)) if found.iter().all(|g| g.max_level < l) => {
            reasons.insert(0, "지금 레벨에는 더 이상 쓰지 않습니다".to_owned());
            (Action::Undecided, "내 빌드에서 쓰던 젬", reasons)
        }
        Some((l, false)) => {
            let later = found.iter().map(|g| g.min_level).filter(|m| *m > l);
            let from = later.min().unwrap_or(first.min_level);
            reasons.insert(0, format!("레벨 {from}부터 쓰는 젬입니다"));
            (Action::Keep, "나중에 쓸 젬", reasons)
        }
        None => (Action::Keep, "내 빌드에 사용", reasons),
    }
}

fn uncut(context: &Context, support: bool) -> Told {
    let label = "젬으로 만들기";
    let level = context.profile.and_then(|p| p.stats.level);
    let (Some(gems), Some(level)) = (context.gems, level) else {
        let why = "빌드 파일과 캐릭터 레벨을 등록하면 만들 젬을 알려 드립니다".to_owned();
        return (Action::Keep, label, vec![why]);
    };
    let mut names: Vec<&str> = Vec::new();
    for g in gems {
        let used = (g.min_level..=g.max_level).contains(&level);
        if used && g.supports.is_some() == support && !names.contains(&g.name.as_str()) {
            names.push(&g.name);
        }
    }
    if names.is_empty() {
        let why = "빌드 파일에 지금 레벨에 쓰는 젬이 없습니다".to_owned();
        return (Action::Keep, label, vec![why]);
    }
    let more = names.len().saturating_sub(4);
    names.truncate(4);
    let mut list = names.join(", ");
    if more > 0 {
        list.push_str(&format!(" 외 {more}개"));
    }
    (
        Action::Keep,
        label,
        vec![format!("빌드에서 쓰는 젬: {list}")],
    )
}
