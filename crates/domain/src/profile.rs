use crate::{EquipSlot, Item};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// Numbers the player types in from the character screen. `None` means
/// "not entered", which is never treated as zero.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CharacterStats {
    pub level: Option<u32>,
    pub strength: Option<u32>,
    pub dexterity: Option<u32>,
    pub intelligence: Option<u32>,
    pub spirit: Option<u32>,
    pub spirit_reserved: Option<u32>,
    pub fire_resistance: Option<i32>,
    pub cold_resistance: Option<i32>,
    pub lightning_resistance: Option<i32>,
    pub chaos_resistance: Option<i32>,
}

/// The resistances the player wants to keep. `None` means no target.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Targets {
    pub fire_resistance: Option<i32>,
    pub cold_resistance: Option<i32>,
    pub lightning_resistance: Option<i32>,
    pub chaos_resistance: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Profile {
    /// 0 until the profile is stored.
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub class_name: String,
    pub ascendancy: String,
    pub league: String,
    pub patch: String,
    pub main_skill: String,
    /// Id of a build type in the rule set.
    pub build_type: Option<String>,
    pub stats: CharacterStats,
    pub targets: Targets,
}

impl Profile {
    /// A character of which only the name is known. Elemental resistances
    /// aim for the game's usual limit.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            targets: Targets {
                fire_resistance: Some(75),
                cold_resistance: Some(75),
                lightning_resistance: Some(75),
                chaos_resistance: None,
            },
            ..Self::default()
        }
    }
}

pub type Equipment = BTreeMap<EquipSlot, Item>;
