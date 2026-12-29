use crate::colour::match_mult;
use crate::tower::{Family, ALL_FAMILIES};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Silver,
    Red,
    Blue,
    Yellow,
    Green,
    Purple,
    Slate,
    Boss,
}

impl Kind {
    pub fn color(self) -> &'static str {
        match self {
            Kind::Silver => "#d3d9dd",
            Kind::Red => "#f4503f",
            Kind::Blue => "#4aa9f5",
            Kind::Yellow => "#ffdc2b",
            Kind::Green => "#6cc463",
            Kind::Purple => "#ab63da",
            Kind::Slate => "#6f8290",
            Kind::Boss => "#ff86bd",
        }
    }

    /// Family whose shape marks the creep, so it can be told without colour.
    pub fn family(self) -> Family {
        match self {
            Kind::Silver | Kind::Slate => Family::Silver,
            Kind::Red => Family::Red,
            Kind::Blue => Family::Blue,
            Kind::Yellow => Family::Yellow,
            Kind::Green => Family::Green,
            Kind::Purple => Family::Purple,
            Kind::Boss => Family::Pink,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Kind::Boss => 0.42,
            Kind::Slate => 0.34,
            _ => 0.28,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Silver => "Silver creep",
            Kind::Red => "Red creep",
            Kind::Blue => "Blue creep",
            Kind::Yellow => "Yellow creep",
            Kind::Green => "Green creep",
            Kind::Purple => "Purple creep",
            Kind::Slate => "Slate shell",
            Kind::Boss => "Pink boss",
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
    Def { kind: Kind::Silver, hp: 20.0, speed: 1.6, gold: 3, dmg: 1 },
    Def { kind: Kind::Red, hp: 26.0, speed: 1.6, gold: 4, dmg: 1 },
    Def { kind: Kind::Blue, hp: 26.0, speed: 1.5, gold: 4, dmg: 1 },
    Def { kind: Kind::Yellow, hp: 24.0, speed: 2.0, gold: 4, dmg: 1 },
    Def { kind: Kind::Green, hp: 30.0, speed: 1.4, gold: 4, dmg: 1 },
    Def { kind: Kind::Purple, hp: 34.0, speed: 1.5, gold: 5, dmg: 2 },
    Def { kind: Kind::Slate, hp: 55.0, speed: 1.1, gold: 6, dmg: 2 },
    Def { kind: Kind::Boss, hp: 400.0, speed: 0.8, gold: 50, dmg: 5 },
];

pub fn def(kind: Kind) -> &'static Def {
    &DEFS[DEFS.iter().position(|d| d.kind == kind).unwrap()]
}

/// Bosses shrug off part of every hit.
const BOSS_ARMOR: f32 = 0.6;

/// Damage multiplier for a tower shade against a creep.
pub fn colour_mult(kind: Kind, tower_color: &str) -> f32 {
    match_mult(tower_color, kind.color()) * if kind == Kind::Boss { BOSS_ARMOR } else { 1.0 }
}

/// Families by damage against a creep, best first, judged by a new tower's shade.
pub fn best_against(kind: Kind) -> Vec<(Family, f32)> {
    let mut v: Vec<_> =
        ALL_FAMILIES.into_iter().map(|f| (f, colour_mult(kind, f.shades()[0].1))).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darker_silver_suits_slate() {
        let shades = Family::Silver.shades().map(|(_, c)| colour_mult(Kind::Slate, c));
        assert!(shades.windows(2).all(|w| w[1] >= w[0]), "{shades:?}");
        assert!(shades[4] > 1.4 && shades[0] < 1.0, "{shades:?}");
    }

    #[test]
    fn every_colour_is_best_against_its_own_creep() {
        for kind in DEFS.iter().map(|d| d.kind) {
            let best = best_against(kind);
            // Slate is dark, so it takes an upgraded Silver tower to match it.
            if kind != Kind::Slate {
                assert_eq!(best[0].0, kind.family(), "{kind:?}: {best:?}");
            }
        }
    }
}
