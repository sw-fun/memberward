#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Card {
    Kindling,
    ChillFlame,
    Overcharge,
    PowerSurge,
    Farsight,
    Haste,
    FrostNova,
    GravityWell,
    GoldRush,
}

/// What a card acts on; the sidebar keeps these apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// All creeps, all kills or all towers of a colour.
    Everything,
    /// One chosen tower, for a while.
    Tower,
    Bard,
}

pub const ALL_CARDS: [Card; 9] = [
    Card::Kindling,
    Card::ChillFlame,
    Card::Overcharge,
    Card::PowerSurge,
    Card::Farsight,
    Card::Haste,
    Card::FrostNova,
    Card::GravityWell,
    Card::GoldRush,
];

impl Card {
    pub fn name(self) -> &'static str {
        match self {
            Card::Kindling => "Ballad",
            Card::ChillFlame => "Lullaby",
            Card::Overcharge => "Overcharge",
            Card::PowerSurge => "Power Surge",
            Card::Farsight => "Farsight",
            Card::Haste => "Haste",
            Card::FrostNova => "Frost Nova",
            Card::GravityWell => "Gravity Well",
            Card::GoldRush => "Gold Rush",
        }
    }

    /// How long it works, in seconds; none if it is instant or lasts for the
    /// wave. For tuning the balance: the texts follow.
    pub fn secs(self) -> Option<f32> {
        match self {
            Card::ChillFlame => Some(60.0),
            Card::Overcharge => Some(45.0),
            Card::PowerSurge | Card::Farsight | Card::Haste => Some(20.0),
            Card::GravityWell => Some(12.0),
            Card::FrostNova => Some(5.0),
            Card::Kindling | Card::GoldRush => None,
        }
    }

    /// What it does, without how long.
    pub fn effect(self) -> &'static str {
        match self {
            Card::Kindling => "+5 Bard health",
            Card::ChillFlame => "Bard slows nearby creeps",
            Card::Overcharge => "all Yellow towers +50% dmg",
            Card::PowerSurge => "+100% dmg",
            Card::Farsight => "+2 range",
            Card::Haste => "+100% fire rate",
            Card::FrostNova => "slow all creeps",
            Card::GravityWell => "aura slows creeps",
            Card::GoldRush => "+2 gold/kill this wave",
        }
    }

    pub fn desc(self) -> String {
        self.secs().map_or(self.effect().into(), |s| format!("{} {s}s", self.effect()))
    }

    pub fn group(self) -> Group {
        match self {
            Card::Overcharge | Card::FrostNova | Card::GoldRush => Group::Everything,
            Card::PowerSurge | Card::Farsight | Card::Haste | Card::GravityWell => Group::Tower,
            Card::Kindling | Card::ChillFlame => Group::Bard,
        }
    }

    pub fn needs_tower(self) -> bool {
        self.group() == Group::Tower
    }

    pub fn color(self) -> &'static str {
        match self {
            Card::Kindling => "#ff8a65",
            Card::ChillFlame => "#81d4fa",
            Card::Overcharge => "#fff176",
            Card::PowerSurge => "#e57373",
            Card::Farsight => "#4fc3f7",
            Card::Haste => "#ffb74d",
            Card::FrostNova => "#b3e5fc",
            Card::GravityWell => "#ce93d8",
            Card::GoldRush => "#ffd54f",
        }
    }
}
