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
    TowerDef { family: Family::Fire, cost: 30, range: 2.2, dmg: 6.0, cd: 1.0, desc: "burn 3s" },
    TowerDef { family: Family::Electric, cost: 35, range: 3.0, dmg: 7.0, cd: 1.1, desc: "chains x2" },
    TowerDef { family: Family::Poison, cost: 30, range: 2.4, dmg: 3.0, cd: 1.0, desc: "poison stacks" },
    TowerDef { family: Family::Arcane, cost: 45, range: 3.4, dmg: 10.0, cd: 1.4, desc: "pierces 50% resist" },
    TowerDef { family: Family::Fragile, cost: 20, range: 1.8, dmg: 22.0, cd: 1.6, desc: "x2 vs boss, short range" },
];

pub fn tower_def(family: Family) -> &'static TowerDef {
    &TOWER_DEFS[TOWER_DEFS.iter().position(|d| d.family == family).unwrap()]
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Path {
    None,
    Red,
    Blue,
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
    pub path: Path,
    pub levels: u8,
    pub buff: Option<Buff>,
    pub kills: u32,
    pub flash: f32,
}

impl Tower {
    pub fn new(family: Family, cell: (usize, usize)) -> Self {
        Tower {
            family,
            cell,
            cd_left: 0.0,
            path: Path::None,
            levels: 0,
            buff: None,
            kills: 0,
            flash: 0.0,
        }
    }

    pub fn upgrade_cost(&self) -> i32 {
        20 + 15 * self.levels as i32
    }

    pub fn stats(&self, time: f32, family_dmg_mult: f32) -> (f32, f32, f32) {
        let d = tower_def(self.family);
        let mut dmg = d.dmg;
        let mut rate = 1.0 / d.cd;
        let mut range = d.range;
        if self.path == Path::Red {
            dmg *= 1.0 + 0.6 * self.levels as f32;
        }
        if self.path == Path::Blue {
            let m = 1.0 + 0.15 * self.levels as f32;
            rate *= m;
            range *= m;
        }
        dmg *= family_dmg_mult;
        if let Some(b) = &self.buff {
            if time < b.until {
                dmg *= b.dmg_mult;
                rate *= b.rate_mult;
                range += b.add_range;
            }
        }
        (dmg, rate, range)
    }
}

#[derive(Clone)]
pub struct Proj {
    pub x: f32,
    pub y: f32,
    pub target: usize,
    pub speed: f32,
    pub dmg: f32,
    pub family: Family,
    pub dead: bool,
    pub chain: u8,
    pub slow: bool,
    pub burn: bool,
    pub poison: bool,
    pub pierce: bool,
    /// Extra gold if this shot (or a dot it applied) lands the kill.
    pub bounty: i32,
}

impl Proj {
    pub fn color(&self) -> &'static str {
        self.family.color()
    }
}
