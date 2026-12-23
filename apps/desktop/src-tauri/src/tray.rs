//! The tray icon. The app stays there when its window is closed.

use crate::update::{self, After, UpdateStatus, UpdateView, Updates};
use crate::{overlay, show_main};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, CheckMenuItemBuilder, MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

/// The menu entry whose text follows the state of the update.
struct UpdateEntry(MenuItem<Wry>);

/// The way back that always works, even when another program has the hotkey.
struct ClickThroughEntry(CheckMenuItem<Wry>);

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
    let through = CheckMenuItemBuilder::with_id("click-through", "오버레이 클릭 통과")
        .checked(false)
        .build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "종료").build(app)?;
    let menu = MenuBuilder::new(app)
        .items(&[&open, &update, &through])
        .separator()
        .item(&quit)
        .build()?;
    app.manage(UpdateEntry(update));
    app.manage(ClickThroughEntry(through));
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
            "click-through" => {
                let on = !app.state::<overlay::ClickThrough>().on();
                let _ = overlay::set_click_through(app, on);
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

pub fn show_click_through(app: &AppHandle, on: bool) {
    let _ = app.state::<ClickThroughEntry>().0.set_checked(on);
}

pub fn refresh(app: &AppHandle) {
    let view = app.state::<Updates>().view();
    let (text, enabled) = entry(&view);
    let item = &app.state::<UpdateEntry>().0;
    let _ = item.set_text(text);
    let _ = item.set_enabled(enabled);
    let (Some(tray), Some(icon)) = (app.tray_by_id("main"), app.default_window_icon()) else {
        return;
    };
    let ready = view.status == UpdateStatus::Ready;
    let _ = tray.set_icon(Some(if ready { marked(icon) } else { icon.clone() }));
    let _ = tray.set_tooltip(Some(tooltip(&view)));
}

fn tooltip(view: &UpdateView) -> String {
    match (view.status, &view.version) {
        (UpdateStatus::Ready, Some(version)) => {
            format!("POE2 Companion\n{version} 버전을 설치할 수 있습니다")
        }
        _ => "POE2 Companion".to_owned(),
    }
}

/// The icon with a dot in its lower right corner. Windows shows it at 16
/// pixels, so the dot takes almost half of the width.
fn marked(icon: &Image) -> Image<'static> {
    const DOT: [u8; 4] = [0xff, 0x5a, 0x3c, 0xff];
    const EDGE: [u8; 4] = [0x13, 0x10, 0x0d, 0xff];
    let (width, height) = (icon.width(), icon.height());
    let mut pixels = icon.rgba().to_vec();
    let outer = width as f32 * 0.25;
    let (x0, y0) = (width as f32 - outer, height as f32 - outer);
    for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let away = (x as f32 + 0.5 - x0).hypot(y as f32 + 0.5 - y0);
        if away <= outer * 0.75 {
            *pixel = DOT;
        } else if away <= outer {
            *pixel = EDGE;
        }
    }
    Image::new_owned(pixels, width, height)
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
    fn the_mark_covers_only_the_lower_right_corner() {
        let plain = Image::new_owned(vec![9; 32 * 32 * 4], 32, 32);
        let marked = marked(&plain);
        let pixel = |x: usize, y: usize| &marked.rgba()[(y * 32 + x) * 4..][..4];
        assert_eq!(pixel(24, 24), [0xff, 0x5a, 0x3c, 0xff]);
        assert_eq!(pixel(8, 8), [9; 4]);
        assert_eq!(pixel(24, 8), [9; 4]);
        assert_eq!(pixel(8, 24), [9; 4]);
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
