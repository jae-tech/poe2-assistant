use crate::Opening;

/// Keeps pointing to the same way until another one is clearly nearer. The
/// map moves under the character, so every picture has all of them elsewhere.
#[derive(Debug, Default)]
pub struct Guide(Option<Opening>);

/// How far an opening can move between two pictures, as a share of the height.
const MOVED: f64 = 0.10;
/// Another one has to be this much nearer.
const NEARER: f64 = 0.75;

impl Guide {
    /// The openings with the one to go to first and the others from near to
    /// far. The character is in the middle of the picture, whose width is
    /// `wide` times its height.
    pub fn sort(&mut self, mut openings: Vec<Opening>, wide: f64) -> Vec<Opening> {
        let away = |a: &Opening, x: f64, y: f64| ((a.x - x) * wide).hypot(a.y - y);
        let walk = |o: &Opening| away(o, 0.5, 0.5);
        openings.sort_by(|a, b| walk(a).total_cmp(&walk(b)));
        if let (Some(before), Some(first)) = (self.0, openings.first().map(walk)) {
            let same = openings
                .iter()
                .enumerate()
                .map(|(i, o)| (i, away(o, before.x, before.y)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, moved)) = same
                && moved <= MOVED
                && first > walk(&openings[i]) * NEARER
            {
                openings[..=i].rotate_right(1);
            }
        }
        self.0 = openings.first().copied();
        openings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Opening {
        Opening { x, y, length: 0.1 }
    }

    #[test]
    fn the_nearest_comes_first() {
        let sorted = Guide::default().sort(vec![at(0.9, 0.5), at(0.5, 0.7), at(0.5, 0.1)], 1.6);
        assert_eq!(sorted, [at(0.5, 0.7), at(0.5, 0.1), at(0.9, 0.5)]);
    }

    #[test]
    fn a_wide_screen_counts_sideways_steps_in_full() {
        // 0.2 of the width is further than 0.3 of the height.
        let sorted = Guide::default().sort(vec![at(0.7, 0.5), at(0.5, 0.8)], 16.0 / 9.0);
        assert_eq!(sorted[0], at(0.5, 0.8));
    }

    #[test]
    fn it_does_not_jump_between_two_that_are_equally_near() {
        let mut guide = Guide::default();
        guide.sort(vec![at(0.5, 0.70), at(0.5, 0.29)], 1.6);
        // The character went up a little, so the other one is nearer now.
        let sorted = guide.sort(vec![at(0.5, 0.71), at(0.5, 0.30)], 1.6);
        assert_eq!(sorted[0], at(0.5, 0.71));
        // Much nearer.
        let sorted = guide.sort(vec![at(0.5, 0.78), at(0.5, 0.38)], 1.6);
        assert_eq!(sorted[0], at(0.5, 0.38));
    }

    #[test]
    fn it_goes_on_once_the_way_is_explored() {
        let mut guide = Guide::default();
        guide.sort(vec![at(0.5, 0.6), at(0.2, 0.2)], 1.6);
        assert_eq!(guide.sort(vec![at(0.2, 0.2)], 1.6), [at(0.2, 0.2)]);
        assert_eq!(guide.sort(Vec::new(), 1.6), []);
    }
}
