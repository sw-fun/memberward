use crate::cards::Card;
use crate::upgrades::upgrade;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Family {
    White,
    Blue,
    Red,
    Yellow,
    Orange,
    Purple,
    Black,
}

pub const ALL_FAMILIES: [Family; 7] = [
    Family::White,
    Family::Blue,
    Family::Red,
    Family::Yellow,
    Family::Orange,
    Family::Purple,
    Family::Black,
];

/// Number of shades a tower goes through: one, then one per tier.
pub const SHADES: usize = 5;

impl Family {
    /// Whether its towers can shoot a pest that flies.
    pub fn anti_air(self) -> bool {
        matches!(self, Family::White | Family::Yellow | Family::Purple)
    }

    pub fn name(self) -> &'static str {
        match self {
            Family::White => "White",
            Family::Blue => "Blue",
            Family::Red => "Red",
            Family::Yellow => "Yellow",
            Family::Orange => "Orange",
            Family::Purple => "Purple",
            Family::Black => "Black",
        }
    }

    /// Names and colours from a new tower to a fully upgraded one.
    pub fn shades(self) -> &'static [(&'static str, &'static str); SHADES] {
        match self {
            Family::White => &[("Snow", "#ffffff"), ("Ivory", "#f4f0e4"), ("Alabaster", "#e9e3d4"), ("Bone", "#dcd4c0"), ("Limestone", "#cdc3ab")],
            Family::Blue => &[("Aqua", "#86d9ff"), ("Sky", "#5fbcf8"), ("Azure", "#3a9cf2"), ("Cobalt", "#2a7be4"), ("Sapphire", "#2459cf")],
            Family::Red => &[("Coral", "#ff7f6a"), ("Scarlet", "#ff6248"), ("Cherry", "#f03c34"), ("Crimson", "#d81f35"), ("Ruby", "#b51230")],
            Family::Yellow => &[("Lemon", "#ffee62"), ("Canary", "#ffe83c"), ("Gold", "#ffd21a"), ("Saffron", "#f5c400"), ("Topaz", "#dfae00")],
            Family::Orange => &[("Apricot", "#ffa45c"), ("Tangerine", "#ff9040"), ("Pumpkin", "#f77a1e"), ("Copper", "#dd6413"), ("Rust", "#b84d0e")],
            Family::Purple => &[("Lilac", "#d6abf0"), ("Orchid", "#bf80e3"), ("Violet", "#a157d4"), ("Amethyst", "#843abf"), ("Indigo", "#6527a5")],
            Family::Black => &[("Ash", "#6a6870"), ("Charcoal", "#55535b"), ("Soot", "#403e46"), ("Raven", "#2b2930"), ("Obsidian", "#17161b")],
        }
    }

    /// The colour that stands for the family in menus and markers.
    pub fn color(self) -> &'static str {
        self.shades()[1].1
    }

    /// Lines on the family's shapes: dark, or light where the shape is dark.
    pub fn edge(self) -> &'static str {
        if self == Family::Black { "#cdc6d8" } else { "#14100e" }
    }

    /// `shade` for use as text or a thin line on the dark page.
    pub fn ink(self, shade: &'static str) -> &'static str {
        if self == Family::Black { "#b3adbf" } else { shade }
    }

    /// The family's picture in `art/`.
    pub fn picture(self) -> &'static str {
        match self {
            Family::White => "art/tower-white.webp",
            Family::Blue => "art/tower-blue.webp",
            Family::Red => "art/tower-red.webp",
            Family::Yellow => "art/tower-yellow.webp",
            Family::Orange => "art/tower-orange.webp",
            Family::Purple => "art/tower-purple.webp",
            Family::Black => "art/tower-black.webp",
        }
    }

    /// Outline in a 24 by 24 box, so a family can be told without its colour.
    pub fn shape(self) -> &'static str {
        match self {
            Family::White => "M4 4H20V20H4Z",
            Family::Blue => "M12 2L21 7V17L12 22L3 17V7Z",
            Family::Red => "M12 1C13 6 20 9 20 15A8 8 0 0 1 4 15C4 11 7 10 8 6C10 7 10 9 11 10C12 7 12 4 12 1Z",
            Family::Yellow => "M12 1L14.5 8L21 4L17 10.5L23 13L16.5 14.5L18 21L12 17L6 21L7.5 14.5L1 13L7 10.5L3 4L9.5 8Z",
            Family::Orange => "M12 3C16 1 21 4 20 9C23 12 22 18 17 18C16 22 9 23 7 19C2 19 1 13 4 10C3 5 8 1 12 3Z",
            Family::Purple => "M12 1L22 12L12 23L2 12Z",
            Family::Black => "M13 1L19 15L12 23L6 13Z",
        }
    }

    /// Lines drawn on the shape, in the same box.
    pub fn texture(self) -> &'static str {
        match self {
            Family::White => "M4 9.5H20M4 14.5H20",
            Family::Blue => "M12 2V22M3 7L21 17M21 7L3 17",
            Family::Red => "M12 11C15 14 15 17 12 19C9 17 9 14 12 11Z",
            Family::Yellow => "M13 7L10 12H14L11 17",
            Family::Orange => "M7 9a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0M14 8a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0M10 14a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0M15.5 13.5a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0",
            Family::Purple => "M12 7L16.5 12L12 17L7.5 12Z",
            Family::Black => "M13 1L12 23M6 13L19 15",
        }
    }
}

#[derive(Clone, Copy)]
pub struct TowerDef {
    pub family: Family,
    pub cost: i32,
    pub range: f32,
    pub dmg: f32,
    pub cd: f32,
    pub desc: &'static str,
}

pub const TOWER_DEFS: [TowerDef; 7] = [
    TowerDef { family: Family::White, cost: 15, range: 2.6, dmg: 7.5, cd: 0.9, desc: "baseline dps · hits flying" },
    TowerDef { family: Family::Blue, cost: 25, range: 2.4, dmg: 6.5, cd: 0.9, desc: "slows 60%" },
    TowerDef { family: Family::Red, cost: 25, range: 2.5, dmg: 10.0, cd: 0.9, desc: "splash + burn 3s" },
    TowerDef { family: Family::Yellow, cost: 35, range: 3.0, dmg: 10.0, cd: 0.9, desc: "chains x2 · hits flying" },
    TowerDef { family: Family::Orange, cost: 25, range: 2.8, dmg: 8.0, cd: 0.8, desc: "poison stacks" },
    TowerDef { family: Family::Purple, cost: 40, range: 3.1, dmg: 21.0, cd: 1.2, desc: "halves colour mismatch · hits flying" },
    TowerDef { family: Family::Black, cost: 20, range: 2.0, dmg: 28.0, cd: 1.6, desc: "x2 vs boss, short range" },
];

pub fn tower_def(family: Family) -> &'static TowerDef {
    &TOWER_DEFS[TOWER_DEFS.iter().position(|d| d.family == family).unwrap()]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Path {
    Power,
    Reach,
}

impl Path {
    pub fn other(self) -> Path {
        match self {
            Path::Power => Path::Reach,
            Path::Reach => Path::Power,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Path::Power => "Power",
            Path::Reach => "Reach",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Path::Power => "#ff9a3c",
            Path::Reach => "#4dd0c4",
        }
    }
}

/// What one shot does when it lands.
#[derive(Clone, Copy)]
pub struct Hit {
    pub family: Family,
    /// Shade of the tower that fired, which sets damage per creep.
    pub color: &'static str,
    pub dmg: f32,
    /// Radius around the target that also gets hit.
    pub splash: f32,
    /// How many nearby creeps an arc jumps to.
    pub chain: u8,
    /// Speed multiplier while slowed; 1 means no slow.
    pub slow_factor: f32,
    pub slow_secs: f32,
    pub burn_dps: f32,
    /// Poison dps added per hit, up to the cap.
    pub poison_dps: f32,
    pub poison_cap: f32,
    /// Share of the penalty for a poor colour match that is ignored.
    pub ignore_resist: f32,
    pub boss_mult: f32,
    /// Extra gold if this shot (or a dot it applied) lands the kill.
    pub bounty: i32,
}

#[derive(Clone, Copy)]
pub struct Stats {
    pub hit: Hit,
    pub rate: f32,
    pub range: f32,
    /// Targets fired at per volley.
    pub shots: u8,
}

impl Stats {
    pub fn base(family: Family) -> Self {
        let d = tower_def(family);
        let mut hit = Hit {
            family,
            color: family.shades()[0].1,
            dmg: d.dmg,
            splash: 0.0,
            chain: 0,
            slow_factor: 1.0,
            slow_secs: 0.0,
            burn_dps: 0.0,
            poison_dps: 0.0,
            poison_cap: 0.0,
            ignore_resist: 0.0,
            boss_mult: 1.0,
            bounty: 0,
        };
        match family {
            Family::White => {}
            Family::Blue => {
                hit.slow_factor = 0.4;
                hit.slow_secs = 1.5;
            }
            Family::Red => {
                hit.burn_dps = 8.0;
                hit.splash = 0.8;
            }
            Family::Yellow => hit.chain = 2,
            Family::Orange => {
                hit.poison_dps = 8.0;
                hit.poison_cap = 48.0;
            }
            Family::Purple => hit.ignore_resist = 0.5,
            Family::Black => hit.boss_mult = 2.0,
        }
        Stats { hit, rate: 1.0 / d.cd, range: d.range, shots: 1 }
    }

    /// Scales everything that hurts: the hit and its burn or poison.
    pub fn scale_dmg(&mut self, m: f32) {
        self.hit.dmg *= m;
        self.hit.burn_dps *= m;
        self.hit.poison_dps *= m;
        self.hit.poison_cap *= m;
    }
}

#[derive(Clone)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Tower {
    pub family: Family,
    pub cell: (usize, usize),
    pub cd_left: f32,
    /// Upgrades bought on the power and reach paths.
    pub tiers: [u8; 2],
    /// Gold put in, for the sale price.
    pub spent: i32,
    /// Cards at work on it, and until when.
    pub temporary: Vec<(Card, f32)>,
}

impl Tower {
    pub fn new(family: Family, cell: (usize, usize)) -> Self {
        Tower {
            family,
            cell,
            cd_left: 0.0,
            tiers: [0, 0],
            spent: tower_def(family).cost,
            temporary: Vec::new(),
        }
    }

    /// Highest tier on either path; the look of the tower follows it.
    pub fn rank(&self) -> usize {
        self.tiers[0].max(self.tiers[1]) as usize
    }

    /// Name and colour of its current shade.
    pub fn shade(&self) -> (&'static str, &'static str) {
        self.family.shades()[self.rank()]
    }

    pub fn sale_price(&self) -> i32 {
        self.spent / 2
    }

    /// Stats from upgrades and card buffs, before boost tiles.
    pub fn stats(&self) -> Stats {
        let mut s = Stats::base(self.family);
        s.hit.color = self.shade().1;
        for path in [Path::Power, Path::Reach] {
            for tier in 1..=self.tiers[path as usize] {
                for fx in upgrade(self.family, path, tier).fx {
                    fx.apply(&mut s);
                }
            }
        }
        for (card, _) in &self.temporary {
            match card {
                Card::PowerSurge => s.scale_dmg(2.0),
                Card::Haste => s.rate *= 2.0,
                Card::Farsight => s.range += 2.0,
                _ => {}
            }
        }
        s
    }
}

#[derive(Clone)]
pub struct Proj {
    pub x: f32,
    pub y: f32,
    pub target: usize,
    pub speed: f32,
    pub dead: bool,
    pub hit: Hit,
}

impl Proj {
    pub fn color(&self) -> &'static str {
        self.hit.color
    }
}
