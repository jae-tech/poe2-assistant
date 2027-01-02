//! The desktop shell: windows, hotkeys and the one clipboard or screen read
//! per press, or per copy in the game or while the overlay is open.
//!
//! What it deliberately does not do is listed in `docs/adr/0001`: no input is
//! sent to the game, the screen is not watched except for its brightness and
//! the game's map if the player switches those on, nor the clipboard while the
//! player is in another program and the overlay is closed, and the game's memory and network traffic are not touched. Of the game's files only the log is read.

mod account;
mod build;
mod classes;
mod commands;
mod copied;
mod filter;
mod fit;
mod front;
mod game;
mod hint;
mod hotkey;
mod light;
mod listings;
mod map;
mod notice;
mod overlay;
mod pictures;
mod portal;
mod prices;
mod report;
mod session;
mod settings;
mod start;
mod startup;
mod stash;
mod trade;
mod tray;
mod trial_screen;
mod update;

use build::Judge;
use filter::Filters;
use hotkey::{HotkeyAction, Hotkeys, PressGate};
use market::trade::Likeness;
use prices::Prices;
use session::{OverlayView, ReadClipboard, Session};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use update::Updates;

#[derive(Default)]
pub struct HotkeyStatus {
    gate: PressGate,
    taken: Mutex<Vec<String>>,
    /// Whether the player is in the game. Held while registering, which
    /// happens from more than one thread.
    in_game: Mutex<bool>,
}

struct SystemClipboard<'a>(&'a AppHandle);

impl ReadClipboard for SystemClipboard<'_> {
    fn read_text(&self) -> Option<String> {
        self.0
            .clipboard()
            .read_text()
            .ok()
            .filter(|t| !t.trim().is_empty())
            .map(|t| item_parser::without_price(&t).to_owned())
    }
}

fn on_hotkey(app: &AppHandle, action: HotkeyAction, state: ShortcutState) {
    let gate = &app.state::<HotkeyStatus>().gate;
    if state == ShortcutState::Released {
        gate.release(action);
        return;
    }
    if !gate.press(action) {
        return;
    }
    app.state::<Updates>().used();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let done = match action {
            HotkeyAction::Close => {
                portal::hide_trade(&app);
                overlay::hide(&app).await
            }
            HotkeyAction::ClickThrough => overlay::toggle_click_through(&app),
            HotkeyAction::Trial => read_trial(&app).await,
            HotkeyAction::Stash => read_stash(&app).await,
            HotkeyAction::Trade => search_trade(&app).await,
            HotkeyAction::Analyze => analyze(&app, OverlayView::Summary).await,
            HotkeyAction::Compare => analyze(&app, OverlayView::Compare).await,
        };
        if let Err(e) = done {
            report::note(&format!("hotkey {action:?}: {e}"));
        }
    });
}

async fn analyze(app: &AppHandle, view: OverlayView) -> tauri::Result<()> {
    let _opening = overlay::opening(app);
    hint::dismiss(app);
    copied::ask_game(app).await;
    let session = app.state::<Session>();
    let state = session.analyze_clipboard(&SystemClipboard(app), view).await;
    overlay::show(app).await?;
    app.emit("data-changed", ())?;
    // The verdict is there at once, and the price follows.
    if let Some(analysis) = state.analysis {
        listings::look_up(app, &analysis.item.raw, false).await;
    }
    Ok(())
}

/// Adds the item's price to the text the player copied, unless something else
/// was copied by the time the price is here.
async fn add_price(app: AppHandle, copy: copied::Copy, raw: String) {
    let session = app.state::<Session>();
    if let Some(price) = session.price_elsewhere(&raw, copied::clock).await {
        copied::replace(copy, &item_parser::with_price(&raw, &price));
    }
}

/// The open overlay follows what the player copies. `copy` is there if that
/// was in the game.
async fn follow_copy(app: &AppHandle, copy: Option<copied::Copy>) -> tauri::Result<()> {
    let session = app.state::<Session>();
    let Some(raw) = session.take_copied(&SystemClipboard(app)) else {
        return Ok(());
    };
    app.state::<Updates>().used();
    if let Some(copy) = copy
        && commands::load_settings(&session).await.copy_price
    {
        tauri::async_runtime::spawn(add_price(app.clone(), copy, raw.clone()));
    }
    app.emit_to(overlay::LABEL, "overlay-changed", ())?;
    if let Err(e) = session.analyze_and_remember(&raw).await {
        report::note(&format!("copied: {e}"));
    }
    app.emit("data-changed", ())
}

/// Without the overlay, a copy in the game shows a short verdict at the mouse.
async fn hint_at_copy(app: &AppHandle, copy: copied::Copy) -> tauri::Result<()> {
    let session = app.state::<Session>();
    let settings = commands::load_settings(&session).await;
    if !settings.copy_hint && !settings.copy_price {
        return Ok(());
    }
    let Some(raw) = session.take_copied(&SystemClipboard(app)) else {
        return Ok(());
    };
    app.state::<Updates>().used();
    if settings.copy_price {
        tauri::async_runtime::spawn(add_price(app.clone(), copy, raw.clone()));
    }
    let hinted = settings.copy_hint && hint::begin(app).is_some();
    if let Err(e) = session.analyze_and_remember(&raw).await {
        report::note(&format!("copied: {e}"));
    }
    app.emit("data-changed", ())?;
    if hinted {
        app.emit_to(hint::LABEL, "hint-changed", ())?;
    }
    Ok(())
}

async fn search_trade(app: &AppHandle) -> tauri::Result<()> {
    hint::dismiss(app);
    copied::ask_game(app).await;
    let session = app.state::<Session>();
    let item = session.item_to_trade(&SystemClipboard(app));
    trade::open(app, &session, item.as_ref(), Likeness::Close).await
}

/// Starts reading the stash and shows where the result will be.
async fn read_stash(app: &AppHandle) -> tauri::Result<()> {
    let started = app.state::<stash::Stash>().read(app, None).await;
    show_main(app);
    app.emit_to("main", "open-page", "/items/stash")?;
    if let Err(e) = started {
        report::note(&format!("stash: {e}"));
    }
    Ok(())
}

async fn read_trial(app: &AppHandle) -> tauri::Result<()> {
    let read = trial_screen::read(app).await;
    app.state::<Session>().read_trial(read).await;
    overlay::show(app).await?;
    app.emit("data-changed", ())
}

/// Replaces every registered hotkey. One that another program holds is
/// reported in the settings instead of failing the rest. Function keys on
/// their own are left to other programs unless the player is in the game.
fn register_hotkeys(app: &AppHandle, hotkeys: &Hotkeys) -> Result<(), String> {
    let parsed = hotkeys.parse()?;
    let status = app.state::<HotkeyStatus>();
    let in_game = status.in_game.lock().unwrap();
    let shortcuts = app.global_shortcut();
    shortcuts.unregister_all().map_err(|e| e.to_string())?;
    status.gate.reset();
    let before = std::mem::take(&mut *status.taken.lock().unwrap());
    let mut taken = Vec::new();
    for ((action, shortcut), (_, text)) in parsed.into_iter().zip(hotkeys.entries()) {
        if hotkey::only_with_game(&shortcut) && !*in_game {
            // The settings are read outside the game, so what was found out
            // in it still has to be there.
            taken.extend(before.iter().find(|t| *t == text).cloned());
            continue;
        }
        let registered = shortcuts.on_shortcut(shortcut, move |app, _, event| {
            on_hotkey(app, action, event.state);
        });
        if registered.is_err() {
            taken.push(text.to_owned());
        }
    }
    *status.taken.lock().unwrap() = taken;
    Ok(())
}

/// Takes the function keys when the player enters the game and gives them back
/// when another program comes to the front.
async fn hotkeys_follow_front(app: &AppHandle, in_game: bool) {
    let status = app.state::<HotkeyStatus>();
    if std::mem::replace(&mut *status.in_game.lock().unwrap(), in_game) == in_game {
        return;
    }
    let before = status.taken.lock().unwrap().clone();
    let settings = commands::load_settings(&app.state::<Session>()).await;
    if let Err(e) = register_hotkeys(app, &settings.hotkeys) {
        report::note(&format!("hotkeys: {e}"));
    }
    // The settings show which keys another program holds.
    if *status.taken.lock().unwrap() != before {
        let _ = app.emit("data-changed", ());
    }
}

/// The folder made by `engine/build.sh`. An app built without it still works
/// and says that the calculation is missing.
fn engine_folder(app: &tauri::App) -> tauri::Result<PathBuf> {
    let installed = app.path().resource_dir()?.join("engine");
    if cfg!(debug_assertions) && !installed.is_dir() {
        let platform = if cfg!(windows) { "windows" } else { "linux" };
        let built = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../target/engine");
        return Ok(PathBuf::from(built).join(platform));
    }
    // Windows cannot start a program inside a `\\?\` path.
    let plain = installed
        .to_str()
        .and_then(|p| p.strip_prefix(r"\\?\"))
        .map(PathBuf::from);
    Ok(plain.unwrap_or(installed))
}

/// Brings the window back from the tray or from behind other windows.
fn show_main(app: &AppHandle) {
    app.state::<Updates>().used();
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let folder = app.path().app_data_dir()?;
    std::fs::create_dir_all(&folder)?;
    let store =
        tauri::async_runtime::block_on(persistence::Store::open(&folder.join("companion.db")))?;
    let handle = app.handle().clone();
    let judge = Judge::new(engine_folder(app)?, &folder, move || {
        let _ = handle.emit("data-changed", ());
    });
    let handle = app.handle().clone();
    let prices = Prices::new(move || {
        let _ = handle.emit("data-changed", ());
    });
    app.manage(Session::new(store, judge, prices).with_filters(Filters::new(&folder)));
    app.manage(pictures::Pictures::new(&folder, prices::client()));
    app.manage(trade::Trade::default());
    app.manage(listings::Site::new(prices::client()));
    app.manage(portal::Inside::default());
    app.manage(HotkeyStatus::default());
    app.manage(overlay::ClickThrough::default());
    app.manage(overlay::Opening::default());
    app.manage(hint::Hint::default());
    app.manage(copied::Asked::default());
    app.manage(light::Light::new(&folder));
    app.manage(map::MapGuide::default());
    app.manage(game::Game::default());
    app.manage(account::Account::default());
    app.manage(stash::Stash::default());
    app.manage(Updates::default());
    // Their pages ask for the state above as soon as they load.
    for window in &app.config().app.windows {
        tauri::WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
    }
    // Elsewhere this fails for a window that was never shown.
    #[cfg(windows)]
    for label in [hint::LABEL, map::LABEL] {
        if let Some(window) = app.get_webview_window(label) {
            window.set_ignore_cursor_events(true)?;
        }
    }
    let settings = tauri::async_runtime::block_on(commands::load_settings(&app.state::<Session>()));
    register_hotkeys(app.handle(), &settings.hotkeys)?;
    app.state::<light::Light>().set(&settings);
    app.state::<map::MapGuide>().set(&settings);
    tauri::async_runtime::block_on(update::load_choices(
        &app.state::<Session>(),
        &app.state::<Updates>(),
    ));
    tauri::async_runtime::block_on(update::load_outcome(
        &app.state::<Session>(),
        &app.state::<Updates>(),
    ));
    tray::create(app.handle())?;
    notice::prepare(app.handle());
    let in_tray = tauri::async_runtime::block_on(update::starts_in_tray(
        &app.state::<Session>(),
        startup::by_windows(),
    ));
    if !in_tray {
        show_main(app.handle());
    }
    // A development build is older or newer than any release.
    if !cfg!(debug_assertions) {
        tauri::async_runtime::spawn(update::keep_current(app.handle().clone()));
    }
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move { handle.state::<Session>().prepare().await });
    game::watch(app.handle().clone());
    copied::watch(app.handle().clone());
    front::watch(app.handle().clone());
    light::watch(app.handle().clone());
    map::watch(app.handle().clone());
    account::refresh(app.handle());
    Ok(())
}

pub fn run() {
    report::note_panics();
    let builder = tauri::Builder::default();
    // A second copy could not register the hotkeys.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        show_main(app);
    }));
    builder
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(setup)
        .on_window_event(|window, event| {
            // The hotkeys go on working from the tray, whose menu quits.
            if let ("main", WindowEvent::CloseRequested { api, .. }) = (window.label(), event) {
                api.prevent_close();
                let _ = window.hide();
                window.state::<Updates>().used();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::analyze_text,
            commands::overlay_state,
            commands::hide_overlay,
            commands::show_hint,
            commands::overlay_window,
            commands::save_overlay_layout,
            commands::start_click_through,
            commands::reset_overlay,
            commands::open_trade,
            commands::search_price,
            commands::open_trade_page,
            commands::place_trade_page,
            commands::step_trade_page,
            commands::trade_page_host,
            commands::recent_items,
            commands::stash_searches,
            commands::copy_search,
            commands::stash_view,
            commands::read_stash,
            commands::show_stash,
            commands::cancel_stash,
            commands::copied_items,
            commands::clear_copied_items,
            commands::saved_items,
            commands::save_item,
            commands::delete_saved_item,
            commands::item_picture,
            commands::character_view,
            commands::build_types,
            commands::save_profile,
            commands::set_active_profile,
            commands::delete_profile,
            commands::show_in_game_character,
            commands::game_view,
            commands::start_game,
            commands::cancel_start,
            commands::show_start,
            commands::open_sign_in,
            commands::forget_sign_in,
            commands::account_view,
            commands::read_account,
            commands::show_account,
            commands::cancel_account,
            commands::equip,
            commands::unequip,
            commands::build_view,
            commands::build_check,
            commands::roadmap,
            commands::confirm_roadmap,
            commands::passives_view,
            commands::best_mods,
            commands::campaign_view,
            commands::endgame_view,
            commands::save_progress,
            commands::trial_view,
            commands::save_trial,
            commands::choose_trial,
            commands::sekhema_view,
            commands::save_sekhema,
            commands::choose_sekhema,
            commands::relics_view,
            commands::add_relics,
            commands::save_altar,
            commands::import_build,
            commands::save_wants,
            commands::remove_build,
            commands::prices,
            commands::add_price,
            commands::delete_price,
            commands::settings_view,
            commands::glossary_view,
            commands::import_glossary,
            commands::remove_glossary,
            commands::filter_view,
            commands::import_filter,
            commands::remove_filter,
            commands::save_settings,
            commands::delete_records,
            commands::update_view,
            commands::check_update,
            commands::install_update,
            commands::set_auto_update,
            commands::set_update_notice,
            commands::start_with_windows,
            commands::set_start_with_windows,
            commands::note_problem,
            commands::take_report,
            commands::copy_report,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting the app")
        .run(|app, event| {
            // Windows would keep the screen as it is after the app has gone.
            if let RunEvent::Exit = event {
                app.state::<light::Light>().pause();
            }
        });
}

#[cfg(test)]
mod tests {
    /// Tauri refuses a command that is not in the manifest and in a window's
    /// capability file, and then the page stays empty.
    #[test]
    fn every_command_may_be_called() {
        let manifest = include_str!("../build.rs");
        let capabilities = [
            include_str!("../capabilities/main.json"),
            include_str!("../capabilities/overlay.json"),
            include_str!("../capabilities/hint.json"),
            include_str!("../capabilities/map.json"),
        ];
        let handlers = include_str!("lib.rs")
            .split_once("generate_handler![")
            .and_then(|(_, rest)| rest.split_once(']'))
            .unwrap()
            .0;
        let commands: Vec<&str> = handlers
            .split(',')
            .filter_map(|line| line.trim().strip_prefix("commands::"))
            .collect();
        assert!(commands.len() > 50);
        let refused: Vec<&str> = commands
            .into_iter()
            .filter(|name| {
                let permission = format!("\"allow-{}\"", name.replace('_', "-"));
                !manifest.contains(&format!("\"{name}\""))
                    || !capabilities.iter().any(|c| c.contains(&permission))
            })
            .collect();
        assert_eq!(refused, Vec::<&str>::new());
    }
}
