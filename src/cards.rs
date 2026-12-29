#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
    /// One chosen tower, for the rest of the wave.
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

    pub fn desc(self) -> &'static str {
        match self {
            Card::Kindling => "+5 Bard health",
            Card::ChillFlame => "Bard slows nearby creeps 60s",
            Card::Overcharge => "all Yellow towers +50% dmg 45s",
            Card::PowerSurge => "+100% dmg this wave",
            Card::Farsight => "+2 range this wave",
            Card::Haste => "+100% fire rate this wave",
            Card::FrostNova => "slow all creeps 5s",
            Card::GravityWell => "halves nearby creeps' speed this wave",
            Card::GoldRush => "+2 gold/kill this wave",
        }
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

    /// Of no use while there are no creeps.
    pub fn needs_wave(self) -> bool {
        self == Card::FrostNova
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
