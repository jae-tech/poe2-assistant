//! Reads the text on the screen once, when the player presses the key for it,
//! takes a picture of the app's own window when the player asks for one, or gives
//! the map guide its pictures while the player has that switched on.
//!
//! The pictures stay in memory. The recognition is the one built into Windows,
//! so nothing leaves the PC.

#[cfg(windows)]
mod windows;

use domain::ScreenLine;

/// A part of the desktop in pixels.
#[derive(Debug, Clone, Copy)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("화면 캡처는 Windows에서만 사용할 수 있습니다.")]
    NotWindows,
    #[error(
        "Windows에 한국어 글자 인식이 설치되어 있지 않습니다. Windows 설정 > 시간 및 언어 > 언어 및 지역에서 한국어를 추가해 주세요."
    )]
    NoKorean,
    #[error("화면을 캡처하지 못했습니다. ({0})")]
    Screen(String),
    #[error("화면의 글자를 읽지 못했습니다. ({0})")]
    Text(String),
}

/// One picture of the monitor at `point`, turned into text. Whatever lies in
/// `hidden`, such as the app's own overlay, is not read.
#[cfg(windows)]
pub fn read_screen(
    point: (i32, i32),
    hidden: Option<Area>,
) -> Result<Vec<ScreenLine>, CaptureError> {
    windows::read_screen(point, hidden)
}

#[cfg(not(windows))]
pub fn read_screen(
    _point: (i32, i32),
    _hidden: Option<Area>,
) -> Result<Vec<ScreenLine>, CaptureError> {
    Err(CaptureError::NotWindows)
}

/// A monitor as it is right now, four bytes a pixel: red, green, blue, alpha.
pub struct Screen {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// Where the monitor is on the desktop.
    pub area: Area,
}

/// One picture of the monitor at `point`, with `hidden` blacked out.
#[cfg(windows)]
pub fn screen(point: (i32, i32), hidden: Option<Area>) -> Result<Screen, CaptureError> {
    windows::screen(point, hidden)
}

#[cfg(not(windows))]
pub fn screen(_point: (i32, i32), _hidden: Option<Area>) -> Result<Screen, CaptureError> {
    Err(CaptureError::NotWindows)
}

/// One picture of `area`, as a PNG. What lies on another monitor than its
/// middle is cut off.
#[cfg(windows)]
pub fn picture(area: Area) -> Result<Vec<u8>, CaptureError> {
    windows::picture(area)
}

#[cfg(not(windows))]
pub fn picture(_area: Area) -> Result<Vec<u8>, CaptureError> {
    Err(CaptureError::NotWindows)
}
