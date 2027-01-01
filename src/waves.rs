use crate::grid::View;
use crate::creep::Kind;

pub const WIN_WAVE: u32 = 20;
/// Elites have this many times the hp of a normal creep.
pub const ELITE_HP: f32 = 2.2;

#[derive(Clone, Copy)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Spawn {
    pub kind: Kind,
    pub delay: f32,
    pub elite: bool,
    /// It flies straight at the Bard, over every shape.
    pub fly: bool,
}

/// The pest that flies, and how much of its kind's hp a flying one has.
pub const FLYER: Kind = Kind::Purple;
pub const FLYER_HP: f32 = 0.6;

/// How many pests of a wave fly: some in the wave before each boss wave.
pub fn flyers(wave: u32) -> u32 {
    if wave <= WIN_WAVE && wave % 5 == 4 { 3 + wave / 3 } else { 0 }
}

/// Which view of the board a wave attacks. From wave 4, every third comes
/// from the side.
pub fn view(wave: u32) -> View {
    if wave >= 4 && (wave - 4) % 3 == 0 { View::Side } else { View::Front }
}

/// How the board may roll before a wave: early on it gives creeps a longer
/// way, later a shorter one. Never in the same break as a change of view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tilt {
    Longer,
    Shorter,
}

pub fn tilt(wave: u32) -> Option<Tilt> {
    match wave {
        6 | 9 => Some(Tilt::Longer),
        12 | 15 | 18 => Some(Tilt::Shorter),
        _ => None,
    }
}

/// First wave that also uses the side entrance.
pub const SIDE_ENTRANCE_WAVE: u32 = 6;

/// How many ships drop a wave's pests on the globe, each at a drop point of its own: one for
/// the first four waves, then two, three and four, eight for the last wave, and sixteen
/// for the endless one after it.
pub fn ships(wave: u32) -> usize {
    match wave {
        0..=4 => 1,
        5..=10 => 2,
        11..=15 => 3,
        w if w < WIN_WAVE => 4,
        WIN_WAVE => 8,
        _ => 16,
    }
}

/// Creep hp grows a little faster every wave.
pub fn wave_hp_mult(wave: u32) -> f32 {
    let w = wave as f32 - 1.0;
    1.0 + 0.12 * w + 0.0185 * w * w
}

/// Creeps also speed up from wave 6, by at most 30%.
pub fn wave_speed_mult(wave: u32) -> f32 {
    1.0 + (0.02 * wave.saturating_sub(5) as f32).min(0.3)
}

/// One in this many creeps is elite; none before wave 8.
fn elite_every(wave: u32) -> Option<usize> {
    (wave >= 8).then(|| 12u32.saturating_sub(wave / 2).max(3) as usize)
}

pub fn composition(wave: u32) -> Vec<Spawn> {
    use Kind::*;
    let mut out: Vec<Spawn> = Vec::new();
    let mut t = 0.0;
    let mut push = |kinds: &[Kind], n: u32, gap: f32| {
        for i in 0..n as usize {
            out.push(Spawn { kind: kinds[i % kinds.len()], delay: t, elite: false, fly: false });
            t += gap;
        }
    };
    match wave {
        1 => push(&[White], 8, 0.8),
        2 => push(&[White], 12, 0.8),
        3 => {
            push(&[White], 8, 0.8);
            push(&[Red], 6, 0.8);
        }
        4 => {
            push(&[Blue], 8, 0.8);
            push(&[Yellow], 6, 0.8);
        }
        5 => {
            push(&[White], 6, 0.8);
            push(&[Boss], 1, 1.0);
            push(&[Orange], 4, 0.8);
        }
        n => {
            let pool: &[Kind] = match n {
                16.. => &[Red, Yellow, Blue, Orange, Purple],
                _ if n % 2 == 0 => &[White, Red, Blue],
                _ => &[Yellow, Orange, Purple],
            };
            // Bigger and tighter packs as waves go on.
            let gap = (0.75 - 0.015 * n as f32).max(0.45);
            push(pool, 6 + n * 6 / 5, gap);
            if n % 5 == 0 {
                push(&[Boss], if n >= 20 { 2 } else { 1 }, 2.0);
            }
            let end = t;
            let shells = if n >= 7 { 1 + (n - 7) / 2 } else { 0 };
            for i in 0..shells {
                let delay = end * (i + 1) as f32 / (shells + 1) as f32;
                out.push(Spawn { kind: Slate, delay, elite: false, fly: false });
            }
        }
    }
    if let Some(every) = elite_every(wave) {
        for s in out.iter_mut().filter(|s| s.kind != Boss).skip(every - 1).step_by(every) {
            s.elite = true;
        }
    }
    // The flying ones come spread over the wave.
    let (end, n) = (out.iter().map(|s| s.delay).fold(0.0, f32::max), flyers(wave));
    for i in 0..n {
        out.push(Spawn { kind: FLYER, delay: end * (i + 1) as f32 / (n + 1) as f32, elite: false, fly: true });
    }
    out
}

/// How many of each creep kind a wave holds, in order of first appearance.
pub fn summary(wave: u32) -> Vec<(Kind, u32)> {
    let mut out: Vec<(Kind, u32)> = Vec::new();
    for s in composition(wave).into_iter().filter(|s| !s.fly) {
        match out.iter_mut().find(|(k, _)| *k == s.kind) {
            Some((_, n)) => *n += 1,
            None => out.push((s.kind, 1)),
        }
    }
    out
}

pub fn elites(wave: u32) -> usize {
    composition(wave).iter().filter(|s| s.elite).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_never_rolls_and_changes_view_at_once() {
        assert!((2..=WIN_WAVE).all(|w| tilt(w).is_none() || view(w) == view(w - 1)));
    }

    #[test]
    fn waves_keep_getting_tougher() {
        let hp = |w| -> f32 {
            composition(w)
                .iter()
                .map(|s| crate::creep::def(s.kind).hp * if s.elite { ELITE_HP } else { 1.0 })
                .sum::<f32>()
                * wave_hp_mult(w)
        };
        for w in 1..WIN_WAVE {
            assert!(wave_hp_mult(w + 1) > wave_hp_mult(w));
            assert!(wave_speed_mult(w + 1) >= wave_speed_mult(w));
            // Boss waves spike, so compare across a boss cycle.
            assert!(w + 5 > WIN_WAVE || hp(w + 5) > hp(w), "wave {w}");
        }
        // Some fly in the wave before each boss wave, and more of them later.
        let flying: Vec<u32> = (1..=WIN_WAVE).filter(|&w| flyers(w) > 0).collect();
        assert_eq!(flying, [4, 9, 14, 19]);
        assert!(flyers(19) > flyers(4));
        assert_eq!(composition(9).iter().filter(|s| s.fly).count() as u32, flyers(9));
        assert!(composition(9).iter().filter(|s| s.fly).all(|s| s.kind == FLYER && s.delay > 0.0));
        assert_eq!(elites(7), 0);
        assert!(elites(20) > elites(8) && elites(8) > 0);
    }
}
