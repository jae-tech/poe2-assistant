//! What the running app holds in memory, and the path from a hotkey press to
//! a result. Nothing here depends on a window, so it can be tested.

use crate::build::{Build, Judge};
use crate::filter::Filters;
use crate::prices::Prices;
use crate::trial_screen::Screen;
use analysis::{Action, Advice, Analysis, Context, analyze};
use campaign::Progress;
use domain::{EquipSlot, Equipment, GoodsKind, Item, Profile, Rarity, Resistances};
use game_log::{Happening, Seen};
use market::{EnglishName, GlobalPrice, ListedPrice, Listing, OrbCosts};
use persistence::{Store, StoreError, now};
use pob::Character;
use roadmap::{Confirmed, Taken};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use trial::relics::{self, Altar, Judged};
use trial::sekhema::{SekhemaAdded, SekhemaRun};
use trial::{Added, Run};
use ts_rs::TS;

/// Read by the app only when the player presses a hotkey, or copies something
/// in the game or while the overlay is open.
pub trait ReadClipboard {
    fn read_text(&self) -> Option<String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OverlayView {
    Summary,
    Compare,
    /// The choices of the Trial of Chaos.
    Trial,
    /// The rooms of the Trial of the Sekhemas.
    Sekhema,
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

/// Resistances worked out from what the app knows of the character.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Calculated {
    /// `None` while there is no result; `notes` says why.
    pub resistances: Option<Resistances>,
    /// What went into it.
    pub sources: Vec<String>,
    /// What is missing in it.
    pub notes: Vec<String>,
}

impl Calculated {
    fn nothing(why: &str) -> Self {
        Self {
            notes: vec![why.to_owned()],
            ..Self::default()
        }
    }
}

/// Where resistances come from. Weapons rarely have any.
const ARMOUR_AND_JEWELLERY: [EquipSlot; 8] = [
    EquipSlot::Helmet,
    EquipSlot::Body,
    EquipSlot::Gloves,
    EquipSlot::Boots,
    EquipSlot::Amulet,
    EquipSlot::RingLeft,
    EquipSlot::RingRight,
    EquipSlot::Belt,
];
/// With fewer of them registered, the result would only look like a character
/// without resistances.
const ENOUGH_WORN: usize = 4;

fn names(slots: &[EquipSlot]) -> String {
    let names: Vec<_> = slots.iter().map(|s| s.label_ko()).collect();
    names.join(", ")
}

const ACCOUNT: &str = "account";

/// The last reading of the account.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountRead {
    pub read_at: Option<i64>,
    pub characters: u32,
}

/// What the account's character page gave.
#[derive(Debug, Deserialize)]
pub struct Read {
    /// The character played last.
    pub latest: Option<String>,
    pub characters: Vec<SiteCharacter>,
    /// What they wear, for some of the characters.
    #[serde(default)]
    pub worn: BTreeMap<String, Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteCharacter {
    pub name: String,
    #[serde(default)]
    pub class_name: String,
    pub level: u32,
    pub league: Option<String>,
}

const FOLLOWED: &str = "gameLog";

/// What the game's log has already changed here.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Followed {
    /// The character the log named last.
    pub current: Option<String>,
    /// Characters the player deleted. The log does not bring them back.
    pub hidden: Vec<String>,
}

const PICTURES: &str = "pictures";

/// Addresses of pictures that the installed word list may not have, by the
/// name of a unique or the base of anything else.
type Addresses = BTreeMap<String, String>;

fn confirmed_key(profile: i64) -> String {
    format!("roadmap.{profile}")
}

fn progress_key(profile: i64) -> String {
    format!("campaign.{profile}")
}

fn taken_key(profile: i64) -> String {
    format!("passives.{profile}")
}

/// A trial can be played before the app knows any character.
fn trial_key(profile: Option<i64>) -> String {
    format!("trial.{}", profile.unwrap_or(0))
}

fn sekhema_key(profile: Option<i64>) -> String {
    format!("sekhema.{}", profile.unwrap_or(0))
}

/// The relics lie in a locker that all characters share.
const RELICS: &str = "relics";

const MAX_RECENT: usize = 20;
/// About as much as two stash tabs hold.
const MAX_COPIED: usize = 300;
/// How long a result waits for Path of Building. What is not ready by then
/// arrives later through a refresh.
const PATIENCE: Duration = Duration::from_millis(1500);
/// The first item of a kind can need several lists of prices.
const PRICE_PATIENCE: Duration = Duration::from_secs(30);

/// Starting Path of Building can take this long.
const PREPARING: Duration = Duration::from_secs(90);

struct Recent {
    at: i64,
    key: String,
    raw: String,
}

/// A search for items like one, and how it ended.
enum Search {
    Going,
    Found(Vec<Listing>),
    /// What to tell the player.
    Failed(String),
}

struct Searched {
    at: i64,
    search: Search,
}

/// Enough for an evening of looking things up.
const MAX_SEARCHES: usize = 100;
/// How long prices are good for.
const SEARCHED_FOR: i64 = 60 * 60;
/// How soon a failed search is made again by itself.
const TRIED_AGAIN: i64 = 5 * 60;

/// The overlay's last request: the text, or why there is none.
struct Shown {
    view: OverlayView,
    raw: Result<String, String>,
}

pub struct Session {
    pub store: Store,
    pub judge: Judge,
    pub filters: Filters,
    prices: Prices,
    recent: Mutex<Vec<Recent>>,
    /// What was copied since the list was last cleared, the last first, as it
    /// was judged then. Judging hundreds again on every change takes too long.
    copied: Mutex<Vec<ListedItem>>,
    shown: Mutex<Option<Shown>>,
    /// By the key of the item. Gone when the app closes.
    searches: Mutex<HashMap<String, Searched>>,
    /// The area the game's log named last.
    area: Mutex<Option<String>>,
    /// Held while the running trial is changed.
    trial: tokio::sync::Mutex<()>,
    /// The trial read last, which an unreadable screen is taken for.
    last_trial: Mutex<OverlayView>,
    /// Held while the known pictures are changed.
    pictures: tokio::sync::Mutex<()>,
}

/// Brings class and level up to date. The log and the site are each behind at
/// times, but nobody loses a level. Another class means another character
/// that took the name.
fn update(profile: &mut Profile, seen: &Seen) {
    let (class, ascendancy) = crate::classes::split(&seen.class);
    // 0.4.0 to 0.5.1 saved the account page's code, such as `Mercenary2`.
    let saved = crate::classes::split(&profile.class_name).0;
    let same = saved.is_empty() || saved == class;
    // The line can be older than the ascendancy the player chose.
    if !ascendancy.is_empty() || !same {
        profile.ascendancy = ascendancy.to_owned();
    }
    profile.class_name = class.to_owned();
    let before = profile.stats.level.filter(|_| same).unwrap_or(0);
    profile.stats.level = Some(seen.level.max(before));
}

fn trial_note(added: Added) -> &'static str {
    match added {
        Added::Joined => "",
        Added::Nothing => {
            "화면에서 선택지를 찾지 못했습니다. 선택지나 시련 지도의 방에 마우스를 올려 설명이 보일 때 다시 눌러 주세요."
        }
        Added::Replaced => {
            "새 선택지로 바꿨습니다. 지난번에 고른 선택지가 기록되지 않았다면 가이드에서 추가해 주세요."
        }
        Added::InEffect => "이미 적용 중인 불이익입니다. 새 시련이라면 가이드에서 초기화해 주세요.",
        Added::TooMany => {
            "선택지를 4개 넘게 찾아 구분하지 못했습니다. 하나씩 마우스를 올리고 다시 눌러 주세요."
        }
    }
}

fn sekhema_note(added: SekhemaAdded, found_held: bool) -> &'static str {
    match (added, found_held) {
        (SekhemaAdded::Joined, _) => "",
        (SekhemaAdded::Replaced, _) => {
            "새 방으로 바꿨습니다. 지난번에 들어간 방이 기록되지 않았다면 받은 고난을 가이드에서 추가해 주세요."
        }
        (SekhemaAdded::HeldOnly, true) => "적용 중인 은혜와 고난을 기록했습니다.",
        (SekhemaAdded::HeldOnly, false) => {
            "화면에서 방을 찾지 못했습니다. 시련 지도에서 방에 마우스를 올려 설명이 보일 때 다시 눌러 주세요."
        }
    }
}

/// What the player's other relics say about a copied one.
fn relic_advice(advice: &mut Advice, altar: &Altar, relic: &relics::Relic) {
    let (action, label, why) = match relics::judge(altar, relic) {
        Judged::Unique => (
            Action::Keep,
            "고유 유물",
            "시련 수가 4인 바리야에서만 쓸 수 있고 쓰면 사라집니다".to_owned(),
        ),
        _ if altar.relics.is_empty() => {
            let why = "유물 목록에 추가하면 함께 놓을 조합을 알려 드립니다".to_owned();
            advice.reasons.insert(0, why);
            advice.reasons.truncate(3);
            return;
        }
        Judged::Unused => (
            Action::Undecided,
            "지금 조합에는 필요 없음",
            "목록에 있는 유물만으로 만든 조합이 더 좋습니다".to_owned(),
        ),
        Judged::Used { instead_of } if instead_of.is_empty() => (
            Action::Keep,
            "유물 조합에 사용",
            "목록에 있는 유물과 함께 놓으면 좋습니다".to_owned(),
        ),
        Judged::Used { instead_of } => (
            Action::Keep,
            "유물 조합에 사용",
            format!("대신 뺄 유물: {}", instead_of.join(", ")),
        ),
    };
    advice.action = action;
    advice.label = label.to_owned();
    advice.reasons.insert(0, why);
    advice.reasons.truncate(3);
}

impl Session {
    pub fn new(store: Store, judge: Judge, prices: Prices) -> Self {
        Self {
            store,
            judge,
            filters: Filters::default(),
            prices,
            recent: Mutex::default(),
            copied: Mutex::default(),
            shown: Mutex::default(),
            searches: Mutex::default(),
            area: Mutex::default(),
            trial: tokio::sync::Mutex::default(),
            last_trial: Mutex::new(OverlayView::Trial),
            pictures: tokio::sync::Mutex::default(),
        }
    }

    pub fn with_filters(self, filters: Filters) -> Self {
        Self { filters, ..self }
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

    /// The active character with calculated resistances where the player typed
    /// none. What is not ready before `deadline` stays unknown for now.
    pub async fn whole_character(
        &self,
        deadline: Instant,
    ) -> Result<(Option<Profile>, Equipment), StoreError> {
        let (mut profile, equipment) = self.character().await?;
        if let Some(p) = &mut profile {
            let calculated = self.calculated(p, &equipment, deadline).await?;
            if let Some(r) = calculated.resistances {
                p.stats.fill(r);
            }
        }
        Ok((profile, equipment))
    }

    /// Works out the resistances from the equipment, the passives and the
    /// quest rewards.
    pub async fn calculated(
        &self,
        profile: &Profile,
        equipment: &Equipment,
        deadline: Instant,
    ) -> Result<Calculated, StoreError> {
        let Some(level) = profile.stats.level else {
            return Ok(Calculated::nothing("레벨을 입력하면 저항을 계산합니다."));
        };
        let empty: Vec<_> = ARMOUR_AND_JEWELLERY
            .into_iter()
            .filter(|s| !equipment.contains_key(s))
            .collect();
        if ARMOUR_AND_JEWELLERY.len() - empty.len() < ENOUGH_WORN {
            return Ok(Calculated::nothing(
                "계정에서 장비를 불러오거나 착용 장비를 4개 이상 등록하면 저항을 계산합니다.",
            ));
        }
        let progress = self.progress(profile.id).await?;
        let taken = self.taken(profile.id).await?;
        let campaign = campaign::resistances(level, &progress);
        // The quests' rewards are passives to the game, and counted already.
        let passives = taken.ids.iter().filter(|id| !id.starts_with("Quest"));
        let character = Character {
            level,
            penalty: campaign.penalty,
            rewards: campaign.rewards,
            passives: passives.cloned().collect(),
            equipment: equipment.clone(),
        };
        let resisted = match self.judge.resistances(character, deadline).await {
            None => return Ok(Calculated::nothing("저항을 계산하는 중입니다.")),
            Some(Err(problem)) => return Ok(Calculated::nothing(&problem)),
            Some(Ok(resisted)) => resisted,
        };

        let endgame = campaign.act >= game_log::ENDGAME;
        let act = match endgame {
            true => "엔드게임".to_owned(),
            false => format!("{}막", campaign.act),
        };
        let mut sources = vec!["장비와 주얼".to_owned()];
        if campaign.rewards != Resistances::default() {
            sources.push("퀘스트 보상".to_owned());
        }
        if !taken.ids.is_empty() {
            sources.push(format!("패시브 {}개", taken.ids.len()));
        }
        if campaign.penalty != 0 {
            sources.push(format!("{act} 원소 저항 {}%", campaign.penalty));
        }

        let mut notes = Vec::new();
        if !campaign.act_known {
            notes.push(format!(
                "게임 로그에서 진행한 막을 찾지 못해 레벨을 보고 {act}으로 계산했습니다."
            ));
        }
        if !empty.is_empty() {
            notes.push(format!("등록하지 않은 장비: {}", names(&empty)));
        }
        if !resisted.unknown_items.is_empty() {
            let unknown = names(&resisted.unknown_items);
            notes.push(format!("계산하지 못한 장비: {unknown}"));
        }
        if !resisted.ignored.is_empty() {
            let ignored = resisted.ignored.join(", ");
            notes.push(format!("계산하지 못한 옵션: {ignored}"));
        }
        let (from_quests, _) = campaign::passive_points(level, &progress);
        if taken
            .unspent(level.saturating_sub(1) + from_quests)
            .is_none()
        {
            notes.push("게임 로그에 없는 패시브의 저항".to_owned());
        }
        if !campaign.left_out.is_empty() {
            let left = campaign.left_out.join(", ");
            notes.push(format!("받았는지 확인하지 못한 퀘스트 보상: {left}"));
        }
        if endgame {
            notes.push("엔드게임 탐험의 영구 보상(모든 원소 저항 +5%)".to_owned());
        }
        Ok(Calculated {
            resistances: Some(resisted.resistances),
            sources,
            notes,
        })
    }

    pub async fn followed(&self) -> Result<Followed, StoreError> {
        Ok(self.store.setting(FOLLOWED).await?.unwrap_or_default())
    }

    /// Makes the app show the character the game's log names: registers it
    /// when it is new, keeps its class and level, and makes it active when the
    /// player moved to it. True if something changed.
    pub async fn follow(&self, seen: &Seen) -> Result<bool, StoreError> {
        let mut followed = self.followed().await?;
        let moved = followed.current.as_ref() != Some(&seen.name);
        if moved {
            followed.current = Some(seen.name.clone());
            self.store.set_setting(FOLLOWED, &followed).await?;
        }
        if followed.hidden.contains(&seen.name) {
            return Ok(moved);
        }
        let known = self.store.profiles().await?;
        let known = known.into_iter().find(|p| p.name == seen.name);
        let is_new = known.is_none();
        let mut profile = known.unwrap_or_else(|| Profile::named(&seen.name));
        let before = profile.clone();
        update(&mut profile, seen);
        if is_new || profile != before {
            profile = self.store.save_profile(profile).await?;
        } else if !moved {
            return Ok(false);
        }
        if is_new || moved {
            self.store.set_active_profile(profile.id).await?;
        }
        Ok(true)
    }

    pub async fn account(&self) -> Result<AccountRead, StoreError> {
        Ok(self.store.setting(ACCOUNT).await?.unwrap_or_default())
    }

    pub async fn forget_account(&self) -> Result<(), StoreError> {
        let nothing = AccountRead::default();
        self.store.set_setting(ACCOUNT, &nothing).await
    }

    /// The characters whose equipment to read, besides the one played last.
    pub async fn names_to_read(&self) -> Vec<String> {
        let active = self.store.active_profile().await.ok().flatten();
        let played = self.followed().await.ok().and_then(|f| f.current);
        active.map(|p| p.name).into_iter().chain(played).collect()
    }

    /// Takes over the account's characters and what they wear. Deleted ones
    /// stay deleted. What the site does not know, the player's numbers stay.
    pub async fn adopt(&self, read: &Read, follows_log: bool) -> Result<(), StoreError> {
        let followed = self.followed().await?;
        let known = self.store.profiles().await?;
        for c in &read.characters {
            if followed.hidden.contains(&c.name) {
                continue;
            }
            let before = known.iter().find(|p| p.name == c.name);
            let mut profile = before.cloned().unwrap_or_else(|| Profile::named(&c.name));
            let seen = Seen {
                name: c.name.clone(),
                class: c.class_name.clone(),
                level: c.level,
            };
            update(&mut profile, &seen);
            if let Some(league) = &c.league {
                profile.league.clone_from(league);
            }
            if before != Some(&profile) {
                profile = self.store.save_profile(profile).await?;
            }
            // An empty list says more about the site than about the character.
            if let Some(worn) = read.worn.get(&c.name).filter(|w| !w.is_empty()) {
                self.wear(profile.id, worn).await?;
            }
        }
        // The log knows better who is being played now.
        let latest = read.latest.as_ref();
        if let Some(name) = latest.filter(|_| !follows_log || followed.current.is_none())
            && followed.current.as_ref() != Some(name)
            && let all = self.store.profiles().await?
            && let Some(profile) = all.iter().find(|p| p.name == *name)
        {
            self.store.set_active_profile(profile.id).await?;
            let followed = Followed {
                current: Some(name.clone()),
                ..followed
            };
            self.store.set_setting(FOLLOWED, &followed).await?;
        }
        let read = AccountRead {
            read_at: Some(now()),
            characters: read.characters.len() as u32,
        };
        self.store.set_setting(ACCOUNT, &read).await
    }

    /// Remembers where the pictures of the account's items are, and returns the
    /// addresses. Only of sites the app may ask.
    pub async fn learn_pictures(&self, read: &Read) -> Result<Vec<String>, StoreError> {
        let mut found = Addresses::new();
        for worn in read.worn.values() {
            let all = item_parser::site::pictures(worn);
            let allowed = all.filter(|(_, at)| crate::pictures::is_allowed(at));
            found.extend(allowed.map(|(name, at)| (name, at.to_owned())));
        }
        let addresses = found.values().cloned().collect();
        self.keep_pictures(found).await?;
        Ok(addresses)
    }

    async fn keep_pictures(&self, found: Addresses) -> Result<(), StoreError> {
        let _alone = self.pictures.lock().await;
        let mut known = self.known_pictures().await?;
        known.extend(found);
        self.store.set_setting(PICTURES, &known).await
    }

    async fn known_pictures(&self) -> Result<Addresses, StoreError> {
        Ok(self.store.setting(PICTURES).await?.unwrap_or_default())
    }

    /// Where the item's picture is. `ask` allows asking poe.ninja for it.
    pub async fn picture_address(&self, item: &Item, ask: bool) -> Option<String> {
        let known = self.known_pictures().await.unwrap_or_default();
        let is_unique = item.rarity == Rarity::Unique && item.name.is_some();
        let found = if is_unique {
            known.get(item.title())
        } else {
            domain::base_names(&item.base).find_map(|b| known.get(b))
        };
        if let Some(address) = found {
            return Some(address.clone());
        }
        if let Some(address) = self.judge.picture(item).await {
            return Some(address);
        }
        if !ask || !is_unique {
            return None;
        }
        let asked = self.english(item).await?;
        let league = self.store.active_profile().await.ok().flatten();
        let league = league.map(|p| p.league).unwrap_or_default();
        let address = self.prices.picture(item, &asked, &league).await?;
        let found = Addresses::from([(item.title().to_owned(), address.clone())]);
        let _ = self.keep_pictures(found).await;
        Some(address)
    }

    async fn wear(&self, profile: i64, worn: &[serde_json::Value]) -> Result<(), StoreError> {
        let mut items = item_parser::site::all_worn(worn);
        // Whether the site always lists flasks is not known. Without any, the
        // ones the player registered stay.
        let has_flasks = items.keys().any(|slot| slot.is_flask());
        for slot in EquipSlot::ALL {
            // The site's list has no jewels, so those stay as well.
            if slot.is_jewel() || slot.is_flask() && !has_flasks {
                continue;
            }
            let raw = items.remove(&slot);
            // Not even the parser's own text came out right: keep the old one.
            if raw.as_ref().is_some_and(|r| item_parser::parse(r).is_err()) {
                continue;
            }
            self.store
                .set_equipment(profile, slot, raw.as_deref())
                .await?;
        }
        Ok(())
    }

    /// Keeps a deleted character from coming back out of the log, or lets it.
    pub async fn hide_from_log(&self, name: &str, hide: bool) -> Result<(), StoreError> {
        let mut followed = self.followed().await?;
        followed.hidden.retain(|h| h != name);
        if hide {
            followed.hidden.push(name.to_owned());
        }
        self.store.set_setting(FOLLOWED, &followed).await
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

    /// How far the character's gems and passives follow the build file.
    pub async fn confirmed(&self, profile: i64) -> Result<Confirmed, StoreError> {
        let stored = self.store.setting(&confirmed_key(profile)).await?;
        Ok(stored.unwrap_or_default())
    }

    pub async fn confirm(&self, profile: i64, confirmed: Confirmed) -> Result<(), StoreError> {
        let key = confirmed_key(profile);
        self.store.set_setting(&key, &confirmed).await
    }

    /// The quest rewards and ascendancy points the player says to have.
    pub async fn progress(&self, profile: i64) -> Result<Progress, StoreError> {
        let stored: Option<Progress> = self.store.setting(&progress_key(profile)).await?;
        Ok(stored.unwrap_or_default().checked())
    }

    pub async fn save_progress(&self, profile: i64, progress: Progress) -> Result<(), StoreError> {
        let key = progress_key(profile);
        self.store.set_setting(&key, &progress).await
    }

    /// The passives the game's log says the character has.
    pub async fn taken(&self, profile: i64) -> Result<Taken, StoreError> {
        let stored = self.store.setting(&taken_key(profile)).await?;
        Ok(stored.unwrap_or_default())
    }

    async fn trial_key(&self) -> Result<String, StoreError> {
        let active = self.store.active_profile().await?;
        Ok(trial_key(active.map(|p| p.id)))
    }

    /// The active character's running trial.
    pub async fn trial(&self) -> Result<Run, StoreError> {
        let stored: Option<Run> = self.store.setting(&self.trial_key().await?).await?;
        Ok(stored.unwrap_or_default().checked())
    }

    pub async fn change_trial<T>(
        &self,
        change: impl FnOnce(&mut Run) -> T,
    ) -> Result<T, StoreError> {
        let _alone = self.trial.lock().await;
        let mut run = self.trial().await?;
        let out = change(&mut run);
        let key = self.trial_key().await?;
        self.store.set_setting(&key, &run.checked()).await?;
        Ok(out)
    }

    /// The active character's running Trial of the Sekhemas.
    pub async fn sekhema(&self) -> Result<SekhemaRun, StoreError> {
        let active = self.store.active_profile().await?;
        let key = sekhema_key(active.map(|p| p.id));
        let stored: Option<SekhemaRun> = self.store.setting(&key).await?;
        Ok(stored.unwrap_or_default().checked())
    }

    pub async fn change_sekhema<T>(
        &self,
        change: impl FnOnce(&mut SekhemaRun) -> T,
    ) -> Result<T, StoreError> {
        let _alone = self.trial.lock().await;
        let mut run = self.sekhema().await?;
        let out = change(&mut run);
        let active = self.store.active_profile().await?;
        let key = sekhema_key(active.map(|p| p.id));
        self.store.set_setting(&key, &run.checked()).await?;
        Ok(out)
    }

    /// The player's relics.
    pub async fn altar(&self) -> Result<Altar, StoreError> {
        let stored: Option<Altar> = self.store.setting(RELICS).await?;
        Ok(stored.unwrap_or_default().checked())
    }

    pub async fn change_altar<T>(
        &self,
        change: impl FnOnce(&mut Altar) -> T,
    ) -> Result<T, StoreError> {
        let _alone = self.trial.lock().await;
        let mut altar = self.altar().await?;
        let out = change(&mut altar);
        self.store.set_setting(RELICS, &altar.checked()).await?;
        Ok(out)
    }

    /// Adds every relic in the text and says how many there were.
    pub async fn add_relics(&self, text: &str) -> Result<usize, String> {
        let (new, others) = relics::parse(text);
        if new.is_empty() {
            return Err(
                "유물을 찾지 못했습니다. 게임에서 유물을 Ctrl+C로 복사해 붙여 넣어 주세요."
                    .to_owned(),
            );
        }
        if others > 0 {
            eprintln!("relics: {others} other items left out");
        }
        let count = new.len();
        let add = |altar: &mut Altar| {
            let fits = altar.relics.len() + count <= relics::MOST;
            if fits {
                altar.relics.extend(new);
            }
            fits
        };
        match self.change_altar(add).await {
            Ok(true) => Ok(count),
            Ok(false) => Err(format!(
                "유물은 {}개까지 등록할 수 있습니다. 쓰지 않는 유물을 먼저 삭제해 주세요.",
                relics::MOST
            )),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Takes what one press has read of either trial, and shows it in the
    /// overlay.
    pub async fn read_trial(&self, read: Result<Screen, String>) {
        let last = *self.last_trial.lock().unwrap();
        let (view, note) = match read {
            Err(e) => (last, e),
            Ok(s)
                if !s.sekhema.is_empty()
                    || (s.choices.is_empty() && last != OverlayView::Trial) =>
            {
                let held = !s.sekhema.held.is_empty();
                let note = match self.change_sekhema(|run| run.add(s.sekhema)).await {
                    Err(e) => e.to_string(),
                    Ok(added) => sekhema_note(added, held).to_owned(),
                };
                (OverlayView::Sekhema, note)
            }
            Ok(s) => {
                let note = match self.change_trial(|run| run.add(&s.choices)).await {
                    Err(e) => e.to_string(),
                    Ok(added) => trial_note(added).to_owned(),
                };
                (OverlayView::Trial, note)
            }
        };
        *self.last_trial.lock().unwrap() = view;
        *self.shown.lock().unwrap() = Some(Shown {
            view,
            raw: Err(note),
        });
    }

    /// Takes over what the game's log says the characters here have received
    /// and which passives they took. True if anything was new.
    pub async fn learn(
        &self,
        histories: &HashMap<String, Vec<Happening>>,
    ) -> Result<bool, StoreError> {
        let mut changed = false;
        for profile in self.store.profiles().await? {
            let Some(history) = histories.get(&profile.name) else {
                continue;
            };
            let mut progress = self.progress(profile.id).await?;
            if progress.learn(&campaign::found(history)) {
                self.save_progress(profile.id, progress).await?;
                changed = true;
            }
            let mut taken = self.taken(profile.id).await?;
            if taken.learn(history) {
                let key = taken_key(profile.id);
                self.store.set_setting(&key, &taken).await?;
                changed = true;
            }
        }
        Ok(changed)
    }

    pub fn area(&self) -> Option<String> {
        self.area.lock().unwrap().clone()
    }

    /// Takes over where the player is. True if that is somewhere else now.
    pub fn arrive(&self, area: Option<&str>) -> bool {
        let mut here = self.area.lock().unwrap();
        let moved = here.as_deref() != area;
        if moved {
            *here = area.map(str::to_owned);
        }
        moved
    }

    /// Starts Path of Building before the first hotkey needs it.
    pub async fn prepare(&self) {
        // First, because it takes the place of the build in the program.
        let _ = self.whole_character(Instant::now() + PREPARING).await;
        if let (Ok((Some(profile), equipment)), Ok(Some(build))) =
            (self.character().await, self.build().await)
        {
            let _ = self.judge.check(&build, &profile, equipment).await;
        }
    }

    pub async fn analyze(&self, raw: &str) -> Result<Analysis, String> {
        self.analyze_until(raw, Instant::now() + PATIENCE).await
    }

    async fn english(&self, item: &Item) -> Option<EnglishName> {
        let (name, base) = self.judge.english(item).await?;
        Some(EnglishName {
            name,
            base,
            variant: None,
        })
    }

    async fn global_price(
        &self,
        item: &Item,
        league: &str,
        deadline: Instant,
    ) -> Option<GlobalPrice> {
        if !crate::prices::has_one(item) {
            return None;
        }
        let asked = match market::tablets::english(item) {
            Some(tablet) => tablet,
            None => self.english(item).await?,
        };
        self.prices.of(item, asked, league, deadline).await
    }

    /// Answers with what is known at once. The rest comes with a refresh.
    pub async fn orbs(&self, league: &str) -> Option<OrbCosts> {
        self.prices.orbs(league, Instant::now() + PATIENCE).await
    }

    /// What `raw` costs, in words for a text that is read outside the app.
    /// Waits longer than a verdict does, since nobody is looking at it.
    pub async fn price_elsewhere(
        &self,
        raw: &str,
        clock: impl Fn(i64) -> String,
    ) -> Option<String> {
        let item = item_parser::parse(raw).ok()?;
        let active = self.store.active_profile().await.ok().flatten();
        let league = active.map(|p| p.league).unwrap_or_default();
        let deadline = Instant::now() + PRICE_PATIENCE;
        let price = self.global_price(&item, &league, deadline).await?;
        let each = item.rarity != Rarity::Unique;
        let told = price.told_elsewhere(each, &clock(price.at));
        // Whoever reads this elsewhere does not see that modifiers were left out.
        let rolled = item.goods == Some(GoodsKind::Tablet)
            && matches!(item.rarity, Rarity::Magic | Rarity::Rare);
        Some(match rolled {
            true => format!("{told}, 옵션을 반영하지 않은 같은 종류의 시세"),
            false => told,
        })
    }

    async fn analyze_until(&self, raw: &str, deadline: Instant) -> Result<Analysis, String> {
        let item = item_parser::parse(raw).map_err(|e| e.to_string())?;
        let prices = self
            .store
            .prices(&market::item_key(&item))
            .await
            .map_err(|e| e.to_string())?;
        let whole = self.whole_character(deadline).await;
        let (profile, equipment) = whole.map_err(|e| e.to_string())?;
        let build = self.build().await.map_err(|e| e.to_string())?;
        let guide = match (&build, &profile) {
            // It says nothing about flasks, and they add no damage.
            (Some(build), Some(profile)) if item.goods.is_none() && !item.class.is_flask() => Some(
                self.judge
                    .guide(build, profile, &equipment, &item, deadline)
                    .await,
            ),
            _ => None,
        };
        // Runes are weighed for every worn item, gems against the whole file.
        let guide = match (&build, &profile, item.goods) {
            (Some(build), Some(profile), Some(GoodsKind::Augment)) => {
                Some(crate::build::notes(build, profile.stats.level.unwrap_or(1)))
            }
            _ => guide,
        };
        let gems = match (&build, item.goods.is_some_and(GoodsKind::is_gem)) {
            (Some(build), true) => Some(self.judge.gems(build).await),
            _ => None,
        };
        let league = profile.as_ref().map_or("", |p| p.league.as_str());
        let global = self.global_price(&item, league, deadline).await;
        let filter = match item.goods {
            None => {
                let base = self.judge.base_name(&item).await;
                self.filters.judge(&item, base.as_deref())
            }
            Some(_) => None,
        };
        let orbs = match item.goods {
            Some(GoodsKind::Waystone) => self.prices.orbs(league, deadline).await,
            _ => None,
        };
        let context = Context {
            profile: profile.as_ref(),
            equipment: &equipment,
            guide: guide.as_ref(),
            gems: gems.as_deref(),
            global,
            filter,
            orbs,
            listed: self.listed_price(&item, league, deadline).await,
        };
        let mut analysis = analyze(raw, &context, |_| prices).map_err(|e| e.to_string())?;
        if item.goods == Some(GoodsKind::Relic)
            && let Some(relic) = relics::parse(raw).0.first()
        {
            let altar = self.altar().await.map_err(|e| e.to_string())?;
            relic_advice(&mut analysis.advice, &altar, relic);
        }
        let points = match &profile {
            Some(p) => self.progress(p.id).await.map_err(|e| e.to_string())?.points,
            None => None,
        };
        // An item that opens a trial is worth what the trial gives.
        if let Some(verdict) = campaign::ticket(&analysis.item, points) {
            analysis.advice = Advice {
                action: match verdict.useful {
                    Some(true) => Action::Keep,
                    _ => Action::Undecided,
                },
                label: verdict.label,
                reasons: verdict.reasons,
                losses: Vec::new(),
                speed_loss: None,
                resistance_loss: None,
            };
        }
        Ok(analysis)
    }

    /// What an item is worth to others, without the character: hundreds are
    /// judged at a time, and weighing each against the build takes seconds.
    pub async fn appraise(
        &self,
        raw: &str,
        league: &str,
        deadline: Instant,
    ) -> Result<Analysis, String> {
        let item = item_parser::parse(raw).map_err(|e| e.to_string())?;
        let filter = match item.goods {
            None => {
                let base = self.judge.base_name(&item).await;
                self.filters.judge(&item, base.as_deref())
            }
            Some(_) => None,
        };
        let context = Context {
            profile: None,
            equipment: &Equipment::new(),
            guide: None,
            gems: None,
            global: self.global_price(&item, league, deadline).await,
            filter,
            orbs: None,
            listed: None,
        };
        analyze(raw, &context, |_| Vec::new()).map_err(|e| e.to_string())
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
        drop(recent);
        let mut copied = self.copied.lock().unwrap();
        copied.retain(|c| c.analysis.item_key != analysis.item_key);
        copied.insert(
            0,
            ListedItem {
                id: None,
                at: now(),
                analysis: analysis.clone(),
            },
        );
        copied.truncate(MAX_COPIED);
        Ok(analysis)
    }

    pub fn copied(&self) -> Vec<ListedItem> {
        self.copied.lock().unwrap().clone()
    }

    pub fn clear_copied(&self) {
        self.copied.lock().unwrap().clear();
    }

    /// One hotkey press: exactly one clipboard read, whatever it holds.
    pub async fn analyze_clipboard(
        &self,
        clipboard: &impl ReadClipboard,
        view: OverlayView,
    ) -> OverlayState {
        let text = clipboard.read_text();
        let raw = match text {
            None => Err(
                "읽을 아이템이 없습니다. 게임에서 아이템에 마우스를 올리고 다시 눌러 주세요."
                    .to_owned(),
            ),
            Some(text) => self.analyze_and_remember(&text).await.map(|_| text),
        };
        *self.shown.lock().unwrap() = Some(Shown { view, raw });
        self.overlay_state().await
    }

    /// Something was copied in the game or while the overlay was open: exactly
    /// one read. An item takes the overlay over at once and is returned for the
    /// recent list. Any other text leaves the overlay as it is.
    pub fn take_copied(&self, clipboard: &impl ReadClipboard) -> Option<String> {
        let text = clipboard.read_text()?;
        item_parser::parse(&text).ok()?;
        let mut shown = self.shown.lock().unwrap();
        let view = match shown.as_ref().map(|s| s.view) {
            Some(OverlayView::Compare) => OverlayView::Compare,
            _ => OverlayView::Summary,
        };
        *shown = Some(Shown {
            view,
            raw: Ok(text.clone()),
        });
        Some(text)
    }

    /// The active character's league, or the current one.
    /// Whether to search for items like this one now.
    pub fn begin_search(&self, item: &Item, again: bool) -> bool {
        let (key, now) = (market::item_key(item), now());
        let mut searches = self.searches.lock().unwrap();
        let age = |s: &Searched| now - s.at;
        let known = searches.get(&key).is_some_and(|s| match s.search {
            Search::Going => true,
            Search::Found(_) => !again && age(s) < SEARCHED_FOR,
            Search::Failed(_) => !again && age(s) < TRIED_AGAIN,
        });
        if known {
            return false;
        }
        if searches.len() >= MAX_SEARCHES {
            let oldest = searches.iter().min_by_key(|(_, s)| s.at);
            if let Some(oldest) = oldest.map(|(k, _)| k.clone()) {
                searches.remove(&oldest);
            }
        }
        let search = Search::Going;
        searches.insert(key, Searched { at: now, search });
        true
    }

    pub fn end_search(&self, item: &Item, found: Result<Vec<Listing>, String>, at: i64) {
        let search = match found {
            Ok(all) => Search::Found(all),
            Err(why) => Search::Failed(why),
        };
        // Gone when the player cleared everything meanwhile.
        if let Some(known) = self
            .searches
            .lock()
            .unwrap()
            .get_mut(&market::item_key(item))
        {
            *known = Searched { at, search };
        }
    }

    async fn listed_price(
        &self,
        item: &Item,
        league: &str,
        deadline: Instant,
    ) -> Option<ListedPrice> {
        let (at, all) = {
            let searches = self.searches.lock().unwrap();
            let Searched { at, search } = searches.get(&market::item_key(item))?;
            match search {
                Search::Going => {
                    let note = "거래소에서 비슷한 매물을 찾는 중입니다.";
                    return Some(ListedPrice::without(note, true, *at));
                }
                Search::Failed(why) => return Some(ListedPrice::without(why, false, *at)),
                Search::Found(all) => (*at, all.clone()),
            }
        };
        let rates = self.prices.rates(league, deadline).await;
        let rates = rates.unwrap_or_default();
        Some(market::compare(item, &all, &rates, at))
    }

    /// The league as the official site names it.
    pub async fn site_league(&self, patience: Duration) -> Option<String> {
        let active = self.store.active_profile().await.ok().flatten();
        let own = active.map(|p| p.league).unwrap_or_default();
        let league = self.prices.league(&own, patience).await;
        // Without poe.ninja the player's own word has to do.
        league.or(Some(own).filter(|l| !l.trim().is_empty()))
    }

    pub async fn trade_league(&self) -> String {
        let active = self.store.active_profile().await.ok().flatten();
        match active.map(|p| p.league).filter(|l| !l.trim().is_empty()) {
            Some(own) => own,
            None => self.prices.current_league(PATIENCE).await,
        }
    }

    /// The item to look up on the trade site: the copied one, or else the one
    /// in the overlay. One press reads the clipboard once here too.
    pub fn item_to_trade(&self, clipboard: &impl ReadClipboard) -> Option<Item> {
        let copied = clipboard.read_text();
        let shown = || {
            let shown = self.shown.lock().unwrap();
            shown.as_ref().and_then(|s| s.raw.clone().ok())
        };
        copied
            .and_then(|raw| item_parser::parse(&raw).ok())
            .or_else(|| item_parser::parse(&shown()?).ok())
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
        self.clear_copied();
        *self.shown.lock().unwrap() = None;
        self.searches.lock().unwrap().clear();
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
        let judge = Judge::new("nowhere".into(), "nowhere".as_ref(), || ());
        Session::new(
            block_on(Store::in_memory()).unwrap(),
            judge,
            Prices::offline(),
        )
    }

    fn seen(name: &str, class: &str, level: u32) -> Seen {
        Seen {
            name: name.into(),
            class: class.into(),
            level,
        }
    }

    fn active(s: &Session) -> Option<Profile> {
        block_on(s.store.active_profile()).unwrap()
    }

    #[test]
    fn a_character_in_the_log_needs_no_registering() {
        let s = session();
        assert!(block_on(s.follow(&seen("Mine", "위치헌터", 41))).unwrap());
        let me = active(&s).unwrap();
        assert_eq!((me.name.as_str(), me.stats.level), ("Mine", Some(41)));
        assert_eq!(
            (me.class_name.as_str(), me.ascendancy.as_str()),
            ("머서너리", "위치헌터")
        );
        assert!(!block_on(s.follow(&seen("Mine", "위치헌터", 41))).unwrap());
    }

    #[test]
    fn each_character_confirms_the_roadmap_alone() {
        let s = session();
        let confirmed = Confirmed {
            gems: Some(45),
            passives: None,
        };
        block_on(s.confirm(1, confirmed)).unwrap();
        assert_eq!(block_on(s.confirmed(1)).unwrap(), confirmed);
        assert_eq!(block_on(s.confirmed(2)).unwrap(), Confirmed::default());
    }

    #[test]
    fn a_trial_is_kept_and_shown_in_the_overlay() {
        let s = session();
        let seen = |id: &str| Screen {
            choices: vec![trial::Reading {
                id: id.into(),
                step: 1,
                sure: true,
            }],
            ..Screen::default()
        };
        block_on(s.read_trial(Ok(seen("drought"))));
        let shown = block_on(s.overlay_state());
        assert!(shown.view == OverlayView::Trial && shown.error.is_none());
        block_on(s.read_trial(Ok(Screen::default())));
        assert!(block_on(s.overlay_state()).error.is_some());
        block_on(s.read_trial(Err("고장".into())));
        assert_eq!(block_on(s.overlay_state()).error.unwrap(), "고장");
        assert_eq!(block_on(s.trial()).unwrap().offered.len(), 1);
        block_on(s.change_trial(|run| run.choose(0)))
            .unwrap()
            .unwrap();
        assert_eq!(block_on(s.trial()).unwrap().step_of("drought"), Some(1));
        // Another character plays another trial.
        block_on(s.follow(&super::Seen {
            name: "Mine".into(),
            class: "위치헌터".into(),
            level: 41,
        }))
        .unwrap();
        assert_eq!(block_on(s.trial()).unwrap(), Run::default());
    }

    #[test]
    fn the_key_shows_the_trial_that_is_on_the_screen() {
        let s = session();
        let room = |kind: &str| Screen {
            sekhema: trial::sekhema::Seen {
                rooms: vec![trial::sekhema::SeenRoom {
                    kind: Some(kind.into()),
                    affliction: Some("blunt_sword".into()),
                    sure: true,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Screen::default()
        };
        block_on(s.read_trial(Ok(room("ritual"))));
        let shown = block_on(s.overlay_state());
        assert!(shown.view == OverlayView::Sekhema && shown.error.is_none());
        // A screen without anything keeps the trial and says what to do.
        block_on(s.read_trial(Ok(Screen::default())));
        let shown = block_on(s.overlay_state());
        assert!(shown.view == OverlayView::Sekhema);
        assert!(shown.error.unwrap().contains("시련 지도"));
        assert_eq!(block_on(s.sekhema()).unwrap().offered.len(), 1);
        block_on(s.change_sekhema(|run| run.choose(0)))
            .unwrap()
            .unwrap();
        assert_eq!(block_on(s.sekhema()).unwrap().held, ["blunt_sword"]);
        assert_eq!(block_on(s.trial()).unwrap(), Run::default());
    }

    #[test]
    fn a_copied_relic_is_judged_with_the_ones_on_the_list() {
        let relic = |line: &str| {
            format!(
                "아이템 종류: 유물\n아이템 희귀도: 마법\n되살아나는 궤짝 유물\n--------\n아이템 레벨: 80\n--------\n{line}\n--------\n세케마의 시련을 시작할 때 유물 제단에 이 아이템을 놓으십시오\n"
            )
        };
        let (weak, good) = (relic("명예 회복량 7(6-10)% 증가"), relic("명예 저항 +30%"));
        let s = session();
        let advice = |raw: &str| block_on(s.analyze(raw)).unwrap().advice;
        assert_eq!(advice(&weak).label, "세케마의 시련에서 사용");
        assert!(advice(&weak).reasons[0].contains("유물 목록"));
        assert_eq!(block_on(s.add_relics(&weak)), Ok(1));
        assert_eq!(advice(&good).label, "유물 조합에 사용");
        assert!(advice(&good).reasons[0].contains("되살아나는 궤짝 유물"));
        block_on(s.add_relics(&good)).unwrap();
        assert_eq!(advice(&weak).label, "지금 조합에는 필요 없음");
        assert!(block_on(s.add_relics("아무 글")).is_err());
        assert_eq!(block_on(s.add_relics(&good.repeat(58))), Ok(58));
        assert!(block_on(s.add_relics(&good)).is_err());
        assert_eq!(block_on(s.altar()).unwrap().relics.len(), 60);
    }

    #[test]
    fn passives_in_the_log_are_kept_for_the_character_that_took_them() {
        let s = session();
        block_on(s.follow(&seen("Mine", "위치헌터", 41))).unwrap();
        let took = |id: &str| Happening::Passive {
            id: id.into(),
            taken: true,
        };
        let log = HashMap::from([
            ("Mine".to_owned(), vec![Happening::Level(2), took("a")]),
            ("Gone".to_owned(), vec![took("b")]),
        ]);
        assert!(block_on(s.learn(&log)).unwrap());
        assert!(!block_on(s.learn(&log)).unwrap());
        let taken = block_on(s.taken(active(&s).unwrap().id)).unwrap();
        assert_eq!(taken.ids.into_iter().collect::<Vec<_>>(), ["a"]);
        assert_eq!(taken.since, Some(2));
    }

    #[test]
    fn rewards_in_the_log_are_ticked_for_characters_the_app_knows() {
        let s = session();
        block_on(s.follow(&seen("Mine", "위치헌터", 41))).unwrap();
        let cold = vec![Happening::Reward("냉기 저항 +10%".into())];
        let log = HashMap::from([("Mine".to_owned(), cold.clone()), ("Gone".to_owned(), cold)]);
        assert!(block_on(s.learn(&log)).unwrap());
        assert!(!block_on(s.learn(&log)).unwrap());
        let me = active(&s).unwrap().id;
        assert!(
            block_on(s.progress(me))
                .unwrap()
                .rewards
                .contains("a1-beira")
        );
    }

    #[test]
    fn a_trials_entry_item_is_judged_by_the_points_so_far() {
        const BARYA: &str = "아이템 종류: 시련 주화\n아이템 희귀도: 화폐\n진 바리야\n--------\n지역 레벨: 62\n시련 수: 3";
        let s = session();
        let p = block_on(s.store.save_profile(Profile::default())).unwrap();
        let label = || block_on(s.analyze(BARYA)).unwrap().advice.label;
        assert_eq!(label(), "시련 입장 아이템");
        let progress = Progress {
            points: Some(4),
            ..Default::default()
        };
        block_on(s.save_progress(p.id, progress)).unwrap();
        assert_eq!(label(), "다음 전직에 사용");
    }

    #[test]
    fn the_account_teaches_what_items_look_like() {
        const AT: &str = "https://web.poecdn.com/gen/image/a.png";
        let s = session();
        let read: Read = serde_json::from_value(serde_json::json!({
            "latest": "Mine",
            "characters": [],
            "worn": {"Mine": [
                {"frameType": 2, "name": "거대한 나사선", "typeLine": "루비 반지", "baseType": "루비 반지", "icon": AT},
                {"frameType": 0, "typeLine": "허리띠", "baseType": "허리띠", "icon": "https://example.com/a.png"}
            ]}
        }))
        .unwrap();
        assert_eq!(block_on(s.learn_pictures(&read)).unwrap(), [AT]);
        let address = |rarity: &str, names: &str| {
            let raw = format!("아이템 희귀도: {rarity}\n{names}\n--------\n아이템 레벨: 3\n");
            block_on(s.picture_address(&item_parser::parse(&raw).unwrap(), true))
        };
        assert_eq!(address("희귀", "다른 이름\n루비 반지").as_deref(), Some(AT));
        assert_eq!(address("마법", "건강한 루비 반지").as_deref(), Some(AT));
        assert_eq!(
            address("마법", "건강한 루비 반지 - 끝없음").as_deref(),
            Some(AT)
        );
        // A unique does not look like its base.
        assert_eq!(address("고유", "이름\n루비 반지"), None);
        assert_eq!(address("일반", "허리띠"), None);
    }

    fn site() -> Read {
        serde_json::from_value(serde_json::json!({
            "latest": "Mine",
            "characters": [
                {"name": "Mine", "className": "위치헌터", "level": 44, "league": "표준"},
                {"name": "Old", "className": "몽크", "level": 9, "league": null}
            ],
            "worn": {"Mine": [
                {"inventoryId": "Ring", "frameType": 2, "name": "거대한 나사선", "typeLine": "루비 반지",
                 "explicitMods": ["[Fire|화염] 저항 +16%"]},
                {"inventoryId": "Flask", "frameType": 0, "typeLine": "생명력 플라스크"}
            ]}
        }))
        .unwrap()
    }

    #[test]
    fn the_account_shows_characters_with_what_they_wear() {
        let s = session();
        block_on(s.adopt(&site(), true)).unwrap();
        let me = active(&s).unwrap();
        assert_eq!((me.name.as_str(), me.league.as_str()), ("Mine", "표준"));
        assert_eq!(me.class_name, "머서너리");
        assert_eq!(block_on(s.store.profiles()).unwrap().len(), 2);
        let (_, worn) = block_on(s.character()).unwrap();
        assert_eq!(worn.len(), 2);
        assert_eq!(worn[&EquipSlot::RingLeft].title(), "거대한 나사선");
        assert_eq!(worn[&EquipSlot::LifeFlask].title(), "생명력 플라스크");
        assert_eq!(block_on(s.account()).unwrap().characters, 2);
    }

    #[test]
    fn a_reading_without_flasks_keeps_the_registered_ones() {
        let s = session();
        block_on(s.adopt(&site(), true)).unwrap();
        let mut read = site();
        read.worn.get_mut("Mine").unwrap().truncate(1);
        block_on(s.adopt(&read, true)).unwrap();
        let (_, worn) = block_on(s.character()).unwrap();
        assert!(worn.contains_key(&EquipSlot::LifeFlask));
        read.worn.get_mut("Mine").unwrap().push(serde_json::json!(
            {"inventoryId": "Flask", "frameType": 0, "typeLine": "마나 플라스크"}
        ));
        block_on(s.adopt(&read, true)).unwrap();
        let (_, worn) = block_on(s.character()).unwrap();
        assert!(!worn.contains_key(&EquipSlot::LifeFlask));
        assert!(worn.contains_key(&EquipSlot::ManaFlask));
    }

    #[test]
    fn reading_again_keeps_the_players_numbers_and_choice() {
        let s = session();
        block_on(s.adopt(&site(), true)).unwrap();
        let mut me = active(&s).unwrap();
        me.stats.fire_resistance = Some(60);
        block_on(s.store.save_profile(me)).unwrap();
        let old = block_on(s.store.profiles()).unwrap();
        let old = old.iter().find(|p| p.name == "Old").unwrap().id;
        block_on(s.store.set_active_profile(old)).unwrap();
        block_on(s.adopt(&site(), true)).unwrap();
        assert_eq!(active(&s).unwrap().name, "Old");
        let all = block_on(s.store.profiles()).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].stats.fire_resistance, Some(60));
    }

    #[test]
    fn a_class_saved_as_the_sites_code_is_put_right() {
        let s = session();
        let mut wrong = Profile::named("Mine");
        wrong.class_name = "Mercenary2".into();
        wrong.main_skill = "산산조각".into();
        wrong.stats.level = Some(50);
        block_on(s.store.save_profile(wrong)).unwrap();
        let mut read = site();
        read.characters[0].class_name = "Mercenary2".into();
        block_on(s.adopt(&read, true)).unwrap();
        let me = active(&s).unwrap();
        assert_eq!(
            (me.class_name.as_str(), me.ascendancy.as_str()),
            ("머서너리", "위치헌터")
        );
        assert_eq!(me.main_skill, "산산조각");
        assert_eq!(me.stats.level, Some(50));
    }

    #[test]
    fn an_older_log_line_does_not_take_levels_back() {
        let s = session();
        block_on(s.adopt(&site(), true)).unwrap();
        block_on(s.follow(&seen("Mine", "위치헌터", 41))).unwrap();
        assert_eq!(active(&s).unwrap().stats.level, Some(44));
        block_on(s.follow(&seen("Mine", "몽크", 2))).unwrap();
        assert_eq!(active(&s).unwrap().stats.level, Some(2));
    }

    #[test]
    fn a_deleted_character_does_not_return_from_the_account() {
        let s = session();
        block_on(s.hide_from_log("Old", true)).unwrap();
        block_on(s.adopt(&site(), true)).unwrap();
        assert_eq!(block_on(s.store.profiles()).unwrap().len(), 1);
    }

    #[test]
    fn a_level_up_keeps_what_the_player_typed() {
        let s = session();
        let mut typed = Profile::named("Mine");
        typed.stats.fire_resistance = Some(60);
        typed.class_name = "워리어".into();
        typed.ascendancy = "타이탄".into();
        block_on(s.store.save_profile(typed)).unwrap();
        block_on(s.follow(&seen("Mine", "워리어", 12))).unwrap();
        let me = active(&s).unwrap();
        assert_eq!(me.stats.fire_resistance, Some(60));
        assert_eq!(me.ascendancy, "타이탄");
        assert_eq!(me.stats.level, Some(12));
        assert_eq!(block_on(s.store.profiles()).unwrap().len(), 1);
    }

    #[test]
    fn the_players_choice_stands_until_the_game_moves_on() {
        let s = session();
        block_on(s.follow(&seen("First", "위치", 5))).unwrap();
        block_on(s.follow(&seen("Second", "몽크", 9))).unwrap();
        assert_eq!(active(&s).unwrap().name, "Second");
        let first = block_on(s.store.profiles()).unwrap()[0].id;
        block_on(s.store.set_active_profile(first)).unwrap();
        block_on(s.follow(&seen("Second", "몽크", 10))).unwrap();
        assert_eq!(active(&s).unwrap().name, "First");
        block_on(s.follow(&seen("First", "위치", 5))).unwrap();
        block_on(s.follow(&seen("Second", "몽크", 10))).unwrap();
        assert_eq!(active(&s).unwrap().name, "Second");
    }

    #[test]
    fn a_deleted_character_stays_away_until_asked_back() {
        let s = session();
        let mine = seen("Mine", "위치", 5);
        block_on(s.follow(&mine)).unwrap();
        block_on(s.store.delete_profile(active(&s).unwrap().id)).unwrap();
        block_on(s.hide_from_log("Mine", true)).unwrap();
        assert!(!block_on(s.follow(&mine)).unwrap());
        assert_eq!(active(&s), None);
        block_on(s.hide_from_log("Mine", false)).unwrap();
        assert!(block_on(s.follow(&mine)).unwrap());
        assert_eq!(active(&s).unwrap().name, "Mine");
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
    fn the_trade_search_takes_the_copied_item_or_the_shown_one() {
        let (s, ring) = (session(), clipboard(Some(RING)));
        let other = clipboard(Some("아이템이 아닌 글"));
        assert!(s.item_to_trade(&other).is_none());
        assert_eq!(s.item_to_trade(&ring).unwrap().title(), "거대한 나사선");
        assert_eq!(ring.reads.get(), 1);
        block_on(s.analyze_clipboard(&ring, OverlayView::Summary));
        assert_eq!(s.item_to_trade(&other).unwrap().title(), "거대한 나사선");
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
    fn an_item_copied_under_the_open_overlay_takes_it_over() {
        const STAFF: &str =
            include_str!("../../../../crates/item-parser/tests/fixtures/ko/staff_rare.txt");
        let (s, staff) = (session(), clipboard(Some(STAFF)));
        let title = item_parser::parse(STAFF).unwrap().title().to_owned();
        for view in [OverlayView::Summary, OverlayView::Compare] {
            block_on(s.analyze_clipboard(&clipboard(Some(RING)), view));
            assert_eq!(s.take_copied(&staff).as_deref(), Some(STAFF));
            let now = block_on(s.overlay_state());
            assert_eq!(
                (now.view, now.analysis.unwrap().item.title()),
                (view, &*title)
            );
        }
        assert_eq!(staff.reads.get(), 2);
        block_on(s.read_trial(Ok(Screen::default())));
        s.take_copied(&staff);
        let now = block_on(s.overlay_state());
        assert!(now.view == OverlayView::Summary && now.analysis.is_some());
    }

    #[test]
    fn other_text_copied_under_the_open_overlay_changes_nothing() {
        let s = session();
        block_on(s.analyze_clipboard(&clipboard(Some(RING)), OverlayView::Summary));
        for text in [Some("비밀번호 1234"), None] {
            assert_eq!(s.take_copied(&clipboard(text)), None);
            let now = block_on(s.overlay_state());
            assert_eq!(now.analysis.unwrap().item.title(), "거대한 나사선");
        }
    }

    #[test]
    fn the_same_item_is_listed_once() {
        let s = session();
        block_on(s.analyze_and_remember(RING)).unwrap();
        block_on(s.analyze_and_remember(RING)).unwrap();
        assert_eq!(block_on(s.recent()).len(), 1);
    }

    #[test]
    fn copied_items_stay_listed_until_cleared() {
        const STAFF: &str =
            include_str!("../../../../crates/item-parser/tests/fixtures/ko/staff_rare.txt");
        let s = session();
        for raw in [RING, STAFF, RING] {
            block_on(s.analyze_and_remember(raw)).unwrap();
        }
        let classes: Vec<_> = s.copied().iter().map(|c| c.analysis.item.class).collect();
        assert_eq!(classes, [domain::ItemClass::Ring, domain::ItemClass::Staff]);
        s.clear_copied();
        assert!(s.copied().is_empty());
        assert_eq!(block_on(s.recent()).len(), 2);
    }

    #[test]
    fn an_added_price_does_not_list_an_item_twice() {
        const ORB: &str = "아이템 종류: 중첩 가능 화폐\r\n아이템 희귀도: 화폐\r\n신성한 오브\r\n--------\r\n중첩 개수: 3/20\r\n--------\r\n무작위 수치 재설정\r\n";
        let s = session();
        for raw in [ORB, RING] {
            let priced = item_parser::with_price(raw, "약 3 엑잘티드 오브 (poe.ninja)");
            s.clear_copied();
            // The copy, then the hotkey on the text with the price, then a
            // paste into the app.
            block_on(s.analyze_and_remember(raw)).unwrap();
            block_on(s.analyze_and_remember(item_parser::without_price(&priced))).unwrap();
            block_on(s.analyze_and_remember(&priced)).unwrap();
            let copied = s.copied();
            assert_eq!(copied.len(), 1);
            assert!(!copied[0].analysis.item.raw.contains("시세:"));
        }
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

    #[test]
    fn resistances_wait_for_equipment_and_leave_the_saved_character_alone() {
        let s = session();
        block_on(s.adopt(&site(), true)).unwrap();
        let get = |s: &Session| {
            let (me, worn) = block_on(s.character()).unwrap();
            block_on(s.calculated(&me.unwrap(), &worn, Instant::now() + PATIENCE)).unwrap()
        };
        let few = get(&s);
        assert!(few.resistances.is_none() && few.notes[0].contains("4개 이상"));
        let me = active(&s).unwrap().id;
        for slot in [
            EquipSlot::RingRight,
            EquipSlot::RingLeft,
            EquipSlot::Helmet,
            EquipSlot::Body,
        ] {
            block_on(s.store.set_equipment(me, slot, Some(RING))).unwrap();
        }
        // The program is missing in this test, which is said and nothing else.
        let missing = get(&s);
        assert!(missing.resistances.is_none() && missing.notes[0].contains("PoB2"));
        let (whole, _) = block_on(s.whole_character(Instant::now() + PATIENCE)).unwrap();
        assert_eq!(whole.unwrap().stats, active(&s).unwrap().stats);
    }

    #[test]
    fn a_typed_resistance_stays_beside_the_calculated_ones() {
        let mut stats = domain::CharacterStats {
            fire_resistance: Some(60),
            ..Default::default()
        };
        stats.fill(Resistances {
            fire: 1,
            cold: 2,
            lightning: 3,
            chaos: 4,
        });
        assert_eq!(stats.fire_resistance, Some(60));
        assert_eq!(
            (stats.cold_resistance, stats.chaos_resistance),
            (Some(2), Some(4))
        );
    }

    #[test]
    fn an_item_is_searched_for_once() {
        let s = session();
        let item = item_parser::parse(RING).unwrap();
        let listed = || block_on(s.analyze(RING)).unwrap().listed;
        assert_eq!(listed(), None);
        assert!(s.begin_search(&item, false));
        assert!(listed().unwrap().searching);
        // Not even the button starts a second one meanwhile.
        assert!(!s.begin_search(&item, true));
        s.end_search(&item, Ok(Vec::new()), now());
        let done = listed().unwrap();
        assert!(!done.searching && done.estimate.is_none());
        assert!(!s.begin_search(&item, false));
        assert!(s.begin_search(&item, true));
        s.end_search(&item, Err("왜".into()), now() - TRIED_AGAIN);
        assert_eq!(listed().unwrap().note, "왜");
        assert!(s.begin_search(&item, false));
        s.forget();
        s.end_search(&item, Ok(Vec::new()), now());
        assert_eq!(listed(), None);
    }
}
