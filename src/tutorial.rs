//! Learning by playing: what to do next in the first waves. The step follows
//! from the state of the game, so a player may take any way through it.

use crate::game::{Change, Game, Phase, UpgradeState};
use crate::grid::{Piece, Roll};
use crate::grid::{CELL_PX, grid_w, spawns};
use crate::path;
use crate::tower::{tower_def, Family, Path, Tower};

/// Towers to have before the first and the second wave.
const TOWERS: [usize; 2] = [5, 8];
/// Shapes to have before the second.
const SHAPES: usize = 2;
/// The lessons are over once this wave starts.
pub const LAST_WAVE: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Buy,
    /// Shown once, with the first shape that looks different when turned.
    Turn,
    Place,
    Choose,
    Build,
    Start,
    Watch,
    Listen,
    Select,
    Upgrade,
    Walk,
    Goal,
    Done,
}

impl Step {
    pub fn title(self, g: &Game) -> String {
        match self {
            Step::Buy if g.wave > 0 => "Make their way longer".into(),
            Step::Buy => "Buy a shape".into(),
            Step::Turn => "A shape can be turned".into(),
            Step::Place => "Put it in their way".into(),
            Step::Choose | Step::Build => format!("Build {} towers ({} so far)", TOWERS[g.wave.min(1) as usize], g.towers.iter().flatten().count()),
            Step::Start => "Let them come".into(),
            Step::Watch => "Towers fire by themselves".into(),
            Step::Listen => "Listen to the Bard".into(),
            Step::Select => "Your towers have learned something".into(),
            Step::Upgrade => "Pick an upgrade".into(),
            Step::Walk => "The Bard can walk".into(),
            Step::Goal => "Choose where it goes".into(),
            Step::Done => "Now thou knowest the song".into(),
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Step::Buy => "Shapes are walls. The pests walk around them, and a longer way gives your towers more time. Click Buy piece.",
            Step::Turn => "Before you put it down, turn it: click Rotate, press R, or click the right mouse button. Each is a quarter turn, as often as you like.",
            Step::Place => "The dots show where the pests will walk. Click a glowing square, or any open ground you like better. Turn the shape again if another way round fits better.",
            Step::Choose => "Towers stand on shapes. Click White: it is cheap, and best against the white termites of the first waves.",
            Step::Build => "Click a blinking square. The tower stays picked, so you can build one after another.",
            Step::Start => "There is no hurry: the pests wait until you click Next wave.",
            Step::Watch => "Each kill earns gold. Each pest that reaches the Bard costs it health, the ♥ at the top. You can build during a wave, too.",
            Step::Listen => "The ♪ at the top shows the colour it sings now, and the next one. Towers of that colour hit harder and faster.",
            Step::Select => "Kills unlock upgrades. Click the glowing tower to see its menu.",
            Step::Upgrade => "Click the glowing upgrade to buy it for this tower. The others open as your towers kill more pests.",
            Step::Walk => "It need not stay where it stands. Click the glowing Bard, then Choose where I walk.",
            Step::Goal => "Click a blinking square. It sets off when the next wave starts, a few squares at most, and climbs over shapes. The pests follow it, so keep it near your towers.",
            Step::Done => "From wave 4 the board will turn and roll between waves, as if seen from another dimension. Shapes and towers stay together, and a note says what changed. Every fifth wave brings a queen. Hover over anything to learn what it does. At the top, 2.5D shows the board from above and to one side, and 📖 is the book of all that is in the game.",
        }
    }

    /// The same for a finger.
    pub fn touch_text(self) -> String {
        match self {
            Step::Turn => "Before you put it down, turn it: tap Turn, below. Each tap is a quarter turn, as often as you like.".into(),
            Step::Place => "The dots show where the pests will walk. Drag the shape onto the glowing squares, or tap them. Then tap Place, below. Turn it again if another way round fits better.".into(),
            _ => self.text().replace("Click", "Tap").replace("click", "tap").replace("Hover over", "Tap"),
        }
    }

    /// Names what glows, for the style sheet.
    pub fn class(self) -> &'static str {
        match self {
            Step::Buy => "learn-buy",
            Step::Turn => "learn-turn",
            Step::Choose => "learn-choose",
            Step::Start => "learn-start",
            Step::Listen => "learn-listen",
            Step::Upgrade => "learn-upgrade",
            Step::Walk => "learn-walk",
            _ => "",
        }
    }
}

/// Told once each, the first time the board does it.
impl Change {
    /// Remembers that it was told.
    pub fn key(self) -> &'static str {
        match self {
            Change::Turned => "turn",
            Change::Rolled(_) => "roll",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Change::Turned => "The board has another side",
            Change::Rolled(_) => "The board rolls like a wheel",
        }
    }

    /// `line` is how shapes slide between the views: along a row or a column.
    pub fn text(self, line: &str, touch: bool) -> String {
        match self {
            Change::Turned => format!(
                "Until now you saw the board from the front. The next wave attacks its side: the same shapes and towers, \
                 seen from another dimension. Every shape has a depth that one view cannot show, so in the other it \
                 stands further along its {line}, towers and all. The Bard and the markers have their own places on \
                 each side. The small map shows the view you left: {} to look back while you build.",
                if touch { "tap it" } else { "click it or press T" }),
            Change::Rolled(way) => format!(
                "The whole board made a quarter turn {}: what was at the top is now on the {}. Shapes, towers and \
                 markers went along, but the entrances stayed, so the pests meet another side of your walls. The dots \
                 show their new way. Up to wave 9 a roll makes that way longer; from wave 12 it makes it shorter.",
                way.name(), if way == Roll::Clockwise { "right" } else { "left" }),
        }
    }
}

/// Finds what a step points at on the page.
pub fn target(step: Step) -> Option<&'static str> {
    Some(match step {
        Step::Buy => ".offer .actions .accent",
        Step::Turn => ".rotate-hand",
        Step::Choose => ".shop .tower",
        Step::Start => ".hud > .accent",
        Step::Listen => ".hud .tune",
        Step::Upgrade => ".tower-menu",
        Step::Place | Step::Build | Step::Select | Step::Walk | Step::Goal => ".board canvas",
        Step::Watch | Step::Done => return None,
    })
}

/// Whether this tower has an upgrade to buy right now.
fn affordable(g: &Game, t: &Tower) -> bool {
    [Path::Power, Path::Reach].into_iter()
        .any(|p| matches!(g.upgrade_state(t, p), UpgradeState::Ready { cost, .. } if cost <= g.gold))
}

pub fn step(g: &Game) -> Step {
    match (g.phase, g.wave) {
        (Phase::Combat, 0 | 1) => Step::Watch,
        (Phase::Combat, 2) => Step::Listen,
        (Phase::Build, 0 | 1) => {
            let shapes = g.grid.pieces.iter().filter(|p| !p.cells.is_empty()).count();
            let towers = g.towers.iter().flatten().count();
            let tower_next = towers < TOWERS[g.wave as usize] && g.gold >= tower_def(Family::White).cost;
            let room = g.grid.pieces.iter().flat_map(|p| &p.cells).any(|&(x, y)| g.free_block(x, y));
            let shape_next = shapes < SHAPES && g.wave > 0 && (g.hand.is_some() || g.gold >= g.offer.cost());
            if tower_next && room && !shape_next {
                if g.pending_family.is_some() { Step::Build } else { Step::Choose }
            } else if tower_next || shape_next {
                if g.hand.as_ref().is_some_and(|p| !g.hand_turned && turns(p)) {
                    Step::Turn
                } else if g.hand.is_some() {
                    Step::Place
                } else if g.gold >= g.offer.cost() {
                    Step::Buy
                } else {
                    Step::Start
                }
            } else {
                Step::Start
            }
        }
        (Phase::Build, 2) => {
            let mut towers = g.towers.iter().flatten();
            if towers.clone().any(|t| t.tiers != [0, 0]) || !towers.any(|t| affordable(g, t)) {
                // Last, and only if it has somewhere to go.
                if g.pending_walk {
                    Step::Goal
                } else if g.goal.is_some() || g.walk_barred().is_some() {
                    Step::Done
                } else {
                    Step::Walk
                }
            } else if g.selected_tower.and_then(|i| g.towers[i].as_ref()).is_some_and(|t| affordable(g, t)) {
                Step::Upgrade
            } else {
                Step::Select
            }
        }
        _ => Step::Done,
    }
}

/// Whether a quarter turn makes this shape look different.
fn turns(piece: &Piece) -> bool {
    let mut turned = piece.clone();
    turned.rotate();
    let sorted = |p: &Piece| { let mut c = p.cells.clone(); c.sort(); c };
    sorted(piece) != sorted(&turned)
}

/// Squares on the board that should glow.
pub fn squares(g: &Game, step: Step) -> Vec<(usize, usize)> {
    match step {
        Step::Place => good_spot(g).unwrap_or_default(),
        Step::Walk => vec![g.grid.bard],
        Step::Select => g.towers.iter().flatten().find(|t| affordable(g, t)).map(|t| t.cell).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// Where the held shape hangs from if the mouse is on a glowing square: any of
/// them stands for the whole shape, so that it lands where the glow is.
pub fn snap(g: &Game, (px, py): (f32, f32)) -> Option<(usize, usize)> {
    if step(g) != Step::Place || px < 0.0 || py < 0.0 {
        return None;
    }
    let cells = squares(g, Step::Place);
    let piece = g.hand.as_ref()?;
    if !cells.contains(&((px / CELL_PX) as usize, (py / CELL_PX) as usize)) {
        return None;
    }
    let (first, (x, y)) = (piece.cells[0], cells[0]);
    Some((x - first.0 as usize, y - first.1 as usize))
}

/// Where the held shape makes the way longest, as near the Bard as can be.
fn good_spot(g: &Game) -> Option<Vec<(usize, usize)>> {
    let piece = g.hand.as_ref()?;
    let from = spawns()[g.entrances()[0]];
    let way = path::route(&g.grid, &g.dist, from)?;
    let bard = g.grid.bard;
    let mut best: Option<(u16, usize, Vec<(usize, usize)>)> = None;
    let mut tried = std::collections::HashSet::new();
    for &(wx, wy) in &way {
        // Any of its squares may be the one on the way.
        for &(dx, dy) in &piece.cells {
            let (Some(x), Some(y)) = (wx.checked_sub(dx as usize), wy.checked_sub(dy as usize)) else { continue };
            if !tried.insert((x, y)) || !g.hand_fits(x, y) {
                continue;
            }
            let cells: Vec<_> = piece.cells.iter().map(|&(cx, cy)| (x + cx as usize, y + cy as usize)).collect();
            let dist = path::flow_where(bard, |x, y| g.grid.blocked(x, y) || cells.contains(&(x, y)));
            let steps = dist[from.1 * grid_w() + from.0];
            if steps == path::INF {
                continue;
            }
            let far = x.abs_diff(bard.0) + y.abs_diff(bard.1);
            if best.as_ref().is_none_or(|(most, f, _)| (steps, *f) > (*most, far)) {
                best = Some((steps, far, cells));
            }
        }
    }
    best.map(|b| b.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Profile;

    /// Does what each step says, as a new player would.
    #[test]
    fn following_the_steps_teaches_everything_and_the_bard_survives() {
        let mut turned = 0;
        for seed in 1..=30 {
            let mut g = Game::with_profile(seed * 7919, Profile::default());
            let mut seen = Vec::new();
            for _ in 0..20_000 {
                let s = step(&g);
                if !seen.contains(&s) {
                    seen.push(s);
                }
                match s {
                    Step::Buy => g.buy_offer(),
                    Step::Turn => {
                        let before = g.hand.clone().unwrap().cells;
                        g.rotate_hand();
                        assert_ne!(before, g.hand.as_ref().unwrap().cells, "seed {seed}");
                        turned += 1;
                    }
                    Step::Place => {
                        let cells = squares(&g, s);
                        assert!(!cells.is_empty(), "seed {seed}: no spot");
                        let before = path::route(&g.grid, &g.dist, spawns()[g.entrances()[0]]).unwrap().len();
                        // Click the last square, which is not where the shape hangs from.
                        let (x, y) = *cells.last().unwrap();
                        let (ax, ay) = snap(&g, ((x as f32 + 0.3) * CELL_PX, (y as f32 + 0.8) * CELL_PX)).unwrap();
                        g.place_hand(ax, ay);
                        assert!(g.hand.is_none() && cells.iter().all(|&(x, y)| g.grid.blocked(x, y)), "seed {seed}");
                        let after = path::route(&g.grid, &g.dist, spawns()[g.entrances()[0]]).unwrap().len();
                        assert!(after >= before, "seed {seed}: {before} to {after}");
                    }
                    Step::Choose => g.toggle_pending_family(Family::White),
                    Step::Build => {
                        let (x, y) = g.grid.pieces.iter().flat_map(|p| p.cells.clone()).find(|&(x, y)| g.is_target(x, y)).unwrap();
                        g.buy_tower(Family::White, x, y);
                    }
                    Step::Start => {
                        g.cancel_modes();
                        g.next_wave();
                    }
                    Step::Select => {
                        let cell = squares(&g, s)[0];
                        g.selected_tower = g.grid.get(cell.0, cell.1).unwrap().tower;
                    }
                    Step::Upgrade => g.upgrade_next(Path::Power),
                    Step::Walk => g.choose_walk(),
                    Step::Goal => {
                        let (x, y) = (0..grid_w() * grid_w()).map(|i| (i % grid_w(), i / grid_w())).find(|&(x, y)| g.is_target(x, y)).unwrap();
                        g.click((x as f32 + 0.5) * CELL_PX, (y as f32 + 0.5) * CELL_PX);
                        assert_eq!(g.goal, Some((x, y)), "seed {seed}");
                    }
                    Step::Watch | Step::Listen => {}
                    Step::Done => break,
                }
                g.update(0.05);
            }
            use Step::*;
            assert_eq!(seen.last(), Some(&Done), "seed {seed}: {seen:?}");
            for s in [Buy, Place, Choose, Build, Start, Watch, Listen, Select, Upgrade, Walk, Goal] {
                assert!(seen.contains(&s), "seed {seed} never showed {s:?}: {seen:?}");
            }
            assert!(g.flame_hp >= 10, "seed {seed}: health {}", g.flame_hp);
        }
        assert!(turned >= 20, "only {turned} of 30 learned to turn a shape");
    }
}
