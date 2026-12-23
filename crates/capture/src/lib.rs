//! Reads the text on the screen once, when the player presses the key for it.
//!
//! The picture stays in memory and is gone when the text has been read. The
//! recognition is the one built into Windows, so nothing leaves the PC.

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
    #[error("화면 읽기는 Windows에서만 사용할 수 있습니다.")]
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
