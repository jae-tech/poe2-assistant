//! What can still be done to an item: modifiers, quality, sockets, runes, and
//! whether corrupting it is a mistake.
//!
//! The rules and how they were checked are in docs/adr/0010-enhance.md. What
//! a step costs is not weighed.

mod augments;
mod weigh;

use build_fit::{Outlook, SlotComparison};
use data_catalog::{BuildType, Catalog};
use domain::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use weigh::Weigh;

/// The usual limit. Some items go beyond it on their own.
const MAX_QUALITY: f64 = 20.0;
/// Rerolling numbers is for gear that stays, not for levelling.
const REROLL_LEVEL: u32 = 65;
/// Rolls below this share of their range are worth another try.
const LOW_ROLL: f64 = 0.35;
/// Another rune has to be this much better before the old one is given up.
const CLEARLY_BETTER: f64 = 1.15;
const MAX_CHOICES: usize = 3;
/// What gives less than this share of the best choice is not shown.
const WORTH_SHOWING: f64 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EnhanceKind {
    Identify,
    Modifiers,
    Quality,
    Sockets,
    Augments,
}

/// One rune or soul core, or several that are equally good.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AugmentChoice {
    pub name: String,
    pub effect: String,
    /// What makes it fit this character.
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnhanceStep {
    pub kind: EnhanceKind,
    pub title: String,
    pub details: Vec<String>,
    /// The best first. Only for [`EnhanceKind::Augments`].
    pub choices: Vec<AugmentChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Corruption {
    pub verdict: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Enhancement {
    pub summary: String,
    /// False when the item is not worth the currency.
    pub worthwhile: bool,
    /// In the order to do them.
    pub steps: Vec<EnhanceStep>,
    pub corruption: Corruption,
}

/// What is known about the player and what the other judgements found.
#[derive(Default)]
pub struct Situation<'a> {
    pub profile: Option<&'a Profile>,
    /// From the build file's note, or else the chosen build type.
    pub build: Option<&'a BuildType>,
    pub slot: Option<&'a SlotComparison>,
    /// Good modifiers, whoever wears it.
    pub valuable: bool,
}

/// All tiers of one rune or soul core share a family. `None` for one whose
/// worth the app cannot tell.
pub fn augment_family(name: &str) -> Option<&'static str> {
    let known = augments::all().iter().find(|a| a.name == name)?;
    Some(&known.family)
}

/// `None` for what cannot be worn, and for flasks and jewels, which follow
/// other rules.
pub fn advise(item: &Item, now: &Situation, catalog: &Catalog) -> Option<Enhancement> {
    if item.class.slots().is_empty() || item.class.is_flask() || item.class == ItemClass::Jewel {
        return None;
    }
    let outlook = now.slot.map_or(Outlook::Unknown, |s| s.outlook);
    let in_use = matches!(outlook, Outlook::Same | Outlook::Better | Outlook::Mixed);
    let worthwhile = now.valuable || !matches!(outlook, Outlook::Worse | Outlook::Similar);
    let locked = locked(item);

    let weigh = Weigh::new(item, now, catalog);
    let mut steps = Vec::new();
    if !item.identified {
        steps.push(step(
            EnhanceKind::Identify,
            "감정하기",
            vec!["감정 주문서로 옵션을 확인한 뒤 다시 분석하세요.".to_owned()],
        ));
    } else if item.mirrored {
        // Nothing the app knows of works on a copy.
    } else {
        if locked.is_none() {
            steps.extend(modifiers(item, now, &weigh, worthwhile));
            steps.extend(quality(item, &weigh));
            steps.extend(sockets(item));
        }
        steps.extend(augments(item, now, &weigh, locked.is_none()));
    }

    let summary = match locked {
        Some(why) if steps.is_empty() => format!("{why} 아이템이라 더 강화할 수 없습니다."),
        Some(why) => format!("{why} 아이템이라 홈에 넣은 룬만 바꿀 수 있습니다."),
        None if steps.is_empty() => "지금 추천할 강화가 없습니다.".to_owned(),
        None if !worthwhile && outlook == Outlook::Worse => {
            "지금 장비보다 나쁜 아이템이라 강화하지 않는 편이 좋습니다.".to_owned()
        }
        None if !worthwhile => "지금 장비와 비슷해 강화 재화를 아끼는 편이 좋습니다.".to_owned(),
        None => "위에서부터 차례로 하세요.".to_owned(),
    };
    let corruption = corruption(item, locked, in_use, worthwhile && !steps.is_empty());
    Some(Enhancement {
        summary,
        worthwhile,
        steps,
        corruption,
    })
}

fn step(kind: EnhanceKind, title: impl Into<String>, details: Vec<String>) -> EnhanceStep {
    EnhanceStep {
        kind,
        title: title.into(),
        details,
        choices: Vec::new(),
    }
}

/// Why the usual currency no longer works on the item.
fn locked(item: &Item) -> Option<&'static str> {
    // The parser keeps the line it has no field for.
    let sanctified = || {
        let line = |l: &String| l == "축성" || l == "Sanctified";
        item.unknown_lines.iter().any(line)
    };
    if item.mirrored {
        Some("복제된")
    } else if item.corrupted {
        Some("타락한")
    } else if sanctified() {
        Some("축성된")
    } else {
        None
    }
}

fn modifiers(item: &Item, now: &Situation, weigh: &Weigh, worthwhile: bool) -> Option<EnhanceStep> {
    if !worthwhile {
        return None;
    }
    let step = |title: String, details: &[&str]| {
        let details = details.iter().map(|d| (*d).to_owned()).collect();
        Some(step(EnhanceKind::Modifiers, title, details))
    };
    match item.rarity {
        Rarity::Normal => step(
            "옵션 붙이기".to_owned(),
            &[
                "연금술의 오브를 쓰면 무작위 옵션 4개가 붙은 희귀 아이템이 됩니다.",
                "진화의 오브, 확장의 오브, 제왕의 오브를 차례로 쓰면 옵션을 하나씩 확인하며 올릴 수 있습니다.",
            ],
        ),
        Rarity::Magic => {
            let headed = item.mods.iter().all(|m| m.origin != ModOrigin::Unspecified);
            let full = headed && item.explicit_mods().count() >= 2;
            let regal = "제왕의 오브를 쓰면 지금 옵션을 유지한 채 희귀 아이템이 되고 옵션 1개가 더 붙습니다.";
            if full {
                step("희귀 아이템으로 올리기".to_owned(), &[regal])
            } else {
                step(
                    "옵션 채우고 희귀로 올리기".to_owned(),
                    &["옵션이 1개뿐이면 확장의 오브로 1개를 더 붙입니다.", regal],
                )
            }
        }
        Rarity::Rare | Rarity::Unique => {
            if let Some((prefix, suffix)) = item.open_affixes().filter(|(p, s)| p + s > 0) {
                let open = match (prefix, suffix) {
                    (p, 0) => format!("접두어 {p}개"),
                    (0, s) => format!("접미어 {s}개"),
                    (p, s) => format!("접두어 {p}개, 접미어 {s}개"),
                };
                return step(
                    format!("빈 옵션 {}개 채우기", prefix + suffix),
                    &[
                        &format!("{open}를 더 붙일 수 있습니다."),
                        "엑잘티드 오브를 쓸 때마다 무작위 옵션 1개가 붙습니다. 원하는 옵션을 고를 수는 없습니다.",
                    ],
                );
            }
            let level = now.profile.and_then(|p| p.stats.level);
            if level.is_some_and(|l| l < REROLL_LEVEL) || weigh.mean_roll()? >= LOW_ROLL {
                return None;
            }
            step(
                "옵션 수치 다시 정하기".to_owned(),
                &[
                    "쓸모 있는 옵션의 수치가 범위 안에서 낮은 편입니다.",
                    "신성한 오브는 모든 옵션의 수치를 무작위로 다시 정합니다. 지금보다 낮아질 수도 있습니다.",
                ],
            )
        }
        Rarity::Other => None,
    }
}

fn quality(item: &Item, weigh: &Weigh) -> Option<EnhanceStep> {
    let now = item.properties.quality.unwrap_or(0.0);
    if now >= MAX_QUALITY {
        return None;
    }
    let ratio = (1.0 + MAX_QUALITY / 100.0) / (1.0 + now / 100.0);
    let p = &item.properties;
    let (currency, effect) = if item.class.is_attack_weapon() {
        let (physical, total) = (p.physical_dps()?, p.weapon_dps()?);
        let after = total + physical * (ratio - 1.0);
        (
            "대장장이의 숫돌",
            format!("무기 DPS {total:.0} → 약 {after:.0}"),
        )
    } else if item.class.is_weapon() {
        if item.granted_skills.is_empty() {
            return None;
        }
        (
            "신비학자의 식각기",
            "아이템이 부여하는 스킬이 강해집니다.".to_owned(),
        )
    } else if item.class.is_armour() {
        let grown: Vec<String> = [
            ("방어도", p.armour),
            ("회피", p.evasion),
            ("에너지 보호막", p.energy_shield),
        ]
        .into_iter()
        .filter_map(|(label, value)| Some((label, value?)))
        .map(|(label, value)| format!("{label} {value:.0} → 약 {:.0}", value * ratio))
        .collect();
        if grown.is_empty() {
            return None;
        }
        ("방어구 장인의 고철", grown.join(", "))
    } else if matches!(item.class, ItemClass::Ring | ItemClass::Amulet) {
        // The label names the kind of quality, which the parser does not read.
        let has_kind = |l: &String| l.starts_with("퀄리티") || l.starts_with("Quality");
        if item.unknown_lines.iter().any(has_kind) {
            return None;
        }
        let (catalyst, label) = weigh.catalyst()?;
        (catalyst, format!("{label} 옵션의 수치가 올라갑니다."))
    } else {
        return None;
    };
    Some(step(
        EnhanceKind::Quality,
        "퀄리티 20%까지 올리기",
        vec![
            format!("사용할 화폐: {currency}. 지금 퀄리티는 {now:.0}%입니다."),
            effect,
        ],
    ))
}

/// How many sockets an ordinary item can be given.
fn socket_limit(class: ItemClass) -> u32 {
    match class {
        ItemClass::BodyArmour => 2,
        // Sceptres take runes, but not the orb that adds a socket.
        ItemClass::Sceptre => 0,
        c if c.is_weapon() && c.is_two_handed() => 2,
        c if c.is_weapon() || c.is_armour() => 1,
        _ => 0,
    }
}

fn sockets_to_add(item: &Item) -> u32 {
    socket_limit(item.class).saturating_sub(item.properties.sockets)
}

fn sockets(item: &Item) -> Option<EnhanceStep> {
    let add = sockets_to_add(item);
    (add > 0).then(|| {
        step(
            EnhanceKind::Sockets,
            format!("홈 {add}개 추가하기"),
            vec![format!(
                "숙련공의 오브 {add}개가 필요합니다. 이 종류의 아이템은 보통 홈이 {}개까지입니다.",
                socket_limit(item.class)
            )],
        )
    })
}

fn augments(item: &Item, now: &Situation, weigh: &Weigh, can_add: bool) -> Option<EnhanceStep> {
    let adding = if can_add { sockets_to_add(item) } else { 0 };
    let has = item.properties.sockets;
    if has + adding == 0 {
        return None;
    }
    let level = now
        .profile
        .and_then(|p| p.stats.level)
        .or(item.requirements.level.map(|r| r.value))
        .unwrap_or(1);
    let ranked = weigh.rank(augments::usable(item.class, level));
    let best = ranked.first()?.score;

    let in_place = || {
        item.mods
            .iter()
            .filter(|m| m.origin == ModOrigin::Rune)
            .flat_map(|m| &m.lines)
    };
    // Only the account page names each rune.
    let named = item.properties.socketed.len() as u32;
    let filled = named > 0 || in_place().next().is_some();
    let empty = has.saturating_sub(named) + adding;
    let mut details = Vec::new();
    let title = if !filled {
        format!("빈 홈 {}개에 룬 넣기", has + adding)
    } else if named > 0 && empty > 0 {
        format!("빈 홈 {empty}개에 룬 넣기")
    } else if adding > 0 {
        "추가한 홈에 룬 넣기".to_owned()
    } else if has > 1 && named == 0 {
        // Equal runes share one line, so the text does not say how many are in.
        details.push("홈이 모두 찼는지는 아이템 정보만으로 알 수 없습니다.".to_owned());
        "빈 홈이 있으면 룬 넣기".to_owned()
    } else {
        let current: Option<Vec<f64>> = in_place().map(|l| weigh.line(l)).collect();
        if best <= current?.iter().sum::<f64>() * CLEARLY_BETTER {
            return None;
        }
        "더 나은 룬으로 바꾸기".to_owned()
    };
    if has + adding > 1 {
        details.push("\"캐릭터당 1개\"라고 적히지 않은 룬은 여러 개 넣어도 됩니다.".to_owned());
    }
    details.push("한 번 넣으면 뺄 수 없고, 다른 것을 넣으면 원래 것은 사라집니다.".to_owned());
    if now.build.is_none() {
        details.push("빌드 파일이나 빌드 유형을 등록하면 빌드에 맞춰 추천합니다.".to_owned());
    }
    let mut out = step(EnhanceKind::Augments, title, details);
    out.choices = ranked
        .into_iter()
        .filter(|r| r.score >= best * WORTH_SHOWING)
        .take(MAX_CHOICES)
        .map(|r| r.choice)
        .collect();
    Some(out)
}

fn corruption(
    item: &Item,
    locked: Option<&'static str>,
    in_use: bool,
    unfinished: bool,
) -> Corruption {
    if let Some(why) = locked {
        let mut reasons = vec!["옵션, 퀄리티, 홈 수는 더 바꿀 수 없습니다.".to_owned()];
        if item.corrupted {
            reasons.push("타락한 아이템을 착용해도 불이익은 없습니다.".to_owned());
        }
        return Corruption {
            verdict: format!("이미 {why} 아이템입니다"),
            reasons,
        };
    }
    let verdict = if in_use {
        "타락시키지 마세요"
    } else if unfinished {
        "아직 타락시키지 마세요"
    } else {
        "잃어도 되는 아이템일 때만 타락시키세요"
    };
    let mut results = vec!["변화 없음", "옵션 변경", "타락 옵션 추가"];
    if item.class.is_attack_weapon() || item.class.is_armour() {
        results.push("홈 추가");
    }
    let mut reasons = vec![format!(
        "바알 오브의 결과는 고를 수 없습니다: {}.",
        results.join(", ")
    )];
    if in_use {
        reasons.push("쓸 장비인데 옵션이 나빠져도 되돌릴 수 없습니다.".to_owned());
    }
    if unfinished {
        reasons.push(
            "타락시킨 뒤에는 옵션, 퀄리티, 홈을 바꿀 수 없으니 위의 강화를 먼저 마치세요."
                .to_owned(),
        );
    }
    Corruption {
        verdict: verdict.to_owned(),
        reasons,
    }
}
