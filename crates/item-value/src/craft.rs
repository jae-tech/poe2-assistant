//! Whether a rare item is worth more work: what is good on it already, and what
//! the free places could still take at its item level. Neither the chance nor
//! the cost of hitting it is known, so nothing here promises a profit.

use crate::{EFFECTIVE_WEIGHT, HIGH, Judged, WASTED_PLACE, weight};
use data_catalog::pool::{Pool, Room, Side};
use data_catalog::{BuildType, Catalog};
use domain::{Item, Rarity};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Potential {
    High,
    Some,
    None,
    /// The text does not say enough.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Craft {
    pub potential: Potential,
    /// The verdict in the player's words.
    pub label: String,
    pub reason: String,
    /// What the free places could take, the most wanted first.
    pub addable: Vec<String>,
}

const LISTED: usize = 4;
/// Builds that the item suits nearly as well as the best one.
const SUITS: f64 = 0.9;

fn verdict(potential: Potential, reason: String, addable: Vec<String>) -> Craft {
    let label = match potential {
        Potential::High => "높음",
        Potential::Some => "보통",
        Potential::None => "낮음",
        Potential::Unknown => "판단 보류",
    };
    Craft {
        potential,
        label: label.to_owned(),
        reason,
        addable,
    }
}

/// `None` for what has no free places to fill, such as uniques and flasks.
pub fn craft(item: &Item, catalog: &Catalog) -> Option<Craft> {
    if item.rarity != Rarity::Rare || !Pool::embedded().covers(item) {
        return None;
    }
    let no = |reason: &str| Some(verdict(Potential::None, reason.to_owned(), vec![]));
    let unsure = |reason: &str| Some(verdict(Potential::Unknown, reason.to_owned(), vec![]));
    if !item.identified {
        return unsure("미확인 아이템입니다");
    }
    if item.corrupted {
        return no("타락한 아이템이라 더 제작할 수 없습니다");
    }
    if item.mirrored {
        return no("복제된 아이템이라 더 제작할 수 없습니다");
    }
    let Some((prefixes, suffixes)) = item.open_affixes() else {
        return unsure("복사한 정보에 접두어와 접미어 구분이 없습니다");
    };
    if prefixes + suffixes == 0 {
        return no("옵션 자리가 모두 찼습니다");
    }
    if item.item_level.is_none() {
        return unsure("아이템 레벨을 알 수 없습니다");
    }

    let mods: Vec<Judged> = item.explicit_mods().map(|m| Judged::new(item, m)).collect();
    let builds = &catalog.rules.build_types;
    let worth = |b: &BuildType| mods.iter().map(|j| j.worth(Some(b), catalog)).sum::<f64>();
    // The first of equals, which are the common builds.
    let build = builds
        .iter()
        .rev()
        .max_by(|a, b| worth(a).total_cmp(&worth(b)));
    let wanted = |j: &&Judged| weight(j.of, build, catalog) >= EFFECTIVE_WEIGHT;
    let good = mods.iter().filter(wanted).filter(|j| j.height() >= HIGH);
    let good = good.count();
    let wasted = mods
        .iter()
        .filter(|j| weight(j.of, build, catalog) < WASTED_PLACE || j.height() < WASTED_PLACE);
    let wasted = wasted.count();

    // Life and resistances suit many builds, and any of them may go on.
    let most = build.map_or(0.0, worth);
    let suited: Vec<_> = (builds.iter())
        .filter(|b| worth(b) >= most * SUITS)
        .collect();
    let value = |r: &Room| {
        let weights = suited.iter().flat_map(|b| {
            let stats = r.stats.iter();
            stats.map(|s| catalog.rules.weight(Some(b), s))
        });
        weights.fold(0.0, f64::max)
    };
    let mut room = Pool::embedded().room(item);
    room.retain(|r| value(r) >= EFFECTIVE_WEIGHT);
    room.sort_by(|a, b| value(b).total_cmp(&value(a)));
    let mut addable: Vec<String> = Vec::new();
    for r in &room {
        let labels = r.stats.iter().filter_map(|s| catalog.stat(s));
        let label = labels.map(|s| s.label.as_str()).collect::<Vec<_>>();
        let label = label.join("·");
        if !addable.contains(&label) {
            addable.push(label);
        }
    }
    addable.truncate(LISTED);
    if addable.is_empty() {
        return no("남은 자리에 붙을 만한 유효 옵션이 없습니다");
    }
    if good == 0 {
        return no("제작을 이어 갈 만큼 수치가 높은 유효 옵션이 없습니다");
    }
    let places = [(Side::Prefix, prefixes), (Side::Suffix, suffixes)];
    let places = places.iter().filter(|(_, n)| *n > 0);
    let places: Vec<String> = places
        .map(|(side, n)| match side {
            Side::Prefix => format!("빈 접두어 {n}개"),
            Side::Suffix => format!("빈 접미어 {n}개"),
        })
        .collect();
    let mut reason = format!("수치가 높은 유효 옵션 {good}개, {}", places.join(", "));
    let full = room.iter().filter(|r| r.full).count();
    if full * 2 < room.len() {
        reason.push_str(". 아이템 레벨이 낮아 최고 등급은 대부분 붙지 않습니다");
    }
    let high = good >= 2 && wasted <= 1 && prefixes + suffixes >= 2;
    let potential = if high {
        Potential::High
    } else {
        Potential::Some
    };
    Some(verdict(potential, reason, addable))
}
