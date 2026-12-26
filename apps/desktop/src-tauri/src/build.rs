//! Joins the player's build file with Path of Building's numbers.

use analysis::PlannedGem;
use best_mods::{BestMods, Pool, Situation};
use build_file::{BuildFile, BuildFileError, BuildGem, BuildSkill, SlotGuide, guide_at, want};
use build_fit::{Guide, SkillDamage, SlotGuidance, overall};
use data_catalog::Catalog;
use domain::{EquipSlot, Equipment, Item, ItemClass, Profile};
use pob::{
    Calculator, Character, Enemy, EngineError, Glossary, Loadout, PassiveLabel, Resisted, Summary,
    Swap,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::async_runtime::{spawn, spawn_blocking};
use tokio::sync::watch;

pub struct Build {
    pub file: BuildFile,
    /// The file's notes with the player's corrections.
    pub guides: Vec<SlotGuide>,
}

impl Build {
    pub fn read(data: &str, guides: Vec<SlotGuide>) -> Result<Self, BuildFileError> {
        let file = BuildFile::parse(data)?;
        Ok(Self { file, guides })
    }
}

/// What the build page shows about the calculation.
pub struct Check {
    /// Korean names.
    pub skills: Vec<String>,
    pub unknown: Vec<String>,
}

#[derive(Clone, Default)]
struct Swaps {
    slots: BTreeMap<EquipSlot, Result<Swap, EngineError>>,
    /// See [`Guide::line_damage`].
    lines: BTreeMap<String, f64>,
}

/// What a calculation is about.
#[derive(PartialEq)]
struct Question {
    level: u32,
    /// `BuildFile::at_level` for that level.
    passives: Value,
    equipment: Equipment,
    item: Item,
}

/// Empty until the calculation is done.
type Answer = watch::Receiver<Option<Swaps>>;

#[derive(Default)]
struct Running {
    /// Whoever asks the same meanwhile waits for the same answer.
    questions: Vec<(Arc<Question>, Answer)>,
    /// Somebody was told that a result is not ready.
    late: bool,
}

/// The last character whose resistances were asked for. `None` for an answer
/// that is still being calculated.
type Resists = Option<(Character, Option<Result<Resisted, String>>)>;

pub struct Judge {
    calculator: Arc<Calculator>,
    glossary: PathBuf,
    running: Arc<Mutex<Running>>,
    resists: Arc<Mutex<Resists>>,
    /// Called when results are ready that somebody stopped waiting for.
    ready: Arc<dyn Fn() + Send + Sync>,
}

impl Judge {
    /// `engine` is the folder made by `engine/build.sh`; it may be missing.
    /// So may the player's glossary in `own`, the app's data folder.
    pub fn new(engine: PathBuf, own: &Path, ready: impl Fn() + Send + Sync + 'static) -> Self {
        let glossary = own.join("glossary.json");
        Self {
            calculator: Arc::new(Calculator::new(engine).with_glossary(glossary.clone())),
            glossary,
            running: Arc::default(),
            resists: Arc::default(),
            ready: Arc::new(ready),
        }
    }

    /// Ends Path of Building. Waits for a calculation that is going on.
    pub fn stop(&self) {
        self.calculator.stop();
    }

    /// What the player's glossary holds, if there is one.
    pub async fn glossary(&self) -> Option<Summary> {
        let calculator = self.calculator.clone();
        spawn_blocking(move || calculator.words().ok()?.glossary().cloned())
            .await
            .ok()?
    }

    /// Keeps a copy of the glossary the player chose, or removes it.
    pub async fn set_glossary(&self, data: Option<String>) -> Result<(), String> {
        let (calculator, file) = (self.calculator.clone(), self.glossary.clone());
        // Other lines of the items may be understood from now on.
        let resists = self.resists.clone();
        spawn_blocking(move || {
            match data {
                Some(data) => {
                    Glossary::read(&data).map_err(|e| e.to_string())?;
                    // Written beside it first, so a full disk keeps the old one.
                    let new = file.with_extension("new");
                    std::fs::write(&new, data)
                        .and_then(|()| std::fs::rename(&new, &file))
                        .map_err(|e| format!("용어집을 저장하지 못했습니다. ({e})"))?;
                }
                None => match std::fs::remove_file(&file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        return Err(format!("용어집을 삭제하지 못했습니다. ({e})"));
                    }
                    _ => {}
                },
            }
            calculator.read_words_again();
            *resists.lock().unwrap() = None;
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Loads the word list on first use.
    pub async fn english(&self, item: &Item) -> Option<(String, String)> {
        let (calculator, item) = (self.calculator.clone(), item.clone());
        spawn_blocking(move || calculator.words().ok()?.english(&item))
            .await
            .ok()?
    }

    /// The English name of the item's base. `None` when it is not known.
    pub async fn base_name(&self, item: &Item) -> Option<String> {
        let (calculator, item) = (self.calculator.clone(), item.clone());
        let find = move || calculator.words().ok()?.base_name(&item).map(str::to_owned);
        spawn_blocking(find).await.ok()?
    }

    /// The address of the item's picture, as far as the word list has one.
    pub async fn picture(&self, item: &Item) -> Option<String> {
        let (calculator, item) = (self.calculator.clone(), item.clone());
        let find = move || calculator.words().ok()?.picture(&item).map(str::to_owned);
        spawn_blocking(find).await.ok()?
    }

    /// The skills in the build file, named in Korean where that is possible.
    pub async fn skills(&self, file: &BuildFile) -> Result<Vec<BuildSkill>, String> {
        let (calculator, file) = (self.calculator.clone(), file.clone());
        // Reads the word lists the first time.
        spawn_blocking(move || file.skills(|id| calculator.gem_name(id)))
            .await
            .map_err(|e| e.to_string())
    }

    /// What to call the passives with these ids.
    pub async fn passives(
        &self,
        ids: BTreeSet<String>,
    ) -> Result<BTreeMap<String, PassiveLabel>, String> {
        let calculator = self.calculator.clone();
        spawn_blocking(move || {
            let label = |id: String| (id.clone(), calculator.passive(&id));
            ids.into_iter().map(label).collect()
        })
        .await
        .map_err(|e| e.to_string())
    }

    /// Every gem of the build file, at every level.
    pub async fn gems(&self, build: &Build) -> Vec<PlannedGem> {
        let planned = |gem: BuildGem, supports: Option<String>| PlannedGem {
            name: gem.name,
            min_level: gem.min_level,
            max_level: gem.max_level,
            supports,
        };
        let mut out = Vec::new();
        for skill in self.skills(&build.file).await.unwrap_or_default() {
            let name = skill.gem.name.clone();
            out.push(planned(skill.gem, None));
            let supports = skill.supports.into_iter();
            out.extend(supports.map(|s| planned(s, Some(name.clone()))));
        }
        out
    }

    pub async fn check(
        &self,
        build: &Build,
        profile: &Profile,
        equipment: Equipment,
    ) -> Result<Check, String> {
        let level = profile
            .stats
            .level
            .ok_or("캐릭터 레벨을 입력하면 스킬 피해를 계산할 수 있습니다.")?;
        let calculator = self.calculator.clone();
        let passives = build.file.at_level(level);
        spawn_blocking(move || {
            let loaded = calculator.load(&Loadout {
                level,
                build: &passives,
                equipment: &equipment,
            })?;
            let words = calculator.words()?;
            let korean = |s: &String| words.gem(s).to_owned();
            Ok(Check {
                skills: loaded.skills.iter().map(korean).collect(),
                unknown: loaded.unknown,
            })
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e: EngineError| e.to_string())
    }

    /// `None` when it is not done before `deadline`. It goes on in the
    /// background then, and `ready` is called at the end.
    pub async fn resistances(
        &self,
        character: Character,
        deadline: Instant,
    ) -> Option<Result<Resisted, String>> {
        {
            let mut resists = self.resists.lock().unwrap();
            if let Some((known, answer)) = &*resists
                && *known == character
            {
                return answer.clone();
            }
            *resists = Some((character.clone(), None));
        }
        let (calculator, resists) = (self.calculator.clone(), self.resists.clone());
        let ready = self.ready.clone();
        let work = spawn(async move {
            let asked = character.clone();
            let answer = spawn_blocking(move || calculator.resistances(&asked)).await;
            let answer = match answer {
                Ok(done) => done.map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            {
                let mut resists = resists.lock().unwrap();
                if let Some((known, kept)) = &mut *resists
                    && *known == character
                {
                    *kept = Some(answer.clone());
                }
            }
            ready();
            answer
        });
        tokio::time::timeout_at(deadline.into(), work)
            .await
            .ok()?
            .ok()
    }

    /// Everything the build file says about the slots `item` fits. Damage
    /// that is not calculated before `deadline` is left out for now.
    pub async fn guide(
        &self,
        build: &Build,
        profile: &Profile,
        equipment: &Equipment,
        item: &Item,
        deadline: Instant,
    ) -> Guide {
        let slots = item.class.slots();
        let mut out = Guide {
            build_name: build.file.name.clone(),
            ..Guide::default()
        };
        let Some(level) = profile.stats.level else {
            for slot in slots {
                let problem =
                    "캐릭터 레벨을 입력하지 않아 빌드 파일을 적용하지 못했습니다.".to_owned();
                let guidance = SlotGuidance {
                    problem: Some(problem),
                    ..SlotGuidance::default()
                };
                out.slots.insert(*slot, guidance);
            }
            return out;
        };
        let mut swaps = self.swaps(build, level, equipment, item, deadline).await;
        if item.class == ItemClass::Jewel {
            self.describe(&mut out, build, level).await;
            if let Some(swaps) = &mut swaps {
                out.line_damage = std::mem::take(&mut swaps.lines);
            }
        }
        for slot in slots {
            let mut guidance = noted(build, *slot, level);
            match swaps.as_mut().map(|s| s.slots.remove(slot)) {
                Some(Some(Ok(swap))) => self.add_damage(&mut guidance, swap, equipment),
                Some(Some(Err(e))) => guidance.problem = Some(e.to_string()),
                // Nothing worn there, so nothing to compare with.
                Some(None) => {}
                None => {
                    guidance.problem = Some("스킬 피해를 계산하는 중입니다.".to_owned());
                }
            }
            out.slots.insert(*slot, guidance);
        }
        out
    }

    /// Which modifiers do the most in the slot, in place of those of the worn
    /// item there. Takes about a second. The text says why the damage is not
    /// part of it.
    pub async fn best_mods(
        &self,
        build: &Build,
        profile: &Profile,
        level: u32,
        equipment: &Equipment,
        slot: EquipSlot,
    ) -> Result<(BestMods, Option<String>), String> {
        let calculator = self.calculator.clone();
        let passives = build.file.at_level(level);
        let guidance = noted(build, slot, level);
        let (profile, equipment) = (profile.clone(), equipment.clone());
        spawn_blocking(move || {
            let worn = equipment
                .get(&slot)
                .ok_or("이 부위에 등록한 장비가 없습니다.")?;
            let loadout = Loadout {
                level,
                build: &passives,
                equipment: &equipment,
            };
            let situation = Situation {
                slot,
                worn,
                item_level: level,
                profile: &profile,
                guidance: &guidance,
            };
            let mut problem = None;
            let shares = |item: &Item| match calculator.swap(&loadout, slot, item) {
                Ok(swap) => Some(shares(&swap)),
                Err(e) => {
                    problem.get_or_insert(e.to_string());
                    None
                }
            };
            let best = best_mods::best(&situation, Pool::embedded(), Catalog::embedded(), shares);
            if best.set_damage.is_none() && problem.is_none() {
                problem = Some("주무기를 등록하면 스킬 피해도 계산할 수 있습니다.".to_owned());
            }
            Ok((best, problem))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// No note is about jewels, so they are judged by the whole build.
    async fn describe(&self, out: &mut Guide, build: &Build, level: u32) {
        let notes = EquipSlot::ALL.map(|slot| noted(build, slot, level));
        out.overall = overall(&notes);
        let hands = [EquipSlot::MainHand, EquipSlot::OffHand];
        out.hand_notes = hands.map(|slot| noted(build, slot, level).note).join("\n");
        let skills = self.skills(&build.file).await.unwrap_or_default();
        out.skills = skills
            .into_iter()
            .map(|s| s.gem)
            .filter(|gem| gem.used_at(level))
            .map(|gem| gem.name)
            .collect();
    }

    fn add_damage(&self, guidance: &mut SlotGuidance, swap: Swap, equipment: &Equipment) {
        if swap.damage.is_empty() {
            guidance.problem = Some(
                if equipment.contains_key(&EquipSlot::MainHand) {
                    "이 빌드의 스킬 피해를 계산하지 못했습니다."
                } else {
                    "주무기를 등록하면 스킬 피해도 계산할 수 있습니다."
                }
                .to_owned(),
            );
            return;
        }
        let words = self.calculator.words();
        let name = |english: &str| match &words {
            Ok(w) => w.gem(english).to_owned(),
            Err(_) => english.to_owned(),
        };
        guidance.damage = swap
            .damage
            .iter()
            .map(|d| SkillDamage {
                skill: name(&d.skill),
                boss: d.enemy == Enemy::Boss,
                before: d.before,
                after: d.after,
            })
            .collect();
        guidance.ignored = swap.ignored;
        guidance.ignored_worn = swap.ignored_worn;
    }

    /// `None` when it is not done in time. It goes on in the background then,
    /// and `ready` is called once everything that was started has finished.
    async fn swaps(
        &self,
        build: &Build,
        level: u32,
        equipment: &Equipment,
        item: &Item,
        deadline: Instant,
    ) -> Option<Swaps> {
        let slots: Vec<EquipSlot> = item
            .class
            .slots()
            .iter()
            .copied()
            .filter(|s| equipment.contains_key(s))
            .collect();
        let single = single_lines(item, equipment);
        if slots.is_empty() && single.is_empty() {
            return Some(Swaps::default());
        }
        let question = Arc::new(Question {
            level,
            passives: build.file.at_level(level),
            equipment: equipment.clone(),
            item: item.clone(),
        });
        let mut answer = self.ask(question, slots, single);
        let done = tokio::time::timeout_at(deadline.into(), answer.wait_for(Option::is_some));
        if let Ok(done) = done.await {
            return done.ok()?.clone();
        }
        // It may have been done just now, too late to refresh for this one.
        let mut running = self.running.lock().unwrap();
        let swaps = answer.borrow().clone();
        running.late |= swaps.is_none();
        swaps
    }

    /// Starts the calculation, or joins the one that is going on.
    fn ask(
        &self,
        question: Arc<Question>,
        slots: Vec<EquipSlot>,
        single: Vec<(EquipSlot, String, Item)>,
    ) -> Answer {
        let mut running = self.running.lock().unwrap();
        let mut questions = running.questions.iter();
        if let Some((_, answer)) = questions.find(|(asked, _)| *asked == question) {
            return answer.clone();
        }
        let (send, answer) = watch::channel(None);
        running.questions.push((question.clone(), answer.clone()));
        drop(running);

        let (calculator, asked) = (self.calculator.clone(), question.clone());
        let work = spawn_blocking(move || {
            let loadout = Loadout {
                level: asked.level,
                build: &asked.passives,
                equipment: &asked.equipment,
            };
            let mut lines = BTreeMap::new();
            for (slot, text, item) in single {
                let swap = calculator.swap(&loadout, slot, &item);
                if let Some(gain) = swap.ok().and_then(|s| mean_change(&s)) {
                    lines.insert(text, gain);
                }
            }
            let swaps = slots.into_iter();
            let swaps = swaps.map(|slot| (slot, calculator.swap(&loadout, slot, &asked.item)));
            Swaps {
                slots: swaps.collect(),
                lines,
            }
        });
        let (running, ready) = (self.running.clone(), self.ready.clone());
        spawn(async move {
            let swaps = work.await.ok();
            let refresh = {
                let mut running = running.lock().unwrap();
                running
                    .questions
                    .retain(|(q, _)| !Arc::ptr_eq(q, &question));
                send.send_replace(swaps);
                running.questions.is_empty() && std::mem::take(&mut running.late)
            };
            if refresh {
                ready();
            }
        });
        answer
    }
}

/// What the build file says about every slot, without any calculation.
pub fn notes(build: &Build, level: u32) -> Guide {
    Guide {
        build_name: build.file.name.clone(),
        slots: EquipSlot::ALL
            .into_iter()
            .map(|slot| (slot, noted(build, slot, level)))
            .collect(),
        ..Guide::default()
    }
}

/// What the build file says about a slot.
fn noted(build: &Build, slot: EquipSlot, level: u32) -> SlotGuidance {
    let guide = guide_at(&build.guides, slot, level);
    SlotGuidance {
        note: guide.map(|g| g.note.clone()).unwrap_or_default(),
        wants: guide.map(|g| wants(&g.wants)).unwrap_or_default(),
        ..SlotGuidance::default()
    }
}

/// Each line of a jewel as a jewel of its own, for a socket that is empty.
fn single_lines(item: &Item, equipment: &Equipment) -> Vec<(EquipSlot, String, Item)> {
    let mut sockets = EquipSlot::JEWELS.into_iter();
    let free = sockets.find(|s| !equipment.contains_key(s));
    let Some(free) = free.filter(|_| item.class == ItemClass::Jewel) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (m, line) in item
        .mods
        .iter()
        .flat_map(|m| m.lines.iter().map(move |l| (m, l)))
    {
        if line.stat.is_none() || line.per_passive.is_some() {
            continue;
        }
        let mut alone = m.clone();
        alone.lines = vec![line.clone()];
        let jewel = Item {
            mods: vec![alone],
            ..item.clone()
        };
        out.push((free, line.text.clone(), jewel));
    }
    out
}

/// The damage of every skill and enemy as a share of what it is now.
fn shares(swap: &Swap) -> Vec<f64> {
    let known = swap.damage.iter().filter(|d| d.before > 0.0);
    known.map(|d| d.after / d.before).collect()
}

fn mean_change(swap: &Swap) -> Option<f64> {
    let shares = shares(swap);
    (!shares.is_empty()).then(|| shares.iter().sum::<f64>() / shares.len() as f64 - 1.0)
}

/// Each want as its label and catalog stats.
fn wants(ids: &[String]) -> Vec<(String, Vec<String>)> {
    ids.iter()
        .filter_map(|id| want(id))
        .map(|w| {
            let stats = w.stats.iter().map(|s| (*s).to_owned()).collect();
            (w.label.to_owned(), stats)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;
    use tauri::async_runtime::block_on;

    #[test]
    fn a_glossary_is_kept_until_it_is_removed() {
        let own = std::env::temp_dir().join(format!("glossary-{}", std::process::id()));
        std::fs::create_dir_all(&own).unwrap();
        let start = || Judge::new("nowhere".into(), &own, || ());
        let judge = start();
        assert_eq!(block_on(judge.glossary()), None);
        assert!(block_on(judge.set_glossary(None)).is_ok());

        let good = r##"{"format": 1, "made": "2026-01-02",
            "names": [{"kind": "gem", "ko": "시험 젬", "en": "Test Gem"}],
            "stats": [{"ko": "시험 #", "en": "Test #"}]}"##;
        block_on(judge.set_glossary(Some(good.into()))).unwrap();
        assert!(block_on(judge.set_glossary(Some("{}".into()))).is_err());
        // Both the running app and the next start know it.
        for judge in [&judge, &start()] {
            assert_eq!(block_on(judge.glossary()).unwrap().made, "2026-01-02");
        }

        block_on(judge.set_glossary(None)).unwrap();
        assert_eq!(block_on(judge.glossary()), None);
        std::fs::remove_dir_all(&own).unwrap();
    }

    const STAFF: &str =
        include_str!("../../../../crates/item-parser/tests/fixtures/ko/staff_rare.txt");

    /// The overlay and the main window ask about the same item at once, and
    /// both ask again after every refresh. Telling one of them to wait while
    /// the other gets the answer made them refresh each other over and over.
    #[test]
    fn everybody_who_asks_at_once_gets_the_answer() {
        let refreshes = Arc::new(AtomicU32::new(0));
        let counted = refreshes.clone();
        let judge = Judge::new("nowhere".into(), "nowhere".as_ref(), move || {
            counted.fetch_add(1, Ordering::Relaxed);
        });
        let text = include_str!("../../../../crates/build-file/tests/fixtures/small.build");
        let build = Build::read(text, Vec::new()).unwrap();
        let mut profile = Profile::named("Mine");
        profile.stats.level = Some(30);
        let staff = item_parser::parse(STAFF).unwrap();
        let worn = Equipment::from([(EquipSlot::MainHand, staff.clone())]);
        let deadline = Instant::now() + Duration::from_secs(20);
        let ask = || judge.guide(&build, &profile, &worn, &staff, deadline);
        let (one, two) = block_on(async { tokio::join!(ask(), ask()) });
        for guide in [one, two] {
            // The program is missing in this test, and that is the answer.
            let problem = guide.slots[&EquipSlot::MainHand].problem.clone().unwrap();
            assert!(problem.contains("설치되어"), "{problem}");
        }
        assert_eq!(refreshes.load(Ordering::Relaxed), 0);
    }
}
