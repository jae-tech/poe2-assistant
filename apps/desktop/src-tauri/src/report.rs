//! What the player pastes into a chat when the app does something wrong: a
//! picture of the window and what failed since the app started. Failures are
//! kept in memory only, and nothing is sent anywhere.

use base64::{Engine, engine::general_purpose::STANDARD};
use capture::Area;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Window;
use ts_rs::TS;

/// Something that failed, and how often in a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Problem {
    /// The last time, in milliseconds since 1970.
    #[ts(type = "number")]
    pub at: u64,
    pub text: String,
    pub times: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Report {
    /// The window as it is on the screen, as a `data:` address.
    pub picture: Option<String>,
    /// Why there is no picture.
    pub error: Option<String>,
    /// The latest first.
    pub problems: Vec<Problem>,
}

const KEPT: usize = 20;
const LONGEST: usize = 400;

static PROBLEMS: Mutex<Problems> = Mutex::new(Problems(VecDeque::new()));

struct Problems(VecDeque<Problem>);

impl Problems {
    fn add(&mut self, text: &str, at: u64) {
        let text: String = text.chars().take(LONGEST).collect();
        // Screens ask again and again, so one failure can come many times.
        let before = self.0.iter().position(|p| p.text == text);
        let times = before
            .and_then(|i| self.0.remove(i))
            .map_or(1, |p| p.times.saturating_add(1));
        self.0.push_front(Problem { at, text, times });
        self.0.truncate(KEPT);
    }
}

/// Remembers a failure for the next report.
pub fn note(text: &str) {
    eprintln!("{text}");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    // A panic can be what is noted, so a poisoned lock is no reason for another.
    PROBLEMS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .add(text, now);
}

pub fn note_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        note(&info.to_string());
        usual(info);
    }));
}

/// Takes one picture of the part of the screen where `window` is.
pub async fn take(window: &Window) -> Report {
    let picture = picture(window).await;
    let problems = PROBLEMS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .0
        .iter()
        .cloned()
        .collect();
    let (picture, error) = match picture {
        Ok(png) => (
            Some(format!("data:image/png;base64,{}", STANDARD.encode(png))),
            None,
        ),
        Err(e) => (None, Some(e)),
    };
    Report {
        picture,
        error,
        problems,
    }
}

async fn picture(window: &Window) -> Result<Vec<u8>, String> {
    // Without the invisible border that Windows counts to the outer size.
    let at = window.inner_position().map_err(|e| e.to_string())?;
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let area = Area {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    };
    tauri::async_runtime::spawn_blocking(move || capture::picture(area))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_problem_comes_first_and_a_repeated_one_counts_up() {
        let mut problems = Problems(VecDeque::new());
        problems.add("a", 1);
        problems.add("b", 2);
        problems.add("a", 3);
        let got: Vec<_> = problems
            .0
            .iter()
            .map(|p| (p.text.as_str(), p.at, p.times))
            .collect();
        assert_eq!(got, [("a", 3, 2), ("b", 2, 1)]);
    }

    #[test]
    fn old_and_long_problems_are_cut() {
        let mut problems = Problems(VecDeque::new());
        for i in 0..KEPT + 5 {
            problems.add(&format!("{i}{}", "가".repeat(LONGEST)), i as u64);
        }
        assert_eq!(problems.0.len(), KEPT);
        assert_eq!(problems.0[0].at, KEPT as u64 + 4);
        assert_eq!(problems.0[0].text.chars().count(), LONGEST);
    }
}
