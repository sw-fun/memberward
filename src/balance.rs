//! Plays whole games with a simple bot to check balance. Run with:
//! `cargo test --release balance -- --ignored --nocapture`

use crate::crescendo;
use crate::game::{Game, Phase, UpgradeState};
use crate::creep::Kind;
use crate::grid::{Piece, Roll, View, flame, grid_w};
use crate::profile::Profile;
use crate::tower::{tower_def, Family, Path, Tower, ALL_FAMILIES};
use crate::waves::WIN_WAVE;

/// Where the bot builds: a tight cluster by the flame that covers all four
/// lanes, then an outer wall with one gap to lengthen the walk.
fn spots() -> Vec<(usize, usize)> {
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

fn build(g: &mut Game, mix: &[Family], spots: &[(usize, usize)]) {
    loop {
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
        let Some((_, cost, what)) = best else { return };
        if g.gold < cost {
            return;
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
    }
}

/// How the bot uses the Crescendo.
#[derive(Clone, Copy, PartialEq)]
enum Stand {
    Never,
    /// Whenever a boss is about and there is gold.
    Always,
    /// When a boss is this few steps from the Bard and still strong.
    Need(u16),
}

/// Raises the Crescendo on a new block beside the way, if it can.
fn last_stand(g: &mut Game, stand: Stand) {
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

fn play(seed: u64, profile: Profile, mix: &[Family], stand: Stand) -> Game {
    let mut g = Game::with_profile(seed, profile);
    let spots = spots();
    let mut steps = 0;
    while g.over.is_none() && steps < 200_000 {
        if g.phase == Phase::Build {
            // Its plan is for the front.
            if g.grid.view == View::Side {
                g.turn();
            }
            // Its plan rolls with the board.
            let turned = |mut c| {
                for _ in 0..g.grid.quarters {
                    c = Roll::Clockwise.cell(c);
                }
                c
            };
            let spots: Vec<_> = spots.iter().map(|&c| turned(c)).collect();
            build(&mut g, mix, &spots);
            while g.gold >= 40 + 60 && g.flame_hp < 15 {
                g.repair_flame();
            }
            if g.grid.view != g.wave_view() {
                g.turn();
            }
            g.next_wave();
        }
        if g.phase == Phase::Combat {
            last_stand(&mut g, stand);
        }
        g.update(0.05);
        steps += 1;
    }
    assert!(g.over.is_some(), "game stalled on wave {}", g.wave);
    g
}

fn median(mut v: Vec<u32>) -> u32 {
    v.sort();
    v[v.len() / 2]
}

fn report(name: &str, profile: Profile, mix: &[Family], stand: Stand) {
    let games: Vec<Game> = (1..=20).map(|s| play(s * 7919, profile.clone(), mix, stand)).collect();
    let avg = |f: &dyn Fn(&Game) -> usize| {
        games.iter().map(f).sum::<usize>() as f32 / games.len() as f32
    };
    println!(
        "{name:<24} median wave {:>2}, mean {:.1}, wins {:>2}/20, avg {:.0} towers with {:.0} upgrades",
        median(games.iter().map(|g| g.wave).collect()),
        avg(&|g| g.wave as usize),
        games.iter().filter(|g| g.over == Some(true)).count(),
        avg(&|g| g.towers.iter().flatten().count()),
        avg(&|g| g.towers.iter().flatten().map(|t| (t.tiers[0] + t.tiers[1]) as usize).sum()),
    );
}

#[test]
#[ignore = "prints a balance report"]
fn balance_report() {
    println!("\n-- one family, everything unlocked (win = wave {WIN_WAVE})");
    for f in ALL_FAMILIES {
        report(f.name(), Profile::maxed(), &[f], Stand::Never);
    }
    println!("-- one family, starting with no mastery");
    let bare = Profile { xp: 1_000_000, mastery: [0; 7], seen: 0 };
    for f in ALL_FAMILIES {
        report(f.name(), bare.clone(), &[f], Stand::Never);
    }
    println!("-- all families");
    report("mixed, unlocked", Profile::maxed(), &ALL_FAMILIES, Stand::Never);
    report("mixed, always crescendo", Profile::maxed(), &ALL_FAMILIES, Stand::Always);
    report("mixed, crescendo if need", Profile::maxed(), &ALL_FAMILIES, Stand::Need(9));
    println!("-- career from a fresh profile: median over 9 players");
    let mut players: Vec<Profile> = vec![Profile::default(); 9];
    for game in 1..=20u64 {
        let mut waves = Vec::new();
        let mut wins = 0;
        for (i, p) in players.iter_mut().enumerate() {
            let mix: Vec<Family> = ALL_FAMILIES.into_iter().filter(|f| p.has_tower(*f)).collect();
            let g = play(game * 101 + i as u64 * 7, p.clone(), &mix, Stand::Never);
            waves.push(g.wave);
            wins += (g.over == Some(true)) as u32;
            *p = g.profile;
        }
        let ups = |p: &Profile| {
            ALL_FAMILIES
                .iter()
                .flat_map(|f| [Path::Power, Path::Reach].map(|b| (*f, b)))
                .map(|(f, b)| (1..=4).filter(|t| p.lock(f, b, *t).is_none()).count() as u32)
                .sum::<u32>()
        };
        println!(
            "game {game:>2}: wave {:>2}, wins {wins}/9, level {:>2}, upgrades {:>2}/56",
            median(waves),
            median(players.iter().map(|p| p.level()).collect()),
            median(players.iter().map(ups).collect()),
        );
    }
}
