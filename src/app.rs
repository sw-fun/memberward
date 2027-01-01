use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::{prelude::Closure, JsCast};
use web_sys::{HtmlCanvasElement, HtmlInputElement, HtmlSelectElement, HtmlVideoElement, KeyboardEvent, MouseEvent};
use yew::prelude::*;

use crate::audio::Audio;
use crate::creep::{self, colour_mult, Kind};
use crate::cards::{Card, Group, ALL_CARDS};
use crate::game::{SPEEDS, WALK_STEPS, BARD_MAX_HP, Change, Game, Phase, Slot, BOMB_COST};
use crate::grimoire::{self, Chapter};
use crate::hints::{self, Hint};
use crate::iso;
use crate::grid::{seen, spawns, Boost, Piece, Roll, View, ALL_BOOSTS, CANVAS_PX, CELL_PX};
use crate::profile::{unlock_level, xp_for_level, Lock, Profile};
use crate::render;
use crate::crescendo;
use crate::sound::{self, Sound};
use crate::story::{self, Scene};
use crate::touch;
use crate::tutorial;
use crate::tower::{tower_def, Family, Path, Tower, ALL_FAMILIES};
use crate::upgrades::{self, TIERS};
use crate::voice::Line;

pub enum Msg {
    Frame,
    Key(String),
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Song {
    /// Not begun, or held back by the browser.
    #[default]
    Waiting,
    Playing,
    Ended,
}

/// Interface state that isn't part of the game.
#[derive(Default)]
struct Ui {
    /// The research screen is open; the game is paused meanwhile.
    research: Cell<bool>,
    /// The Bard was clicked and performs; the game is paused meanwhile.
    bard: Cell<bool>,
    /// The Bard was clicked and asks what to do; the game is paused meanwhile.
    menu: Cell<bool>,
    /// A walk was just chosen: offer the song too, until the next click.
    walk_set: Cell<bool>,
    /// It sings the walking song, not the lute song.
    road: Cell<bool>,
    /// Past the title screen, whose click also lets the browser play sound.
    started: Cell<bool>,
    /// The bot at play in the game shown while nobody plays, and when that began.
    demo: RefCell<Option<crate::bot::Demo>>,
    demo_at: Cell<f64>,
    /// When a key or the pointer was last used.
    idle_at: Cell<f64>,
    /// Where the saved game stands, if there is one to go on with.
    saved: RefCell<Option<String>>,
    /// When the game was last saved.
    save_at: Cell<f64>,
    /// The page of the story on show; the game is paused meanwhile.
    story: Cell<Option<usize>>,
    lessons: Cell<Lessons>,
    /// Changes of the board that were explained, by `Change::key`.
    seen: RefCell<String>,
    /// The change being explained now.
    telling: Cell<Option<Hint>>,
    /// The Grimoire is open at this chapter.
    grimoire: Cell<Option<Chapter>>,
    /// Pests met so far, as `grimoire::bit`s.
    met: Cell<u16>,
    /// Hints are wanted.
    tips: Cell<bool>,
    /// The trial isometric board is shown in place of the flat one.
    iso: Cell<bool>,
    /// The step whose target was last scrolled to.
    shown: Cell<Option<tutorial::Step>>,
    /// The last touch or click was a finger's.
    touch: Cell<bool>,
    /// Where a finger went down on the board, where the shape was then, and
    /// whether it has moved since.
    drag: Cell<Option<((f32, f32), (usize, usize), bool)>>,
    /// The fingers on the isometric board: which, where on the canvas, and how far each has gone.
    fingers: RefCell<Vec<(i32, (f32, f32), f32)>>,
    /// When fingers last moved the isometric view, so that lifting them is not taken for a tap.
    looked: Cell<f64>,
    /// Which part of the list a small screen shows beside the isometric board.
    tab: Cell<u8>,
    /// The top bar's lesser buttons are out, on a small screen that folds them away.
    more: Cell<bool>,
    /// Something in hand waits for the board.
    on_board: Cell<bool>,
    /// The upgrade a finger tapped once: its details show, and a second tap
    /// takes it. A finger can't hover.
    picked: Cell<Option<(Family, Path, u8)>>,
    /// What a finger asked about, in place of a tooltip.
    info: RefCell<Option<String>>,
    /// Sound is on. Without it the song waits instead of playing silently.
    sound: Cell<bool>,
    song: Cell<Song>,
    /// Loudness of the effects, 0 to 1.
    effects: Cell<f32>,
    /// Loudness of the music, 0 to 1.
    music: Cell<f32>,
    /// The sound settings are open.
    sound_box: Cell<bool>,
    audio: Audio,
    /// Reset was clicked once and waits for a second click.
    confirm_reset: Cell<bool>,
}

/// The lessons of the first waves.
#[derive(Clone, Copy, PartialEq, Default)]
enum Lessons {
    #[default]
    Off,
    /// Asking whether to have them; the game is paused meanwhile.
    Offered,
    On,
}

/// Set once the lessons were taken or turned down.
const LESSONS_KEY: &str = "the-bard-dimensional-lessons";
/// Set once the story was read or skipped.
const STORY_KEY: &str = "the-bard-dimensional-story";
/// What was explained once, as words with commas between.
const SEEN_KEY: &str = "the-bard-dimensional-seen";
/// One press of an arrow, in pixels of the isometric canvas, and one step of zoom.
const ISO_STEP: f32 = 90.0;
const ISO_ZOOM: f32 = 1.25;
const TIPS_KEY: &str = "the-bard-dimensional-tips";
const MET_KEY: &str = "the-bard-dimensional-met";
const SOUND_KEY: &str = "the-bard-dimensional-sound";
const EFFECTS_KEY: &str = "the-bard-dimensional-effects";
const MUSIC_KEY: &str = "the-bard-dimensional-music";
const MUSIC_VOLUME: f32 = 0.5;
const EFFECTS_VOLUME: f32 = 0.7;
const SAVE_KEY: &str = "the-bard-dimensional-profile";
/// Where progress was kept before the game was renamed.
const OLD_SAVE_KEY: &str = "memberward-profile";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn load_profile() -> Profile {
    storage()
        .and_then(|s| {
            [SAVE_KEY, OLD_SAVE_KEY]
                .into_iter()
                .find_map(|key| Profile::from_save(&s.get_item(key).ok()??))
        })
        .unwrap_or_default()
}

/// Where a game in progress is kept, to be gone on with after the page was left.
const GAME_KEY: &str = "the-bard-dimensional-game";
/// Seconds between two savings of the game.
const SAVE_EVERY: f64 = 3.0;
/// Seconds the title screen waits, with nobody touching anything, before a game is shown.
const ATTRACT_SECS: f64 = 25.0;
/// Seconds the title screen takes to give way to the shown game.
const DISSOLVE_SECS: f64 = 1.6;

fn now_ms() -> f64 {
    web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
}

/// Keeps a game in progress, and forgets the kept one when the game is won or lost.
fn save_game(g: &Game) {
    let Some(s) = storage() else { return };
    match g.to_save() {
        Some(text) => {
            let _ = s.set_item(GAME_KEY, &text);
        }
        None if g.over.is_some() => {
            let _ = s.remove_item(GAME_KEY);
        }
        None => {}
    }
}

/// The game that was kept. Reading it makes the world the one it was played in.
fn saved_game() -> Option<Game> {
    Game::from_save(&storage()?.get_item(GAME_KEY).ok()??)
}

/// Where the kept game stands, without changing the world.
fn saved_standing() -> Option<String> {
    let world = crate::grid::globe();
    let standing = saved_game().map(|g| g.standing());
    crate::grid::set_globe(world);
    standing
}

/// Best effort: with storage blocked, progress just lasts for the session.
fn save_profile(p: &Profile) {
    if let Some(s) = storage() {
        let _ = s.set_item(SAVE_KEY, &p.to_save());
    }
}

fn load_sound() -> bool {
    let saved = storage().and_then(|s| s.get_item(SOUND_KEY).ok()?);
    saved.as_deref() == Some("on") // off until asked for
}

fn load_music() -> f32 {
    let saved = storage().and_then(|s| s.get_item(MUSIC_KEY).ok()?);
    saved.and_then(|v| v.parse().ok()).filter(|v| (0.0..=1.0).contains(v)).unwrap_or(MUSIC_VOLUME)
}

fn load_effects() -> f32 {
    let saved = storage().and_then(|s| s.get_item(EFFECTS_KEY).ok()?);
    saved.and_then(|v| v.parse().ok()).filter(|v| (0.0..=1.0).contains(v)).unwrap_or(EFFECTS_VOLUME)
}

impl Ui {
    /// A browser plays nothing before the first click or key. With sound
    /// left on from an earlier visit, that is any one of them.
    fn wake_sound(&self) {
        if self.sound.get() {
            self.audio.start(self.effects.get(), self.music.get());
        }
    }

    fn set_sound(&self, on: bool) {
        self.sound.set(on);
        if on {
            self.audio.start(self.effects.get(), self.music.get());
        }
        if let Some(s) = storage() {
            let _ = s.set_item(SOUND_KEY, if on { "on" } else { "off" });
        }
    }

    fn set_music(&self, volume: f32) {
        self.music.set(volume);
        self.audio.set_music(volume);
        if let Some(s) = storage() {
            let _ = s.set_item(MUSIC_KEY, &volume.to_string());
        }
    }

    fn set_effects(&self, volume: f32) {
        self.effects.set(volume);
        self.audio.set_volume(volume);
        if let Some(s) = storage() {
            let _ = s.set_item(EFFECTS_KEY, &volume.to_string());
        }
    }

    /// Before the first game the story comes by itself, and new players are
    /// asked about the lessons, unless they chose them already.
    fn begin(&self, learn: bool, new_player: bool) {
        self.started.set(true);
        let asked = storage().and_then(|s| s.get_item(LESSONS_KEY).ok().flatten()).is_some();
        if learn {
            self.set_lessons(true);
        } else if new_player && !asked {
            self.lessons.set(Lessons::Offered);
        }
        let told = storage().and_then(|s| s.get_item(STORY_KEY).ok().flatten()).is_some();
        if !told {
            self.story.set(Some(0));
        }
    }

    /// Turns the story's pages; past the last one it ends.
    fn turn_page(&self, by: isize) {
        let Some(page) = self.story.get() else { return };
        let to = page.saturating_add_signed(by);
        if to < story::PAGES.len() {
            self.story.set(Some(to));
        } else {
            self.end_story();
        }
    }

    fn end_story(&self) {
        self.story.set(None);
        if let Some(s) = storage() {
            let _ = s.set_item(STORY_KEY, "told");
        }
    }

    /// Where a click during the lessons places the held shape, if it's on
    /// the glow.
    fn snap(&self, g: &Game, at: (f32, f32)) -> Option<(usize, usize)> {
        (self.lessons.get() == Lessons::On).then(|| tutorial::snap(g, at)).flatten()
    }

    /// What to explain about the board now, if it is new to this player.
    fn news(&self, g: &Game) -> Option<Hint> {
        let seen = self.seen.borrow();
        hints::now(g).into_iter().find(|h| self.tips.get() && !seen.split(',').any(|k| k == h.key()))
    }

    fn set_tips(&self, on: bool) {
        self.tips.set(on);
        if let Some(s) = storage() {
            let _ = s.set_item(TIPS_KEY, if on { "on" } else { "off" });
        }
    }

    fn mark_seen(&self, hint: Hint) {
        let mut seen = self.seen.borrow_mut();
        if !seen.split(',').any(|k| k == hint.key()) {
            seen.push_str(hint.key());
            seen.push(',');
            if let Some(s) = storage() {
                let _ = s.set_item(SEEN_KEY, &seen);
            }
        }
    }

    fn set_lessons(&self, on: bool) {
        self.lessons.set(if on { Lessons::On } else { Lessons::Off });
        if let Some(s) = storage() {
            let _ = s.set_item(LESSONS_KEY, "asked");
        }
    }

    /// Writes a pest's page once it is seen on the board.
    fn meet(&self, kind: Kind) {
        let met = self.met.get() | grimoire::bit(kind);
        if self.met.replace(met) != met {
            if let Some(s) = storage() {
                let _ = s.set_item(MET_KEY, &met.to_string());
            }
        }
    }

    fn close_research(&self) {
        self.research.set(false);
        self.confirm_reset.set(false);
    }

    fn open_song(&self, road: bool) {
        self.road.set(road);
        self.song.set(Song::Waiting);
        self.bard.set(true);
    }
}

fn new_game(profile: Profile) -> Game {
    let mut game = Game::with_profile((js_sys::Date::now() as u64) | 1, profile);
    // `?wave=12` in the address starts before that wave, to try the later ones without
    // playing up to them; `?wave=21` starts at the win.
    let asked = web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default();
    if let Some(wave) = asked.trim_start_matches('?').split('&').find_map(|q| q.strip_prefix("wave=")?.parse::<u32>().ok()) {
        game.skip_to(wave);
    }
    game
}

fn lock_text(lock: Lock, family: Family) -> String {
    match lock {
        Lock::Level(n) => format!("Needs player level {n}"),
        Lock::Mastery { have, need } => format!("{} mastery {have}/{need}", family.name()),
    }
}

/// Tooltip for an unlocked upgrade: its price, and what a click does or why not.
fn upgrade_tip(f: Family, path: Path, tier: u8, price: String, click: Result<&'static str, String>) -> Html {
    let up = upgrades::upgrade(f, path, tier);
    let mut t = Tower::new(f, (0, 0));
    t.tiers[path as usize] = tier - 1;
    let before = t.stats();
    t.tiers[path as usize] = tier;
    let after = t.stats();
    let changes: Vec<String> = [
        ("damage", before.hit.dmg, after.hit.dmg),
        ("shots/s", before.rate, after.rate),
        ("range", before.range, after.range),
        ("burn/s", before.hit.burn_dps, after.hit.burn_dps),
        ("poison/hit", before.hit.poison_dps, after.hit.poison_dps),
        ("max poison/s", before.hit.poison_cap, after.hit.poison_cap),
        ("splash", before.hit.splash, after.hit.splash),
    ]
    .iter()
    .filter(|(_, a, b)| a != b)
    .map(|(name, a, b)| format!("{name} {a:.1} → {b:.1}"))
    .collect();
    html! {
        <>
            <b style={format!("color:{}", f.ink(f.color()))}>{up.name}</b>
            <small>{format!(" · {} path, tier {tier}", path.name())}</small>
            {for up.details().into_iter().map(|d| html! { <div>{d}</div> })}
            <div>{format!("Turns the tower {}.", f.shades()[tier as usize].0)}</div>
            if !changes.is_empty() {
                <div><small>{changes.join(" · ")}</small></div>
            }
            if tier == 3 {
                <div><small>{format!("Closes the {} path past tier 2.", path.other().name())}</small></div>
            }
            <div class="tip-cost">{price}</div>
            {match click {
                Ok(how) => html! { <div class="tip-go">{how}</div> },
                Err(why) => html! { <div class="tip-no">{why}</div> },
            }}
        </>
    }
}

/// Keeps the tooltips of the outer slots in a row of four on the screen.
fn tip_side(tier: u8) -> &'static str {
    match tier {
        1 => "tip",
        3 | 4 => "tip end",
        _ => "tip mid",
    }
}

/// What a tower has: upgrades to keep, and what helps it for now.
fn tower_extras(g: &Game, t: &Tower) -> Html {
    let kept: Vec<&str> = [Path::Power, Path::Reach].into_iter()
        .flat_map(|p| (1..=t.tiers[p as usize]).map(move |n| upgrades::upgrade(t.family, p, n).name))
        .collect();
    let mut now: Vec<String> = t.temporary.iter()
        .map(|(c, until)| format!("{} ({}, {:.0}s left)", c.name(), c.effect(), secs_left(g, *until))).collect();
    if t.family == Family::Yellow && g.overcharge_until > g.time {
        now.push(format!("Overcharge (+50% dmg, {:.0}s left)", secs_left(g, g.overcharge_until)));
    }
    if g.in_tune(t) {
        now.push("♪ in tune with the Bard (+25% dmg and fire rate)".into());
    }
    html! {
        <div class="extras">
            <div><small>{"Upgrades: "}</small>{if kept.is_empty() { "none yet".into() } else { kept.join(", ") }}</div>
            <div class="now"><small>{"For now: "}</small>{if now.is_empty() { "nothing".into() } else { now.join(", ") }}</div>
        </div>
    }
}

/// The selected tower's menu, beside it on the board: its 8 upgrades to buy
/// or to take on the brush, and selling.
fn tower_menu(g: &Game, t: &Tower, game: &Rc<RefCell<Game>>, ui: &Rc<Ui>) -> Html {
    let (finger, picked) = (ui.touch.get(), ui.picked.get());
    let act = |f: fn(&mut Game)| {
        let game = Rc::clone(game);
        Callback::from(move |_: MouseEvent| f(&mut game.borrow_mut()))
    };
    let stats = g.tower_stats(t);
    let f = t.family;
    let rows = [(Path::Power, "1"), (Path::Reach, "2")].into_iter().map(|(path, key)| {
        let slots = (1..=TIERS as u8).map(move |tier| {
            let side = tip_side(tier);
            let up = (f, path, tier);
            let pick = Rc::clone(ui);
            let chosen = (finger && picked == Some(up)).then_some("picked");
            if let Slot::Locked(lock) = g.research_slot(f, path, tier) {
                return html! {
                    <div class={classes!("slot", "locked", chosen)} onclick={Callback::from(move |_: MouseEvent| pick.picked.set(Some(up)))}>
                        <small>{"need XP"}</small><div class={side}>{lock_text(lock, f)}</div>
                    </div>
                };
            }
            let have = t.tiers[path as usize];
            let total = g.cost_up_to(t, path, tier);
            let price = match &total {
                Ok(cost) if tier > have + 1 => format!("{cost}g for tiers {} to {tier}.", have + 1),
                Ok(cost) => format!("{cost}g."),
                Err(_) => format!("{}g.", upgrades::cost(f, tier)),
            };
            let click = match &total {
                Ok(cost) if *cost > g.gold => Err(format!("You need {}g more.", cost - g.gold)),
                Ok(_) => Ok(if finger { "Tap again to buy for this tower." } else { "Click to buy for this tower." }),
                Err(why) => Err(format!("{why}.")),
            };
            let brush = g.upgrade_offer(up);
            let (buyer, brusher) = (Rc::clone(game), Rc::clone(game));
            html! {
                <div class="pick">
                    <button class={classes!(if tier <= have { "slot off has" } else if click.is_ok() { "slot" } else { "slot off" }, chosen)}
                        aria-disabled={click.is_err().to_string()}
                        style={format!("border-color:{}", path.color())}
                        onclick={Callback::from(move |_: MouseEvent| {
                            // A finger's first tap only asks what it is.
                            if pick.touch.get() && pick.picked.get() != Some(up) {
                                pick.picked.set(Some(up));
                            } else {
                                pick.picked.set(None);
                                buyer.borrow_mut().upgrade_up_to(path, tier);
                            }
                        })}
                    >
                        <span>{upgrades::upgrade(f, path, tier).name}</span>
                        {match &total {
                            _ if tier <= have => html! { <b class="owned">{"✓"}</b> },
                            Ok(cost) => html! { <b class="price">{format!("{cost}g")}</b> },
                            Err(_) => html! { <small>{"closed"}</small> },
                        }}
                        <div class={side}>{upgrade_tip(f, path, tier, price, click)}</div>
                    </button>
                    <button class="btn brush" disabled={brush.is_err()}
                        aria-label={format!("Brush {} onto other towers", upgrades::upgrade(f, path, tier).name)}
                        title={match &brush {
                            Ok(()) => format!("Brush: click towers to give each {} for {}g",
                                upgrades::upgrade(f, path, tier).name, upgrades::cost(f, tier)),
                            Err(why) => why.clone(),
                        }}
                        onclick={Callback::from(move |_: MouseEvent| { brusher.borrow_mut().start_upgrade(up); })}
                    >{"🖌"}</button>
                </div>
            }
        });
        html! {
            <>
                <small class="path" style={format!("color:{}", path.color())}>{format!("{} [{key}] buys the next", path.name())}</small>
                <div class={if path == Path::Reach { "slots low" } else { "slots" }}>{for slots}</div>
            </>
        }
    });
    // Beside the tower, on the side with more room; the style sheet uses the
    // row to keep all of it on the board.
    let pct = |n: usize, of: usize| n as f32 * 100.0 / of as f32;
    let (x, y) = (t.cell.0.saturating_sub(seen().0), t.cell.1.saturating_sub(seen().0));
    let h = if x < seen().1 / 2 { ("left", pct(x + 1, seen().1)) } else { ("right", pct(seen().1 - x, seen().1)) };
    // Cards in hand that this tower could take.
    let cards = ALL_CARDS.into_iter()
        .filter(|c| c.needs_tower() && g.hand_cards.contains(c))
        .map(|c| {
            let game = Rc::clone(game);
            html! {
                <button class="btn use" title={c.desc()} style={format!("border-color:{}", c.color())}
                    onclick={Callback::from(move |_: MouseEvent| {
                        let mut g = game.borrow_mut();
                        let slot = g.selected_tower;
                        g.play_card(c, slot);
                    })}>{format!("+ {}", c.name())}</button>
            }
        });
    html! {
        <div class={if y < 14 { "tower-menu" } else { "tower-menu up" }} role="dialog"
            aria-label={format!("{} tower", f.name())}
            style={format!("{}:calc({}% + 4px);--row:{y};--rows:{}", h.0, h.1, seen().1)}>
            <div class="row">
                {shape_icon(f, t.shade().1, 20)}
                <b style={format!("color:{}", f.ink(t.shade().1))}>{format!("{} tower", f.name())}</b>
                <button class="btn close plain" title="Close [Esc]" aria-label="Close" onclick={act(|g| g.selected_tower = None)}>{"✕"}</button>
            </div>
            <small>{format!("dmg {:.1} | {:.1}/s | range {:.1} | flying pests: {}", stats.hit.dmg, stats.rate, stats.range, grimoire::against_flying(t.family))}</small>
            {tower_extras(g, t)}
            <div class="uses">{for cards}</div>
            {for rows}
            <div class="row foot">
                {for g.brush_choice().map(|(_, path, tier)| html! {
                    <button class="btn" title="Take this upgrade from tower to tower" onclick={act(Game::toggle_brush)}>
                        {format!("🖌 Brush {} [B]", upgrades::upgrade(f, path, tier).name)}
                    </button>
                })}
                <button class="btn sell" onclick={act(Game::sell_tower)}>{format!("Sell (+{}g)", t.sale_price())}</button>
            </div>
        </div>
    }
}

/// One card per unlocked tower with its 8 upgrade slots. Locked slots and
/// towers say what they need, not what they are.
fn research_view(g: &Game, pick: &Callback<(Family, Path, u8)>, ui: &Rc<Ui>) -> Html {
    let (finger, picked) = (ui.touch.get(), ui.picked.get());
    let p = &g.profile;
    let cards = ALL_FAMILIES.into_iter().filter(|f| p.has_tower(*f)).map(|f| {
        let slots = [Path::Power, Path::Reach].into_iter().flat_map(|path| {
            (1..=TIERS as u8).map(move |tier| {
                let side = tip_side(tier);
                let up = (f, path, tier);
                let chosen = (finger && picked == Some(up)).then_some("picked");
                let ask = Rc::clone(ui);
                match g.research_slot(f, path, tier) {
                    Slot::Locked(lock) => html! {
                        <div class={classes!("slot", "locked", chosen)} onclick={Callback::from(move |_: MouseEvent| ask.picked.set(Some(up)))}>
                            <small>{"need XP"}</small>
                            <div class={side}>{lock_text(lock, f)}</div>
                        </div>
                    },
                    Slot::Open { cost, owned, built } => {
                        let offer = g.upgrade_offer(up);
                        html! {
                        <button class={classes!(if offer.is_ok() { "slot" } else { "slot off" }, chosen)}
                            aria-disabled={offer.is_err().to_string()}
                            style={format!("border-color:{}", path.color())}
                            onclick={pick.reform(move |_: MouseEvent| up)}
                        >
                            <span>{upgrades::upgrade(f, path, tier).name}</span>
                            if owned > 0 {
                                <b class="owned">{"✓"}</b>
                            } else {
                                <b class="price">{format!("{cost}g")}</b>
                            }
                            <div class={side}>{upgrade_tip(f, path, tier, if owned == 0 {
                                format!("{cost}g per tower.")
                            } else {
                                format!("✓ On {owned} of {built} {} tower{}. {cost}g each.", f.name(),
                                    if built > 1 { "s" } else { "" })
                            }, offer.map(|_| if finger { "Tap again, then tap towers on the board." } else { "Click, then click towers on the board." }))}</div>
                        </button>
                        }
                    }
                }
            })
        });
        html! {
            <div class="tower-card">
                <div class="portrait">
                    {tower_picture(f)}
                    <div class="tip">{tower_picture(f)}<b>{format!("{} tower", f.name())}</b><br />{tower_def(f).desc}</div>
                </div>
                <div class="card-head">
                    <span class="shades">{for f.shades().iter().enumerate().map(|(i, (name, color))| html! {
                        <span title={if i == 0 { format!("{name}: new tower") } else { format!("{name}: tier {i}") }}>
                            {shape_icon(f, color, 16 + 2 * i as u32)}
                        </span>
                    })}</span>
                    <b>{f.name()}</b>
                    <small>{format!("{} mastery", p.mastery[f as usize])}</small>
                </div>
                <div class="slots">{for slots}</div>
            </div>
        }
    });
    let next = ALL_FAMILIES.into_iter().filter(|f| !p.has_tower(*f)).map(unlock_level).min();
    html! {
        <>
            <div class="cards">{for cards}</div>
            {for next.map(|l| html! { <p><small>{format!("🔒 Next tower at player level {l}")}</small></p> })}
        </>
    }
}

/// The Grimoire, open at a chapter. The game waits meanwhile.
fn grimoire_view(g: &Game, chapter: Chapter, ui: &Rc<Ui>, finger: bool) -> Html {
    let tabs = grimoire::CHAPTERS.into_iter().map(|c| {
        let ui = Rc::clone(ui);
        html! {
            <button class={classes!("btn", (c == chapter).then_some("sel"))} aria-pressed={(c == chapter).to_string()}
                onclick={Callback::from(move |_| ui.grimoire.set(Some(c)))}>{c.name()}</button>
        }
    });
    let fact = |name: &str, value: String| html! { <span class="fact"><small>{name.to_string()}</small>{value}</span> };
    let pages: Html = match chapter {
        Chapter::Bard => html! {
            <div class="entries wide">
                <div class="entry">
                    <img class="framed" src="art/bard-standing.webp" alt="The Bard, playing a lute" />
                    <div>
                        {for story::PAGES.iter().map(|p| html! { <><h4>{p.title}</h4>{for p.text.iter().map(|t| html! { <p>{*t}</p> })}</> })}
                    </div>
                </div>
                <div class="entry text">
                    <div>
                        <h4>{"What it can do"}</h4>
                        <p>{format!("It starts with 20 health and can hold {BARD_MAX_HP}. ♥ +5 at the top mends it for 40 gold; a Ballad card does it for nothing.")}</p>
                        <p>{"Its song has a colour, shown by the ♪ at the top with the one that follows. Towers of that colour deal 25% more damage and fire 25% faster while it lasts."}</p>
                        <p>{format!("Between waves it can be sent for a walk: {} it, then Choose where I walk. It goes up to {WALK_STEPS} squares when the wave starts and climbs over shapes. The pests go where it goes.", if finger { "tap" } else { "click" })}</p>
                        <p>{format!("In a boss wave a Crescendo can be bought for {} gold, as a last stand for it: all seven colours in one tower that strikes only bosses, and is gone when the wave ends. In the endless wave after the win up to {} of them can be bought at any time, and they stay.", crate::crescendo::COST, crate::crescendo::ENDLESS_STANDS)}</p>
                        <p>{"It also sings, if asked: a lute song at rest, another on the road."}</p>
                    </div>
                </div>
            </div>
        },
        Chapter::Pests => html! {
            <div class="entries">{for creep::DEFS.iter().map(|d| {
                let wave = grimoire::first_wave(d.kind);
                if ui.met.get() & grimoire::bit(d.kind) == 0 {
                    return html! {
                        <div class="entry unmet">
                            <i class="unknown">{"?"}</i>
                            <div><h4>{"Not met yet"}</h4><p>{format!("Something that first comes with wave {wave}.")}</p></div>
                        </div>
                    };
                }
                let best: Vec<String> = creep::best_against(d.kind).into_iter().take(3)
                    .map(|(f, m)| format!("{} x{m:.1}", f.name())).collect();
                html! {
                    <div class="entry">
                        {pest_icon(d.kind)}
                        <div>
                            <h4>{d.kind.name()}<small>{format!(" · {}", d.kind.colour_name())}</small></h4>
                            <p>{grimoire::pest(d.kind)}</p>
                            <div class="facts">
                                {fact("health", format!("{:.0}, more each wave", d.hp))}
                                {fact("speed", format!("{:.1}", d.speed))}
                                {fact("pays", format!("{} gold", d.gold))}
                                {fact("costs the Bard", format!("{} health", d.dmg))}
                                {fact("first in", format!("wave {wave}"))}
                            </div>
                            <p class="best">{format!("Hurt most by: {}", best.join(", "))}</p>
                        </div>
                    </div>
                }
            })}
                <div class="entry text"><div>
                    <h4>{"On the wing"}<small>{" · waves 4, 9, 14 and 19, and the endless wave"}</small></h4>
                    {for grimoire::FLYING.iter().map(|t| html! { <p>{*t}</p> })}
                </div></div>
            </div>
        },
        Chapter::Towers => html! {
            <div class="entries">{for ALL_FAMILIES.into_iter().map(|f| {
                let def = tower_def(f);
                let have = g.profile.has_tower(f);
                let path = |p: Path| html! {
                    <div class="tiers">
                        <b style={format!("color:{}", p.color())}>{p.name()}</b>
                        {for (1..=TIERS as u8).map(|t| {
                            let up = upgrades::upgrade(f, p, t);
                            html! { <span>{format!("{t}. {} ({}g): {}", up.name, upgrades::cost(f, t), up.desc())}</span> }
                        })}
                    </div>
                };
                html! {
                    <div class={classes!("entry", (!have).then_some("locked"))}>
                        {tower_picture(f)}
                        <div>
                            <h4>{shape_icon(f, f.color(), 16)}{format!(" {} tower", f.name())}
                                <small>{if have { String::new() } else { format!(" · 🔒 player level {}", unlock_level(f)) }}</small></h4>
                            <p>{grimoire::tower(f)}</p>
                            <div class="facts">
                                {fact("does", def.desc.to_string())}
                                {fact("costs", format!("{} gold", def.cost))}
                                {fact("damage", format!("{:.0}", def.dmg))}
                                {fact("shots", format!("{:.1} a second", 1.0 / def.cd))}
                                {fact("range", format!("{:.1} squares", def.range))}
                                {fact("flying pests", grimoire::against_flying(f).to_string())}
                            </div>
                            {path(Path::Power)}
                            {path(Path::Reach)}
                        </div>
                    </div>
                }
            })}
                <div class="entry">
                    // Its own picture, cut from the sheet the 2.5D view draws it from.
                    <div class="framed" role="img" aria-label="The Crescendo: a tall pale tower under a red flag"
                        style="flex:none;width:64px;height:133px;aspect-ratio:auto;background:url(art/iso/sprites.png) -208px -2229px / 1536px auto no-repeat, linear-gradient(#262242, #c47a54)"></div>
                    <div>
                        <h4>{crescendo_icon()}{" The Crescendo"}<small>{" · the last stand"}</small></h4>
                        <p>{grimoire::CRESCENDO}</p>
                        <div class="facts">
                            {fact("strikes", "queens only, wherever they are on the board".to_string())}
                            {fact("each strike", format!("{:.0}% of her full health, whatever her armour", crescendo::SHARE * 100.0))}
                            {fact("how often", format!("every {} seconds", crescendo::RELOAD))}
                            {fact("costs", format!("{} gold", crescendo::COST))}
                            {fact("flying pests", "never".to_string())}
                            {fact("upgrades", "none".to_string())}
                        </div>
                        <p class="best">{"It is bought like a tower, but it is not in the list of towers for sale: find it under Last stand, with the bomb and Sell towers (the Tools tab on a phone). Choose it, then a square of a shape with no tower on it."}</p>
                        <p class="best">{"It can be bought only during a wave with a queen, while one is still to come or alive: waves 5, 10, 15 and 20. Only one can stand at a time, and it is gone when the wave ends. If gold is short, selling towers in that wave can pay for it. It goes with its square if that is bombed or gnawed away."}</p>
                        <p class="best">{format!("In the endless wave after the win it can be bought at any time, up to {} at once, and they stay to the end.", crescendo::ENDLESS_STANDS)}</p>
                    </div>
                </div>
            </div>
        },
        Chapter::Markers => html! {
            <div class="entries">{for ALL_BOOSTS.into_iter().map(|b| html! {
                <div class="entry text"><div><h4>{boost_chip(b)}{b.desc()}</h4><p>{b.hint()}{"."}</p></div></div>
            })}</div>
        },
        Chapter::Cards => html! {
            <div class="entries">{for ALL_CARDS.into_iter().map(|c| html! {
                <div class="entry text"><div>
                    <h4 style={format!("color:{}", c.color())}>{c.name()}</h4>
                    <p>{c.desc()}{"."}</p>
                    <p class="best">{match c.group() {
                        Group::Everything => "Works on everything at once.",
                        Group::Tower => "For one tower: play it, then choose the tower.",
                        Group::Bard => "For the Bard.",
                    }}</p>
                </div></div>
            })}</div>
        },
        Chapter::Board => html! {
            <div class="entries wide">{for [Change::Turned, Change::Rolled(g.rolled.unwrap_or(Roll::Clockwise))].into_iter().map(|c| html! {
                <div class="entry text"><div><h4>{c.title()}</h4><p>{c.text(if g.grid.upright() { "column" } else { "row" }, finger)}</p></div></div>
            })}
                <div class="entry text"><div>
                    <h4>{"When it happens"}</h4>
                    <p>{"The side is attacked in wave 4 and every third wave after. The board rolls before waves 6, 9, 12, 15 and 18, if a roll changes the pests' way. Both happen as a wave is cleared, never as one starts, so there is always time to mend the walls."}</p>
                </div></div>
            </div>
        },
    };
    let close = Rc::clone(ui);
    html! {
        <div class="research grimoire" role="dialog" aria-label="The Grimoire">
            <div class="row">
                <b>{"📖 The Grimoire"}</b>
                <small>{"Game paused."}</small>
                <button class="btn accent" onclick={Callback::from(move |_| close.grimoire.set(None))}>{"Close [Esc]"}</button>
            </div>
            <div class="row tabs">{for tabs}</div>
            <p class="intro">{chapter.intro()}</p>
            {pages}
        </div>
    }
}

/// The Bard's words, with the play they are from if they are borrowed.
fn words(l: Line) -> Html {
    html! {
        <>
            <span class="verse">{l.text}</span>
            {for l.play.map(|p| html! { <small>{format!("Shakespeare, {p}")}</small> })}
        </>
    }
}

/// Copyright, license, repository and where this build came from (build.rs).
fn footer() -> Html {
    let sep = || html! { <span class="sep">{"·"}</span> };
    html! {
        <footer>
            <span>{"Copyright (c) 2026 Michael A Wright"}</span>{sep()}
            <span>{"MIT License"}</span>{sep()}
            <a href={env!("CARGO_PKG_REPOSITORY")} target="_blank" rel="noopener">{"Repository"}</a>{sep()}
            <span title="Built on this host, from this commit, at this time">{format!(
                "build({} {} {})", env!("BUILD_HOST"), env!("BUILD_SHA"), env!("BUILD_TIMESTAMP")
            )}</span>
        </footer>
    }
}

pub struct App {
    link: yew::html::Scope<Self>,
    game: Rc<RefCell<Game>>,
    canvas: NodeRef,
    /// The trial isometric view and its sprites, if the address asks for it.
    iso_canvas: NodeRef,
    iso_sheet: RefCell<Option<web_sys::HtmlImageElement>>,
    video: NodeRef,
    /// The title screen button that Enter and Space press.
    choice: NodeRef,
    raf: Rc<RefCell<Option<Closure<dyn FnMut()>>>>,
    prev_time: Rc<Cell<f64>>,
    ui: Rc<Ui>,
    _keys: Closure<dyn FnMut(KeyboardEvent)>,
    _stir: Closure<dyn FnMut()>,
    _leave: Closure<dyn FnMut()>,
}

fn ctx_from(canvas: &HtmlCanvasElement) -> Option<web_sys::CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()
        .flatten()
        .map(|o| o.unchecked_into::<web_sys::CanvasRenderingContext2d>())
}

/// Lets a click through only if it is on the board: the isometric canvas has room around it.
fn on_board<E: AsRef<MouseEvent> + 'static>(then: Callback<E>) -> Callback<E> {
    Callback::from(move |e: E| {
        if canvas_pos(e.as_ref(), &NodeRef::default()).0 >= 0.0 {
            then.emit(e);
        }
    })
}

/// Mouse position in game pixels; the canvas may be scaled down by CSS.
/// Whole seconds until then. Adding up frames leaves a crumb over, which is
/// not another second.
fn secs_left(g: &Game, until: f32) -> f32 {
    (until - g.time - 0.05).ceil()
}

/// Brings a part of the page into sight, if it isn't.
fn scroll_to(css: &str) {
    let target = web_sys::window().and_then(|w| w.document()).and_then(|d| d.query_selector(css).ok()?);
    if let Some(target) = target {
        let how = web_sys::ScrollIntoViewOptions::new();
        how.set_block(web_sys::ScrollLogicalPosition::Nearest);
        target.scroll_into_view_with_scroll_into_view_options(&how);
    }
}

fn canvas_pos(e: &MouseEvent, canvas: &NodeRef) -> (f32, f32) {
    // The trial isometric board stands in for the flat one.
    if let Some(iso) = e.target_dyn_into::<HtmlCanvasElement>().filter(|c| c.class_name() == "iso") {
        let k = if iso.client_width() > 0 { iso::view().0 / iso.client_width() as f32 } else { 1.0 };
        return iso::pick_drawn(e.offset_x() as f32 * k, e.offset_y() as f32 * k).unwrap_or((-1.0, -1.0));
    }
    let shown = canvas.cast::<HtmlCanvasElement>().map(|c| c.client_width()).unwrap_or(0);
    // The flat picture shows the world from its first square in sight, as many squares across as are in sight.
    let (first, across) = seen();
    let k = if shown > 0 { across as f32 * CELL_PX / shown as f32 } else { 1.0 };
    (e.offset_x() as f32 * k + first as f32 * CELL_PX, e.offset_y() as f32 * k + first as f32 * CELL_PX)
}

/// A tower family's shape and texture.
fn shape_icon(f: Family, color: &'static str, px: u32) -> Html {
    let px = px.to_string();
    html! {
        <svg class="shape" viewBox="0 0 24 24" width={px.clone()} height={px}>
            <path d={f.shape()} fill={color} stroke={f.edge()} stroke-width="1" />
            <path d={f.texture()} fill="none" stroke={f.edge()} stroke-opacity="0.65" stroke-width="1.8" />
        </svg>
    }
}

fn crescendo_icon() -> Html {
    html! {
        <svg class="shape" viewBox="0 0 24 24" width="16" height="16">
            <path d={crescendo::FRAME} fill="#ffd54f" />
            <path d={crescendo::STRINGS} fill="none" stroke="#fff" />
        </svg>
    }
}

/// A tower family's picture in a frame. The picture is transparent; the frame
/// paints the evening sky behind it.
fn tower_picture(f: Family) -> Html {
    html! { <img class="framed" src={f.picture()} alt={format!("{} tower", f.name())} /> }
}

/// A boost's hollow shape or letter, as shown on the board.
fn boost_mark(b: Boost, color: &'static str) -> Html {
    match b.family() {
        Some(f) => html! {
            <svg class="shape" viewBox="-2 -2 28 28" width="12" height="12">
                <path d={f.shape()} fill="none" stroke={color} stroke-width="4" />
            </svg>
        },
        None => html! { {b.letter()} },
    }
}

/// A pest as drawn on the board, with its family's shape on the body.
fn pest_icon(k: Kind) -> Html {
    let (color, f) = (k.color(), k.family());
    let line = if f == Family::Black { f.edge() } else { color };
    html! {
        <svg class="shape" viewBox="-3 -5 54 60" width="22" height="24">
            <path d={k.legs()} fill="none" stroke={line} stroke-width="3" />
            <path d={k.wings()} fill={color} stroke={f.edge()} stroke-width="1.5" />
            <circle cx="24" cy="24" r="14" fill={color} stroke={f.edge()} stroke-width="1.5" />
            <path transform="translate(14.4 14.4) scale(0.8)" d={f.shape()} fill={f.edge()} fill-opacity="0.75" />
        </svg>
    }
}

/// How a tower shade does against each kind of creep in a wave.
fn matchups(color: &str, wave: u32) -> Html {
    let list: Vec<String> = crate::waves::summary(wave)
        .into_iter()
        .map(|(kind, _)| format!("{} x{:.1}", kind.name(), colour_mult(kind, color)))
        .collect();
    html! { <small>{format!("Damage this wave: {}", list.join(", "))}</small> }
}

/// Marker on its colour, as shown on the board.
fn boost_chip(b: Boost) -> Html {
    html! { <i class="chip" style={format!("background:{}", b.color())}>{boost_mark(b, "#14100e")}</i> }
}

fn boost_tip(boosts: &[Boost]) -> Html {
    boosts
        .iter()
        .map(|&b| {
            html! {
                <div>{boost_chip(b)}<b>{b.desc()}</b><br /><small>{b.hint()}</small></div>
            }
        })
        .collect()
}

/// Drawing of a shop piece; boosted cells explain themselves on hover.
fn piece_preview(p: &Piece) -> Html {
    let w = p.cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
    let h = p.cells.iter().map(|c| c.1).max().unwrap_or(0) + 1;
    let cells = p.cells.iter().zip(&p.boosts).map(|(&(x, y), b)| {
        html! {
            <div class="pcell" style={format!("left:{}px;top:{}px", x * 18, y * 18)}>
                {for b.map(|b| html! {
                    <>
                        <span style={format!("color:{}", b.color())}>{boost_mark(b, b.color())}</span>
                        <div class="tip">{boost_tip(&[b])}</div>
                    </>
                })}
            </div>
        }
    });
    html! {
        <div class="piece" style={format!("width:{}px;height:{}px", w * 18, h * 18)}>{for cells}</div>
    }
}

/// A small map of the view the board is turned away from. It shows where the
/// held piece would land there, and where the next wave comes in if it
/// attacks that side.
fn other_view_map(g: &Game) -> Html {
    let cell = |(x, y): (usize, usize), color: &'static str| {
        html! { <rect x={x.to_string()} y={y.to_string()} width="1" height="1" fill={color} /> }
    };
    let pieces = g.grid.other_cells().into_iter().map(|(c, tower)| {
        let t = tower.and_then(|t| g.towers[t].as_ref());
        cell(c, t.map_or("#8a6d4f", |t| t.family.ink(t.family.color())))
    });
    let coming = g.phase == Phase::Build && g.wave_view() != g.grid.view;
    let entrances = g.entrances().into_iter().filter(|_| coming).map(|e| cell(spawns()[e], "#ff9a3c"));
    html! {
        <svg viewBox={format!("{0} {0} {1} {1}", seen().0, seen().1)} width="74" height="74">
            {for pieces}
            {for entrances}
            {for g.ghost_elsewhere().into_iter().map(|c| cell(c, "#69f078"))}
            <circle cx={format!("{}.5", g.grid.other_bard.0)} cy={format!("{}.5", g.grid.other_bard.1)} r="1" fill="#efe6d2" />
        </svg>
    }
}

impl Component for App {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        let link = ctx.link().clone();
        let game: Rc<RefCell<Game>> = Rc::new(RefCell::new(new_game(load_profile())));
        let raf: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
        let prev: Rc<Cell<f64>> = Rc::new(Cell::new(0.0));

        let ui = Rc::new(Ui::default());
        ui.sound.set(load_sound());
        ui.effects.set(load_effects());
        *ui.seen.borrow_mut() = storage().and_then(|s| s.get_item(SEEN_KEY).ok()?).unwrap_or_default();
        ui.music.set(load_music());
        ui.met.set(storage().and_then(|s| s.get_item(MET_KEY).ok()?).and_then(|v| v.parse().ok()).unwrap_or(0));
        let asked = web_sys::window().and_then(|w| w.document()).and_then(|d| d.url().ok()).unwrap_or_default();
        let asked = asked.split_once('?').map_or("", |q| q.1).to_string();
        // The 2.5D view is the one shown, unless the address asks for the flat picture with `?2d`.
        ui.iso.set(!asked.split('&').any(|q| q == "2d"));
        ui.tips.set(storage().and_then(|s| s.get_item(TIPS_KEY).ok()?).as_deref() != Some("off"));
        let key_ui = Rc::clone(&ui);
        let key_link = ctx.link().clone();
        let keys: Closure<dyn FnMut(KeyboardEvent)> = Closure::wrap(Box::new(
            move |e: KeyboardEvent| {
                key_ui.idle_at.set(now_ms());
                key_ui.wake_sound();
                if e.key() == " " && (key_ui.started.get() || key_ui.story.get().is_some()) {
                    // Don't also scroll or press the focused button.
                    e.prevent_default();
                }
                // Holding a key must not keep spending gold.
                if e.repeat() && matches!(e.key().as_str(), "1" | "2" | "b" | "B") {
                    return;
                }
                key_link.send_message(Msg::Key(e.key()));
            },
        ));
        web_sys::window()
            .unwrap()
            .add_event_listener_with_callback("keydown", keys.as_ref().unchecked_ref())
            .unwrap();

        *ui.saved.borrow_mut() = saved_standing();
        ui.idle_at.set(now_ms());
        // Any use of the pointer puts off the game that is shown when nobody plays.
        let stir: Closure<dyn FnMut()> = Closure::wrap(Box::new({
            let ui = Rc::clone(&ui);
            move || ui.idle_at.set(now_ms())
        }));
        for kind in ["pointerdown", "pointermove", "wheel", "touchstart"] {
            let _ = web_sys::window().unwrap().add_event_listener_with_callback(kind, stir.as_ref().unchecked_ref());
        }
        // The page is left or hidden: keep the game now, for no frame may follow.
        let leave: Closure<dyn FnMut()> = Closure::wrap(Box::new({
            let (ui, game) = (Rc::clone(&ui), Rc::clone(&game));
            move || {
                if ui.started.get() {
                    if let Ok(g) = game.try_borrow() {
                        save_game(&g);
                    }
                }
            }
        }));
        let _ = web_sys::window().unwrap().add_event_listener_with_callback("pagehide", leave.as_ref().unchecked_ref());
        if let Some(doc) = web_sys::window().unwrap().document() {
            let _ = doc.add_event_listener_with_callback("visibilitychange", leave.as_ref().unchecked_ref());
        }

        App {
            _stir: stir,
            _leave: leave,
            link: ctx.link().clone(),
            game,
            canvas: NodeRef::default(),
            iso_canvas: NodeRef::default(),
            iso_sheet: RefCell::new(None),
            video: NodeRef::default(),
            choice: NodeRef::default(),
            raf,
            prev_time: prev,
            ui,
            _keys: keys,
        }
    }

    fn rendered(&mut self, _ctx: &Context<Self>, first: bool) {
        if first {
            if let Some(b) = self.choice.cast::<web_sys::HtmlElement>() {
                let _ = b.focus();
            }
            let link = self.link.clone();
            let raf = Rc::clone(&self.raf);
            let f: Closure<dyn FnMut()> = Closure::wrap(Box::new(move || {
                link.send_message(Msg::Frame);
            }));
            *raf.borrow_mut() = Some(f);
            self.schedule();
        }
        // A finger picked something from the list below: show the board again.
        let on_board = self.ui.touch.get() && {
            let g = self.game.borrow();
            g.hand.is_some() || g.armed()
        };
        if self.ui.on_board.replace(on_board) != on_board && on_board {
            scroll_to(".board canvas");
        }
        // On a small screen, what the next step points at may be out of sight.
        let step = (self.ui.lessons.get() == Lessons::On && self.ui.started.get() && self.ui.story.get().is_none())
            .then(|| tutorial::step(&self.game.borrow()));
        if self.ui.shown.replace(step) != step {
            // On a small screen the list shows one part at a time: the part the lesson is about.
            match step {
                Some(tutorial::Step::Buy | tutorial::Step::Turn | tutorial::Step::Place) => self.ui.tab.set(0),
                Some(tutorial::Step::Choose | tutorial::Step::Build) => self.ui.tab.set(1),
                _ => {}
            }
            if step == Some(tutorial::Step::Walk) {
                // The tower's menu from the lesson before may lie over the Bard.
                self.game.borrow_mut().selected_tower = None;
            }
            if let Some(css) = step.and_then(tutorial::target) {
                scroll_to(css);
            }
        }
        // Said once: when its moment has passed, it has been.
        let (news, still) = {
            let g = self.game.borrow();
            (self.ui.news(&g), hints::now(&g))
        };
        let was = self.ui.telling.replace(news);
        if was != news {
            if let Some(old) = was.filter(|old| !still.contains(old)) {
                self.ui.mark_seen(old);
            }
            if news.is_some() {
                scroll_to(".news");
            }
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Msg) -> bool {
        match msg {
            Msg::Frame => {
                let win = web_sys::window().unwrap();
                let now = win.performance().unwrap().now();
                let dt = ((now - self.prev_time.get()) / 1000.0).min(0.05) as f32;
                self.prev_time.set(now);
                // Nobody has touched the title screen for a while: show a game that plays itself.
                if !self.ui.started.get() && self.ui.story.get().is_none() && self.ui.demo.borrow().is_none() && now - self.ui.idle_at.get() > ATTRACT_SECS * 1000.0 {
                    let (demo, shown) = crate::bot::Demo::start(js_sys::Date::now() as u64);
                    *self.game.borrow_mut() = shown;
                    *self.ui.demo.borrow_mut() = Some(demo);
                    self.ui.demo_at.set(now);
                }
                let shown = self.ui.demo.borrow().is_some();
                {
                    let mut g = self.game.borrow_mut();
                    if let Some(demo) = self.ui.demo.borrow_mut().as_mut() {
                        demo.step(&mut g, dt);
                        g.advance(dt);
                        // It earns nothing, and is not kept.
                        g.profile_dirty = false;
                    } else if self.ui.started.get() && self.ui.story.get().is_none() && self.ui.lessons.get() != Lessons::Offered && self.ui.grimoire.get().is_none() && !self.ui.research.get() && !self.ui.bard.get() && !self.ui.menu.get() {
                        g.advance(dt);
                    }
                    if self.ui.lessons.get() == Lessons::On && g.wave >= tutorial::LAST_WAVE {
                        self.ui.set_lessons(false);
                    }
                    g.touch = self.ui.touch.get();
                    touch::hold(&mut g);
                    for c in g.creeps.iter().flatten().filter(|_| !shown) {
                        self.ui.meet(c.kind);
                    }
                    if self.ui.started.get() && now - self.ui.save_at.get() > SAVE_EVERY * 1000.0 {
                        self.ui.save_at.set(now);
                        save_game(&g);
                    }
                    // The Bard's own songs come first.
                    let scene = sound::Scene {
                        started: self.ui.started.get(),
                        story: self.ui.story.get().is_some(),
                        lessons: self.ui.lessons.get() == Lessons::On,
                        fighting: g.phase == Phase::Combat,
                        wave: g.wave,
                        boss: g.boss_wave() == Some(g.wave),
                        last: g.wave >= crate::waves::WIN_WAVE,
                        health: g.flame_hp,
                        over: g.over,
                    };
                    self.ui.audio.music((self.ui.sound.get() && !self.ui.bard.get()).then(|| sound::track(&scene)));
                    let heard = g.take_sounds();
                    // The shown game is silent.
                    if self.ui.sound.get() && !shown {
                        self.ui.audio.play(&heard);
                    }
                    if g.profile_dirty {
                        g.profile_dirty = false;
                        save_profile(&g.profile);
                    }
                    if let Some(canvas) = self.canvas.cast::<HtmlCanvasElement>() {
                        if let Some(ctx) = ctx_from(&canvas) {
                            render::draw(&g, &ctx);
                        }
                    }
                    if self.ui.iso.get() {
                        // The sprites are fetched the first time they are wanted.
                        let mut sheet = self.iso_sheet.borrow_mut();
                        if sheet.is_none() {
                            *sheet = web_sys::HtmlImageElement::new().ok().inspect(|i| i.set_src(iso::SHEET));
                        }
                        if let (Some(sheet), Some(canvas)) = (sheet.as_ref(), self.iso_canvas.cast::<HtmlCanvasElement>()) {
                            // The canvas has as many dots as the screen gives it, whatever its shape.
                            let shown = (canvas.client_width() as f32, canvas.client_height() as f32);
                            let dots = web_sys::window().map(|w| w.device_pixel_ratio() as f32).unwrap_or(1.0).clamp(1.0, 2.0);
                            let (wide, high) = ((shown.0 * dots).round().max(1.0) as u32, (shown.1 * dots).round().max(1.0) as u32);
                            if shown.0 > 0.0 && (canvas.width(), canvas.height()) != (wide, high) {
                                canvas.set_width(wide);
                                canvas.set_height(high);
                            }
                            iso::set_view(iso::view_for(shown));
                            if let Some(ctx) = ctx_from(&canvas) {
                                let k = f64::from(wide) / f64::from(iso::view().0);
                                let _ = ctx.set_transform(k, 0.0, 0.0, k, 0.0, 0.0);
                                // The squares a lesson points at glow here as they do on the flat board.
                                let glows = (self.ui.started.get() && self.ui.story.get().is_none() && self.ui.lessons.get() == Lessons::On && g.over.is_none())
                                    .then(|| tutorial::step(&g))
                                    .map(|s| tutorial::squares(&g, s))
                                    .unwrap_or_default();
                                iso::draw(&g, &ctx, sheet, &glows);
                            }
                        }
                    }
                }
                self.schedule();
                true
            }
            Msg::Key(k) if self.ui.story.get().is_some() => {
                match k.as_str() {
                    "Escape" => self.ui.end_story(),
                    "ArrowRight" | " " => self.ui.turn_page(1),
                    "ArrowLeft" => self.ui.turn_page(-1),
                    _ => {}
                }
                false
            }
            Msg::Key(k) if !self.ui.started.get() => {
                if matches!(k.as_str(), "Escape" | "Enter" | " ") && self.ui.demo.borrow_mut().take().is_some() {
                    *self.game.borrow_mut() = new_game(load_profile());
                }
                false
            }
            Msg::Key(k) if self.ui.lessons.get() == Lessons::Offered => {
                if k == "Escape" {
                    self.ui.set_lessons(false);
                }
                false
            }
            Msg::Key(k) => {
                if self.ui.bard.get() {
                    if k == "Escape" {
                        self.ui.bard.set(false);
                    }
                    return false;
                }
                if self.ui.grimoire.get().is_some() {
                    if matches!(k.as_str(), "Escape" | "g" | "G") {
                        self.ui.grimoire.set(None);
                    }
                    return false;
                }
                if matches!(k.as_str(), "g" | "G") && self.ui.started.get() {
                    self.ui.close_research();
                    self.ui.grimoire.set(Some(Chapter::Bard));
                    return false;
                }
                if self.ui.research.get() {
                    match k.as_str() {
                        "Escape" => self.ui.close_research(),
                        " " => {
                            self.ui.close_research();
                            self.game.borrow_mut().next_wave();
                        }
                        _ => {}
                    }
                    return false;
                }
                if self.ui.menu.take() && k == "Escape" {
                    return false;
                }
                if k == "Escape" && (self.ui.sound_box.take() || self.ui.walk_set.take()) {
                    return false;
                }
                if self.ui.iso.get() {
                    // Looking around the isometric board.
                    let (cam, mid) = (iso::camera(), (iso::view().0 / 2.0, iso::view().1 / 2.0));
                    let moved = match k.as_str() {
                        "ArrowLeft" => Some(cam.panned((-ISO_STEP, 0.0))),
                        "ArrowRight" => Some(cam.panned((ISO_STEP, 0.0))),
                        "ArrowUp" => Some(cam.panned((0.0, -ISO_STEP))),
                        "ArrowDown" => Some(cam.panned((0.0, ISO_STEP))),
                        "+" | "=" => Some(cam.zoomed(ISO_ZOOM, mid)),
                        "-" | "_" => Some(cam.zoomed(1.0 / ISO_ZOOM, mid)),
                        "0" => Some(iso::Camera::default()),
                        "q" | "Q" => Some(cam.rotated(-1)),
                        "e" | "E" => Some(cam.rotated(1)),
                        _ => None,
                    };
                    if let Some(cam) = moved {
                        iso::set_camera(cam);
                        return false;
                    }
                }
                let mut g = self.game.borrow_mut();
                match k.as_str() {
                    "m" | "M" => self.ui.set_sound(!self.ui.sound.get()),
                    "r" | "R" => g.rotate_hand(),
                    "t" | "T" => g.turn(),
                    "b" | "B" => g.toggle_brush(),
                    "s" | "S" => g.toggle_pending_sell(),
                    "1" => g.upgrade_next(Path::Power),
                    "2" => g.upgrade_next(Path::Reach),
                    "Escape" => g.escape(),
                    " " => g.next_wave(),
                    _ => {}
                }
                false
            }
        }
    }

    fn view(&self, _ctx: &Context<Self>) -> Html {
        let g = self.game.borrow();
        let game = Rc::clone(&self.game);

        let finger = self.ui.touch.get();
        let on_mouse_down = {
            let game = Rc::clone(&game);
            let canvas = self.canvas.clone();
            let ui = Rc::clone(&self.ui);
            Callback::from(move |e: MouseEvent| {
                let mut g = game.borrow_mut();
                let (x, y) = canvas_pos(&e, &canvas);
                // Right-click rotation is handled by oncontextmenu.
                if e.button() == 0 {
                    let finger = ui.touch.get();
                    if finger && g.hand.is_some() && !g.armed() {
                        return; // the drag took care of it
                    }
                    ui.sound_box.set(false);
                    ui.walk_set.set(false);
                    if ui.menu.take() {
                        return; // a click beside the menu only closes it
                    }
                    let (x, y) = if finger { touch::aim(&g, (x, y)) } else { (x, y) };
                    if let Some((x, y)) = ui.snap(&g, (x, y)) {
                        g.place_hand(x, y);
                    } else if g.asks_bard(x, y) {
                        g.selected_tower = None;
                        ui.menu.set(true);
                    } else {
                        let choosing = g.pending_walk;
                        g.click(x, y);
                        ui.walk_set.set(choosing && !g.pending_walk && g.goal.is_some());
                    }
                }
            })
        };
        let on_mouse_move = {
            let game = Rc::clone(&game);
            let canvas = self.canvas.clone();
            let ui = Rc::clone(&self.ui);
            Callback::from(move |e: MouseEvent| {
                let mut g = game.borrow_mut();
                let at = canvas_pos(&e, &canvas);
                g.hover(at.0, at.1);
                if let Some(spot) = ui.snap(&g, at) {
                    g.ghost = Some(spot);
                }
            })
        };
        // A finger drags the held shape from anywhere on the board, so that it
        // needn't cover it. A tap moves the shape there.
        let on_finger_down = {
            let (game, canvas, ui) = (Rc::clone(&game), self.canvas.clone(), Rc::clone(&self.ui));
            Callback::from(move |e: PointerEvent| {
                ui.touch.set(e.pointer_type() == "touch");
                let mut g = game.borrow_mut();
                g.touch = ui.touch.get();
                if !g.touch || g.hand.is_none() || g.over.is_some() || !e.is_primary() {
                    return;
                }
                let at = canvas_pos(&e, &canvas);
                if g.armed() {
                    let (x, y) = touch::aim(&g, at);
                    if g.is_target((x / CELL_PX) as usize, (y / CELL_PX) as usize) {
                        return;
                    }
                    g.cancel_modes(); // back to the shape
                }
                touch::hold(&mut g);
                ui.drag.set(g.stage.map(|from| (at, from, false)));
            })
        };
        let on_finger_move = {
            let (game, canvas, ui) = (Rc::clone(&game), self.canvas.clone(), Rc::clone(&self.ui));
            Callback::from(move |e: PointerEvent| {
                let Some((start, from, moved)) = ui.drag.get() else { return };
                let at = canvas_pos(&e, &canvas);
                let by = (((at.0 - start.0) / CELL_PX).round() as i32, ((at.1 - start.1) / CELL_PX).round() as i32);
                if moved || by != (0, 0) {
                    ui.drag.set(Some((start, from, true)));
                    touch::drag(&mut game.borrow_mut(), from, by);
                }
            })
        };
        let on_finger_up = {
            let (game, ui) = (Rc::clone(&game), Rc::clone(&self.ui));
            Callback::from(move |_: PointerEvent| {
                let Some((at, _, false)) = ui.drag.take() else { return };
                ui.sound_box.set(false);
                ui.walk_set.set(false);
                if ui.menu.take() {
                    return; // this tap only closes the menu
                }
                let mut g = game.borrow_mut();
                let cell = ((at.0 / CELL_PX) as usize, (at.1 / CELL_PX) as usize);
                if let Some(spot) = ui.snap(&g, at) {
                    touch::drag(&mut g, spot, (0, 0));
                } else if cell == g.grid.bard {
                    g.selected_tower = None;
                    ui.menu.set(true);
                } else {
                    touch::centre_on(&mut g, cell);
                }
            })
        };
        let on_finger_lost = {
            let ui = Rc::clone(&self.ui);
            Callback::from(move |_: PointerEvent| ui.drag.set(None))
        };
        let on_mouse_leave = {
            let game = Rc::clone(&game);
            Callback::from(move |_: MouseEvent| game.borrow_mut().hover(-1.0, -1.0))
        };
        let on_ctx = {
            let game = Rc::clone(&game);
            Callback::from(move |e: MouseEvent| {
                e.prevent_default();
                game.borrow_mut().rotate_hand();
            })
        };

        // The trial isometric board answers to the same hands as the flat one.
        // Fingers look around it too: one drags the view, two pinch it closer or further.
        let iso_touch = |then: Callback<PointerEvent>, kind: u8| {
            let (ui, game) = (Rc::clone(&self.ui), Rc::clone(&game));
            Callback::from(move |e: PointerEvent| {
                if e.pointer_type() != "touch" {
                    return then.emit(e);
                }
                let shown = e.target_dyn_into::<HtmlCanvasElement>().map(|c| c.client_width()).unwrap_or(0);
                let k = if shown > 0 { iso::view().0 / shown as f32 } else { 1.0 };
                let at = (e.offset_x() as f32 * k, e.offset_y() as f32 * k);
                let mut fingers = ui.fingers.borrow_mut();
                let which = fingers.iter().position(|f| f.0 == e.pointer_id());
                match (kind, which) {
                    (0, None) => fingers.push((e.pointer_id(), at, 0.0)),
                    (1, Some(i)) => {
                        let (was, gone) = (fingers[i].1, fingers[i].2 + (at.0 - fingers[i].1.0).abs() + (at.1 - fingers[i].1.1).abs());
                        fingers[i] = (e.pointer_id(), at, gone);
                        let cam = iso::camera();
                        if fingers.len() == 2 {
                            let other = fingers[1 - i].1;
                            let far = |a: (f32, f32)| ((a.0 - other.0).powi(2) + (a.1 - other.1).powi(2)).sqrt().max(1.0);
                            let mid = ((at.0 + other.0) / 2.0, (at.1 + other.1) / 2.0);
                            iso::set_camera(cam.zoomed(far(at) / far(was), mid).panned(((was.0 - at.0) / 2.0, (was.1 - at.1) / 2.0)));
                            ui.drag.set(None);
                            ui.looked.set(js_sys::Date::now());
                            return;
                        }
                        // A shape in hand goes with the finger; with nothing in hand the view does.
                        if game.borrow().hand.is_none() && gone > 12.0 * k {
                            iso::set_camera(cam.panned((was.0 - at.0, was.1 - at.1)));
                            ui.looked.set(js_sys::Date::now());
                            return;
                        }
                    }
                    (2, Some(i)) => {
                        fingers.remove(i);
                    }
                    _ => {}
                }
                drop(fingers);
                if js_sys::Date::now() - ui.looked.get() > 400.0 {
                    then.emit(e);
                }
            })
        };
        let iso_tap = {
            let (ui, then) = (Rc::clone(&self.ui), on_board(on_mouse_down.clone()));
            Callback::from(move |e: MouseEvent| {
                if js_sys::Date::now() - ui.looked.get() > 400.0 {
                    then.emit(e);
                }
            })
        };
        let iso_events = (
            iso_tap, on_mouse_move.clone(), on_mouse_leave.clone(), on_ctx.clone(),
            iso_touch(on_board(on_finger_down.clone()), 0), iso_touch(on_finger_move.clone(), 1),
            iso_touch(on_finger_up.clone(), 2), iso_touch(on_finger_lost.clone(), 2),
        );

        // Whether the page has the whole screen; `None` where the browser cannot give it (an iPhone's).
        let full_screen = web_sys::window().and_then(|w| w.document()).filter(|d| d.fullscreen_enabled()).map(|d| d.fullscreen_element().is_some());
        let iso_wheel = {
            let canvas = self.iso_canvas.clone();
            Callback::from(move |e: WheelEvent| {
                e.prevent_default();
                let shown = canvas.cast::<HtmlCanvasElement>().map(|c| c.client_width()).unwrap_or(0);
                let k = if shown > 0 { iso::view().0 / shown as f32 } else { 1.0 };
                let about = (e.offset_x() as f32 * k, e.offset_y() as f32 * k);
                // Two fingers on a trackpad move sideways too: that is looking around, not zooming.
                let cam = iso::camera();
                iso::set_camera(if e.ctrl_key() || e.delta_x() == 0.0 {
                    cam.zoomed(if e.delta_y() < 0.0 { ISO_ZOOM } else { 1.0 / ISO_ZOOM }, about)
                } else {
                    cam.panned((e.delta_x() as f32 * k, e.delta_y() as f32 * k))
                });
            })
        };
        let iso_pad = self.ui.iso.get().then(|| {
            let go = |label: &'static str, name: &'static str, f: fn(iso::Camera, (f32, f32)) -> iso::Camera| html! {
                <button class="btn plain" title={name} aria-label={name}
                    onclick={Callback::from(move |_| iso::set_camera(f(iso::camera(), (iso::view().0 / 2.0, iso::view().1 / 2.0))))}>{label}</button>
            };
            html! {
                <div class="iso-pad">
                    {go("＋", "Closer [+]", |c, mid| c.zoomed(ISO_ZOOM, mid))}
                    {go("▲", "Look up [↑]", |c, _| c.panned((0.0, -ISO_STEP)))}
                    {go("－", "Further [-]", |c, mid| c.zoomed(1.0 / ISO_ZOOM, mid))}
                    {go("◀", "Look left [←]", |c, _| c.panned((-ISO_STEP, 0.0)))}
                    {go("⌂", "Back to the start [0]", |_, _| iso::Camera::default())}
                    {go("▶", "Look right [→]", |c, _| c.panned((ISO_STEP, 0.0)))}
                    {go("⟲", "Go round the board to the left [Q]", |c, _| c.rotated(-1))}
                    {go("▼", "Look down [↓]", |c, _| c.panned((0.0, ISO_STEP)))}
                    {go("⟳", "Go round the board to the right [E]", |c, _| c.rotated(1))}
                </div>
            }
        });

        let mut tower_buttons = Vec::new();
        for f in ALL_FAMILIES {
            let d = tower_def(f);
            let game = Rc::clone(&game);
            let selected = g.pending_family == Some(f);
            tower_buttons.push(html! {
                <button
                    class={if selected { "btn tower sel" } else { "btn tower" }}
                    style={format!("border-color:{}", f.ink(f.color()))}
                    disabled={g.gold < d.cost || !g.profile.has_tower(f)}
                    onclick={Callback::from(move |_| {
                        game.borrow_mut().toggle_pending_family(f);
                    })}
                >
                    if g.profile.has_tower(f) {
                        <b class="with-icon">{shape_icon(f, f.color(), 16)}{format!("{} ({}g){}", f.name(), d.cost, if f == g.tune.now { " ♪" } else { "" })}</b>
                        <small>{d.desc}</small>
                    } else {
                        <b>{format!("🔒 {}", f.name())}</b>
                        <small>{format!("unlocks at level {}", unlock_level(f))}</small>
                    }
                </button>
            });
        }

        let bomb_button = html! {
            <button
                class={if g.pending_bomb { "btn tower sel" } else { "btn tower" }}
                style="border-color:#ff5252"
                title="Place on a block or tower. After 3 seconds it removes that one square, even if protected. No refund."
                disabled={g.gold < BOMB_COST}
                onclick={Callback::from({
                    let game = Rc::clone(&game);
                    move |_| { game.borrow_mut().toggle_pending_bomb(); }
                })}
            >
                <b>{format!("💣 Bomb ({}g)", BOMB_COST)}</b>
                <small>{"3s fuse, clears 1 square and any tower on it"}</small>
            </button>
        };

        let barred = g.crescendo_barred();
        let crescendo_button = html! {
            <button
                class={if g.pending_crescendo { "btn tower sel" } else { "btn tower" }}
                style="border-color:#ffd54f"
                title="All seven colours in one tower, on a free block. It strikes only bosses, anywhere on the board, and is gone when the wave ends. No refund, no upgrades."
                disabled={barred.is_some()}
                onclick={Callback::from({
                    let game = Rc::clone(&game);
                    move |_| { game.borrow_mut().toggle_pending_crescendo(); }
                })}
            >
                <b class="with-icon">{crescendo_icon()}{format!("Crescendo ({}g)", crescendo::COST)}</b>
                <small>{barred.unwrap_or(format!("bosses only: -{:.0}% health every {}s", crescendo::SHARE * 100.0, crescendo::RELOAD))}</small>
            </button>
        };

        let worth: i32 = g.towers.iter().flatten().map(|t| t.sale_price()).sum();
        let sell_button = html! {
            <button
                class={if g.pending_sell { "btn tower sel" } else { "btn tower" }}
                style="border-color:#ffd54f"
                title="Then click the towers to sell, at any time, even during a wave. Each gives back half of what you spent on it and its upgrades, and leaves its block free."
                disabled={worth == 0}
                onclick={Callback::from({
                    let game = Rc::clone(&game);
                    move |_| { game.borrow_mut().toggle_pending_sell(); }
                })}
            >
                <b>{"💰 Sell towers [S]"}</b>
                <small>{if worth == 0 { "no towers yet".to_string() } else { format!("half their cost back, {worth}g for all") }}</small>
            </button>
        };

        // Cards by what they act on, equal ones together, and what is at work.
        let card_group = |group: Group, title: &'static str, now: Vec<String>| {
            let cards: Vec<Card> = ALL_CARDS.into_iter().filter(|c| c.group() == group && g.hand_cards.contains(c)).collect();
            if cards.is_empty() && now.is_empty() {
                return Html::default();
            }
            let buttons = cards.into_iter().map(|c| {
                let game = Rc::clone(&game);
                let n = g.hand_cards.iter().filter(|h| **h == c).count();
                html! {
                    <button
                        class={if g.card_targeting == Some(c) { "btn card sel" } else { "btn card" }}
                        style={format!("border-color:{}", c.color())}
                        key={c.name()}
                        onclick={Callback::from(move |_| game.borrow_mut().start_card(c))}
                    >
                        <b>{c.name()}{if n > 1 { format!(" ×{n}") } else { String::new() }}</b>
                        <small>{c.desc()}</small>
                    </button>
                }
            });
            html! {
                <section class="group">
                    <h4>{title}</h4>
                    <div class="grid2">{for buttons}</div>
                    if !now.is_empty() { <small class="at-work">{format!("At work: {}", now.join(", "))}</small> }
                </section>
            }
        };
        let left = |name: &str, until: f32| (until > g.time).then(|| format!("{name} {:.0}s", secs_left(&g, until)));
        let mut all_now: Vec<String> = left("Overcharge", g.overcharge_until).into_iter().chain(left("Frost Nova", g.frost_until)).collect();
        if g.gold_bonus > 0 {
            all_now.push(format!("+{} gold per kill this wave", g.gold_bonus));
        }
        let cards_all = card_group(Group::Everything, "Everything at once · temporary", all_now);
        let cards_tower = card_group(Group::Tower, "One tower · temporary", g.towers.iter().flatten()
            .flat_map(|t| t.temporary.iter().filter_map(|(c, until)| left(&format!("{} on {}", c.name(), t.family.name()), *until))).collect());
        let cards_bard = card_group(Group::Bard, "The Bard", left("Lullaby", g.chill_flame_until).into_iter().collect());

        let tower_menu = g.selected_tower.filter(|_| g.over.is_none() && !self.ui.menu.get())
            .and_then(|i| g.towers[i].as_ref()).map(|t| tower_menu(&g, t, &game, &self.ui));

        let piece_in_hand = g.hand.as_ref().filter(|_| !self.ui.touch.get()).map(|p| {
            let game = Rc::clone(&game);
            let back = Rc::clone(&game);
            let cost = p.cost();
            html! {
                <>
                <button class="btn warn rotate-hand"
                    onclick={Callback::from(move |_| { game.borrow_mut().rotate_hand(); })}
                >{"⤾ Rotate [R]"}</button>
                <button class="btn"
                    onclick={Callback::from(move |_| { back.borrow_mut().return_hand(); })}
                >{format!("Put back (+{}g)", cost)}</button>
                </>
            }
        });

        let over_btn = g.over.map(|won| {
            let endless = {
                let game = Rc::clone(&game);
                Callback::from(move |_: MouseEvent| game.borrow_mut().go_endless())
            };
            let game = Rc::clone(&game);
            html! {
                <div class="overlay-row">
                    <span>{match (won, g.held()) {
                        (true, _) if g.endless_offered() => "You win! You can choose All's well that ends well, or face your impending doom.".to_string(),
                        (true, _) => "You win!".to_string(),
                        (false, Some(held)) => format!("{}: held {}:{:02}", crate::game::ENDLESS_NAME, held as u32 / 60, held as u32 % 60),
                        (false, None) => "You lose.".to_string(),
                    }}</span>
                    if g.endless_offered() {
                        <button class="btn accent big"
                            title="Play on: one wave with no end, from every side, that grows till it overwhelms the Bard"
                            onclick={endless}>{format!("∞ {}", crate::game::ENDLESS_NAME)}</button>
                    }
                    <button class="btn warn big"
                        onclick={Callback::from(move |_| {
                            let mut g = game.borrow_mut();
                            let speed = g.speed;
                            *g = new_game(g.profile.clone());
                            g.speed = speed;
                        })}
                    >{if g.endless_offered() { "All's well that ends well · play again" } else { "Play again" }}</button>
                </div>
            }
        });

        let next = if g.phase == Phase::Build { g.wave + 1 } else { g.wave };
        let wave_creeps = crate::waves::summary(next).into_iter().map(|(kind, n)| {
            let best: Vec<String> = creep::best_against(kind)
                .into_iter()
                .filter(|(f, _)| g.profile.has_tower(*f))
                .map(|(f, m)| format!("{} x{m:.1}", f.name()))
                .collect();
            html! {
                <span class="creep" title={format!("{}. Damage from new towers, best first: {}", kind.colour_name(), best.join(", "))}>
                    <i>{pest_icon(kind)}</i>
                    {format!("{} {}", n, kind.name())}
                </span>
            }
        });
        let elites = crate::waves::elites(next);
        let flyers = crate::waves::flyers(next);
        let level = g.profile.level();
        let news = g.profile.unseen();
        let (from, to) = (xp_for_level(level), xp_for_level(level + 1));
        let level_pct = (g.profile.xp - from) * 100 / (to - from);
        let book = self.ui.grimoire.get().map(|chapter| grimoire_view(&g, chapter, &self.ui, finger));
        let research = self.ui.research.get().then(|| {
            let close = Rc::clone(&self.ui);
            let ui = Rc::clone(&self.ui);
            let game = Rc::clone(&game);
            let asking = self.ui.confirm_reset.get();
            let pick = {
                let game = Rc::clone(&game);
                let ui = Rc::clone(&self.ui);
                Callback::from(move |up| {
                    // A finger's first tap only asks what it is.
                    if ui.touch.get() && ui.picked.get() != Some(up) {
                        ui.picked.set(Some(up));
                        return;
                    }
                    ui.picked.set(None);
                    if game.borrow_mut().start_upgrade(up) {
                        ui.confirm_reset.set(false);
                        ui.research.set(false);
                    }
                })
            };
            html! {
                <div class="research">
                    <div class="row">
                        <b>{format!("Research: level {} ({} / {} xp)", level, g.profile.xp, to)}</b>
                        <small>{"Kills earn xp, plus mastery for each tower type that helped. Game paused."}</small>
                        <button class="btn"
                            onclick={Callback::from(move |_| {
                                if ui.confirm_reset.replace(false) {
                                    save_profile(&Profile::default());
                                    *game.borrow_mut() = new_game(Profile::default());
                                } else {
                                    ui.confirm_reset.set(true);
                                }
                            })}
                        >{if asking { "Erase all progress and restart?" } else { "Reset progress" }}</button>
                        <button class="btn accent"
                            onclick={Callback::from(move |_| {
                                close.confirm_reset.set(false);
                                close.research.set(false);
                            })}
                        >{"Close"}</button>
                    </div>
                    <div class="howto">{"Click an upgrade to take it on a brush, then click every tower that should get it. For one tower, click it on the board: its menu has the same upgrades."}</div>
                    {research_view(&g, &pick, &self.ui)}
                </div>
            }
        });
        let mut offer_boosts: Vec<_> = g.offer.boosts.iter().flatten().copied().collect();
        offer_boosts.sort();
        offer_boosts.dedup();

        let step = (self.ui.started.get() && self.ui.story.get().is_none() && self.ui.lessons.get() == Lessons::On && g.over.is_none())
            .then(|| tutorial::step(&g));

        // Tooltip for the tower and markers under the mouse, kept inside the board.
        let board_tip = g.ghost
            .filter(|_| !finger || !g.armed() && g.hand.is_none())
            .filter(|_| step != Some(tutorial::Step::Place) || !g.ghost_valid())
            .filter(|c| g.over.is_none() && g.selected_tower.and_then(|i| g.towers[i].as_ref()).map(|t| t.cell) != Some(*c)).and_then(|(x, y)| {
            let boosts = g.boosts_at(x, y);
            let slot = g.grid.get(x, y).and_then(|c| c.tower);
            let tower = slot.and_then(|i| g.towers[i].as_ref()).map(|t| {
                let stats = g.tower_stats(t);
                // Short while brushing, so the towers next to it stay in view.
                if let Some(up) = g.pending_upgrade {
                    return match g.upgrade_fit(t, up) {
                        Ok(()) => html! { <div class="tip-go">{"Click to give this tower the upgrade"}</div> },
                        Err(why) => html! { <div class="tip-no">{why}</div> },
                    };
                }
                let level = match t.tiers {
                    [0, 0] => String::new(),
                    [red, blue] => format!(" · Power {red} / Reach {blue}"),
                };
                html! {
                    <div class="with-picture">
                        {tower_picture(t.family)}
                        <div>
                        <b style={format!("color:{}", t.family.ink(t.shade().1))}>
                            {format!("{} tower{}", t.family.name(), level)}
                        </b>
                        <small>{format!(" · {} shade", t.shade().0)}</small>
                        <br />{tower_def(t.family).desc}
                        <br /><small>{format!("dmg {:.1} | {:.1}/s | range {:.1} | flying pests: {}", stats.hit.dmg, stats.rate, stats.range, grimoire::against_flying(t.family))}</small>
                        {tower_extras(&g, t)}
                        {matchups(t.shade().1, next)}
                        </div>
                    </div>
                }
            });
            let bomb = g.bombs.iter().find(|b| b.cell == (x, y)).map(|b| {
                let left = (b.explode_at - g.time).max(0.0);
                html! {
                    <div>
                        <b style="color:#ff5252">{format!("Bomb: {:.1}s", left)}</b>
                        <br /><small>{"Will clear this block and any tower on it"}</small>
                    </div>
                }
            });
            let stand = g.crescendos.iter().find(|c| c.cell == (x, y)).map(|c| html! {
                <div>
                    <b style="color:#ffd54f">{"The Crescendo"}</b>
                    <br /><small>{format!("Strikes only bosses, for {:.0}% of their full health. Next in {:.1}s. {}", crescendo::SHARE * 100.0, c.cd, if g.endless.is_some() { "It stays to the end." } else { "Gone when the wave ends." })}</small>
                </div>
            });
            let bard = ((x, y) == g.grid.bard && !g.pending_walk && !self.ui.menu.get()).then(|| {
                let hp = g.flame_hp.max(0);
                html! {
                    <>
                    <div class="bard">
                        <img src={if g.bard_moving() { "art/bard-walking.webp" } else { "art/bard-standing.webp" }} alt="" height="150"
                            style={format!("filter:drop-shadow(0 0 7px {})", g.tune.now.ink(g.tune.now.color()))} />
                        <div>
                            <b>{"The Bard"}</b>
                            <br />{format!("Health {hp} of {BARD_MAX_HP}")}
                            <i class="bar"><i style={format!("width:{}%", hp * 100 / BARD_MAX_HP)}></i></i>
                            {format!("Mood: {}", g.bard_mood())}
                            <br />{match (g.bard_moving(), g.goal) {
                                (true, _) => "Status: Moving",
                                (_, Some(_)) => "Status: Will walk in the next wave",
                                _ => "Status: Standing",
                            }}
                            <br />{format!("Colour: {}, then {}", g.tune.now.name(), g.tune.next.name())}
                            <br /><small>{"Click for a song, or to choose where it walks"}</small>
                        </div>
                    </div>
                    <div class="last-words">{words(g.speech.0)}</div>
                    </>
                }
            });
            if boosts.is_empty() && tower.is_none() && stand.is_none() && bomb.is_none() && bard.is_none() {
                return None;
            }
            let pct = |n: usize, of: usize| n as f32 * 100.0 / of as f32;
            let (x, y) = (x.saturating_sub(seen().0), y.saturating_sub(seen().0));
            let h = if x < seen().1 / 2 {
                format!("left:{}%", pct(x + 1, seen().1))
            } else {
                format!("right:{}%", pct(seen().1 - x, seen().1))
            };
            let v = if y < seen().1 / 2 {
                format!("top:{}%", pct(y + 1, seen().1))
            } else {
                format!("bottom:{}%", pct(seen().1 - y, seen().1))
            };
            Some(html! { <div class="tip show" style={format!("{h};{v}")}>
                {bard.unwrap_or_default()}
                {bomb.unwrap_or_default()}
                {stand.unwrap_or_default()}
                {tower.unwrap_or_default()}
                {boost_tip(&boosts)}
            </div> })
        });

        // The bubble gives way to the mouse, so the cells under it stay usable.
        // Hovering the Bard shows its last words in the tooltip instead.
        let under = |(x, y): (usize, usize)| {
            let (bx, by) = g.grid.bard;
            (x, y) == (bx, by) || (y + 6 >= by && y < by && x.abs_diff(bx) <= 7)
        };
        let bubble_at = format!("left:{}%;bottom:{}%",
            ((g.grid.bard.0 - seen().0) as f32 + 0.5) * 100.0 / seen().1 as f32,
            (seen().1 as f32 - (g.grid.bard.1 - seen().0) as f32 + 1.4) * 100.0 / seen().1 as f32);
        let bubble = g.bubble().filter(|_| !g.pending_walk && !self.ui.menu.get() && tower_menu.is_none()).filter(|_| g.over.is_some() || !g.ghost.is_some_and(under));

        // Says what the board is waiting for. It moves out of the way of the mouse.
        // In reach of the thumb, whatever part of the page is in sight.
        let act = |f: fn(&mut Game)| {
            let game = Rc::clone(&game);
            Callback::from(move |_: MouseEvent| f(&mut game.borrow_mut()))
        };
        let thumb_bar = (finger && g.over.is_none() && (g.armed() || g.hand.is_some())).then(|| match g.mode_text() {
            Some(t) => html! {
                <div class="thumb">
                    <b>{t.replace("click", "tap")}</b>
                    <button class="btn" onclick={act(Game::cancel_modes)}>{if g.pending_upgrade.is_some() || g.pending_sell { "✓ Done" } else { "✕ Cancel" }}</button>
                    if g.pending_sell && g.crescendo_barred().is_none() {
                        <button class="btn accent" onclick={act(Game::toggle_pending_crescendo)}>{crescendo_icon()}{" Crescendo"}</button>
                    }
                </div>
            },
            None => html! {
                <div class="thumb">
                    <button class="btn warn rotate-hand" onclick={act(touch::turn)}>{"⤾ Turn"}</button>
                    <button class="btn accent go" disabled={!g.ghost_valid()} onclick={act(touch::place)}>
                        {if g.ghost_valid() { "✓ Place" } else { "Doesn't fit here" }}
                    </button>
                    <button class="btn" onclick={act(Game::return_hand)}>{"✕ Put back"}</button>
                </div>
            },
        });
        let info = self.ui.info.borrow().clone().filter(|_| finger).map(|t| html! {
            <div class={classes!("info", thumb_bar.is_some().then_some("over-bar"))} role="status">{t}<small>{" ✕"}</small></div>
        });
        let mode = g.mode_text().filter(|_| !finger).map(|t| {
            let low = g.ghost.map(|(_, y)| y < 4).unwrap_or(false);
            html! {
                <div class={if low { "mode low" } else { "mode" }}>
                    <b>{t}</b><small>{if g.pending_upgrade.is_some() || g.pending_sell { " · Esc ends" } else { " · Esc cancels" }}</small>
                </div>
            }
        });
        let cursor = match g.ghost {
            Some(c) if c == g.grid.bard => "cursor:pointer",
            Some((x, y)) if g.armed() && g.is_target(x, y) => "cursor:copy",
            _ if g.armed() => "cursor:crosshair",
            _ => "",
        };
        let cancel_upgrade = g.pending_upgrade.and_then(|_| g.mode_text()).map(|t| {
            let game = Rc::clone(&game);
            html! {
                <div class="box pending">
                    <span>{t}</span>
                    <button class="btn"
                        onclick={Callback::from(move |_| game.borrow_mut().cancel_modes())}
                    >{"Cancel [Esc]"}</button>
                </div>
            }
        });

        let walk_box = g.pending_walk.then(|| {
            let (stay, cancel) = (Rc::clone(&game), Rc::clone(&game));
            let (back, menu) = (Rc::clone(&game), Rc::clone(&self.ui));
            html! {
                <div class="box pending">
                    <span>{format!("Up to {WALK_STEPS} steps. Striding over one block is one step. Creeps will follow it.")}</span>
                    <button class="btn" onclick={Callback::from(move |_| {
                        let mut g = stay.borrow_mut();
                        g.goal = None;
                        g.cancel_modes();
                    })}>{"Stay here"}</button>
                    <button class="btn" onclick={Callback::from(move |_| {
                        back.borrow_mut().cancel_modes();
                        menu.menu.set(true);
                    })}>{"‹ Back"}</button>
                    <button class="btn" onclick={Callback::from(move |_| cancel.borrow_mut().cancel_modes())}>{"Cancel [Esc]"}</button>
                </div>
            }
        });
        // Nothing waits for this: building on or starting the wave drops it.
        let walk_set = (self.ui.walk_set.get() && g.goal.is_some() && g.phase == Phase::Build
            && !g.armed() && !self.ui.menu.get()).then(|| {
            let (sing, done) = (Rc::clone(&self.ui), Rc::clone(&self.ui));
            let road = g.bard_troubled();
            html! {
                <div class="mode walk-set">
                    <span>{if g.goal_is_sealed() {
                        "The Bard will walk there. No creep can reach it, so they will attack the shapes."
                    } else {
                        "The Bard will walk there."
                    }}</span>
                    <button class="btn" onclick={Callback::from(move |_| {
                        sing.walk_set.set(false);
                        sing.open_song(road);
                    })}>{"♪ Hear a song"}</button>
                    <button class="btn" onclick={Callback::from(move |_| done.walk_set.set(false))}>{"Done"}</button>
                </div>
            }
        });
        // Always both choices, in the same place, whatever the Bard is doing.
        let menu = self.ui.menu.get().then(|| {
            let (sing, walk, close) = (Rc::clone(&self.ui), Rc::clone(&self.ui), Rc::clone(&self.ui));
            let (game, place) = (Rc::clone(&game), Rc::clone(&game));
            let placed = Rc::clone(&self.ui);
            let road = g.bard_troubled();
            let barred = g.walk_barred();
            let (bx, by) = (g.grid.bard.0 - seen().0, g.grid.bard.1 - seen().0);
            // Over or under the Bard, wherever there is more room.
            let up = if by * 2 >= seen().1 { seen().1 as f32 - by as f32 + 0.6 } else { by as f32 + 1.6 };
            let style = format!("left:{}%;{}:{}%",
                ((bx as f32 + 0.5) * 100.0 / seen().1 as f32).clamp(34.0, 66.0),
                if by * 2 >= seen().1 { "bottom" } else { "top" },
                up * 100.0 / seen().1 as f32);
            html! {
                <div class="bard-menu" role="menu" aria-label="The Bard" {style}>
                    <b>{"What wouldst thou of me?"}</b>
                    // A piece with an empty corner can lie around the Bard.
                    {for g.hand_fits(bx, by).then(|| html! {
                        <button class="btn" role="menuitem" onclick={Callback::from(move |_| {
                            placed.menu.set(false);
                            place.borrow_mut().place_hand(bx, by);
                        })}>{"▦ Place the shape here"}<small>{"around the Bard"}</small></button>
                    })}
                    <button class="btn" role="menuitem" onclick={Callback::from(move |_| {
                        sing.menu.set(false);
                        sing.open_song(road);
                    })}>
                        {"♪ Hear a song"}
                        <small>{if road { "the walking song" } else { "the lute song" }}</small>
                    </button>
                    <button class="btn walk" role="menuitem" disabled={barred.is_some()} onclick={Callback::from(move |_| {
                        walk.menu.set(false);
                        game.borrow_mut().choose_walk();
                    })}>
                        {"👣 Choose where I walk"}
                        <small>{match g.goal {
                            _ if barred.is_some() => "not now",
                            Some(_) => "change the plan for the next wave",
                            None => "during the next wave",
                        }}</small>
                    </button>
                    {for barred.map(|why| html! { <small class="why">{why}</small> })}
                    <button class="btn" role="menuitem" onclick={Callback::from(move |_| close.menu.set(false))}>{"Close [Esc]"}</button>
                </div>
            }
        });
        let sound_box = self.ui.sound_box.get().then(|| {
            let on = self.ui.sound.get();
            let (toggle, slide, sample) = (Rc::clone(&self.ui), Rc::clone(&self.ui), Rc::clone(&self.ui));
            let music = Rc::clone(&self.ui);
            html! {
                <div class="sound-box">
                    <button class={classes!("btn", (!on).then_some("accent"))}
                        onclick={Callback::from(move |_| toggle.set_sound(!on))}>
                        {if on { "🔇 Mute all [M]" } else { "🔊 Turn sound on [M]" }}
                    </button>
                    <label>
                        {"Music"}
                        <input type="range" min="0" max="100" step="5" disabled={!on}
                            value={((self.ui.music.get() * 100.0).round() as i32).to_string()}
                            oninput={Callback::from(move |e: InputEvent| {
                                let slider: HtmlInputElement = e.target_unchecked_into();
                                music.set_music(slider.value_as_number() as f32 / 100.0);
                            })} />
                    </label>
                    <label>
                        {"Effects"}
                        <input type="range" min="0" max="100" step="5" disabled={!on}
                            value={((self.ui.effects.get() * 100.0).round() as i32).to_string()}
                            oninput={Callback::from(move |e: InputEvent| {
                                let slider: HtmlInputElement = e.target_unchecked_into();
                                slide.set_effects(slider.value_as_number() as f32 / 100.0);
                            })}
                            // Let go: hear how loud that is.
                            onchange={Callback::from(move |_| sample.audio.play(&[Sound::TowerBuild]))} />
                    </label>
                </div>
            }
        });
        let on_speed = {
            let game = Rc::clone(&game);
            Callback::from(move |e: Event| {
                let list: HtmlSelectElement = e.target_unchecked_into();
                if let Some(&s) = SPEEDS.get(list.selected_index() as usize) {
                    game.borrow_mut().speed = s;
                }
                // Give the keys back to the game.
                let _ = list.blur();
            })
        };

        let performance = self.ui.bard.get().then(|| {
            let (close, back) = (Rc::clone(&self.ui), Rc::clone(&self.ui));
            let (again, walk) = (Rc::clone(&self.ui), Rc::clone(&self.ui));
            let walker = Rc::clone(&game);
            let (playing, ended) = (Rc::clone(&self.ui), Rc::clone(&self.ui));
            let sound = self.ui.sound.get();
            let (song, still) = if self.ui.road.get() {
                ("art/bard-road", "art/bard-walking.webp")
            } else {
                ("art/bard-song", "art/bard-standing.webp")
            };
            // Playing right in the click is what browsers want to see.
            let play = {
                let (ui, video) = (Rc::clone(&self.ui), self.video.clone());
                Callback::from(move |_: MouseEvent| {
                    ui.set_sound(true);
                    if let Some(v) = video.cast::<HtmlVideoElement>() {
                        v.set_current_time(0.0);
                        let _ = v.play();
                    }
                })
            };
            let mute = {
                let (ui, video) = (Rc::clone(&self.ui), self.video.clone());
                Callback::from(move |_: MouseEvent| {
                    ui.set_sound(false);
                    ui.song.set(Song::Waiting);
                    if let Some(v) = video.cast::<HtmlVideoElement>() {
                        v.set_autoplay(false);
                        v.load(); // stop, and show the still picture again
                    }
                })
            };
            html! {
                <div class="stage" onclick={Callback::from(move |_| back.bard.set(false))}>
                    <div class="performance" onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}>
                        <video ref={self.video.clone()} width="480" height="480" poster={still}
                            autoplay={sound} playsinline=true
                            onplaying={Callback::from(move |_| playing.song.set(Song::Playing))}
                            onended={Callback::from(move |_| ended.song.set(Song::Ended))}>
                            <source src={format!("{song}.webm")} type="video/webm" />
                            <source src={format!("{song}.mp4")} type="video/mp4" />
                        </video>
                        <div class="row">
                            <b>{"The Bard"}</b>
                            <small>{if sound { "Game paused" } else { "Sound is off" }}</small>
                            {match (sound, self.ui.song.get()) {
                                (false, _) => html! { <button class="btn accent" onclick={play}>{"🔊 Unmute and play"}</button> },
                                (_, Song::Waiting) => html! { <button class="btn accent" onclick={play}>{"▶ Play"}</button> },
                                (_, Song::Playing) => html! { <button class="btn" onclick={mute}>{"🔇 Mute"}</button> },
                                (_, Song::Ended) => html! { <button class="btn accent" onclick={play}>{"↻ Replay"}</button> },
                            }}
                        </div>
                        {for g.walk_barred().map(|why| html! { <small class="why">{why}</small> })}
                        // On to the other choice, back to both, or back to the game.
                        <div class="row">
                            <button class="btn" onclick={Callback::from(move |_| {
                                again.bard.set(false);
                                again.menu.set(true);
                            })}>{"‹ Back"}</button>
                            <button class="btn" disabled={g.walk_barred().is_some()}
                                onclick={Callback::from(move |_| {
                                    walk.bard.set(false);
                                    walker.borrow_mut().choose_walk();
                                })}>{"👣 Choose where I walk"}</button>
                            <button class="btn last" onclick={Callback::from(move |_| close.bard.set(false))}>{"Close [Esc]"}</button>
                        </div>
                    </div>
                </div>
            }
        });

        // Asked on every visit: browsers allow sound only after a click.
        let shown_for = self.ui.demo.borrow().is_some().then(|| (now_ms() - self.ui.demo_at.get()) / 1000.0);
        // The shown game, under a cover that takes every click, with the way back to the menu.
        let demo_cover = shown_for.map(|_| {
            let (ui, game) = (Rc::clone(&self.ui), Rc::clone(&game));
            html! {
                <div class="demo-cover" role="dialog" aria-label="A game that plays itself">
                    <div class="demo-bar">
                        <b>{"DEMO"}</b>
                        <span>{"The game plays itself."}</span>
                        <button class="btn accent" onclick={Callback::from(move |_: MouseEvent| {
                            ui.demo.borrow_mut().take();
                            *game.borrow_mut() = new_game(load_profile());
                            ui.idle_at.set(now_ms());
                        })}>{"◀ Back to the menu [Esc]"}</button>
                    </div>
                </div>
            }
        });
        let title = (!self.ui.started.get() && shown_for.is_none_or(|secs| secs < DISSOLVE_SECS)).then(|| {
            let new_player = g.profile.xp == 0;
            let saved = self.ui.saved.borrow().clone();
            let resume = {
                let (ui, game) = (Rc::clone(&self.ui), Rc::clone(&game));
                Callback::from(move |_: MouseEvent| {
                    if let Some(kept) = saved_game() {
                        ui.set_sound(ui.sound.get()); // this click lets the browser play it
                        *game.borrow_mut() = kept;
                        ui.started.set(true);
                    } else {
                        ui.saved.borrow_mut().take();
                    }
                })
            };
            let on = self.ui.sound.get();
            // Every choice stays in sight; only these three leave the screen.
            let go = |f: fn(&Ui, bool)| {
                let ui = Rc::clone(&self.ui);
                Callback::from(move |_: MouseEvent| {
                    ui.set_sound(ui.sound.get()); // this click lets the browser play it
                    f(&ui, new_player);
                })
            };
            let toggle = {
                let ui = Rc::clone(&self.ui);
                Callback::from(move |e: Event| {
                    let input: HtmlInputElement = e.target_unchecked_into();
                    ui.set_sound(input.checked());
                })
            };
            html! {
                <div class={classes!("stage", "title", shown_for.map(|_| "dissolve"))} role="dialog" aria-label="The Bard Dimensional">
                    <div class="performance">
                        <img src="art/bard-standing.webp" alt="The Bard, playing a lute" />
                        <h1>{"The Bard Dimensional"}</h1>
                        <label class="sound-choice">
                            <input type="checkbox" checked={on} onchange={toggle} />
                            {match (on, self.ui.audio.awake()) {
                                (true, true) => "🔊 Sound: the Bard sings for thee",
                                (true, false) => "🔊 Sound: it starts with thy first click",
                                (false, _) => "🔇 Sound: the Bard would sing for thee",
                            }}
                        </label>
                        <label class="sound-choice">
                            <input type="checkbox" checked={self.ui.tips.get()} onchange={Callback::from({
                                let ui = Rc::clone(&self.ui);
                                move |e: Event| {
                                    let input: HtmlInputElement = e.target_unchecked_into();
                                    ui.set_tips(input.checked());
                                }
                            })} />
                            {"💡 Tips: a word of advice when something is new"}
                        </label>
                        <div class="row">
                            <button class="btn" onclick={Callback::from({
                                let ui = Rc::clone(&self.ui);
                                move |_| ui.story.set(Some(0))
                            })}>{"📖 Intro"}</button>
                            <button class="btn" onclick={go(|ui, new_player| ui.begin(true, new_player))}>{"🎓 Tutorial"}</button>
                            <button class="btn" title="The game plays itself. It also begins when nothing is touched here for a while."
                                onclick={Callback::from({
                                    let ui = Rc::clone(&self.ui);
                                    move |_| ui.idle_at.set(f64::NEG_INFINITY)
                                })}>{"👁 Watch a game"}</button>
                            if saved.is_none() {
                                <button class="btn accent" ref={self.choice.clone()}
                                    onclick={go(|ui, new_player| ui.begin(false, new_player))}>{"▶ Play"}</button>
                            }
                        </div>
                        if let Some(standing) = saved {
                            <div class="row saved">
                                <button class="btn accent" ref={self.choice.clone()} onclick={resume}
                                    title="Go on with the game that was kept when the page was left">
                                    {"⏵ Resume saved game"}<br /><small>{standing}</small></button>
                                <button class="btn" onclick={go(|ui, new_player| ui.begin(false, new_player))}
                                    title="The saved game is replaced once the new one is under way">
                                    {"▶ Start new game"}</button>
                            </div>
                        }
                    </div>
                </div>
            }
        });

        let story = self.ui.story.get().map(|n| {
            let page = &story::PAGES[n];
            let last = n + 1 == story::PAGES.len();
            let act = |f: fn(&Ui)| {
                let ui = Rc::clone(&self.ui);
                Callback::from(move |_: MouseEvent| f(&ui))
            };
            let scene = match page.scene {
                Scene::Standing => html! { <img src="art/bard-standing.webp" alt="The Bard, playing a lute" /> },
                Scene::Walking => html! { <img src="art/bard-walking.webp" alt="The Bard, walking on" /> },
                Scene::Pests => html! { for creep::DEFS.iter().map(|d| pest_icon(d.kind)) },
                Scene::Towers => html! { for story::CHORUS.into_iter().map(tower_picture) },
            };
            html! {
                <div class="stage title story" role="dialog" aria-label="The story">
                    <div class="performance">
                        <div class="scene">{scene}</div>
                        <h1>{page.title}</h1>
                        {for page.text.iter().map(|t| html! { <p>{*t}</p> })}
                        <div class="row">
                            <button class="btn" disabled={n == 0} onclick={act(|ui| ui.turn_page(-1))}>{"‹ Back"}</button>
                            <small>{format!("{} of {}", n + 1, story::PAGES.len())}</small>
                            if !last {
                                <button class="btn" onclick={act(Ui::end_story)}>{"Skip [Esc]"}</button>
                            }
                            <button class="btn accent" onclick={act(|ui| ui.turn_page(1))}>
                                {match (last, self.ui.started.get()) {
                                    (false, _) => "Next ›",
                                    (true, true) => "Defend the Bard",
                                    (true, false) => "Done",
                                }}
                            </button>
                        </div>
                    </div>
                </div>
            }
        });

        let lessons = |on: bool| {
            let ui = Rc::clone(&self.ui);
            Callback::from(move |_: MouseEvent| ui.set_lessons(on))
        };
        let offer = (self.ui.started.get() && story.is_none() && self.ui.lessons.get() == Lessons::Offered).then(|| html! {
            <div class="stage title" role="dialog" aria-label="Lessons">
                <div class="performance">
                    <img src="art/bard-standing.webp" alt="The Bard, playing a lute" />
                    <h1>{"Shall I show thee how?"}</h1>
                    <p>{"You learn it while playing the first two waves."}</p>
                    <div class="row">
                        <button class="btn accent" onclick={lessons(true)}>{"🎓 Show me how"}</button>
                        <button class="btn" onclick={lessons(false)}>{"I'll find my own way [Esc]"}</button>
                    </div>
                </div>
            </div>
        });
        let lesson = step.map(|s| {
            let done = s == tutorial::Step::Done;
            html! {
                <div class="box lesson" role="status">
                    <b>{format!("🎓 {}", s.title(&g))}</b>
                    <p>{if finger { s.touch_text() } else { s.text().to_string() }}</p>
                    <button class={classes!("btn", done.then_some("accent"))} onclick={lessons(false)}>
                        {if done { "Play on" } else { "Skip the lessons" }}
                    </button>
                </div>
            }
        });
        let hint = self.ui.news(&g).filter(|_| step.is_none() && self.ui.started.get()).map(|c| {
            let ui = Rc::clone(&self.ui);
            html! {
                <div class="box lesson news" role="status">
                    <b>{format!("{} {}", if matches!(c, Hint::Board(_)) { "🧭" } else { "💡" }, c.title())}</b>
                    <p>{c.text(&g, finger)}</p>
                    <div class="row">
                        <button class="btn" title="The title screen turns them on again" onclick={Callback::from({
                            let ui = Rc::clone(&ui);
                            move |_| ui.set_tips(false)
                        })}>{"No more tips"}</button>
                        <button class="btn accent" onclick={Callback::from(move |_| ui.mark_seen(c))}>{"Got it"}</button>
                    </div>
                </div>
            }
        });
        let glow = step.map(|s| tutorial::squares(&g, s)).unwrap_or_default().into_iter().map(|(x, y)| {
            let pct = |n: usize, of: usize| n as f32 * 100.0 / of as f32;
            html! { <i class="glow" style={format!("left:{}%;top:{}%;width:{}%;height:{}%",
                pct(x.saturating_sub(seen().0), seen().1), pct(y.saturating_sub(seen().0), seen().1), pct(1, seen().1), pct(1, seen().1))}></i> }
        });

        html! {
            <div class={classes!("game", step.map(|s| s.class()), finger.then_some("finger"), (finger && g.hand.is_some()).then_some("holding"))}
                onpointerdown={Callback::from({
                    let ui = Rc::clone(&self.ui);
                    move |e: PointerEvent| {
                        ui.touch.set(e.pointer_type() == "touch");
                        let slot = e.target_dyn_into::<web_sys::Element>().and_then(|t| t.closest(".slot").ok().flatten());
                        if slot.is_none() {
                            ui.picked.set(None);
                        }
                    }
                })}
                // What a mouse learns by hovering, a finger learns by tapping.
                onclick={Callback::from({
                    let ui = Rc::clone(&self.ui);
                    move |e: MouseEvent| {
                        ui.wake_sound();
                        let tip = e.target_dyn_into::<web_sys::Element>()
                            .and_then(|t| t.closest("[title]:not(.plain)").ok().flatten())
                            .and_then(|t| t.get_attribute("title"))
                            .filter(|_| ui.touch.get());
                        *ui.info.borrow_mut() = tip.map(|t| t.replace("click", "tap").replace("Hover", "Tap"));
                    }
                })}>
                {info.unwrap_or_default()}
                {thumb_bar.unwrap_or_default()}
                {demo_cover.unwrap_or_default()}
                {title.unwrap_or_default()}
                {story.unwrap_or_default()}
                {offer.unwrap_or_default()}
                {performance.unwrap_or_default()}
                <div class="hud">
                    <span class="flame" title="The Bard's health">{format!("♥ {}", g.flame_hp)}</span>
                    <span class="gold" title="Gold, from kills and cleared waves">{format!("⛏ {}", g.gold)}</span>
                    <span class="wave" title={if g.endless.is_some() { "The endless wave, and how long it has been held" } else { "The wave, of the 20 to hold" }}>{match g.held() {
                        Some(held) => format!("🌊 ∞ {}:{:02}", held as u32 / 60, held as u32 % 60),
                        None => format!("🌊 {}/{}", g.wave.max(1), crate::waves::WIN_WAVE),
                    }}</span>
                    <span title="Pests killed in this game">{format!("💀 {}", g.kills)}</span>
                    <span class="tune" title={format!(
                        "The Bard is {now}: {now} towers get +25% damage and fire rate. {next} is next. The colour only moves on during waves.",
                        now = g.tune.now.name(), next = g.tune.next.name()
                    )}>
                        {"♪ "}{shape_icon(g.tune.now, g.tune.now.color(), 22)}
                        <small>{" → "}</small>{shape_icon(g.tune.next, g.tune.next.color(), 15)}
                        <small>{format!(" {}s", g.tune.left.ceil())}</small>
                    </span>
                    <span>{if g.phase == Phase::Build { "BUILD" } else { "COMBAT" }}</span>
                    <button class="btn accent" disabled={g.phase != Phase::Build || g.over.is_some()}
                        data-tip={if g.phase != Phase::Build {
                            "The pests are on the board. The next wave waits until they are gone."
                        } else if g.wave_view() != g.grid.view {
                            "You turned the board to look. This turns it back to the side the wave is fought on."
                        } else {
                            "Send in the next wave [Space]. There is no hurry: build first."
                        }}
                        onclick={Callback::from({
                            let (game, ui) = (Rc::clone(&game), Rc::clone(&self.ui));
                            move |_| {
                                ui.close_research();
                                game.borrow_mut().next_wave();
                            }
                        })}
                    >{if g.phase == Phase::Build && g.wave_view() != g.grid.view {
                        format!("⟲ Back to {}", g.wave_view().name())
                    } else {
                        "▶ Next wave".to_string()
                    }}</button>
                    <button class="btn" disabled={g.gold < 40 || g.flame_hp >= BARD_MAX_HP}
                        data-tip={if g.flame_hp >= BARD_MAX_HP {
                            "Heal the Bard: 5 health for 40 gold. It is in full health now."
                        } else if g.gold < 40 {
                            "Heal the Bard: 5 health for 40 gold. You have too little gold."
                        } else {
                            "Heal the Bard: 5 health for 40 gold."
                        }}
                        onclick={Callback::from({
                            let game = Rc::clone(&game);
                            move |_| { game.borrow_mut().repair_flame(); }
                        })}
                    >{"♥ +5 (40g)"}</button>
                    <button class={if self.ui.more.get() { "btn plain burger sel" } else { "btn plain burger" }}
                        aria-label="More: speed, sound, the view, the Grimoire and Research" aria-expanded={self.ui.more.get().to_string()}
                        onclick={Callback::from({
                            let ui = Rc::clone(&self.ui);
                            move |_| ui.more.set(!ui.more.get())
                        })}>{"☰"}</button>
                    <span class={if self.ui.more.get() { "more open" } else { "more" }}>
                    <select class="btn speed plain" title="How fast waves run: creeps, towers and all" onchange={on_speed}>
                        {for SPEEDS.iter().map(|&s| html! {
                            <option selected={s == g.speed}>{format!("{s}x")}</option>
                        })}
                    </select>
                    <span class="sound">
                        <button class="btn plain" data-tip="Sound: music and effects [M mutes]" aria-label="Sound" aria-expanded={self.ui.sound_box.get().to_string()}
                            onclick={Callback::from({
                                let ui = Rc::clone(&self.ui);
                                move |_| ui.sound_box.set(!ui.sound_box.get())
                            })}>{if self.ui.sound.get() { "🔊" } else { "🔇" }}</button>
                        {sound_box.unwrap_or_default()}
                    </span>
                    <span class="level" title="Player level, kept between games">
                        {format!("Lv {}", level)}
                        <i class="bar"><i style={format!("width:{level_pct}%")}></i></i>
                    </span>
                    if full_screen.is_some() {
                        <button class="btn plain end" aria-label="Full screen"
                            data-tip={if full_screen == Some(true) { "Leave full screen [Esc]" } else { "Full screen: the game takes the whole screen, without the browser's bars." }}
                            onclick={Callback::from(|_| {
                                let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
                                if doc.fullscreen_element().is_some() {
                                    doc.exit_fullscreen();
                                } else if let Some(page) = doc.document_element() {
                                    let _ = page.request_fullscreen();
                                }
                            })}>{if full_screen == Some(true) { "⤡" } else { "⛶" }}</button>
                    }
                    <button class="btn plain end" aria-label="Flat or isometric board"
                        data-tip={if self.ui.iso.get() {
                            "Back to the flat board, seen from straight above."
                        } else {
                            "See the board from above and to one side, with towers, pests and the Bard standing on it. The game is the same."
                        }}
                        onclick={Callback::from({
                            let ui = Rc::clone(&self.ui);
                            move |_| ui.iso.set(!ui.iso.get())
                        })}>{if self.ui.iso.get() { "2D" } else { "2.5D" }}</button>
                    <button class="btn plain end" data-tip="The Grimoire [G]: the book of the Bard, the pests you have met, towers, markers, cards and the board" aria-label="The Grimoire"
                        onclick={Callback::from({
                            let ui = Rc::clone(&self.ui);
                            move |_| {
                                ui.close_research();
                                ui.grimoire.set(if ui.grimoire.get().is_some() { None } else { Some(Chapter::Bard) });
                            }
                        })}>{"📖"}</button>
                    <button class={if news > 0 { "btn research-btn news end" } else { "btn research-btn end" }}
                        data-tip={(news == 0).then_some("Research: lasting upgrades that stay with you from game to game")}
                        onclick={Callback::from({
                            let ui = Rc::clone(&self.ui);
                            let game = Rc::clone(&game);
                            move |_| {
                                let open = !ui.research.get();
                                ui.grimoire.set(None);
                                ui.research.set(open);
                                let mut g = game.borrow_mut();
                                if open && g.profile.unseen() > 0 {
                                    g.profile.mark_seen();
                                    g.profile_dirty = true;
                                }
                            }
                        })}
                    >
                        {"🔬 Research"}
                        if news > 0 {
                            <div class="tip">{if news == 1 {
                                "1 new research item available".to_string()
                            } else {
                                format!("{news} new research items available")
                            }}</div>
                        }
                    </button>
                    </span>
                </div>
                {research.unwrap_or_default()}
                {book.unwrap_or_default()}
                <div class="main">
                <div class={classes!("board", self.ui.iso.get().then(|| {
                    // A menu opens on the side of the board where its owner is not.
                    let owner = if self.ui.menu.get() { Some(g.grid.bard) } else { g.selected_tower.and_then(|i| g.towers[i].as_ref()).map(|t| t.cell) };
                    if owner.is_some_and(|c| iso::shown_at(c).0 <= 0.5) { "iso-on menu-right" } else { "iso-on menu-left" }
                }))}>
                <canvas
                    ref={self.canvas.clone()}
                    class={(g.over == Some(false)).then_some("faded")}
                    style={cursor}
                    width={format!("{}", CANVAS_PX as i32)}
                    height={format!("{}", CANVAS_PX as i32)}
                    onmousedown={on_mouse_down}
                    onmousemove={on_mouse_move}
                    onmouseleave={on_mouse_leave}
                    onpointerdown={on_finger_down}
                    onpointermove={on_finger_move}
                    onpointerup={on_finger_up}
                    onpointercancel={on_finger_lost}
                    oncontextmenu={on_ctx}
                ></canvas>
                if self.ui.iso.get() {
                    <canvas class="iso" ref={self.iso_canvas.clone()} width={iso::WIDTH.to_string()} height={iso::HEIGHT.to_string()}
                        onmousedown={iso_events.0} onmousemove={iso_events.1} onmouseleave={iso_events.2} oncontextmenu={iso_events.3}
                        onpointerdown={iso_events.4} onpointermove={iso_events.5} onpointerup={iso_events.6} onpointercancel={iso_events.7}
                        onwheel={iso_wheel}
                        aria-label="The board drawn as an isometric view, a trial"></canvas>
                    {iso_pad.unwrap_or_default()}
                }
                {for glow}
                {mode.unwrap_or_default()}
                {walk_set.unwrap_or_default()}
                {menu.unwrap_or_default()}
                {tower_menu.unwrap_or_default()}
                {for bubble.map(|l| html! { <div class="bubble" style={bubble_at.clone()}>{words(l)}</div> })}
                {board_tip.unwrap_or_default()}
                <div class="notices">{for g.notices.iter().map(|n| html! { <div>{&n.0}</div> })}</div>
                {over_btn.unwrap_or_default()}
                </div>
                <div class={format!("side tab-{}", self.ui.tab.get())}>
                    {lesson.unwrap_or_default()}
                    {hint.unwrap_or_default()}
                    <div class="box">
                        <b>{if g.endless.is_some() { crate::game::ENDLESS_NAME.to_string() } else { format!("{} {}", if g.phase == Phase::Build { "Next: wave" } else { "Wave" }, next) }}</b>
                        <small>{format!(" · hp x{:.1}, speed x{:.2}",
                            crate::waves::wave_hp_mult(next), crate::waves::wave_speed_mult(next))}</small>
                        if crate::waves::view(next) == View::Side {
                            <b class="sideways">{" · from the side"}</b>
                        }
                        if crate::grid::globe() {
                            <small>{match crate::waves::ships(next) { 1 => " · 1 ship".to_string(), n => format!(" · {n} ships") }}</small>
                        }
                        <div class="creeps">
                            if g.endless.is_some() {
                                <span>{match g.held() {
                                    Some(held) => format!("Ships ferry pests in, {} at a time, {} or more to a ship, now from here, now from there. Queens and flying pests ride with them. The ships come sooner, faster and fuller, and the pests tougher. {} of {} ships are out.",
                                        crate::game::Ferry::group(held), crate::game::Ferry::load(held), g.ferries.iter().filter(|f| f.leg != crate::game::Leg::Home).count(), g.ferries.len()),
                                    None => String::new(),
                                }}</span>
                            } else {
                                {for wave_creeps}
                            }
                            if flyers > 0 && g.endless.is_none() {
                                <span class="elite" title="They fly straight at the Bard, over every shape. Once hit, one hops on, slower, and any tower reaches it. Towers of two colours on one do half as much damage again.">{format!("{flyers} flying {}: White, Yellow or Purple brings one down to a hop; two colours on one +50%", crate::waves::FLYER.name())}</span>
                            }
                            if elites > 0 && g.endless.is_none() {
                                <span class="elite">{format!("{elites} elite (x{} hp, x2 gold)", crate::waves::ELITE_HP)}</span>
                            }
                        </div>
                    </div>
                    <div class="tabs" role="tablist">
                        {for ["Piece", "Towers", "Tools", "Cards", "Markers"].into_iter().enumerate().map(|(i, name)| html! {
                            <button class={if self.ui.tab.get() == i as u8 { "btn sel" } else { "btn" }} role="tab"
                                aria-selected={(self.ui.tab.get() == i as u8).to_string()}
                                onclick={Callback::from({
                                    let ui = Rc::clone(&self.ui);
                                    move |_| ui.tab.set(i as u8)
                                })}>{name}</button>
                        })}
                    </div>
                    <div class="tab t0">
                    <div class="box offer">
                        <div class="preview">{piece_preview(&g.offer)}</div>
                        <div class="offer-info">
                            <b>{format!("Offer: {}g", g.offer.cost())}</b>
                            <div class="actions">
                        <button class="btn accent" disabled={g.gold < g.offer.cost() || g.hand.is_some()}
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| { game.borrow_mut().buy_offer(); }
                            })}
                        >{"Buy piece"}</button>
                        <button class="btn" disabled={g.gold < 6}
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| { game.borrow_mut().reroll_offer(); }
                            })}
                        >{"⟳ reroll (6g)"}</button>
                            </div>
                            {for offer_boosts.iter().map(|b| html! {
                                <small style={format!("color:{}", b.color())}>
                                    {boost_mark(*b, b.color())}{format!(" = {}", b.name())}
                                </small>
                            })}
                        </div>
                        <button class={if g.phase == Phase::Build && g.wave_view() != g.grid.view { "btn turn news" } else { "btn turn" }}
                            disabled={g.phase != Phase::Build || g.over.is_some()}
                            title={format!("The {} view. Every piece has a depth, so turning the board moves it. Green shows where the piece you hold would go. Turn between waves only.", g.grid.view.other().name())}
                            onclick={Callback::from({
                                let game = Rc::clone(&game);
                                move |_| { game.borrow_mut().turn(); }
                            })}
                        >
                            {other_view_map(&g)}
                            <small>{format!("⟲ {} [T]", g.grid.view.other().name())}</small>
                        </button>
                    </div>
                    {for piece_in_hand.map(|p| html! {
                        <div class="box actions"><span>{"Holding piece"}</span>{p}</div>
                    })}
                    </div>
                    <div class="tab t1">
                    <section class="group shop"><h4>{"Towers for sale"}</h4><div class="grid2">{tower_buttons}</div></section>
                    </div>
                    {walk_box.unwrap_or_default()}
                    {cancel_upgrade.unwrap_or_default()}
                    <div class="tab t2">
                    <section class="group"><h4>{"Clear a square"}</h4>{bomb_button}</section>
                    <section class="group"><h4>{"Raise gold"}</h4>{sell_button}</section>
                    <section class="group"><h4>{if g.endless.is_some() { format!("Last stand · up to {}, to the end", crescendo::ENDLESS_STANDS) } else { "Last stand · until the wave ends".to_string() }}</h4>{crescendo_button}</section>
                    </div>
                    <div class="tab t3">
                    {cards_all}
                    {cards_tower}
                    {cards_bard}
                    <small class="none">{"Cards you hold for a while show here."}</small>
                    </div>
                    <div class="tab t4">
                    <details class="box legend" open=true>
                        <summary>{if finger { "Markers (tap one for details)" } else { "Markers (hover one for details)" }}</summary>
                        <div class="grid2">
                            {for ALL_BOOSTS.iter().map(|&b| html! {
                                <span title={b.hint()}>{boost_chip(b)}{b.desc()}</span>
                            })}
                        </div>
                    </details>
                    </div>
                    <div class="hint">{"[R] rotate · [T] turn board · [Esc] cancel / put back · [Space] wave · [B] brush · [S] sell · [1] [2] upgrade tower"}</div>
                </div>
                </div>
                {footer()}
            </div>
        }
    }
}

impl App {
    fn schedule(&self) {
        if let Some(cb) = self.raf.borrow().as_ref() {
            let func = cb.as_ref().unchecked_ref::<js_sys::Function>();
            web_sys::window().unwrap().request_animation_frame(func).unwrap();
        }
    }
}
