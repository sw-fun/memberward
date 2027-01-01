//! The Grimoire: what is known about the Bard, its pests and its defences.
//! The words are here; the page draws them.

use crate::creep::{Kind, DEFS};
use crate::tower::Family;
use crate::waves;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chapter {
    Bard,
    Pests,
    Towers,
    Markers,
    Cards,
    Board,
}

pub const CHAPTERS: [Chapter; 6] =
    [Chapter::Bard, Chapter::Pests, Chapter::Towers, Chapter::Markers, Chapter::Cards, Chapter::Board];

impl Chapter {
    pub fn name(self) -> &'static str {
        match self {
            Chapter::Bard => "The Bard",
            Chapter::Pests => "Pests",
            Chapter::Towers => "Towers",
            Chapter::Markers => "Markers",
            Chapter::Cards => "Cards",
            Chapter::Board => "The board",
        }
    }

    /// A few words under the heading.
    pub fn intro(self) -> &'static str {
        match self {
            Chapter::Bard => "The last singer, and the reason for all the rest.",
            Chapter::Pests => "A page is written when its pest is first met. Colour matters: a tower hits a pest of its own colour for up to half again as much, and one far from its colour for as little as half.",
            Chapter::Towers => "Towers stand on shapes. Each has a Power and a Reach path of four upgrades; the third on one path closes the other after its second.",
            Chapter::Markers => "Squares of the board, and some squares of a shape, carry a marker. It helps the tower built on it.",
            Chapter::Cards => "Each cleared wave brings a card, six at most. Those that last a while run down only during waves.",
            Chapter::Board => "The board has a front and a side, and it does not hold still.",
        }
    }
}

/// What is told of a pest once it was met.
pub fn pest(kind: Kind) -> &'static str {
    match kind {
        Kind::White => "Pale and many. Each one is weak; the trouble is that there is always another.",
        Kind::Red => "Less a creature than a sickness of the bark. It creeps like a slow flame and leaves the wood scorched.",
        Kind::Blue => "It comes with the frost, on soft dusty wings, hungry for young bark.",
        Kind::Yellow => "Small, bright and the quickest of them all. It is past a slow tower before the tower has turned.",
        Kind::Orange => "It spreads under the bark in threads. Slow to arrive and slow to die.",
        Kind::Purple => "Handsome wings, and a bite that costs the Bard double.",
        Kind::Slate => "It hides under a shell like a small shield. Slow, and very hard to crack.",
        Kind::Boss => "The mother of the pale host. She shrugs off part of every blow, and what she takes from the Bard is not soon mended.",
    }
}

pub fn tower(family: Family) -> &'static str {
    match family {
        Family::White => "A plain watchtower of pale stone. It asks little and misses nothing.",
        Family::Blue => "A cold keep by the water. What it strikes goes on slowly, stiff with frost.",
        Family::Red => "A beacon tower. Its fire catches all that stand close together, and keeps burning.",
        Family::Yellow => "A bell tower that lightning found once. Now its bolt leaps from one pest to the next.",
        Family::Orange => "An apothecary's turret. Every hit adds to the poison already at work.",
        Family::Purple => "A stargazer's tower. It minds the colour of a pest less than the others do.",
        Family::Black => "A squat gatehouse of dark stone. It does not reach far, and it hits a queen twice as hard.",
    }
}

/// What is told of the Crescendo, the last stand against a queen.
pub const CRESCENDO: &str = "A tall pale tower under a red flag, bought like any other and set on a shape. All seven colours sound in it at once, it strikes queens alone, and it stands for one wave only.";

/// What is told of pests that fly, a paragraph at a time.
pub const FLYING: [&str; 4] = [
    "In the wave before each queen some Lanternflies take to the air. They fly straight at the Bard, over every shape, so no wall turns them.",
    "Only White, Yellow and Purple towers reach one on the wing. The first hit brings it down to a hop: it keeps its straight line, at little more than half its speed, and from then on any tower reaches it.",
    "Towers of two colours on one of them do half as much damage again.",
    "No upgrade is made for them alone. On a White, Yellow or Purple tower every upgrade counts against them, and range counts most: they pass through a tower's reach once and do not queue along a path. Splash, slow, burn and poison from the other towers touch them only once they hop.",
];

/// How a tower stands to pests that fly.
pub fn against_flying(family: Family) -> &'static str {
    if family.anti_air() { "reaches them on the wing" } else { "only once they hop" }
}

/// The wave that first brings a pest.
pub fn first_wave(kind: Kind) -> u32 {
    (1..=waves::WIN_WAVE).find(|w| waves::summary(*w).iter().any(|(k, _)| *k == kind)).unwrap_or(waves::WIN_WAVE)
}

/// One bit for each pest, in the order of `DEFS`, for remembering which were met.
pub fn bit(kind: Kind) -> u16 {
    1 << DEFS.iter().position(|d| d.kind == kind).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tower::ALL_FAMILIES;

    #[test]
    fn every_page_has_words_of_its_own_and_none_borrowed() {
        let texts: Vec<&str> = DEFS.iter().map(|d| pest(d.kind))
            .chain(ALL_FAMILIES.into_iter().map(tower))
            .chain(CHAPTERS.into_iter().map(Chapter::intro))
            .chain(FLYING)
            .chain([CRESCENDO])
            .collect();
        for (i, t) in texts.iter().enumerate() {
            assert!(t.len() > 30 && t.ends_with('.') && !texts[..i].contains(t), "{t}");
            let low = t.to_lowercase();
            for word in ["tree", "groot", " ent ", "bird", "lizard", "mammal", "flora"] {
                assert!(!low.contains(word), "{word} in: {t}");
            }
        }
    }

    #[test]
    fn every_pest_comes_in_some_wave_and_has_its_own_bit() {
        let mut seen = 0;
        for d in &DEFS {
            let wave = first_wave(d.kind);
            assert!(waves::summary(wave).iter().any(|(k, _)| *k == d.kind), "{:?} never comes", d.kind);
            assert_eq!(seen & bit(d.kind), 0);
            seen |= bit(d.kind);
        }
        // The page on flying pests names the towers that reach them, and no others.
        for f in ALL_FAMILIES {
            assert_eq!(FLYING[1].split(" towers").next().unwrap().contains(f.name()), f.anti_air(), "{f:?}");
            assert_eq!(against_flying(f) == "reaches them on the wing", f.anti_air());
        }
        assert_eq!(first_wave(Kind::White), 1);
        assert_eq!(first_wave(Kind::Boss), 5);
    }
}
