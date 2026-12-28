use crate::tower::Family;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Normal,
    Fire,
    Ice,
    Electric,
    Poison,
    Arcane,
    Armored,
    Boss,
}

impl Kind {
    pub fn color(self) -> &'static str {
        match self {
            Kind::Normal => "#cfd8dc",
            Kind::Fire => "#ff7043",
            Kind::Ice => "#4fc3f7",
            Kind::Electric => "#ffee58",
            Kind::Poison => "#9ccc65",
            Kind::Arcane => "#ba68c8",
            Kind::Armored => "#90a4ae",
            Kind::Boss => "#ef5350",
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Kind::Boss => 0.42,
            Kind::Armored => 0.34,
            _ => 0.28,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Normal => "Creep",
            Kind::Fire => "Fireling",
            Kind::Ice => "Frostbite",
            Kind::Electric => "Spark",
            Kind::Poison => "Venomling",
            Kind::Arcane => "Wardling",
            Kind::Armored => "Shellback",
            Kind::Boss => "Boss",
        }
    }
}

pub struct Def {
    pub kind: Kind,
    pub hp: f32,
    pub speed: f32,
    pub gold: i32,
    pub dmg: i32,
}

pub const DEFS: [Def; 8] = [
    Def { kind: Kind::Normal, hp: 20.0, speed: 1.6, gold: 3, dmg: 1 },
    Def { kind: Kind::Fire, hp: 26.0, speed: 1.6, gold: 4, dmg: 1 },
    Def { kind: Kind::Ice, hp: 26.0, speed: 1.5, gold: 4, dmg: 1 },
    Def { kind: Kind::Electric, hp: 24.0, speed: 2.0, gold: 4, dmg: 1 },
    Def { kind: Kind::Poison, hp: 30.0, speed: 1.4, gold: 4, dmg: 1 },
    Def { kind: Kind::Arcane, hp: 34.0, speed: 1.5, gold: 5, dmg: 2 },
    Def { kind: Kind::Armored, hp: 55.0, speed: 1.1, gold: 6, dmg: 2 },
    Def { kind: Kind::Boss, hp: 400.0, speed: 0.8, gold: 50, dmg: 5 },
];

pub fn def(kind: Kind) -> &'static Def {
    &DEFS[DEFS.iter().position(|d| d.kind == kind).unwrap()]
}

pub fn resist_mult(kind: Kind, family: Family) -> f32 {
    match (kind, family) {
        (Kind::Fire, Family::Fire) => 0.5,
        (Kind::Fire, Family::Ice) => 1.5,
        (Kind::Fire, Family::Fragile) => 1.25,
        (Kind::Ice, Family::Ice) => 0.5,
        (Kind::Ice, Family::Fire) => 1.5,
        (Kind::Ice, Family::Fragile) => 1.25,
        (Kind::Electric, Family::Electric) => 0.5,
        (Kind::Electric, Family::Arcane) => 1.5,
        (Kind::Poison, Family::Poison) => 0.5,
        (Kind::Poison, Family::Arcane) => 1.5,
        (Kind::Arcane, Family::Arcane) => 0.5,
        (Kind::Arcane, Family::Poison) => 1.5,
        (Kind::Armored, Family::Normal) => 0.5,
        (Kind::Armored, Family::Fragile) => 0.75,
        (Kind::Armored, Family::Electric) => 1.5,
        (Kind::Boss, Family::Fragile) => 1.2,
        (Kind::Boss, _) => 0.6,
        _ => 1.0,
    }
}

#[derive(Clone)]
pub struct Creep {
    pub kind: Kind,
    pub hp: f32,
    pub max_hp: f32,
    pub x: f32,
    pub y: f32,
    pub slow_until: f32,
    pub slow_factor: f32,
    pub burn_dps: f32,
    pub burn_until: f32,
    pub poison_dps: f32,
    pub poison_until: f32,
    pub attacking: Option<(usize, usize)>,
    pub attack_cd: f32,
    pub flash: f32,
    /// Extra gold on death, set by the last tower to hit this creep.
    pub bounty: i32,
    /// Tougher version worth double gold and xp.
    pub elite: bool,
    pub speed_mult: f32,
    /// Bit per tower family that has hit this creep, for mastery.
    pub hit_by: u8,
}

impl Creep {
    pub fn new(kind: Kind, x: f32, y: f32, hp_mult: f32) -> Self {
        let d = def(kind);
        let hp = d.hp * hp_mult;
        Creep {
            kind,
            hp,
            max_hp: hp,
            x,
            y,
            slow_until: 0.0,
            slow_factor: 1.0,
            burn_dps: 0.0,
            burn_until: 0.0,
            poison_dps: 0.0,
            poison_until: 0.0,
            attacking: None,
            attack_cd: 0.0,
            flash: 0.0,
            bounty: 0,
            elite: false,
            speed_mult: 1.0,
            hit_by: 0,
        }
    }

    pub fn effective_speed(&self, time: f32) -> f32 {
        let mut s = def(self.kind).speed * self.speed_mult;
        if time < self.slow_until {
            s *= self.slow_factor;
        }
        s
    }
}
