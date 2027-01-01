use crate::{Opening, Picture};

/// Where the windows along the left and the right of the screen have their red
/// button to close them: from the left or the right edge, and from the top.
const LEFT_BUTTON: f64 = 0.582;
const RIGHT_BUTTON: f64 = 0.031;
const BUTTON_TOP: f64 = 0.063;

/// Every picture is made about this tall first, so that the lines are equally
/// thick in all of them. They are about two pixels wide then.
const HEIGHT: usize = 720;
/// The neighbours a line has to stand out from, on both sides.
const BESIDE: isize = 6;
/// How much bluer than its neighbours a line is, in steps of 255. All colours
/// and lengths here come from the player's own pictures of the game.
const WALL_STANDS_OUT: f32 = 9.0;
const OPEN_STANDS_OUT: f32 = 11.0;
/// Portals and spells are blue too, but far brighter than the map, and so are
/// their fringes this close to them.
const GLARE: f32 = 205.0;
const FRINGE: usize = 14;
/// Pieces closer than this belong together: the scene interrupts the lines.
const GAP: usize = 5;
const SHORTEST_WALL: f64 = 40.0;
/// A door is this short, and the sign of a checkpoint a little shorter.
const SHORTEST_OPENING: f64 = 15.5;
/// So much wall, from end to end, has to be there for a map.
const WALLS: f64 = 150.0;
/// An opening runs from wall to wall, so one of its ends at least is this near
/// to one. The other can lie under a window of the game or off the screen.
const TO_WALL: isize = 12;
/// The map is drawn at a slant. What runs exactly along the screen, such as the
/// character's life bar or the edge of a panel, is no part of it.
const LEVEL: usize = 3;
/// The number of pixels for each one of length. Walls can go around in a
/// circle, so this holds for openings alone.
const THICKEST: f64 = 5.0;

pub struct Small {
    width: usize,
    height: usize,
    rgb: Vec<[f32; 3]>,
    glare: Vec<bool>,
}

impl Small {
    pub fn of(p: Picture) -> Option<Self> {
        let factor = ((p.height as f64 / HEIGHT as f64).round() as usize).max(1);
        let (width, height) = (p.width / factor, p.height / factor);
        if width < 320 || height < 240 || p.rgba.len() < p.width * p.height * 4 {
            return None;
        }
        let share = 1.0 / (factor * factor) as f32;
        let mut rgb = vec![[0.0; 3]; width * height];
        for y in 0..height * factor {
            let row = &p.rgba[y * p.width * 4..][..width * factor * 4];
            let out = &mut rgb[y / factor * width..][..width];
            for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                for (sum, value) in out[x / factor].iter_mut().zip(pixel) {
                    *sum += f32::from(*value) * share;
                }
            }
        }
        let mut glare = vec![false; rgb.len()];
        for (i, [r, _, b]) in rgb.iter().enumerate() {
            if *b > GLARE && b - r > 60.0 {
                let (x, y) = (i % width, i / width);
                for y in y.saturating_sub(FRINGE)..(y + FRINGE + 1).min(height) {
                    let row = &mut glare[y * width..][..width];
                    row[x.saturating_sub(FRINGE)..(x + FRINGE + 1).min(width)].fill(true);
                }
            }
        }
        Some(Self {
            width,
            height,
            rgb,
            glare,
        })
    }

    /// Where the game shows its flasks, buttons, effects, quests and the small
    /// map in the corner instead. The sizes follow the height, as in the game.
    fn is_covered(&self, x: usize, y: usize) -> bool {
        let share = |v: usize| v as f64 / self.height as f64;
        let (left, y) = (share(x), share(y));
        let right = share(self.width - 1 - x);
        let top = y < 0.09 && left < 0.36;
        let orbs = y > 0.77 && (left < 0.52 || right < 0.50);
        let corner = y < 0.40 && right < 0.30;
        // Rage, charges and the like, in the middle above the experience.
        let bar = (0.80..0.86).contains(&y) && (left - right).abs() < 0.46;
        top || orbs || corner || bar || y > 0.97
    }

    /// Whether the bag, a chest or the like is open. The small map moves aside for
    /// them and would be taken for the large one.
    pub fn has_window(&self) -> bool {
        let tall = self.height as f64;
        let y = (BUTTON_TOP * tall) as usize;
        let from_edge = |share: f64| (share * tall) as usize;
        [
            from_edge(LEFT_BUTTON),
            self.width - 1 - from_edge(RIGHT_BUTTON),
        ]
        .into_iter()
        .any(|x| self.is_button(x, y))
    }

    /// A dark red disc on a nearly black ground.
    fn is_button(&self, x: usize, y: usize) -> bool {
        let mean = |points: &[(isize, isize)]| {
            points.iter().fold([0.0; 3], |sum, (dx, dy)| {
                let [x, y] = [(x, dx), (y, dy)].map(|(v, d)| v.saturating_add_signed(*d));
                let pixel = self.rgb[y.min(self.height - 1) * self.width + x.min(self.width - 1)];
                [0, 1, 2].map(|i| sum[i] + pixel[i] / points.len() as f32)
            })
        };
        let disc = mean(&[(-5, 0), (5, 0), (0, -5), (0, 5)]);
        let ground = mean(&[(-14, 0), (14, 0), (0, -14), (0, 14)]);
        disc[0] > 60.0 && disc[0] > 2.5 * disc[1].max(disc[2]) && ground.iter().all(|v| *v < 45.0)
    }

    /// The pixels where `blue` is higher than on both sides of a line.
    fn thin(&self, blue: impl Fn([f32; 3]) -> f32, stands_out: f32) -> Vec<bool> {
        let values: Vec<f32> = self.rgb.iter().map(|p| blue(*p)).collect();
        let slant = (BESIDE as f64 / 2f64.sqrt()).round() as isize;
        let width = self.width as isize;
        let sides = [
            BESIDE,
            BESIDE * width,
            slant * width + slant,
            slant * width - slant,
        ];
        let mut found = vec![false; values.len()];
        let edge = BESIDE as usize;
        for y in edge..self.height - edge {
            for x in edge..self.width - edge {
                let i = y * self.width + x;
                let here = values[i];
                if here < stands_out || self.glare[i] || self.is_covered(x, y) {
                    continue;
                }
                let at = |side: isize| values[(i as isize + side) as usize];
                found[i] = sides
                    .iter()
                    .any(|s| here - at(*s).max(at(-s)) >= stands_out);
            }
        }
        found
    }
}

struct Line {
    pixels: Vec<usize>,
    length: f64,
}

/// Joins pixels that are next to each other or nearly so, and keeps what can be
/// a line of the map.
fn join(found: &[bool], width: usize, gap: usize) -> Vec<Line> {
    let height = found.len() / width;
    let mut left = found.to_vec();
    let mut lines = Vec::new();
    for start in 0..found.len() {
        if !std::mem::take(&mut left[start]) {
            continue;
        }
        let mut pixels = vec![start];
        let mut next = 0;
        while let Some(&i) = pixels.get(next) {
            next += 1;
            let (x, y) = (i % width, i / width);
            for ny in y.saturating_sub(gap)..(y + gap + 1).min(height) {
                for nx in x.saturating_sub(gap)..(x + gap + 1).min(width) {
                    let n = ny * width + nx;
                    if std::mem::take(&mut left[n]) {
                        pixels.push(n);
                    }
                }
            }
        }
        let (mut low, mut high) = ((width, height), (0, 0));
        for i in &pixels {
            let (x, y) = (i % width, i / width);
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
        let (wide, tall) = (high.0 - low.0, high.1 - low.1);
        let level = wide.min(tall) <= LEVEL;
        let length = (wide as f64).hypot(tall as f64);
        if !level {
            lines.push(Line { pixels, length });
        }
    }
    lines
}

/// Where the walls are, or `None` if there are too few for a map.
pub fn walls(small: &Small) -> Option<Vec<bool>> {
    let lavender = |[r, g, b]: [f32; 3]| {
        // Light blue has more green than red, and the squares behind the items
        // in a bag are a far deeper blue.
        if g - r > 0.45 * (b - r) || r < 0.4 * b {
            return 0.0;
        }
        b - r.max(g)
    };
    let found = small.thin(lavender, WALL_STANDS_OUT);
    let mut walls = vec![false; found.len()];
    let mut length = 0.0;
    for line in join(&found, small.width, 2) {
        if line.length >= SHORTEST_WALL && is_wall(small, &line) {
            length += line.length;
            line.pixels.iter().for_each(|i| walls[*i] = true);
        }
    }
    (length >= WALLS).then_some(walls)
}

/// The game draws the middle of them always equally bright. The trimming of
/// items and the like is darker, and icons are brighter.
fn is_open_edge(small: &Small, line: &Line) -> bool {
    let mut colours: Vec<[f32; 3]> = line.pixels.iter().map(|i| small.rgb[*i]).collect();
    let edge = |[r, g, _]: &[f32; 3]| r - g;
    colours.sort_by(|a, b| edge(a).total_cmp(&edge(b)));
    let middle = colours.len().div_ceil(3);
    let mean = |i: usize| colours[..middle].iter().map(|c| c[i]).sum::<f32>() / middle as f32;
    mean(0) < 60.0 && (76.0..108.0).contains(&mean(1)) && (108.0..140.0).contains(&mean(2))
}

/// As a whole, a wall keeps close to one colour: its red and green are nearly
/// the same, or more red over red ground, and its blue is only a little higher.
/// The signs on the atlas, the squares of a bag and spells are off.
fn is_wall(small: &Small, line: &Line) -> bool {
    let mean = |value: fn([f32; 3]) -> f32| {
        let sum: f32 = line.pixels.iter().map(|i| value(small.rgb[*i])).sum();
        sum / line.pixels.len() as f32
    };
    let green = mean(|[r, g, b]| (g - r) / (b - r));
    (-0.7..0.15).contains(&green) && mean(|[r, g, b]| b - r.max(g)) < 42.0
}

pub fn openings(small: &Small, walls: &[bool]) -> Vec<Opening> {
    // The game's is always nearly the same, and the blue of spells, ghosts and
    // smoke is deeper or paler.
    let light_blue = |[r, g, b]: [f32; 3]| {
        let part = (b - g) / (g - r);
        if (0.3..1.2).contains(&part) {
            g - r
        } else {
            0.0
        }
    };
    let found = small.thin(light_blue, OPEN_STANDS_OUT);
    let near_wall = |i: &usize| {
        let (x, y) = ((i % small.width) as isize, (i / small.width) as isize);
        (-TO_WALL..=TO_WALL).any(|dy| {
            (-TO_WALL..=TO_WALL).any(|dx| {
                let (x, y) = (x + dx, y + dy);
                (0..small.width as isize).contains(&x)
                    && (0..small.height as isize).contains(&y)
                    && walls[y as usize * small.width + x as usize]
            })
        })
    };
    join(&found, small.width, GAP)
        .into_iter()
        .filter(|l| l.length >= SHORTEST_OPENING && (l.pixels.len() as f64) < l.length * THICKEST)
        .filter(|l| is_open_edge(small, l))
        .filter(|l| ends(l, small.width).iter().any(near_wall))
        .map(|l| opening(small, &l))
        .collect()
}

/// The two pixels that are furthest apart, or nearly so.
fn ends(line: &Line, width: usize) -> [usize; 2] {
    let furthest = |from: usize| {
        let away = |i: &usize| {
            (i % width).abs_diff(from % width).pow(2) + (i / width).abs_diff(from / width).pow(2)
        };
        line.pixels.iter().copied().max_by_key(away).unwrap_or(from)
    };
    let one = furthest(line.pixels[0]);
    [one, furthest(one)]
}

/// The middle has to lie on the line, which can be bent.
fn opening(small: &Small, line: &Line) -> Opening {
    let at = |i: usize| ((i % small.width) as f64, (i / small.width) as f64);
    let count = line.pixels.len() as f64;
    let sum = line.pixels.iter().fold((0.0, 0.0), |s, i| {
        let (x, y) = at(*i);
        (s.0 + x, s.1 + y)
    });
    let middle = (sum.0 / count, sum.1 / count);
    let away = |i: &usize| {
        let (x, y) = at(*i);
        (x - middle.0).hypot(y - middle.1)
    };
    let nearest = line
        .pixels
        .iter()
        .min_by(|a, b| away(a).total_cmp(&away(b)));
    let (x, y) = nearest.map_or(middle, |i| at(*i));
    Opening {
        x: (x + 0.5) / small.width as f64,
        y: (y + 0.5) / small.height as f64,
        length: line.length / small.height as f64,
    }
}
