use crate::upgrades::upgrade;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Normal,
    Ice,
    Fire,
    Electric,
    Poison,
    Arcane,
    Fragile,
}

pub const ALL_FAMILIES: [Family; 7] = [
    Family::Normal,
    Family::Ice,
    Family::Fire,
    Family::Electric,
    Family::Poison,
    Family::Arcane,
    Family::Fragile,
];

impl Family {
    /// "a" or "an", to go before the name.
    pub fn article(self) -> &'static str {
        if self.name().starts_with(['A', 'E', 'I']) { "an" } else { "a" }
    }

    pub fn name(self) -> &'static str {
        match self {
            Family::Normal => "Normal",
            Family::Ice => "Ice",
            Family::Fire => "Fire",
            Family::Electric => "Electric",
            Family::Poison => "Poison",
            Family::Arcane => "Arcane",
            Family::Fragile => "Fragile",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Family::Normal => "#e0e0e0",
            Family::Ice => "#64b5f6",
            Family::Fire => "#ff7043",
            Family::Electric => "#ffeb3b",
            Family::Poison => "#8bc34a",
            Family::Arcane => "#ab47bc",
            Family::Fragile => "#f06292",
        }
    }

    pub fn letter(self) -> &'static str {
        match self {
            Family::Normal => "N",
            Family::Ice => "I",
            Family::Fire => "F",
            Family::Electric => "E",
            Family::Poison => "P",
            Family::Arcane => "A",
            Family::Fragile => "G",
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
    TowerDef { family: Family::Normal, cost: 15, range: 2.6, dmg: 8.0, cd: 0.9, desc: "baseline dps" },
    TowerDef { family: Family::Ice, cost: 25, range: 2.4, dmg: 5.0, cd: 0.9, desc: "slows 60%" },
    TowerDef { family: Family::Fire, cost: 25, range: 2.5, dmg: 10.0, cd: 0.9, desc: "splash + burn 3s" },
    TowerDef { family: Family::Electric, cost: 35, range: 3.0, dmg: 10.0, cd: 0.9, desc: "chains x2" },
    TowerDef { family: Family::Poison, cost: 25, range: 2.8, dmg: 6.0, cd: 0.8, desc: "poison stacks" },
    TowerDef { family: Family::Arcane, cost: 40, range: 3.1, dmg: 23.0, cd: 1.2, desc: "pierces 50% resist" },
    TowerDef { family: Family::Fragile, cost: 20, range: 1.8, dmg: 22.0, cd: 1.6, desc: "x2 vs boss, short range" },
];

pub fn tower_def(family: Family) -> &'static TowerDef {
    &TOWER_DEFS[TOWER_DEFS.iter().position(|d| d.family == family).unwrap()]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Path {
    Red,
    Blue,
}

impl Path {
    pub fn other(self) -> Path {
        match self {
            Path::Red => Path::Blue,
            Path::Blue => Path::Red,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Path::Red => "Red",
            Path::Blue => "Blue",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Path::Red => "#e53935",
            Path::Blue => "#1e88e5",
        }
    }
}

/// What one shot does when it lands.
#[derive(Clone, Copy)]
pub struct Hit {
    pub family: Family,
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
    /// Share of a creep's resistance that is ignored.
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
            Family::Normal => {}
            Family::Ice => {
                hit.slow_factor = 0.4;
                hit.slow_secs = 1.5;
            }
            Family::Fire => {
                hit.burn_dps = 8.0;
                hit.splash = 0.8;
            }
            Family::Electric => hit.chain = 2,
            Family::Poison => {
                hit.poison_dps = 8.0;
                hit.poison_cap = 48.0;
            }
            Family::Arcane => hit.ignore_resist = 0.5,
            Family::Fragile => hit.boss_mult = 2.0,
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
pub struct Buff {
    pub dmg_mult: f32,
    pub rate_mult: f32,
    pub add_range: f32,
    pub until: f32,
}

#[derive(Clone)]
pub struct Tower {
    pub family: Family,
    pub cell: (usize, usize),
    pub cd_left: f32,
    /// Upgrades bought on the red and blue paths.
    pub tiers: [u8; 2],
    /// Gold put in, for the sale price.
    pub spent: i32,
    pub buff: Option<Buff>,
}

impl Tower {
    pub fn new(family: Family, cell: (usize, usize)) -> Self {
        Tower {
            family,
            cell,
            cd_left: 0.0,
            tiers: [0, 0],
            spent: tower_def(family).cost,
            buff: None,
        }
    }

    pub fn sale_price(&self) -> i32 {
        self.spent / 2
    }

    /// Stats from upgrades and card buffs, before boost tiles.
    pub fn stats(&self, time: f32) -> Stats {
        let mut s = Stats::base(self.family);
        for path in [Path::Red, Path::Blue] {
            for tier in 1..=self.tiers[path as usize] {
                for fx in upgrade(self.family, path, tier).fx {
                    fx.apply(&mut s);
                }
            }
        }
        if let Some(b) = self.buff.as_ref().filter(|b| time < b.until) {
            s.scale_dmg(b.dmg_mult);
            s.rate *= b.rate_mult;
            s.range += b.add_range;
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
        self.hit.family.color()
    }
}
