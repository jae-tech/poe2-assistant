//! What the running app holds in memory, and the path from a hotkey press to
//! a result. Nothing here depends on a window, so it can be tested.

use crate::build::{Build, Judge};
use analysis::{Analysis, Context, analyze};
use domain::{Equipment, Profile};
use persistence::{Store, StoreError, now};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use ts_rs::TS;

/// Read by the app only when the player presses a hotkey.
pub trait ReadClipboard {
    fn read_text(&self) -> Option<String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OverlayView {
    Summary,
    Compare,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OverlayState {
    pub view: OverlayView,
    pub analysis: Option<Analysis>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListedItem {
    /// Set for saved items only.
    #[ts(type = "number | null")]
    pub id: Option<i64>,
    #[ts(type = "number")]
    pub at: i64,
    pub analysis: Analysis,
}

const MAX_RECENT: usize = 20;
/// How long a result waits for Path of Building. What is not ready by then
/// arrives later through a refresh.
const PATIENCE: Duration = Duration::from_millis(1500);

struct Recent {
    at: i64,
    key: String,
    raw: String,
}

/// The overlay's last request: the text, or why there is none.
struct Shown {
    view: OverlayView,
    raw: Result<String, String>,
}

pub struct Session {
    pub store: Store,
    pub judge: Judge,
    recent: Mutex<Vec<Recent>>,
    shown: Mutex<Option<Shown>>,
}

impl Session {
    pub fn new(store: Store, judge: Judge) -> Self {
        Self {
            store,
            judge,
            recent: Mutex::default(),
            shown: Mutex::default(),
        }
    }

    /// The active character with the equipment registered in the app.
    pub async fn character(&self) -> Result<(Option<Profile>, Equipment), StoreError> {
        let Some(profile) = self.store.active_profile().await? else {
            return Ok((None, Equipment::new()));
        };
        let equipment = self.store.equipment(profile.id).await?;
        let items = equipment
            .into_iter()
            .filter_map(|(slot, raw)| Some((slot, item_parser::parse(&raw).ok()?)))
            .collect();
        Ok((Some(profile), items))
    }

    /// The active character's build file.
    pub async fn build(&self) -> Result<Option<Build>, StoreError> {
        let Some(profile) = self.store.active_profile().await? else {
            return Ok(None);
        };
        let stored = self.store.build(profile.id).await?;
        // The text was checked when it was imported.
        Ok(stored.and_then(|(data, guides)| Build::read(&data, guides).ok()))
    }

    /// Starts Path of Building before the first hotkey needs it.
    pub async fn prepare(&self) {
        if let (Ok((Some(profile), equipment)), Ok(Some(build))) =
            (self.character().await, self.build().await)
        {
            let _ = self.judge.check(&build, &profile, equipment).await;
        }
    }

    pub async fn analyze(&self, raw: &str) -> Result<Analysis, String> {
        self.analyze_until(raw, Instant::now() + PATIENCE).await
    }

    async fn analyze_until(&self, raw: &str, deadline: Instant) -> Result<Analysis, String> {
        let item = item_parser::parse(raw).map_err(|e| e.to_string())?;
        let prices = self
            .store
            .prices(&market::item_key(&item))
            .await
            .map_err(|e| e.to_string())?;
        let (profile, equipment) = self.character().await.map_err(|e| e.to_string())?;
        let build = self.build().await.map_err(|e| e.to_string())?;
        let guide = match (&build, &profile) {
            (Some(build), Some(profile)) => Some(
                self.judge
                    .guide(build, profile, &equipment, &item, deadline)
                    .await,
            ),
            _ => None,
        };
        let context = Context {
            profile: profile.as_ref(),
            equipment: &equipment,
            guide: guide.as_ref(),
        };
        analyze(raw, &context, |_| prices).map_err(|e| e.to_string())
    }

    /// Analyzes and lists the item under "recent" until the app closes.
    pub async fn analyze_and_remember(&self, raw: &str) -> Result<Analysis, String> {
        let analysis = self.analyze(raw).await?;
        let mut recent = self.recent.lock().unwrap();
        recent.retain(|r| r.key != analysis.item_key);
        recent.insert(
            0,
            Recent {
                at: now(),
                key: analysis.item_key.clone(),
                raw: raw.to_owned(),
            },
        );
        recent.truncate(MAX_RECENT);
        Ok(analysis)
    }

    /// One hotkey press: exactly one clipboard read, whatever it holds.
    pub async fn analyze_clipboard(
        &self,
        clipboard: &impl ReadClipboard,
        view: OverlayView,
    ) -> OverlayState {
        let text = clipboard.read_text();
        let raw = match text {
            None => {
                Err("클립보드에 글이 없습니다. 아이템을 Ctrl+C로 먼저 복사해 주세요.".to_owned())
            }
            Some(text) => self.analyze_and_remember(&text).await.map(|_| text),
        };
        *self.shown.lock().unwrap() = Some(Shown { view, raw });
        self.overlay_state().await
    }

    /// Judged again on every call, so newly registered equipment counts.
    pub async fn overlay_state(&self) -> OverlayState {
        let shown = self
            .shown
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| (s.view, s.raw.clone()));
        let (view, raw) = shown.unwrap_or((OverlayView::Summary, Err(String::new())));
        let result = match raw {
            Ok(raw) => self.analyze(&raw).await,
            Err(e) => Err(e),
        };
        match result {
            Ok(a) => OverlayState {
                view,
                analysis: Some(a),
                error: None,
            },
            Err(e) => OverlayState {
                view,
                analysis: None,
                error: (!e.is_empty()).then_some(e),
            },
        }
    }

    pub async fn recent(&self) -> Vec<ListedItem> {
        let raws: Vec<(i64, String)> = {
            let recent = self.recent.lock().unwrap();
            recent.iter().map(|r| (r.at, r.raw.clone())).collect()
        };
        let mut out = Vec::new();
        let deadline = Instant::now() + PATIENCE;
        for (at, raw) in raws {
            if let Ok(analysis) = self.analyze_until(&raw, deadline).await {
                out.push(ListedItem {
                    id: None,
                    at,
                    analysis,
                });
            }
        }
        out
    }

    pub async fn saved(&self) -> Result<Vec<ListedItem>, StoreError> {
        let mut out = Vec::new();
        let deadline = Instant::now() + PATIENCE;
        for item in self.store.saved_items().await? {
            if let Ok(analysis) = self.analyze_until(&item.raw, deadline).await {
                out.push(ListedItem {
                    id: Some(item.id),
                    at: item.saved_at,
                    analysis,
                });
            }
        }
        Ok(out)
    }

    pub fn forget(&self) {
        self.recent.lock().unwrap().clear();
        *self.shown.lock().unwrap() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::EquipSlot;
    use std::cell::Cell;
    use tauri::async_runtime::block_on;

    const RING: &str =
        include_str!("../../../../crates/item-parser/tests/fixtures/ko/ring_rare_ruby.txt");

    struct Fake {
        text: Option<&'static str>,
        reads: Cell<u32>,
    }

    impl ReadClipboard for Fake {
        fn read_text(&self) -> Option<String> {
            self.reads.set(self.reads.get() + 1);
            self.text.map(str::to_owned)
        }
    }

    fn clipboard(text: Option<&'static str>) -> Fake {
        Fake {
            text,
            reads: Cell::new(0),
        }
    }

    fn session() -> Session {
        let judge = Judge::new("nowhere".into(), || ());
        Session::new(block_on(Store::in_memory()).unwrap(), judge)
    }

    #[test]
    fn one_press_reads_the_clipboard_exactly_once() {
        for text in [Some(RING), Some("아이템이 아닌 글"), None] {
            let (s, c) = (session(), clipboard(text));
            block_on(s.analyze_clipboard(&c, OverlayView::Summary));
            assert_eq!(c.reads.get(), 1);
        }
    }

    #[test]
    fn showing_the_result_again_does_not_read() {
        let (s, c) = (session(), clipboard(Some(RING)));
        block_on(s.analyze_clipboard(&c, OverlayView::Compare));
        let again = block_on(s.overlay_state());
        assert_eq!(c.reads.get(), 1);
        assert_eq!(again.view, OverlayView::Compare);
        assert_eq!(again.analysis.unwrap().item.title(), "거대한 나사선");
    }

    #[test]
    fn other_text_is_neither_kept_nor_shown() {
        let (s, c) = (session(), clipboard(Some("비밀번호 1234")));
        let state = block_on(s.analyze_clipboard(&c, OverlayView::Summary));
        assert!(state.analysis.is_none());
        assert!(!state.error.unwrap().contains("1234"));
        assert!(block_on(s.recent()).is_empty());
    }

    #[test]
    fn the_same_item_is_listed_once() {
        let s = session();
        block_on(s.analyze_and_remember(RING)).unwrap();
        block_on(s.analyze_and_remember(RING)).unwrap();
        assert_eq!(block_on(s.recent()).len(), 1);
    }

    #[test]
    fn nothing_is_stored_without_being_asked() {
        let s = session();
        block_on(s.analyze_and_remember(RING)).unwrap();
        assert!(block_on(s.store.saved_items()).unwrap().is_empty());
    }

    #[test]
    fn registered_equipment_changes_the_shown_result() {
        let (s, c) = (session(), clipboard(Some(RING)));
        let p = block_on(s.store.save_profile(Profile::default())).unwrap();
        block_on(s.analyze_clipboard(&c, OverlayView::Summary));
        block_on(s.store.set_equipment(p.id, EquipSlot::RingLeft, Some(RING))).unwrap();
        let state = block_on(s.overlay_state());
        let slot = &state.analysis.unwrap().fit.slots[0];
        assert_eq!(slot.replaces, ["거대한 나사선"]);
    }

    #[test]
    fn the_build_file_judges_even_without_the_engine() {
        let s = session();
        let p = Profile {
            stats: domain::CharacterStats {
                level: Some(30),
                ..Default::default()
            },
            ..Default::default()
        };
        const STAFF: &str =
            include_str!("../../../../crates/item-parser/tests/fixtures/ko/staff_rare.txt");
        let p = block_on(s.store.save_profile(p)).unwrap();
        block_on(
            s.store
                .set_equipment(p.id, EquipSlot::MainHand, Some(STAFF)),
        )
        .unwrap();
        let text = include_str!("../../../../crates/build-file/tests/fixtures/small.build");
        let guides = build_file::BuildFile::parse(text).unwrap().guides();
        block_on(s.store.set_build(p.id, text, &guides)).unwrap();
        let fit = block_on(s.analyze(STAFF)).unwrap().fit;
        assert!(fit.build_label.unwrap().starts_with("빌드 파일"));
        assert!(!fit.slots[0].wants.is_empty());
        assert!(fit.slots[0].warnings.iter().any(|w| w.contains("설치되어")));
    }
}
