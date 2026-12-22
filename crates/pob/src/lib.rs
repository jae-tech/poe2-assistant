//! Asks Path of Building 2 what an item swap does to the build's damage.
//!
//! Path of Building runs as a separate program (`engine/server.lua`) that
//! only talks to this app over its standard input and output. The files are
//! collected by `engine/build.sh` and are not part of this repository.

mod process;
mod words;

use domain::{EquipSlot, Item, Rarity};
use process::Process;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
pub use words::Words;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("PoB2 계산 파일이 설치되어 있지 않습니다.")]
    Missing,
    #[error("PoB2 계산이 응답하지 않습니다.")]
    NoAnswer,
    #[error("PoB2가 계산하지 못했습니다.")]
    Failed(String),
    #[error("PoB2가 모르는 아이템 종류입니다: {0}")]
    UnknownBase(String),
}

type Result<T> = std::result::Result<T, EngineError>;

/// The damage per second of one skill before and after a swap.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Damage {
    /// Path of Building's English gem name.
    pub skill: String,
    pub enemy: Enemy,
    pub before: f64,
    pub after: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Enemy {
    Normal,
    /// Path of Building's pinnacle boss.
    Boss,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Swap {
    pub damage: Vec<Damage>,
    /// Lines of the new item that are not part of the numbers, as copied.
    pub ignored: Vec<String>,
}

/// A build at one level with the equipment it wears.
#[derive(Debug, Clone, Copy)]
pub struct Loadout<'a> {
    pub level: u32,
    /// `BuildFile::at_level` for the same level.
    pub build: &'a Value,
    pub equipment: &'a BTreeMap<EquipSlot, Item>,
}

#[derive(Default)]
struct State {
    process: Option<Process>,
    /// The request the process has loaded.
    loaded: Option<Value>,
    skills: Vec<String>,
    swaps: BTreeMap<(EquipSlot, String), Swap>,
}

pub struct Calculator {
    folder: PathBuf,
    words: OnceLock<Option<Words>>,
    state: Mutex<State>,
}

#[derive(Deserialize)]
struct Loaded {
    skills: Vec<String>,
}

#[derive(Deserialize)]
struct Compared {
    skills: Vec<Damage>,
    ignored: Vec<String>,
}

impl Calculator {
    /// Nothing starts until the first question.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            words: OnceLock::new(),
            state: Mutex::default(),
        }
    }

    pub fn words(&self) -> Result<&Words> {
        self.words
            .get_or_init(|| Words::load(&self.folder.join("words")).ok())
            .as_ref()
            .ok_or(EngineError::Missing)
    }

    /// The skills whose damage can be calculated with the worn weapon.
    /// Takes seconds the first time, because the program has to start.
    pub fn skills(&self, loadout: &Loadout) -> Result<Vec<String>> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.load(&mut state, loadout)?;
        Ok(state.skills.clone())
    }

    /// Blocks while Path of Building calculates. Answers are remembered until
    /// the build, the level or the equipment changes.
    pub fn swap(&self, loadout: &Loadout, slot: EquipSlot, item: &Item) -> Result<Swap> {
        let text = self.words()?.item_text(item)?;
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.load(&mut state, loadout)?;
        let key = (slot, text.text);
        if let Some(known) = state.swaps.get(&key) {
            return Ok(known.clone());
        }
        let request = json!({ "op": "compare", "slot": slot_name(slot), "item": key.1 });
        let answer: Compared = self.ask(&mut state, &request)?;
        let mut ignored = text.unknown;
        for line in &answer.ignored {
            let copied = text.lines.iter().find(|(english, _)| english == line);
            ignored.push(copied.map_or(line, |(_, copied)| copied).clone());
        }
        let swap = Swap {
            damage: answer.skills,
            ignored,
        };
        state.swaps.insert(key, swap.clone());
        Ok(swap)
    }

    fn load(&self, state: &mut State, loadout: &Loadout) -> Result<()> {
        let words = self.words()?;
        let items: BTreeMap<&str, String> = loadout
            .equipment
            .iter()
            .filter_map(|(slot, item)| Some((slot_name(*slot), words.item_text(item).ok()?.text)))
            .collect();
        let request = json!({
            "op": "load",
            "level": loadout.level,
            "build": loadout.build,
            "items": items,
        });
        if state.process.is_some() && state.loaded.as_ref() == Some(&request) {
            return Ok(());
        }
        state.loaded = None;
        state.swaps.clear();
        let loaded: Loaded = self.ask(state, &request)?;
        state.skills = loaded.skills;
        state.loaded = Some(request);
        Ok(())
    }

    fn ask<T: for<'de> Deserialize<'de>>(&self, state: &mut State, request: &Value) -> Result<T> {
        let process = match &mut state.process {
            Some(p) => p,
            none => none.insert(Process::start(&self.folder)?),
        };
        let answer = process.ask(request).inspect_err(|e| {
            // A calculation error leaves the program usable; silence does not.
            if *e == EngineError::NoAnswer {
                state.process = None;
            }
        })?;
        serde_json::from_value(answer).map_err(|e| EngineError::Failed(e.to_string()))
    }
}

/// Path of Building's name for a slot.
fn slot_name(slot: EquipSlot) -> &'static str {
    match slot {
        EquipSlot::MainHand => "Weapon 1",
        EquipSlot::OffHand => "Weapon 2",
        EquipSlot::Helmet => "Helmet",
        EquipSlot::Body => "Body Armour",
        EquipSlot::Gloves => "Gloves",
        EquipSlot::Boots => "Boots",
        EquipSlot::Amulet => "Amulet",
        EquipSlot::RingLeft => "Ring 1",
        EquipSlot::RingRight => "Ring 2",
        EquipSlot::Belt => "Belt",
    }
}

fn rarity_name(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Unique => "UNIQUE",
        Rarity::Rare => "RARE",
        Rarity::Magic => "MAGIC",
        Rarity::Normal | Rarity::Other => "NORMAL",
    }
}
