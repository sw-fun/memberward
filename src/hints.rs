//! A short word of advice the first time something new comes up. Which one
//! applies follows from the game; which were told already is the page's to
//! remember.

use crate::creep::{self, Kind};
use crate::crescendo;
use crate::game::{Change, Game, Phase, BARD_MAX_HP};

/// At this health or less the Bard is weak.
pub const WEAK: i32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hint {
    Weak,
    Board(Change),
    Boss,
    Entrances,
    Cards,
}

impl Hint {
    /// Remembers that it was told.
    pub fn key(self) -> &'static str {
        match self {
            Hint::Weak => "weak",
            Hint::Board(c) => c.key(),
            Hint::Boss => "boss",
            Hint::Entrances => "entrances",
            Hint::Cards => "cards",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Hint::Weak => "The Bard is weak",
            Hint::Board(c) => c.title(),
            Hint::Boss => "A queen is coming",
            Hint::Entrances => "Two ways in",
            Hint::Cards => "You hold cards",
        }
    }

    pub fn text(self, g: &Game, touch: bool) -> String {
        match self {
            Hint::Weak => format!(
                "At 0 health the game is lost. ♥ +5 at the top heals it for 40 gold, up to {BARD_MAX_HP}, and a \
                 Ballad card does the same for nothing. If the pests always get through at the same place, sell a \
                 tower that sees little and build there."),
            Hint::Board(c) => c.text(if g.grid.upright() { "column" } else { "row" }, touch),
            Hint::Boss => format!(
                "The next wave brings a termite queen. She shrugs off most of what hits her and costs the Bard {} \
                 health if she arrives. Black towers hit her twice as hard. While she is on the board you can raise \
                 a Crescendo for {} gold on a free block: it strikes only bosses, wherever they are, and is gone \
                 when the wave ends. Selling towers pays for it in a pinch.",
                creep::def(Kind::Boss).dmg, crescendo::COST),
            Hint::Entrances =>
                "From here on the pests come in at two places at once. Both are marked IN, and the dots show both \
                 ways to the Bard. A wall that lengthens one way may leave the other short.".into(),
            Hint::Cards => format!(
                "Each wave you clear brings a card, six at most. They are in the list, grouped by what they act on: \
                 {} one to play it, and if it is for a tower, then the tower. Cards that last a while only run \
                 down during waves, so they are not wasted between them.",
                if touch { "tap" } else { "click" }),
        }
    }
}

/// What could be said now, most pressing first.
pub fn now(g: &Game) -> Vec<Hint> {
    let mut hints = Vec::new();
    if g.over.is_some() {
        return hints;
    }
    if g.flame_hp <= WEAK {
        hints.push(Hint::Weak);
    }
    hints.extend(g.changed.map(Hint::Board));
    if g.phase == Phase::Build {
        if g.boss_wave() == Some(g.wave + 1) {
            hints.push(Hint::Boss);
        }
        if g.entrances().len() > 1 {
            hints.push(Hint::Entrances);
        }
        if g.wave >= 1 && !g.hand_cards.is_empty() {
            hints.push(Hint::Cards);
        }
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Roll;

    #[test]
    fn each_hint_comes_up_when_its_moment_does() {
        let mut g = Game::new(3);
        assert_eq!(now(&g), [], "nothing before the first wave");
        g.wave = 1;
        assert_eq!(now(&g), [Hint::Cards]);
        g.wave = 4;
        assert_eq!(now(&g), [Hint::Boss, Hint::Cards]);
        g.changed = Some(Change::Turned);
        g.flame_hp = WEAK;
        assert_eq!(now(&g)[..2], [Hint::Weak, Hint::Board(Change::Turned)]);
        g.phase = Phase::Combat;
        g.changed = None;
        assert_eq!(now(&g), [Hint::Weak], "nothing to read up on during a wave but that");
        g.over = Some(false);
        assert_eq!(now(&g), []);

        // Two entrances, once the dice give two different ones.
        let two = (1..40).map(Game::new).find_map(|mut g| {
            g.wave = 5;
            (g.entrances().len() > 1).then(|| now(&g))
        });
        assert!(two.unwrap().contains(&Hint::Entrances));
    }

    #[test]
    fn hints_are_short_and_tell_one_from_another() {
        let g = Game::new(3);
        let all = [Hint::Weak, Hint::Board(Change::Turned), Hint::Board(Change::Rolled(Roll::Clockwise)), Hint::Boss, Hint::Entrances, Hint::Cards];
        for (i, h) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|o| o.key() != h.key() && o.title() != h.title()));
            assert!(!h.key().contains(','));
            for touch in [false, true] {
                let text = h.text(&g, touch);
                assert!((80..420).contains(&text.len()) && !text.contains("  "), "{h:?}: {} long", text.len());
                assert!(!touch || !text.contains("click"), "{h:?}");
            }
        }
    }
}
