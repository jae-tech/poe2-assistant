//! Windows notifications.
//!
//! They make no sound and never take the focus. While a game fills the
//! screen, Windows by default keeps them for later in its notification list.

#[cfg(windows)]
pub use windows_only::{prepare, update_ready};

#[cfg(not(windows))]
pub fn prepare(_: &tauri::AppHandle) {}

#[cfg(not(windows))]
pub fn update_ready(_: &tauri::AppHandle, _: &str) {}

#[cfg(windows)]
mod windows_only {
    use crate::show_main;
    use crate::update::{self, After};
    use tauri::{AppHandle, Manager};
    use tauri_winrt_notification::Toast;
    use windows::UI::Notifications::ToastNotificationManager;
    use windows::core::HSTRING;

    const INSTALL: &str = "install";

    /// Windows shows notifications only for an app whose name it knows. Also
    /// removes those of an earlier run, which nothing answers any more.
    pub fn prepare(app: &AppHandle) {
        let id = &app.config().identifier;
        if let Err(e) = register(app, id) {
            crate::report::note(&format!("notice: {e}"));
        }
        let _ = ToastNotificationManager::History()
            .and_then(|history| history.ClearWithId(&HSTRING::from(id)));
    }

    fn register(app: &AppHandle, id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let icon = app.path().app_data_dir()?.join("notification.png");
        std::fs::write(&icon, include_bytes!("../icons/128x128.png"))?;
        let key = windows_registry::CURRENT_USER
            .create(format!("Software\\Classes\\AppUserModelId\\{id}"))?;
        key.set_string("DisplayName", "POE2 Companion")?;
        key.set_string("IconUri", icon.to_string_lossy())?;
        Ok(())
    }

    pub fn update_ready(app: &AppHandle, version: &str) {
        let handle = app.clone();
        let shown = Toast::new(&app.config().identifier)
            .title("새 버전이 준비되었습니다")
            .text1(&format!("{version} 버전을 설치할 수 있습니다."))
            .add_button("설치하고 다시 시작", INSTALL)
            .sound(None)
            .on_activated(move |action| {
                let app = handle.clone();
                if action.as_deref() == Some(INSTALL) {
                    tauri::async_runtime::spawn(async move {
                        if update::install(&app, After::Window).await.is_err() {
                            show_main(&app);
                        }
                    });
                } else {
                    show_main(&app);
                }
                Ok(())
            })
            .show();
        if let Err(e) = shown {
            crate::report::note(&format!("notice: {e}"));
        }
    }
}
