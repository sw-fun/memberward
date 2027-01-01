//! The Crescendo: a last stand against bosses. All seven colours at once,
//! for one wave.

/// For tuning the balance: the price, how hard and how often it strikes.
pub const COST: i32 = 75;
/// Share of a boss's full health that each shot takes, whatever its armour.
pub const SHARE: f32 = 0.06;
/// Seconds between shots, and before the first.
pub const RELOAD: f32 = 1.5;

/// How many may stand at once in the endless wave. Other waves have one.
pub const ENDLESS_STANDS: usize = 4;

/// How long a shot is drawn.
pub const SHOT_SECS: f32 = 0.4;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Crescendo {
    pub cell: (usize, usize),
    /// Seconds until it can shoot.
    pub cd: f32,
    /// Where the last shot went, and when.
    pub shot: Option<((f32, f32), f32)>,
}

impl Crescendo {
    pub fn new(cell: (usize, usize)) -> Self {
        Crescendo { cell, cd: RELOAD, shot: None }
    }
}

/// A lyre, in a 24 by 24 box: its frame, and its bar and strings.
pub const FRAME: &str = "M5 2C2 9 4 15 8 17H9V19H7V22H17V19H15V17H16C20 15 22 9 19 2L16 3C18 9 17 12 14.5 14H9.5C7 12 6 9 8 3Z";
pub const STRINGS: &str = "M6.5 6H17.5M10 6V14M12 6V14M14 6V14";
