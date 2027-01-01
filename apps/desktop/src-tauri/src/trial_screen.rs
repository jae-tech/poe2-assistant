//! From one press of the key to the trial's choices on the screen.

use crate::overlay;
use tauri::AppHandle;
use trial::Reading;
use trial::sekhema::Seen;

/// What one picture says about either trial.
#[derive(Debug, Default)]
pub struct Screen {
    pub choices: Vec<Reading>,
    pub sekhema: Seen,
}

/// Takes one picture of the monitor the mouse is on, which is where the game
/// shows the text of a choice or a room. The overlay names choices too and is left out.
pub async fn read(app: &AppHandle) -> Result<Screen, String> {
    let mouse = app.cursor_position().map_err(|e| e.to_string())?;
    let overlay = overlay::on_screen(app);
    let read = tauri::async_runtime::spawn_blocking(move || {
        capture::read_screen((mouse.x as i32, mouse.y as i32), overlay).map(|lines| Screen {
            choices: trial::read(&lines),
            sekhema: trial::sekhema::read(&lines),
        })
    });
    read.await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}
