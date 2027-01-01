//! Finds the ways that are still open on the game's map, from one picture of
//! the screen.
//!
//! The game draws the map over the scene as thin lines: lavender where there is
//! a wall, and light blue where the explored part ends but the area goes on.
//! Only those two colours are looked for, so nothing is known here that the
//! player does not see. See `docs/adr/0026`.

mod guide;
mod lines;

pub use guide::Guide;

/// A picture of the whole monitor, four bytes a pixel: red, green, blue and
/// one that is not used.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
}

/// An edge where the area goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    /// The middle of it, as shares of the picture's width and height.
    pub x: f64,
    pub y: f64,
    /// From end to end, as a share of the picture's height.
    pub length: f64,
}

/// The ways that are open, or `None` while the map is not over the scene or
/// a window of the game lies over it.
pub fn read(picture: Picture) -> Option<Vec<Opening>> {
    let small = lines::Small::of(picture)?;
    if small.has_window() {
        return None;
    }
    let walls = lines::walls(&small)?;
    Some(lines::openings(&small, &walls))
}
