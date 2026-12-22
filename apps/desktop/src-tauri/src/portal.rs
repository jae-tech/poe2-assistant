//! The windows that show Kakao's official pages. They are in no capability
//! file, so those pages can call nothing in the app. Their browser data lives
//! in its own folder; the app never reads cookies, forms or tokens.

use crate::fit;
use crate::game::Game;
use crate::start::{self, HOME};
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, LogicalSize, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

pub const LABEL: &str = "portal";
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

fn builder<'a>(
    app: &'a AppHandle,
    label: &str,
    address: Url,
) -> tauri::Result<WebviewWindowBuilder<'a, tauri::Wry, AppHandle>> {
    let folder = app.path().app_local_data_dir()?.join(FOLDER);
    let (on_navigation, on_popup) = (app.clone(), app.clone());
    Ok(
        WebviewWindowBuilder::new(app, label, WebviewUrl::External(address))
            .title("게임 시작")
            // Kakao's security center is 1220 wide whatever the window is.
            .inner_size(WIDTH, HEIGHT)
            .prevent_overflow_with_margin(LogicalSize::new(16.0, 16.0))
            .center()
            .zoom_hotkeys_enabled(true)
            .visible(false)
            .data_directory(folder)
            .on_navigation(move |to| {
                if !start::allowed(to) {
                    on_navigation.state::<Game>().blocked(&on_navigation, to);
                    return false;
                }
                let Some(link) = start::starter_link(to) else {
                    return true;
                };
                // The page must not open it too, unless Windows refuses.
                !(on_navigation.state::<Game>().starter_called(&on_navigation)
                    && open::that_detached(link).is_ok())
            })
            // Popups become windows of the app, so that the same rules hold.
            .on_new_window(move |to, features| {
                static NEXT: AtomicU32 = AtomicU32::new(1);
                if !start::allowed(&to) {
                    on_popup.state::<Game>().blocked(&on_popup, &to);
                    return NewWindowResponse::Deny;
                }
                let label = format!("{LABEL}-{}", NEXT.fetch_add(1, Ordering::Relaxed));
                let window = builder(&on_popup, &label, url("about:blank")).and_then(|b| {
                    // The size a page asks for can cut off its buttons.
                    b.window_features(features)
                        .inner_size(WIDTH, HEIGHT)
                        .build()
                });
                match window {
                    Ok(window) => {
                        fit::watch(window.clone());
                        // A popup of a page the player is using is for them.
                        if on_popup
                            .get_webview_window(LABEL)
                            .is_some_and(|w| w.is_visible().unwrap_or(false))
                        {
                            let _ = window.show();
                        }
                        NewWindowResponse::Create { window }
                    }
                    Err(_) => NewWindowResponse::Deny,
                }
            })
            .on_page_load(|window, page| {
                if page.event() != PageLoadEvent::Finished {
                    return;
                }
                let at = page.url();
                // There is no address bar, so the title says where this is.
                if let Some(host) = at.host_str() {
                    let _ = window.set_title(&format!("게임 시작: {host}"));
                }
                let app = window.app_handle();
                let script = app.state::<Game>().loaded(app, window.label(), at);
                if let Some(script) = script {
                    let _ = window.eval(script);
                }
            }),
    )
}

/// The main window, made on first use. Closing it only hides it, because a
/// sign-in without "stay signed in" ends with the browser.
fn main_window(app: &AppHandle, address: Url) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.navigate(address)?;
        return Ok(window);
    }
    let window = builder(app, LABEL, address)?.build()?;
    fit::watch(window.clone());
    let hidden = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = hidden.hide();
        }
    });
    Ok(window)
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
        } else if is_ours(&label) {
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
    window.clear_all_browsing_data()
}
