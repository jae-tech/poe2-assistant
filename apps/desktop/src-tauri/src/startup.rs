//! Starting together with Windows.
//!
//! Windows keeps the choice, so that its own list of startup apps and the
//! settings here always agree.

/// Tells a start by Windows from one by the player.
const IN_TRAY: &str = "--in-tray";

/// Whether Windows started this app, which then stays in the tray.
pub fn by_windows() -> bool {
    std::env::args().any(|arg| arg == IN_TRAY)
}

#[cfg(windows)]
pub use windows_only::{enabled, set};

#[cfg(not(windows))]
pub fn enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set(_: bool) -> Result<(), String> {
    Err("Windows에서만 사용할 수 있습니다.".to_owned())
}

#[cfg(windows)]
mod windows_only {
    use super::IN_TRAY;
    use windows_registry::CURRENT_USER;

    /// The uninstaller removes the value with this name.
    const NAME: &str = "POE2 Companion";
    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    /// Where Windows notes what was turned off in its list of startup apps.
    const APPROVED: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

    pub fn enabled() -> bool {
        let listed = CURRENT_USER
            .open(RUN)
            .and_then(|key| key.get_string(NAME))
            .is_ok();
        listed && !turned_off_in_windows()
    }

    /// An odd first byte means off. Without a note it is on.
    fn turned_off_in_windows() -> bool {
        CURRENT_USER
            .open(APPROVED)
            .and_then(|key| key.get_value(NAME))
            .is_ok_and(|note| note.first().is_some_and(|flag| flag % 2 == 1))
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        write(enabled).map_err(|e| format!("자동 실행 설정을 바꾸지 못했습니다. ({e})"))
    }

    fn write(enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
        let run = CURRENT_USER.create(RUN)?;
        if enabled {
            let app = std::env::current_exe()?;
            run.set_string(NAME, format!("\"{}\" {IN_TRAY}", app.display()))?;
        } else if run.get_string(NAME).is_ok() {
            run.remove_value(NAME)?;
        }
        let approved = CURRENT_USER.create(APPROVED)?;
        if approved.get_value(NAME).is_ok() {
            approved.remove_value(NAME)?;
        }
        Ok(())
    }
}
