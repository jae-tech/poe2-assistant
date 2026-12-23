//! What to do with a jewel that does not clearly beat a registered one.
//!
//! Several jewels are worn at once and sockets may be empty, which the app
//! cannot see. So a jewel can be worth wearing without a comparison.

use crate::{Action, Advice, advice, changes};
use build_fit::{JewelFit, JewelUse, Outlook, SlotComparison};
use domain::Item;
use item_value::{Demand, Resale};

/// In good modifiers. From here on a jewel is worth a socket.
const WORTH_WEARING: f64 = 1.5;
/// Below this the build gains next to nothing.
const USELESS: f64 = 0.5;

pub fn jewel(
    item: &Item,
    fit: &JewelFit,
    slot: &SlotComparison,
    resale: Option<&Resale>,
    price_note: String,
) -> Advice {
    let compared = match slot.outlook {
        Outlook::Worse => Some("등록한 주얼보다 나쁩니다".to_owned()),
        Outlook::Similar => Some("등록한 주얼과 비슷합니다".to_owned()),
        _ => None,
    };
    if !item.identified {
        let why = "감정한 뒤 다시 복사하면 판단할 수 있습니다".to_owned();
        return advice(Action::Undecided, vec![why]);
    }
    let helpful = helpful(fit);

    let wanted = resale.filter(|r| r.demand == Demand::High).map(|r| {
        let found = r.found.iter().take(3).cloned().collect::<Vec<_>>();
        format!("많이 찾는 옵션: {}", found.join(", "))
    });
    // A jewel for the own build is worth more than its price.
    let own = compared.is_none() && fit.worth >= WORTH_WEARING;
    if let Some(wanted) = wanted.clone().filter(|_| !own) {
        let reasons = compared.into_iter().chain([wanted, price_note]);
        return advice(Action::SellReview, reasons.collect());
    }
    if fit.lines.iter().any(|l| l.per_passive) {
        let mut reasons = vec!["반경 안의 패시브 수에 따라 효과가 달라집니다".to_owned()];
        reasons.extend(helpful);
        return advice(Action::Undecided, reasons);
    }
    if !fit.known_build {
        let why = "빌드 파일이나 빌드 유형을 등록하면 내 빌드에 맞는지 알려 드립니다";
        return advice(Action::Undecided, vec![why.to_owned()]);
    }

    let unwanted = resale.filter(|r| r.demand == Demand::None);
    let unread = fit.lines.iter().any(|l| l.verdict == JewelUse::Unknown);
    if fit.worth < USELESS
        && !unread
        && let Some(r) = unwanted
    {
        let useless = "내 빌드에 도움이 되는 옵션이 거의 없습니다".to_owned();
        return advice(Action::Discard, vec![useless, r.reason.clone()]);
    }
    if let Some(why) = compared {
        let spare = (fit.worth >= WORTH_WEARING)
            .then(|| "빈 주얼 슬롯이 있으면 끼워 볼 만합니다".to_owned());
        return Advice {
            label: "지금 것 유지".to_owned(),
            losses: changes(slot).1,
            ..advice(
                Action::Keep,
                [Some(why), spare, helpful].into_iter().flatten().collect(),
            )
        };
    }
    let register = "지금 쓰는 주얼을 등록하면 어느 것과 바꿀지 비교할 수 있습니다".to_owned();
    if own {
        let reasons = helpful.into_iter().chain([register]).chain(wanted);
        return Advice {
            label: "끼워 볼 만함".to_owned(),
            ..advice(Action::Wear, reasons.collect())
        };
    }
    let little = helpful.or(Some("내 빌드에 크게 도움이 되지는 않습니다".to_owned()));
    let reasons = little.into_iter().chain([register]);
    advice(Action::Undecided, reasons.collect())
}

/// The two lines that help most, with the damage they add.
fn helpful(fit: &JewelFit) -> Option<String> {
    let lines = fit.lines.iter().filter(|l| l.verdict == JewelUse::Helps);
    let lines: Vec<String> = lines
        .take(2)
        .map(|l| match l.damage {
            Some(d) if d >= 0.001 => format!("{} (스킬 피해 +{:.1}%)", l.text, d * 100.0),
            _ => l.text.clone(),
        })
        .collect();
    (!lines.is_empty()).then(|| format!("도움이 되는 옵션: {}", lines.join(", ")))
}
