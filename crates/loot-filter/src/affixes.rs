//! The English names of modifiers, which filters use in every language.
//! `data/affixes.json` is made from the game data.

use domain::{Locale, Mod};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(untagged)]
enum English {
    One(String),
    /// Several share the Korean name. Told apart by the range of the first
    /// number, without its sign.
    Several(BTreeMap<String, Vec<(f64, f64)>>),
}

fn table() -> &'static HashMap<String, English> {
    static TABLE: OnceLock<HashMap<String, English>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../data/affixes.json"))
            .expect("embedded modifier names are valid")
    })
}

/// Whether a filter's word is a name as a whole and not a part of some.
pub fn is_name(word: &str) -> bool {
    static NAMES: OnceLock<HashSet<&str>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let all = table().values().flat_map(|e| match e {
            English::One(name) => vec![name.as_str()],
            English::Several(names) => names.keys().map(String::as_str).collect(),
        });
        all.collect()
    });
    names.contains(word)
}

/// What the modifier can be called. Empty when the text does not say which
/// one it is.
pub fn english(m: &Mod, locale: Locale) -> Vec<&str> {
    let Some(name) = m.name.as_deref() else {
        return Vec::new();
    };
    if locale == Locale::En {
        return vec![name];
    }
    match table().get(name) {
        None => Vec::new(),
        Some(English::One(name)) => vec![name],
        Some(English::Several(names)) => {
            let value = m.lines.first().and_then(|l| l.values.first());
            let fits = |r: &(f64, f64)| {
                value.is_some_and(|v| r.0 <= v.value.abs() && v.value.abs() <= r.1)
            };
            let fitting = names.iter().filter(|(_, ranges)| ranges.iter().any(fits));
            let fitting: Vec<&str> = fitting.map(|(name, _)| name.as_str()).collect();
            match fitting.is_empty() {
                // Changed by something else on the item.
                true => names.keys().map(String::as_str).collect(),
                false => fitting,
            }
        }
    }
}
