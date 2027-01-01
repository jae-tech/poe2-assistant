//! Maps drawn here the way the game draws them, over scenes made up here too:
//! the game's own pictures do not belong in this repository.

use map_reader::{Opening, Picture, read};

const WALL: [f64; 3] = [88.0, 87.0, 124.0];
const OPEN: [f64; 3] = [18.0, 88.0, 124.0];
const GHOST: [f64; 3] = [50.0, 75.0, 170.0];
const PORTAL: [f64; 3] = [90.0, 120.0, 255.0];

struct Screen {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl Screen {
    /// Uneven ground in `colour`, from a simple repeatable noise.
    fn new(width: usize, height: usize, colour: [f64; 3]) -> Self {
        let mut seed = 7u32;
        let mut rgba = Vec::with_capacity(width * height * 4);
        for _ in 0..width * height {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let light = 0.7 + f64::from(seed >> 24) / 255.0 * 0.6;
            rgba.extend(colour.map(|c| (c * light).min(255.0) as u8));
            rgba.push(255);
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    /// Places are shares of the height, so that all sizes show the same map.
    fn line(&mut self, colour: [f64; 3], points: &[(f64, f64)]) {
        let tall = self.height as f64;
        // The open edges glow, so they are wider.
        let thick = tall / 1440.0 * if colour == OPEN { 3.5 } else { 2.2 };
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|(x, y)| (x * tall, y * tall));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = dx.hypot(dy);
            let (low, high) = ((a.0.min(b.0) - 5.0), (a.0.max(b.0) + 5.0));
            for y in (a.1.min(b.1) - 5.0) as usize..=(a.1.max(b.1) + 5.0) as usize {
                for x in low as usize..=high as usize {
                    let (px, py) = (x as f64 - a.0, y as f64 - a.1);
                    let along = ((px * dx + py * dy) / length).clamp(0.0, length);
                    let away = (px - along * dx / length).hypot(py - along * dy / length);
                    let cover = (1.0 - (away - thick).max(0.0)).clamp(0.0, 1.0) * 0.95;
                    let pixel = &mut self.rgba[(y * self.width + x) * 4..][..3];
                    for (p, c) in pixel.iter_mut().zip(colour) {
                        *p = (f64::from(*p) * (1.0 - cover) + c * cover) as u8;
                    }
                }
            }
        }
    }

    fn read(&self) -> Option<Vec<Opening>> {
        read(Picture {
            width: self.width,
            height: self.height,
            rgba: &self.rgba,
        })
    }
}

const SIZES: [(usize, usize); 4] = [(1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160)];
const DARK: [f64; 3] = [22.0, 20.0, 18.0];
const SAND: [f64; 3] = [120.0, 98.0, 70.0];
const SNOW: [f64; 3] = [150.0, 155.0, 165.0];

/// A hall with one way out at the upper right and one at the lower left.
fn hall(screen: &mut Screen) {
    screen.line(WALL, &[(0.60, 0.45), (0.85, 0.28), (0.95, 0.30)]);
    screen.line(OPEN, &[(0.95, 0.30), (1.01, 0.34), (1.03, 0.40)]);
    screen.line(WALL, &[(1.03, 0.40), (0.95, 0.52), (0.75, 0.66)]);
    screen.line(OPEN, &[(0.75, 0.66), (0.62, 0.58)]);
    screen.line(WALL, &[(0.62, 0.58), (0.60, 0.45)]);
}

#[test]
fn both_ways_are_found_on_every_screen_and_ground() {
    for (width, height) in SIZES {
        for ground in [DARK, SAND, SNOW] {
            let mut screen = Screen::new(width, height, ground);
            hall(&mut screen);
            let what = format!("{width}x{height} on {ground:?}");
            let mut found = screen.read().unwrap_or_else(|| panic!("no map: {what}"));
            found.sort_by(|a, b| a.y.total_cmp(&b.y));
            let wide = width as f64 / height as f64;
            let places: Vec<_> = found.iter().map(|o| (o.x * wide, o.y)).collect();
            assert_eq!(places.len(), 2, "{what}: {places:?}");
            for ((x, y), (ex, ey)) in places.iter().zip([(1.00, 0.34), (0.685, 0.62)]) {
                assert!((x - ex).hypot(y - ey) < 0.03, "{what}: {places:?}");
            }
        }
    }
}

#[test]
fn a_hall_without_a_way_out_is_a_map_with_nothing_open() {
    let mut screen = Screen::new(2560, 1440, SAND);
    screen.line(
        WALL,
        &[
            (0.60, 0.45),
            (0.85, 0.28),
            (1.03, 0.40),
            (0.75, 0.66),
            (0.60, 0.45),
        ],
    );
    assert_eq!(screen.read(), Some(Vec::new()));
}

#[test]
fn a_scene_without_the_map_is_none() {
    for ground in [DARK, SAND, SNOW] {
        assert_eq!(Screen::new(2560, 1440, ground).read(), None);
    }
    assert_eq!(Screen::new(64, 64, SAND).read(), None);
}

/// As short as the doors in the player's pictures of Grimhaven.
#[test]
fn a_door_is_found_and_a_ghost_on_a_wall_is_not() {
    for (width, height) in SIZES {
        let mut screen = Screen::new(width, height, DARK);
        screen.line(WALL, &[(0.60, 0.45), (0.80, 0.33)]);
        screen.line(OPEN, &[(0.80, 0.33), (0.827, 0.346)]);
        screen.line(
            WALL,
            &[(0.827, 0.346), (1.00, 0.45), (0.75, 0.66), (0.60, 0.45)],
        );
        screen.line(GHOST, &[(0.95, 0.55), (0.88, 0.51)]);
        let found = screen.read().unwrap();
        assert_eq!(found.len(), 1, "{width}x{height}: {found:?}");
        assert!((found[0].y - 0.338).abs() < 0.02);
    }
}

/// The bag moves the small map aside, and items have light blue trimming.
#[test]
fn an_open_window_hides_the_map() {
    for (width, height) in SIZES {
        let wide = width as f64 / height as f64;
        for x in [0.582, wide - 0.031] {
            let mut screen = Screen::new(width, height, [9.0, 8.0, 8.0]);
            hall(&mut screen);
            assert!(screen.read().is_some());
            for step in 0..6 {
                let y = 0.055 + f64::from(step) * 0.0032;
                screen.line([110.0, 15.0, 2.0], &[(x - 0.008, y), (x + 0.008, y)]);
            }
            assert_eq!(screen.read(), None, "{width}x{height} at {x}");
        }
    }
}

/// The passive tree has lines in the same light blue, but no walls.
#[test]
fn light_blue_lines_alone_are_no_map() {
    let mut screen = Screen::new(2560, 1440, DARK);
    screen.line(OPEN, &[(0.5, 0.2), (0.8, 0.5), (1.1, 0.45)]);
    assert_eq!(screen.read(), None);
}

#[test]
fn life_bars_and_portals_are_no_ways() {
    let mut screen = Screen::new(2560, 1440, SAND);
    hall(&mut screen);
    // Level, above the character.
    screen.line(OPEN, &[(0.85, 0.34), (0.93, 0.34)]);
    let ring: Vec<_> = (0..=12)
        .map(|i| f64::from(i) / 12.0 * std::f64::consts::TAU)
        .map(|a| (0.45 + 0.05 * a.cos(), 0.40 + 0.08 * a.sin()))
        .collect();
    for _ in 0..4 {
        screen.line(PORTAL, &ring);
    }
    assert_eq!(screen.read().unwrap().len(), 2);
}
