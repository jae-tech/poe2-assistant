//! The class names the character page offers, used to read the game's log.

use std::collections::BTreeMap;
use std::sync::LazyLock;

static CLASSES: LazyLock<BTreeMap<String, Vec<String>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/lib/classes.json")).expect("checked by a test")
});

/// Class and ascendancy for the one word the log has. A word that is not
/// known is taken for a class.
pub fn split(word: &str) -> (&str, &str) {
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
}
