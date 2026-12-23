//! Reads the game's own `.build` files (the in-game build planner).
//!
//! Such a file holds passives, gems and free notes per equipment slot, but no
//! item numbers. The notes become [`SlotGuide`]s: an ordered list of wanted
//! stats that the player can correct.

mod wants;

use domain::EquipSlot;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;
pub use wants::{WANTS, Want, read_note, want};

const MAX_BYTES: usize = 2_000_000;

#[derive(Debug, thiserror::Error)]
pub enum BuildFileError {
    #[error("빌드 파일이 너무 큽니다.")]
    TooLarge,
    #[error("게임에서 만든 빌드 파일(.build)이 아닙니다.")]
    NotABuild,
}

/// What the build wants in one slot between two character levels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SlotGuide {
    pub slot: EquipSlot,
    pub min_level: u32,
    pub max_level: u32,
    /// The author's words, unchanged.
    pub note: String,
    /// Ids from [`WANTS`], the most wanted first.
    pub wants: Vec<String>,
}

/// A gem the build uses between two character levels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildGem {
    pub name: String,
    pub min_level: u32,
    pub max_level: u32,
    /// The author's words, unchanged. Often empty.
    pub note: String,
}

impl BuildGem {
    pub fn used_at(&self, level: u32) -> bool {
        (self.min_level..=self.max_level).contains(&level)
    }
}

/// One passive of the build. The file gives no name a player would know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPassive {
    /// The game's id, which its log uses as well.
    pub id: String,
    pub min_level: u32,
    pub max_level: u32,
    pub ascendancy: bool,
    /// The author's words, unchanged. Often empty.
    pub note: String,
}

impl BuildPassive {
    pub fn used_at(&self, level: u32) -> bool {
        (self.min_level..=self.max_level).contains(&level)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildSkill {
    pub gem: BuildGem,
    /// In the author's order.
    pub supports: Vec<BuildGem>,
}

#[derive(Debug, Clone)]
pub struct BuildFile {
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    ascendancy: Option<Value>,
    passives: Vec<Value>,
    skills: Vec<Value>,
    slots: Vec<Value>,
}

impl BuildFile {
    pub fn parse(text: &str) -> Result<Self, BuildFileError> {
        if text.len() > MAX_BYTES {
            return Err(BuildFileError::TooLarge);
        }
        let mut root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|_| BuildFileError::NotABuild)?;
        let list = |root: &mut Value, key: &str| match root.get_mut(key).map(Value::take) {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        };
        let words = |root: &Value, key: &str| root.get(key)?.as_str().map(str::to_owned);
        let file = Self {
            name: words(&root, "name").unwrap_or_else(|| "이름 없는 빌드".to_owned()),
            author: words(&root, "author"),
            description: words(&root, "description"),
            passives: list(&mut root, "passives"),
            skills: list(&mut root, "skills"),
            slots: list(&mut root, "inventory_slots"),
            ascendancy: root.get("ascendancy").filter(|a| a.is_string()).cloned(),
        };
        if file.passives.is_empty() && file.skills.is_empty() && file.slots.is_empty() {
            return Err(BuildFileError::NotABuild);
        }
        Ok(file)
    }

    /// The passives and gems in use at `level`, without level ranges. Path of
    /// Building would otherwise keep only the last range.
    pub fn at_level(&self, level: u32) -> Value {
        json!({
            "ascendancy": self.ascendancy,
            "passives": entries_at(&self.passives, level),
            "skills": entries_at(&self.skills, level),
        })
    }

    /// The skills with their supports, at every level. The file holds only
    /// the game's ids; `name` gives the words for one, if it knows them.
    pub fn skills(&self, name: impl Fn(&str) -> Option<String>) -> Vec<BuildSkill> {
        let gem = |entry: &Value| {
            let id = entry.as_str().or_else(|| entry.get("id")?.as_str())?;
            let (min_level, max_level) = levels(entry);
            let note = entry.get("additional_text").and_then(Value::as_str);
            Some(BuildGem {
                name: name(id).unwrap_or_else(|| name_in(id)),
                min_level,
                max_level,
                note: plain(note.unwrap_or_default()),
            })
        };
        self.skills
            .iter()
            .filter_map(|entry| {
                let supports = entry.get("support_skills").and_then(Value::as_array);
                Some(BuildSkill {
                    gem: gem(entry)?,
                    supports: supports.into_iter().flatten().filter_map(gem).collect(),
                })
            })
            .collect()
    }

    pub fn passives(&self) -> Vec<BuildPassive> {
        self.passives
            .iter()
            .filter_map(|entry| {
                let id = entry.as_str().or_else(|| entry.get("id")?.as_str())?;
                let (min_level, max_level) = levels(entry);
                let note = entry.get("additional_text").and_then(Value::as_str);
                Some(BuildPassive {
                    id: id.to_owned(),
                    min_level,
                    max_level,
                    ascendancy: id.starts_with("Ascendancy"),
                    note: plain(note.unwrap_or_default()),
                })
            })
            .collect()
    }

    /// The slot notes with the wants read from them.
    pub fn guides(&self) -> Vec<SlotGuide> {
        self.slots
            .iter()
            .filter_map(|entry| {
                let slot = slot_of(entry.get("inventory_id")?.as_str()?)?;
                let note = plain(entry.get("additional_text")?.as_str()?);
                let (min_level, max_level) = levels(entry);
                Some(SlotGuide {
                    slot,
                    min_level,
                    max_level,
                    wants: read_note(&note),
                    note,
                })
            })
            .collect()
    }
}

/// The guide for a slot. A later entry wins where ranges overlap.
pub fn guide_at(guides: &[SlotGuide], slot: EquipSlot, level: u32) -> Option<&SlotGuide> {
    guides
        .iter()
        .rev()
        .find(|g| g.slot == slot && (g.min_level..=g.max_level).contains(&level))
}

fn slot_of(inventory_id: &str) -> Option<EquipSlot> {
    Some(match inventory_id {
        "Weapon1" => EquipSlot::MainHand,
        "Offhand1" => EquipSlot::OffHand,
        "Helm1" => EquipSlot::Helmet,
        "BodyArmour1" => EquipSlot::Body,
        "Gloves1" => EquipSlot::Gloves,
        "Boots1" => EquipSlot::Boots,
        "Amulet1" => EquipSlot::Amulet,
        "Ring1" => EquipSlot::RingLeft,
        "Ring2" => EquipSlot::RingRight,
        "Belt1" => EquipSlot::Belt,
        _ => return None,
    })
}

/// The words in a gem's id: `…/SkillGemPerfectStrike` is "Perfect Strike".
fn name_in(id: &str) -> String {
    let word = id.rsplit('/').next().unwrap_or(id);
    let word = ["SkillGem", "SupportGem"]
        .iter()
        .find_map(|kind| word.strip_prefix(kind))
        .unwrap_or(word);
    let mut out = String::new();
    for c in word.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn levels(entry: &Value) -> (u32, u32) {
    let bound = |i: usize| {
        let n = entry.get("level_interval")?.get(i)?.as_u64()?;
        u32::try_from(n).ok()
    };
    (bound(0).unwrap_or(1), bound(1).unwrap_or(100))
}

fn entries_at(list: &[Value], level: u32) -> Vec<Value> {
    list.iter()
        .filter(|e| {
            let (from, to) = levels(e);
            (from..=to).contains(&level)
        })
        .map(|e| {
            let mut e = e.clone();
            if let Some(fields) = e.as_object_mut() {
                fields.remove("level_interval");
                if let Some(Value::Array(supports)) = fields.get_mut("support_skills") {
                    *supports = entries_at(supports, level);
                }
            }
            e
        })
        .collect()
}

/// Drops the game's text markup: `<bold>{words}` becomes `words`.
fn plain(text: &str) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<[^<>{}]*>\{").expect("valid pattern"));
    TAG.replace_all(text, "")
        .replace(['{', '}', '\r'], "")
        .trim()
        .to_owned()
}
