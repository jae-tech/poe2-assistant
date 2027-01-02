//! The windows that show Kakao's official pages. They are in no capability
//! file, so those pages can call nothing in the app. Their browser data lives
//! in its own folder; the app never reads cookies, forms or tokens.

use crate::account::{self, Account};
use crate::fit;
use crate::game::Game;
use crate::start::{self, HOME};
use crate::stash::Stash;
use crate::trade::{self, Trade};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tokio::sync::Mutex;
use ts_rs::TS;

pub const LABEL: &str = "portal";
/// Shows the character page of the account, apart from a game start.
pub const ACCOUNT: &str = "portal-account";
/// Reads the player's own listings on the trade site, out of sight.
pub const STASH: &str = "portal-stash";
/// Shows the trade site over the game.
pub const TRADE: &str = "trade";
/// Shows the trade site as a part of the app's main window.
pub const INSIDE: &str = "inside-trade";
/// Tells the main window that the page inside it is at another address.
const INSIDE_MOVED: &str = "trade-page-changed";
const FOLDER: &str = "portal";
/// Less on a small screen.
const WIDTH: f64 = 1360.0;
const HEIGHT: f64 = 940.0;

fn url(text: &str) -> Url {
    text.parse().expect("a fixed address")
}

fn is_ours(label: &str) -> bool {
    label.starts_with(LABEL)
}

/// What a window is for. Popups are for the same as the window that opens
/// them, except that the character page has none of its own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    Start,
    Account,
    Stash,
    Trade,
    Inside,
}

impl For {
    fn title(self) -> &'static str {
        match self {
            Self::Start => "게임 시작",
            Self::Account => "내 캐릭터",
            Self::Stash => "내 창고",
            Self::Trade | Self::Inside => "거래소",
        }
    }
}

fn builder<'a>(
    app: &'a AppHandle,
    label: &str,
    purpose: For,
    address: Url,
) -> tauri::Result<WebviewWindowBuilder<'a, tauri::Wry, AppHandle>> {
    let folder = app.path().app_local_data_dir()?.join(FOLDER);
    let (on_navigation, on_popup) = (app.clone(), app.clone());
    let opener = label.to_owned();
    let title = purpose.title();
    let mut new = WebviewWindowBuilder::new(app, label, WebviewUrl::External(address));
    if matches!(purpose, For::Trade | For::Inside) {
        new = new.initialization_script(trade::keep_listings());
    }
    Ok(new
        .title(title)
        // Kakao's security center is 1220 wide whatever the window is.
        .inner_size(WIDTH, HEIGHT)
        .prevent_overflow_with_margin(LogicalSize::new(16.0, 16.0))
        .zoom_hotkeys_enabled(true)
        .visible(false)
        .data_directory(folder)
        // Behind the game nobody would see it.
        .always_on_top(purpose == For::Trade)
        .on_navigation(move |to| {
            if !start::allowed(to) {
                blocked(&on_navigation, purpose, to);
                return false;
            }
            let Some(link) = start::starter_link(to) else {
                return true;
            };
            if purpose != For::Start {
                return false;
            }
            // The page must not open it too, unless Windows refuses.
            !(on_navigation.state::<Game>().starter_called(&on_navigation)
                && open::that_detached(link).is_ok())
        })
        // Popups become windows of the app, so that the same rules hold.
        .on_new_window(move |to, features| {
            static NEXT: AtomicU32 = AtomicU32::new(1);
            if !start::allowed(&to) {
                blocked(&on_popup, purpose, &to);
                return NewWindowResponse::Deny;
            }
            // Listings and searches stay inside the app. Other popups,
            // such as a sign-in, may have to answer the page behind them.
            if purpose == For::Inside
                && trade::on_trade_site(&to)
                && let Some(page) = on_popup.get_webview_window(INSIDE)
                && page.navigate(to.clone()).is_ok()
            {
                return NewWindowResponse::Deny;
            }
            let (kind, purpose) = match purpose {
                For::Trade => (TRADE, For::Trade),
                For::Inside => (INSIDE, For::Inside),
                _ => (LABEL, For::Start),
            };
            let label = format!("{kind}-{}", NEXT.fetch_add(1, Ordering::Relaxed));
            let window = builder(&on_popup, &label, purpose, url("about:blank")).and_then(|b| {
                // The size a page asks for can cut off its buttons.
                b.window_features(features)
                    .inner_size(WIDTH, HEIGHT)
                    .center()
                    .build()
            });
            match window {
                Ok(window) => {
                    fit::watch(window.clone());
                    // A popup of a page the player is using is for them.
                    if on_popup
                        .get_webview_window(&opener)
                        .is_some_and(|w| w.is_visible().unwrap_or(false))
                    {
                        let _ = window.show();
                    }
                    NewWindowResponse::Create { window }
                }
                Err(_) => NewWindowResponse::Deny,
            }
        })
        .on_page_load(move |window, page| {
            if page.event() != PageLoadEvent::Finished {
                return;
            }
            let at = page.url();
            // There is no address bar, so the title says where this is.
            if let Some(host) = at.host_str() {
                let _ = window.set_title(&format!("{title}: {host}"));
            }
            let app = window.app_handle();
            let script = match purpose {
                For::Account => app.state::<Account>().loaded(at),
                // `Stash` asks this page itself, again and again.
                For::Stash => None,
                For::Start => app.state::<Game>().loaded(app, window.label(), at),
                For::Trade | For::Inside => {
                    let main = if purpose == For::Trade { TRADE } else { INSIDE };
                    if let Some(search) = app.state::<Trade>().loaded(main, at)
                        && let Some(w) = app.get_webview_window(main)
                    {
                        let _ = w.navigate(search);
                    }
                    if window.label() == INSIDE {
                        let _ = app.emit_to("main", INSIDE_MOVED, ());
                    }
                    None
                }
            };
            if let Some(script) = script {
                let _ = window.eval(script);
            }
        }))
}

/// The window that shows the trade site, unless it is somewhere else, such as
/// at the sign-in, where nothing is read.
pub fn trade_page(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    let window = app.get_webview_window(label)?;
    let there = window.url().is_ok_and(|at| trade::on_trade_site(&at));
    there.then_some(window)
}

fn blocked(app: &AppHandle, purpose: For, to: &Url) {
    let place = to.host_str().unwrap_or(to.scheme());
    match purpose {
        For::Account => app.state::<Account>().blocked(app, place),
        For::Stash => app.state::<Stash>().blocked(app, place),
        For::Start => app.state::<Game>().blocked(app, place),
        // The page stays where it is, and nothing waits for it.
        For::Trade | For::Inside => {}
    }
}

pub fn account_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(ACCOUNT)
}

/// Opens the account's character page out of sight.
pub fn open_account(app: &AppHandle) -> tauri::Result<()> {
    close_account(app);
    let window = builder(app, ACCOUNT, For::Account, url(account::PAGE))?
        .center()
        .build()?;
    fit::watch(window);
    Ok(())
}

pub fn close_account(app: &AppHandle) {
    if let Some(window) = account_window(app) {
        let _ = window.destroy();
    }
}

pub fn stash_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(STASH)
}

/// Opens the trade site out of sight to read the player's own listings.
pub fn open_stash(app: &AppHandle, address: Url) -> tauri::Result<()> {
    close_stash(app);
    let window = builder(app, STASH, For::Stash, address)?.center().build()?;
    fit::watch(window);
    Ok(())
}

pub fn close_stash(app: &AppHandle) {
    if let Some(window) = stash_window(app) {
        let _ = window.destroy();
    }
}

/// The main window, made on first use. Closing it only hides it, because a
/// sign-in without "stay signed in" ends with the browser.
fn main_window(app: &AppHandle, address: Url) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.navigate(address)?;
        return Ok(window);
    }
    let window = builder(app, LABEL, For::Start, address)?.center().build()?;
    fit::watch(window.clone());
    hide_when_closed(&window);
    Ok(window)
}

fn hide_when_closed(window: &WebviewWindow) {
    let hidden = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = hidden.hide();
        }
    });
}

/// Beside the overlay's usual place, as large as the screen allows.
fn trade_size(screen: LogicalSize<f64>) -> LogicalSize<f64> {
    const OVERLAY: f64 = 380.0;
    LogicalSize::new(
        (screen.width - OVERLAY - 4.0 * TRADE_MARGIN).clamp(720.0, 1240.0),
        (screen.height - 8.0 * TRADE_MARGIN).clamp(480.0, 1000.0),
    )
}

const TRADE_MARGIN: f64 = 24.0;

/// Shows an address of the trade site over the game. Like the overlay it does
/// not take the keyboard from the game until it is clicked.
pub fn show_trade(app: &AppHandle, address: Url) -> tauri::Result<()> {
    let window = match app.get_webview_window(TRADE) {
        Some(window) => {
            window.navigate(address)?;
            window
        }
        None => {
            let mut new = builder(app, TRADE, For::Trade, address)?
                .skip_taskbar(true)
                .focused(false)
                .focusable(false);
            if let Some(m) = app.primary_monitor()? {
                let scale = m.scale_factor();
                let size = trade_size(m.size().to_logical(scale));
                let corner = m.position().to_logical::<f64>(scale);
                new = new
                    .inner_size(size.width, size.height)
                    .position(corner.x + TRADE_MARGIN, corner.y + 3.0 * TRADE_MARGIN);
            }
            let window = new.build()?;
            fit::watch(window.clone());
            hide_when_closed(&window);
            window
        }
    };
    if !window.is_visible()? {
        window.set_focusable(false)?;
        window.show()?;
        window.set_focusable(true)?;
    }
    Ok(())
}

pub fn hide_trade(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label == TRADE {
            let _ = window.hide();
        } else if label.starts_with(TRADE) {
            let _ = window.close();
        }
    }
}

/// Where the main window leaves room for the trade site, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[ts(export)]
pub struct Room {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `None` while the main window shows something else. Held while the page is
/// moved, so that a late move cannot put it over another screen.
#[derive(Default)]
pub struct Inside(Mutex<Option<Room>>);

/// Gives the page this room, or puts it away. It keeps running out of sight,
/// so that a search is still there afterwards.
pub async fn place_inside(app: &AppHandle, room: Option<Room>) -> tauri::Result<()> {
    let inside = app.state::<Inside>();
    let mut now = inside.0.lock().await;
    *now = room;
    arrange(app, room)
}

fn arrange(app: &AppHandle, room: Option<Room>) -> tauri::Result<()> {
    let (Some(page), Some(main)) = (
        app.get_webview_window(INSIDE),
        app.get_webview_window("main"),
    ) else {
        return Ok(());
    };
    let Some(room) = room else {
        return page.hide();
    };
    // The page may still have the scale of the screen it was made on.
    let scale = main.scale_factor()?;
    let size = LogicalSize::new(room.width, room.height).to_physical::<u32>(scale);
    page.set_position(LogicalPosition::new(room.x, room.y).to_physical::<i32>(scale))?;
    page.set_size(size)?;
    if size.width == 0 || size.height == 0 {
        return page.hide();
    }
    page.show()
}

/// Windows puts a new child behind the others, here behind the app's own page.
#[cfg(windows)]
fn raise(page: &WebviewWindow) -> tauri::Result<()> {
    use winsafe::{HWND, HwndPlace, POINT, SIZE, co};
    let wanted = page.hwnd()?.0;
    HWND::GetDesktopWindow().EnumChildWindows(|window| {
        if window.ptr() != wanted {
            return true;
        }
        let flags = co::SWP::NOMOVE | co::SWP::NOSIZE | co::SWP::NOACTIVATE;
        let top = HwndPlace::Place(co::HWND_PLACE::TOP);
        if let Err(e) = window.SetWindowPos(top, POINT::default(), SIZE::default(), flags) {
            crate::report::note(&format!("trade page: {e}"));
        }
        false
    });
    Ok(())
}

/// Opens an address of the trade site inside the main window. It is seen once
/// that window has room for it.
pub async fn open_inside(app: &AppHandle, address: Url) -> tauri::Result<()> {
    let inside = app.state::<Inside>();
    let room = inside.0.lock().await;
    if let Some(page) = app.get_webview_window(INSIDE) {
        page.navigate(address)?;
    } else if let Some(main) = app.get_webview_window("main") {
        let new = builder(app, INSIDE, For::Inside, address)?
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .focused(false);
        // A real child moves, hides and minimizes with the main window.
        #[cfg(windows)]
        let new = new.parent_raw(main.hwnd()?);
        #[cfg(not(windows))]
        let new = new.parent(&main)?;
        let page = new.build()?;
        #[cfg(windows)]
        raise(&page)?;
        fit::watch(page);
    }
    arrange(app, *room)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PageStep {
    Back,
    Reload,
}

pub fn step_inside(app: &AppHandle, step: PageStep) -> tauri::Result<()> {
    match (app.get_webview_window(INSIDE), step) {
        (Some(page), PageStep::Back) => page.eval("history.back()"),
        (Some(page), PageStep::Reload) => page.reload(),
        (None, _) => Ok(()),
    }
}

/// The site the page is on, which the player should see before signing in.
/// `None` when there is no page, and empty before a new one is anywhere.
pub fn inside_host(app: &AppHandle) -> Option<String> {
    let page = app.get_webview_window(INSIDE)?;
    let host = page
        .url()
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned));
    Some(host.unwrap_or_default())
}

pub fn show(app: &AppHandle, label: &str) {
    let window = app
        .get_webview_window(label)
        .or_else(|| app.get_webview_window(LABEL));
    if let Some(w) = window {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Hides the main window, which keeps the sign-in, and closes the popups.
pub fn put_away(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label == LABEL {
            let _ = window.hide();
        } else if is_ours(&label) && label != ACCOUNT && label != STASH {
            let _ = window.close();
        }
    }
}

/// Opens the official page out of sight. `Game` presses its buttons.
pub fn begin(app: &AppHandle) -> tauri::Result<()> {
    put_away(app);
    main_window(app, url(HOME)).map(drop)
}

/// Leaves the page, which also ends a script that still looks for a button.
pub fn leave(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.navigate(url("about:blank"));
    }
    put_away(app);
}

/// Opens the official page for the player, to sign in ahead of time.
pub fn sign_in(app: &AppHandle) -> tauri::Result<()> {
    main_window(app, url(HOME))?;
    show(app, LABEL);
    Ok(())
}

/// Forgets the sign-in and everything else these pages stored.
pub fn sign_out(app: &AppHandle) -> tauri::Result<()> {
    let window = main_window(app, url("about:blank"))?;
    put_away(app);
    hide_trade(app);
    for label in [TRADE, INSIDE] {
        if let Some(trade) = app.get_webview_window(label) {
            let _ = trade.destroy();
        }
    }
    window.clear_all_browsing_data()
}
