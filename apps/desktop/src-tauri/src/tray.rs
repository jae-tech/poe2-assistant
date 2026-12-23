//! The tray icon. The app stays there when its window is closed.

use crate::update::{self, After, UpdateStatus, UpdateView, Updates};
use crate::{overlay, show_main};
use tauri::menu::{MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

/// The menu entry whose text follows the state of the update.
struct UpdateEntry(MenuItem<Wry>);

/// The entry's text, and whether it can be clicked.
fn entry(view: &UpdateView) -> (String, bool) {
    let version = view.version.as_deref().unwrap_or("새 버전");
    match view.status {
        UpdateStatus::Unknown => ("업데이트 확인".to_owned(), true),
        UpdateStatus::Latest => ("업데이트 확인 (최신 버전입니다)".to_owned(), true),
        UpdateStatus::Checking => ("업데이트 확인 중".to_owned(), false),
        UpdateStatus::Downloading => (format!("{version} 다운로드 중"), false),
        UpdateStatus::Ready => (format!("지금 {version} 설치하고 다시 시작"), true),
        UpdateStatus::Failed => ("업데이트 실패, 다시 시도".to_owned(), true),
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", "열기").build(app)?;
    let (text, _) = entry(&UpdateView::default());
    let update = MenuItemBuilder::with_id("update", text).build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "종료").build(app)?;
    let menu = MenuBuilder::new(app)
        .items(&[&open, &update])
        .separator()
        .item(&quit)
        .build()?;
    app.manage(UpdateEntry(update));
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("POE2 Companion")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "update" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if app.state::<Updates>().view().status == UpdateStatus::Ready {
                        let _ = update::install(&app, After::Window).await;
                    } else {
                        update::check(&app).await;
                    }
                });
            }
            "quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Quitting is a good moment to install what is ready.
fn quit_app(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = overlay::hide(&app).await;
        if app.state::<Updates>().view().automatic {
            let _ = update::install(&app, After::Quit).await;
        }
        app.exit(0);
    });
}

pub fn refresh(app: &AppHandle) {
    let (text, enabled) = entry(&app.state::<Updates>().view());
    let item = &app.state::<UpdateEntry>().0;
    let _ = item.set_text(text);
    let _ = item.set_enabled(enabled);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_names_the_version_that_is_ready() {
        let view = UpdateView {
            status: UpdateStatus::Ready,
            version: Some("0.4.0".to_owned()),
            ..UpdateView::default()
        };
        assert_eq!(
            entry(&view),
            ("지금 0.4.0 설치하고 다시 시작".to_owned(), true)
        );
    }

    #[test]
    fn nothing_can_be_clicked_while_it_works() {
        for status in [UpdateStatus::Checking, UpdateStatus::Downloading] {
            let view = UpdateView {
                status,
                ..UpdateView::default()
            };
            assert!(!entry(&view).1);
        }
    }
}
