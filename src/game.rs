use crate::crescendo::{self, Crescendo};
use crate::cards::{Card, ALL_CARDS};
use crate::creep::{self, Creep, Kind};
use crate::grid::{Boost, Grid, Piece, Roll, View, CELL_PX, spawns};
use crate::path;
use crate::profile::{Lock, Profile};
use crate::rng::Rng;
use crate::sound::Sound;
use crate::tower::{tower_def, Family, Hit, Path, Proj, Stats, Tower};
use crate::tune::{Tune, TUNE_BOOST};
use crate::upgrades::{self, TIERS};
use crate::voice::{self, Line, Moment};
use crate::waves::{self, Spawn, Tilt, SIDE_ENTRANCE_WAVE};

/// Seconds that word of a changed board stays up.
const NEWS_SECS: f32 = 14.0;

/// What the board did between two waves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Change {
    Turned,
    Rolled(Roll),
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Phase {
    Build,
    Combat,
}

/// Burn and poison last this long after the last hit, in seconds.
const DOT_SECS: f32 = 3.0;
/// Share of a hit that splash and chain targets take.
pub const SPREAD: f32 = 0.6;
/// Xp for winning a run.
const WIN_XP: u32 = 400;
/// Extra gold per kill for each gold boost under a tower.
const GOLD_BOOST: i32 = 1;

pub const BOMB_COST: i32 = 60;
pub const BARD_MAX_HP: i32 = 40;
/// Seconds from placing a bomb to the blast.
const BOMB_FUSE: f32 = 3.0;
/// How long the blast is drawn.
pub const BLAST_SECS: f32 = 0.4;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Bomb {
    pub cell: (usize, usize),
    pub explode_at: f32,
}

/// Longest time the game moves on in one go, in seconds.
const MAX_STEP: f32 = 0.05;
/// Speeds to choose from.
pub const SPEEDS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];
/// Steps the Bard can walk in a wave. Striding over a block is one step.
pub const WALK_STEPS: u16 = 3;
/// Seconds between those steps, and how long each takes to show.
const STEP_SECS: f32 = 2.5;
const STRIDE_SECS: f32 = 1.2;

/// Why there is no square to walk to.
const WALLED_IN: &str = "Walled in: the Bard strides over one block, but not over two in a row.";

/// How far a gravity well reaches from its tower.
pub const WELL_RANGE: f32 = 2.5;

/// How long the board takes to turn, in seconds.
pub const TURN_SECS: f32 = 0.7;
/// The same for a roll, which is harder to follow.
const ROLL_SECS: f32 = 1.4;

/// How long the Bard's words stay up, in seconds.
const SPEECH_SECS: f32 = 9.0;
/// The same during a wave, when there is more to watch.
const COMBAT_SPEECH_SECS: f32 = 4.5;
/// How much longer the bubble stays once a wave starts.
const SPEECH_TAIL_SECS: f32 = 1.5;
/// How often a change of colour comes with a verse.
const TUNE_VERSE_CHANCE: f32 = 0.35;

pub struct FloatText {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: &'static str,
    pub until: f32,
}

/// Whether a tower can take the next tier on a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpgradeState {
    Ready { tier: u8, cost: i32 },
    Maxed,
    /// The other path is at tier 3 or more.
    Blocked,
    Locked(Lock),
}

/// One upgrade as the research screen may show it. A locked slot carries no
/// upgrade, so what it holds stays a surprise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Locked(Lock),
    Open {
        cost: i32,
        /// Towers of this family on the board that have the upgrade, and all of them.
        owned: usize,
        built: usize,
    },
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Game {
    pub profile: Profile,
    /// The profile changed enough that the app should save it.
    pub profile_dirty: bool,
    /// Recent unlocks and when to stop showing them.
    #[serde(skip)]
    pub notices: Vec<(String, f32)>,
    pub rng: Rng,
    pub grid: Grid,
    #[serde(skip)]
    pub dist: Vec<u16>,
    pub towers: Vec<Option<Tower>>,
    pub creeps: Vec<Option<Creep>>,
    /// Shots in flight are not kept in a saved game.
    #[serde(skip)]
    pub projs: Vec<Proj>,
    pub flame_hp: i32,
    pub gold: i32,
    pub wave: u32,
    pub phase: Phase,
    pub spawn_queue: Vec<Spawn>,
    pub hand: Option<Piece>,
    /// A shape was turned in the hand at least once.
    pub hand_turned: bool,
    pub offer: Piece,
    /// Offer to bring back after a returned piece is bought again, so that
    /// buying and returning is not a free reroll.
    pub shelved_offer: Option<Piece>,
    #[serde(skip)]
    pub ghost: Option<(usize, usize)>,
    #[serde(skip)]
    pub mouse: (f32, f32),
    /// Played with a finger, so a held shape waits on the board, here.
    pub touch: bool,
    pub stage: Option<(usize, usize)>,
    pub pending_family: Option<Family>,
    pub selected_tower: Option<usize>,
    pub card_targeting: Option<Card>,
    pub pending_bomb: bool,
    /// Upgrade picked on the research screen, waiting for a tower.
    /// The upgrade on the brush: every click on a fitting tower buys it.
    pub pending_upgrade: Option<(Family, Path, u8)>,
    /// The last upgrade bought or brushed, for picking the brush up again.
    last_upgrade: Option<(Family, Path, u8)>,
    pub bombs: Vec<Bomb>,
    /// The Crescendos that stand: one at most, but several in the endless wave.
    pub crescendos: Vec<Crescendo>,
    pub pending_crescendo: bool,
    /// Every click on a tower sells it.
    pub pending_sell: bool,
    /// Recent blasts: cell and when to stop drawing.
    #[serde(skip)]
    pub blasts: Vec<((usize, usize), f32)>,
    pub hand_cards: Vec<Card>,
    pub time: f32,
    pub over: Option<bool>,
    pub kills: u32,
    pub gold_bonus: i32,
    pub overcharge_until: f32,
    pub chill_flame_until: f32,
    /// A Frost Nova played before a wave, for the creeps that come first.
    pub frost_until: f32,
    #[serde(skip)]
    pub floats: Vec<FloatText>,
    /// What there was to hear since the player last took it.
    #[serde(skip)]
    sounds: Vec<Sound>,
    #[serde(skip)]
    pub banner: Option<(String, f32)>,
    pub spawn_edges: [usize; 2],
    /// On the globe: the drop points of the wave being built for or fought, one to a ship.
    pub drops: Vec<usize>,
    /// The order in which the first four waves take the globe's four corner drop points.
    tour: [usize; 4],
    fleet_rng: Rng,
    /// How many pests this wave's ships have dropped: they take turns.
    dropped: usize,
    /// How long ago the last wave was won, in seconds: fireworks go up from then on.
    pub party: Option<f32>,
    /// When the endless wave began, if it has.
    pub endless: Option<f32>,
    /// When the endless wave next sends a pest, a queen and a flying pest.
    endless_due: [f32; 3],
    /// How fast waves run.
    pub speed: f32,
    /// Where the Bard will walk to in the next wave, or is walking to.
    pub goal: Option<(usize, usize)>,
    /// Waiting for a click on where the Bard should walk.
    pub pending_walk: bool,
    /// The last wave in which a creep reached the Bard.
    hurt_in: u32,
    /// Cells the Bard could walk to.
    walk_cells: Vec<(usize, usize)>,
    step_cd: f32,
    /// Where the Bard's last step began, when, and whether it was a climb.
    stride: ((usize, usize), f32, bool),
    /// Cells, in both views, that the Bard climbed away from this wave.
    climbed_from: Option<[(usize, usize); 2]>,
    /// When the board was last turned.
    pub turned_at: f32,
    /// When the globe's ships last set off: to their drop points as a wave starts, home after it.
    pub flown_at: f32,
    /// The endless wave's ships, which ferry pests from the wormhole a load at a time.
    pub ferries: Vec<Ferry>,
    /// Queens and flying pests that the next ship out will carry.
    owed: (usize, usize),
    /// When a ship last whooshed, so that a group sounds once.
    whoosh_at: f32,
    /// The board last moved by rolling this way, not by turning.
    pub rolled: Option<Roll>,
    /// How the board changed for the coming wave, until that wave starts.
    pub changed: Option<Change>,
    /// The Bard's latest words and when the bubble goes away.
    #[serde(skip, default = "quiet")]
    pub speech: (Line, f32),
    /// The Bard's colour, and the one to follow.
    pub tune: Tune,
    /// Picks the Bard's words, apart from `rng` so that they never change a game.
    voice_rng: Rng,
}

/// The shape of a saved game. A save of another version is not read.
const SAVE_VERSION: u32 = 1;

#[derive(serde::Serialize)]
struct Saving<'a> {
    version: u32,
    globe: bool,
    game: &'a Game,
}

#[derive(serde::Deserialize)]
struct Saved {
    version: u32,
    globe: bool,
    game: Game,
}

impl Game {
    /// Something was done in it: a wave was started, or a shape or tower set down.
    pub fn begun(&self) -> bool {
        self.wave > 0 || self.kills > 0 || !self.grid.pieces.is_empty() || self.towers.iter().any(Option::is_some)
    }

    /// The game as text to keep, to be gone on with later. None for a game that is won or
    /// lost, or has not begun: there is nothing to go on with.
    pub fn to_save(&self) -> Option<String> {
        if self.over.is_some() || !self.begun() {
            return None;
        }
        serde_json::to_string(&Saving { version: SAVE_VERSION, globe: crate::grid::globe(), game: self }).ok()
    }

    /// The game a save holds, with the world made the one it was played in (flat, or the
    /// globe). None for anything that is not a whole save of this version.
    pub fn from_save(text: &str) -> Option<Game> {
        let saved: Saved = serde_json::from_str(text).ok()?;
        let mut game = saved.game;
        if saved.version != SAVE_VERSION || game.over.is_some() {
            return None;
        }
        let was = crate::grid::globe();
        crate::grid::set_globe(saved.globe);
        let (w, h) = (crate::grid::grid_w(), crate::grid::grid_h());
        let fits = game.grid.fits_world()
            && game.towers.iter().flatten().all(|t| t.cell.0 < w && t.cell.1 < h)
            && game.creeps.iter().flatten().all(|c| c.x >= 0.0 && c.y >= 0.0 && (c.x as usize) < w && (c.y as usize) < h);
        if !fits {
            crate::grid::set_globe(was);
            return None;
        }
        // What was left out is made again: the ways to the Bard. Shots in flight are gone.
        game.recompute();
        game.cancel_modes();
        Some(game)
    }

    /// A one-line word on where a saved game stands, for the offer to go on with it.
    pub fn standing(&self) -> String {
        match self.held() {
            Some(held) => format!("{}, held {}:{:02}, ♥ {}", ENDLESS_NAME, held as u32 / 60, held as u32 % 60, self.flame_hp),
            None => format!("wave {} of {}, ♥ {}, {} gold", if self.phase == Phase::Build { self.wave + 1 } else { self.wave }, waves::WIN_WAVE, self.flame_hp, self.gold),
        }
    }
}

/// What the Bard says in a game that was saved: nothing, till the next moment.
fn quiet() -> (Line, f32) {
    (Line { text: "", play: None }, 0.0)
}

impl Game {
    /// A game with everything unlocked.
    #[cfg(test)]
    pub fn new(seed: u64) -> Self {
        Self::with_profile(seed, Profile::maxed())
    }

    pub fn with_profile(seed: u64, profile: Profile) -> Self {
        let mut rng = Rng::new(seed);
        let grid = Grid::new(&mut rng);
        let offer = crate::grid::random_piece(&mut rng);
        let e1 = rng.range(0, 3) as usize;
        let e2 = rng.range(0, 3) as usize;
        let mut voice_rng = Rng::new(seed ^ 0xBA2D);
        let mut game = Game {
            speech: (voice::line(Moment::Start, &mut voice_rng), SPEECH_SECS * 2.0),
            voice_rng,
            tune: Tune::new(seed ^ 0x7E11, &profile.families()),
            profile,
            profile_dirty: false,
            notices: Vec::new(),
            rng,
            grid,
            dist: Vec::new(),
            towers: Vec::new(),
            creeps: Vec::new(),
            projs: Vec::new(),
            flame_hp: 20,
            gold: 200,
            wave: 0,
            phase: Phase::Build,
            spawn_queue: Vec::new(),
            hand: None,
            hand_turned: false,
            offer,
            shelved_offer: None,
            ghost: None,
            mouse: (-1.0, -1.0),
            touch: false,
            stage: None,
            pending_family: None,
            selected_tower: None,
            card_targeting: None,
            pending_bomb: false,
            pending_upgrade: None,
            last_upgrade: None,
            bombs: Vec::new(),
            crescendos: Vec::new(),
            pending_crescendo: false,
            pending_sell: false,
            blasts: Vec::new(),
            hand_cards: vec![Card::Kindling],
            time: 0.0,
            over: None,
            kills: 0,
            gold_bonus: 0,
            overcharge_until: 0.0,
            chill_flame_until: 0.0,
            frost_until: 0.0,
            floats: Vec::new(),
            sounds: Vec::new(),
            banner: None,
            spawn_edges: [e1, e2],
            drops: Vec::new(),
            tour: [0, 1, 2, 3],
            fleet_rng: Rng::new(seed ^ 0xF1EE7),
            dropped: 0,
            party: None,
            endless: None,
            endless_due: [0.0; 3],
            turned_at: -TURN_SECS,
            flown_at: -FLY_SECS,
            ferries: Vec::new(),
            owed: (0, 0),
            whoosh_at: -1.0,
            rolled: None,
            changed: None,
            speed: 1.0,
            goal: None,
            pending_walk: false,
            hurt_in: 0,
            walk_cells: Vec::new(),
            step_cd: 0.0,
            stride: ((0, 0), -STRIDE_SECS, false),
            climbed_from: None,
        };
        game.tour = game.shuffled();
        game.pick_drops(1);
        game.recompute();
        game
    }

    pub fn recompute(&mut self) {
        self.dist = path::flow(&self.grid);
        self.walk_cells.clear();
        if self.grid.view != self.wave_view() {
            return; // the goal is in the view of the wave
        }
        if !self.pending_walk && self.goal.is_none() {
            return;
        }
        let steps = path::stride_flow(&self.grid, self.grid.bard);
        if self.pending_walk {
            for (i, &d) in steps.iter().enumerate() {
                let c = (i % crate::grid::grid_w(), i / crate::grid::grid_w());
                if (1..=WALK_STEPS).contains(&d) && self.grid.bard_fits(c) {
                    self.walk_cells.push(c);
                }
            }
        }
        if let Some(goal) = self.goal {
            if steps[goal.1 * crate::grid::grid_w() + goal.0] > WALK_STEPS {
                self.goal = None;
                let (x, y) = self.grid.bard;
                self.float(x as f32 + 0.5, y as f32, "My way is barred!".into(), "#ff8a65");
            }
        }
    }

    pub fn wave_started(&self) -> u32 {
        self.wave
    }

    fn say(&mut self, moment: Moment) {
        // At any speed there is the same time to read it.
        let secs = if self.phase == Phase::Combat { COMBAT_SPEECH_SECS * self.speed } else { SPEECH_SECS };
        self.speech = (voice::line(moment, &mut self.voice_rng), self.time + secs);
    }

    /// The Bard's words while the bubble is up. It stays out of the way of
    /// placing things.
    pub fn bubble(&self) -> Option<Line> {
        let quiet = self.armed() || self.hand.is_some();
        (self.time < self.speech.1 && !quiet).then_some(self.speech.0)
    }

    fn float(&mut self, x: f32, y: f32, text: String, color: &'static str) {
        self.floats.push(FloatText {
            x,
            y,
            text,
            color,
            until: self.time + 1.0,
        });
    }

    fn hear(&mut self, sound: Sound) {
        // Without anyone taking them, as in tests, they must not pile up.
        if self.sounds.len() < 64 {
            self.sounds.push(sound);
        }
    }

    pub fn take_sounds(&mut self) -> Vec<Sound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn next_wave(&mut self) {
        if self.phase != Phase::Build || self.over.is_some() {
            return;
        }
        // Never turn and start at once: show the maze that will be attacked,
        // so its gaps can be mended first.
        if self.grid.view != self.wave_view() {
            self.turn();
            return;
        }
        // Building is done: stop highlighting squares.
        self.cancel_modes();
        self.changed = None;
        self.wave += 1;
        self.phase = Phase::Combat;
        self.spawn_queue = waves::composition(self.wave);
        self.banner = Some((format!("Wave {}", self.wave), self.time + 2.5 * self.speed));
        self.speech.1 = self.speech.1.min(self.time + SPEECH_TAIL_SECS * self.speed);
        self.step_cd = STEP_SECS / 2.0;
        self.hear(Sound::WaveStart);
        self.dropped = 0;
        if crate::grid::globe() {
            self.flown_at = self.time;
            self.hear(Sound::PortalFly);
        }
    }

    /// The view that the wave being built for, or fought, attacks.
    pub fn wave_view(&self) -> View {
        waves::view(self.wave_ahead())
    }

    fn wave_ahead(&self) -> u32 {
        if self.phase == Phase::Build { self.wave + 1 } else { self.wave }
    }

    /// Turns the board to its other view. Only between waves.
    pub fn turn(&mut self) {
        if self.phase != Phase::Build || self.over.is_some() {
            return;
        }
        let moves = self.grid.turn();
        self.move_all(|c| moves.iter().find(|m| m.0 == c).map_or(c, |m| m.1));
        self.rolled = None;
        self.recompute();
    }

    /// Rolls the board a quarter turn for the coming wave, if that changes the
    /// creeps' way as `tilt` wants. It happens as a wave is cleared, so that
    /// everything is built with the new way in sight.
    fn roll(&mut self, tilt: Tilt) {
        self.recompute();
        // The entrances stay, so each will lead to what rolls in front of it.
        let steps = |way: Option<Roll>| -> Option<u32> {
            self.entrances().into_iter().map(|e| {
                let (x, y) = way.map_or(spawns()[e], |w| w.back().cell(spawns()[e]));
                let d = self.dist[y * crate::grid::grid_w() + x];
                (d != path::INF).then_some(d as u32)
            }).sum()
        };
        let stay = steps(None);
        let mut ways = [Roll::Clockwise, Roll::Counterclockwise].map(|w| (steps(Some(w)), w));
        if self.time as u32 % 2 == 1 {
            ways.reverse(); // neither way is always first in a tie
        }
        // A walled off way is nobody's favour: creeps would break the shapes.
        let (best, way) = match tilt {
            Tilt::Longer => ways.into_iter().max_by_key(|w| w.0).unwrap(),
            Tilt::Shorter => ways.into_iter().min_by_key(|w| w.0.unwrap_or(u32::MAX)).unwrap(),
        };
        let Some(best) = best else { return };
        let helps = stay.is_none_or(|stay| match tilt {
            Tilt::Longer => best > stay,
            Tilt::Shorter => best < stay,
        });
        if !helps {
            return;
        }
        self.grid.roll(way);
        self.move_all(|c| way.cell(c));
        self.rolled = Some(way);
        self.changed = Some(Change::Rolled(way));
        self.recompute();
        self.banner = Some((format!("The board rolls {}", way.name()), self.time + 2.5));
        let wave = self.wave + 1;
        let all = match self.entrances().len() {
            1 => "",
            2 => " in all, over both entrances",
            _ => " in all, over every entrance",
        };
        let top = if way == Roll::Clockwise { "right" } else { "left" };
        let news = match (stay, tilt) {
            (None, _) => format!("Wave {wave}: the board rolled {}, and the creeps' way is open.", way.name()),
            (Some(stay), Tilt::Longer) => format!("Wave {wave}: the board rolled {}. The creeps' way is {} steps longer{all}.", way.name(), best - stay),
            (Some(stay), Tilt::Shorter) => format!("Wave {wave}: the board rolled {}. The creeps' way is {} steps shorter{all}!", way.name(), stay - best),
        };
        self.notify_for(NEWS_SECS, format!("{news} What was at the top is now on the {top}; the entrances stayed."));
    }

    /// Takes everything that stands on the board along when it turns or rolls.
    fn move_all(&mut self, to: impl Fn((usize, usize)) -> (usize, usize)) {
        for t in self.towers.iter_mut().flatten() {
            t.cell = to(t.cell);
        }
        for b in self.bombs.iter_mut() {
            b.cell = to(b.cell);
        }
        self.hear(Sound::BoardTurn);
        self.blasts.clear();
        self.turned_at = self.time;
        self.pending_walk = false;
        self.stride.1 = self.time - STRIDE_SECS; // now in other cells
    }

    /// How far the board has turned or rolled, 0 to 1.
    pub fn turned(&self) -> f32 {
        let secs = if self.rolled.is_some() { ROLL_SECS } else { TURN_SECS };
        ((self.time - self.turned_at) / secs).clamp(0.0, 1.0)
    }

    /// Where the held piece would go in the other view.
    pub fn ghost_elsewhere(&self) -> Vec<(usize, usize)> {
        let (Some((gx, gy)), Some(p)) = (self.ghost, self.hand.as_ref()) else { return Vec::new() };
        if !self.ghost_visible() || !self.ghost_valid() {
            return Vec::new();
        }
        let cells: Vec<_> = p.cells.iter().map(|c| (gx + c.0 as usize, gy + c.1 as usize)).collect();
        let shift = self.grid.depth_for(&cells).unwrap_or(0);
        cells.into_iter().filter_map(|c| self.grid.along(c, shift)).collect()
    }

    /// The globe's four corner drop points, in a chance order.
    fn shuffled(&mut self) -> [usize; 4] {
        let mut all = [0, 1, 2, 3];
        for i in (1..4).rev() {
            all.swap(i, self.fleet_rng.range(0, i as i32) as usize);
        }
        all
    }

    /// Picks the globe's drop points for a wave: the first four waves go round the four
    /// corners, later waves take as many corners as they have ships, and the last takes all eight.
    fn pick_drops(&mut self, wave: u32) {
        let ships = waves::ships(wave);
        self.drops = match ships {
            1 => vec![self.tour[(wave.max(1) as usize - 1) % 4]],
            2..=4 => self.shuffled()[..ships].to_vec(),
            n => (0..n.min(spawns().len())).collect(),
        };
    }

    /// Entrances of the wave being built for or fought: the main one, then the
    /// side one that later waves also use.
    pub fn entrances(&self) -> Vec<usize> {
        if crate::grid::globe() {
            return self.drops.clone();
        }
        if self.endless.is_some() {
            return (0..spawns().len()).collect();
        }
        let wave = if self.phase == Phase::Build { self.wave + 1 } else { self.wave };
        let [main, side] = self.spawn_edges;
        if wave >= SIDE_ENTRANCE_WAVE && side != main {
            vec![main, side]
        } else {
            vec![main]
        }
    }
}

/// What the endless wave is called: Hamlet's last words.
pub const ENDLESS_NAME: &str = "The rest is silence";

/// The endless wave: its pests' hp grows by as much again every so many seconds.
const ENDLESS_TOUGHER_SECS: f32 = 100.0;

impl Game {
    /// For trying later waves: starts before a wave with gold to build for it, or, for a
    /// wave past the last, at the win.
    pub fn skip_to(&mut self, wave: u32) {
        let wave = wave.clamp(1, waves::WIN_WAVE + 1);
        self.gold += 150 * (wave as i32 - 1);
        if wave > waves::WIN_WAVE {
            (self.wave, self.over, self.party) = (waves::WIN_WAVE, Some(true), Some(0.0));
            self.phase = Phase::Combat;
            self.say(Moment::Won);
        } else {
            self.wave = wave - 1;
            self.pick_drops(wave);
        }
        self.recompute();
    }

    /// Whether the endless wave is on offer: after the last wave is won.
    pub fn endless_offered(&self) -> bool {
        self.over == Some(true) && self.endless.is_none() && self.wave >= waves::WIN_WAVE
    }

    /// Plays on after the win: one wave with no end, from every side, that grows till it
    /// overwhelms the Bard.
    pub fn go_endless(&mut self) {
        if !self.endless_offered() {
            return;
        }
        self.over = None;
        self.party = None;
        self.wave = waves::WIN_WAVE + 1;
        self.phase = Phase::Combat;
        self.endless = Some(self.time);
        self.endless_due = [self.time, self.time + 30.0, self.time + 12.0];
        self.pick_drops(self.wave);
        // The ships take their turns in a chance order, so the attack comes from here, then there.
        for i in (1..self.drops.len()).rev() {
            self.drops.swap(i, self.fleet_rng.range(0, i as i32) as usize);
        }
        self.ferries = self.drops.iter().map(|&edge| Ferry { edge, leg: Leg::Home, since: self.time, secs: FLY_SECS, load: 0, queens: 0, flyers: 0, next: 0.0 }).collect();
        self.owed = (0, 0);
        self.dropped = 0;
        self.spawn_queue.clear();
        self.goal = None;
        self.cancel_modes();
        self.recompute();
        self.banner = Some((ENDLESS_NAME.to_string(), self.time + 2.5 * self.speed));
        self.flown_at = self.time;
        self.hear(Sound::WaveStart);
    }

    /// How long the endless wave has been held, in seconds.
    pub fn held(&self) -> Option<f32> {
        self.endless.map(|began| self.time - began)
    }

    /// The squares fireworks go up from after the win, and how long they have: markers, and
    /// shapes with or without a tower.
    pub fn fireworks(&self) -> Option<(Vec<(usize, usize)>, f32)> {
        let party = self.party?;
        let (w, h) = (crate::grid::grid_w(), crate::grid::grid_h());
        let all: Vec<(usize, usize)> = (0..w * h).map(|i| (i % w, i / w))
            .filter(|&(x, y)| self.grid.get(x, y).is_some_and(|c| c.piece.is_some() || c.boost.is_some()))
            .collect();
        // No more than the eye can follow, taken evenly from them all.
        let every = all.len().div_ceil(40).max(1);
        Some((all.into_iter().step_by(every).collect(), party))
    }

    /// The endless wave: ships leave the wormhole a few at a time, each drops its load and goes
    /// back for another. With time more go at once, sooner, faster and fuller, and queens and
    /// flying pests come more often.
    fn update_endless(&mut self) {
        let Some(held) = self.held() else { return };
        if self.time >= self.endless_due[1] {
            self.owed.0 += 1;
            self.endless_due[1] = self.time + (45.0 - held / 8.0).max(10.0);
        }
        if self.time >= self.endless_due[2] {
            self.owed.1 += 1;
            self.endless_due[2] = self.time + (14.0 - held / 12.0).max(2.0);
        }
        if self.time >= self.endless_due[0] {
            let (group, secs) = (Ferry::group(held), FLY_SECS / Ferry::speed(held));
            let mut sent = 0;
            for _ in 0..self.ferries.len() {
                if sent == group {
                    break;
                }
                let i = self.dropped % self.ferries.len();
                self.dropped += 1;
                if self.ferries[i].leg != Leg::Home {
                    continue;
                }
                // The first of a group carries what queens and flying pests are owed.
                let (queens, flyers) = std::mem::take(&mut self.owed);
                let f = &mut self.ferries[i];
                (f.leg, f.since, f.secs) = (Leg::Out, self.time, secs);
                (f.load, f.queens, f.flyers) = (Ferry::load(held), queens, flyers);
                sent += 1;
            }
            if sent > 0 {
                self.whoosh();
            }
            self.endless_due[0] = self.time + Ferry::gap(held);
        }
        for i in 0..self.ferries.len() {
            let f = &mut self.ferries[i];
            match f.leg {
                Leg::Home => {}
                Leg::Out if self.time >= f.since + f.secs => (f.leg, f.next) = (Leg::Drop, self.time),
                Leg::Back if self.time >= f.since + f.secs => f.leg = Leg::Home,
                Leg::Out | Leg::Back => {}
                Leg::Drop if f.queens + f.flyers + f.load == 0 => {
                    (f.leg, f.since) = (Leg::Back, self.time);
                    self.whoosh();
                }
                Leg::Drop if self.time >= f.next => {
                    f.next = self.time + Ferry::every(held);
                    let edge = f.edge;
                    use Kind::*;
                    let (kind, elite, fly) = if f.queens > 0 {
                        f.queens -= 1;
                        (Boss, false, false)
                    } else if f.flyers > 0 {
                        f.flyers -= 1;
                        (waves::FLYER, false, true)
                    } else {
                        f.load -= 1;
                        (*self.rng.choose(&[White, Red, Blue, Yellow, Orange, Purple, Slate]), self.rng.chance((0.1 + held / 600.0).min(0.5)), false)
                    };
                    self.spawn_from(edge, kind, elite, fly);
                }
                Leg::Drop => {}
            }
        }
    }

    /// The sound of ships setting off. Those that go together sound once.
    fn whoosh(&mut self) {
        if crate::grid::globe() && self.time - self.whoosh_at > 0.4 {
            self.whoosh_at = self.time;
            self.hear(Sound::PortalFly);
        }
    }

    /// How much of its way out from the wormhole the ship for a way in has flown: 0 at home,
    /// 1 over its drop point. The endless wave's ships each go their own way.
    pub fn ship_out(&self, edge: usize) -> f32 {
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        if let Some(f) = self.ferries.iter().find(|f| f.edge == edge).filter(|_| self.endless.is_some()) {
            let t = smooth(((self.time - f.since) / f.secs).clamp(0.0, 1.0));
            return match f.leg {
                Leg::Home => 0.0,
                Leg::Out => t,
                Leg::Drop => 1.0,
                Leg::Back => 1.0 - t,
            };
        }
        let t = smooth(((self.time - self.flown_at) / FLY_SECS).clamp(0.0, 1.0));
        if self.phase == Phase::Build { 1.0 - t } else { t }
    }
}

/// What a ship of the endless wave is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Leg {
    /// In the wormhole, taking on its next load.
    Home,
    /// Flying out to its drop point.
    Out,
    /// Over its drop point, dropping its load.
    Drop,
    /// Flying back to the wormhole.
    Back,
}

/// A ship of the endless wave.
#[derive(Clone, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Ferry {
    /// The way in it drops at.
    pub edge: usize,
    pub leg: Leg,
    /// When its flight out or back began, and how long that flight takes.
    pub since: f32,
    pub secs: f32,
    /// What is still aboard: pests that walk, queens, and pests that fly.
    pub load: usize,
    pub queens: usize,
    pub flyers: usize,
    /// When it drops the next one.
    next: f32,
}

/// How the endless wave grows with the seconds it has been held.
impl Ferry {
    /// How many ships leave the wormhole together.
    pub fn group(held: f32) -> usize {
        (2 + (held / 90.0) as usize).min(4)
    }

    /// Seconds from one group's leaving to the next's.
    pub fn gap(held: f32) -> f32 {
        (10.0 - held / 30.0).max(6.0)
    }

    /// Pests in a ship's load.
    pub fn load(held: f32) -> usize {
        (12 + (held / 20.0) as usize).min(24)
    }

    /// How many times faster than in the twenty waves the ships fly.
    pub fn speed(held: f32) -> f32 {
        (1.0 + held / 200.0).min(2.5)
    }

    /// Seconds between two pests dropped by one ship.
    pub fn every(held: f32) -> f32 {
        (0.3 - held / 2000.0).max(0.12)
    }
}

/// How long a pest falls from a flying portal to the globe's ground.
pub const DROP_SECS: f32 = 1.2;
/// How long a ship flies between the wormhole over the far rim and its drop point.
pub const FLY_SECS: f32 = 1.4;

impl Game {
    fn spawn_creep(&mut self, kind: Kind, elite: bool) {
        self.spawn(kind, elite, false);
    }

    /// How much hp a pest has now for each of its kind's: by the wave, and in the endless wave
    /// more and more as it goes on.
    fn hp_mult(&self) -> f32 {
        waves::wave_hp_mult(self.wave) * self.endless.map_or(1.0, |began| 1.0 + (self.time - began) / ENDLESS_TOUGHER_SECS)
    }

    /// Sends a pest in: one that walks, or one that flies straight at the Bard.
    fn spawn(&mut self, kind: Kind, elite: bool, fly: bool) {
        let edge = if crate::grid::globe() {
            // The ships take turns, so each drops a stream of its own.
            self.dropped += 1;
            self.drops[(self.dropped - 1) % self.drops.len()]
        } else if self.wave >= SIDE_ENTRANCE_WAVE && self.rng.chance(0.4) {
            self.spawn_edges[1]
        } else {
            self.spawn_edges[0]
        };
        self.spawn_from(edge, kind, elite, fly);
    }

    /// Sets a pest down at a way in.
    fn spawn_from(&mut self, edge: usize, kind: Kind, elite: bool, fly: bool) {
        let (sx, sy) = spawns()[edge];
        let hp_mult = self.hp_mult() * if elite { waves::ELITE_HP } else { 1.0 } * if fly { waves::FLYER_HP } else { 1.0 };
        let mut c = Creep::new(kind, sx as f32 + 0.5, sy as f32 + 0.5, hp_mult);
        c.elite = elite;
        c.fly = fly;
        if crate::grid::globe() {
            // It waits in the ship till that is over its drop point.
            // An endless wave's ship is there already.
            let wait = if self.endless.is_some() { 0.0 } else { (self.flown_at + FLY_SECS - self.time).max(0.0) };
            c.drop = DROP_SECS + wait;
        }
        c.speed_mult = waves::wave_speed_mult(self.wave);
        if self.time < self.frost_until {
            (c.slow_until, c.slow_factor) = (self.frost_until, 0.5);
        }
        self.creeps.push(Some(c));
        if kind == Kind::Boss {
            self.say(Moment::BossArrives);
        }
    }

    /// Moves the game on by `dt` seconds of real time. Waves run at the
    /// chosen speed, in small steps so that nothing is skipped.
    pub fn advance(&mut self, dt: f32) {
        let mut left = dt * if self.phase == Phase::Combat { self.speed } else { 1.0 };
        while left > 1e-5 {
            self.update(left.min(MAX_STEP));
            left -= MAX_STEP;
        }
    }

    pub fn update(&mut self, dt: f32) {
        if self.over.is_some() {
            // The game's clock stands still; the fireworks' own runs on.
            if let Some(party) = self.party.as_mut() {
                *party += dt;
            }
            return;
        }
        self.time += dt;
        // Cards run down only while there is a wave to use them on.
        if self.phase == Phase::Build {
            let time = self.time;
            let timers = [&mut self.overcharge_until, &mut self.chill_flame_until, &mut self.frost_until];
            let cards = self.towers.iter_mut().flatten().flat_map(|t| t.temporary.iter_mut().map(|(_, until)| until));
            for until in timers.into_iter().chain(cards) {
                if *until > time - dt {
                    *until += dt;
                }
            }
        }
        for t in self.towers.iter_mut().flatten() {
            t.temporary.retain(|(_, until)| *until > self.time);
        }

        // Whatever the gold went on, don't leave an unaffordable tower armed.
        if self.pending_family.map(|f| self.gold < tower_def(f).cost).unwrap_or(false) {
            self.pending_family = None;
        }
        if self.gold < BOMB_COST {
            self.pending_bomb = false;
        }
        if self.towers.iter().all(|t| t.is_none()) {
            self.pending_sell = false;
        }
        if self.pending_crescendo && self.crescendo_barred().is_some() {
            self.pending_crescendo = false;
        }
        self.drop_spent_brush();

        self.update_bombs();

        // The colour holds while building, so waiting for a good one is no use.
        if self.phase == Phase::Combat
            && self.tune.advance(dt, &self.profile.families())
            && self.time >= self.speech.1
            && self.voice_rng.chance(TUNE_VERSE_CHANCE)
        {
            self.say(Moment::Tune(self.tune.now));
        }

        if self.phase == Phase::Combat {
            for s in self.spawn_queue.iter_mut() {
                s.delay -= dt;
            }
            let (due, later): (Vec<Spawn>, Vec<Spawn>) =
                self.spawn_queue.drain(..).partition(|s| s.delay <= 0.0);
            self.spawn_queue = later;
            for s in due {
                self.spawn(s.kind, s.elite, s.fly);
            }
            self.update_endless();
        }

        if self.phase == Phase::Combat {
            self.walk(dt);
        }
        self.update_creeps(dt);
        self.update_towers(dt);
        self.update_projs(dt);
        self.update_crescendo(dt);

        // Burn, poison and chain damage only lower hp; pay out for those here.
        for cid in 0..self.creeps.len() {
            if self.creeps[cid].as_ref().map(|c| c.hp <= 0.0).unwrap_or(false) {
                self.on_kill(cid);
            }
        }

        if self.phase == Phase::Combat
            && self.endless.is_none()
            && self.spawn_queue.is_empty()
            && self.creeps.iter().all(|c| c.is_none())
            && self.projs.is_empty()
        {
            self.gold_bonus = 0;
            self.crescendos.clear();
            self.profile_dirty = true;
            self.hear(Sound::WaveClear);
            self.flown_at = self.time;
            let bonus = 25 + 10 * self.wave as i32;
            self.gold += bonus;
            self.float(
                self.grid.bard.0 as f32 + 0.5,
                self.grid.bard.1 as f32 + 0.5,
                format!("+{}", bonus),
                "#ffd54f",
            );
            if self.hand_cards.len() < 6 {
                self.draw_card();
            }
            if self.wave >= waves::WIN_WAVE {
                self.over = Some(true);
                self.party = Some(0.0);
                self.gain_xp(WIN_XP, 0);
                self.say(Moment::Won);
            } else {
                self.phase = Phase::Build;
                self.offer = crate::grid::random_piece(&mut self.rng);
                self.shelved_offer = None;
                // Picked now so the build phase can show them.
                self.spawn_edges =
                    [self.rng.range(0, 3) as usize, self.rng.range(0, 3) as usize];
                self.pick_drops(self.wave + 1);
                self.goal = None;
                self.come_down();
                self.say(Moment::Before(self.wave + 1));
                // Turn now, so that everything is built for the coming wave.
                if self.grid.view != self.wave_view() {
                    self.turn();
                    self.changed = Some(Change::Turned);
                    let text = format!("Wave {}: {} view", self.wave + 1, self.grid.view.name());
                    self.banner = Some((text, self.time + 2.5));
                    let line = if self.grid.upright() { "column" } else { "row" };
                    self.notify_for(NEWS_SECS, format!(
                        "Wave {}: you now see the board from its {}. Each shape slid along its {line} by its depth, towers and all; the Bard and the markers stand elsewhere here.",
                        self.wave + 1, self.grid.view.name()));
                } else if let Some(tilt) = waves::tilt(self.wave + 1) {
                    self.roll(tilt);
                }
            }
        }

        self.floats.retain(|f| f.until > self.time);
        self.notices.retain(|n| n.1 > self.time);
        if let Some((_, until)) = self.banner {
            if until < self.time {
                self.banner = None;
            }
        }

        if self.flame_hp <= 0 && self.over.is_none() {
            self.over = Some(false);
            self.profile_dirty = true;
            self.say(Moment::Lost);
        }
    }

    fn update_bombs(&mut self) {
        let time = self.time;
        self.blasts.retain(|b| b.1 > time);
        let due: Vec<(usize, usize)> =
            self.bombs.iter().filter(|b| b.explode_at <= time).map(|b| b.cell).collect();
        if due.is_empty() {
            return;
        }
        self.bombs.retain(|b| b.explode_at > time);
        for (x, y) in due {
            if let Some(slot) = self.grid.remove_cell(x, y) {
                self.towers[slot] = None;
                if self.selected_tower == Some(slot) {
                    self.selected_tower = None;
                }
            }
            self.blasts.push(((x, y), time + BLAST_SECS));
            self.hear(Sound::BombBlast);
        }
        self.recompute();
    }

    pub fn toggle_pending_bomb(&mut self) {
        let arm = !self.pending_bomb;
        self.cancel_modes();
        self.selected_tower = None;
        self.pending_bomb = arm;
    }

    /// Lights a bomb on a piece cell; the blast takes the block and any tower.
    pub fn place_bomb(&mut self, x: usize, y: usize) {
        let taken = self.bombs.iter().any(|b| b.cell == (x, y));
        let on_piece = self.grid.get(x, y).map(|c| c.piece.is_some()).unwrap_or(false);
        if self.gold < BOMB_COST || taken || !on_piece {
            self.hear(Sound::Refused);
            return;
        }
        self.gold -= BOMB_COST;
        self.hear(Sound::BombFuse);
        self.bombs.push(Bomb { cell: (x, y), explode_at: self.time + BOMB_FUSE });
        // One at a time: a stray second click would be an expensive mistake.
        self.pending_bomb = false;
    }

    /// The boss wave being fought, or else the next one.
    pub fn boss_wave(&self) -> Option<u32> {
        let from = if self.phase == Phase::Combat { self.wave } else { self.wave + 1 };
        (from..=waves::WIN_WAVE).find(|w| waves::summary(*w).iter().any(|(k, _)| *k == Kind::Boss))
    }

    /// Why the Crescendo can't be raised now, if it can't.
    pub fn crescendo_barred(&self) -> Option<String> {
        let boss_left = self.spawn_queue.iter().any(|s| s.kind == Kind::Boss)
            || self.creeps.iter().flatten().any(|c| c.kind == Kind::Boss && c.hp > 0.0);
        let most = if self.endless.is_some() { crescendo::ENDLESS_STANDS } else { 1 };
        let short = crescendo::COST - self.gold;
        if self.crescendos.len() >= most {
            Some(if most == 1 { "It is singing now".into() } else { format!("All {most} are singing") })
        } else if self.endless.is_some() {
            // The endless wave always has a queen coming.
            (short > 0).then(|| format!("{short}g short: sell towers?"))
        } else if self.phase != Phase::Combat || self.boss_wave() != Some(self.wave) {
            Some(self.boss_wave().map_or("No more bosses".into(), |w| format!("During a boss wave; next: wave {w}")))
        } else if !boss_left {
            Some("No boss left in this wave".into())
        } else {
            (short > 0).then(|| format!("{short}g short: sell towers?"))
        }
    }

    pub fn toggle_pending_crescendo(&mut self) {
        let arm = !self.pending_crescendo && self.crescendo_barred().is_none();
        self.cancel_modes();
        self.selected_tower = None;
        self.pending_crescendo = arm;
    }

    /// A block with nothing on it.
    pub fn free_block(&self, x: usize, y: usize) -> bool {
        self.grid.get(x, y).is_some_and(|c| c.piece.is_some() && c.tower.is_none())
            && !self.crescendos.iter().any(|c| c.cell == (x, y))
    }

    pub fn place_crescendo(&mut self, x: usize, y: usize) {
        if self.crescendo_barred().is_some() || !self.free_block(x, y) {
            self.hear(Sound::Refused);
            return;
        }
        self.gold -= crescendo::COST;
        self.crescendos.push(Crescendo::new((x, y)));
        self.pending_crescendo = false;
        self.hear(Sound::TowerBuild);
        self.say(Moment::LastStand);
    }

    /// Each strikes the boss nearest the Bard, anywhere on the board.
    fn update_crescendo(&mut self, dt: f32) {
        // One goes with its block, if that was bombed or gnawed away.
        let grid = &self.grid;
        self.crescendos.retain(|c| grid.get(c.cell.0, c.cell.1).is_some_and(|cell| cell.piece.is_some()));
        let bard = self.grid.bard;
        for i in 0..self.crescendos.len() {
            let c = &mut self.crescendos[i];
            c.cd = (c.cd - dt).max(0.0);
            if c.cd > 0.0 {
                continue;
            }
            let far = |b: &Creep| {
                let steps = self.dist[b.y as usize * crate::grid::grid_w() + b.x as usize];
                let straight = (b.x - bard.0 as f32 - 0.5).hypot(b.y - bard.1 as f32 - 0.5);
                (steps, straight)
            };
            let nearest = self.creeps.iter().enumerate()
                .filter_map(|(id, b)| Some((id, b.as_ref()?)))
                .filter(|(_, b)| b.kind == Kind::Boss && b.hp > 0.0)
                .min_by(|a, b| far(a.1).partial_cmp(&far(b.1)).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(id, _)| id);
            let Some(boss) = nearest.and_then(|id| self.creeps[id].as_mut()) else { continue };
            boss.hp -= boss.max_hp * crescendo::SHARE;
            boss.flash = 0.1;
            let at = (boss.x, boss.y);
            let c = &mut self.crescendos[i];
            c.shot = Some((at, self.time));
            c.cd = crescendo::RELOAD;
            self.hear(Sound::Crescendo);
        }
    }

    /// Open ground with no creep standing on it.
    fn can_place(&self, cells: &[(usize, usize)]) -> bool {
        self.grid.can_place(cells)
            && self.grid.has_depth(cells)
            && !self
                .creeps
                .iter()
                .flatten()
                .any(|c| cells.contains(&(c.x as usize, c.y as usize)))
    }

    fn update_creeps(&mut self, dt: f32) {
        let time = self.time;
        let mut need_recompute = false;
        let wells = self.wells();
        for cid in 0..self.creeps.len() {
            let Some(creep) = self.creeps[cid].as_mut() else {
                continue;
            };
            if creep.hp <= 0.0 {
                continue;
            }
            if time < creep.burn_until {
                creep.hp -= creep.burn_dps * dt;
            }
            if time < creep.poison_until {
                creep.hp -= creep.poison_dps * dt;
            }
            if creep.hp <= 0.0 {
                continue;
            }
            if creep.flash > 0.0 {
                creep.flash -= dt;
            }
            if creep.drop > 0.0 {
                creep.drop -= dt;
                continue;
            }
            let (cx, cy) = (creep.x as usize, creep.y as usize);
            let bard = self.grid.bard;
            if (cx, cy) == bard {
                let d = creep::def(creep.kind).dmg;
                self.flame_hp -= d;
                self.float(
                    bard.0 as f32 + 0.5,
                    bard.1 as f32,
                    format!("-{}", d),
                    "#ff5252",
                );
                self.creeps[cid] = None;
                // One cry at a time.
                if self.time >= self.speech.1 {
                    self.say(Moment::Hurt(self.flame_hp));
                }
                self.hurt_in = self.wave;
                self.hear(Sound::BardHurt);
                self.climb();
                continue;
            }
            if creep.fly {
                // Straight at the Bard, over every shape.
                let (dx, dy) = (bard.0 as f32 + 0.5 - creep.x, bard.1 as f32 + 0.5 - creep.y);
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let step = (creep.effective_speed(time) * dt).min(len);
                creep.x += dx / len * step;
                creep.y += dy / len * step;
                continue;
            }
            let cur = self.dist[cy * crate::grid::grid_w() + cx];
            let mut speed = creep.effective_speed(time);
            if time < self.chill_flame_until {
                let dx = creep.x - (bard.0 as f32 + 0.5);
                let dy = creep.y - (bard.1 as f32 + 0.5);
                if dx * dx + dy * dy < 2.5 * 2.5 {
                    speed *= 0.7;
                }
            }
            // Wells don't add up.
            if wells.iter().any(|&(x, y)| (creep.x - x).powi(2) + (creep.y - y).powi(2) < WELL_RANGE * WELL_RANGE) {
                speed *= 0.5;
            }
            if cur == path::INF {
                // Protected shapes hold until there is nothing else to break,
                // or a sealed Bard would leave the wave without an end.
                let spare = self.grid.pieces.iter().any(|p| !p.protected && !p.cells.is_empty());
                let mut target = None;
                // Its own square first: a straight walk can end on a shape.
                for (dx, dy) in [(0i32, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx < 0 || ny < 0 {
                        continue;
                    }
                    let (nx, ny) = (nx as usize, ny as usize);
                    if let Some(cell) = self.grid.get(nx, ny) {
                        if let Some(pid) = cell.piece {
                            if !(spare && self.grid.pieces[pid].protected) {
                                target = Some((nx, ny));
                                break;
                            }
                        }
                    }
                }
                if let Some((tx, ty)) = target {
                    creep.attack_cd -= dt;
                    if creep.attack_cd <= 0.0 {
                        creep.attack_cd = 1.0;
                        let pid = self.grid.get(tx, ty).unwrap().piece.unwrap();
                        let piece = &mut self.grid.pieces[pid];
                        piece.hp -= 1.0;
                        if piece.hp <= 0.0 {
                            let lost = self.grid.destroy_piece(pid);
                            for lt in lost {
                                let cell = self.towers[lt].as_ref().unwrap().cell;
                                self.towers[lt] = None;
                                if let Some(c) = self.grid.get_mut(cell.0, cell.1) {
                                    c.tower = None;
                                }
                                if self.selected_tower == Some(lt) {
                                    self.selected_tower = None;
                                }
                            }
                            need_recompute = true;
                        }
                    }
                    creep.attacking = Some((tx, ty));
                } else {
                    let mut nearest: Option<((f32, f32), f32)> = None;
                    for piece in self.grid.pieces.iter() {
                        if spare && piece.protected {
                            continue;
                        }
                        for &(x, y) in &piece.cells {
                            let dx = x as f32 + 0.5 - creep.x;
                            let dy = y as f32 + 0.5 - creep.y;
                            let d2 = dx * dx + dy * dy;
                            if nearest.map(|(_, bd)| d2 < bd).unwrap_or(true) {
                                nearest = Some(((x as f32 + 0.5, y as f32 + 0.5), d2));
                            }
                        }
                    }
                    if let Some(((tx, ty), _)) = nearest {
                        let dx = tx - creep.x;
                        let dy = ty - creep.y;
                        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                        let step = speed * dt;
                        if step >= len {
                            creep.x = tx;
                            creep.y = ty;
                        } else {
                            creep.x += dx / len * step;
                            creep.y += dy / len * step;
                        }
                    }
                    creep.attacking = None;
                }
                continue;
            }
            creep.attacking = None;
            if let Some((nx, ny)) = path::next_cell(&self.grid, &self.dist, cx, cy) {
                let tx = nx as f32 + 0.5;
                let ty = ny as f32 + 0.5;
                let dx = tx - creep.x;
                let dy = ty - creep.y;
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let step = speed * dt;
                if step >= len {
                    creep.x = tx;
                    creep.y = ty;
                } else {
                    creep.x += dx / len * step;
                    creep.y += dy / len * step;
                }
            }
        }
        if need_recompute {
            self.recompute();
        }
    }

    /// Takes the Bard to a cell; creeps turn to follow.
    fn step_to(&mut self, to: (usize, usize), climb: bool) {
        self.hear(if climb { Sound::BardClimb } else { Sound::BardStep });
        self.stride = (self.grid.bard, self.time, climb);
        self.grid.move_bard(to);
        self.recompute();
    }

    /// Walks towards the goal, a step at a time.
    fn walk(&mut self, dt: f32) {
        self.step_cd -= dt;
        if self.goal.is_none() || self.step_cd > 0.0 {
            return;
        }
        self.step_cd = STEP_SECS;
        if let Some(&next) = self.walk_route().get(1) {
            if self.goal == Some(next) {
                self.goal = None;
            }
            let (x, y) = self.grid.bard;
            self.step_to(next, x.abs_diff(next.0) + y.abs_diff(next.1) > 1);
        } else {
            self.goal = None;
        }
    }

    /// Starts choosing where the Bard walks, in the view the next wave attacks.
    pub fn choose_walk(&mut self) {
        if self.phase != Phase::Build || self.over.is_some() {
            return;
        }
        self.cancel_modes();
        self.return_hand(); // or the next click would place it
        if self.grid.view != self.wave_view() {
            self.turn();
        }
        self.selected_tower = None;
        if self.walk_barred().is_some() {
            self.notify(WALLED_IN.into());
            self.hear(Sound::Refused);
            return;
        }
        self.pending_walk = true;
        self.recompute();
    }

    /// On the move, or hit by a creep in this wave.
    pub fn bard_troubled(&self) -> bool {
        self.bard_moving() || (self.phase == Phase::Combat && self.hurt_in == self.wave)
    }

    /// Cells from the Bard to its goal, both included.
    pub fn walk_route(&self) -> Vec<(usize, usize)> {
        let Some(goal) = self.goal else { return Vec::new() };
        path::stride_route(&self.grid, self.grid.bard, goal)
    }

    /// No creep of the next wave can walk to the goal, so they will attack shapes.
    pub fn goal_is_sealed(&self) -> bool {
        let Some(goal) = self.goal else { return false };
        let dist = path::flow_to(&self.grid, goal);
        self.entrances().into_iter().all(|e| dist[spawns()[e].1 * crate::grid::grid_w() + spawns()[e].0] == path::INF)
    }

    /// Why the Bard can't be sent for a walk now, if it can't.
    pub fn walk_barred(&self) -> Option<&'static str> {
        if self.over.is_some() {
            return Some("The game is over.");
        }
        if self.phase != Phase::Build {
            return Some(if self.goal.is_some() {
                "It is on its walk now. Choose the next one when this wave is over."
            } else {
                "A walk is chosen between waves. Wait until this wave is over."
            });
        }
        // The board turns to the wave's view before the choice.
        if self.grid.view != self.wave_view() {
            return None;
        }
        let steps = path::stride_flow(&self.grid, self.grid.bard);
        let any = steps.iter().enumerate().any(|(i, d)| {
            (1..=WALK_STEPS).contains(d)
                && self.grid.bard_fits((i % crate::grid::grid_w(), i / crate::grid::grid_w()))
        });
        (!any).then_some(WALLED_IN)
    }

    /// Steps the nearest creep would need to a cell, counting those yet to come.
    fn safety(&self, cell: (usize, usize)) -> u16 {
        let dist = path::flow_to(&self.grid, cell);
        let at = |(x, y): (usize, usize)| dist[y * crate::grid::grid_w() + x];
        let here = self.creeps.iter().flatten().map(|c| at((c.x as usize, c.y as usize)));
        let coming = self.entrances().into_iter().filter(|_| !self.spawn_queue.is_empty());
        here.chain(coming.map(|e| at(spawns()[e]))).min().unwrap_or(0)
    }

    /// Once a wave, a Bard under attack strides over a block next to it, if
    /// that takes it further from the creeps.
    fn climb(&mut self) {
        if self.climbed_from.is_some() || self.flame_hp <= 0 {
            return;
        }
        let (x, y) = self.grid.bard;
        let over = path::strides(&self.grid, (x, y))
            .into_iter()
            .filter(|&c| x.abs_diff(c.0) + y.abs_diff(c.1) > 1 && self.grid.bard_fits(c))
            .map(|to| (to, self.safety(to)));
        let Some((to, safe)) = over.max_by_key(|c| c.1) else { return };
        if safe > self.safety((x, y)).saturating_add(2) {
            self.climbed_from = Some([self.grid.bard, self.grid.other_bard]);
            self.goal = None;
            self.step_to(to, true);
            self.say(Moment::Climb);
        }
    }

    /// After the wave, the Bard climbs back to where it was.
    fn come_down(&mut self) {
        let Some([home, other]) = self.climbed_from.take() else { return };
        if self.grid.blocked(home.0, home.1) {
            return;
        }
        self.step_to(home, true);
        if !self.grid.other_cells().iter().any(|c| c.0 == other) {
            self.grid.other_bard = other;
        }
    }

    /// Where to draw the Bard, and how high it is off the ground.
    pub fn bard_at(&self) -> ((f32, f32), f32) {
        let (from, since, climb) = self.stride;
        let to = self.grid.bard;
        let t = ((self.time - since) / STRIDE_SECS).clamp(0.0, 1.0);
        let mid = |a: usize, b: usize| a as f32 + (b as f32 - a as f32) * t + 0.5;
        if t >= 1.0 {
            return ((to.0 as f32 + 0.5, to.1 as f32 + 0.5), 0.0);
        }
        let height = if climb { (t * std::f32::consts::PI).sin() * 0.7 } else { 0.0 };
        ((mid(from.0, to.0), mid(from.1, to.1)), height)
    }

    pub fn bard_moving(&self) -> bool {
        self.time - self.stride.1 < STRIDE_SECS || (self.phase == Phase::Combat && self.goal.is_some())
    }

    fn update_towers(&mut self, dt: f32) {
        for t in self.towers.iter_mut().flatten() {
            t.cd_left -= dt;
        }
        let mut fires: Vec<(usize, f32, Vec<Proj>)> = Vec::new();
        for (slot, t) in self.towers.iter().enumerate() {
            let Some(t) = t else { continue };
            if t.cd_left > 0.0 {
                continue;
            }
            let stats = self.tower_stats(t);
            let (x, y) = (t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.5);
            // Creeps in range, those closest to the flame first.
            let mut targets: Vec<(usize, f32)> = Vec::new();
            for (cid, c) in self.creeps.iter().enumerate() {
                let Some(c) = c.as_ref().filter(|c| c.hp > 0.0 && (!c.fly || c.hop || t.family.anti_air())) else { continue };
                let d2 = (c.x - x).powi(2) + (c.y - y).powi(2);
                if d2 > stats.range * stats.range {
                    continue;
                }
                let d = self.dist[c.y as usize * crate::grid::grid_w() + c.x as usize];
                targets.push((cid, if d == path::INF { 10000.0 + d2 } else { d as f32 }));
            }
            if targets.is_empty() {
                continue;
            }
            targets.sort_by(|a, b| a.1.total_cmp(&b.1));
            // Spare shots double up when there are few targets.
            let volley = (0..stats.shots as usize)
                .map(|i| Proj {
                    x,
                    y,
                    target: targets[i % targets.len()].0,
                    speed: 8.0,
                    dead: false,
                    hit: stats.hit,
                })
                .collect();
            fires.push((slot, 1.0 / stats.rate, volley));
        }
        for (slot, cd, volley) in fires {
            if let Some(t) = self.towers[slot].as_mut() {
                t.cd_left = cd;
                let shot = Sound::Shot(t.family);
                self.hear(shot);
            }
            self.projs.extend(volley);
        }
    }

    fn tower_boosts(&self, t: &Tower) -> Vec<Boost> {
        self.boosts_at(t.cell.0, t.cell.1)
    }

    /// Boosts on a cell: the map tile's and the piece's.
    pub fn boosts_at(&self, x: usize, y: usize) -> Vec<Boost> {
        let mut boosts = Vec::new();
        if let Some(cell) = self.grid.get(x, y) {
            boosts.extend(cell.boost);
            if let (Some(pid), Some(idx)) = (cell.piece, cell.piece_cell_idx) {
                boosts.extend(self.grid.pieces[pid].boosts[idx]);
            }
        }
        boosts
    }

    /// Whether a tower has the Bard's colour.
    pub fn in_tune(&self, t: &Tower) -> bool {
        t.family == self.tune.now
    }

    /// A tower's stats right now, with the Bard's colour counted in.
    pub fn tower_stats(&self, t: &Tower) -> Stats {
        let mut s = self.untuned_stats(t);
        if self.in_tune(t) {
            s.scale_dmg(TUNE_BOOST);
            s.rate *= TUNE_BOOST;
        }
        s
    }

    /// Centers of towers with a gravity well.
    pub fn wells(&self) -> Vec<(f32, f32)> {
        self.towers
            .iter()
            .flatten()
            .filter(|t| t.temporary.iter().any(|(c, _)| *c == Card::GravityWell))
            .map(|t| (t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.5))
            .collect()
    }

    /// A tower's stats with upgrades, buffs and boost tiles.
    pub fn untuned_stats(&self, t: &Tower) -> Stats {
        let mut s = t.stats();
        for b in self.tower_boosts(t) {
            let family = match b {
                Boost::Range => {
                    s.range += 0.2 * tower_def(t.family).range;
                    continue;
                }
                Boost::FireRate => {
                    s.rate *= 1.2;
                    continue;
                }
                Boost::Damage => {
                    s.scale_dmg(1.2);
                    continue;
                }
                Boost::Gold => {
                    s.hit.bounty += GOLD_BOOST;
                    continue;
                }
                Boost::Protected => continue,
                _ => b.family(),
            };
            if family == Some(t.family) {
                s.scale_dmg(1.25);
            }
        }
        if self.time < self.overcharge_until && t.family == Family::Yellow {
            s.scale_dmg(1.5);
        }
        s
    }

    fn update_projs(&mut self, dt: f32) {
        for i in 0..self.projs.len() {
            let target = self.projs[i].target;
            let Some(creep) = self.creeps.get(target).and_then(|c| c.as_ref()) else {
                self.projs[i].dead = true;
                continue;
            };
            if creep.hp <= 0.0 {
                self.projs[i].dead = true;
                continue;
            }
            let (cx, cy) = (creep.x, creep.y);
            let dx = cx - self.projs[i].x;
            let dy = cy - self.projs[i].y;
            let len = (dx * dx + dy * dy).sqrt();
            if len < 0.35 {
                self.projs[i].dead = true;
                let hit = self.projs[i].hit;
                self.hit_creep(target, &hit);
                continue;
            }
            let step = self.projs[i].speed * dt;
            self.projs[i].x += dx / len * step;
            self.projs[i].y += dy / len * step;
        }
        self.projs.retain(|p| !p.dead);
    }

    /// Lands a shot: full effect on the target, part of it on splash and
    /// chain targets. Deaths are paid out at the end of the frame.
    fn hit_creep(&mut self, cid: usize, hit: &Hit) {
        let Some(c) = self.creeps[cid].as_ref() else { return };
        let (x, y) = (c.x, c.y);
        self.apply_hit(cid, hit, 1.0);
        let near = |c: &Creep, r: f32| (c.x - x).powi(2) + (c.y - y).powi(2) < r * r;
        let others: Vec<(usize, bool, bool)> = self
            .creeps
            .iter()
            .enumerate()
            .filter_map(|(id, c)| Some((id, c.as_ref()?)))
            .filter(|(id, c)| *id != cid && c.hp > 0.0 && (!c.fly || c.hop || hit.family.anti_air()))
            .map(|(id, c)| (id, near(c, hit.splash), near(c, 2.0)))
            .collect();
        let mut arcs = hit.chain;
        for (id, in_splash, in_arc) in others {
            let arc = in_arc && arcs > 0;
            if arc {
                arcs -= 1;
            }
            if in_splash || arc {
                self.apply_hit(id, hit, SPREAD);
            }
        }
    }

    fn apply_hit(&mut self, cid: usize, hit: &Hit, share: f32) {
        let time = self.time;
        let Some(c) = self.creeps[cid].as_mut() else { return };
        let boss = c.kind == Kind::Boss;
        let mut mult = creep::colour_mult(c.kind, hit.color);
        if mult < 1.0 {
            mult += (1.0 - mult) * hit.ignore_resist;
        }
        if boss {
            mult *= hit.boss_mult;
        }
        if c.fly {
            // Two colours on one that flies do more together, and the first hit brings it down to a hop.
            if (c.hit_by | 1 << hit.family as u8).count_ones() >= 2 {
                mult *= creep::SYNERGY;
            }
            c.hop = true;
        }
        c.hp -= hit.dmg * mult * share;
        c.flash = 0.1;
        c.bounty = hit.bounty;
        c.hit_by |= 1 << hit.family as u8;
        if hit.slow_factor < 1.0 {
            // Bosses only feel half of a slow.
            let f = if boss { (1.0 + hit.slow_factor) / 2.0 } else { hit.slow_factor };
            c.slow_factor = if time < c.slow_until { c.slow_factor.min(f) } else { f };
            c.slow_until = (time + hit.slow_secs).max(c.slow_until);
        }
        if hit.burn_dps > 0.0 {
            let burn = hit.burn_dps * mult;
            c.burn_dps = if time < c.burn_until { c.burn_dps.max(burn) } else { burn };
            c.burn_until = time + DOT_SECS;
        }
        if hit.poison_dps > 0.0 {
            let old = if time < c.poison_until { c.poison_dps } else { 0.0 };
            let cap = (hit.poison_cap * mult).max(old);
            c.poison_dps = (old + hit.poison_dps * mult).min(cap);
            c.poison_until = time + DOT_SECS;
        }
    }

    fn gain_xp(&mut self, xp: u32, families: u8) {
        for n in self.profile.gain(xp, families) {
            self.notices.push((n, self.time + 6.0));
        }
    }

    fn on_kill(&mut self, cid: usize) {
        let Some(c) = self.creeps[cid].take() else { return };
        let (x, y) = (c.x, c.y);
        let worth = creep::def(c.kind).gold * if c.elite { 2 } else { 1 };
        let g = worth + self.gold_bonus + c.bounty;
        self.gain_xp(worth as u32, c.hit_by);
        self.gold += g;
        self.kills += 1;
        self.hear(Sound::PestDie);
        self.float(x, y, format!("+{}", g), "#ffd54f");
        if c.kind == Kind::Boss {
            self.say(Moment::BossFalls);
        }
    }

    pub fn buy_offer(&mut self) {
        let cost = self.offer.cost();
        if self.gold < cost || self.hand.is_some() {
            return;
        }
        self.gold -= cost;
        self.hand = Some(self.offer.clone());
        self.cancel_modes();
        self.selected_tower = None; // its menu would cover the board
        self.offer = match self.shelved_offer.take() {
            Some(p) => p,
            None => crate::grid::random_piece(&mut self.rng),
        };
    }

    /// Puts the held piece back in the shop for a full refund.
    pub fn return_hand(&mut self) {
        if let Some(p) = self.hand.take() {
            self.gold += p.cost();
            self.shelved_offer = Some(std::mem::replace(&mut self.offer, p));
        }
    }

    /// Esc: drop an armed tower or card first, otherwise return the held piece.
    pub fn escape(&mut self) {
        if self.armed() {
            self.cancel_modes();
        } else if self.selected_tower.take().is_none() {
            self.return_hand();
        }
    }

    pub fn reroll_offer(&mut self) {
        if self.gold < 6 {
            return;
        }
        self.gold -= 6;
        self.offer = crate::grid::random_piece(&mut self.rng);
    }

    pub fn rotate_hand(&mut self) {
        if let Some(p) = self.hand.as_mut() {
            p.rotate();
            self.hand_turned = true;
            self.hear(Sound::PieceTurn);
        }
    }

    pub fn place_hand(&mut self, x: usize, y: usize) {
        let Some(piece) = self.hand.clone() else {
            return;
        };
        let cells: Vec<(usize, usize)> = piece
            .cells
            .iter()
            .map(|(dx, dy)| (x + *dx as usize, y + *dy as usize))
            .collect();
        if !self.can_place(&cells) {
            self.hear(Sound::Refused);
            if self.grid.can_place(&cells) && !self.grid.has_depth(&cells) {
                let text = format!("No room in the {} view", self.grid.view.other().name());
                self.float(x as f32 + 0.5, y as f32, text, "#ff8a65");
            }
            return;
        }
        self.grid.place(&piece, x, y);
        self.hear(Sound::PiecePlace);
        self.hand = None;
        self.recompute();
    }

    pub fn buy_tower(&mut self, family: Family, x: usize, y: usize) {
        let d = tower_def(family);
        if self.gold < d.cost || !self.profile.has_tower(family) {
            self.hear(Sound::Refused);
            return;
        }
        let info = self
            .grid
            .get(x, y)
            .map(|c| (c.piece, c.tower, c.boost));
        let Some((pid, tower, boost)) = info else {
            return;
        };
        if pid.is_none() || tower.is_some() || !self.free_block(x, y) {
            self.hear(Sound::Refused);
            return;
        }
        let slot = self.towers.len();
        if let Some(cell) = self.grid.get_mut(x, y) {
            cell.tower = Some(slot);
        }
        if boost == Some(Boost::Protected) {
            self.grid.pieces[pid.unwrap()].protected = true;
        }
        self.towers.push(Some(Tower::new(family, (x, y))));
        self.hear(Sound::TowerBuild);
        self.gold -= d.cost;
    }

    pub fn research_slot(&self, family: Family, path: Path, tier: u8) -> Slot {
        if let Some(lock) = self.profile.lock(family, path, tier) {
            return Slot::Locked(lock);
        }
        let built = || self.towers.iter().flatten().filter(|t| t.family == family);
        Slot::Open {
            cost: upgrades::cost(family, tier),
            owned: built().filter(|t| t.tiers[path as usize] >= tier).count(),
            built: built().count(),
        }
    }

    pub fn upgrade_state(&self, t: &Tower, path: Path) -> UpgradeState {
        let tier = t.tiers[path as usize] + 1;
        if tier as usize > TIERS {
            return UpgradeState::Maxed;
        }
        if tier >= 3 && t.tiers[path.other() as usize] >= 3 {
            return UpgradeState::Blocked;
        }
        match self.profile.lock(t.family, path, tier) {
            Some(lock) => UpgradeState::Locked(lock),
            None => UpgradeState::Ready { tier, cost: upgrades::cost(t.family, tier) },
        }
    }

    /// Whether this tower can take this upgrade next, or why not.
    pub fn upgrade_fit(&self, t: &Tower, (family, path, tier): (Family, Path, u8)) -> Result<(), String> {
        if t.family != family {
            return Err(format!("Needs a {} tower", family.name()));
        }
        let have = t.tiers[path as usize];
        if have >= tier {
            return Err(format!("Already has {}", upgrades::upgrade(family, path, tier).name));
        }
        if tier >= 3 && t.tiers[path.other() as usize] >= 3 {
            return Err(format!("{} path is past tier 2", path.other().name()));
        }
        if self.profile.lock(family, path, tier).is_some() {
            return Err("Need XP".into());
        }
        if have + 1 < tier {
            return Err(format!("Needs {} first", upgrades::upgrade(family, path, have + 1).name));
        }
        Ok(())
    }

    /// Whether an upgrade can be bought for some tower now, or what is missing.
    pub fn upgrade_offer(&self, up: (Family, Path, u8)) -> Result<(), String> {
        let (family, path, tier) = up;
        let mut built: Vec<&Tower> =
            self.towers.iter().flatten().filter(|t| t.family == family).collect();
        if built.is_empty() {
            return Err(format!("Build a {} tower first.", family.name()));
        }
        if !built.iter().any(|t| self.upgrade_fit(t, up).is_ok()) {
            // Explain with the tower that is closest to taking it.
            built.retain(|t| t.tiers[path as usize] < tier);
            let closest = built.iter().max_by_key(|t| t.tiers[path as usize]);
            return Err(match closest.map(|t| self.upgrade_fit(t, up)) {
                Some(Err(why)) => format!("No tower is ready for it: {why}."),
                _ => format!("Every {} tower has it.", family.name()),
            });
        }
        let short = upgrades::cost(family, tier) - self.gold;
        if short > 0 {
            return Err(format!("You need {short}g more."));
        }
        Ok(())
    }

    /// Picks an upgrade; the next click on a fitting tower buys it.
    pub fn start_upgrade(&mut self, up: (Family, Path, u8)) -> bool {
        if self.over.is_some() || self.upgrade_offer(up).is_err() {
            return false;
        }
        self.cancel_modes();
        self.selected_tower = None;
        self.pending_upgrade = Some(up);
        self.last_upgrade = Some(up);
        true
    }

    /// What the brush key picks up: the last upgrade used, or the selected
    /// tower's next one if that upgrade is for another kind of tower.
    pub fn brush_choice(&self) -> Option<(Family, Path, u8)> {
        let Some(t) = self.selected_tower.and_then(|i| self.towers[i].as_ref()) else {
            return self.last_upgrade;
        };
        self.last_upgrade.filter(|up| up.0 == t.family).or_else(|| {
            [Path::Power, Path::Reach].into_iter().find_map(|path| match self.upgrade_state(t, path) {
                UpgradeState::Ready { tier, .. } => Some((t.family, path, tier)),
                _ => None,
            })
        })
    }

    /// Picks the brush up, or puts it down.
    pub fn toggle_brush(&mut self) {
        if self.pending_upgrade.take().is_some() || self.over.is_some() {
            return;
        }
        let why = match self.brush_choice() {
            None => "Click a tower first to choose an upgrade for the brush.".into(),
            Some(up) => match self.upgrade_offer(up) {
                Ok(()) => {
                    self.start_upgrade(up);
                    return;
                }
                Err(why) => format!("{}: {why}", upgrades::upgrade(up.0, up.1, up.2).name),
            },
        };
        self.notify(why);
        self.hear(Sound::Refused);
    }

    fn notify(&mut self, text: String) {
        self.notify_for(6.0, text);
    }

    fn notify_for(&mut self, secs: f32, text: String) {
        self.notices.retain(|n| n.0 != text);
        self.notices.push((text, self.time + secs));
    }

    /// Puts the brush down once no tower can take its upgrade or the gold is
    /// gone, and says which.
    fn drop_spent_brush(&mut self) {
        let Some(up) = self.pending_upgrade else { return };
        if let Err(why) = self.upgrade_offer(up) {
            self.pending_upgrade = None;
            self.notify(format!("Brush put down. {why}"));
        }
    }

    /// Buys the picked upgrade for the clicked tower, or says why it can't.
    fn apply_upgrade(&mut self, up: (Family, Path, u8), slot: usize) {
        let Some(t) = self.towers[slot].as_ref() else { return };
        let (x, y) = (t.cell.0 as f32 + 0.5, t.cell.1 as f32);
        if let Err(why) = self.upgrade_fit(t, up) {
            self.float(x, y, why, "#ff8a65");
            self.hear(Sound::Refused);
            return;
        }
        self.selected_tower = Some(slot);
        self.upgrade_tower(up.1);
        self.selected_tower = None; // its menu would be in the brush's way
        self.float(x, y, format!("{} ✓", upgrades::upgrade(up.0, up.1, up.2).name), "#66bb6a");
        self.drop_spent_brush();
    }

    /// What the board is waiting for: an instruction for the player.
    pub fn mode_text(&self) -> Option<String> {
        if let Some((f, path, tier)) = self.pending_upgrade {
            let name = upgrades::upgrade(f, path, tier).name;
            return Some(format!("🖌 {name} ({}g each): click blinking {} towers",
                upgrades::cost(f, tier), f.name()));
        }
        if let Some(f) = self.pending_family {
            return Some(format!("{} tower ({}g): click a block to build on", f.name(), tower_def(f).cost));
        }
        if let Some(c) = self.card_targeting {
            return Some(format!("{}: click a tower", c.name()));
        }
        if self.pending_walk {
            return Some("The Bard: click where it should walk in the next wave".into());
        }
        if self.pending_sell {
            return Some("Selling: click towers to get half of their cost back".into());
        }
        if self.pending_crescendo {
            return Some(format!("Crescendo ({}g): click a free block", crescendo::COST));
        }
        self.pending_bomb.then(|| "Bomb: click a block or tower to clear that square".into())
    }

    /// Whether clicking the cell does what the current mode is waiting for.
    pub fn is_target(&self, x: usize, y: usize) -> bool {
        if self.pending_walk {
            return self.walk_cells.contains(&(x, y));
        }
        let Some(cell) = self.grid.get(x, y) else { return false };
        let tower = cell.tower.and_then(|i| self.towers[i].as_ref());
        if let Some(up) = self.pending_upgrade {
            tower.map(|t| self.upgrade_fit(t, up).is_ok()).unwrap_or(false)
        } else if self.pending_family.is_some() {
            self.free_block(x, y)
        } else if self.pending_sell {
            tower.is_some()
        } else if self.pending_crescendo {
            self.free_block(x, y)
        } else if self.card_targeting.is_some() {
            tower.is_some()
        } else {
            self.pending_bomb && cell.piece.is_some() && !self.bombs.iter().any(|b| b.cell == (x, y))
        }
    }

    /// Gold to bring a tower up to `tier`, with the tiers before it, or why
    /// it can't get there.
    pub fn cost_up_to(&self, t: &Tower, path: Path, tier: u8) -> Result<i32, String> {
        let have = t.tiers[path as usize];
        if have >= tier {
            return Err(format!("Already has {}", upgrades::upgrade(t.family, path, tier).name));
        }
        if tier >= 3 && t.tiers[path.other() as usize] >= 3 {
            return Err(format!("{} path is past tier 2", path.other().name()));
        }
        if (have + 1..=tier).any(|n| self.profile.lock(t.family, path, n).is_some()) {
            return Err("Need XP".into());
        }
        Ok((have + 1..=tier).map(|n| upgrades::cost(t.family, n)).sum())
    }

    /// Buys the selected tower every tier up to this one, or nothing.
    pub fn upgrade_up_to(&mut self, path: Path, tier: u8) {
        let Some(t) = self.selected_tower.and_then(|i| self.towers[i].as_ref()) else { return };
        let ((x, y), have) = (t.cell, t.tiers[path as usize]);
        let why = match self.cost_up_to(t, path, tier) {
            Ok(cost) if cost <= self.gold => {
                for _ in have..tier {
                    self.upgrade_tower(path);
                }
                return;
            }
            Ok(cost) => format!("Need {}g more", cost - self.gold),
            Err(why) => why,
        };
        self.float(x as f32 + 0.5, y as f32, why, "#ff8a65");
        self.hear(Sound::Refused);
    }

    /// Buys the selected tower's next tier on a path.
    pub fn upgrade_next(&mut self, path: Path) {
        let have = self.selected_tower.and_then(|i| self.towers[i].as_ref()).map(|t| t.tiers[path as usize]);
        if let Some(have) = have {
            self.upgrade_up_to(path, (have + 1).min(TIERS as u8));
        }
    }

    pub fn upgrade_tower(&mut self, path: Path) {
        let Some(idx) = self.selected_tower else { return };
        let Some(t) = self.towers[idx].as_ref() else { return };
        let UpgradeState::Ready { tier, cost } = self.upgrade_state(t, path) else { return };
        if self.gold < cost {
            return;
        }
        self.gold -= cost;
        let t = self.towers[idx].as_mut().unwrap();
        t.tiers[path as usize] = tier;
        t.spent += cost;
        self.last_upgrade = Some((t.family, path, tier));
        self.hear(Sound::TowerUpgrade);
    }

    pub fn sell_tower(&mut self) {
        if let Some(slot) = self.selected_tower {
            self.sell(slot);
        }
    }

    /// Lets every click on a tower sell it, for gold in a hurry.
    pub fn toggle_pending_sell(&mut self) {
        let arm = !self.pending_sell && self.towers.iter().any(|t| t.is_some());
        self.cancel_modes();
        self.selected_tower = None;
        self.pending_sell = arm;
    }

    fn sell(&mut self, slot: usize) {
        let Some(t) = self.towers[slot].take() else {
            return;
        };
        let refund = t.sale_price();
        self.gold += refund;
        let (x, y) = t.cell;
        self.float(x as f32 + 0.5, y as f32, format!("+{refund}"), "#ffd54f");
        if let Some(c) = self.grid.get_mut(x, y) {
            c.tower = None;
        }
        self.hear(Sound::TowerSell);
        self.selected_tower = None;
    }

    /// How the Bard feels, from its health.
    pub fn bard_mood(&self) -> &'static str {
        match self.flame_hp {
            20.. => "Merry",
            12..=19 => "Thoughtful",
            6..=11 => "Worried",
            1..=5 => "Despairing",
            _ => "Silent",
        }
    }

    pub fn repair_flame(&mut self) {
        if self.gold < 40 || self.flame_hp >= BARD_MAX_HP {
            return;
        }
        self.gold -= 40;
        self.flame_hp = (self.flame_hp + 5).min(BARD_MAX_HP);
        self.float(
            self.grid.bard.0 as f32 + 0.5,
            self.grid.bard.1 as f32 + 0.5,
            "+5".to_string(),
            "#ff9a3c",
        );
    }

    pub fn draw_card(&mut self) {
        // Overcharge is no use without yellow towers.
        let cards: Vec<Card> = ALL_CARDS
            .into_iter()
            .filter(|c| *c != Card::Overcharge || self.profile.has_tower(Family::Yellow))
            .collect();
        let card = *self.rng.choose(&cards);
        self.hand_cards.push(card);
    }

    pub fn start_card(&mut self, card: Card) {
        if self.card_targeting == Some(card) {
            self.card_targeting = None;
            return;
        }
        if card.needs_tower() {
            self.cancel_modes();
            self.selected_tower = None;
            self.card_targeting = Some(card);
        } else {
            self.play_card(card, None);
        }
    }

    pub fn toggle_pending_family(&mut self, family: Family) {
        let arm = self.pending_family != Some(family);
        self.cancel_modes();
        self.selected_tower = None;
        self.pending_family = arm.then_some(family);
    }

    /// A tower, card or bomb is waiting for a click on the board.
    pub fn armed(&self) -> bool {
        self.pending_family.is_some()
            || self.card_targeting.is_some()
            || self.pending_bomb
            || self.pending_crescendo
            || self.pending_sell
            || self.pending_upgrade.is_some()
            || self.pending_walk
    }

    pub fn cancel_modes(&mut self) {
        self.pending_upgrade = None;
        self.pending_bomb = false;
        self.pending_crescendo = false;
        self.pending_sell = false;
        self.pending_walk = false;
        self.card_targeting = None;
        self.pending_family = None;
    }

    pub fn play_card(&mut self, card: Card, tower_slot: Option<usize>) {
        match card {
            Card::Kindling => {
                self.flame_hp = (self.flame_hp + 5).min(BARD_MAX_HP);
                self.float(self.grid.bard.0 as f32 + 0.5, self.grid.bard.1 as f32 + 0.5, "+5".into(), "#ff9a3c");
            }
            Card::ChillFlame => self.chill_flame_until = self.time + card.secs().unwrap_or(0.0),
            Card::Overcharge => self.overcharge_until = self.time + card.secs().unwrap_or(0.0),
            Card::FrostNova if self.phase == Phase::Build => self.frost_until = self.time + card.secs().unwrap_or(0.0),
            Card::FrostNova => {
                for c in self.creeps.iter_mut().flatten() {
                    c.slow_until = self.time + card.secs().unwrap_or(0.0);
                    c.slow_factor = 0.5;
                }
            }
            Card::GoldRush => self.gold_bonus += 2,
            Card::PowerSurge | Card::Farsight | Card::Haste | Card::GravityWell => {
                let Some(slot) = tower_slot else { return };
                // One well at a time, and one other card per tower.
                let well = card == Card::GravityWell;
                for (i, t) in self.towers.iter_mut().enumerate() {
                    if let Some(t) = t {
                        t.temporary.retain(|(c, _)| (*c == Card::GravityWell) != well || (!well && i != slot));
                    }
                }
                let until = self.time + card.secs().unwrap_or(0.0);
                if let Some(t) = self.towers[slot].as_mut() {
                    t.temporary.push((card, until));
                }
            }
        }
        if let Some(pos) = self.hand_cards.iter().position(|c| *c == card) {
            self.hand_cards.remove(pos);
        }
        self.card_targeting = None;
    }

    /// A held piece goes on open ground, while towers, cards and bombs target
    /// piece cells, so an armed one never blocks placing the piece.
    fn hand_takes_cell(&self, x: usize, y: usize) -> bool {
        self.hand.is_some() && !self.grid.blocked(x, y)
    }

    /// Whether a click here is meant for the Bard, whatever is in hand.
    pub fn asks_bard(&mut self, px: f32, py: f32) -> bool {
        self.hover(px, py);
        // Between two cells it is where it is drawn, not only where it counts.
        let ((x, y), _) = self.bard_at();
        let striding = self.time - self.stride.1 < STRIDE_SECS;
        let near = (px / CELL_PX - x).hypot(py / CELL_PX - y) < 0.8;
        self.over.is_none() && (self.ghost == Some(self.grid.bard) || (striding && near))
    }

    pub fn ghost_visible(&self) -> bool {
        self.hand.is_some()
            && self.ghost.map(|(x, y)| !self.armed() || self.hand_takes_cell(x, y)).unwrap_or(false)
    }

    pub fn ghost_valid(&self) -> bool {
        self.ghost.is_some_and(|(x, y)| self.hand_fits(x, y))
    }

    /// Whether the held piece can be placed with a click on this cell.
    pub fn hand_fits(&self, gx: usize, gy: usize) -> bool {
        let Some(piece) = self.hand.as_ref() else {
            return false;
        };
        let cells: Vec<(usize, usize)> = piece
            .cells
            .iter()
            .map(|(dx, dy)| (gx + *dx as usize, gy + *dy as usize))
            .collect();
        self.can_place(&cells)
    }

    pub fn click(&mut self, px: f32, py: f32) {
        // Cells are on the move while the board turns; a click would miss.
        if self.over.is_some() || self.turned() < 1.0 {
            return;
        }
        let gx = (px / CELL_PX) as isize;
        let gy = (py / CELL_PX) as isize;
        if gx < 0 || gy < 0 || gx >= crate::grid::grid_w() as isize || gy >= crate::grid::grid_h() as isize {
            return;
        }
        let (gx, gy) = (gx as usize, gy as usize);

        if self.hand_takes_cell(gx, gy) {
            self.place_hand(gx, gy);
            return;
        }

        if self.pending_walk {
            if self.is_target(gx, gy) {
                self.goal = Some((gx, gy));
                self.pending_walk = false;
            }
            return;
        }

        if self.pending_sell {
            if let Some(slot) = self.grid.get(gx, gy).and_then(|c| c.tower) {
                self.sell(slot);
            }
            return;
        }

        if self.pending_crescendo {
            self.place_crescendo(gx, gy);
            return;
        }

        if self.pending_bomb {
            self.place_bomb(gx, gy);
            return;
        }

        if let Some(up) = self.pending_upgrade {
            if let Some(slot) = self.grid.get(gx, gy).and_then(|c| c.tower) {
                self.apply_upgrade(up, slot);
            }
            return;
        }

        if let Some(card) = self.card_targeting {
            if let Some(cell) = self.grid.get(gx, gy) {
                if let Some(slot) = cell.tower {
                    self.play_card(card, Some(slot));
                    return;
                }
            }
            return;
        }

        if let Some(family) = self.pending_family {
            // The shop stays armed after a purchase; clicking a tower that is
            // already there means selecting it.
            if let Some(slot) = self.grid.get(gx, gy).and_then(|c| c.tower) {
                self.cancel_modes();
                self.selected_tower = Some(slot);
                return;
            }
            self.buy_tower(family, gx, gy);
            return;
        }

        if self.hand.is_some() {
            self.place_hand(gx, gy);
            if self.hand.is_some() {
                if let Some(cell) = self.grid.get(gx, gy) {
                    if let Some(slot) = cell.tower {
                        self.selected_tower = Some(slot);
                    }
                }
            }
            return;
        }

        if let Some(cell) = self.grid.get(gx, gy) {
            self.selected_tower = cell.tower;
        }
    }

    pub fn hover(&mut self, px: f32, py: f32) {
        self.mouse = (px, py);
        if px < 0.0 || py < 0.0 || px >= crate::grid::world_px() || py >= crate::grid::world_px() {
            self.ghost = None;
            return;
        }
        let gx = (px / CELL_PX) as usize;
        let gy = (py / CELL_PX) as usize;
        self.ghost = Some((gx.min(crate::grid::grid_w() - 1), gy.min(crate::grid::grid_h() - 1)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Grid, flame, spawns};

    #[test]
    fn the_globe_has_portals_in_sight_and_no_edge_to_wall_against() {
        crate::grid::set_globe(true);
        let mut g = Game::new(11);
        let (mid, (first, across)) = (crate::grid::flame(), crate::grid::seen());
        assert_eq!(g.grid.bard, mid);
        // The portals and the markers are among the squares in sight.
        let in_sight = |(x, y): (usize, usize)| (first..first + across).contains(&x) && (first..first + across).contains(&y);
        assert!(crate::grid::spawns().into_iter().take(4).all(in_sight));
        let marked: Vec<_> = (0..g.grid.cells.len()).filter(|&i| g.grid.cells[i].boost.is_some())
            .map(|i| (i % crate::grid::grid_w(), i / crate::grid::grid_w())).collect();
        assert!(marked.len() == 7 && marked.into_iter().all(in_sight));
        // A wall right across all that is in sight does not seal a portal: the pests go round it.
        let portal = crate::grid::spawns()[0];
        let straight = path::route(&g.grid, &g.dist, portal).unwrap().len();
        for x in first..first + across {
            let cell = g.grid.get_mut(x, mid.1 - 4).unwrap();
            cell.piece = Some(0);
        }
        g.dist = path::flow(&g.grid);
        let round = path::route(&g.grid, &g.dist, portal).expect("no edge, so a way round");
        assert!(round.len() > straight, "round the wall: {} against {straight}", round.len());
    }

    #[test]
    fn on_the_globe_a_pest_falls_before_it_walks() {
        crate::grid::set_globe(true);
        let mut g = Game::new(5);
        g.next_wave();
        wait(&mut g, 1.0);
        let at: Vec<_> = g.creeps.iter().flatten().map(|c| (c.x, c.y)).collect();
        assert!(!at.is_empty() && g.creeps.iter().flatten().any(|c| c.drop > 0.0));
        let portal = spawns()[g.drops[0]];
        assert!(at.iter().all(|&(x, y)| (x as usize, y as usize) == portal), "still under the portal");
        assert!(g.take_sounds().contains(&Sound::PortalFly));
        assert!(g.creeps.iter().flatten().all(|c| c.drop > DROP_SECS - 1.0), "none left the portal before it got there");
        wait(&mut g, 4.0);
        assert!(g.creeps.iter().flatten().any(|c| c.drop <= 0.0 && (c.x as usize, c.y as usize) != portal), "then on its way");
    }

    #[test]
    fn the_globes_fleet_grows_wave_by_wave() {
        crate::grid::set_globe(true);
        for seed in 1..12 {
            let mut g = Game::new(seed);
            let mut first_four = Vec::new();
            for wave in 1..=waves::WIN_WAVE {
                g.wave = wave - 1;
                g.phase = Phase::Build;
                g.pick_drops(wave);
                let drops = g.entrances();
                let want = match wave { 1..=4 => 1, 5..=10 => 2, 11..=15 => 3, 16..=19 => 4, _ => 8 };
                assert_eq!(drops.len(), want, "wave {wave}");
                let mut sorted = drops.clone();
                sorted.sort();
                sorted.dedup();
                assert_eq!(sorted.len(), want, "each ship has a drop point of its own");
                assert!(drops.iter().all(|&d| d < if wave == waves::WIN_WAVE { 8 } else { 4 }));
                if wave <= 4 {
                    first_four.push(drops[0]);
                }
                // The ships take turns: each drops as many pests as the next, to within one.
                g.next_wave();
                g.spawn_queue.clear();
                for _ in 0..41 {
                    g.spawn_creep(Kind::White, false);
                }
                let counts: Vec<usize> = drops.iter().map(|&d| {
                    g.creeps.iter().flatten().filter(|c| (c.x as usize, c.y as usize) == spawns()[d]).count()
                }).collect();
                assert!(counts.iter().sum::<usize>() == 41 && counts.iter().max().unwrap() - counts.iter().min().unwrap() <= 1, "wave {wave}: {counts:?}");
                g.creeps.clear();
            }
            first_four.sort();
            assert_eq!(first_four, [0, 1, 2, 3], "the first four waves go round all four corners");
        }
        // Every drop point can be walked from, and none is at the world's edge.
        let g = Game::new(3);
        assert!(spawns().len() == 16 && spawns().into_iter().all(|(x, y)| g.dist[y * crate::grid::grid_w() + x] != path::INF));
    }

    #[test]
    fn a_flying_pest_goes_straight_over_walls_and_only_some_towers_reach_it() {
        let mut g = Game::new(3);
        let (fx, fy) = flame();
        let ring: Vec<_> = (fx - 1..=fx + 1).flat_map(|x| (fy - 1..=fy + 1).map(move |y| (x, y))).filter(|&c| c != flame()).collect();
        wall(&mut g, &ring);
        g.phase = Phase::Combat;
        let mut c = Creep::new(waves::FLYER, fx as f32 + 0.5, fy as f32 - 5.5, 1.0);
        c.fly = true;
        g.creeps.push(Some(c));
        wait(&mut g, 1.0);
        let at = g.creeps[0].as_ref().unwrap();
        assert!((at.x - (fx as f32 + 0.5)).abs() < 0.01 && at.y > fy as f32 - 4.6, "straight down its column");
        wait(&mut g, 5.0);
        assert!(g.flame_hp < BARD_MAX_HP, "it reached the sealed Bard");
        assert!(g.grid.pieces.iter().all(|p| p.hp == p.max_hp), "and gnawed nothing");
        // A tower of a family that cannot reach it leaves it alone; one that can, shoots it.
        for (family, reaches) in [(Family::Red, false), (Family::Blue, false), (Family::Orange, false), (Family::Black, false),
                                  (Family::White, true), (Family::Yellow, true), (Family::Purple, true)] {
            assert_eq!(family.anti_air(), reaches);
            let mut g = with_tower(Profile::maxed(), family);
            g.phase = Phase::Combat;
            let mut c = Creep::new(Kind::Slate, 5.5, 6.5, 100.0);
            (c.fly, c.speed_mult) = (true, 0.0);
            let hp = c.hp;
            g.creeps.push(Some(c));
            wait(&mut g, 4.0);
            assert_eq!(g.creeps[0].as_ref().unwrap().hp < hp, reaches, "{family:?}");
        }
        // The first hit brings it down to a hop: slower, and now any tower reaches it.
        let mut g = with_tower(Profile::maxed(), Family::Red);
        g.phase = Phase::Combat;
        let mut c = Creep::new(Kind::Slate, 5.5, 6.5, 100.0);
        c.fly = true;
        let (hp, fast) = (c.hp, c.effective_speed(0.0));
        g.creeps.push(Some(c));
        g.apply_hit(0, &shot(Family::White, 1.0), 1.0);
        let c = g.creeps[0].as_mut().unwrap();
        assert!(c.hop && c.effective_speed(0.0) == fast * creep::HOP_SLOW);
        c.speed_mult = 0.0;
        let before = c.hp;
        wait(&mut g, 4.0);
        assert!(g.creeps[0].as_ref().unwrap().hp < before, "a Red tower reaches one that hops");
        // Two colours on one do half as much again; the same colour twice does not.
        let dealt = |first: Family, second: Family| {
            let mut g = Game::new(3);
            let mut c = Creep::new(Kind::Slate, 5.5, 6.5, 100.0);
            c.fly = true;
            g.creeps.push(Some(c));
            g.apply_hit(0, &shot(first, 1.0), 1.0);
            let before = g.creeps[0].as_ref().unwrap().hp;
            g.apply_hit(0, &shot(second, 10.0), 1.0);
            before - g.creeps[0].as_ref().unwrap().hp
        };
        let (alone, together) = (dealt(Family::White, Family::White), dealt(Family::Yellow, Family::White));
        assert!((together / alone - creep::SYNERGY).abs() < 0.001, "{alone} {together}");
        let _ = hp;
        // Splash from a shot at one that walks does not reach one that flies.
        let mut g = with_tower(Profile::maxed(), Family::Red);
        g.phase = Phase::Combat;
        for fly in [false, true] {
            let mut c = Creep::new(Kind::Slate, 5.5, 6.5, 100.0);
            (c.fly, c.speed_mult) = (fly, 0.0);
            g.creeps.push(Some(c));
        }
        wait(&mut g, 4.0);
        let hp: Vec<f32> = g.creeps.iter().flatten().map(|c| c.hp / c.max_hp).collect();
        assert!(hp[0] < 1.0 && hp[1] == 1.0, "{hp:?}");
    }

    #[test]
    fn after_the_win_an_endless_wave_grows_till_the_bard_falls() {
        for globe in [false, true] {
            crate::grid::set_globe(globe);
            let mut g = Game::new(7);
            g.go_endless();
            assert!(g.endless.is_none(), "not before the win");
            // A game may be started at a later wave, or at the win, to try them.
            let mut later = Game::new(7);
            later.skip_to(9);
            assert!(later.wave == 8 && later.phase == Phase::Build && later.gold > g.gold && later.entrances().len() == if globe { 2 } else { 1 });
            later.skip_to(99);
            assert!(later.endless_offered());
            // Win the last wave.
            (g.wave, g.phase) = (waves::WIN_WAVE, Phase::Combat);
            g.update(0.05);
            assert!(g.over == Some(true) && g.endless_offered() && g.party == Some(0.0));
            assert!(!g.fireworks().unwrap().0.is_empty(), "markers to launch from");
            let clock = g.time;
            wait(&mut g, 1.0);
            assert!(g.time == clock && g.party.unwrap() > 0.9, "the fireworks' clock runs, the game's stands");
            g.go_endless();
            assert!(g.over.is_none() && g.phase == Phase::Combat && g.party.is_none() && g.wave == waves::WIN_WAVE + 1);
            assert_eq!(g.entrances().len(), if globe { 16 } else { 4 });
            // Pests keep coming from every side, with queens and flying ones, and the wave never clears.
            // Two ships set off at once, and the rest wait their turn in the wormhole.
            g.update(0.05);
            assert_eq!(g.ferries.iter().filter(|f| f.leg == Leg::Out).count(), 2);
            assert_eq!(g.take_sounds().contains(&Sound::PortalFly), globe);
            assert!(g.creeps.iter().flatten().count() == 0, "none dropped till a ship is there");
            wait(&mut g, FLY_SECS + 12.0 * Ferry::every(0.0) + 0.3);
            assert_eq!(g.creeps.iter().flatten().count(), 24, "a dozen from each");
            assert_eq!(g.ferries.iter().filter(|f| f.leg == Leg::Back).count(), 2, "and home for more");
            assert_eq!(g.take_sounds().iter().filter(|s| **s == Sound::PortalFly).count(), usize::from(globe), "one whoosh for the pair");
            // With time more go together, sooner, fuller and faster.
            assert!(Ferry::group(400.0) > Ferry::group(0.0) && Ferry::gap(400.0) < Ferry::gap(0.0));
            assert!(Ferry::load(400.0) > Ferry::load(0.0) && Ferry::speed(400.0) > Ferry::speed(0.0) && Ferry::every(400.0) < Ferry::every(0.0));
            let (mut boss, mut flying, mut sides) = (false, false, std::collections::BTreeSet::new());
            let early = g.hp_mult();
            for _ in 0..(70.0f32 / 0.05) as u32 {
                g.update(0.05);
                g.flame_hp = BARD_MAX_HP;
                for c in g.creeps.iter().flatten() {
                    boss |= c.kind == Kind::Boss;
                    flying |= c.fly;
                    if c.drop > 0.0 || !globe {
                        sides.extend(spawns().iter().position(|&s| s == (c.x as usize, c.y as usize)));
                    }
                }
                assert!(g.phase == Phase::Combat && g.over.is_none());
            }
            assert!(boss && flying && sides.len() == g.entrances().len(), "{boss} {flying} {sides:?}");
            // The ships ferry: a few are out at a time, and each goes back for another load.
            assert_eq!(g.ferries.len(), g.entrances().len());
            assert!(g.ferries.iter().filter(|f| f.leg != Leg::Home).count() <= 2 * Ferry::group(70.0), "they take turns");
            assert!((0..g.entrances().len()).all(|e| (0.0..=1.0).contains(&g.ship_out(e))));
            assert!(g.hp_mult() > early * 1.5 && g.held().unwrap() > 69.0);
            // The last stand may be raised at any time now, four of them, and they stay.
            g.gold = 10_000;
            let blocks = [(3, 3), (5, 3), (7, 3), (9, 3), (11, 3)];
            for &(x, y) in &blocks {
                g.grid.place(&dot(), x, y);
            }
            g.creeps.clear();
            for &(x, y) in &blocks {
                assert_eq!(g.crescendo_barred().is_none(), g.crescendos.len() < crescendo::ENDLESS_STANDS);
                g.place_crescendo(x, y);
            }
            assert_eq!(g.crescendos.len(), crescendo::ENDLESS_STANDS);
            assert_eq!(g.crescendo_barred().as_deref(), Some("All 4 are singing"));
            // She is nearer the Bard than any other queen the wave may send meanwhile.
            let mut queen = Creep::new(Kind::Boss, flame().0 as f32 + 2.5, flame().1 as f32 + 0.5, 50.0);
            queen.speed_mult = 0.0;
            g.creeps.push(Some(queen));
            let id = g.creeps.len() - 1;
            wait(&mut g, crescendo::RELOAD + 0.1);
            let left = g.creeps[id].as_ref().unwrap();
            assert!(left.hp / left.max_hp < 1.0 - 3.9 * crescendo::SHARE, "all four struck her: {}", left.hp / left.max_hp);
            g.crescendos.clear();
            // Left alone it overwhelms the Bard, and that ends the game.
            g.towers.clear();
            for _ in 0..(600.0f32 / 0.05) as u32 {
                g.update(0.05);
            }
            assert_eq!(g.over, Some(false));
            assert!(!g.endless_offered());
        }
    }

    #[test]
    fn path_reaches_flame() {
        let mut g = Game::new(42);
        g.recompute();
        let (sx, sy) = spawns()[0];
        let d = g.dist[sy * crate::grid::grid_w() + sx];
        assert!(d != path::INF && d > 0);
        assert_eq!(g.dist[flame().1 * crate::grid::grid_w() + flame().0], 0);
    }

    #[test]
    fn placement_blocks_and_reroutes() {
        let mut g = Game::new(7);
        let piece = crate::grid::random_piece(&mut g.rng);
        let px = flame().0;
        let py = flame().1 - 1;
        let cells: Vec<(usize, usize)> = piece
            .cells
            .iter()
            .map(|(dx, dy)| ((px as i32 + *dx) as usize, (py as i32 + *dy) as usize))
            .collect();
        let can = g.grid.can_place(&cells);
        if can {
            let before = g.dist[(flame().1 - 2) * crate::grid::grid_w() + flame().0];
            g.grid.place(&piece, px, py);
            g.recompute();
            let after = g.dist[(flame().1 - 2) * crate::grid::grid_w() + flame().0];
            assert!(before == path::INF || after > before || after == path::INF);
            assert!(g.grid.blocked(px, py));
        }
    }

    #[test]
    fn creeps_damage_flame_when_unopposed() {
        let mut g = Game::new(99);
        g.next_wave();
        let flame0 = g.flame_hp;
        for _ in 0..6000 {
            g.update(0.05);
            if g.flame_hp < flame0 {
                break;
            }
        }
        assert!(g.flame_hp < flame0, "creeps should reach and damage the flame");
    }

    #[test]
    fn towers_kill_creeps() {
        let mut g = Game::new(123);
        g.gold = 10000;
        for wy in [flame().1 - 1, flame().1 + 1] {
            g.grid.place(
                &crate::grid::Piece {
                    cells: vec![(0, 0), (1, 0), (2, 0)],
                    boosts: vec![None; 3],
                },
                flame().0 - 1,
                wy,
            );
        }
        g.recompute();
        for dx in 0..3 {
            g.buy_tower(Family::Black, flame().0 - 1 + dx, flame().1 - 1);
            g.buy_tower(Family::Black, flame().0 - 1 + dx, flame().1 + 1);
        }
        g.next_wave();
        let mut killed_any = false;
        for _ in 0..6000 {
            g.update(0.05);
            if g.kills > 0 {
                killed_any = true;
                break;
            }
        }
        assert!(killed_any, "towers should kill creeps");
        assert!(g.flame_hp >= 20 - 3);
    }

    #[test]
    fn sealed_creeps_attack_pieces() {
        let mut g = Game::new(5);
        g.gold = 10000;
        let walls: Vec<((usize, usize), usize)> = vec![
            ((9, 9), 0), ((9, 10), 0), ((9, 11), 0), ((10, 9), 1), ((10, 11), 2), ((11, 9), 3),
            ((11, 10), 4), ((11, 11), 5),
        ];
        for ((x, y), id) in &walls {
            g.grid.place(
                &crate::grid::Piece { cells: vec![(0, 0)], boosts: vec![None] },
                *x, *y,
            );
            let _ = id;
        }
        g.recompute();
        let (sx, sy) = spawns()[0];
        assert_eq!(g.dist[sy * crate::grid::grid_w() + sx], path::INF);
        g.next_wave();
        let mut piece_destroyed = false;
        for _ in 0..12000 {
            g.update(0.05);
            if g.grid.pieces.iter().any(|p| p.hp < p.max_hp) {
                piece_destroyed = true;
                break;
            }
        }
        assert!(piece_destroyed, "sealed creeps must break pieces");
    }

    #[test]
    fn full_game_survivable() {
        let mut g = Game::new(2024);
        g.gold = 5000;
        for wy in [flame().1 - 1, flame().1 + 1] {
            g.grid.place(
                &crate::grid::Piece {
                    cells: vec![(0, 0), (1, 0), (2, 0), (3, 0)],
                    boosts: vec![None; 4],
                },
                flame().0 - 2,
                wy,
            );
        }
        g.recompute();
        for dx in 0..4 {
            g.buy_tower(Family::Red, flame().0 - 2 + dx, flame().1 - 1);
            g.buy_tower(Family::Blue, flame().0 - 2 + dx, flame().1 + 1);
        }
        let mut waves_done = 0;
        for _ in 0..120000 {
            g.update(0.05);
            if g.phase == Phase::Build {
                waves_done += 1;
                if waves_done >= 3 {
                    break;
                }
                g.gold += 200;
                for dx in 0..4 {
                    for wy in [flame().1 - 2, flame().1 + 2] {
                        g.grid.place(
                            &crate::grid::Piece { cells: vec![(0, 0)], boosts: vec![None] },
                            flame().0 - 2 + dx, wy,
                        );
                        g.buy_tower(Family::Yellow, flame().0 - 2 + dx, wy);
                    }
                }
                g.recompute();
            }
            if g.over.is_some() {
                break;
            }
        }
        assert!(waves_done >= 3, "should clear at least 3 waves, got {}", waves_done);
    }

    #[test]
    fn grid_and_rng_sanity() {
        let mut g = Game::new(1);
        assert_eq!(g.grid.cells.len(), crate::grid::grid_w() * crate::grid::grid_h());
        assert!(g.grid.pieces.is_empty());
        let mut rng = crate::rng::Rng::new(9);
        let a = rng.next_u64();
        let b = rng.next_u64();
        assert_ne!(a, b);
    }

    fn px(c: usize) -> f32 {
        (c as f32 + 0.5) * CELL_PX
    }

    #[test]
    fn a_game_in_progress_is_saved_and_gone_on_with() {
        for globe in [false, true] {
            crate::grid::set_globe(globe);
            let mut g = Game::new(11);
            assert!(!g.begun() && g.to_save().is_none(), "nothing to keep yet");
            let (fx, fy) = flame();
            for (i, f) in [Family::White, Family::Red, Family::Yellow].into_iter().enumerate() {
                let at = (fx + 2, fy - 1 + i);
                g.grid.place(&dot(), at.0, at.1);
                g.recompute();
                g.gold += 100;
                g.buy_tower(f, at.0, at.1);
            }
            g.next_wave();
            wait(&mut g, 6.0);
            assert!(g.phase == Phase::Combat && g.creeps.iter().flatten().count() > 0);
            let text = g.to_save().expect("a game in progress");
            // Read in the other world, it makes the world its own again.
            crate::grid::set_globe(!globe);
            let mut back = Game::from_save(&text).expect("a whole save");
            assert_eq!(crate::grid::globe(), globe);
            assert_eq!((back.wave, back.gold, back.flame_hp, back.kills, back.time), (g.wave, g.gold, g.flame_hp, g.kills, g.time));
            assert!(back.phase == g.phase && back.dist == g.dist && back.grid.pieces.len() == 3);
            assert_eq!(back.towers.iter().flatten().map(|t| (t.family, t.cell)).collect::<Vec<_>>(), g.towers.iter().flatten().map(|t| (t.family, t.cell)).collect::<Vec<_>>());
            assert_eq!(back.creeps.iter().flatten().map(|c| (c.kind, c.x, c.y, c.hp)).collect::<Vec<_>>(), g.creeps.iter().flatten().map(|c| (c.kind, c.x, c.y, c.hp)).collect::<Vec<_>>());
            assert_eq!(back.rng.range(0, 1_000_000), g.rng.range(0, 1_000_000), "the same chances to come");
            assert!(back.standing().starts_with("wave 1 of 20"), "{}", back.standing());
            // It plays on: the wave is cleared and the next can be built for.
            for _ in 0..4000 {
                back.update(0.05);
                if back.phase == Phase::Build {
                    break;
                }
            }
            assert!(back.phase == Phase::Build && back.wave == 1 && back.over.is_none());
            // The endless wave is kept too, ships and all.
            back.skip_to(99);
            assert!(back.to_save().is_none(), "a game that is won is not kept");
            back.go_endless();
            wait(&mut back, 3.0);
            let endless = Game::from_save(&back.to_save().unwrap()).unwrap();
            assert!(endless.endless == back.endless && endless.ferries == back.ferries && endless.standing().contains("held 0:0"), "{}", endless.standing());
            // A game that is lost is not kept, and junk is not a game.
            back.over = Some(false);
            assert!(back.to_save().is_none());
            assert!(Game::from_save("").is_none() && Game::from_save("{\"version\":1}").is_none());
            assert!(Game::from_save(&text.replacen("\"version\":1", "\"version\":0", 1)).is_none(), "nor a save of another version");
            assert_eq!(crate::grid::globe(), globe, "what is not read leaves the world alone");
        }
        crate::grid::set_globe(false);
    }

    fn dot() -> Piece {
        Piece { cells: vec![(0, 0)], boosts: vec![None] }
    }

    fn add_creep(g: &mut Game, hp: f32) -> usize {
        let mut c = Creep::new(Kind::White, 3.5, 3.5, 1.0);
        c.hp = hp;
        g.creeps.push(Some(c));
        g.creeps.len() - 1
    }

    fn shot(family: Family, dmg: f32) -> Hit {
        Hit { dmg, ..Stats::base(family).hit }
    }

    #[test]
    fn ice_slow_lasts_then_expires() {
        let mut g = Game::new(3);
        let c = add_creep(&mut g, 20.0);
        g.hit_creep(c, &shot(Family::Blue, 1.0));
        let base = creep::def(Kind::White).speed;
        let creep = g.creeps[c].as_ref().unwrap();
        assert!(creep.effective_speed(g.time + 1.0) < base);
        assert_eq!(creep.effective_speed(g.time + 1.6), base);
    }

    #[test]
    fn dot_and_chain_kills_pay_once() {
        for family in [Family::Red, Family::Orange, Family::Yellow] {
            let mut g = Game::new(3);
            let gold = g.gold;
            let main = add_creep(&mut g, if family == Family::Yellow { 1000.0 } else { 1.0 });
            if family == Family::Yellow {
                add_creep(&mut g, 1.0);
            }
            g.hit_creep(main, &shot(family, if family == Family::Yellow { 7.0 } else { 0.0 }));
            for _ in 0..60 {
                g.update(0.05);
            }
            assert_eq!(g.kills, 1, "{family:?}");
            assert_eq!(g.gold - gold, creep::def(Kind::White).gold, "{family:?}");
        }
    }

    #[test]
    fn gold_boost_pays_extra() {
        let mut g = Game::new(3);
        g.grid.get_mut(3, 4).unwrap().boost = None;
        g.grid.place(&Piece { cells: vec![(0, 0)], boosts: vec![Some(Boost::Gold)] }, 3, 4);
        g.buy_tower(Family::White, 3, 4);
        let gold = g.gold;
        add_creep(&mut g, 1.0);
        for _ in 0..40 {
            g.update(0.05);
        }
        assert_eq!(g.gold - gold, creep::def(Kind::White).gold + GOLD_BOOST);
    }

    #[test]
    fn gold_rush_in_build_covers_next_wave_only() {
        let mut g = Game::new(3);
        g.play_card(Card::GoldRush, None);
        g.next_wave();
        assert_eq!(g.gold_bonus, 2);
        g.spawn_queue.clear();
        g.update(0.05);
        assert!(g.phase == Phase::Build);
        assert_eq!(g.gold_bonus, 0);
    }

    #[test]
    fn destroyed_piece_leaves_no_cells() {
        let mut g = Game::new(3);
        let id = g.grid.place(&dot(), 5, 5);
        g.grid.destroy_piece(id);
        assert!(g.grid.pieces[id].cells.is_empty());
        assert!(!g.grid.blocked(5, 5));
        assert_ne!(g.grid.place(&dot(), 5, 5), id);
    }

    #[test]
    fn armed_tower_or_card_does_not_block_piece() {
        // Armed before buying the piece, then armed while holding it.
        for arm_first in [true, false] {
            for card in [true, false] {
                let mut g = Game::new(3);
                g.offer = dot();
                let arm = |g: &mut Game| {
                    if card {
                        g.start_card(Card::Haste)
                    } else {
                        g.toggle_pending_family(Family::White)
                    }
                };
                if arm_first {
                    arm(&mut g);
                    g.buy_offer();
                } else {
                    g.buy_offer();
                    arm(&mut g);
                }
                g.hover(px(8), px(8));
                assert!(g.ghost_visible());
                g.click(px(8), px(8));
                assert!(g.hand.is_none() && g.grid.blocked(8, 8));
            }
        }
    }

    #[test]
    fn armed_tower_still_builds_while_holding_piece() {
        let mut g = Game::new(3);
        g.grid.place(&dot(), 5, 5);
        g.buy_offer();
        g.toggle_pending_family(Family::White);
        g.click(px(5), px(5));
        assert!(g.grid.get(5, 5).unwrap().tower.is_some());
        assert!(g.hand.is_some());
    }

    #[test]
    fn creeps_use_the_previewed_entrances() {
        for seed in 1..30 {
            for wave in [0, 6] {
                let mut g = Game::new(seed);
                g.wave = wave;
                let shown: Vec<_> = g.entrances().iter().map(|e| spawns()[*e]).collect();
                g.next_wave();
                for _ in 0..40 {
                    g.spawn_creep(Kind::White, false);
                }
                for c in g.creeps.iter().flatten() {
                    assert!(shown.contains(&(c.x as usize, c.y as usize)));
                }
            }
        }
    }

    #[test]
    fn route_reaches_flame_or_reports_sealed() {
        let mut g = Game::new(3);
        let route = path::route(&g.grid, &g.dist, spawns()[0]).unwrap();
        assert_eq!((route[0], *route.last().unwrap()), (spawns()[0], flame()));
        for (x, y) in [(9, 10), (11, 10), (10, 9), (10, 11)] {
            g.grid.place(&dot(), x, y);
        }
        g.recompute();
        assert!(path::route(&g.grid, &g.dist, spawns()[0]).is_none());
    }

    #[test]
    fn returning_a_piece_refunds_without_a_free_reroll() {
        let mut g = Game::new(3);
        let (gold, first) = (g.gold, g.offer.cells.clone());
        g.buy_offer();
        let second = g.offer.cells.clone();
        g.toggle_pending_family(Family::White);
        g.escape();
        assert!(g.hand.is_some() && g.pending_family.is_none());
        g.escape();
        assert!(g.hand.is_none());
        assert_eq!((g.gold, &g.offer.cells), (gold, &first));
        g.buy_offer();
        assert_eq!(g.offer.cells, second);
    }

    #[test]
    fn tower_disarms_once_unaffordable() {
        let mut g = Game::new(3);
        g.grid.place(&dot(), 5, 5);
        g.grid.place(&dot(), 6, 5);
        let cost = tower_def(Family::White).cost;
        g.gold = 3 * cost - 1;
        g.toggle_pending_family(Family::White);
        g.click(px(5), px(5));
        g.update(0.05);
        assert!(g.pending_family.is_some(), "can still afford another");
        g.click(px(6), px(5));
        g.update(0.05);
        assert!(g.pending_family.is_none());
    }

    #[test]
    fn protected_marker_on_map_or_piece_protects() {
        let mut g = Game::new(3);
        for x in 5..8 {
            g.grid.get_mut(x, 5).unwrap().boost = None;
        }
        g.grid.get_mut(6, 5).unwrap().boost = Some(Boost::Protected);
        let marked = Piece { cells: vec![(0, 0)], boosts: vec![Some(Boost::Protected)] };
        let on_piece = g.grid.place(&marked, 5, 5);
        let on_map = g.grid.place(&dot(), 6, 5);
        let plain = g.grid.place(&dot(), 7, 5);
        assert!(g.grid.pieces[on_piece].protected);
        assert!(g.grid.pieces[on_map].protected);
        assert!(!g.grid.pieces[plain].protected);
    }

    #[test]
    fn boosts_at_lists_map_and_piece_markers() {
        let mut g = Game::new(3);
        g.grid.get_mut(5, 5).unwrap().boost = Some(Boost::Range);
        assert_eq!(g.boosts_at(5, 5), vec![Boost::Range]);
        let p = Piece { cells: vec![(0, 0)], boosts: vec![Some(Boost::Damage)] };
        g.grid.place(&p, 5, 5);
        assert_eq!(g.boosts_at(5, 5), vec![Boost::Range, Boost::Damage]);
    }

    fn wait(g: &mut Game, secs: f32) {
        for _ in 0..(secs / 0.05).ceil() as u32 {
            g.update(0.05);
        }
    }

    #[test]
    fn bomb_removes_one_cell_and_its_tower_after_the_fuse() {
        let mut g = Game::new(3);
        g.gold = 500;
        let bar = Piece {
            cells: vec![(0, 0), (1, 0), (2, 0)],
            boosts: vec![Some(Boost::Protected), None, Some(Boost::Damage)],
        };
        for x in 5..8 {
            g.grid.get_mut(x, 5).unwrap().boost = None;
        }
        let id = g.grid.place(&bar, 5, 5);
        g.buy_tower(Family::White, 5, 5);
        g.buy_tower(Family::White, 7, 5);
        g.click(px(5), px(5));
        assert!(g.selected_tower.is_some());
        let gold = g.gold;
        g.toggle_pending_bomb();
        g.click(px(5), px(5));
        assert_eq!(g.gold, gold - BOMB_COST);
        assert!(!g.pending_bomb);
        g.click(px(5), px(5)); // selects the doomed tower
        wait(&mut g, BOMB_FUSE - 0.5);
        assert!(g.grid.blocked(5, 5), "fuse still burning");
        wait(&mut g, 1.0);
        assert!(!g.grid.blocked(5, 5));
        assert!(g.selected_tower.is_none());
        assert_eq!(g.towers.iter().flatten().count(), 1);
        // The rest of the piece still works, minus the lost protection.
        assert!(g.grid.blocked(6, 5) && g.grid.blocked(7, 5));
        assert_eq!(g.boosts_at(7, 5), vec![Boost::Damage]);
        assert!(!g.grid.pieces[id].protected);
        assert_eq!(g.grid.pieces[id].max_hp, 6.0);
    }

    #[test]
    fn bomb_needs_a_piece_and_enough_gold() {
        let mut g = Game::new(3);
        let gold = g.gold;
        g.place_bomb(5, 5);
        assert!(g.bombs.is_empty() && g.gold == gold);
        g.grid.place(&dot(), 5, 5);
        g.toggle_pending_bomb();
        g.gold = BOMB_COST - 1;
        g.update(0.05);
        assert!(!g.pending_bomb);
    }

    #[test]
    fn bomb_mode_excludes_others_and_does_not_block_a_held_piece() {
        let mut g = Game::new(3);
        g.toggle_pending_bomb();
        g.toggle_pending_family(Family::White);
        assert!(!g.pending_bomb);
        g.toggle_pending_bomb();
        assert!(g.pending_family.is_none());
        g.start_card(Card::Haste);
        assert!(!g.pending_bomb);
        g.offer = dot();
        g.buy_offer();
        g.toggle_pending_bomb();
        g.click(px(8), px(8));
        assert!(g.hand.is_none() && g.grid.blocked(8, 8));
    }

    #[test]
    fn bombing_and_blocking_reroutes_creeps() {
        let mut g = Game::new(3);
        // Wall across the board with a single gap at x = 0.
        for x in 1..crate::grid::grid_w() {
            g.grid.place(&dot(), x, 5);
        }
        g.recompute();
        let c = add_creep(&mut g, 1.0e6);
        {
            let c = g.creeps[c].as_mut().unwrap();
            (c.x, c.y) = (3.5, 3.5);
        }
        wait(&mut g, 1.0);
        assert!(g.creeps[c].as_ref().unwrap().x < 3.0, "heads for the gap");
        g.gold = 500;
        g.place_bomb(10, 5);
        g.offer = dot();
        g.buy_offer();
        // Close the old gap just before the new one opens.
        g.place_hand(0, 5);
        wait(&mut g, BOMB_FUSE + 3.0);
        assert!(g.creeps[c].as_ref().unwrap().x > 3.0, "turns back to the new gap");
    }

    #[test]
    fn pieces_cannot_land_on_creeps() {
        let mut g = Game::new(3);
        add_creep(&mut g, 20.0);
        g.offer = dot();
        g.buy_offer();
        g.hover(px(3), px(3));
        assert!(!g.ghost_valid());
        g.place_hand(3, 3);
        assert!(g.hand.is_some());
        g.place_hand(5, 5);
        assert!(g.hand.is_none());
    }

    #[test]
    fn hollow_x_turns_up_rarely_and_places() {
        let mut rng = Rng::new(77);
        let x = vec![(0, 0), (0, 2), (2, 0), (2, 2)];
        let mut found = Vec::new();
        for _ in 0..4000 {
            let mut p = crate::grid::random_piece(&mut rng);
            assert!(p.cells.iter().all(|c| (0..4).contains(&c.0) && (0..4).contains(&c.1)));
            p.cells.sort();
            if p.cells == x {
                found.push(p);
            }
        }
        assert!((20..120).contains(&found.len()), "{}", found.len());
        let mut g = Game::new(3);
        g.grid.place(&found[0], 5, 5);
        assert!(g.grid.blocked(5, 5) && g.grid.blocked(7, 7) && !g.grid.blocked(6, 6));
    }

    fn with_tower(profile: Profile, family: Family) -> Game {
        let mut g = Game::with_profile(3, profile);
        g.gold = 100_000;
        g.grid.place(&dot(), 5, 5);
        g.buy_tower(family, 5, 5);
        g.selected_tower = g.grid.get(5, 5).unwrap().tower;
        g
    }

    fn tiers(g: &Game) -> [u8; 2] {
        g.towers[0].as_ref().unwrap().tiers
    }

    #[test]
    fn the_bards_colour_boosts_matching_towers_and_waits_while_building() {
        let mut g = with_tower(Profile::maxed(), Family::Red);
        let t = g.towers.iter().flatten().next().unwrap().clone();
        (g.tune.now, g.tune.next) = (Family::Blue, Family::Red);
        let plain = g.tower_stats(&t);
        wait(&mut g, 60.0);
        assert_eq!(g.tune.now, Family::Blue, "changed while building");
        g.next_wave();
        g.tune.left = 0.01;
        g.update(0.05);
        let tuned = g.tower_stats(&t);
        assert_eq!(g.tune.now, Family::Red);
        assert!((tuned.hit.dmg / plain.hit.dmg - TUNE_BOOST).abs() < 1e-4);
        assert!((tuned.rate / plain.rate - TUNE_BOOST).abs() < 1e-4);
    }

    #[test]
    fn turning_moves_towers_with_their_pieces_and_only_between_waves() {
        let mut g = with_tower(Profile::maxed(), Family::Red);
        let slot = g.towers.iter().position(|t| t.is_some()).unwrap();
        let home = g.towers[slot].as_ref().unwrap().cell;
        g.gold = 500;
        g.place_bomb(home.0, home.1);
        g.turn();
        let away = g.towers[slot].as_ref().unwrap().cell;
        assert_ne!(home, away);
        assert_eq!(g.grid.get(away.0, away.1).unwrap().tower, Some(slot));
        assert_eq!(g.bombs[0].cell, away);
        assert!(!g.grid.blocked(home.0, home.1));
        g.next_wave();
        assert_eq!(g.grid.view, View::Front, "wave 1 attacks the front");
        assert!(g.phase == Phase::Build, "started without a look at the maze");
        g.next_wave();
        assert!(g.phase == Phase::Combat);
        g.turn();
        assert_eq!(g.grid.view, View::Front, "turned during a wave");
        assert_eq!(g.towers[slot].as_ref().unwrap().cell, home);
    }

    #[test]
    fn a_piece_lands_where_the_small_map_showed_it() {
        for seed in 1..30 {
            let mut g = Game::new(seed);
            for at in [(7, 7), (12, 8), (6, 12)] {
                g.gold = 500;
                g.buy_offer();
                g.ghost = Some(at);
                let shown = g.ghost_elsewhere();
                if shown.is_empty() {
                    g.return_hand();
                    continue;
                }
                g.place_hand(at.0, at.1);
                g.turn();
                assert_eq!(g.grid.pieces.last().unwrap().cells, shown);
                g.turn();
            }
            assert!(!g.grid.pieces.is_empty());
        }
    }

    #[test]
    fn the_board_turns_when_a_wave_is_cleared_not_when_one_starts() {
        let mut g = Game::new(3);
        for wave in 1..12 {
            assert_eq!(g.grid.view, waves::view(wave), "building for wave {wave}");
            g.next_wave();
            assert!(g.phase == Phase::Combat && g.wave == wave);
            assert_eq!(g.grid.view, waves::view(wave), "fighting wave {wave}");
            g.spawn_queue.clear();
            g.update(0.05);
            assert!(g.phase == Phase::Build);
        }
    }

    #[test]
    fn clicks_wait_for_the_board_to_stop_turning() {
        let mut g = Game::new(3);
        g.gold = 500;
        g.buy_offer();
        g.turn();
        click_cell(&mut g, 5, 5);
        assert!(g.hand.is_some());
        wait(&mut g, TURN_SECS + 0.1);
        click_cell(&mut g, 5, 5);
        assert!(g.hand.is_none());
    }

    fn wall(g: &mut Game, cells: &[(usize, usize)]) {
        for &(x, y) in cells {
            g.grid.place(&dot(), x, y);
        }
        g.recompute();
    }

    #[test]
    fn the_bard_walks_to_its_goal_and_creeps_follow() {
        let mut g = Game::new(3);
        g.choose_walk();
        assert!(g.pending_walk && g.is_target(12, 11) && !g.is_target(12, 12) && !g.is_target(10, 10));
        click_cell(&mut g, 12, 11);
        assert_eq!((g.goal, g.pending_walk), (Some((12, 11)), false));
        wait(&mut g, 5.0);
        assert_eq!(g.grid.bard, flame(), "walked while building");
        g.next_wave();
        wait(&mut g, 7.5);
        assert_eq!((g.grid.bard, g.goal), ((12, 11), None));
        assert_eq!(g.dist[11 * crate::grid::grid_w() + 12], 0);
        assert!(!g.grid.can_place(&[(12, 11)]) && g.grid.can_place(&[flame()]));
        assert_eq!(g.grid.other_bard, (10, 11), "same row in the other view");
    }

    /// A board whose way is long from the top and short from everywhere else,
    /// with the coming wave entering at `edge`.
    fn lopsided(edge: usize) -> Game {
        let mut g = Game::new(3);
        // A lid over the Bard, with arms down both sides.
        let lid: Vec<_> = (6..=14).map(|x| (x, 8)).chain((9..=10).flat_map(|y| [(6, y), (14, y)])).collect();
        wall(&mut g, &lid);
        g.gold = 1000;
        g.buy_tower(Family::White, 14, 8);
        g.spawn_edges = [edge, edge];
        g.wave = 5;
        g
    }

    #[test]
    fn early_rolls_lengthen_the_way_and_late_ones_shorten_it() {
        for (tilt, edge) in [(Tilt::Longer, 3), (Tilt::Shorter, 0)] {
            let mut g = lopsided(edge);
            let steps = |g: &Game| g.dist[spawns()[edge].1 * crate::grid::grid_w() + spawns()[edge].0];
            let before = steps(&g);
            g.roll(tilt);
            assert!(g.rolled.is_some() && g.notices.len() == 1, "{tilt:?} did not roll");
            let t = g.towers[0].as_ref().unwrap();
            assert_eq!(g.grid.get(t.cell.0, t.cell.1).unwrap().tower, Some(0), "the tower was left behind");
            if tilt == Tilt::Longer {
                assert!(steps(&g) > before && g.rolled == Some(Roll::Clockwise));
            } else {
                assert!(steps(&g) < before);
            }
            assert!(g.turned() < 1.0);
            wait(&mut g, ROLL_SECS + 0.1);
            assert!(g.turned() >= 1.0);
        }
        // No roll when neither way would do what it is for.
        for (tilt, edge) in [(Tilt::Longer, 0), (Tilt::Shorter, 1)] {
            let mut g = lopsided(edge);
            g.roll(tilt);
            assert!(g.rolled.is_none() && g.notices.is_empty(), "{tilt:?} rolled");
        }
    }

    #[test]
    fn a_changed_board_is_news_until_the_wave_starts() {
        let mut g = Game::new(3);
        (g.wave, g.phase) = (3, Phase::Combat);
        g.update(0.05);
        assert!(g.phase == Phase::Build && g.grid.view.name() == "side");
        assert_eq!(g.changed, Some(Change::Turned));
        assert!(g.notices.iter().any(|n| n.0.contains("side") && n.0.contains("depth")));
        g.turn(); // looking back changes nothing about that
        assert_eq!(g.changed, Some(Change::Turned));
        g.next_wave(); // first back to the view of the wave
        assert!(g.phase == Phase::Build && g.changed.is_some());
        g.next_wave();
        assert!(g.phase == Phase::Combat && g.changed.is_none());

        let mut g = lopsided(3);
        g.roll(Tilt::Longer);
        let way = g.rolled.unwrap();
        assert_eq!(g.changed, Some(Change::Rolled(way)));
        let side = if way == Roll::Clockwise { "right" } else { "left" };
        assert!(g.notices[0].0.contains(side), "{}", g.notices[0].0);
        for change in [Change::Turned, Change::Rolled(way)] {
            for touch in [false, true] {
                let text = change.text("row", touch);
                assert!(!text.contains("  ") && text.contains(if touch { "tap" } else { "T" }) == (change == Change::Turned || !touch), "{text}");
            }
        }
        assert_ne!(Change::Turned.key(), Change::Rolled(way).key());
    }

    #[test]
    fn the_board_rolls_when_a_wave_is_cleared_not_when_one_starts() {
        let mut g = lopsided(3);
        g.phase = Phase::Combat;
        // Entrances are drawn as the wave ends, so try until one is long.
        for seed in 1..60 {
            g = lopsided(3);
            g.rng = Rng::new(seed);
            g.phase = Phase::Combat;
            g.update(0.05);
            assert!(g.phase == Phase::Build);
            if g.rolled.is_some() {
                break;
            }
        }
        let quarters = g.grid.quarters;
        assert!(quarters != 0);
        wait(&mut g, 2.0);
        g.next_wave();
        assert!(g.phase == Phase::Combat && g.grid.quarters == quarters);
    }

    #[test]
    fn a_walk_is_chosen_in_the_view_of_the_wave_and_only_between_waves() {
        let mut g = Game::new(3);
        g.turn();
        g.choose_walk();
        assert!(g.pending_walk && g.grid.view == g.wave_view() && g.is_target(12, 11));
        g.cancel_modes();
        g.next_wave();
        g.choose_walk();
        assert!(!g.pending_walk);
    }

    #[test]
    fn the_bard_can_be_asked_with_full_hands() {
        let mut g = Game::new(3);
        g.gold = 500;
        g.offer = dot();
        g.buy_offer();
        let gold = g.gold;
        g.pending_family = Some(Family::White);
        let at = |c: usize| (c as f32 + 0.5) * CELL_PX;
        assert!(g.asks_bard(at(flame().0), at(flame().1)));
        assert!(!g.asks_bard(at(5), at(5)));
        assert!(g.hand.is_some() && g.pending_family.is_some(), "asking drops nothing");
        g.choose_walk();
        assert!(g.hand.is_none() && g.pending_family.is_none() && g.gold == gold + dot().cost());
        click_cell(&mut g, 12, 11);
        assert_eq!(g.goal, Some((12, 11)));
    }

    #[test]
    fn a_striding_bard_is_asked_where_it_is_seen() {
        let mut g = Game::new(3);
        let at = |c: usize| (c as f32 + 0.5) * CELL_PX;
        g.next_wave();
        wait(&mut g, 3.0);
        g.step_to((11, 10), false);
        assert!(g.asks_bard(at(10), at(10)) && g.asks_bard(at(11), at(10)));
        wait(&mut g, STRIDE_SECS + 0.1);
        assert!(!g.asks_bard(at(10), at(10)) && g.asks_bard(at(11), at(10)));
    }

    #[test]
    fn what_happens_is_heard_once() {
        let mut g = Game::new(3);
        g.gold = 500;
        g.offer = dot();
        g.buy_offer();
        g.rotate_hand();
        g.place_hand(8, 8);
        g.buy_tower(Family::White, 5, 5); // no block there
        g.buy_tower(Family::White, 8, 8);
        g.selected_tower = Some(0);
        g.upgrade_tower(Path::Power);
        g.sell_tower();
        g.turn();
        g.turn();
        g.next_wave();
        use Sound::*;
        assert_eq!(g.take_sounds(), [
            PieceTurn, PiecePlace, Refused, TowerBuild, TowerUpgrade, TowerSell, BoardTurn, BoardTurn, WaveStart
        ]);
        g.spawn_queue.clear();
        g.creeps.push(Some(Creep::new(Kind::White, 10.5, 10.5, 1.0)));
        g.update(0.05);
        assert_eq!(g.take_sounds(), [BardHurt, WaveClear]);
        assert!(g.take_sounds().is_empty());
        g.grid.place(&dot(), 5, 5);
        g.place_bomb(5, 5);
        g.place_bomb(15, 15); // no block there
        assert_eq!(g.take_sounds(), [BombFuse, Refused]);
        wait(&mut g, BOMB_FUSE + 0.1);
        assert_eq!(g.take_sounds(), [BombBlast]);
    }

    #[test]
    fn towers_and_kills_are_heard() {
        let mut g = Game::new(3);
        g.gold = 500;
        g.grid.place(&dot(), 9, 9);
        g.buy_tower(Family::White, 9, 9);
        g.next_wave();
        g.creeps.push(Some(Creep::new(Kind::White, 8.5, 8.5, 0.01)));
        wait(&mut g, 1.0);
        let heard = g.take_sounds();
        assert!(heard.contains(&Sound::Shot(Family::White)) && heard.contains(&Sound::PestDie), "{heard:?}");
    }

    #[test]
    fn a_hit_troubles_the_bard_until_the_wave_ends() {
        let mut g = Game::new(3);
        g.next_wave();
        assert!(!g.bard_troubled());
        g.creeps.push(Some(Creep::new(Kind::White, 10.5, 10.5, 1.0)));
        g.update(0.05);
        assert!(g.bard_troubled());
        g.spawn_queue.clear();
        g.creeps.clear();
        g.update(0.05);
        assert!(g.phase == Phase::Build && !g.bard_troubled());
    }

    #[test]
    fn the_bard_strides_over_one_block_but_not_two() {
        let mut g = Game::new(3);
        // One block to the right, two to the left.
        wall(&mut g, &[(11, 10), (9, 10), (8, 10)]);
        g.goal = Some((12, 10));
        g.recompute();
        assert_eq!(g.walk_route(), [(10, 10), (12, 10)], "one step over the block");
        g.goal = Some((7, 10));
        g.recompute();
        assert_eq!(g.goal, None, "around it is more than 3 steps");
        // A second block behind the first bars the way.
        g.goal = Some((12, 10));
        wall(&mut g, &[(12, 10)]);
        assert_eq!(g.goal, None);
    }

    #[test]
    fn the_bard_walks_into_a_sealed_pocket_and_creeps_attack_the_shapes() {
        let mut g = Game::new(3);
        // A ring of blocks around (12, 10).
        let ring: Vec<_> = (11..=13).flat_map(|x| (9..=11).map(move |y| (x, y))).filter(|&c| c != (12, 10)).collect();
        wall(&mut g, &ring);
        g.choose_walk();
        assert!(g.is_target(12, 10));
        click_cell(&mut g, 12, 10);
        assert!(g.goal_is_sealed());
        g.next_wave();
        wait(&mut g, 2.0);
        assert_eq!(g.grid.bard, (12, 10));
        wait(&mut g, 25.0);
        assert!(g.grid.pieces.iter().any(|p| p.hp < p.max_hp) || ring.iter().any(|&(x, y)| !g.grid.blocked(x, y)));
    }

    #[test]
    fn creeps_break_protected_shapes_when_nothing_else_is_left() {
        let mut g = Game::new(3);
        wall(&mut g, &[(9, 10), (11, 10), (10, 9), (10, 11)]);
        for p in &mut g.grid.pieces {
            p.protected = true;
        }
        g.next_wave();
        wait(&mut g, 90.0);
        assert!(g.phase == Phase::Build && g.flame_hp < BARD_MAX_HP, "the wave never ends");
    }

    #[test]
    fn a_protected_shape_in_a_ring_holds_while_a_plain_one_stands() {
        for seed in 1..=6 {
            let mut g = Game::new(seed);
            let ring: Vec<_> = (9..=11).flat_map(|x| (9..=11).map(move |y| (x, y))).filter(|&c| c != flame()).collect();
            let shield = Piece { cells: vec![(0, 0)], boosts: vec![Some(Boost::Protected)] };
            // Protected on all four sides; plain at the corners.
            for &(x, y) in &ring {
                let side = x == 10 || y == 10;
                let plain = dot();
                g.grid.place(if side { &shield } else { &plain }, x, y);
            }
            g.recompute();
            g.next_wave();
            let mut fell = false;
            for _ in 0..(400.0f32 / 0.05) as u32 {
                g.update(0.05);
                let plain = g.grid.pieces.iter().any(|p| !p.protected && !p.cells.is_empty());
                let hurt = g.grid.pieces.iter().any(|p| p.protected && (p.hp < p.max_hp || p.cells.is_empty()));
                assert!(!(plain && hurt), "seed {seed}: a protected shape was gnawed while a plain one stood");
                fell |= !plain;
                if g.phase == Phase::Build {
                    break;
                }
            }
            assert!(g.phase == Phase::Build, "seed {seed}: the wave never ended (plain all gone: {fell}) {:?} {:?}", g.creeps.iter().flatten().map(|c| (c.x, c.y, c.attacking)).collect::<Vec<_>>(), g.grid.pieces.iter().map(|p| (p.cells.clone(), p.hp)).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_menu_knows_why_there_is_no_walk() {
        let mut g = Game::new(3);
        assert_eq!(g.walk_barred(), None);
        // Two rings of blocks: too thick to stride over.
        let rings: Vec<_> = (8..=12).flat_map(|x| (8..=12).map(move |y| (x, y))).filter(|&c| c != flame()).collect();
        wall(&mut g, &rings);
        assert_eq!(g.walk_barred(), Some(WALLED_IN));
        g.choose_walk();
        assert!(!g.pending_walk);
        let mut g = Game::new(3);
        g.goal = Some((12, 10));
        g.next_wave();
        assert!(g.walk_barred().unwrap().contains("on its walk"));
        g.goal = None;
        assert!(g.walk_barred().unwrap().contains("between waves"));
    }

    #[test]
    fn a_hurt_bard_climbs_a_wall_once_and_comes_back_after_the_wave() {
        let mut g = Game::new(3);
        // A long wall right of the Bard; creeps come from the left.
        wall(&mut g, &[(11, 7), (11, 8), (11, 9), (11, 10), (11, 11), (11, 12), (11, 13)]);
        g.next_wave();
        g.spawn_queue.clear();
        for x in [10.5, 7.5, 6.5] {
            g.creeps.push(Some(Creep::new(Kind::White, x, 10.5, 1000.0)));
        }
        g.update(0.05);
        assert_eq!(g.grid.bard, (12, 10));
        let hp = g.flame_hp;
        wait(&mut g, 15.0);
        assert!(g.flame_hp < hp);
        assert_eq!(g.grid.bard, (if g.phase == Phase::Build { 10 } else { 12 }, 10), "climbed twice");
        wait(&mut g, 5.0);
        assert!(g.phase == Phase::Build);
        assert_eq!((g.grid.bard, g.grid.other_bard), (flame(), flame()));
    }

    #[test]
    fn a_hurt_bard_climbs_only_a_single_block_beside_it() {
        // (nearest block, thickness, where it ends up)
        for (near, thick, to) in [(11, 1, (12, 10)), (11, 2, flame()), (12, 1, flame())] {
            let mut g = Game::new(3);
            for x in near..near + thick {
                for y in 6..15 {
                    wall(&mut g, &[(x, y)]);
                }
            }
            g.next_wave();
            g.spawn_queue.clear();
            g.creeps.push(Some(Creep::new(Kind::White, 10.5, 10.5, 1.0)));
            g.creeps.push(Some(Creep::new(Kind::White, 6.5, 10.5, 1.0)));
            g.update(0.05);
            assert_eq!(g.grid.bard, to, "{thick} thick at {near}");
        }
    }

    #[test]
    fn an_unwalled_bard_stays() {
        let mut g = Game::new(3);
        g.next_wave();
        g.creeps.push(Some(Creep::new(Kind::White, 10.5, 10.5, 1.0)));
        g.update(0.05);
        assert_eq!(g.grid.bard, flame());
    }

    #[test]
    fn speed_changes_waves_but_not_building() {
        let run = |speed: f32, secs: f32| {
            let mut g = Game::new(3);
            g.speed = speed;
            g.advance(1.0);
            assert!((g.time - 1.0).abs() < 0.01, "building ran at {speed}");
            g.next_wave();
            for _ in 0..(secs / 0.016) as u32 {
                g.advance(0.016);
            }
            (g.time, g.flame_hp)
        };
        let (time, hp) = run(1.0, 8.0);
        for (speed, secs) in [(0.5, 16.0), (2.0, 4.0), (4.0, 2.0)] {
            let (t, h) = run(speed, secs);
            assert!((t - time).abs() < 0.15 && (h - hp).abs() <= 1, "x{speed}: {t} {h}, not {time} {hp}");
        }
    }

    #[test]
    fn third_tier_caps_the_other_path_at_two() {
        for (main, side) in [(Path::Power, Path::Reach), (Path::Reach, Path::Power)] {
            let mut g = with_tower(Profile::maxed(), Family::White);
            for _ in 0..2 {
                g.upgrade_tower(side);
            }
            for _ in 0..6 {
                g.upgrade_tower(main);
            }
            for _ in 0..3 {
                g.upgrade_tower(side);
            }
            assert_eq!(tiers(&g)[main as usize], 4);
            assert_eq!(tiers(&g)[side as usize], 2);
            let t = g.towers[0].as_ref().unwrap();
            assert_eq!(g.upgrade_state(t, main), UpgradeState::Maxed);
            assert_eq!(g.upgrade_state(t, side), UpgradeState::Blocked);
        }
    }

    #[test]
    fn locked_towers_and_upgrades_cannot_be_bought() {
        let mut g = with_tower(Profile::default(), Family::Purple);
        assert!(g.towers.is_empty());
        g.buy_tower(Family::White, 5, 5);
        g.selected_tower = Some(0);
        g.upgrade_tower(Path::Power);
        assert_eq!(tiers(&g), [0, 0]);
        g.profile.mastery[Family::White as usize] = 30;
        g.upgrade_tower(Path::Power);
        g.upgrade_tower(Path::Power);
        assert_eq!(tiers(&g), [1, 0]);
    }

    #[test]
    fn every_upgrade_changes_the_tower() {
        let sum = |s: &Stats| {
            let h = &s.hit;
            [h.dmg, h.splash, h.chain as f32, h.slow_factor, h.slow_secs, h.burn_dps, h.poison_dps,
             h.poison_cap, h.ignore_resist, h.boss_mult, h.bounty as f32, s.rate, s.range, s.shots as f32]
        };
        for f in crate::tower::ALL_FAMILIES {
            for p in 0..2 {
                let mut t = Tower::new(f, (0, 0));
                for _ in 0..TIERS {
                    let before = sum(&t.stats());
                    t.tiers[p] += 1;
                    assert_ne!(before, sum(&t.stats()), "{f:?} {:?}", t.tiers);
                }
            }
        }
    }

    #[test]
    fn kills_train_every_family_that_helped() {
        let mut g = Game::with_profile(3, Profile::default());
        let c = add_creep(&mut g, 10.0);
        g.hit_creep(c, &shot(Family::Blue, 1.0));
        g.hit_creep(c, &shot(Family::White, 50.0));
        g.update(0.05);
        let xp = creep::def(Kind::White).gold as u32;
        assert_eq!(g.profile.xp, xp);
        assert_eq!(g.profile.mastery[Family::Blue as usize], xp);
        assert_eq!(g.profile.mastery[Family::White as usize], xp);
        assert_eq!(g.profile.mastery[Family::Red as usize], 0);
    }

    #[test]
    fn selling_returns_half_of_everything_spent() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        g.upgrade_tower(Path::Power);
        g.upgrade_tower(Path::Power);
        let spent = 15 + upgrades::cost(Family::White, 1) + upgrades::cost(Family::White, 2);
        let gold = g.gold;
        g.sell_tower();
        assert_eq!(g.gold - gold, spent / 2);
    }

    #[test]
    fn double_shot_and_splash_hit_several_creeps() {
        let mut g = Game::new(3);
        let ids = [add_creep(&mut g, 1000.0), add_creep(&mut g, 1000.0)];
        g.hit_creep(ids[0], &shot(Family::Red, 10.0));
        let hp: Vec<f32> = ids.iter().map(|i| g.creeps[*i].as_ref().unwrap().hp).collect();
        let hurt = 10.0 * creep::colour_mult(Kind::White, Family::Red.shades()[0].1);
        assert!((hp[0] - (1000.0 - hurt)).abs() < 0.01 && (hp[1] - (1000.0 - hurt * SPREAD)).abs() < 0.01, "{hp:?}");
        let mut g = with_tower(Profile::maxed(), Family::White);
        g.towers[0].as_mut().unwrap().tiers = [0, 3];
        for _ in 0..2 {
            let id = add_creep(&mut g, 1000.0);
            g.creeps[id].as_mut().unwrap().x = 4.5;
            g.creeps[id].as_mut().unwrap().y = 5.5;
        }
        g.update_towers(0.05);
        let mut hit: Vec<usize> = g.projs.iter().map(|p| p.target).collect();
        hit.sort();
        assert_eq!(hit, [0, 1]);
    }

    fn click_cell(g: &mut Game, x: usize, y: usize) {
        g.click((x as f32 + 0.5) * CELL_PX, (y as f32 + 0.5) * CELL_PX);
    }

    /// A wave with a creep still to come, so that it goes on.
    fn long_wave(g: &mut Game) {
        g.wave = g.wave.max(1);
        g.phase = Phase::Combat;
        g.spawn_queue = vec![Spawn { kind: Kind::White, delay: 999.0, elite: false, fly: false }];
    }

    #[test]
    fn cards_wait_between_waves_and_run_down_during_them() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        for c in [Card::Overcharge, Card::ChillFlame, Card::FrostNova] {
            g.play_card(c, None);
        }
        g.play_card(Card::Haste, Some(0));
        g.play_card(Card::GravityWell, Some(0));
        let left = |g: &Game| {
            let cards: Vec<f32> = g.towers[0].as_ref().unwrap().temporary.iter().map(|c| c.1).collect();
            let all = [&[g.overcharge_until, g.chill_flame_until, g.frost_until][..], &cards].concat();
            all.into_iter().map(|until| until - g.time).collect::<Vec<_>>()
        };
        let full: Vec<f32> = [Card::Overcharge, Card::ChillFlame, Card::FrostNova, Card::Haste, Card::GravityWell]
            .iter().map(|c| c.secs().unwrap()).collect();
        let near = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.1);
        wait(&mut g, 100.0);
        assert!(near(&left(&g), &full), "{:?}", left(&g));
        long_wave(&mut g);
        g.spawn_creep(Kind::White, false);
        assert_eq!(g.creeps[0].as_ref().unwrap().slow_factor, 0.5);
        wait(&mut g, 2.0);
        assert!(near(&left(&g), &full.iter().map(|s| s - 2.0).collect::<Vec<_>>()), "{:?}", left(&g));
        // What is left waits for the next wave.
        g.phase = Phase::Build;
        wait(&mut g, 100.0);
        assert!(near(&left(&g), &full.iter().map(|s| s - 2.0).collect::<Vec<_>>()), "{:?}", left(&g));
    }

    #[test]
    fn tower_cards_run_out_and_a_new_one_replaces_the_old() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        g.grid.place(&dot(), 7, 5);
        g.buy_tower(Family::White, 7, 5);
        let has = |g: &Game, i: usize| -> Vec<Card> { g.towers[i].as_ref().unwrap().temporary.iter().map(|c| c.0).collect() };
        let rate = |g: &Game| g.tower_stats(g.towers[0].as_ref().unwrap()).rate;
        let plain = rate(&g);
        g.play_card(Card::PowerSurge, Some(0));
        g.play_card(Card::Haste, Some(0));
        g.play_card(Card::Farsight, Some(1));
        assert_eq!((has(&g, 0), has(&g, 1)), (vec![Card::Haste], vec![Card::Farsight]));
        assert_eq!(rate(&g), plain * 2.0);
        // There is one well, beside any other card.
        g.play_card(Card::GravityWell, Some(0));
        g.play_card(Card::GravityWell, Some(1));
        assert_eq!((has(&g, 0), has(&g, 1)), (vec![Card::Haste], vec![Card::Farsight, Card::GravityWell]));
        long_wave(&mut g);
        wait(&mut g, Card::GravityWell.secs().unwrap() + 0.1);
        assert_eq!(has(&g, 1), [Card::Farsight]);
        wait(&mut g, Card::Haste.secs().unwrap());
        assert!(has(&g, 0).is_empty() && has(&g, 1).is_empty() && rate(&g) == plain);
    }

    /// A boss wave with one block, `gold`, and a boss at the entrance.
    fn boss_wave(gold: i32) -> Game {
        let mut g = Game::new(5);
        g.grid.place(&dot(), 2, 2);
        g.grid.place(&dot(), 4, 2);
        g.recompute();
        (g.wave, g.phase, g.gold) = (5, Phase::Combat, gold);
        let edge = spawns()[g.spawn_edges[0]];
        let mut boss = Creep::new(Kind::Boss, edge.0 as f32 + 0.5, edge.1 as f32 + 0.5, 4.0);
        boss.speed_mult = 0.0;
        g.creeps.push(Some(boss));
        g
    }

    #[test]
    fn the_crescendo_strikes_only_bosses_and_ends_with_the_wave() {
        let mut g = boss_wave(500);
        let pest = add_creep(&mut g, 50.0);
        g.toggle_pending_crescendo();
        click_cell(&mut g, 2, 2);
        assert_eq!(g.gold, 500 - crescendo::COST);
        let health = |g: &Game| g.creeps[0].as_ref().map_or(0.0, |b| b.hp / b.max_hp);
        wait(&mut g, crescendo::RELOAD * 5.5);
        assert!((health(&g) - (1.0 - 5.0 * crescendo::SHARE)).abs() < 0.001, "{}", health(&g));
        assert!(g.creeps[pest].as_ref().is_none_or(|c| c.hp == 50.0));
        // Neither a second one nor a tower fits there.
        assert!(g.crescendo_barred().is_some());
        g.buy_tower(Family::White, 2, 2);
        assert!(g.towers.is_empty());
        g.creeps.clear();
        wait(&mut g, 0.2);
        assert!(g.phase == Phase::Build && g.crescendos.is_empty());
        g.buy_tower(Family::White, 2, 2);
        assert_eq!(g.towers.len(), 1);
    }

    #[test]
    fn selling_towers_during_a_boss_wave_pays_for_the_crescendo() {
        let mut g = boss_wave(1000);
        g.buy_tower(Family::White, 2, 2);
        g.buy_tower(Family::Purple, 4, 2);
        g.selected_tower = Some(1);
        g.upgrade_next(Path::Power);
        let worth = |g: &Game, i: usize| g.towers[i].as_ref().unwrap().spent / 2;
        let (white, purple) = (worth(&g, 0), worth(&g, 1));
        g.gold = crescendo::COST - white - purple;
        assert!(g.crescendo_barred().unwrap().contains("short"));
        g.toggle_pending_sell();
        assert!(g.is_target(2, 2) && !g.is_target(9, 2));
        click_cell(&mut g, 9, 2); // nothing there
        click_cell(&mut g, 2, 2);
        assert_eq!(g.gold, crescendo::COST - purple);
        click_cell(&mut g, 2, 2); // sold already
        click_cell(&mut g, 4, 2);
        assert_eq!(g.gold, crescendo::COST);
        // Nothing is left to sell, and the freed block takes the Crescendo.
        wait(&mut g, 0.1);
        assert!(!g.armed());
        g.toggle_pending_crescendo();
        click_cell(&mut g, 4, 2);
        assert!(g.crescendos.len() == 1 && g.gold == 0);
    }

    #[test]
    fn the_crescendo_needs_a_boss_gold_and_a_free_block() {
        let mut g = boss_wave(crescendo::COST - 1);
        assert_eq!(g.crescendo_barred().as_deref(), Some("1g short: sell towers?"));
        g.gold = 500;
        g.toggle_pending_crescendo();
        g.creeps[0] = None;
        assert_eq!(g.crescendo_barred().as_deref(), Some("No boss left in this wave"));
        g.spawn_queue.push(Spawn { kind: Kind::Boss, delay: 99.0, elite: false, fly: false });
        g.buy_tower(Family::White, 2, 2);
        let gold = g.gold;
        g.place_crescendo(2, 2); // a tower stands there
        g.place_crescendo(9, 2); // open ground
        assert!(g.crescendos.is_empty() && g.gold == gold);
        g.place_crescendo(4, 2);
        assert!(g.crescendos.len() == 1);
        // It goes with its block.
        g.place_bomb(4, 2);
        wait(&mut g, BOMB_FUSE + 0.1);
        assert!(g.crescendos.is_empty());
        (g.wave, g.phase) = (6, Phase::Build);
        assert!(g.crescendo_barred().unwrap().ends_with("wave 10"));
    }

    #[test]
    fn a_gravity_well_slows_creeps_near_its_tower() {
        let far = |well: bool| {
            let mut g = with_tower(Profile::maxed(), Family::White);
            if well {
                g.play_card(Card::GravityWell, Some(0));
            }
            g.next_wave();
            g.spawn_queue.clear();
            g.creeps.push(Some(Creep::new(Kind::Slate, 5.5, 6.5, 1000.0)));
            wait(&mut g, 1.0);
            let c = g.creeps[0].as_ref().unwrap();
            (c.x - 5.5).abs() + (c.y - 6.5).abs()
        };
        assert!(far(true) < 0.6 * far(false));
    }

    #[test]
    fn a_picked_upgrade_goes_to_the_clicked_tower() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        g.grid.place(&dot(), 7, 5);
        g.buy_tower(Family::Blue, 7, 5);
        let up = (Family::White, Path::Power, 1);
        assert!(g.start_upgrade(up));
        assert!(g.is_target(5, 5) && !g.is_target(7, 5) && !g.is_target(6, 5));
        let gold = g.gold;
        // The wrong tower and open ground cost nothing and keep the upgrade.
        click_cell(&mut g, 7, 5);
        click_cell(&mut g, 6, 5);
        assert_eq!((g.gold, g.pending_upgrade), (gold, Some(up)));
        click_cell(&mut g, 5, 5);
        assert_eq!(tiers(&g), [1, 0]);
        assert_eq!(g.gold, gold - upgrades::cost(Family::White, 1));
        // Nothing left to brush, so it is put down and says so.
        assert!(!g.armed() && g.selected_tower.is_none());
        assert!(g.notices.iter().any(|n| n.0.contains("Every White tower has it")));
    }

    #[test]
    fn the_brush_goes_from_tower_to_tower() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        for x in [7, 9, 11] {
            g.grid.place(&dot(), x, 5);
            g.buy_tower(Family::White, x, 5);
        }
        let cost = upgrades::cost(Family::White, 1);
        assert!(g.start_upgrade((Family::White, Path::Reach, 1)));
        g.gold = 3 * cost + 1;
        for x in [5, 7] {
            click_cell(&mut g, x, 5);
            assert!(g.armed() && g.selected_tower.is_none());
        }
        // A second click on a done tower costs nothing.
        click_cell(&mut g, 7, 5);
        assert_eq!(g.gold, cost + 1);
        // The key puts it down and picks the same upgrade up again.
        g.toggle_brush();
        assert!(!g.armed());
        g.toggle_brush();
        click_cell(&mut g, 9, 5);
        assert!(!g.armed() && g.gold == 1);
        assert!(g.notices.iter().any(|n| n.0.contains("more")));
        let done = g.towers.iter().flatten().filter(|t| t.tiers == [0, 1]).count();
        assert_eq!(done, 3);
        g.toggle_brush();
        assert!(!g.armed());
    }

    #[test]
    fn the_brush_takes_the_selected_towers_upgrade() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        assert_eq!(g.brush_choice(), Some((Family::White, Path::Power, 1)));
        g.upgrade_next(Path::Reach);
        assert_eq!(g.brush_choice(), Some((Family::White, Path::Reach, 1)));
        g.grid.place(&dot(), 7, 5);
        g.buy_tower(Family::Blue, 7, 5);
        click_cell(&mut g, 7, 5);
        assert_eq!(g.brush_choice(), Some((Family::Blue, Path::Power, 1)));
    }

    #[test]
    fn one_click_buys_all_tiers_up_to_the_chosen_one() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        let sum = |n: u8| (1..=n).map(|i| upgrades::cost(Family::White, i)).sum::<i32>();
        g.gold = sum(4) - 1;
        g.upgrade_up_to(Path::Power, 4);
        assert_eq!((g.gold, tiers(&g)), (sum(4) - 1, [0, 0])); // all or nothing
        g.gold = sum(4) + sum(2);
        g.upgrade_up_to(Path::Power, 4);
        g.upgrade_up_to(Path::Reach, 3); // closed by the other path
        g.upgrade_up_to(Path::Reach, 2);
        assert_eq!((g.gold, tiers(&g)), (0, [4, 2]));
        // Tiers that need XP can't be bought by jumping ahead.
        let mut g = with_tower(Profile::default(), Family::White);
        g.upgrade_up_to(Path::Power, 2);
        assert_eq!(tiers(&g), [0, 0]);
    }

    #[test]
    fn escape_closes_the_tower_menu_before_it_puts_a_piece_back() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        g.buy_offer();
        assert!(g.selected_tower.is_none());
        g.selected_tower = Some(0);
        g.escape();
        assert!(g.selected_tower.is_none() && g.hand.is_some());
        g.escape();
        assert!(g.hand.is_none());
    }

    #[test]
    fn escape_drops_a_picked_upgrade() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        let gold = g.gold;
        assert!(g.start_upgrade((Family::White, Path::Power, 1)));
        g.escape();
        assert!(!g.armed() && g.mode_text().is_none());
        click_cell(&mut g, 5, 5);
        assert_eq!((g.gold, tiers(&g), g.selected_tower), (gold, [0, 0], Some(0)));
    }

    #[test]
    fn upgrades_without_a_target_say_what_is_missing() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        let why = |g: &Game, f, tier| g.upgrade_offer((f, Path::Power, tier)).unwrap_err();
        assert_eq!(why(&g, Family::Blue, 1), "Build a Blue tower first.");
        assert!(why(&g, Family::White, 2).contains("Needs Heavy shot first"));
        assert!(!g.start_upgrade((Family::White, Path::Power, 2)) && !g.armed());
        g.upgrade_tower(Path::Power);
        assert!(why(&g, Family::White, 1).contains("Every White tower has it"));
        g.gold = 0;
        assert!(why(&g, Family::White, 2).contains("more"));
    }

    #[test]
    fn starting_a_wave_disarms_the_shop() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        g.grid.place(&dot(), 7, 5);
        g.toggle_pending_family(Family::White);
        assert!(g.is_target(7, 5));
        g.next_wave();
        assert!(!g.armed() && !g.is_target(7, 5));
        // Building mid-wave still works.
        g.toggle_pending_family(Family::White);
        assert!(g.is_target(7, 5));
    }

    #[test]
    fn clicking_a_tower_selects_it_while_the_shop_is_armed() {
        let mut g = with_tower(Profile::maxed(), Family::White);
        g.toggle_pending_family(Family::White);
        click_cell(&mut g, 5, 5);
        assert!(g.selected_tower == Some(0) && !g.armed());
    }

    #[test]
    fn research_slots_go_from_locked_to_priced_to_owned() {
        let mut g = with_tower(Profile::default(), Family::White);
        let slot = |g: &Game| g.research_slot(Family::White, Path::Power, 1);
        for path in [Path::Power, Path::Reach] {
            for tier in 1..=TIERS as u8 {
                assert!(matches!(g.research_slot(Family::White, path, tier), Slot::Locked(_)));
            }
        }
        g.profile.mastery[Family::White as usize] = 30;
        let cost = upgrades::cost(Family::White, 1);
        assert_eq!(slot(&g), Slot::Open { cost, owned: 0, built: 1 });
        assert!(matches!(g.research_slot(Family::White, Path::Reach, 1), Slot::Locked(_)));
        g.upgrade_tower(Path::Power);
        assert_eq!(slot(&g), Slot::Open { cost, owned: 1, built: 1 });
        g.sell_tower();
        assert_eq!(slot(&g), Slot::Open { cost, owned: 0, built: 0 });
    }
}
