//! Tablets have a published price for each kind and rarity. Their modifiers
//! can be worth far more, so those are what the trade site is searched for.

use crate::EnglishName;
use domain::{GoodsKind, Item, Locale, Rarity, base_names};
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

/// The game's Korean and English names.
const KINDS: [(&str, &str); 8] = [
    ("감독관 서판", "Overseer Tablet"),
    ("균열 서판", "Breach Tablet"),
    ("방사능 노출 서판", "Irradiated Tablet"),
    ("사원 서판", "Temple Tablet"),
    ("심연 서판", "Abyss Tablet"),
    ("의식 서판", "Ritual Tablet"),
    ("탐험 서판", "Expedition Tablet"),
    ("환영 서판", "Delirium Tablet"),
];

/// The wordings of a modifier, with `#` for its numbers, to the trade site's
/// id. Taken from the word list of Exiled Exchange 2: every modifier of maps.
static MODS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let ids: BTreeMap<String, Vec<String>> =
        serde_json::from_str(include_str!("../data/tablet-mods.json")).expect("checked by a test");
    ids.into_iter()
        .flat_map(|(id, wordings)| wordings.into_iter().map(move |w| (w, id.clone())))
        .collect()
});

/// The Korean and English name of the kind. `None` for uniques and for what
/// is no tablet.
fn kind(item: &Item) -> Option<(&'static str, &'static str)> {
    if item.goods != Some(GoodsKind::Tablet) || item.rarity == Rarity::Unique {
        return None;
    }
    // A magic one has the names of its modifiers around it.
    base_names(&item.base).find_map(|name| {
        KINDS
            .into_iter()
            .find(|(ko, en)| name == *ko || name == *en)
    })
}

/// What poe.ninja calls a tablet that is not unique.
pub fn english(item: &Item) -> Option<EnglishName> {
    let variant = match item.rarity {
        Rarity::Normal => "Normal",
        Rarity::Magic => "Magic",
        Rarity::Rare => "Rare",
        _ => return None,
    };
    let (_, name) = kind(item)?;
    Some(EnglishName {
        name: name.to_owned(),
        base: name.to_owned(),
        variant: Some(variant),
    })
}

/// The kind as the trade site in the language of the text calls it.
pub(crate) fn base(item: &Item) -> Option<&'static str> {
    let (korean, english) = kind(item)?;
    Some(match item.locale {
        Locale::Ko => korean,
        Locale::En => english,
    })
}

/// The line with `#` for its numbers, and the first number.
fn template(line: &str) -> (String, Option<f64>) {
    let (mut out, mut number, mut first) = (String::new(), String::new(), None);
    let mut end = |number: &mut String, out: &mut String| {
        if !number.is_empty() {
            first = first.or(number.parse().ok());
            number.clear();
            out.push('#');
        }
    };
    for c in line.chars() {
        if c.is_ascii_digit() || (c == '.' && !number.is_empty()) {
            number.push(c);
        } else {
            end(&mut number, &mut out);
            out.push(c);
        }
    }
    end(&mut number, &mut out);
    (out, first)
}

/// The modifiers the trade site can be asked for, with their numbers.
pub(crate) fn mods(item: &Item) -> BTreeMap<&'static str, Option<f64>> {
    let rolled = item.explicit_mods().flat_map(|m| &m.lines);
    // Without headers in the text, modifiers are among the descriptions.
    let lines = rolled.map(|l| l.text.as_str());
    lines
        .chain(item.about.iter().map(String::as_str))
        .filter_map(|line| {
            let (wording, number) = template(line);
            Some((MODS.get(&wording)?.as_str(), number))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tablet(rarity: &str, names: &str, mods: &str) -> Item {
        let text = format!(
            "아이템 종류: 서판\n아이템 희귀도: {rarity}\n{names}\n--------\n아이템 레벨: 80\n--------\n{mods}\n"
        );
        item_parser::parse(&text).unwrap()
    }

    #[test]
    fn every_rarity_has_its_own_price() {
        let asked = |rarity, names| {
            let found = english(&tablet(rarity, names, "가"))?;
            Some((found.name, found.variant.unwrap()))
        };
        let expedition = |rarity| Some(("Expedition Tablet".to_owned(), rarity));
        assert_eq!(asked("일반", "탐험 서판"), expedition("Normal"));
        assert_eq!(asked("마법", "시험용 탐험 서판"), expedition("Magic"));
        assert_eq!(asked("희귀", "시험용 길\n탐험 서판"), expedition("Rare"));
        assert_eq!(asked("고유", "시간에 잊힌 존재\n탐험 서판"), None);
        assert_eq!(asked("희귀", "시험용 길\n새 서판"), None);
        let irradiated = asked("마법", "시험용 방사능 노출 서판").unwrap();
        assert_eq!(irradiated.0, "Irradiated Tablet");
    }

    #[test]
    fn modifiers_are_found_with_and_without_headers() {
        let found = BTreeMap::from([("explicit.stat_1133965702", Some(23.0))]);
        let plain = "지도에서 발견하는 골드 23% 증가";
        let headed =
            "{ 접두어 속성 부여 \"가\" (등급: 1) }\n지도에서 발견하는 골드 23(20-30)% 증가";
        for text in [plain, headed] {
            assert_eq!(mods(&tablet("마법", "탐험 서판", text)), found, "{text}");
        }
        assert!(mods(&tablet("마법", "탐험 서판", "처음 보는 옵션 3")).is_empty());
    }

    #[test]
    fn wordings_have_numbers_where_a_line_has_them() {
        assert_eq!(
            template("가 +1.5% 나 2개"),
            ("가 +#% 나 #개".into(), Some(1.5))
        );
        assert_eq!(template("없음"), ("없음".into(), None));
        assert!(MODS.len() > 300);
    }
}
