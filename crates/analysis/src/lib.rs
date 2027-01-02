//! Runs the three independent judgements and sums them up as one advised
//! action. The three results are never merged into a single number.

mod goods;
mod jewel;
mod waystone;

pub use goods::{PlannedGem, Usage};

use build_fit::{BuildFitResult, Guide, Outlook, SlotComparison, StatDelta, Wearable};
use data_catalog::Catalog;
use domain::{Equipment, Item, ItemClass, Profile, Rarity};
use enhance::{Enhancement, Situation};
use item_parser::ParseError;
use item_value::{Craft, Demand, Grade, ItemValueResult, Pointed, Potential, Resale};
use loot_filter::{FilterVerdict, Picked};
use market::{Estimate, GlobalPrice, ListedPrice, MarketPriceResult, OrbCosts, PriceObservation};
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
    /// Movement speed the recommended swap costs. Told beside the label and not
    /// again in `losses`.
    pub speed_loss: Option<String>,
    /// Resistances the recommended swap lowers to below their target. Told
    /// beside the label too.
    pub resistance_loss: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Analysis {
    pub item: Item,
    pub item_key: String,
    pub value: ItemValueResult,
    /// Whether others may want it. `None` for anything but rare equipment.
    pub resale: Option<Resale>,
    /// Whether it is worth more work. `None` for what has no places to fill.
    pub craft: Option<Craft>,
    /// What the player's item filter does with it. `None` for uniques and for
    /// what nobody wears.
    pub filter: Option<FilterVerdict>,
    pub fit: BuildFitResult,
    pub market: MarketPriceResult,
    /// What it costs on the global realm, for uniques and materials.
    pub global: Option<GlobalPrice>,
    /// What sellers of similar items ask, from the page the player opened.
    pub listed: Option<ListedPrice>,
    pub advice: Advice,
    /// For what nobody wears.
    pub usage: Option<Usage>,
    /// `None` for what cannot be worn.
    pub enhance: Option<Enhancement>,
    /// The character it was compared with.
    pub profile_name: Option<String>,
    pub catalog_version: String,
}

/// A unique's price is for an average one, so rolls beyond these are told.
const HIGH_ROLL: f64 = 0.8;
const LOW_ROLL: f64 = 0.2;
/// In exalted orbs. Below this, listing it is hardly worth the time.
const WORTH_SELLING: f64 = 1.0;
const WORSE: &str = "지금 장비보다 나쁩니다";

pub struct Context<'a> {
    pub profile: Option<&'a Profile>,
    pub equipment: &'a Equipment,
    /// From the imported build file, for the slots this item fits. For an
    /// augment, all slots.
    pub guide: Option<&'a Guide>,
    /// All gems of the build file, for gems.
    pub gems: Option<&'a [PlannedGem]>,
    pub global: Option<GlobalPrice>,
    pub filter: Option<FilterVerdict>,
    /// For waystones.
    pub orbs: Option<OrbCosts>,
    /// What listings like it ask for, once the player looked them up.
    pub listed: Option<ListedPrice>,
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
    let filter = context.filter.clone();
    let pointed = filter.as_ref().and_then(|f| f.picked.as_ref());
    let pointed = pointed.map(|p| match p {
        Picked::Mods(at) => Pointed::Mods(at),
        Picked::Base => Pointed::Base,
    });
    let mut resale = item_value::resale(&item, pointed);
    let fit = build_fit::evaluate(
        &item,
        context.profile,
        context.equipment,
        catalog,
        context.guide,
    );
    let market = market::summarize(&prices(&item_key));
    let global = context.global.clone();
    let usage = (item.goods).map(|kind| goods::usage(&item, kind, global.as_ref()));
    let listed = context.listed.clone();
    let estimate = listed.as_ref().and_then(|l| l.estimate.as_ref());
    let price_note = match estimate {
        Some(e) => asked(e),
        None => price_note(global.as_ref(), &market),
    };
    let craft = item_value::craft(&item, catalog);
    let advice = match (&usage, item.goods) {
        (Some(usage), Some(kind)) => goods::advise(&item, kind, usage, context, &price_note),
        _ => advise(&Judged {
            item: &item,
            value: &value,
            resale: resale.as_ref(),
            craft: craft.as_ref(),
            fit: &fit,
            doubt: doubt(&item, &market, estimate, catalog),
            listed: estimate.is_some(),
            price_note,
            global: global.as_ref(),
        }),
    };
    // Only what is neither for sale nor better than the worn item can go.
    if let Some(r) = resale.as_mut().filter(|_| advice.action == Action::Discard) {
        r.label = "버려도 됨".to_owned();
    }
    let enhance = enhance_advice(&item, context, &value, &fit);
    Ok(Analysis {
        item,
        item_key,
        value,
        resale,
        craft,
        filter,
        fit,
        market,
        global,
        listed,
        advice,
        usage,
        enhance,
        profile_name: context.profile.map(|p| p.name.clone()),
        catalog_version: catalog.version.clone(),
    })
}

fn enhance_advice(
    item: &Item,
    context: &Context,
    value: &ItemValueResult,
    fit: &BuildFitResult,
) -> Option<Enhancement> {
    let catalog = Catalog::embedded();
    let slot = fit.slots.first();
    let noted = slot
        .and_then(|s| context.guide?.slots.get(&s.slot))
        .filter(|g| !g.wants.is_empty())
        .map(build_fit::wanted);
    let chosen = context
        .profile
        .and_then(|p| catalog.rules.build_type(p.build_type.as_deref()?));
    let valuable = matches!(
        value,
        ItemValueResult::Scored {
            grade: Grade::A | Grade::B,
            ..
        }
    );
    let situation = Situation {
        profile: context.profile,
        build: noted.as_ref().or(chosen),
        slot,
        valuable,
    };
    enhance::advise(item, &situation, catalog)
}

fn price_note(global: Option<&GlobalPrice>, market: &MarketPriceResult) -> String {
    match (global, market) {
        (Some(g), _) => format!("글로벌 시세는 {}입니다", g.text()),
        (None, MarketPriceResult::Unknown) => {
            "시세 정보가 없으니 거래소에서 확인해 보세요".to_owned()
        }
        (None, MarketPriceResult::Observed { .. }) => "기록해 둔 가격이 있습니다".to_owned(),
    }
}

/// Everything the advice rests on.
struct Judged<'a> {
    item: &'a Item,
    value: &'a ItemValueResult,
    resale: Option<&'a Resale>,
    craft: Option<&'a Craft>,
    fit: &'a BuildFitResult,
    /// Why it should not simply be thrown away.
    doubt: Option<String>,
    price_note: String,
    /// `price_note` is about items like this one.
    listed: bool,
    global: Option<&'a GlobalPrice>,
}

/// What nobody seems to buy can still be what one build is made of, and once
/// it is gone it cannot be had back.
fn doubt(
    item: &Item,
    market: &MarketPriceResult,
    estimate: Option<&Estimate>,
    catalog: &Catalog,
) -> Option<String> {
    if *market != MarketPriceResult::Unknown {
        return Some("기록해 둔 가격이 있습니다".to_owned());
    }
    // Real listings say more than the guesses below, either way.
    if let Some(e) = estimate {
        return (e.low_exalted >= WORTH_SELLING).then(|| asked(e));
    }
    if item.rarity != Rarity::Rare || item.class == ItemClass::Jewel {
        return None;
    }
    let finds = item_value::rare_finds(item, catalog);
    let finds = finds.into_iter().take(2).collect::<Vec<_>>();
    (!finds.is_empty()).then(|| format!("버리기 전에 거래소에서 확인할 옵션: {}", finds.join(", ")))
}

fn asked(estimate: &Estimate) -> String {
    let text = estimate.text();
    format!("비슷한 매물의 판매 희망가: {text}")
}

fn roll_note(item: &Item) -> Option<String> {
    let roll = item_value::unique_roll(item)?;
    let percent = (roll * 100.0).round();
    if roll >= HIGH_ROLL {
        Some(format!(
            "옵션 수치가 범위의 {percent}%로 높아 시세보다 비쌀 수 있습니다"
        ))
    } else if roll <= LOW_ROLL {
        Some(format!(
            "옵션 수치가 범위의 {percent}%로 낮아 시세보다 쌀 수 있습니다"
        ))
    } else {
        None
    }
}

/// Nothing is left to decide about an item that loses to the worn one and is
/// neither for sale, for crafting nor for the vendor.
fn advise(j: &Judged) -> Advice {
    let mut out = weigh(j);
    let worse = (j.fit.slots.first()).is_some_and(|s| s.outlook == Outlook::Worse);
    if worse && out.action == Action::Undecided && j.item.class != ItemClass::Jewel {
        out.action = Action::Keep;
        out.label = "지금 장비 유지".to_owned();
        let why = WORSE.to_owned();
        if !out.reasons.contains(&why) {
            out.reasons.insert(0, why);
            out.reasons.truncate(3);
        }
    }
    out
}

fn weigh(j: &Judged) -> Advice {
    let Judged {
        item,
        value,
        resale,
        craft,
        fit,
        global,
        ..
    } = *j;
    let price_note = j.price_note.clone();
    let best = fit.slots.first();
    let outlook = best.map_or(Outlook::Unknown, |s| s.outlook);

    let named = best
        .filter(|s| s.recommended)
        .map(|_| "빌드 파일에서 추천하는 아이템입니다".to_owned());
    let not_better = match outlook {
        Outlook::Worse if item.class == ItemClass::Jewel => {
            Some("등록한 주얼보다 나쁩니다".to_owned())
        }
        Outlook::Worse => Some(WORSE.to_owned()),
        Outlook::Similar => Some("지금 장비와 비슷합니다".to_owned()),
        _ => None,
    };

    if let (Some(slot), Outlook::Same) = (best, outlook) {
        let reason = match item.class {
            ItemClass::Jewel => format!("{}에 등록한 주얼입니다", slot.slot_label),
            _ => format!("{} 부위에 등록한 장비입니다", slot.slot_label),
        };
        let reasons = std::iter::once(reason).chain(slot.reasons.iter().cloned());
        return Advice {
            label: "착용 중".to_owned(),
            ..advice(Action::Keep, reasons.collect())
        };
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
        if item.class == ItemClass::Jewel {
            // Several are worn, so which one goes matters most.
            reasons.insert(0, format!("교체할 주얼: {}", slot.replaces.join(", ")));
        }
        reasons.extend(named);
        reasons.extend(slot.reasons.iter().cloned());
        return Advice {
            losses,
            speed_loss: slot.deltas.iter().find(|d| is_slower(d)).map(stat_line),
            resistance_loss: resistance_loss(slot),
            ..advice(action, reasons)
        };
    }

    if let Some(slot) = best.filter(|s| s.slot.is_flask() && item.rarity != Rarity::Unique) {
        return flask(slot, not_better, value);
    }

    if let (Some(slot), Some(own)) = (best, &fit.jewel)
        && item.rarity != Rarity::Unique
    {
        return jewel::jewel(item, own, slot, resale, price_note);
    }

    let craft = craft.filter(|c| c.potential == Potential::High);
    let more_work = craft.map(|c| {
        let addable = c.addable.iter().take(2).cloned().collect::<Vec<_>>();
        format!("더 붙일 수 있는 옵션: {}", addable.join(", "))
    });
    // What it sells for now is certain, and what it may become is not.
    if let Some(r) = resale.filter(|r| r.demand == Demand::High) {
        let found = r.found.iter().take(3).cloned().collect::<Vec<_>>();
        let wanted = format!("많이 찾는 옵션: {}", found.join(", "));
        let last = more_work.filter(|_| !j.listed).unwrap_or(price_note);
        let reasons = not_better.into_iter().chain([wanted, last]);
        return advice(Action::SellReview, reasons.collect());
    }

    let unwanted = resale.filter(|r| r.demand == Demand::None && craft.is_none());
    if let (Some(r), Some(worse), None) = (unwanted, &not_better, &named) {
        // Not being wanted is a guess, so anything that speaks against it wins.
        return match &j.doubt {
            None => advice(Action::Discard, vec![worse.clone(), r.reason.clone()]),
            Some(doubt) => advice(Action::Undecided, vec![worse.clone(), doubt.clone()]),
        };
    }

    let ItemValueResult::Scored {
        grade,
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
        if item.rarity == Rarity::Unique || global.is_some() {
            reasons.push(price_note);
            reasons.extend(roll_note(item));
        }
        return advice(Action::Undecided, reasons);
    };

    let best_strengths = strengths.iter().take(2).cloned();
    match grade {
        _ if let Some(c) = craft => advice(
            Action::CraftReview,
            std::iter::once(c.reason.clone())
                .chain(more_work)
                .chain(best_strengths)
                .collect(),
        ),
        // Good modifiers that few buyers look for together.
        Grade::A | Grade::B => {
            let resale = resale.map(|r| r.reason.clone());
            let reasons = not_better.into_iter().chain(best_strengths).chain(resale);
            advice(Action::Undecided, reasons.collect())
        }
        _ => {
            let missing = || {
                best.filter(|s| !s.missing.is_empty())
                    .map(|s| format!("비교에 필요한 정보: {}", s.missing.join(", ")))
            };
            // Another kind of weapon cannot be compared by numbers alone.
            let warning = || {
                let warning = best.and_then(|s| s.warnings.last());
                warning.map(|w| w.trim_end_matches('.').to_owned())
            };
            let why = not_better.or_else(missing).or_else(warning);
            let mut reasons: Vec<String> = why.into_iter().chain(named).collect();
            reasons.extend(concerns.iter().take(2).cloned());
            if reasons.is_empty() {
                reasons.extend(resale.map(|r| r.reason.clone()));
            }
            advice(Action::Undecided, reasons)
        }
    }
}

/// A flask or charm that is not better. Nobody pays much for one, so there is
/// nothing to say but what to wear.
fn flask(slot: &SlotComparison, not_better: Option<String>, value: &ItemValueResult) -> Advice {
    let more = slot.reasons.iter().cloned();
    if let Some(why) = not_better {
        return Advice {
            label: "지금 것 유지".to_owned(),
            losses: changes(slot).1,
            ..advice(Action::Keep, std::iter::once(why).chain(more).collect())
        };
    }
    let why = match value {
        _ if !slot.missing.is_empty() => {
            format!("비교에 필요한 정보: {}", slot.missing.join(", "))
        }
        ItemValueResult::Withheld { reason } => reason.trim_end_matches('.').to_owned(),
        ItemValueResult::Scored { .. } => String::new(),
    };
    let reasons = std::iter::once(why).chain(more).collect();
    advice(Action::Undecided, reasons)
}

fn advice(action: Action, mut reasons: Vec<String>) -> Advice {
    let label = match action {
        Action::Wear => "착용 추천",
        Action::SellReview => "판매해 볼 만함",
        Action::Keep => "보관 추천",
        Action::CraftReview => "제작해 볼 만함",
        Action::Discard => "분해 또는 상점 판매",
        Action::Undecided => "판단 보류",
    };
    reasons.retain(|r| !r.is_empty());
    reasons.truncate(3);
    Advice {
        action,
        label: label.to_owned(),
        reasons,
        losses: Vec::new(),
        speed_loss: None,
        resistance_loss: None,
    }
}

fn is_slower(d: &StatDelta) -> bool {
    d.stat == "movement_speed" && d.change() < 0.0
}

/// `None` where missing the target is the first reason already.
fn resistance_loss(slot: &SlotComparison) -> Option<String> {
    let lines = slot.below_target.iter();
    let lines: Vec<_> = lines
        .map(|d| format!("{} {:.0}% → {:.0}%", d.label, d.before, d.after))
        .collect();
    (slot.outlook == Outlook::Better && !lines.is_empty()).then(|| lines.join(", "))
}

fn stat_line(d: &StatDelta) -> String {
    let unit = if d.percent { "%" } else { "" };
    let sign = if d.change() > 0.0 { '+' } else { '−' };
    format!("{} {sign}{}{unit}", d.label, trim(d.change().abs()))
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
    let told = |d: &StatDelta| {
        slot.outlook == Outlook::Better && slot.below_target.iter().any(|b| b.stat == d.stat)
    };
    let stats = slot
        .deltas
        .iter()
        .filter(|d| d.matters && !is_slower(d) && !told(d))
        .map(|d| (d.change(), stat_line(d)));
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
