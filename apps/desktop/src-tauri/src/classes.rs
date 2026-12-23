//! The class names the character page offers, used to read the game's log.

use std::collections::BTreeMap;
use std::sync::LazyLock;

static CLASSES: LazyLock<BTreeMap<String, Vec<String>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/lib/classes.json")).expect("checked by a test")
});

/// The site can answer in English. A name that is missing here is shown as
/// the site wrote it.
const ENGLISH: &[(&str, &str)] = &[
    ("Warrior", "워리어"),
    ("Titan", "타이탄"),
    ("Warbringer", "워브링어"),
    ("Smith of Kitava", "스미스 오브 키타바"),
    ("Ranger", "레인저"),
    ("Deadeye", "데드아이"),
    ("Pathfinder", "패스파인더"),
    ("Huntress", "헌트리스"),
    ("Amazon", "아마존"),
    ("Ritualist", "리추얼리스트"),
    ("Spirit Walker", "스피릿 워커"),
    ("Sorceress", "소서리스"),
    ("Stormweaver", "스톰위버"),
    ("Chronomancer", "크로노맨서"),
    ("Disciple of Varashta", "디사이플 오브 바라시타"),
    ("Witch", "위치"),
    ("Infernalist", "인퍼널리스트"),
    ("Blood Mage", "블러드 메이지"),
    ("Lich", "리치"),
    ("Abyssal Lich", "심연의 리치"),
    ("Mercenary", "머서너리"),
    // The Korean site's own word for the class.
    ("용병", "머서너리"),
    ("Tactician", "택티션"),
    ("Witchhunter", "위치헌터"),
    ("Gemling Legionnaire", "젬링 리저네어"),
    ("Monk", "몽크"),
    ("Martial Artist", "마셜 아티스트"),
    ("Invoker", "인보커"),
    ("Acolyte of Chayula", "애컬라이트 오브 차율라"),
    ("Druid", "드루이드"),
    ("Oracle", "오라클"),
    ("Shaman", "샤먼"),
    ("Duelist", "듀얼리스트"),
    ("Master at Arms", "마스터 앳 암즈"),
    ("Knight", "나이트"),
    ("Shadow", "쉐도우"),
    ("Assassin", "어쌔신"),
    ("Infiltrator", "인필트레이터"),
];

/// The account page names an ascendancy by a code. This is the site's own
/// table for showing them, with the names it shows in Korean.
const CODES: &[(&str, &str)] = &[
    ("Warrior1", "타이탄"),
    ("Warrior2", "워브링어"),
    ("Warrior3", "스미스 오브 키타바"),
    ("Ranger1", "데드아이"),
    ("Ranger3", "패스파인더"),
    ("Huntress1", "아마존"),
    ("Huntress2", "스피릿 워커"),
    ("Huntress3", "리추얼리스트"),
    ("Sorceress1", "스톰위버"),
    ("Sorceress2", "크로노맨서"),
    ("Sorceress3", "디사이플 오브 바라시타"),
    ("Witch1", "인퍼널리스트"),
    ("Witch2", "블러드 메이지"),
    ("Witch3", "리치"),
    ("Witch3b", "심연의 리치"),
    ("Mercenary1", "택티션"),
    ("Mercenary2", "위치헌터"),
    ("Mercenary3", "젬링 리저네어"),
    ("Monk1", "마셜 아티스트"),
    ("Monk2", "인보커"),
    ("Monk3", "애컬라이트 오브 차율라"),
    ("Druid1", "오라클"),
    ("Druid2", "샤먼"),
    ("Duelist1", "마스터 앳 암즈"),
    ("Duelist2", "나이트"),
    ("Shadow1", "어쌔신"),
    ("Shadow2", "인필트레이터"),
];

/// The class in a code such as `Witch3b`.
fn base(code: &str) -> &str {
    code.find(|c: char| c.is_ascii_digit())
        .map_or(code, |digit| &code[..digit])
}

fn korean(name: &str) -> Option<&'static str> {
    ENGLISH
        .iter()
        .chain(CODES)
        .find(|(known, _)| *known == name)
        .map(|(_, korean)| *korean)
}

/// Class and ascendancy for the one word the log or the account page has. A word that is not
/// known is taken for a class.
pub fn split(word: &str) -> (&str, &str) {
    let word = korean(word).or_else(|| korean(base(word))).unwrap_or(word);
    let class = CLASSES
        .iter()
        .find(|(_, ascendancies)| ascendancies.iter().any(|a| a == word));
    match class {
        Some((class, _)) => (class, word),
        None => (word, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_word_is_a_class_or_an_ascendancy() {
        assert_eq!(split("위치헌터"), ("머서너리", "위치헌터"));
        assert_eq!(split("머서너리"), ("머서너리", ""));
        assert_eq!(split("새 직업"), ("새 직업", ""));
    }

    #[test]
    fn the_account_pages_codes_lead_to_the_offered_names() {
        assert_eq!(split("Mercenary2"), ("머서너리", "위치헌터"));
        assert_eq!(split("Witch3b"), ("위치", "심연의 리치"));
        assert_eq!(split("용병"), ("머서너리", ""));
        // An ascendancy newer than this list still names its class.
        assert_eq!(split("Ranger2"), ("레인저", ""));
        assert_eq!(split("Newclass1"), ("Newclass1", ""));
        for (code, _) in CODES {
            let (class, ascendancy) = split(code);
            assert_eq!(split(base(code)), (class, ""), "{code}");
            assert!(!ascendancy.is_empty(), "{code}");
        }
        let offered: usize = CLASSES.values().map(Vec::len).sum();
        assert_eq!(CODES.len(), offered);
    }

    #[test]
    fn english_names_lead_to_the_offered_ones() {
        assert_eq!(split("Witchhunter"), ("머서너리", "위치헌터"));
        for (_, korean) in ENGLISH {
            assert!(CLASSES.contains_key(split(korean).0), "{korean}");
        }
    }
}
