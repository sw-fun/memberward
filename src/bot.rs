//! A simple player: it builds a cluster of towers by the Bard and upgrades them. It plays
//! whole games to check the balance, and the game that is shown when nobody is playing.

use crate::crescendo;
use crate::creep::Kind;
use crate::game::{Game, Phase, UpgradeState};
use crate::grid::{flame, grid_w, Piece, Roll, View};
use crate::profile::Profile;
use crate::tower::{tower_def, Family, Path, Tower, ALL_FAMILIES};

/// Where the bot builds: a tight cluster by the flame that covers all four
/// lanes, then an outer wall with one gap to lengthen the walk.
pub fn spots() -> Vec<(usize, usize)> {
    let mut near: Vec<(i32, i32)> = (-2..=2)
        .flat_map(|y| (-2..=2).map(move |x| (x, y)))
        .filter(|&(x, y)| x != 0 && y != 0)
        .collect();
    near.sort_by_key(|&(x, y)| x * x + y * y);
    let wall = (-3..=3)
        .flat_map(|y| (-3i32..=3).map(move |x| (x, y)))
        .filter(|&(x, y): &(i32, i32)| x.abs().max(y.abs()) == 3 && (x, y) != (0, 3));
    near.into_iter()
        .chain(wall)
        .map(|(x, y)| ((flame().0 as i32 + x) as usize, (flame().1 as i32 + y) as usize))
        .collect()
}

/// Rough worth of a tower, for choosing what to buy.
fn power(g: &Game, t: &Tower) -> f32 {
    // The Bard's colour passes; judge a tower without it.
    let s = g.untuned_stats(t);
    let h = &s.hit;
    let direct = h.dmg * s.rate * s.shots as f32 * (1.0 + 0.8 * h.splash + 0.35 * h.chain as f32);
    let dots = h.burn_dps * (1.0 + 0.8 * h.splash) + h.poison_cap.min(h.poison_dps * s.rate * 3.0);
    let slow = (1.0 - h.slow_factor) * h.slow_secs * 8.0;
    // Towers away from the flame only see some of the lanes.
    let (dx, dy) = (t.cell.0 as f32 - flame().0 as f32, t.cell.1 as f32 - flame().1 as f32);
    let reach = (s.range - 0.7 * (dx * dx + dy * dy).sqrt()).max(0.2);
    (direct + dots + slow) * reach
}

#[derive(Clone, Copy)]
enum Buy {
    Tower(Family),
    Upgrade(usize, Path),
}

/// Buys the one thing most worth its gold: a tower on the next spot, or an upgrade. False
/// when there is nothing it can pay for.
pub fn build_one(g: &mut Game, mix: &[Family], spots: &[(usize, usize)]) -> bool {
    {
        let mut best: Option<(f32, i32, Buy)> = None;
        let built = g.towers.len();
        if built < spots.len() {
            for &f in mix {
                let same = g.towers.iter().flatten().filter(|t| t.family == f).count();
                let cost = tower_def(f).cost + 6;
                // Favour variety: creeps resist something every wave.
                let worth = power(g, &Tower::new(f, spots[built])) / cost as f32
                    / (1.0 + 0.2 * same as f32 * (mix.len() - 1) as f32 / mix.len() as f32);
                if best.map(|b| worth > b.0).unwrap_or(true) {
                    best = Some((worth, cost, Buy::Tower(f)));
                }
            }
        }
        for (i, t) in g.towers.iter().enumerate() {
            let Some(t) = t else { continue };
            for path in [Path::Power, Path::Reach] {
                if let UpgradeState::Ready { cost, .. } = g.upgrade_state(t, path) {
                    let mut up = t.clone();
                    up.tiers[path as usize] += 1;
                    let gain = (power(g, &up) - power(g, t)) / cost as f32;
                    if best.map(|b| gain > b.0).unwrap_or(true) {
                        best = Some((gain, cost, Buy::Upgrade(i, path)));
                    }
                }
            }
        }
        let Some((_, cost, what)) = best else { return false };
        if g.gold < cost {
            return false;
        }
        match what {
            Buy::Upgrade(i, path) => {
                g.selected_tower = Some(i);
                g.upgrade_tower(path);
            }
            Buy::Tower(f) => {
                let (x, y) = spots[built];
                g.gold -= 6;
                g.grid.place(&Piece { cells: vec![(0, 0)], boosts: vec![None] }, x, y);
                g.recompute();
                g.buy_tower(f, x, y);
            }
        }
        true
    }
}

/// Buys all it can pay for.
pub fn build(g: &mut Game, mix: &[Family], spots: &[(usize, usize)]) {
    while build_one(g, mix, spots) {}
}

/// How the bot uses the Crescendo.
#[derive(Clone, Copy, PartialEq)]
pub enum Stand {
    Never,
    /// Whenever a boss is about and there is gold.
    Always,
    /// When a boss is this few steps from the Bard and still strong.
    Need(u16),
}

/// Raises the Crescendo on a new block beside the way, if it can.
pub fn last_stand(g: &mut Game, stand: Stand) {
    let needed = match stand {
        Stand::Never => false,
        Stand::Always => true,
        Stand::Need(steps) => g.creeps.iter().flatten().any(|c| {
            c.kind == Kind::Boss && c.hp > 0.2 * c.max_hp
                && g.dist[c.y as usize * grid_w() + c.x as usize] <= steps
        }),
    };
    if !needed {
        return;
    }
    if g.gold < crescendo::COST + 6 || g.crescendo_barred().is_some() {
        return;
    }
    let (x, y) = if g.grid.blocked(1, 1) { (19, 19) } else { (1, 1) };
    if !g.grid.blocked(x, y) {
        g.gold -= 6;
        g.grid.place(&Piece { cells: vec![(0, 0)], boosts: vec![None] }, x, y);
        g.recompute();
    }
    g.place_crescendo(x, y);
}

/// Where the plan's spots are on the board as it lies now: the plan rolls with it.
pub fn rolled(g: &Game, spots: &[(usize, usize)]) -> Vec<(usize, usize)> {
    spots.iter().map(|&(mut c)| {
        for _ in 0..g.grid.quarters {
            c = Roll::Clockwise.cell(c);
        }
        c
    }).collect()
}

/// Seconds the bot of the shown game takes over each thing it buys.
const THINK_SECS: f32 = 0.5;
/// Seconds a shown game that ended stays up before the next begins.
const ENDED_SECS: f32 = 6.0;
/// The shown game begins before this wave, with the bot's defence built so far.
const SHOWN_FROM: u32 = 4;

/// The bot at play in the game that is shown when nobody is playing: it takes its time,
/// so that what it does can be watched.
pub struct Demo {
    spots: Vec<(usize, usize)>,
    wait: f32,
    ended: f32,
    seed: u64,
}

impl Demo {
    /// A game in progress: the bot has played its first waves out of sight.
    pub fn start(seed: u64) -> (Demo, Game) {
        let mut demo = Demo { spots: spots(), wait: 0.0, ended: 0.0, seed };
        let mut g = Game::with_profile(seed | 1, Profile::maxed());
        for _ in 0..60_000 {
            if g.over.is_some() || (g.phase == Phase::Build && g.wave + 1 >= SHOWN_FROM) {
                break;
            }
            demo.wait = 0.0;
            demo.step(&mut g, 0.05);
            g.update(0.05);
        }
        demo.wait = 2.0;
        g.take_sounds();
        (demo, g)
    }

    /// What the bot does in this stretch of time. The game's own clock is moved by the caller.
    pub fn step(&mut self, g: &mut Game, dt: f32) {
        if g.over.is_some() {
            self.ended += dt;
            if self.ended >= ENDED_SECS {
                self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (*self, *g) = Demo::start(self.seed);
            }
            return;
        }
        match g.phase {
            Phase::Combat => last_stand(g, Stand::Need(8)),
            Phase::Build => {
                self.wait -= dt;
                if self.wait > 0.0 {
                    return;
                }
                self.wait = THINK_SECS;
                // Its plan is for the front.
                if g.grid.view == View::Side {
                    g.turn();
                    return;
                }
                let spots = rolled(g, &self.spots);
                let bought = build_one(g, &ALL_FAMILIES, &spots);
                // An upgrade leaves its tower chosen, and its menu would lie over the board.
                g.selected_tower = None;
                if bought {
                    return;
                }
                if g.gold >= 40 + 60 && g.flame_hp < 15 {
                    g.repair_flame();
                    return;
                }
                if g.grid.view != g.wave_view() {
                    g.turn();
                }
                g.next_wave();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shown_game_is_in_progress_and_plays_itself_on() {
        for globe in [false, true] {
            crate::grid::set_globe(globe);
            let (mut demo, mut g) = Demo::start(5);
            assert!(g.over.is_none() && g.phase == Phase::Build && g.wave + 1 == SHOWN_FROM, "wave {}", g.wave);
            assert!(g.towers.iter().flatten().count() >= 3, "a defence stands");
            let (wave, towers) = (g.wave, g.towers.iter().flatten().count());
            // It buys one thing at a time, then sends the wave, and goes on wave after wave.
            demo.step(&mut g, 2.1);
            assert!(g.phase == Phase::Build);
            let mut bought = 0;
            for _ in 0..20 * 60 * 3 {
                let before = g.gold;
                demo.step(&mut g, 0.05);
                bought += usize::from(g.gold < before);
                g.update(0.05);
                if g.wave >= wave + 3 || g.over.is_some() {
                    break;
                }
            }
            assert!(g.wave >= wave + 3 || g.over.is_some(), "it plays on: wave {}", g.wave);
            assert!(bought > 0 && g.towers.iter().flatten().count() >= towers);
            // A game that ended makes way for a new one in progress.
            g.over = Some(false);
            demo.step(&mut g, ENDED_SECS - 1.0);
            assert!(g.over.is_some());
            demo.step(&mut g, 1.1);
            assert!(g.over.is_none() && g.wave + 1 == SHOWN_FROM);
        }
        crate::grid::set_globe(false);
    }
}
