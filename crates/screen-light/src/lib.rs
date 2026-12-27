//! Makes a dark scene brighter and a glaring one calmer, by bending the
//! monitor's gamma ramp. How bright the scene is comes from a small grid of
//! points on the screen, which is thrown away at once.
//!
//! Windows applies the ramp after everything is drawn, so neither the game nor
//! a picture of the screen changes and the measuring does not see its own effect.

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
#[cfg(windows)]
pub use windows::{Monitor, brightness};
#[cfg(not(windows))]
mod elsewhere;
#[cfg(not(windows))]
pub use elsewhere::{Monitor, brightness};

/// The scene brightness that is left as it is, from 0 to 1. A guess, not yet
/// tried in the game; so are the two limits below.
const COMFORTABLE: f64 = 0.30;
/// Below 1 brightens. Lower than this washes out the dark parts.
const BRIGHTEST: f64 = 0.60;
/// Darker than this hides what the bright parts cover.
const DARKEST: f64 = 1.30;
/// A loading screen, or a game that shows no picture to other programs.
const BLACK: f64 = 0.012;

/// Three curves of 256 steps, for red, green and blue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ramp(Vec<u16>);

impl Ramp {
    pub const LENGTH: usize = 3 * 256;

    pub fn new(steps: Vec<u16>) -> Option<Self> {
        (steps.len() == Self::LENGTH).then_some(Self(steps))
    }

    pub fn steps(&self) -> &[u16] {
        &self.0
    }

    /// The same ramp, colour correction included, for a scene bent by `exponent`.
    pub fn bent(&self, exponent: f64) -> Self {
        let curve = |curve: &[u16]| -> Vec<u16> {
            (0..256)
                .map(|step| {
                    let at = (f64::from(step) / 255.0).powf(exponent) * 255.0;
                    let (low, part) = (at.floor() as usize, at.fract());
                    let high = (low + 1).min(255);
                    let mix = f64::from(curve[low]) * (1.0 - part) + f64::from(curve[high]) * part;
                    mix.round() as u16
                })
                .collect()
        };
        Self(self.0.chunks(256).flat_map(curve).collect())
    }
}

/// How bright the scene is as a whole. The median, so that a spell or a torch
/// does not count for more than the ground.
pub fn median(mut points: Vec<f64>) -> Option<f64> {
    if points.is_empty() {
        return None;
    }
    let middle = points.len() / 2;
    Some(*points.select_nth_unstable_by(middle, f64::total_cmp).1)
}

/// `strength` from 0, which changes nothing, to 1, which would bring every
/// scene to the same brightness if the limits allowed it.
fn exponent(brightness: f64, strength: f64) -> f64 {
    let whole = COMFORTABLE.ln() / brightness.min(0.95).ln();
    whole.powf(strength).clamp(BRIGHTEST, DARKEST)
}

/// Follows the scene slowly enough not to be seen as flicker.
#[derive(Debug, Clone, Copy)]
pub struct Follower {
    now: f64,
    goal: f64,
}

impl Default for Follower {
    fn default() -> Self {
        Self {
            now: 1.0,
            goal: 1.0,
        }
    }
}

impl Follower {
    /// Smaller changes of the scene are not followed.
    const CALM: f64 = 0.05;
    const SHARE: f64 = 0.15;
    const CLOSE: f64 = 0.004;

    /// False for a black screen, which says nothing about the scene.
    pub fn see(&mut self, brightness: f64, strength: f64) -> bool {
        if brightness < BLACK {
            return false;
        }
        let goal = exponent(brightness, strength);
        if (goal - self.goal).abs() > Self::CALM {
            self.goal = goal;
        }
        true
    }

    /// The next exponent to show, or `None` once there.
    pub fn step(&mut self) -> Option<f64> {
        let left = self.goal - self.now;
        if left == 0.0 {
            return None;
        }
        self.now = if left.abs() < Self::CLOSE {
            self.goal
        } else {
            self.now + left * Self::SHARE
        };
        Some(self.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Ramp {
        Ramp::new((0..768).map(|i| (i % 256 * 257) as u16).collect()).unwrap()
    }

    #[test]
    fn dark_scenes_get_brighter_and_glaring_ones_darker() {
        assert!(exponent(0.08, 0.5) < 0.75);
        assert!((exponent(COMFORTABLE, 0.5) - 1.0).abs() < 1e-9);
        assert!(exponent(0.7, 0.5) > 1.2);
        assert_eq!(exponent(0.08, 0.0), 1.0);
        assert_eq!(exponent(0.013, 1.0), BRIGHTEST);
        assert_eq!(exponent(1.0, 1.0), DARKEST);
    }

    #[test]
    fn bending_keeps_black_white_and_the_order() {
        assert_eq!(plain().bent(1.0), plain());
        for e in [BRIGHTEST, DARKEST] {
            let bent = plain().bent(e);
            for curve in bent.steps().chunks(256) {
                assert_eq!((curve[0], curve[255]), (0, 65535));
                assert!(curve.is_sorted());
            }
            // Windows refuses ramps that are further than half the range off.
            let off = |(a, b): (&u16, &u16)| a.abs_diff(*b);
            let most = bent.steps().iter().zip(plain().steps()).map(off).max();
            assert!(most.unwrap() < 0x8000 / 2);
        }
    }

    #[test]
    fn a_colour_correction_survives() {
        let mut warm = plain();
        warm.0[512..].iter_mut().for_each(|v| *v /= 2);
        let bent = warm.bent(0.7);
        assert_eq!((bent.0[255], bent.0[767]), (65535, 32767));
    }

    #[test]
    fn the_median_ignores_a_bright_spell() {
        let mut points = vec![0.1; 60];
        points.extend([1.0; 40]);
        assert_eq!(median(points), Some(0.1));
        assert_eq!(median(Vec::new()), None);
    }

    #[test]
    fn it_moves_slowly_and_then_rests() {
        let mut f = Follower::default();
        assert!(f.see(0.08, 0.5));
        let first = f.step().unwrap();
        assert!((0.9..1.0).contains(&first));
        let steps = std::iter::from_fn(|| f.step()).count();
        assert!((10..60).contains(&steps), "{steps}");
        // Hardly a change, so nothing moves.
        assert!(f.see(0.085, 0.5));
        assert_eq!(f.step(), None);
    }

    #[test]
    fn a_loading_screen_changes_nothing() {
        let mut f = Follower::default();
        assert!(!f.see(0.0, 1.0));
        assert_eq!(f.step(), None);
    }
}
