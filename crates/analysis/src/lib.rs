//! Runs the three independent judgements and sums them up as one advised
//! action. The three results are never merged into a single number.

use build_fit::{BuildFitResult, Guide, Outlook, SlotComparison, Wearable};
use data_catalog::Catalog;
use domain::{Equipment, Item, Profile, Rarity};
use item_parser::ParseError;
use item_value::{Confidence, Grade, ItemValueResult};
use market::{MarketPriceResult, PriceObservation};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Action {
    Wear,
    SellReview,
    Keep,
    CraftReview,
    Discard,
    Undecided,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Advice {
    pub action: Action,
    pub label: String,
    /// The most important first, three at most.
    pub reasons: Vec<String>,
    /// What the recommended swap makes worse, the most important first.
    pub losses: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Analysis {
    pub item: Item,
    pub item_key: String,
    pub value: ItemValueResult,
    pub fit: BuildFitResult,
    pub market: MarketPriceResult,
    pub advice: Advice,
    /// The character it was compared with.
    pub profile_name: Option<String>,
    pub catalog_version: String,
}

/// A fitting set of low tiers scores well but seldom sells.
const MIN_SALE_QUALITY: f64 = 0.5;

pub struct Context<'a> {
    pub profile: Option<&'a Profile>,
    pub equipment: &'a Equipment,
    /// From the imported build file, for the slots this item fits.
    pub guide: Option<&'a Guide>,
}

/// `prices` receives the item's key and returns what the player recorded.
pub fn analyze(
    raw: &str,
    context: &Context,
    prices: impl FnOnce(&str) -> Vec<PriceObservation>,
) -> Result<Analysis, ParseError> {
    let catalog = Catalog::embedded();
    let item = item_parser::parse(raw)?;
    let item_key = market::item_key(&item);
    let value = item_value::evaluate(&item, catalog);
    let fit = build_fit::evaluate(
        &item,
        context.profile,
        context.equipment,
        catalog,
        context.guide,
    );
    let market = market::summarize(&prices(&item_key));
    let advice = advise(&item, &value, &fit, &market);
    Ok(Analysis {
        item,
        item_key,
        value,
        fit,
        market,
        advice,
        profile_name: context.profile.map(|p| p.name.clone()),
        catalog_version: catalog.version.clone(),
    })
}

fn advise(
    item: &Item,
    value: &ItemValueResult,
    fit: &BuildFitResult,
    market: &MarketPriceResult,
) -> Advice {
    let best = fit.slots.first();
    let outlook = best.map_or(Outlook::Unknown, |s| s.outlook);
    let price_note = match market {
        MarketPriceResult::Unknown => "시세 미확인. 거래소에서 직접 확인하세요".to_owned(),
        MarketPriceResult::Observed { .. } => "직접 기록한 가격이 있습니다".to_owned(),
    };

    let named = best
        .filter(|s| s.recommended)
        .map(|_| "빌드 파일의 메모에 이름이 있는 아이템입니다".to_owned());
    let not_better = match outlook {
        Outlook::Worse => Some("등록한 장비보다 낮습니다".to_owned()),
        Outlook::Similar => Some("등록한 장비와 비슷합니다".to_owned()),
        _ => None,
    };

    if let (Some(slot), Outlook::Same) = (best, outlook) {
        return advice(
            Action::Keep,
            vec![format!("{}에 등록한 장비입니다", slot.slot_label)],
        );
    }
    if let (Some(slot), Outlook::Better | Outlook::Mixed) = (best, outlook) {
        let (mut reasons, losses) = changes(slot);
        let action = if fit.wearable == Wearable::No {
            reasons.insert(0, fit.wear_notes[0].clone());
            Action::Keep
        } else if outlook == Outlook::Mixed {
            reasons.insert(0, slot.warnings.last().cloned().unwrap_or_default());
            Action::Undecided
        } else {
            Action::Wear
        };
        reasons.extend(named);
        return Advice {
            losses,
            ..advice(action, reasons)
        };
    }

    let ItemValueResult::Scored {
        grade,
        confidence,
        components,
        strengths,
        concerns,
        ..
    } = value
    else {
        let ItemValueResult::Withheld { reason } = value else {
            unreachable!("only two variants")
        };
        let mut reasons: Vec<String> = not_better.into_iter().chain(named).collect();
        if reasons.is_empty() {
            reasons.push(reason.trim_end_matches('.').to_owned());
        }
        if item.rarity == Rarity::Unique {
            reasons.push(price_note);
        }
        return advice(Action::Undecided, reasons);
    };

    let open = item.open_affixes().map_or(0, |(p, s)| p + s);
    let craftable = open >= 2 && !item.corrupted && !item.mirrored;
    let best_strengths = strengths.iter().take(2).cloned();
    match grade {
        Grade::A | Grade::B if components.quality < MIN_SALE_QUALITY => {
            advice(Action::Undecided, concerns.clone())
        }
        Grade::A | Grade::B if craftable => advice(
            Action::CraftReview,
            std::iter::once(format!("좋은 옵션에 빈 자리 {open}개"))
                .chain(best_strengths)
                .collect(),
        ),
        Grade::A | Grade::B => advice(
            Action::SellReview,
            best_strengths.chain([price_note]).collect(),
        ),
        Grade::D if *confidence == Confidence::Medium && outlook != Outlook::Unknown => {
            advice(Action::Discard, concerns.clone())
        }
        _ => {
            let missing = || {
                best.filter(|s| !s.missing.is_empty())
                    .map(|s| format!("비교하려면 필요: {}", s.missing.join(", ")))
            };
            let mut reasons: Vec<String> = not_better.or_else(missing).into_iter().collect();
            reasons.extend(named);
            reasons.extend(concerns.iter().take(2).cloned());
            advice(Action::Undecided, reasons)
        }
    }
}

fn advice(action: Action, mut reasons: Vec<String>) -> Advice {
    let label = match action {
        Action::Wear => "착용",
        Action::SellReview => "판매 검토",
        Action::Keep => "보관",
        Action::CraftReview => "제작 검토",
        Action::Discard => "분해·상점 후보",
        Action::Undecided => "판단 보류",
    };
    reasons.retain(|r| !r.is_empty());
    reasons.truncate(3);
    Advice {
        action,
        label: label.to_owned(),
        reasons,
        losses: Vec::new(),
    }
}

/// What the swap improves and what it makes worse, two lines each. The
/// comparison is already ordered by how much the build cares.
fn changes(slot: &SlotComparison) -> (Vec<String>, Vec<String>) {
    // Calculated skill damage says more than the weapon's printed numbers.
    let skills = slot
        .skill_damage
        .iter()
        .filter(|d| !d.boss)
        .filter_map(|d| {
            let percent = d.change()? * 100.0;
            // Less than this is not worth a line.
            (percent.abs() >= 0.5).then(|| {
                let sign = if percent > 0.0 { '+' } else { '−' };
                let text = format!("{} 피해 {sign}{:.0}%", d.skill, percent.abs());
                (percent, text)
            })
        });
    let printed = slot
        .weapon_dps
        .iter()
        .filter(|_| slot.skill_damage.is_empty());
    let dps = printed.map(|d| {
        let text = format!("무기 DPS {:.0} → {:.0}", d.before, d.after);
        (d.after - d.before, text)
    });
    let stats = slot.deltas.iter().map(|d| {
        let unit = if d.percent { "%" } else { "" };
        let sign = if d.change() > 0.0 { '+' } else { '−' };
        let text = format!("{} {sign}{}{unit}", d.label, trim(d.change().abs()));
        (d.change(), text)
    });
    let (up, down): (Vec<_>, Vec<_>) = skills
        .chain(dps)
        .chain(stats)
        .filter(|(change, _)| *change != 0.0)
        .partition(|(change, _)| *change > 0.0);
    let first_two = |list: Vec<(f64, String)>| list.into_iter().take(2).map(|(_, t)| t).collect();
    (first_two(up), first_two(down))
}

fn trim(n: f64) -> String {
    let text = format!("{n:.1}");
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}
