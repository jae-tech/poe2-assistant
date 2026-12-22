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
    ("Witch", "위치"),
    ("Infernalist", "인퍼널리스트"),
    ("Blood Mage", "블러드 메이지"),
    ("Lich", "리치"),
    ("Abyssal Lich", "심연의 리치"),
    ("Mercenary", "머서너리"),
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
    ("Shadow", "쉐도우"),
    ("Assassin", "어쌔신"),
];

/// Class and ascendancy for the one word the log has. A word that is not
/// known is taken for a class.
pub fn split(word: &str) -> (&str, &str) {
    let word = ENGLISH
        .iter()
        .find(|(english, _)| *english == word)
        .map_or(word, |(_, korean)| korean);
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
    fn english_names_lead_to_the_offered_ones() {
        assert_eq!(split("Witchhunter"), ("머서너리", "위치헌터"));
        for (_, korean) in ENGLISH {
            assert!(CLASSES.contains_key(split(korean).0), "{korean}");
        }
    }
}
