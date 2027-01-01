//! What the Bard says: lines from Shakespeare, and original couplets that
//! hint at the wave to come.

use crate::creep::Kind;
use crate::grid::View;
use crate::rng::Rng;
use crate::tower::Family;
use crate::waves;

/// What just happened, or is about to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Moment {
    /// A new game.
    Start,
    /// Building for this wave.
    Before(u32),
    /// A boss walked in.
    BossArrives,
    BossFalls,
    /// The Crescendo was raised.
    LastStand,
    /// The Bard took on this colour.
    Tune(Family),
    /// A pest reached the Bard, who has this much health left.
    Hurt(i32),
    /// The Bard climbs over a wall to get away.
    Climb,
    Won,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Line {
    pub text: &'static str,
    /// The play it is from; none for the Bard's own verse.
    pub play: Option<&'static str>,
}

const fn own(text: &'static str) -> Line {
    Line { text, play: None }
}

const fn quote(text: &'static str, play: &'static str) -> Line {
    Line { text, play: Some(play) }
}

const START: Line = own("Set stone by stone, and bend the road about;\nA longer path shall wear the vermin out.");
const SIDE_GATE: Line = own("Two gates may gape where only one did yawn;\nGuard well the side, or half my bark is gone.");
const TURNED: Line = own("The world turns sidewise, and my foes turn too;\nMend thou the gaps before they wander through.");
const ELITES: Line = own("Some wear a ring of gold, and slow to fall;\nTwice rich are they, and toughest of them all.");
const CLIMB: Line = own("Up, roots, and over! Walls are naught to bark;\nLet them that gnaw go round, and miss their mark.");
const BOSS_FALLS: Line = own("The queen is felled, her chambers all undone!\nCome, tune the lute, and sing of what is won.");

const LAST_STAND: Line = own("Now all ye stones, and every hue, as one!\nOne mighty chord, until the queen's undone.");

const CALM: [Line; 9] = [
    quote("If music be the food of love, play on.", "Twelfth Night"),
    quote("Brevity is the soul of wit.", "Hamlet"),
    quote("Though this be madness, yet there is method in 't.", "Hamlet"),
    quote("Better three hours too soon than a minute too late.", "The Merry Wives of Windsor"),
    quote("How far that little candle throws his beams!", "The Merchant of Venice"),
    quote("Sweet are the uses of adversity.", "As You Like It"),
    quote("Wisely and slow; they stumble that run fast.", "Romeo and Juliet"),
    quote("The course of true love never did run smooth.", "A Midsummer Night's Dream"),
    quote("Once more unto the breach, dear friends, once more.", "Henry V"),
];
const BOSS_ARRIVES: [Line; 2] = [
    quote("By the pricking of my thumbs,\nSomething wicked this way comes.", "Macbeth"),
    quote("Though she be but little, she is fierce.", "A Midsummer Night's Dream"),
];
const HURT: [Line; 3] = [
    quote("If you prick us, do we not bleed?", "The Merchant of Venice"),
    quote("When sorrows come, they come not single spies,\nBut in battalions.", "Hamlet"),
    quote("The better part of valour is discretion.", "Henry IV, Part 1"),
];
const FAILING: [Line; 2] = [
    quote("I am a man\nMore sinned against than sinning.", "King Lear"),
    quote("Blow, winds, and crack your cheeks! rage! blow!", "King Lear"),
];
const WON: [Line; 2] = [
    quote("Our revels now are ended.", "The Tempest"),
    quote("All's well that ends well.", "All's Well That Ends Well"),
];
const LOST: [Line; 2] = [
    quote("The rest is silence.", "Hamlet"),
    quote("Good night, good night! Parting is such sweet sorrow.", "Romeo and Juliet"),
];

/// Names a pest and the colour that suits it.
fn warning(kind: Kind) -> Line {
    own(match kind {
        Kind::White => "Pale termites march to make of me their bread;\nRaise towers white, and leave the marchers dead.",
        Kind::Red => "The fire blight creeps, and scorches red the bough;\nWith red, its kin, be quick to smite it now.",
        Kind::Blue => "The winter moth comes blue on frosted wing;\nLet towers blue forbid it any spring.",
        Kind::Yellow => "How swift the yellow hopper leaps the lane!\nLet yellow lightning bring it down again.",
        Kind::Orange => "The honey fungus threads the dark below;\nLet orange towers lay its orange low.",
        Kind::Purple => "The lanternfly in purple mantle came;\nLet purple towers answer it the same.",
        Kind::Slate => "The scale has donned a shell as dark as slate;\nLet towers black fall on it with their weight.",
        Kind::Boss => "The termite queen comes robed in black, and vast;\nLet black towers speak, and she shall breathe her last.",
    })
}

/// Sung as the Bard takes on a colour.
fn tune(family: Family) -> Line {
    own(match family {
        Family::White => "Now pale as birch I stand, in winter's light;\nSing with me, all ye towers clad in white.",
        Family::Blue => "The evening's blue has settled in my grain;\nBlue towers, lift your voices in the strain.",
        Family::Red => "My bark burns red as leaves when summer's fled;\nPlay louder, all ye towers robed in red.",
        Family::Yellow => "A yellow morning wakes in every bough;\nYe yellow towers, strike the measure now.",
        Family::Orange => "The orange of the harvest fills my crown;\nNow, orange towers, bring the vermin down.",
        Family::Purple => "In purple dusk my branches find their song;\nYe purple towers, make the chorus strong.",
        Family::Black => "As black as midnight's heart my timbers grow;\nBlack towers, let us play it deep and low.",
    })
}

fn before(wave: u32, rng: &mut Rng) -> Line {
    let kinds = |w| waves::summary(w).into_iter().map(|(k, _)| k);
    let met = |k: Kind| (1..wave).any(|w| kinds(w).any(|m| m == k));
    if kinds(wave).any(|k| k == Kind::Boss) {
        return warning(Kind::Boss);
    }
    let sideways = waves::view(wave) == View::Side;
    if sideways && !(1..wave).any(|w| waves::view(w) == View::Side) {
        return TURNED;
    }
    // The globe has a second ship where the flat board has a side gate.
    if if crate::grid::globe() { waves::ships(wave) == 2 && waves::ships(wave - 1) == 1 } else { wave == waves::SIDE_ENTRANCE_WAVE } {
        return SIDE_GATE;
    }
    if waves::elites(wave) > 0 && waves::elites(wave - 1) == 0 {
        return ELITES;
    }
    // A pest's first visit; the last new one is the oddest.
    if let Some(k) = kinds(wave).filter(|k| !met(*k)).last() {
        return warning(k);
    }
    if sideways && rng.chance(0.5) {
        return TURNED;
    }
    if rng.chance(0.5) {
        return *rng.choose(&CALM);
    }
    let kinds: Vec<Kind> = kinds(wave).collect();
    warning(*rng.choose(&kinds))
}

pub fn line(moment: Moment, rng: &mut Rng) -> Line {
    match moment {
        Moment::Start => START,
        Moment::Before(wave) => before(wave, rng),
        Moment::BossArrives => *rng.choose(&BOSS_ARRIVES),
        Moment::BossFalls => BOSS_FALLS,
        Moment::LastStand => LAST_STAND,
        Moment::Tune(family) => tune(family),
        Moment::Hurt(..=5) => *rng.choose(&FAILING),
        Moment::Hurt(_) => *rng.choose(&HURT),
        Moment::Climb => CLIMB,
        Moment::Won => *rng.choose(&WON),
        Moment::Lost => *rng.choose(&LOST),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creep::DEFS;
    use crate::tower::ALL_FAMILIES;

    #[test]
    fn boss_waves_always_get_a_warning() {
        for seed in 1..30 {
            for wave in (5..=waves::WIN_WAVE).step_by(5) {
                assert_eq!(before(wave, &mut Rng::new(seed)), warning(Kind::Boss));
            }
        }
    }

    #[test]
    fn new_dangers_are_announced() {
        let say = |w| before(w, &mut Rng::new(7));
        assert_eq!(say(4), TURNED);
        assert_eq!(say(6), SIDE_GATE);
        assert_eq!(say(7), warning(Kind::Slate));
        assert_eq!(say(8), ELITES);
    }

    #[test]
    fn tunes_name_their_colour() {
        for f in ALL_FAMILIES {
            assert!(tune(f).text.to_lowercase().contains(&f.name().to_lowercase()), "{f:?}");
        }
    }

    #[test]
    fn warnings_name_the_colour_that_suits_the_pest() {
        for d in &DEFS {
            let family = d.kind.family().name().to_lowercase();
            assert!(warning(d.kind).text.contains(&family), "{:?}", d.kind);
        }
    }
}
