//! Joins the player's build file with Path of Building's numbers.

use build_file::{BuildFile, BuildFileError, BuildSkill, SlotGuide, guide_at, want};
use build_fit::{Guide, SkillDamage, SlotGuidance};
use domain::{EquipSlot, Equipment, Item, Profile};
use pob::{Calculator, Enemy, EngineError, Glossary, Loadout, PassiveLabel, Summary, Swap};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::async_runtime::{spawn, spawn_blocking};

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

type Swaps = BTreeMap<EquipSlot, Result<Swap, EngineError>>;

#[derive(Default)]
struct Running {
    items: BTreeSet<String>,
    /// Somebody was told that a result is not ready.
    late: bool,
}

pub struct Judge {
    calculator: Arc<Calculator>,
    glossary: PathBuf,
    running: Arc<Mutex<Running>>,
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
            slots: BTreeMap::new(),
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
        for slot in slots {
            let guide = guide_at(&build.guides, *slot, level);
            let mut guidance = SlotGuidance {
                note: guide.map(|g| g.note.clone()).unwrap_or_default(),
                wants: guide.map(|g| wants(&g.wants)).unwrap_or_default(),
                ..SlotGuidance::default()
            };
            match swaps.as_mut().map(|s| s.remove(slot)) {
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
        if slots.is_empty() {
            return Some(Swaps::new());
        }
        let key = format!("{item:?}");
        {
            let mut running = self.running.lock().unwrap();
            if !running.items.insert(key.clone()) {
                running.late = true;
                return None;
            }
        }
        let calculator = self.calculator.clone();
        let (passives, equipment, item) =
            (build.file.at_level(level), equipment.clone(), item.clone());
        let work = spawn_blocking(move || {
            let loadout = Loadout {
                level,
                build: &passives,
                equipment: &equipment,
            };
            slots
                .into_iter()
                .map(|slot| (slot, calculator.swap(&loadout, slot, &item)))
                .collect::<Swaps>()
        });
        let (running, ready) = (self.running.clone(), self.ready.clone());
        let (send, answer) = tokio::sync::oneshot::channel();
        spawn(async move {
            let unread = match work.await {
                Ok(swaps) => send.send(swaps).is_err(),
                Err(_) => false,
            };
            let refresh = {
                let mut running = running.lock().unwrap();
                running.items.remove(&key);
                running.late |= unread;
                running.items.is_empty() && std::mem::take(&mut running.late)
            };
            if refresh {
                ready();
            }
        });
        tokio::time::timeout_at(deadline.into(), answer)
            .await
            .ok()?
            .ok()
    }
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
}
