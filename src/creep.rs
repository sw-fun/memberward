use crate::colour::match_mult;
use crate::tower::{Family, ALL_FAMILIES};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Kind {
    White,
    Red,
    Blue,
    Yellow,
    Orange,
    Purple,
    Slate,
    Boss,
}

impl Kind {
    pub fn color(self) -> &'static str {
        match self {
            Kind::White => "#f1eee6",
            Kind::Red => "#f4503f",
            Kind::Blue => "#4aa9f5",
            Kind::Yellow => "#ffdc2b",
            Kind::Orange => "#ff9226",
            Kind::Purple => "#ab63da",
            Kind::Slate => "#5b6470",
            Kind::Boss => "#3a3442",
        }
    }

    /// Family whose shape marks the creep, so it can be told without colour.
    pub fn family(self) -> Family {
        match self {
            Kind::White => Family::White,
            Kind::Red => Family::Red,
            Kind::Blue => Family::Blue,
            Kind::Yellow => Family::Yellow,
            Kind::Orange => Family::Orange,
            Kind::Purple => Family::Purple,
            Kind::Slate | Kind::Boss => Family::Black,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Kind::Boss => 0.42,
            Kind::Slate => 0.34,
            _ => 0.28,
        }
    }

    /// Wings, caps or shell, in a 48 by 48 box. They show around the round
    /// body, which has a radius of 14 and carries the family's shape.
    pub fn wings(self) -> &'static str {
        match self {
            Kind::White => "M17 13C17 4 31 4 31 13Z",
            Kind::Red => "M10 17L1 9L13 12L14 1L22 11L33 1L33 12L47 11L38 20L47 31L36 33L36 46L26 37L15 47L14 35L1 36L11 27Z",
            Kind::Blue => "M21 18L3 3L0 25L13 30L5 44L22 37ZM27 18L45 3L48 25L35 30L43 44L26 37Z",
            Kind::Yellow => "M12 28L24 48L36 28Z",
            Kind::Orange => "M0 17C0 4 20 4 20 17ZM28 13C28 0 48 0 48 13ZM29 46C29 34 48 34 48 46ZM1 42C1 32 17 32 17 42Z",
            Kind::Purple => "M20 12L24 0L28 12ZM19 17C2 14 0 30 5 45L21 37ZM29 17C46 14 48 30 43 45L27 37Z",
            Kind::Slate => "M24 4C41 4 47 15 47 26C47 39 37 46 24 46C11 46 1 39 1 26C1 15 7 4 24 4Z",
            Kind::Boss => "M13 11L10 -2L18 5L24 -4L30 5L38 -2L35 11ZM11 29C5 46 14 54 24 54C34 54 43 46 37 29Z",
        }
    }

    /// Legs, feelers and threads, drawn as lines in the same box.
    pub fn legs(self) -> &'static str {
        match self {
            Kind::White => "M12 17L3 11M10 24H0M12 31L3 38M36 17L45 11M38 24H48M36 31L45 38M20 7L15 0M28 7L33 0",
            Kind::Red => "",
            Kind::Blue => "M21 11L15 2M27 11L33 2",
            Kind::Yellow => "M12 27L2 16L4 42M36 27L46 16L44 42M20 11L16 1M28 11L32 1",
            Kind::Orange => "M10 17L16 22M38 13L32 18M38 34L32 30M9 32L15 29",
            Kind::Purple => "M12 20L4 12M36 20L44 12",
            Kind::Slate => "M24 4V11M9 11L14 16M39 11L34 16M9 40L14 34M39 40L34 34M24 46V38",
            Kind::Boss => "M12 17L2 11M10 24H-2M12 31L1 37M36 17L46 11M38 24H50M36 31L47 37",
        }
    }

    /// The colour's name, for tooltips.
    pub fn colour_name(self) -> &'static str {
        if self == Kind::Slate { "Slate" } else { self.family().name() }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::White => "Termite",
            Kind::Red => "Fire blight",
            Kind::Blue => "Winter moth",
            Kind::Yellow => "Leafhopper",
            Kind::Orange => "Honey fungus",
            Kind::Purple => "Lanternfly",
            Kind::Slate => "Scale insect",
            Kind::Boss => "Termite queen",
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
    Def { kind: Kind::White, hp: 20.0, speed: 1.6, gold: 3, dmg: 1 },
    Def { kind: Kind::Red, hp: 26.0, speed: 1.6, gold: 4, dmg: 1 },
    Def { kind: Kind::Blue, hp: 26.0, speed: 1.5, gold: 4, dmg: 1 },
    Def { kind: Kind::Yellow, hp: 24.0, speed: 2.0, gold: 4, dmg: 1 },
    Def { kind: Kind::Orange, hp: 30.0, speed: 1.4, gold: 4, dmg: 1 },
    Def { kind: Kind::Purple, hp: 34.0, speed: 1.5, gold: 5, dmg: 2 },
    Def { kind: Kind::Slate, hp: 55.0, speed: 1.1, gold: 6, dmg: 2 },
    Def { kind: Kind::Boss, hp: 400.0, speed: 0.8, gold: 50, dmg: 5 },
];

pub fn def(kind: Kind) -> &'static Def {
    &DEFS[DEFS.iter().position(|d| d.kind == kind).unwrap()]
}

/// How fast a flying pest hops on once it has been hit, for each of its speed on the wing.
pub const HOP_SLOW: f32 = 0.55;
/// Towers of two colours on one flying pest do this much more damage to it.
pub const SYNERGY: f32 = 1.5;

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
#[derive(serde::Serialize, serde::Deserialize)]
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
    /// Seconds left of its fall from a flying portal. It does not walk till it lands.
    pub drop: f32,
    /// It flies straight at the Bard, over every shape. Only some towers reach it.
    pub fly: bool,
    /// A flying one that has been hit: it hops on, slower, and any tower reaches it.
    pub hop: bool,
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
            drop: 0.0,
            fly: false,
            hop: false,
            hit_by: 0,
        }
    }

    pub fn effective_speed(&self, time: f32) -> f32 {
        let mut s = def(self.kind).speed * self.speed_mult;
        if time < self.slow_until {
            s *= self.slow_factor;
        }
        if self.hop {
            s *= HOP_SLOW;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darker_black_suits_bosses() {
        let shades = Family::Black.shades().map(|(_, c)| colour_mult(Kind::Boss, c));
        assert!(shades[2] > shades[0], "{shades:?}");
    }

    #[test]
    fn every_colour_is_best_against_its_own_creep() {
        for kind in DEFS.iter().map(|d| d.kind) {
            let best = best_against(kind);
            assert_eq!(best[0].0, kind.family(), "{kind:?}: {best:?}");
        }
    }
}
