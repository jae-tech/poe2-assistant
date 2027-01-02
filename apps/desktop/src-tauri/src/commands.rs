//! The only way the UI reaches the rest of the app. Input is checked here.

use crate::account::{Account, AccountView};
use crate::game::{Game, GameView};
use crate::light::Light;
use crate::map::MapGuide;
use crate::overlay::{ClickThrough, OverlayLayout};
use crate::pictures::Pictures;
use crate::report::{self, Report};
use crate::session::{Calculated, ListedItem, OverlayState, Session};
use crate::settings::{Settings, SettingsView};
use crate::startup;
use crate::stash::{Stash, StashView};
use crate::update::{self, After, UpdateView, Updates};
use crate::{HotkeyStatus, hint, overlay, portal, register_hotkeys, trade};
use analysis::Analysis;
use base64::Engine;
use best_mods::{BestMods, Pool};
use build_file::{BuildFile, BuildPassive, BuildSkill, SlotGuide, WANTS, Want, want};
use campaign::{Ascent, BossGuide, Campaign, Endgame, Progress, Reward};
use data_catalog::Catalog;
use domain::{EquipSlot, Equipment, Item, Locale, Profile};
use item_value::StashSearch;
use loot_filter::Filter;
use market::trade::Likeness;
use market::{OrbCosts, PriceKind, PriceObservation};
use roadmap::{Confirmed, Situation, Step, TakenPassives, compare};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use trial::relics::{Altar, RelicPlan};
use trial::sekhema::{Sekhema, SekhemaKnown, SekhemaRun, SekhemaVerdict};
use trial::{Build as TrialBuild, Known, Run, Trial, Verdict};
use ts_rs::TS;

type Reply<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Tells every window to ask again for what it shows.
pub fn changed(app: &AppHandle) {
    let _ = app.emit("data-changed", ());
}

/// The same, and Path of Building gets ready for the changed character.
pub fn character_changed(app: &AppHandle) {
    changed(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move { app.state::<Session>().prepare().await });
}

const MAX_TEXT: usize = 60;

fn short(value: &str, what: &str) -> Reply<String> {
    let value = value.trim();
    if value.chars().count() > MAX_TEXT {
        return Err(format!(
            "{what} 항목은 {MAX_TEXT}자까지 입력할 수 있습니다."
        ));
    }
    Ok(value.to_owned())
}

#[tauri::command]
pub async fn analyze_text(
    app: AppHandle,
    session: State<'_, Session>,
    raw: String,
) -> Reply<Analysis> {
    let analysis = session
        .analyze_and_remember(item_parser::without_price(&raw))
        .await?;
    changed(&app);
    Ok(analysis)
}

#[tauri::command]
pub async fn overlay_state(session: State<'_, Session>) -> Reply<OverlayState> {
    Ok(session.overlay_state().await)
}

#[tauri::command]
pub async fn hide_overlay(app: AppHandle) -> Reply<()> {
    overlay::hide(&app).await.map_err(text)
}

/// The hint's page has drawn the verdict. False once the hint is over.
#[tauri::command]
pub async fn show_hint(app: AppHandle, height: f64) -> Reply<bool> {
    hint::show(&app, height).map_err(text)
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OverlayWindow {
    layout: OverlayLayout,
    /// Clicks go to the game.
    click_through: bool,
}

#[tauri::command]
pub async fn overlay_window(
    session: State<'_, Session>,
    click_through: State<'_, ClickThrough>,
) -> Reply<OverlayWindow> {
    Ok(OverlayWindow {
        layout: overlay::layout(&session).await,
        click_through: click_through.on(),
    })
}

#[tauri::command]
pub async fn save_overlay_layout(app: AppHandle, layout: OverlayLayout) -> Reply<()> {
    overlay::save_layout(&app, layout).await
}

/// The overlay can only turn this on: it gets no click to turn it off with.
#[tauri::command]
pub async fn start_click_through(app: AppHandle) -> Reply<()> {
    overlay::set_click_through(&app, true).map_err(text)
}

#[tauri::command]
pub async fn reset_overlay(app: AppHandle) -> Reply<()> {
    overlay::reset(&app).await
}

/// Looks up what similar items cost, also when that was done before.
#[tauri::command]
pub async fn search_price(app: AppHandle, raw: String) -> Reply<()> {
    crate::listings::look_up(&app, &raw, true).await;
    Ok(())
}

fn likeness(loose: bool) -> Likeness {
    if loose {
        Likeness::Loose
    } else {
        Likeness::Close
    }
}

/// Searches the official trade site for items like this one, over the game.
#[tauri::command]
pub async fn open_trade(
    app: AppHandle,
    session: State<'_, Session>,
    raw: String,
    loose: bool,
) -> Reply<()> {
    let item = item_parser::parse(&raw).map_err(text)?;
    trade::open(&app, &session, Some(&item), likeness(loose))
        .await
        .map_err(text)
}

/// Opens the trade site inside the main window: a search for items like this
/// one, or its front page.
#[tauri::command]
pub async fn open_trade_page(
    app: AppHandle,
    session: State<'_, Session>,
    raw: Option<String>,
    loose: bool,
) -> Reply<()> {
    let item = raw.map(|r| item_parser::parse(&r)).transpose();
    let item = item.map_err(text)?;
    trade::open_inside(&app, &session, item.as_ref(), likeness(loose))
        .await
        .map_err(text)
}

/// Where the trade site may be seen, or `None` on the other screens.
#[tauri::command]
pub async fn place_trade_page(app: AppHandle, room: Option<portal::Room>) -> Reply<()> {
    portal::place_inside(&app, room).await.map_err(text)
}

#[tauri::command]
pub async fn step_trade_page(app: AppHandle, step: portal::PageStep) -> Reply<()> {
    portal::step_inside(&app, step).map_err(text)
}

#[tauri::command]
pub async fn trade_page_host(app: AppHandle) -> Reply<Option<String>> {
    Ok(portal::inside_host(&app))
}

#[tauri::command]
pub async fn recent_items(session: State<'_, Session>) -> Reply<Vec<ListedItem>> {
    Ok(session.recent().await)
}

#[tauri::command]
pub fn stash_searches() -> Vec<StashSearch> {
    item_value::stash_searches()
}

#[tauri::command]
pub async fn stash_view(session: State<'_, Session>, stash: State<'_, Stash>) -> Reply<StashView> {
    Ok(stash.view(&session).await)
}

/// Reads and judges everything in the seller's public stash tabs.
#[tauri::command]
pub async fn read_stash(app: AppHandle, stash: State<'_, Stash>, account: String) -> Reply<()> {
    stash.read(&app, Some(&account)).await
}

#[tauri::command]
pub async fn show_stash(app: AppHandle) -> Reply<()> {
    portal::show(&app, portal::STASH);
    Ok(())
}

#[tauri::command]
pub async fn cancel_stash(app: AppHandle, stash: State<'_, Stash>) -> Reply<()> {
    stash.cancel(&app);
    Ok(())
}

/// Only for texts the app made itself, on a click in its window.
#[tauri::command]
pub fn copy_search(app: AppHandle, text: String) -> Reply<()> {
    app.clipboard().write_text(text).map_err(self::text)
}

/// Failures the screens ran into themselves.
#[tauri::command]
pub fn note_problem(text: String) {
    report::note(&text);
}

#[tauri::command]
pub async fn take_report(window: tauri::Window) -> Report {
    report::take(&window).await
}

/// The report the screen has drawn, a PNG in base64.
#[tauri::command]
pub async fn copy_report(app: AppHandle, png: String) -> Reply<()> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png)
        .map_err(self::text)?;
    let image = tauri::image::Image::from_bytes(&bytes).map_err(self::text)?;
    app.clipboard().write_image(&image).map_err(self::text)
}

#[tauri::command]
pub fn copied_items(session: State<'_, Session>) -> Vec<ListedItem> {
    session.copied()
}

#[tauri::command]
pub fn clear_copied_items(app: AppHandle, session: State<'_, Session>) {
    session.clear_copied();
    changed(&app);
}

#[tauri::command]
pub async fn saved_items(session: State<'_, Session>) -> Reply<Vec<ListedItem>> {
    session.saved().await.map_err(text)
}

#[tauri::command]
pub async fn save_item(app: AppHandle, session: State<'_, Session>, raw: String) -> Reply<()> {
    let item = item_parser::parse(&raw).map_err(text)?;
    let key = market::item_key(&item);
    session.store.save_item(&key, &raw).await.map_err(text)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn delete_saved_item(app: AppHandle, session: State<'_, Session>, id: i64) -> Reply<()> {
    session.store.delete_item(id).await.map_err(text)?;
    changed(&app);
    Ok(())
}

/// The item's picture as a `data:` address, or `None` if there is none to be
/// had. With `kept_only` nothing is asked for on the internet.
#[tauri::command]
pub async fn item_picture(
    session: State<'_, Session>,
    pictures: State<'_, Pictures>,
    raw: String,
    kept_only: bool,
) -> Reply<Option<String>> {
    let item = item_parser::parse(&raw).map_err(text)?;
    let Some(address) = session.picture_address(&item, !kept_only).await else {
        return Ok(None);
    };
    Ok(match kept_only {
        true => pictures.kept(&address).await,
        false => pictures.get(&address).await,
    })
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SlotView {
    slot: EquipSlot,
    label: String,
    item: Option<Item>,
    /// Empty because the weapon takes both hands, so nothing is missing.
    covered: bool,
}

fn slot_views(mut equipment: Equipment) -> Vec<SlotView> {
    let filled = equipment
        .get(&EquipSlot::MainHand)
        .is_some_and(|i| i.class.fills_off_hand());
    EquipSlot::ALL
        .into_iter()
        .map(|slot| {
            let item = equipment.remove(&slot);
            SlotView {
                slot,
                label: slot.label_ko().to_owned(),
                covered: filled && slot == EquipSlot::OffHand && item.is_none(),
                item,
            }
        })
        .collect()
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CharacterView {
    profiles: Vec<Profile>,
    /// With the player's own numbers only.
    active: Option<Profile>,
    /// For the active character.
    calculated: Option<Calculated>,
    slots: Vec<SlotView>,
    /// The character the game's log named last, if the app follows it.
    in_game: Option<String>,
    /// That character was deleted here and stays hidden.
    in_game_hidden: bool,
}

#[tauri::command]
pub async fn character_view(session: State<'_, Session>) -> Reply<CharacterView> {
    let (active, equipment) = session.character().await.map_err(text)?;
    let calculated = match &active {
        // What is not ready comes with the next refresh.
        Some(p) => session.calculated(p, &equipment, Instant::now()).await,
        None => Ok(Calculated::default()),
    };
    let calculated = calculated.map_err(text)?;
    let followed = session.followed().await.map_err(text)?;
    let follows = load_settings(&session).await.follow_log;
    let in_game = followed.current.filter(|_| follows);
    Ok(CharacterView {
        in_game_hidden: in_game
            .as_ref()
            .is_some_and(|name| followed.hidden.contains(name)),
        in_game,
        profiles: session.store.profiles().await.map_err(text)?,
        calculated: active.is_some().then_some(calculated),
        active,
        slots: slot_views(equipment),
    })
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildTypeInfo {
    id: String,
    label: String,
}

#[tauri::command]
pub fn build_types() -> Vec<BuildTypeInfo> {
    let types = &Catalog::embedded().rules.build_types;
    types
        .iter()
        .map(|b| BuildTypeInfo {
            id: b.id.clone(),
            label: b.label.clone(),
        })
        .collect()
}

fn checked_profile(mut p: Profile) -> Reply<Profile> {
    p.name = short(&p.name, "이름")?;
    if p.name.is_empty() {
        return Err("캐릭터 이름을 입력해 주세요.".into());
    }
    p.class_name = short(&p.class_name, "직업")?;
    p.ascendancy = short(&p.ascendancy, "전직")?;
    p.league = short(&p.league, "리그")?;
    p.patch = short(&p.patch, "패치")?;
    p.main_skill = short(&p.main_skill, "주력 스킬")?;
    p.build_type = p
        .build_type
        .filter(|id| Catalog::embedded().rules.build_type(id).is_some());
    if p.stats.level.is_some_and(|l| !(1..=100).contains(&l)) {
        return Err("레벨은 1~100 사이로 입력해 주세요.".into());
    }
    if let (Some(total), Some(reserved)) = (p.stats.spirit, p.stats.spirit_reserved)
        && reserved > total
    {
        return Err("정신력 점유량이 전체 정신력보다 많습니다.".into());
    }
    Ok(p)
}

/// A new profile becomes the active one.
#[tauri::command]
pub async fn save_profile(
    app: AppHandle,
    session: State<'_, Session>,
    profile: Profile,
) -> Reply<Profile> {
    let is_new = profile.id == 0;
    let saved = session
        .store
        .save_profile(checked_profile(profile)?)
        .await
        .map_err(text)?;
    session
        .hide_from_log(&saved.name, false)
        .await
        .map_err(text)?;
    if is_new {
        session
            .store
            .set_active_profile(saved.id)
            .await
            .map_err(text)?;
    }
    character_changed(&app);
    Ok(saved)
}

#[tauri::command]
pub async fn set_active_profile(app: AppHandle, session: State<'_, Session>, id: i64) -> Reply<()> {
    session.store.set_active_profile(id).await.map_err(text)?;
    character_changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn delete_profile(app: AppHandle, session: State<'_, Session>, id: i64) -> Reply<()> {
    let all = session.store.profiles().await.map_err(text)?;
    session.store.delete_profile(id).await.map_err(text)?;
    if let Some(gone) = all.iter().find(|p| p.id == id) {
        session
            .hide_from_log(&gone.name, true)
            .await
            .map_err(text)?;
    }
    character_changed(&app);
    Ok(())
}

/// Shows a deleted character again that the game's log still names. It is
/// registered the next time the log is looked at, seconds later.
#[tauri::command]
pub async fn show_in_game_character(app: AppHandle, session: State<'_, Session>) -> Reply<()> {
    if let Some(name) = session.followed().await.map_err(text)?.current {
        session.hide_from_log(&name, false).await.map_err(text)?;
    }
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn game_view(game: State<'_, Game>) -> GameView {
    game.view()
}

// The commands that open a window are async: on Windows, making one from a
// command on the main thread would lock up.

/// Goes through Kakao's official pages up to the game's start.
#[tauri::command]
pub async fn start_game(
    app: AppHandle,
    session: State<'_, Session>,
    game: State<'_, Game>,
) -> Reply<()> {
    game.begin(&app, load_settings(&session).await.confirm_pc)
}

#[tauri::command]
pub async fn cancel_start(app: AppHandle, game: State<'_, Game>) -> Reply<()> {
    game.cancel(&app);
    Ok(())
}

#[tauri::command]
pub async fn show_start(app: AppHandle, game: State<'_, Game>) -> Reply<()> {
    game.show(&app);
    Ok(())
}

#[tauri::command]
pub async fn open_sign_in(app: AppHandle, game: State<'_, Game>) -> Reply<()> {
    game.cancel(&app);
    portal::sign_in(&app).map_err(text)
}

#[tauri::command]
pub async fn forget_sign_in(
    app: AppHandle,
    session: State<'_, Session>,
    game: State<'_, Game>,
    account: State<'_, Account>,
) -> Reply<()> {
    game.cancel(&app);
    account.cancel(&app);
    app.state::<Stash>().cancel(&app);
    // Without a sign-in there is nothing to read when the app starts.
    session.forget_account().await.map_err(text)?;
    portal::sign_out(&app).map_err(text)
}

#[tauri::command]
pub async fn account_view(
    session: State<'_, Session>,
    account: State<'_, Account>,
) -> Reply<AccountView> {
    Ok(account.view(&session).await)
}

/// Reads the characters and what they wear from the official site.
#[tauri::command]
pub async fn read_account(app: AppHandle, account: State<'_, Account>) -> Reply<()> {
    account.read(&app, true)
}

#[tauri::command]
pub async fn show_account(app: AppHandle) -> Reply<()> {
    portal::show(&app, portal::ACCOUNT);
    Ok(())
}

#[tauri::command]
pub async fn cancel_account(app: AppHandle, account: State<'_, Account>) -> Reply<()> {
    account.cancel(&app);
    Ok(())
}

/// Registers the item in the app and returns the text it replaced. Nothing
/// happens in the game.
#[tauri::command]
pub async fn equip(
    app: AppHandle,
    session: State<'_, Session>,
    slot: EquipSlot,
    raw: String,
) -> Reply<Option<String>> {
    let item = item_parser::parse(&raw).map_err(text)?;
    if !item.class.slots().contains(&slot) {
        return Err(format!(
            "{} 아이템은 {} 부위에 등록할 수 없습니다.",
            item.class_text,
            slot.label_ko()
        ));
    }
    let profile = session.store.active_profile().await.map_err(text)?;
    let profile = profile.ok_or("먼저 캐릭터를 등록해 주세요.")?;
    let previous = session
        .store
        .set_equipment(profile.id, slot, Some(&raw))
        .await
        .map_err(text)?;
    character_changed(&app);
    Ok(previous)
}

/// Empties a slot and returns the text that was there.
#[tauri::command]
pub async fn unequip(
    app: AppHandle,
    session: State<'_, Session>,
    slot: EquipSlot,
) -> Reply<Option<String>> {
    let Some(profile) = session.store.active_profile().await.map_err(text)? else {
        return Ok(None);
    };
    let previous = session
        .store
        .set_equipment(profile.id, slot, None)
        .await
        .map_err(text)?;
    character_changed(&app);
    Ok(previous)
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildView {
    name: String,
    author: Option<String>,
    description: Option<String>,
    skills: Vec<BuildSkill>,
    guides: Vec<SlotGuide>,
    /// Everything a slot can want, for the choices on the page.
    wants: Vec<Want>,
}

/// `None` without a character or a build file.
#[tauri::command]
pub async fn build_view(session: State<'_, Session>) -> Reply<Option<BuildView>> {
    let Some(b) = session.build().await.map_err(text)? else {
        return Ok(None);
    };
    Ok(Some(BuildView {
        skills: session.judge.skills(&b.file).await?,
        name: b.file.name,
        author: b.file.author,
        description: b.file.description,
        guides: b.guides,
        wants: WANTS.to_vec(),
    }))
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildCheck {
    /// The skills whose damage is compared.
    skills: Vec<String>,
    /// Passives and gems that Path of Building does not know.
    unknown: Vec<String>,
    /// Why nothing can be calculated.
    problem: Option<String>,
}

/// Can take seconds, because Path of Building may have to start first.
#[tauri::command]
pub async fn build_check(session: State<'_, Session>) -> Reply<Option<BuildCheck>> {
    let (profile, equipment) = session.character().await.map_err(text)?;
    let build = session.build().await.map_err(text)?;
    let (Some(profile), Some(build)) = (profile, build) else {
        return Ok(None);
    };
    let checked = session.judge.check(&build, &profile, equipment).await;
    Ok(Some(match checked {
        Ok(c) => BuildCheck {
            skills: c.skills,
            unknown: c.unknown,
            problem: None,
        },
        Err(problem) => BuildCheck {
            skills: Vec::new(),
            unknown: Vec::new(),
            problem: Some(problem),
        },
    }))
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Roadmap {
    level: u32,
    /// The most urgent first, three at most.
    steps: Vec<Step>,
    confirmed: Confirmed,
    /// The game's log has them, so the player does not have to say so.
    passives_known: bool,
}

/// What to change next. `None` without a build file or a level.
#[tauri::command]
pub async fn roadmap(session: State<'_, Session>) -> Reply<Option<Roadmap>> {
    let (profile, equipment) = session
        .whole_character(Instant::now())
        .await
        .map_err(text)?;
    let build = session.build().await.map_err(text)?;
    let (Some(profile), Some(build)) = (profile, build) else {
        return Ok(None);
    };
    let Some(level) = profile.stats.level else {
        return Ok(None);
    };
    let confirmed = session.confirmed(profile.id).await.map_err(text)?;
    let progress = session.progress(profile.id).await.map_err(text)?;
    let taken = session.taken(profile.id).await.map_err(text)?;
    let (from_quests, _) = campaign::passive_points(level, &progress);
    let points = from_levels(level) + from_quests;
    let unspent = taken.unspent(points);
    let passives = build.file.passives();
    let ids = passives.iter().map(|p| p.id.clone()).collect();
    let labels = session.judge.passives(ids).await?;
    let name = |id: &str| labels.get(id).map_or(id, |l| &l.name).to_owned();
    let situation = Situation {
        level,
        profile: &profile,
        equipment: &equipment,
        guides: &build.guides,
        skills: &session.judge.skills(&build.file).await?,
        passives: &passives,
        confirmed,
        taken: unspent.map(|unspent| TakenPassives {
            surplus: taken.surplus(points),
            ids: &taken.ids,
            unspent,
            name: &name,
        }),
    };
    Ok(Some(Roadmap {
        level,
        steps: roadmap::steps(
            &situation,
            Catalog::embedded(),
            campaign::steps(level, &progress),
        ),
        confirmed,
        passives_known: unspent.is_some(),
    }))
}

/// Every level after the first gives a point.
fn from_levels(level: u32) -> u32 {
    level.saturating_sub(1)
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PassiveRow {
    name: String,
    /// A notable or keystone close to it in the tree.
    near: Option<String>,
    ascendancy: bool,
    /// The build file's level and words, if it has the passive.
    level: Option<u32>,
    note: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PassivesView {
    level: u32,
    /// The name of the build file.
    build: Option<String>,
    /// The lowest level-up in the game's log. `None` if it has none.
    since: Option<u32>,
    /// Whether the log seems to have every passive. Without that, nothing can
    /// be called missing.
    whole: bool,
    /// Points used, without ascendancy ones.
    used: u32,
    from_levels: u32,
    /// Points from quests that are ticked, and from those that are not
    /// although their area is behind.
    from_quests: u32,
    quests_left: u32,
    taken: Vec<PassiveRow>,
    missing: Vec<PassiveRow>,
    next: Vec<PassiveRow>,
    extra: Vec<PassiveRow>,
}

/// The passives the character took, next to the build file's. `None` without
/// a character or its level.
#[tauri::command]
pub async fn passives_view(session: State<'_, Session>) -> Reply<Option<PassivesView>> {
    let profile = session.store.active_profile().await.map_err(text)?;
    let Some((id, level)) = profile.and_then(|p| Some((p.id, p.stats.level?))) else {
        return Ok(None);
    };
    let build = session.build().await.map_err(text)?;
    let plan = build.as_ref().map(|b| b.file.passives());
    let plan = plan.unwrap_or_default();
    let taken = session.taken(id).await.map_err(text)?;
    let progress = session.progress(id).await.map_err(text)?;
    let (from_quests, quests_left) = campaign::passive_points(level, &progress);

    let ids = plan.iter().map(|p| &p.id).chain(&taken.ids);
    let labels = session.judge.passives(ids.cloned().collect()).await?;
    let row = |id: &str| {
        let label = labels.get(id);
        let planned = plan.iter().find(|p| p.id == id);
        PassiveRow {
            name: label.map_or(id, |l| &l.name).to_owned(),
            near: label.and_then(|l| l.near.clone()),
            ascendancy: id.starts_with("Ascendancy"),
            level: planned.map(|p| p.min_level),
            note: planned.map(|p| p.note.clone()).unwrap_or_default(),
        }
    };
    let points = from_levels(level) + from_quests;
    let compared = compare(&plan, &taken.ids, level, taken.surplus(points));
    let rows = |list: &[&BuildPassive]| list.iter().map(|p| row(&p.id)).collect();
    Ok(Some(PassivesView {
        level,
        since: taken.since,
        whole: taken.unspent(points).is_some(),
        used: taken.ordinary(),
        from_levels: from_levels(level),
        from_quests,
        quests_left,
        taken: taken.ids.iter().map(|id| row(id)).collect(),
        missing: rows(&compared.missing),
        next: rows(&compared.next),
        extra: match build {
            Some(_) => compared.extra.iter().map(|id| row(id)).collect(),
            None => Vec::new(),
        },
        build: build.map(|b| b.file.name),
    }))
}

/// The page has nothing else to show, so it waits for the resistances.
const RESISTANCES_FIRST: Duration = Duration::from_secs(8);

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BestModsView {
    /// The character's, taken as the item level too.
    level: u32,
    /// The game version of the list of modifiers.
    patch: String,
    /// What the build file wants here, the most wanted first.
    wants: Vec<String>,
    best: BestMods,
    /// Why the skill damage is not part of it.
    problem: Option<String>,
    /// Whether what the character lacks is known for the resistances.
    resistances_known: bool,
}

/// The modifiers that do the most for the build in one slot. `None` without a
/// build file or a level.
#[tauri::command]
pub async fn best_mods(
    session: State<'_, Session>,
    slot: EquipSlot,
) -> Reply<Option<BestModsView>> {
    let deadline = Instant::now() + RESISTANCES_FIRST;
    let (profile, equipment) = session.whole_character(deadline).await.map_err(text)?;
    let build = session.build().await.map_err(text)?;
    let (Some(profile), Some(build)) = (profile, build) else {
        return Ok(None);
    };
    let Some(level) = profile.stats.level else {
        return Ok(None);
    };
    if let Some(worn) = equipment.get(&slot)
        && worn.locale != Locale::Ko
    {
        return Err("한국어로 복사한 장비만 계산할 수 있습니다.".into());
    }
    let judged = session
        .judge
        .best_mods(&build, &profile, level, &equipment, slot);
    let (best, problem) = judged.await?;
    let guide = build_file::guide_at(&build.guides, slot, level);
    let wants = guide.map(|g| g.wants.as_slice()).unwrap_or_default();
    let labels = wants.iter().filter_map(|id| want(id));
    let stats = &profile.stats;
    Ok(Some(BestModsView {
        level,
        patch: Pool::embedded().patch.clone(),
        wants: labels.map(|w| w.label.to_owned()).collect(),
        best,
        problem,
        resistances_known: stats.fire_resistance.is_some()
            && stats.cold_resistance.is_some()
            && stats.lightning_resistance.is_some(),
    }))
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CampaignView {
    patch: String,
    checked: String,
    rewards: Vec<Reward>,
    ascents: Vec<Ascent>,
    bosses: BossGuide,
    /// The area the game's log named last.
    area: Option<String>,
    /// `None` without a character.
    progress: Option<Progress>,
    level: Option<u32>,
    /// What the home page shows of this when there is no roadmap.
    steps: Vec<Step>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EndgameView {
    guide: Endgame,
    /// `None` without a character.
    progress: Option<Progress>,
    /// `None` while poe.ninja has not said.
    orbs: Option<OrbCosts>,
}

/// What to do after the campaign, and what the orbs for maps cost now.
#[tauri::command]
pub async fn endgame_view(session: State<'_, Session>) -> Reply<EndgameView> {
    let profile = session.store.active_profile().await.map_err(text)?;
    let progress = match &profile {
        Some(p) => Some(session.progress(p.id).await.map_err(text)?),
        None => None,
    };
    let league = profile.map(|p| p.league).unwrap_or_default();
    Ok(EndgameView {
        guide: Endgame::embedded().clone(),
        progress,
        orbs: session.orbs(&league).await,
    })
}

/// The campaign's lasting rewards and the trials, with what the character has.
#[tauri::command]
pub async fn campaign_view(session: State<'_, Session>) -> Reply<CampaignView> {
    let profile = session.store.active_profile().await.map_err(text)?;
    let progress = match &profile {
        Some(p) => Some(session.progress(p.id).await.map_err(text)?),
        None => None,
    };
    let level = profile.and_then(|p| p.stats.level);
    let steps = match (level, &progress) {
        (Some(level), Some(progress)) => campaign::steps(level, progress),
        _ => Vec::new(),
    };
    let data = Campaign::embedded();
    Ok(CampaignView {
        patch: data.patch.clone(),
        checked: data.checked.clone(),
        rewards: data.rewards.clone(),
        ascents: data.ascents.clone(),
        bosses: BossGuide::embedded().clone(),
        area: session.area(),
        progress,
        level,
        steps,
    })
}

#[tauri::command]
pub async fn save_progress(
    app: AppHandle,
    session: State<'_, Session>,
    progress: Progress,
) -> Reply<()> {
    let id = active_id(&session).await?;
    session
        .save_progress(id, progress.checked())
        .await
        .map_err(text)?;
    changed(&app);
    Ok(())
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrialView {
    patch: String,
    checked: String,
    run: Run,
    verdict: Verdict,
    /// What about the character was taken into account.
    traits: Vec<String>,
    /// What the player could enter for a better comparison.
    missing: Vec<String>,
    known: Vec<Known>,
}

/// The running Trial of Chaos and how its choices compare.
#[tauri::command]
pub async fn trial_view(session: State<'_, Session>) -> Reply<TrialView> {
    let (profile, equipment) = session
        .whole_character(Instant::now())
        .await
        .map_err(text)?;
    let build = TrialBuild::of(profile.as_ref(), &equipment);
    let run = session.trial().await.map_err(text)?;
    let data = Trial::embedded();
    let words = |all: Vec<&'static str>| all.into_iter().map(str::to_owned).collect();
    Ok(TrialView {
        patch: data.patch.clone(),
        checked: data.checked.clone(),
        verdict: trial::weigh(&run, &build),
        run,
        traits: words(build.labels()),
        missing: words(build.missing),
        known: trial::known(),
    })
}

/// The player's corrections.
#[tauri::command]
pub async fn save_trial(app: AppHandle, session: State<'_, Session>, run: Run) -> Reply<()> {
    session.change_trial(|old| *old = run).await.map_err(text)?;
    changed(&app);
    Ok(())
}

/// Records which of the choices the player took in the game.
#[tauri::command]
pub async fn choose_trial(app: AppHandle, session: State<'_, Session>, index: usize) -> Reply<()> {
    session
        .change_trial(|run| run.choose(index))
        .await
        .map_err(text)??;
    changed(&app);
    Ok(())
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SekhemaView {
    patch: String,
    checked: String,
    run: SekhemaRun,
    verdict: SekhemaVerdict,
    /// What about the character was taken into account.
    traits: Vec<String>,
    known: SekhemaKnown,
}

/// The running Trial of the Sekhemas and how its next rooms compare.
#[tauri::command]
pub async fn sekhema_view(session: State<'_, Session>) -> Reply<SekhemaView> {
    let (profile, equipment) = session
        .whole_character(Instant::now())
        .await
        .map_err(text)?;
    let build = TrialBuild::of(profile.as_ref(), &equipment);
    let run = session.sekhema().await.map_err(text)?;
    let data = Sekhema::embedded();
    let traits = build.sekhema_labels().into_iter().map(str::to_owned);
    Ok(SekhemaView {
        patch: data.patch.clone(),
        checked: data.checked.clone(),
        verdict: trial::sekhema::weigh(&run, &build),
        run,
        traits: traits.collect(),
        known: trial::sekhema::known(),
    })
}

/// The player's corrections.
#[tauri::command]
pub async fn save_sekhema(
    app: AppHandle,
    session: State<'_, Session>,
    run: SekhemaRun,
) -> Reply<()> {
    session
        .change_sekhema(|old| *old = run)
        .await
        .map_err(text)?;
    changed(&app);
    Ok(())
}

/// Records which of the rooms the player went to in the game.
#[tauri::command]
pub async fn choose_sekhema(
    app: AppHandle,
    session: State<'_, Session>,
    index: usize,
) -> Reply<()> {
    session
        .change_sekhema(|run| run.choose(index))
        .await
        .map_err(text)??;
    changed(&app);
    Ok(())
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RelicsView {
    altar: Altar,
    plan: RelicPlan,
}

/// The player's relics and the best ones to put on the altar together.
#[tauri::command]
pub async fn relics_view(session: State<'_, Session>) -> Reply<RelicsView> {
    let altar = session.altar().await.map_err(text)?;
    let plan = trial::relics::plan(&altar);
    Ok(RelicsView { altar, plan })
}

/// Adds the copied relics and returns how many there were.
#[tauri::command]
pub async fn add_relics(app: AppHandle, session: State<'_, Session>, text: String) -> Reply<usize> {
    let count = session.add_relics(&text).await?;
    changed(&app);
    Ok(count)
}

#[tauri::command]
pub async fn save_altar(app: AppHandle, session: State<'_, Session>, altar: Altar) -> Reply<()> {
    session
        .change_altar(|old| *old = altar)
        .await
        .map_err(text)?;
    changed(&app);
    Ok(())
}

/// Remembers up to which level the player's own gems and passives follow the
/// build file. The app cannot read them.
#[tauri::command]
pub async fn confirm_roadmap(
    app: AppHandle,
    session: State<'_, Session>,
    confirmed: Confirmed,
) -> Reply<()> {
    let id = active_id(&session).await?;
    session.confirm(id, confirmed).await.map_err(text)?;
    changed(&app);
    Ok(())
}

async fn active_id(session: &Session) -> Reply<i64> {
    let profile = session.store.active_profile().await.map_err(text)?;
    Ok(profile.ok_or("먼저 캐릭터를 등록해 주세요.")?.id)
}

/// `data` is the content of a `.build` file the player picked.
#[tauri::command]
pub async fn import_build(app: AppHandle, session: State<'_, Session>, data: String) -> Reply<()> {
    let guides = BuildFile::parse(&data).map_err(text)?.guides();
    let id = active_id(&session).await?;
    session
        .store
        .set_build(id, &data, &guides)
        .await
        .map_err(text)?;
    // Another file asks for other gems and passives.
    session
        .confirm(id, Confirmed::default())
        .await
        .map_err(text)?;
    character_changed(&app);
    Ok(())
}

/// Corrects what one entry of the build file wants.
#[tauri::command]
pub async fn save_wants(
    app: AppHandle,
    session: State<'_, Session>,
    index: usize,
    wants: Vec<String>,
) -> Reply<()> {
    let id = active_id(&session).await?;
    let stored = session.store.build(id).await.map_err(text)?;
    let (data, mut guides): (String, Vec<SlotGuide>) =
        stored.ok_or("등록한 빌드 파일이 없습니다.")?;
    let guide = guides.get_mut(index).ok_or("항목을 찾을 수 없습니다.")?;
    guide.wants = checked_wants(wants);
    session
        .store
        .set_build(id, &data, &guides)
        .await
        .map_err(text)?;
    changed(&app);
    Ok(())
}

fn checked_wants(wants: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in wants {
        if want(&id).is_some() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

#[tauri::command]
pub async fn remove_build(app: AppHandle, session: State<'_, Session>) -> Reply<()> {
    let id = active_id(&session).await?;
    session.store.delete_build(id).await.map_err(text)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn prices(session: State<'_, Session>, item_key: String) -> Reply<Vec<PriceObservation>> {
    session.store.prices(&item_key).await.map_err(text)
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewPrice {
    item_key: String,
    kind: PriceKind,
    amount: f64,
    currency: String,
    league: String,
}

fn checked_price(p: NewPrice) -> Reply<PriceObservation> {
    if !p.amount.is_finite() || p.amount <= 0.0 {
        return Err("가격은 0보다 큰 숫자로 입력해 주세요.".into());
    }
    let currency = short(&p.currency, "화폐")?;
    let league = short(&p.league, "리그")?;
    if currency.is_empty() || league.is_empty() {
        return Err("화폐와 리그를 모두 입력해 주세요.".into());
    }
    Ok(PriceObservation {
        id: 0,
        item_key: p.item_key,
        kind: p.kind,
        amount: p.amount,
        currency,
        league,
        observed_at: 0,
    })
}

#[tauri::command]
pub async fn add_price(app: AppHandle, session: State<'_, Session>, price: NewPrice) -> Reply<()> {
    let price = checked_price(price)?;
    session.store.add_price(&price).await.map_err(text)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn delete_price(app: AppHandle, session: State<'_, Session>, id: i64) -> Reply<()> {
    session.store.delete_price(id).await.map_err(text)?;
    changed(&app);
    Ok(())
}

pub async fn load_settings(session: &Session) -> Settings {
    let stored: Option<Settings> = session
        .store
        .setting(crate::settings::KEY)
        .await
        .ok()
        .flatten();
    stored
        .and_then(|s| s.updated().checked().ok())
        .unwrap_or_default()
}

#[tauri::command]
pub async fn settings_view(
    session: State<'_, Session>,
    hotkeys: State<'_, HotkeyStatus>,
    light: State<'_, Light>,
) -> Reply<SettingsView> {
    let catalog = Catalog::embedded();
    Ok(SettingsView {
        settings: load_settings(&session).await,
        taken_hotkeys: hotkeys.taken.lock().unwrap().clone(),
        light: light.outcome(),
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        catalog_version: catalog.version.clone(),
        rules_version: catalog.rules.version.clone(),
    })
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GlossaryView {
    /// The day the wordings were taken from the game.
    pub made: String,
    pub names: usize,
    pub stats: usize,
}

/// `None` without a glossary of the player's own.
#[tauri::command]
pub async fn glossary_view(session: State<'_, Session>) -> Reply<Option<GlossaryView>> {
    Ok(session.judge.glossary().await.map(|g| GlossaryView {
        made: g.made,
        names: g.names,
        stats: g.stats,
    }))
}

/// `data` is the content of the glossary file the player picked.
#[tauri::command]
pub async fn import_glossary(
    app: AppHandle,
    session: State<'_, Session>,
    data: String,
) -> Reply<()> {
    session.judge.set_glossary(Some(data)).await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn remove_glossary(app: AppHandle, session: State<'_, Session>) -> Reply<()> {
    session.judge.set_glossary(None).await?;
    changed(&app);
    Ok(())
}

/// The item filter that sale value follows.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FilterView {
    pub name: String,
    pub rules: usize,
    /// Chosen by the player, not the one the app comes with.
    pub own: bool,
}

#[tauri::command]
pub async fn filter_view(session: State<'_, Session>) -> Reply<FilterView> {
    let own = session.filters.own();
    let filter = own.as_deref().unwrap_or(Filter::neversink());
    Ok(FilterView {
        name: filter.name().to_owned(),
        rules: filter.rules(),
        own: own.is_some(),
    })
}

/// `name` and `data` are the name and the content of the file the player
/// picked.
#[tauri::command]
pub async fn import_filter(
    app: AppHandle,
    session: State<'_, Session>,
    name: String,
    data: String,
) -> Reply<()> {
    session.filters.choose(&name, &data)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn remove_filter(app: AppHandle, session: State<'_, Session>) -> Reply<()> {
    session.filters.reset()?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    session: State<'_, Session>,
    settings: Settings,
) -> Reply<()> {
    let settings = settings.checked()?;
    session
        .store
        .set_setting(crate::settings::KEY, &settings)
        .await
        .map_err(text)?;
    app.state::<Light>().set(&settings);
    app.state::<MapGuide>().set(&settings);
    register_hotkeys(&app, &settings.hotkeys)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn delete_records(app: AppHandle, session: State<'_, Session>) -> Reply<()> {
    let all = session.store.profiles().await.map_err(text)?;
    session.store.delete_records().await.map_err(text)?;
    for gone in all {
        session
            .hide_from_log(&gone.name, true)
            .await
            .map_err(text)?;
    }
    session.forget_account().await.map_err(text)?;
    app.state::<Stash>()
        .forget(&app, &session)
        .await
        .map_err(text)?;
    session.forget();
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn update_view(updates: State<'_, Updates>) -> UpdateView {
    updates.view()
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Reply<()> {
    update::check(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn set_auto_update(app: AppHandle, enabled: bool) -> Reply<()> {
    update::set_automatic(&app, enabled).await
}

#[tauri::command]
pub async fn set_update_notice(app: AppHandle, enabled: bool) -> Reply<()> {
    update::set_notice(&app, enabled).await
}

#[tauri::command]
pub fn start_with_windows() -> bool {
    startup::enabled()
}

#[tauri::command]
pub fn set_start_with_windows(enabled: bool) -> Reply<()> {
    startup::set(enabled)
}

/// Restarts the app on success.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Reply<()> {
    update::install(&app, After::Window).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn price(amount: f64, currency: &str) -> NewPrice {
        NewPrice {
            item_key: "k".into(),
            kind: PriceKind::Asking,
            amount,
            currency: currency.into(),
            league: "리그".into(),
        }
    }

    #[test]
    fn a_price_needs_a_positive_amount_and_a_currency() {
        assert!(checked_price(price(1.5, "디바인")).is_ok());
        assert!(checked_price(price(0.0, "디바인")).is_err());
        assert!(checked_price(price(f64::NAN, "디바인")).is_err());
        assert!(checked_price(price(1.0, "  ")).is_err());
    }

    #[test]
    fn wants_are_known_and_listed_once() {
        let given = ["life", "nonsense", "life", "attackSpeed"].map(str::to_owned);
        assert_eq!(checked_wants(given.to_vec()), ["life", "attackSpeed"]);
    }

    #[test]
    fn the_off_hand_is_covered_only_while_empty_beside_a_two_handed_weapon() {
        let item = |class: &str| {
            let text = format!("Item Class: {class}\nRarity: Normal\nSome Base\n--------\n");
            item_parser::parse(&text).unwrap()
        };
        let covered = |worn: &[(EquipSlot, &str)]| -> Vec<EquipSlot> {
            let worn = worn.iter().map(|(slot, class)| (*slot, item(class)));
            let views = slot_views(worn.collect());
            let covered = views.iter().filter(|v| v.covered);
            covered.map(|v| v.slot).collect()
        };
        let mace = (EquipSlot::MainHand, "Two Hand Maces");
        assert_eq!(covered(&[mace]), [EquipSlot::OffHand]);
        assert_eq!(covered(&[mace, (EquipSlot::OffHand, "Shields")]), []);
        assert_eq!(covered(&[(EquipSlot::MainHand, "One Hand Maces")]), []);
        assert_eq!(covered(&[]), []);
    }

    #[test]
    fn a_profile_needs_a_name_and_possible_numbers() {
        let named = Profile {
            name: " 나 ".into(),
            ..Default::default()
        };
        assert_eq!(checked_profile(named.clone()).unwrap().name, "나");
        assert!(checked_profile(Profile::default()).is_err());
        let mut level = named.clone();
        level.stats.level = Some(101);
        assert!(checked_profile(level).is_err());
        let mut spirit = named;
        spirit.stats.spirit = Some(50);
        spirit.stats.spirit_reserved = Some(60);
        assert!(checked_profile(spirit).is_err());
    }
}
