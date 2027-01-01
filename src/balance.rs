//! Plays whole games with a simple bot to check balance. Run with:
//! `cargo test --release balance -- --ignored --nocapture`

use crate::bot::{build, last_stand, spots, Stand};
use crate::game::{Game, Phase};
use crate::grid::View;
use crate::profile::Profile;
use crate::tower::{Family, Path, ALL_FAMILIES};
use crate::waves::WIN_WAVE;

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
            let spots = crate::bot::rolled(&g, &spots);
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
