//! The player's own list of the game's Korean and English wordings.
//!
//! It is a file the player gives the app. None of its content is part of this
//! repository or of the installer.

use crate::words::readings;
use serde::Deserialize;
use std::collections::HashMap;

const FORMAT: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GlossaryError {
    #[error("용어집 파일이 아닙니다. poe2-glossary.json을 선택해 주세요.")]
    NotAGlossary,
    #[error("이 버전의 앱에서 지원하지 않는 용어집입니다. 앱을 업데이트해 주세요.")]
    OtherFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Kind {
    Item,
    Unique,
    Gem,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Name {
    pub kind: Kind,
    pub ko: String,
    pub en: String,
}

/// The game's id of a passive with its Korean name.
#[derive(Debug, Deserialize)]
pub(crate) struct PassiveName {
    pub id: String,
    pub ko: String,
}

#[derive(Deserialize)]
struct Stat {
    ko: String,
    en: String,
    #[serde(default)]
    order: Vec<usize>,
}

#[derive(Deserialize)]
struct File {
    made: String,
    names: Vec<Name>,
    stats: Vec<Stat>,
    /// Files made before 2026-12-24 have none.
    #[serde(default)]
    passives: Vec<PassiveName>,
}

#[derive(Deserialize)]
struct Format {
    format: u32,
}

struct Phrase {
    english: String,
    /// Which Korean number each English one is. Empty when they are in line.
    order: Vec<usize>,
}

/// What the settings show about the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The day the wordings were taken from the game.
    pub made: String,
    pub names: usize,
    pub stats: usize,
}

pub struct Glossary {
    pub(crate) names: Vec<Name>,
    pub(crate) passives: Vec<PassiveName>,
    phrases: Phrases,
    summary: Summary,
}

/// By the Korean wording: `#` is a number, `+#` one the game always writes
/// with its sign. `화염 저항 +#%` adds to a resistance, `화염 저항 #%` sets it.
#[derive(Default)]
pub(crate) struct Phrases(HashMap<String, Phrase>);

impl Glossary {
    pub fn read(text: &str) -> Result<Self, GlossaryError> {
        let format: Format = serde_json::from_str(text).map_err(|_| GlossaryError::NotAGlossary)?;
        if format.format != FORMAT {
            return Err(GlossaryError::OtherFormat);
        }
        let file: File = serde_json::from_str(text).map_err(|_| GlossaryError::NotAGlossary)?;
        if file.names.is_empty() || file.stats.is_empty() {
            return Err(GlossaryError::NotAGlossary);
        }
        let summary = Summary {
            made: file.made,
            names: file.names.len(),
            stats: file.stats.len(),
        };
        let phrase = |s: Stat| {
            let phrase = Phrase {
                english: s.en,
                order: s.order,
            };
            (s.ko, phrase)
        };
        Ok(Self {
            names: file.names,
            passives: file.passives,
            phrases: Phrases(file.stats.into_iter().map(phrase).collect()),
            summary,
        })
    }

    pub(crate) fn split(self) -> (Vec<Name>, Phrases, Summary) {
        (self.names, self.phrases, self.summary)
    }
}

impl Phrases {
    pub fn english(&self, text: &str) -> Option<String> {
        readings(text).find_map(|(template, rolls)| {
            // A minus can stand where a plus would, or before a plain number.
            [true, false].into_iter().find_map(|minus_is_sign| {
                let key = with_signs(&template, &rolls, minus_is_sign);
                self.0.get(&key)?.fill(&rolls)
            })
        })
    }
}

fn with_signs(template: &str, rolls: &[&str], minus_is_sign: bool) -> String {
    let mut parts = template.split('#');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for (part, roll) in parts.zip(rolls) {
        let signed = roll.starts_with('+') || (minus_is_sign && roll.starts_with('-'));
        out.push_str(if signed { "+#" } else { "#" });
        out.push_str(part);
    }
    out
}

impl Phrase {
    fn fill(&self, rolls: &[&str]) -> Option<String> {
        let mut parts = self.english.split('#').peekable();
        let mut out = String::new();
        let mut hole = 0;
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                out.push_str(part);
                break;
            }
            let from = match self.order.is_empty() {
                true => hole,
                false => *self.order.get(hole)?,
            };
            let roll = rolls.get(from)?;
            let number = roll.trim_start_matches('+');
            match part.strip_suffix('+') {
                Some(before) => {
                    out.push_str(before);
                    out.push_str(if number.starts_with('-') { "" } else { "+" });
                }
                None => out.push_str(part),
            }
            out.push_str(number);
            hole += 1;
        }
        Some(out)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Made up, except for the few wordings that the app already reads.
    pub const SMALL: &str = r##"{"format": 1, "made": "2026-01-02",
"names": [
  {"kind": "item", "ko": "루비 반지", "en": "Red Ring"},
  {"kind": "item", "ko": "시험 방패", "en": "Test Shield"},
  {"kind": "item", "ko": "겹친 이름", "en": "One"},
  {"kind": "item", "ko": "겹친 이름", "en": "Other"},
  {"kind": "gem", "ko": "시험 젬", "en": "Test Gem"}],
"passives": [{"id": "test1", "ko": "시험 패시브"}],
"stats": [
  {"ko": "화염 저항 +#%", "en": "+#% to Fire Resistance"},
  {"ko": "화염 저항 #%", "en": "Fire Resistance is #%"},
  {"ko": "공격 속도 #% 감소", "en": "#% reduced Attack Speed"},
  {"ko": "#초 동안 시험 #% 증가", "en": "#% increased Test for # seconds", "order": [1, 0]},
  {"ko": "3초마다 시험 # 획득", "en": "Gain # Test every 3 seconds"},
  {"ko": "화살 하나 추가", "en": "Fires an extra Arrow"},
  {"ko": "잘못된 순서 #", "en": "# wrong", "order": [4]}]}"##;

    #[test]
    fn numbers_keep_their_sign_and_place() {
        let (_, phrases, _) = Glossary::read(SMALL).unwrap().split();
        for (korean, english) in [
            ("화염 저항 +35%", Some("+35% to Fire Resistance")),
            ("화염 저항 -35%", Some("-35% to Fire Resistance")),
            ("화염 저항 35%", Some("Fire Resistance is 35%")),
            ("공격 속도 12% 감소", Some("12% reduced Attack Speed")),
            (
                "4초 동안 시험 6.5% 증가",
                Some("6.5% increased Test for 4 seconds"),
            ),
            ("3초마다 시험 8 획득", Some("Gain 8 Test every 3 seconds")),
            ("잘못된 순서 1", None),
            ("모르는 옵션 3", None),
        ] {
            assert_eq!(phrases.english(korean).as_deref(), english, "{korean}");
        }
    }

    #[test]
    fn other_files_are_refused() {
        let read = |text: &str| Glossary::read(text).err();
        assert_eq!(read("아이템"), Some(GlossaryError::NotAGlossary));
        assert_eq!(read("[]"), Some(GlossaryError::NotAGlossary));
        let empty = r#"{"format": 1, "made": "", "names": [], "stats": []}"#;
        assert_eq!(read(empty), Some(GlossaryError::NotAGlossary));
        let newer = r#"{"format": 2, "words": {}}"#;
        assert_eq!(read(newer), Some(GlossaryError::OtherFormat));
        assert_eq!(read(SMALL), None);
    }
}
