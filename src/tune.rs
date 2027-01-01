//! The Bard's colour. It moves on during waves, and towers of the same colour
//! are in tune with it: they hit harder and faster.

use crate::rng::Rng;
use crate::tower::Family;

/// How long the Bard keeps a colour, in seconds of combat.
pub const TUNE_SECS: f32 = 20.0;
/// The last part of that time, when the next colour shows through.
const BLEND_SECS: f32 = 5.0;
/// Damage and fire rate of towers in tune.
pub const TUNE_BOOST: f32 = 1.25;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Tune {
    pub now: Family,
    pub next: Family,
    /// Seconds of combat until `next`.
    pub left: f32,
    /// Colours still to come before any comes round again.
    bag: Vec<Family>,
    rng: Rng,
}

impl Tune {
    /// `unlocked` must hold at least two families.
    pub fn new(seed: u64, unlocked: &[Family]) -> Self {
        let mut t =
            Tune { now: unlocked[0], next: unlocked[0], left: TUNE_SECS, bag: Vec::new(), rng: Rng::new(seed) };
        t.now = *t.rng.choose(unlocked);
        t.bag = unlocked.iter().copied().filter(|&f| f != t.now).collect();
        t.next = t.now;
        t.next = t.draw(unlocked);
        t
    }

    /// The next colour from the bag, never the one drawn just before.
    fn draw(&mut self, unlocked: &[Family]) -> Family {
        if self.bag.is_empty() {
            self.bag = unlocked.to_vec();
        }
        let last = self.next;
        if self.bag.iter().all(|&f| f == last) {
            self.bag.extend(unlocked.iter().filter(|&&f| f != last));
        }
        let open: Vec<usize> = (0..self.bag.len()).filter(|&i| self.bag[i] != last).collect();
        self.bag.swap_remove(*self.rng.choose(&open))
    }

    /// Moves time on. True when the colour changes.
    pub fn advance(&mut self, dt: f32, unlocked: &[Family]) -> bool {
        self.left -= dt;
        if self.left > 0.0 {
            return false;
        }
        self.left += TUNE_SECS;
        self.now = self.next;
        self.next = self.draw(unlocked);
        true
    }

    /// How far the next colour shows, 0 to 1.
    pub fn blend(&self) -> f32 {
        (1.0 - self.left / BLEND_SECS).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tower::ALL_FAMILIES;

    #[test]
    fn colours_change_on_time_and_never_repeat() {
        for seed in 1..40 {
            for unlocked in [&ALL_FAMILIES[..2], &ALL_FAMILIES[..]] {
                let mut t = Tune::new(seed, unlocked);
                for _ in 0..30 {
                    let next = t.next;
                    assert!(t.now != next && unlocked.contains(&next));
                    assert!(!t.advance(TUNE_SECS - 1.0, unlocked));
                    assert!(t.advance(1.5, unlocked));
                    assert_eq!(t.now, next);
                    t.left = TUNE_SECS;
                }
            }
        }
    }

    #[test]
    fn every_colour_gets_its_turn() {
        let mut t = Tune::new(5, &ALL_FAMILIES);
        let mut heard = vec![t.now];
        for _ in 0..14 {
            t.advance(TUNE_SECS, &ALL_FAMILIES);
            heard.push(t.now);
        }
        assert!(ALL_FAMILIES.iter().all(|f| heard.contains(f)), "{heard:?}");
    }
}
