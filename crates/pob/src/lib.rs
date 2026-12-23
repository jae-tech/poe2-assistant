//! Asks Path of Building 2 what an item swap does to the build's damage.
//!
//! Path of Building runs as a separate program (`engine/server.lua`) that
//! only talks to this app over its standard input and output. The files are
//! collected by `engine/build.sh` and are not part of this repository.

mod glossary;
mod process;
mod tree;
mod words;

use domain::{EquipSlot, Item, Rarity, Resistances};
pub use glossary::{Glossary, GlossaryError, Summary};
use process::Process;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use tree::TreePassive;
use words::ItemText;
pub use words::Words;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("PoB2 계산 파일이 설치되어 있지 않습니다.")]
    Missing,
    #[error("PoB2 계산이 응답하지 않습니다.")]
    NoAnswer,
    #[error("PoB2에서 계산하지 못했습니다.")]
    Failed(String),
    #[error("PoB2에서 지원하지 않는 아이템 종류입니다: {0}")]
    UnknownBase(String),
}

/// What to call a passive, in Korean where the player's glossary has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassiveLabel {
    pub name: String,
    /// The closest notable or keystone, to find a small passive in the tree.
    pub near: Option<String>,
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
    /// The same for the item it replaces.
    pub ignored_worn: Vec<String>,
}

/// A build at one level with the equipment it wears.
#[derive(Debug, Clone, Copy)]
pub struct Loadout<'a> {
    pub level: u32,
    /// `BuildFile::at_level` for the same level.
    pub build: &'a Value,
    pub equipment: &'a BTreeMap<EquipSlot, Item>,
}

/// A character by what is known of it, not by what a build file plans.
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    pub level: u32,
    /// What the campaign takes from the elemental resistances, as a negative
    /// number.
    pub penalty: i32,
    pub rewards: Resistances,
    pub passives: BTreeSet<String>,
    pub equipment: BTreeMap<EquipSlot, Item>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resisted {
    pub resistances: Resistances,
    /// Worn items that are left out as a whole.
    pub unknown_items: Vec<EquipSlot>,
    /// Lines about resistances that are left out, as copied.
    pub ignored: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResistAnswer {
    #[serde(flatten)]
    resistances: Resistances,
    ignored_slots: Vec<String>,
    ignored_lines: BTreeMap<String, Vec<String>>,
}

#[derive(Default)]
struct State {
    process: Option<Process>,
    /// The request that was last loaded, and what came of it.
    loaded: Option<(Value, Result<Loaded>)>,
    /// The program has worked on something else since then.
    displaced: bool,
    swaps: BTreeMap<(EquipSlot, String), Result<Swap>>,
}

pub struct Calculator {
    folder: PathBuf,
    /// The player's glossary. The file may be missing.
    glossary: Option<PathBuf>,
    /// `None` until they are read for the first time.
    words: Mutex<Option<Option<Arc<Words>>>>,
    gem_ids: OnceLock<HashMap<String, String>>,
    passives: OnceLock<HashMap<String, TreePassive>>,
    state: Mutex<State>,
}

/// What Path of Building made of a loadout.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loaded {
    /// English names of the skills whose damage is calculated.
    pub skills: Vec<String>,
    /// Passives and gems this version does not know.
    pub unknown: Vec<String>,
    ignored_slots: Vec<String>,
    ignored_lines: BTreeMap<String, Vec<String>>,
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
            glossary: None,
            words: Mutex::default(),
            gem_ids: OnceLock::new(),
            passives: OnceLock::new(),
            state: Mutex::default(),
        }
    }

    pub fn with_glossary(mut self, file: PathBuf) -> Self {
        self.glossary = Some(file);
        self
    }

    /// The glossary file was replaced or removed. Waits for a calculation
    /// that is going on.
    pub fn read_words_again(&self) {
        let mut state = self.state();
        state.loaded = None;
        state.swaps.clear();
        *self.words.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Ends the program, if it runs. The next question starts it again.
    pub fn stop(&self) {
        self.state().process = None;
    }

    pub fn words(&self) -> Result<Arc<Words>> {
        let mut words = self.words.lock().unwrap_or_else(|e| e.into_inner());
        words
            .get_or_insert_with(|| self.load_words().map(Arc::new))
            .clone()
            .ok_or(EngineError::Missing)
    }

    fn load_words(&self) -> Option<Words> {
        let installed = Words::load(&self.folder.join("words")).ok();
        // It was checked when the player chose it. One that broke since then
        // must not take the installed list away.
        let own = self.glossary.as_ref();
        let own = own.and_then(|file| std::fs::read_to_string(file).ok());
        let Some(own) = own.and_then(|text| Glossary::read(&text).ok()) else {
            return installed;
        };
        let mut words = installed.unwrap_or_default();
        words.learn(own);
        Some(words)
    }

    /// The Korean name of the gem with the game's id, or the English one when
    /// only that is known. Path of Building does not have to run for it.
    pub fn gem_name(&self, id: &str) -> Option<String> {
        let ids = self.gem_ids.get_or_init(|| {
            std::fs::read_to_string(self.folder.join("pob/Data/Gems.lua"))
                .map(|lua| words::gem_ids(&lua))
                .unwrap_or_default()
        });
        let english = ids.get(id)?;
        Some(match self.words() {
            Ok(words) => words.gem(english).to_owned(),
            Err(_) => english.clone(),
        })
    }

    /// The passive with the game's id. Path of Building does not have to run
    /// for it. An unknown one keeps its id as the name.
    pub fn passive(&self, id: &str) -> PassiveLabel {
        let tree = self
            .passives
            .get_or_init(|| self.read_tree().unwrap_or_default());
        let words = self.words().ok();
        let name = |id: &str| {
            let korean = words.as_ref().and_then(|w| w.passive(id));
            let known = korean.or_else(|| Some(tree.get(id)?.name.as_str()));
            known.unwrap_or(id).to_owned()
        };
        let near = tree.get(id).and_then(|p| p.near.as_deref());
        PassiveLabel {
            name: name(id),
            near: near.map(name),
        }
    }

    /// `engine/build.sh` puts the tree of one game version there.
    fn read_tree(&self) -> Option<HashMap<String, TreePassive>> {
        let versions = std::fs::read_dir(self.folder.join("pob/TreeData")).ok()?;
        let mut files = versions.filter_map(|v| Some(v.ok()?.path().join("tree.lua")));
        let lua = std::fs::read_to_string(files.find(|f| f.is_file())?).ok()?;
        Some(tree::passives(&lua))
    }

    /// Takes seconds the first time, because the program has to start.
    pub fn load(&self, loadout: &Loadout) -> Result<Loaded> {
        self.loaded(&mut self.state(), loadout)
    }

    /// Blocks while Path of Building calculates. Answers, failures included,
    /// are remembered until the build, the level or the equipment changes.
    pub fn swap(&self, loadout: &Loadout, slot: EquipSlot, item: &Item) -> Result<Swap> {
        let text = self.words()?.item_text(item)?;
        let mut state = self.state();
        let loaded = self.loaded(&mut state, loadout)?;
        let key = (slot, text.text.clone());
        if let Some(known) = state.swaps.get(&key) {
            return known.clone();
        }
        let swap = self.calculate(&mut state, &loaded, loadout, slot, &text);
        state.swaps.insert(key, swap.clone());
        swap
    }

    /// The resistances without any skill. Blocks like `swap`, but does not
    /// remember the answer.
    pub fn resistances(&self, character: &Character) -> Result<Resisted> {
        let words = self.words()?;
        let mut out = Resisted::default();
        let mut texts = BTreeMap::new();
        for (slot, item) in &character.equipment {
            // Flasks and charms only work for a moment.
            if slot.is_flask() {
                continue;
            }
            match words.item_text(item) {
                Ok(text) => drop(texts.insert(slot_name(*slot), (*slot, text))),
                Err(_) => out.unknown_items.push(*slot),
            }
        }
        let items: BTreeMap<_, _> = texts.iter().map(|(name, (_, t))| (name, &t.text)).collect();
        let r = character.rewards;
        let request = json!({
            "op": "resistances",
            "level": character.level,
            "penalty": character.penalty,
            "rewards": { "Fire": r.fire, "Cold": r.cold, "Lightning": r.lightning, "Chaos": r.chaos },
            "passives": character.passives,
            "items": items,
        });
        let mut state = self.state();
        state.displaced = true;
        let answer: ResistAnswer = self.ask(&mut state, &request)?;
        out.resistances = answer.resistances;
        for (name, (slot, text)) in &texts {
            if answer.ignored_slots.iter().any(|s| s == name) {
                out.unknown_items.push(*slot);
                continue;
            }
            let lines = answer.ignored_lines.get(*name);
            let lines = as_copied(text, lines.map_or(&[], Vec::as_slice));
            let about = |l: &String| l.contains("저항") || l.contains("Resistance");
            out.ignored.extend(lines.into_iter().filter(about));
        }
        Ok(out)
    }

    fn calculate(
        &self,
        state: &mut State,
        loaded: &Loaded,
        loadout: &Loadout,
        slot: EquipSlot,
        text: &ItemText,
    ) -> Result<Swap> {
        let name = slot_name(slot);
        let mut ignored_worn = Vec::new();
        if let Some(worn) = loadout.equipment.get(&slot) {
            // Counting the slot as empty would make every new item look good.
            let worn_text = self.words()?.item_text(worn)?;
            if loaded.ignored_slots.iter().any(|s| s == name) {
                return Err(EngineError::UnknownBase(worn.base.clone()));
            }
            let lines = loaded.ignored_lines.get(name);
            ignored_worn = as_copied(&worn_text, lines.map_or(&[], Vec::as_slice));
        }
        let request = json!({ "op": "compare", "slot": name, "item": text.text });
        let answer: Compared = self.ask(state, &request)?;
        Ok(Swap {
            damage: answer.skills,
            ignored: as_copied(text, &answer.ignored),
            ignored_worn,
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn loaded(&self, state: &mut State, loadout: &Loadout) -> Result<Loaded> {
        let words = self.words()?;
        let items: BTreeMap<&str, String> = loadout
            .equipment
            .iter()
            // They are not always in effect, so they do not count as worn.
            .filter(|(slot, _)| !slot.is_flask())
            .filter_map(|(slot, item)| Some((slot_name(*slot), words.item_text(item).ok()?.text)))
            .collect();
        let request = json!({
            "op": "load",
            "level": loadout.level,
            "build": loadout.build,
            "items": items,
        });
        if let Some((known, result)) = &state.loaded
            && *known == request
        {
            // After a crash the program is started again, but not over and
            // over for a loadout it cannot take.
            if state.process.is_some() && !state.displaced || result.is_err() {
                return result.clone();
            }
        } else {
            state.swaps.clear();
        }
        let result: Result<Loaded> = self.ask(state, &request);
        state.displaced = false;
        state.loaded = Some((request, result.clone()));
        result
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

/// The lines that were left out, in the words the player copied.
fn as_copied(text: &ItemText, ignored: &[String]) -> Vec<String> {
    let copied = |line: &String| {
        let known = text.lines.iter().find(|(english, _)| english == line);
        known.map_or(line, |(_, copied)| copied).clone()
    };
    let lines = ignored.iter().map(copied);
    text.unknown.iter().cloned().chain(lines).collect()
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
        EquipSlot::LifeFlask => "Flask 1",
        EquipSlot::ManaFlask => "Flask 2",
        EquipSlot::Charm1 => "Charm 1",
        EquipSlot::Charm2 => "Charm 2",
        EquipSlot::Charm3 => "Charm 3",
        EquipSlot::Jewel1 => "Jewel 1",
        EquipSlot::Jewel2 => "Jewel 2",
        EquipSlot::Jewel3 => "Jewel 3",
        EquipSlot::Jewel4 => "Jewel 4",
        EquipSlot::Jewel5 => "Jewel 5",
        EquipSlot::Jewel6 => "Jewel 6",
        EquipSlot::Jewel7 => "Jewel 7",
        EquipSlot::Jewel8 => "Jewel 8",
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
