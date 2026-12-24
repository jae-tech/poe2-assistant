//! Korean item text to the English that Path of Building reads.

use crate::glossary::{Glossary, Kind, Phrases, Summary};
use crate::{EngineError, rarity_name};
use domain::{Item, Locale, ModLine, ModOrigin, Rarity, base_names};
use regex::Regex;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;
use std::sync::LazyLock;

static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[+-]?\d+(?:\.\d+)?").expect("valid pattern"));

#[derive(Deserialize)]
#[serde(untagged)]
enum StatEntry {
    One(Stat),
    Several { stats: Vec<Stat> },
}

#[derive(Deserialize)]
struct Stat {
    #[serde(rename = "ref")]
    english: String,
    matchers: Vec<Matcher>,
}

#[derive(Deserialize)]
struct Matcher {
    string: String,
    #[serde(default)]
    negate: bool,
    value: Option<f64>,
}

#[derive(Deserialize)]
struct NameEntry {
    name: Option<String>,
    #[serde(rename = "refName")]
    english: Option<String>,
    namespace: String,
    #[serde(default)]
    icon: String,
}

struct Wording {
    english: String,
    negate: bool,
    value: Option<f64>,
}

/// An item as Path of Building reads it.
#[derive(Debug, PartialEq)]
pub(crate) struct ItemText {
    pub text: String,
    /// Each English line with the copied line it came from.
    pub lines: Vec<(String, String)>,
    /// Copied lines without an English wording.
    pub unknown: Vec<String>,
}

#[derive(Default)]
pub struct Words {
    stats: HashMap<String, Wording>,
    bases: HashMap<String, String>,
    uniques: HashMap<String, String>,
    /// Korean names that stand for several things.
    shared: HashSet<String>,
    /// English to Korean.
    gems: HashMap<String, String>,
    /// The game's id to Korean. Only the player's glossary has these.
    passives: HashMap<String, String>,
    /// The player's own glossary. It is asked before `stats`.
    phrases: Phrases,
    glossary: Option<Summary>,
    /// Where the pictures are, by English name.
    pictures: HashMap<String, String>,
    unique_pictures: HashMap<String, String>,
}

impl Words {
    pub fn load(folder: &Path) -> io::Result<Self> {
        Self::read(
            &std::fs::read_to_string(folder.join("stats.ndjson"))?,
            &std::fs::read_to_string(folder.join("items.ndjson"))?,
        )
    }

    /// Both texts hold one JSON object per line.
    pub fn read(stats: &str, names: &str) -> io::Result<Self> {
        let mut out = Self::default();
        for line in stats.lines() {
            let entries = match serde_json::from_str(line)? {
                StatEntry::One(s) => vec![s],
                StatEntry::Several { stats } => stats,
            };
            for stat in entries {
                for m in stat.matchers {
                    // The first wording is the plain one; later ones are
                    // special cases such as maps.
                    out.stats
                        .entry(m.string.trim().to_owned())
                        .or_insert_with(|| Wording {
                            english: stat.english.clone(),
                            negate: m.negate,
                            value: m.value,
                        });
                }
            }
        }
        for line in names.lines() {
            let entry: NameEntry = serde_json::from_str(line)?;
            let (Some(korean), Some(english)) = (entry.name, entry.english) else {
                continue;
            };
            // The list writes `%NOT_FOUND%` where it has none.
            if entry.icon.starts_with("https://") {
                if entry.namespace == "UNIQUE" {
                    out.unique_pictures.insert(english.clone(), entry.icon);
                } else {
                    out.pictures.insert(plain_base(&english).into(), entry.icon);
                }
            }
            let (map, key, value) = match entry.namespace.as_str() {
                "ITEM" => (&mut out.bases, korean, english),
                "UNIQUE" => (&mut out.uniques, korean, english),
                "GEM" => (&mut out.gems, english, korean),
                _ => continue,
            };
            let first = map.entry(key.clone()).or_insert_with(|| value.clone());
            if entry.namespace != "GEM" && *first != value {
                out.shared.insert(key);
            }
        }
        Ok(out)
    }

    /// Puts the player's glossary before the installed word list, which stays
    /// for what the glossary does not have.
    pub fn learn(&mut self, glossary: Glossary) {
        let mut glossary = glossary;
        let passives = std::mem::take(&mut glossary.passives).into_iter();
        self.passives = passives.map(|p| (p.id, p.ko)).collect();
        let (names, phrases, summary) = glossary.split();
        let mut learned: HashMap<(bool, &str), &str> = HashMap::new();
        for name in &names {
            let (korean, english) = (name.ko.clone(), name.en.clone());
            let map = match name.kind {
                Kind::Gem => {
                    self.gems.insert(english, korean);
                    continue;
                }
                Kind::Item => &mut self.bases,
                Kind::Unique => &mut self.uniques,
            };
            let first = *learned
                .entry((name.kind == Kind::Item, &name.ko))
                .or_insert(&name.en);
            if first == name.en {
                map.insert(korean, english);
            } else {
                self.shared.insert(korean);
            }
        }
        self.phrases = phrases;
        self.glossary = Some(summary);
    }

    pub fn glossary(&self) -> Option<&Summary> {
        self.glossary.as_ref()
    }

    /// The Korean name of a gem, or the English one when it is not known.
    pub fn gem<'a>(&'a self, english: &'a str) -> &'a str {
        self.gems.get(english).map_or(english, String::as_str)
    }

    pub fn passive(&self, id: &str) -> Option<&str> {
        self.passives.get(id).map(String::as_str)
    }

    /// The English name and base of a unique or a material. `None` when the
    /// word list does not know them.
    pub fn english(&self, item: &Item) -> Option<(String, String)> {
        let korean = item.locale == Locale::Ko;
        // Exact names only: a part of one could be something much cheaper.
        let base = if korean {
            let gem = || {
                let mut gems = self.gems.iter();
                Some(gems.find(|(_, name)| **name == item.base)?.0)
            };
            self.bases.get(&item.base).or_else(gem)?
        } else {
            &item.base
        };
        if korean && self.shared.contains(item.title()) {
            return None;
        }
        let name = match &item.name {
            Some(name) if korean => self.uniques.get(name)?,
            Some(name) => name,
            None => base,
        };
        Some((name.to_owned(), base.to_owned()))
    }

    /// The English name of the item's base alone, also for a magic or rare one.
    pub fn base_name<'a>(&'a self, item: &'a Item) -> Option<&'a str> {
        match item.locale {
            Locale::Ko if self.shared.contains(&item.base) => None,
            Locale::Ko => self.base(&item.base),
            Locale::En => Some(&item.base),
        }
    }

    /// The address of the item's picture. A unique without one gets none, as
    /// its base looks different.
    pub fn picture(&self, item: &Item) -> Option<&str> {
        let korean = item.locale == Locale::Ko;
        let unique = item.name.as_ref().filter(|_| item.rarity == Rarity::Unique);
        let key = unique.unwrap_or(&item.base);
        if korean && self.shared.contains(key) {
            return None;
        }
        let picture = if let Some(name) = unique {
            let english = if korean {
                self.uniques.get(name)?
            } else {
                name
            };
            self.unique_pictures.get(english)
        } else {
            let gem = || {
                let mut gems = self.gems.iter();
                Some(gems.find(|(_, name)| **name == item.base)?.0.as_str())
            };
            if korean {
                let english = self.base(&item.base).or_else(gem)?;
                self.pictures.get(plain_base(english))
            } else {
                base_names(&item.base).find_map(|n| self.pictures.get(plain_base(n)))
            }
        };
        picture.map(String::as_str)
    }

    pub(crate) fn item_text(&self, item: &Item) -> Result<ItemText, EngineError> {
        let korean = item.locale == Locale::Ko;
        let base = if korean {
            self.base(&item.base)
                .ok_or_else(|| EngineError::UnknownBase(item.base.clone()))?
        } else {
            &item.base
        };
        let name = match (&item.name, item.rarity) {
            (Some(name), Rarity::Unique) if korean => {
                self.uniques.get(name).map_or("Unique", String::as_str)
            }
            (Some(name), Rarity::Unique) => name,
            _ => "Item",
        };

        let (mut above, mut below) = (Vec::new(), Vec::new());
        let (mut lines, mut unknown) = (Vec::new(), Vec::new());
        for modifier in &item.mods {
            for line in &modifier.lines {
                let english = if korean {
                    self.line(line)
                } else {
                    Some(line.text.clone())
                };
                let Some(english) = english else {
                    unknown.push(line.text.clone());
                    continue;
                };
                lines.push((english.clone(), line.text.clone()));
                match modifier.origin {
                    ModOrigin::Enchant => above.push(format!("{{enchant}}{english}")),
                    ModOrigin::Rune => above.push(format!("{{rune}}{english}")),
                    ModOrigin::Implicit => above.push(english),
                    _ => below.push(english),
                }
            }
        }

        let mut text = vec![format!("Rarity: {}", rarity_name(item.rarity))];
        if matches!(item.rarity, Rarity::Rare | Rarity::Unique) {
            text.push(name.to_owned());
        }
        text.push(base.to_owned());
        if let Some(quality) = item.properties.quality {
            text.push(format!("Quality: {quality}"));
        }
        text.push(format!("Implicits: {}", above.len()));
        text.extend(above);
        text.extend(below);
        Ok(ItemText {
            text: text.join("\n"),
            lines,
            unknown,
        })
    }

    fn base(&self, name: &str) -> Option<&str> {
        base_names(name)
            .find_map(|n| self.bases.get(n))
            .map(String::as_str)
    }

    fn line(&self, line: &ModLine) -> Option<String> {
        let text = line.text.as_str();
        // "Always" and "never" are a chance of 100 or 0 in the installed list.
        // Path of Building reads that where it often cannot read the game's.
        let as_number = self
            .stats
            .get(text)
            .filter(|w| w.value.is_some() && w.english.contains('#'))
            .map(|w| fill(w, Vec::new()));
        as_number
            .or_else(|| self.phrases.english(text))
            .or_else(|| translate(&self.stats, text))
    }
}

/// Bases improved with runes look like the plain ones.
fn plain_base(english: &str) -> &str {
    ["Runeforged ", "Runemastered "]
        .iter()
        .find_map(|start| english.strip_prefix(start))
        .unwrap_or(english)
}

fn translate(stats: &HashMap<String, Wording>, text: &str) -> Option<String> {
    readings(text).find_map(|(template, rolls)| {
        let rolls = rolls.into_iter().map(str::to_owned).collect();
        stats.get(&template).map(|w| fill(w, rolls))
    })
}

/// The line with `#` for its rolls, and the rolls. Some wordings contain fixed
/// numbers, so every choice of which numbers are rolls is given, the one with
/// the most rolls first.
pub(crate) fn readings(text: &str) -> impl Iterator<Item = (String, Vec<&str>)> {
    let numbers: Vec<_> = NUMBER.find_iter(text).collect();
    let mut choices: Vec<u32> = match numbers.len() {
        0..=6 => (0..1 << numbers.len()).collect(),
        _ => Vec::new(),
    };
    choices.sort_by_key(|c: &u32| std::cmp::Reverse(c.count_ones()));
    choices.into_iter().map(move |choice| {
        let (mut template, mut rolls, mut at) = (String::new(), Vec::new(), 0);
        for (i, n) in numbers.iter().enumerate() {
            template.push_str(&text[at..n.start()]);
            if choice & (1 << i) != 0 {
                template.push('#');
                rolls.push(n.as_str());
            } else {
                template.push_str(n.as_str());
            }
            at = n.end();
        }
        template.push_str(&text[at..]);
        (template, rolls)
    })
}

fn fill(wording: &Wording, mut rolls: Vec<String>) -> String {
    let mut english = wording.english.clone();
    if rolls.is_empty() {
        rolls.extend(wording.value.map(|v| v.to_string()));
    }
    if wording.negate {
        let opposite = [("increased", "reduced"), ("more", "less")]
            .into_iter()
            .find(|(up, _)| english.contains(up));
        if let Some((up, down)) = opposite {
            english = english.replacen(up, down, 1);
        } else {
            for r in &mut rolls {
                *r = match r.strip_prefix('-') {
                    Some(positive) => positive.to_owned(),
                    None => format!("-{}", r.trim_start_matches('+')),
                };
            }
        }
    }
    for r in rolls {
        english = english.replacen('#', &r, 1);
    }
    english
}

/// The game's id of each gem with its English name, from the text of Path of
/// Building's `Data/Gems.lua`. There the name stands above the id.
pub(crate) fn gem_ids(lua: &str) -> HashMap<String, String> {
    static FIELD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)^\t\t(name|gameId) = "([^"]*)""#).expect("valid pattern")
    });
    let (mut out, mut name) = (HashMap::new(), "");
    for field in FIELD.captures_iter(lua) {
        let (_, [key, value]) = field.extract();
        if key == "name" {
            name = value;
        } else {
            out.entry(value.to_owned())
                .or_insert_with(|| name.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gem_names_are_found_by_the_games_id() {
        let ids = gem_ids(
            "return {\n\t[\"A/SkillGemBrutalitySupport\"] = {\n\t\tname = \"Brutality I\",\n\t\tgameId = \"A/SupportGemBrutality\",\n\t\tvariantId = \"X\",\n\t},\n\t[\"A/SkillGemSunder\"] = {\n\t\tname = \"Sunder\",\n\t\tbaseTypeName = \"Other\",\n\t\tgameId = \"A/SkillGemSunder\",\n\t},\n}",
        );
        assert_eq!(ids.len(), 2);
        assert_eq!(ids["A/SupportGemBrutality"], "Brutality I");
        assert_eq!(ids["A/SkillGemSunder"], "Sunder");
    }

    const STATS: &str = r##"{"ref": "#% increased Attack Speed", "matchers": [{"string": "공격 속도 #% 증가"}, {"string": "공격 속도 #% 감소", "negate": true}]}
{"ref": "# Life gained when you Block", "matchers": [{"string": "막아낼 시 생명력 # 획득"}, {"string": "막아낼 시 생명력 # 상실", "negate": true}]}
{"ref": "Regenerate # Life every 4 seconds", "matchers": [{"string": "4초마다 생명력 # 재생"}]}
{"ref": "# additional Arrows", "matchers": [{"string": "화살 하나 추가", "value": 1}]}
{"resolve": {}, "stats": [{"ref": "#% increased Rarity", "matchers": [{"string": "희귀도 #% 증가"}]}, {"ref": "#% increased Rarity in Map", "matchers": [{"string": "희귀도 #% 증가"}]}]}"##;
    const NAMES: &str = r#"{"name": "루비 반지", "refName": "Ruby Ring", "namespace": "ITEM"}
{"name": "반지", "refName": "Ring", "namespace": "ITEM"}
{"namespace": "ITEM"}
{"name": "산산조각", "refName": "Sunder", "namespace": "GEM"}"#;

    fn words() -> Words {
        Words::read(STATS, NAMES).unwrap()
    }

    #[test]
    fn lines_keep_their_numbers_and_direction() {
        let w = words();
        for (korean, english) in [
            ("공격 속도 12% 증가", Some("12% increased Attack Speed")),
            ("공격 속도 12% 감소", Some("12% reduced Attack Speed")),
            (
                "막아낼 시 생명력 5 상실",
                Some("-5 Life gained when you Block"),
            ),
            (
                "4초마다 생명력 6.5 재생",
                Some("Regenerate 6.5 Life every 4 seconds"),
            ),
            ("화살 하나 추가", Some("1 additional Arrows")),
            ("희귀도 9% 증가", Some("9% increased Rarity")),
            ("모르는 옵션 3", None),
        ] {
            assert_eq!(translate(&w.stats, korean).as_deref(), english, "{korean}");
        }
    }

    #[test]
    fn a_price_is_only_looked_up_under_a_sure_name() {
        let names = r#"{"name": "신성한 오브", "refName": "Divine Orb", "namespace": "ITEM"}
{"name": "분해의 룬", "refName": "Rune of Disintegration", "namespace": "ITEM"}
{"name": "분해의 룬", "refName": "Rune of Salvaging", "namespace": "ITEM"}
{"name": "안의 성채", "refName": "Ahn's Citadel", "namespace": "GEM"}"#;
        let w = Words::read(STATS, names).unwrap();
        let english = |name: &str| {
            let text = format!(
                "아이템 종류: 화폐\n아이템 희귀도: 화폐\n{name}\n--------\n중첩 개수: 3/20\n"
            );
            w.english(&item_parser::parse(&text).unwrap()).map(|e| e.0)
        };
        assert_eq!(english("신성한 오브").as_deref(), Some("Divine Orb"));
        assert_eq!(english("안의 성채").as_deref(), Some("Ahn's Citadel"));
        assert_eq!(english("큰 신성한 오브"), None);
        assert_eq!(english("분해의 룬"), None);
    }

    #[test]
    fn the_players_glossary_comes_first_and_the_word_list_stays() {
        let mut w = words();
        w.learn(Glossary::read(crate::glossary::tests::SMALL).unwrap());
        assert_eq!(w.base("건강한 루비 반지"), Some("Red Ring"));
        assert_eq!(w.base("시험 방패"), Some("Test Shield"));
        assert_eq!(w.base("반지"), Some("Ring"));
        assert_eq!(w.gem("Test Gem"), "시험 젬");
        assert_eq!(w.passive("test1"), Some("시험 패시브"));
        let line = |text: &str| {
            let raw = format!(
                "아이템 희귀도: 희귀\n가\n루비 반지\n--------\n{{ 접두어 속성 부여 }}\n{text}\n"
            );
            w.line(&item_parser::parse(&raw).unwrap().mods[0].lines[0])
        };
        for (korean, english) in [
            ("화염 저항 +35(30-40)%", "+35% to Fire Resistance"),
            ("공격 속도 12% 증가", "12% increased Attack Speed"),
            ("화살 하나 추가", "1 additional Arrows"),
        ] {
            assert_eq!(line(korean).as_deref(), Some(english), "{korean}");
        }
        assert_eq!(w.gem("Sunder"), "산산조각");
        assert!(w.shared.contains("겹친 이름"));
        assert_eq!(w.glossary().unwrap().made, "2026-01-02");
    }

    #[test]
    fn a_magic_name_contains_its_base() {
        let w = words();
        assert_eq!(w.base("루비 반지"), Some("Ruby Ring"));
        assert_eq!(w.base("건강한 루비 반지"), Some("Ruby Ring"));
        assert_eq!(w.base("루비 반지 - 끝없음"), Some("Ruby Ring"));
        assert_eq!(w.base("건강한 루비 반지 - 끝없는 반지"), Some("Ruby Ring"));
        assert_eq!(w.base("건강한 투구"), None);
        assert_eq!(w.gem("Sunder"), "산산조각");
        assert_eq!(w.gem("Other"), "Other");
    }

    #[test]
    fn pictures_are_found_by_the_name_on_the_item() {
        let names = r#"{"name": "루비 반지", "refName": "Ruby Ring", "namespace": "ITEM", "icon": "https://x/ruby"}
{"name": "룬벼림 루비 반지", "refName": "Runeforged Ruby Ring", "namespace": "ITEM", "icon": "%NOT_FOUND%"}
{"name": "옛 활", "refName": "Old Bow", "namespace": "ITEM", "icon": "%NOT_FOUND%"}
{"name": "룬숙련 옛 활", "refName": "Runemastered Old Bow", "namespace": "ITEM", "icon": "https://x/bow"}
{"name": "분해의 룬", "refName": "Rune of Disintegration", "namespace": "ITEM", "icon": "https://x/1"}
{"name": "분해의 룬", "refName": "Rune of Salvaging", "namespace": "ITEM", "icon": "https://x/2"}
{"name": "불의 고리", "refName": "Ring of Fire", "namespace": "UNIQUE", "icon": "https://x/unique"}
{"name": "새 고리", "refName": "New Ring", "namespace": "UNIQUE", "icon": "%NOT_FOUND%"}
{"name": "산산조각", "refName": "Sunder", "namespace": "GEM", "icon": "https://x/gem"}"#;
        let w = Words::read(STATS, names).unwrap();
        let picture = |rarity: &str, names: &str| {
            let text = format!("아이템 희귀도: {rarity}\n{names}\n--------\n아이템 레벨: 3\n");
            w.picture(&item_parser::parse(&text).unwrap())
        };
        assert_eq!(
            picture("희귀", "아무 이름\n루비 반지"),
            Some("https://x/ruby")
        );
        assert_eq!(picture("마법", "건강한 루비 반지"), Some("https://x/ruby"));
        assert_eq!(
            picture("마법", "건강한 루비 반지 - 끝없음"),
            Some("https://x/ruby")
        );
        let english = "Rarity: Magic\nHale Ruby Ring of the Brewer\n--------\nItem Level: 3\n";
        assert_eq!(
            w.picture(&item_parser::parse(english).unwrap()),
            Some("https://x/ruby")
        );
        // A runeforged base looks like the plain one.
        assert_eq!(picture("일반", "룬벼림 루비 반지"), Some("https://x/ruby"));
        assert_eq!(picture("일반", "옛 활"), Some("https://x/bow"));
        assert_eq!(picture("화폐", "분해의 룬"), None);
        assert_eq!(picture("젬", "산산조각"), Some("https://x/gem"));
        assert_eq!(
            picture("고유", "불의 고리\n루비 반지"),
            Some("https://x/unique")
        );
        // Its base would be the wrong picture.
        assert_eq!(picture("고유", "새 고리\n루비 반지"), None);
        assert_eq!(picture("일반", "모르는 것"), None);
    }
}
