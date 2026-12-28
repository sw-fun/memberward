//! Tower upgrade trees: two paths of four tiers per family. As in Bloons TD,
//! taking tier 3 on one path caps the other at tier 2.

use crate::game::SPREAD;
use crate::tower::{tower_def, Family, Path, Stats};

pub const TIERS: usize = 4;

#[derive(Clone, Copy)]
pub enum Fx {
    Dmg(f32),
    Rate(f32),
    Range(f32),
    Splash(f32),
    Chain(u8),
    Shots(u8),
    SlowPower(f32),
    SlowSecs(f32),
    Burn(f32),
    Poison(f32),
    PoisonCap(f32),
    IgnoreResist,
    Boss(f32),
    Bounty(i32),
}

impl Fx {
    pub fn apply(self, s: &mut Stats) {
        let h = &mut s.hit;
        match self {
            Fx::Dmg(m) => h.dmg *= m,
            Fx::Rate(m) => s.rate *= m,
            Fx::Range(m) => s.range *= m,
            Fx::Splash(r) => h.splash += r,
            Fx::Chain(n) => h.chain += n,
            Fx::Shots(n) => s.shots += n,
            Fx::SlowPower(m) => h.slow_factor *= m,
            Fx::SlowSecs(t) => h.slow_secs += t,
            Fx::Burn(m) => h.burn_dps *= m,
            Fx::Poison(m) => h.poison_dps *= m,
            Fx::PoisonCap(m) => h.poison_cap *= m,
            Fx::IgnoreResist => h.ignore_resist = 1.0,
            Fx::Boss(m) => h.boss_mult *= m,
            Fx::Bounty(n) => h.bounty += n,
        }
    }

    /// Full sentence on what the effect does in play.
    fn detail(self) -> String {
        let pct = |m: f32| format!("{:.0}%", (m - 1.0) * 100.0);
        let spread = SPREAD * 100.0;
        match self {
            Fx::Dmg(m) => format!("Each hit deals {} more damage.", pct(m)),
            Fx::Rate(m) => format!("Fires {} more often.", pct(m)),
            Fx::Range(m) => format!("Reaches creeps {} further away.", pct(m)),
            Fx::Splash(r) => format!(
                "Adds {r} squares of splash: creeps that close to the target take {spread:.0}% of the hit and its effects."
            ),
            Fx::Chain(n) => format!(
                "Each hit arcs to {n} more nearby creep{} for {spread:.0}% damage.",
                if n > 1 { "s" } else { "" }
            ),
            Fx::Shots(n) => format!(
                "Fires {n} extra shot{} per volley at other creeps in range, or the same one if it is alone.",
                if n > 1 { "s" } else { "" }
            ),
            Fx::SlowPower(m) => format!(
                "Chilled creeps move {:.0}% slower than before. Bosses feel half.",
                (1.0 - m) * 100.0
            ),
            Fx::SlowSecs(t) => format!("Creeps stay chilled {t}s longer after a hit."),
            Fx::Burn(m) => format!("Burning creeps lose {} more health per second.", pct(m)),
            Fx::Poison(m) => format!("Each hit adds {} more poison.", pct(m)),
            Fx::PoisonCap(m) => format!("Poison can stack {} higher on one creep.", pct(m)),
            Fx::IgnoreResist => "Creeps' resistance no longer reduces its damage.".into(),
            Fx::Boss(m) => format!("Deals {} more damage to bosses.", pct(m)),
            Fx::Bounty(n) => format!("Earns {n} extra gold for each kill."),
        }
    }

    fn desc(self) -> String {
        let pct = |m: f32| format!("+{:.0}%", (m - 1.0) * 100.0);
        match self {
            Fx::Dmg(m) => format!("{} damage", pct(m)),
            Fx::Rate(m) => format!("{} fire rate", pct(m)),
            Fx::Range(m) => format!("{} range", pct(m)),
            Fx::Splash(r) => format!("+{r} splash radius"),
            Fx::Chain(n) => format!("chains to {n} more"),
            Fx::Shots(n) => format!("+{n} target{} per volley", if n > 1 { "s" } else { "" }),
            Fx::SlowPower(m) => format!("creeps move {:.0}% slower still", (1.0 - m) * 100.0),
            Fx::SlowSecs(t) => format!("slow lasts +{t}s"),
            Fx::Burn(m) => format!("{} burn", pct(m)),
            Fx::Poison(m) => format!("{} poison per hit", pct(m)),
            Fx::PoisonCap(m) => format!("{} max poison", pct(m)),
            Fx::IgnoreResist => "ignores resistance".into(),
            Fx::Boss(m) => format!("{} vs bosses", pct(m)),
            Fx::Bounty(n) => format!("+{n} gold per kill"),
        }
    }
}

pub struct Upgrade {
    pub name: &'static str,
    pub fx: &'static [Fx],
}

impl Upgrade {
    pub fn desc(&self) -> String {
        self.fx.iter().map(|f| f.desc()).collect::<Vec<_>>().join(", ")
    }

    pub fn details(&self) -> Vec<String> {
        self.fx.iter().map(|f| f.detail()).collect()
    }
}

/// Tier cost as a multiple of the tower's price.
const COST: [f32; TIERS] = [0.6, 1.0, 2.4, 5.0];

/// Cost of `tier` (1-based), rounded to 5 gold.
pub fn cost(family: Family, tier: u8) -> i32 {
    let c = tower_def(family).cost as f32 * COST[tier as usize - 1];
    (c / 5.0).round() as i32 * 5
}

macro_rules! path {
    ($(($name:literal, $($fx:expr),+)),+ $(,)?) => {
        [$(Upgrade { name: $name, fx: &[$($fx),+] }),+]
    };
}

use Fx::*;

static NORMAL: [[Upgrade; TIERS]; 2] = [
    path![
        ("Heavy shot", Dmg(1.4)),
        ("Hollow points", Dmg(1.5)),
        ("Cannon", Dmg(1.6), Splash(0.8)),
        ("Siege gun", Dmg(2.2), Splash(0.5)),
    ],
    path![
        ("Quick draw", Rate(1.25)),
        ("Long barrel", Range(1.2), Rate(1.1)),
        ("Double shot", Shots(1)),
        ("Gatling", Rate(2.2)),
    ],
];
static ICE: [[Upgrade; TIERS]; 2] = [
    path![
        ("Sharp ice", Dmg(1.8)),
        ("Shatter", Splash(0.9)),
        ("Hailstorm", Dmg(1.8), Splash(0.3)),
        ("Glacier", Dmg(2.0), Rate(1.3)),
    ],
    path![
        ("Lasting chill", SlowSecs(1.0)),
        ("Cold front", Range(1.2), Splash(0.8)),
        ("Deep freeze", SlowPower(0.8)),
        ("Permafrost", SlowSecs(1.5), Splash(0.8), Rate(1.5)),
    ],
];
static FIRE: [[Upgrade; TIERS]; 2] = [
    path![
        ("Hotter flames", Burn(1.5)),
        ("Napalm", Splash(0.4), Dmg(1.3)),
        ("Wildfire", Burn(1.8), Dmg(1.5)),
        ("Inferno", Burn(2.5), Dmg(2.0)),
    ],
    path![
        ("Stoked", Rate(1.3)),
        ("Long flame", Range(1.25)),
        ("Flamethrower", Rate(1.8)),
        ("Dragon breath", Rate(1.6), Splash(0.6), Dmg(1.4)),
    ],
];
static ELECTRIC: [[Upgrade; TIERS]; 2] = [
    path![
        ("Higher voltage", Dmg(1.4)),
        ("Capacitor", Dmg(1.5)),
        ("Overload", Dmg(1.6), IgnoreResist),
        ("Thunderbolt", Dmg(2.4)),
    ],
    path![
        ("Forked arc", Chain(1)),
        ("Conductor", Range(1.2), Rate(1.15)),
        ("Chain storm", Chain(3)),
        ("Tesla coil", Chain(3), Rate(1.8)),
    ],
];
static POISON: [[Upgrade; TIERS]; 2] = [
    path![
        ("Strong toxin", Poison(1.5), PoisonCap(1.3)),
        ("Build-up", PoisonCap(1.6)),
        ("Neurotoxin", Poison(1.6), PoisonCap(1.6)),
        ("Plague", Poison(2.2), PoisonCap(2.2)),
    ],
    path![
        ("Fast drip", Rate(1.4)),
        ("Toxic cloud", Splash(1.1)),
        ("Wide spray", Range(1.25), Rate(1.4)),
        ("Miasma", Splash(0.7), Rate(1.6), PoisonCap(1.5)),
    ],
];
static ARCANE: [[Upgrade; TIERS]; 2] = [
    path![
        ("Focus", Dmg(1.4)),
        ("Pure magic", Dmg(1.3), IgnoreResist),
        ("Arcane lance", Dmg(1.6)),
        ("Annihilator", Dmg(1.8), Boss(1.4)),
    ],
    path![
        ("Far sight", Range(1.2)),
        ("Quick cast", Rate(1.35)),
        ("Twin bolts", Shots(1)),
        ("Barrage", Shots(1), Rate(1.3)),
    ],
];
static FRAGILE: [[Upgrade; TIERS]; 2] = [
    path![
        ("Sharpened", Dmg(1.4)),
        ("Giant slayer", Dmg(1.2), Boss(1.5)),
        ("Glass cannon", Dmg(1.9)),
        ("Executioner", Dmg(2.2), Boss(1.5)),
    ],
    path![
        ("Light frame", Rate(1.3)),
        ("Reach", Range(1.3)),
        ("Scavenger", Rate(1.6), Bounty(1)),
        ("Frenzy", Rate(1.8), Range(1.2)),
    ],
];

/// `tier` is 1-based.
pub fn upgrade(family: Family, path: Path, tier: u8) -> &'static Upgrade {
    let tree = match family {
        Family::Normal => &NORMAL,
        Family::Ice => &ICE,
        Family::Fire => &FIRE,
        Family::Electric => &ELECTRIC,
        Family::Poison => &POISON,
        Family::Arcane => &ARCANE,
        Family::Fragile => &FRAGILE,
    };
    &tree[path as usize][tier as usize - 1]
}
