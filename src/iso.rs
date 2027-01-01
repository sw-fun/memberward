//! A trial: the same game drawn as an isometric board, with sprites that
//! Bloodshot rendered (iso/sprites.blood, scripts/iso-sprites.py). Clicks on
//! it are turned into the flat board's own, so both play the same game.
//! Shown from the start, unless the page's address has `?2d`; the 2D button shows the flat picture.

use crate::creep::Kind;
use crate::game::{Game, Phase, BLAST_SECS};
use crate::path;
use crate::render;
use crate::grid::{globe, grid_h, grid_w, spawns, CELL_PX, FIELD};
use crate::tower::{Family, Path};

use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

pub const SHEET: &str = "art/iso/sprites.png";
/// The canvas.
pub const WIDTH: f32 = 1040.0;
pub const HEIGHT: f32 = 1040.0;

// The sheet, as scripts/iso-sprites.py packs it.
const CELL: (f32, f32) = (144.0, 256.0);
const ANCHOR: (f32, f32) = (72.0, 192.0);
const COLS: usize = 16;
/// A square's width in the sheet, and a unit of height.
const SHEET_TILE: f32 = 128.0;
const SHEET_UP: f32 = 78.384;

/// A square's width on the canvas; it is half as high.
const TILE: f32 = 48.0;
const SCALE: f32 = TILE / SHEET_TILE;
/// Where the board's far corner is.
const ORIGIN: (f32, f32) = (WIDTH / 2.0, 290.0);
/// How high a shape stands, in squares.
const BLOCK: f32 = 0.5;
/// How thick the ground is at its rim.
const RIM: f32 = 0.2;

thread_local! {
    /// Squares with a shape on them, as last drawn: a click on a shape's top means that square.
    static RAISED: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How much of the board is in sight: the zoom, and the point of the whole
/// picture (as drawn at zoom 1) that is in the middle of the canvas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    pub zoom: f32,
    pub at: (f32, f32),
    /// Where the eye is going on its way round the board's upright axis: eighths of a
    /// turn, 0 to 7. These are the stops; the models are rendered from each of them.
    pub turn: u8,
    /// Where the eye is now, in radians. It glides to its stop.
    pub angle: f32,
}

/// An eighth of a turn.
const EIGHTH: f32 = std::f32::consts::FRAC_PI_4;
/// How much of the way to its stop the eye goes in a frame.
const GLIDE: f32 = 0.16;

pub const MIN_ZOOM: f32 = 1.0;
pub const MAX_ZOOM: f32 = 4.0;

impl Default for Camera {
    /// A little closer than the whole board, on the Bard's first place.
    fn default() -> Self {
        // As close as shows the whole board on a wide canvas, and never further than the square one had it.
        let (w, h) = view();
        Camera { zoom: (w / WIDTH).min(h / 650.0).clamp(1.6, MAX_ZOOM), at: place(grid_w() as f32 / 2.0, grid_h() as f32 / 2.0, 0.0, 0.0), turn: 0, angle: 0.0 }.kept()
    }
}

impl Camera {
    /// Where a point of the whole picture is on the canvas.
    pub fn show(self, (x, y): (f32, f32)) -> (f32, f32) {
        let (w, h) = view();
        ((x - self.at.0) * self.zoom + w / 2.0, (y - self.at.1) * self.zoom + h / 2.0)
    }

    /// The point of the whole picture that is at a point of the canvas.
    pub fn see(self, (x, y): (f32, f32)) -> (f32, f32) {
        let (w, h) = view();
        ((x - w / 2.0) / self.zoom + self.at.0, (y - h / 2.0) / self.zoom + self.at.1)
    }

    /// Never closer or further than allowed, and never past the picture's edges.
    fn kept(self) -> Camera {
        let zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let (w, h) = view();
        // A canvas wider than the picture has it in the middle.
        let (half_w, half_h) = ((w / 2.0 / zoom).min(WIDTH / 2.0), (h / 2.0 / zoom).min(HEIGHT / 2.0));
        Camera { zoom, at: (self.at.0.clamp(half_w, WIDTH - half_w), self.at.1.clamp(half_h, HEIGHT - half_h)), ..self }
    }

    /// Closer or further by a factor, keeping the point of the canvas under the pointer where it is.
    pub fn zoomed(self, by: f32, about: (f32, f32)) -> Camera {
        let held = self.see(about);
        let zoom = (self.zoom * by).clamp(MIN_ZOOM, MAX_ZOOM);
        let (w, h) = view();
        let at = (held.0 - (about.0 - w / 2.0) / zoom, held.1 - (about.1 - h / 2.0) / zoom);
        Camera { zoom, at, ..self }.kept()
    }

    /// Sets off round the board by eighths of a turn, clockwise seen from above for
    /// positive `by`. The eye gets there frame by frame: see `stepped`.
    pub fn rotated(self, by: i8) -> Camera {
        Camera { turn: (self.turn as i8 + by).rem_euclid(8) as u8, ..self }
    }

    /// How far the eye still has to go to its stop, the short way round, in radians.
    fn to_go(self) -> f32 {
        let d = (self.turn as f32 * EIGHTH - self.angle).rem_euclid(std::f32::consts::TAU);
        if d > std::f32::consts::PI { d - std::f32::consts::TAU } else { d }
    }

    /// The eye at another angle, looking at the same spot of the ground as before.
    fn swung_to(self, angle: f32) -> Camera {
        let spot = unplace(self.at.0, self.at.1, 0.0, self.angle);
        Camera { at: place(spot.0, spot.1, 0.0, angle), angle: angle.rem_euclid(std::f32::consts::TAU), ..self }.kept()
    }

    /// A frame later: a part of the way nearer to its stop, or at it.
    pub fn stepped(self) -> Camera {
        let left = self.to_go();
        if left == 0.0 {
            self
        } else if left.abs() < 0.004 {
            self.settled()
        } else {
            self.swung_to(self.angle + left * GLIDE)
        }
    }

    /// At its stop, without the glide.
    pub fn settled(self) -> Camera {
        self.swung_to(self.turn as f32 * EIGHTH)
    }

    /// Which of the eight sides of a model is turned to the eye.
    fn side(self) -> u8 {
        ((self.angle / EIGHTH).round() as i32).rem_euclid(8) as u8
    }

    /// Moved by so many canvas pixels: positive looks further right and down.
    pub fn panned(self, by: (f32, f32)) -> Camera {
        Camera { at: (self.at.0 + by.0 / self.zoom, self.at.1 + by.1 / self.zoom), ..self }.kept()
    }
}

thread_local! {
    /// Where each pest was when last drawn, and the way it was heading.
    static WALKS: std::cell::RefCell<Vec<(f32, f32, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Where the Bard was when last drawn, and the way he was heading.
    static BARD: std::cell::Cell<(f32, f32, u8)> = const { std::cell::Cell::new((0.0, 0.0, 0)) };
    static CAMERA: std::cell::Cell<Camera> = std::cell::Cell::new(Camera::default());
    /// The canvas's size, in the picture's units at zoom 1.
    static VIEW: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((WIDTH, HEIGHT)) };
}

/// The canvas's size, in the picture's units at zoom 1.
pub fn view() -> (f32, f32) {
    VIEW.with(|v| v.get())
}

/// The canvas's size for a shown size in CSS pixels. A small canvas shows what the
/// square one always did; a large one shows more of the picture, not a larger one.
pub fn view_for(shown: (f32, f32)) -> (f32, f32) {
    let per = (WIDTH / shown.0.min(shown.1).max(1.0)).max(WIDTH / 714.0);
    (shown.0 * per, shown.1 * per)
}

pub fn set_view(to: (f32, f32)) {
    if to != view() && to.0 > 0.0 && to.1 > 0.0 {
        // An eye that was at the start stays at the start, which the canvas's shape decides.
        let (was, home) = (camera(), Camera::default());
        VIEW.with(|v| v.set(to));
        set_camera(if (was.zoom, was.at) == (home.zoom, home.at) { Camera { turn: was.turn, angle: was.angle, ..Camera::default() } } else { was.kept() });
    }
}

pub fn camera() -> Camera {
    CAMERA.get()
}

pub fn set_camera(c: Camera) {
    CAMERA.set(c);
}

#[derive(Clone, Copy)]
enum Sprite {
    Block,
    Tower(Family),
    /// The Bard, the way he is heading (see `heading`), and his pose: 0 standing, 1 and 2
    /// the halves of a stride.
    Bard(u8, u8),
    /// A pest, and the way it is heading (see `heading`).
    /// and which half of its step or wingbeat it is in, 0 or 1.
    Pest(Kind, u8, u8),
    Crescendo,
}

impl Sprite {
    /// Its place on the sheet. Models are there eight times, each an eighth of a turn of the
    /// eye further to the right; `side` picks one of them.
    fn place(self, side: u8) -> usize {
        let side = (side % 8) as usize;
        match self {
            Sprite::Block => 1,
            Sprite::Tower(f) => 2 + 8 * (f as usize) + side,
            Sprite::Bard(_, pose) => 58 + 8 * (pose % 3) as usize + side,
            Sprite::Pest(k, _, pose) => 82 + side + 8 * (pose % 2) as usize + 16 * match k {
                Kind::White => 0,
                Kind::Red => 1,
                Kind::Blue => 2,
                Kind::Yellow => 3,
                Kind::Orange => 4,
                Kind::Purple => 5,
                Kind::Slate => 6,
                Kind::Boss => 7,
            },
            Sprite::Crescendo => 210 + side,
        }
    }

    /// The same for the eye where it is now: a model shows the side that is turned to it.
    fn index(self) -> usize {
        let facing = match self {
            Sprite::Pest(_, facing, _) | Sprite::Bard(facing, _) => facing,
            _ => 0,
        };
        // A heading is in quarter turns, the eye's side in eighths.
        self.place(facing * 2 + camera().side())
    }
}

/// Which way something that went from one point to another is heading, in quarter turns:
/// 0 is down the board (towards larger y), 1 left, 2 up, 3 right. `None` if it stood still.
fn heading(from: (f32, f32), to: (f32, f32)) -> Option<u8> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs().max(dy.abs()) < 1e-4 {
        return None;
    }
    Some(if dy.abs() >= dx.abs() {
        if dy > 0.0 { 0 } else { 2 }
    } else if dx < 0.0 {
        1
    } else {
        3
    })
}

/// Where a point of the board is on the canvas. `x` and `y` are in squares,
/// `up` is its height in squares.
pub fn project(x: f32, y: f32, up: f32) -> (f32, f32) {
    place(x, y, up, camera().angle)
}

/// The same for an eye that went round the board by an angle. The board stands still.
fn place(x: f32, y: f32, up: f32, angle: f32) -> (f32, f32) {
    let (x, y) = wheeled((x, y), angle);
    let (x, y, up) = lifted(x, y, up);
    (ORIGIN.0 + (x - y) * TILE / 2.0, ORIGIN.1 + (x + y) * TILE / 4.0 - up * SHEET_UP * SCALE)
}

/// The globe's radius, in squares: small enough that the far portal hangs past its rim.
const RADIUS: f32 = 36.0;
/// How high over the ground a flying portal hangs, in squares.
const ALOFT: f32 = 3.5;

/// How much the globe's ground at a place faces the eye: under nought it is past the rim, and
/// what stands there shows only as far as it rises over it. The flat board all faces the eye.
fn faces(at: (f32, f32)) -> f32 {
    if !globe() {
        return 1.0;
    }
    let c = grid_w() as f32 / 2.0;
    let (x, y) = wheeled(at, camera().angle);
    let (dx, dy) = (x - c, y - c);
    let r = (dx * dx + dy * dy).sqrt();
    if r < 1e-4 {
        return 1.0;
    }
    let round = r / RADIUS;
    // The way to the eye, in the space the picture is drawn from.
    round.sin() * (dx + dy) / r + round.cos() * TILE / 2.0 / (SHEET_UP * SCALE)
}

/// How high a flying pest flies, in squares.
const FLIGHT: f32 = 1.5;

/// How high a pest is: on its fall from a ship, or on the wing.
fn aloft(c: &crate::creep::Creep) -> f32 {
    // One that was hit hops on: up and down as it goes.
    let wing = if c.hop { ((c.x + c.y) * 2.5).sin().abs() * 0.5 } else { FLIGHT };
    if c.fly { fall(c).max(wing) } else { fall(c) }
}

/// A rocket's look at a moment of its flight, by chance but the same each time it is asked:
/// where in its turn it is (0 to 1), how high it bursts, and which colour.
pub fn rocket(i: usize, party: f32) -> (f32, f32, &'static str) {
    const COLOURS: [&str; 6] = ["#ffd54f", "#ff5252", "#69f078", "#9fd0ff", "#c58cff", "#ffffff"];
    let chance = |n: usize| ((i * 2654435761 + n * 40503) % 1000) as f32 / 1000.0;
    let every = 2.2 + chance(1) * 1.4;
    let turns = party / every + chance(2);
    (turns.fract(), 3.0 + chance(3) * 2.5, COLOURS[(i + turns as usize) % COLOURS.len()])
}

/// Fireworks after the win: from each square a rocket climbs, bursts, and its sparks fall.
fn fireworks(g: &Game, ctx: &CanvasRenderingContext2d, top: impl Fn(usize, usize) -> f32) {
    use std::f64::consts::TAU;
    let Some((sites, party)) = g.fireworks() else { return };
    for (i, (x, y)) in sites.into_iter().enumerate() {
        let (turn, high, colour) = rocket(i, party);
        let at = (x as f32 + 0.5, y as f32 + 0.5);
        const CLIMB: f32 = 0.35;
        if turn < CLIMB {
            let up = top(x, y) + high * (turn / CLIMB).sqrt();
            let (head, tail) = (project(at.0, at.1, up), project(at.0, at.1, (up - 0.6).max(top(x, y))));
            ctx.begin_path();
            ctx.move_to(tail.0.into(), tail.1.into());
            ctx.line_to(head.0.into(), head.1.into());
            ctx.set_stroke_style_str("#fff3c4");
            ctx.set_line_width(2.0);
            ctx.stroke();
            continue;
        }
        let age = f64::from((turn - CLIMB) / (1.0 - CLIMB));
        let (px, py) = project(at.0, at.1, top(x, y) + high);
        ctx.set_global_alpha((1.0 - age).max(0.0));
        ctx.set_fill_style_str(colour);
        for ring in 1..=2 {
            let (sparks, reach) = (6 + ring * 5, f64::from(ring) * 22.0 * (1.0 - (1.0 - age).powi(3)));
            for n in 0..sparks {
                let angle = f64::from(n) * TAU / f64::from(sparks) + f64::from(ring);
                ctx.begin_path();
                let _ = ctx.arc(f64::from(px) + angle.cos() * reach, f64::from(py) + angle.sin() * reach * 0.8 + age * age * 26.0, 2.2, 0.0, TAU);
                ctx.fill();
            }
        }
        ctx.set_global_alpha(1.0);
    }
}

/// How high a pest is on its fall from a portal.
fn fall(c: &crate::creep::Creep) -> f32 {
    ALOFT * (c.drop / crate::game::DROP_SECS).clamp(0.0, 1.0).powi(2)
}

/// The light a flying portal sheds on the ground under it.
fn beam(ctx: &CanvasRenderingContext2d, at: (f32, f32)) {
    let (top, foot) = (project(at.0, at.1, ALOFT), project(at.0, at.1, 0.0));
    ctx.begin_path();
    ctx.move_to((top.0 - 7.0).into(), (top.1 + 24.0).into());
    ctx.line_to((top.0 + 7.0).into(), (top.1 + 24.0).into());
    ctx.line_to((foot.0 + 10.0).into(), foot.1.into());
    ctx.line_to((foot.0 - 10.0).into(), foot.1.into());
    ctx.close_path();
    ctx.set_fill_style_str("rgba(197, 140, 255, 0.16)");
    ctx.fill();
}

/// Where the wormhole hangs: past the ball's far rim, beyond the Bard as the eye sees him,
/// whichever way the eye has gone round.
fn wormhole() -> (f32, f32) {
    let far = grid_w() as f32 / 2.0 - crate::grid::PORTAL as f32;
    wheeled((far - ASIDE, far + ASIDE), -camera().angle)
}

/// How far to one side of the Bard the wormhole hangs, in squares along the rim.
const ASIDE: f32 = 3.0;
/// How many times the size of a drop point's funnel the wormhole is, and how far it leans.
const WORMHOLE: (f64, f64) = (1.7, -0.3);

/// Where the ship for a way in is now, and how much of its way out it has flown. As a wave
/// starts it flies out of the wormhole to its drop point; after the wave it flies back in.
fn ship_at(g: &Game, e: usize) -> ((f32, f32), f32) {
    let (home, drop) = (wormhole(), (spawns()[e].0 as f32 + 0.5, spawns()[e].1 as f32 + 0.5));
    let t = g.ship_out(e);
    ((home.0 + (drop.0 - home.0) * t, home.1 + (drop.1 - home.1) * t), t)
}

/// The ship that carries pests from the wormhole to their drop point. `out` is how much of its
/// way it has flown: it grows as it leaves the wormhole.
fn ship(ctx: &CanvasRenderingContext2d, at: (f32, f32), out: f32, time: f32, colour: &str) {
    use std::f64::consts::{PI, TAU};
    let (px, py) = project(at.0, at.1, ALOFT);
    let size = f64::from((out * 5.0).clamp(0.0, 1.0));
    ctx.save();
    let _ = ctx.translate(px.into(), f64::from(py) + f64::from((time * 2.3).sin()) * 1.5);
    let _ = ctx.scale(size, size);
    ctx.begin_path();
    let _ = ctx.ellipse(0.0, -3.0, 11.0, 9.0, 0.0, PI, TAU);
    ctx.set_fill_style_str("#8c96ab");
    ctx.fill();
    ctx.begin_path();
    let _ = ctx.ellipse(0.0, 0.0, 24.0, 7.5, 0.0, 0.0, TAU);
    ctx.set_fill_style_str("#3a3f4a");
    ctx.fill();
    ctx.set_stroke_style_str(colour);
    ctx.set_line_width(2.0);
    ctx.stroke();
    // Lights run round its rim.
    for n in 0..5 {
        let lit = ((time * 3.0) as i32 + n).rem_euclid(5) == 0;
        ctx.begin_path();
        let _ = ctx.arc(f64::from(n - 2) * 8.0, 2.0 + f64::from((n - 2).abs()) * -0.9, 1.8, 0.0, TAU);
        ctx.set_fill_style_str(if lit { "#ffffff" } else { colour });
        ctx.fill();
    }
    ctx.restore();
}

/// A flying portal: a wormhole, which is a funnel seen from over its mouth, slowly spinning.
fn portal(ctx: &CanvasRenderingContext2d, at: (f32, f32), time: f32, colour: &str, word: &str) {
    use std::f64::consts::TAU;
    let (px, py) = project(at.0, at.1, ALOFT);
    let (at_x, at_y) = (f64::from(px), f64::from(py) + f64::from((time * 1.7).sin()) * 2.0);
    // It is drawn about its own middle, larger and leaning to one side.
    let (px, py) = (0.0, 0.0);
    ctx.save();
    let _ = ctx.translate(at_x, at_y);
    let _ = ctx.rotate(WORMHOLE.1);
    let _ = ctx.scale(WORMHOLE.0, WORMHOLE.0);
    // From the throat up to the mouth, so that the mouth lies over the rest.
    for k in (0..=6).rev() {
        let t = f64::from(k) / 6.0;
        let wide = 6.0 + 24.0 * (1.0 - t) * (1.0 - t);
        ctx.begin_path();
        let _ = ctx.ellipse(px, py + t * 26.0, wide, wide * 0.36, 0.0, 0.0, TAU);
        ctx.set_fill_style_str("#1b1030");
        ctx.fill();
        ctx.set_stroke_style_str(if k == 0 { colour } else { "rgba(197, 140, 255, 0.55)" });
        ctx.set_line_width(if k == 0 { 3.0 } else { 1.0 });
        ctx.stroke();
    }
    // Two arms wind down into it.
    let turn = f64::from(time) * 0.8;
    ctx.set_stroke_style_str("#efe6d2");
    ctx.set_line_width(1.5);
    for arm in 0..2 {
        ctx.begin_path();
        for n in 0..=24 {
            let s = f64::from(n) / 24.0;
            let (angle, r) = (turn + f64::from(arm) * TAU / 2.0 + s * 6.0, 26.0 * (1.0 - s) + 2.0);
            let (x, y) = (px + angle.cos() * r, py + angle.sin() * r * 0.36 + s * 5.0);
            if n == 0 { ctx.move_to(x, y) } else { ctx.line_to(x, y) }
        }
        ctx.stroke();
    }
    ctx.restore();
    ctx.set_font("bold 12px sans-serif");
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    ctx.set_fill_style_str(colour);
    let _ = ctx.fill_text(word, at_x, at_y - 14.0 * WORMHOLE.0 - 12.0);
}

/// What is past the globe's rim, drawn before the ground so that the ground hides what of it
/// is under the rim: pests that walk up to it, and the light of the portals that dropped them.
fn past_the_rim(g: &Game, ctx: &CanvasRenderingContext2d, sheet: &HtmlImageElement) {
    let middle = |(x, y): (usize, usize)| (x as f32 + 0.5, y as f32 + 0.5);
    for e in g.entrances() {
        if faces(middle(spawns()[e])) < 0.0 && g.phase != Phase::Build && ship_at(g, e).1 >= 1.0 {
            beam(ctx, middle(spawns()[e]));
        }
    }
    let mut pests: Vec<(f32, usize)> = g.creeps.iter().enumerate()
        .filter_map(|(i, c)| c.as_ref().filter(|c| c.drop <= crate::game::DROP_SECS && faces((c.x, c.y)) < 0.0).map(|c| (depth((c.x, c.y)), i)))
        .collect();
    pests.sort_by(|a, b| a.0.total_cmp(&b.0));
    WALKS.with_borrow(|walks| {
        for (_, i) in pests {
            let c = g.creeps[i].as_ref().unwrap();
            let looks = walks.get(i).map_or(0, |w| w.2);
            let s = Sprite::Pest(c.kind, looks, gait(c.kind, (c.x, c.y), g.time, i));
            sprite(ctx, sheet, s, (c.x, c.y), aloft(c) + step(s, (c.x, c.y)));
        }
    });
}

/// Where a point of the world is in the space the picture is drawn from. The flat board lies as
/// it is. The globe's world is laid over a ball whose top is the world's middle: a point as far
/// from the middle as it is along the ground is as far round the ball, and what is `up` stands
/// away from the ball's middle. The globe's middle squares are drawn where the flat board is.
fn lifted(x: f32, y: f32, up: f32) -> (f32, f32, f32) {
    if !globe() {
        return (x, y, up);
    }
    let (c, off) = (grid_w() as f32 / 2.0, (grid_w() - FIELD) as f32 / 2.0);
    let (dx, dy) = (x - c, y - c);
    let r = (dx * dx + dy * dy).sqrt();
    if r < 1e-4 {
        return (c - off, c - off, up);
    }
    let round = r / RADIUS;
    let out = (RADIUS + up) * round.sin() / r;
    (c - off + dx * out, c - off + dy * out, (RADIUS + up) * round.cos() - RADIUS)
}

/// The point of the board, `up` high, that such an eye sees at a point of the picture.
fn unplace(px: f32, py: f32, up: f32, angle: f32) -> (f32, f32) {
    let across = (px - ORIGIN.0) / (TILE / 2.0);
    let down = (py - ORIGIN.1 + up * SHEET_UP * SCALE) / (TILE / 4.0);
    if !globe() {
        return wheeled(((down + across) / 2.0, (down - across) / 2.0), -angle);
    }
    // The ball has no such plain answer: a guess is put right by how far off it is drawn.
    let off = (grid_w() - FIELD) as f32 / 2.0;
    let mut at = ((down + across) / 2.0 + off, (down - across) / 2.0 + off);
    for _ in 0..200 {
        let (x, y, z) = lifted(at.0, at.1, up);
        let drawn = (ORIGIN.0 + (x - y) * TILE / 2.0, ORIGIN.1 + (x + y) * TILE / 4.0 - z * SHEET_UP * SCALE);
        let (across, down) = ((px - drawn.0) / (TILE / 2.0), (py - drawn.1) / (TILE / 4.0));
        at = (at.0 + (down + across) / 2.0, at.1 + (down - across) / 2.0);
        if across.abs() + down.abs() < 1e-3 {
            break;
        }
    }
    wheeled(at, -angle)
}

/// A direction on the board, turned by an angle.
fn swung((x, y): (f32, f32), angle: f32) -> (f32, f32) {
    (x * angle.cos() - y * angle.sin(), x * angle.sin() + y * angle.cos())
}

/// How high a shape hops on its way to the board's other side, in squares.
const HOP: f32 = 0.9;

/// A point of the board after it went round the board's middle by an angle: clockwise for a
/// positive one, as the flat board shows a roll.
fn wheeled((x, y): (f32, f32), angle: f32) -> (f32, f32) {
    let (cx, cy) = (grid_w() as f32 / 2.0, grid_h() as f32 / 2.0);
    let (dx, dy) = (x - cx, y - cy);
    (cx + dx * angle.cos() - dy * angle.sin(), cy + dx * angle.sin() + dy * angle.cos())
}

/// How near a point is to the eye: what is nearer is drawn later.
fn depth(at: (f32, f32)) -> f32 {
    let (x, y) = wheeled(at, camera().angle);
    let (x, y, _) = lifted(x, y, 0.0);
    x + y
}

/// The point of the board, in squares, that is drawn at a point of the canvas if it is `up` high.
fn unproject(px: f32, py: f32, up: f32) -> (f32, f32) {
    unplace(px, py, up, camera().angle)
}

/// Which point of the flat board, in its pixels, a point of this canvas means:
/// the top of a shape if one is drawn there, else the ground. `None` beside the board.
pub fn pick(px: f32, py: f32, raised: impl Fn(usize, usize) -> bool) -> Option<(f32, f32)> {
    let on_board = |(x, y): (f32, f32)| x >= 0.0 && y >= 0.0 && x < grid_w() as f32 && y < grid_h() as f32;
    let top = unproject(px, py, BLOCK);
    let at = if on_board(top) && raised(top.0 as usize, top.1 as usize) { top } else { unproject(px, py, 0.0) };
    on_board(at).then_some((at.0 * CELL_PX, at.1 * CELL_PX))
}

/// `pick` with the shapes as they were last drawn.
pub fn pick_drawn(px: f32, py: f32) -> Option<(f32, f32)> {
    let (px, py) = camera().see((px, py));
    RAISED.with_borrow(|r| pick(px, py, |x, y| r.get(y * grid_w() + x).copied().unwrap_or(false)))
}

/// One square of a shape, standing on `up`: the sides that face the eye and its top. It is
/// drawn and not a picture, so that it can be seen from any side.
fn block(ctx: &CanvasRenderingContext2d, (x, y): (f32, f32), up: f32) {
    let angle = camera().angle;
    let face = |points: [(f32, f32, f32); 4], colour: &str| {
        ctx.begin_path();
        for (i, (dx, dy, h)) in points.into_iter().enumerate() {
            let (px, py) = project(x + dx, y + dy, up + h);
            if i == 0 { ctx.move_to(px.into(), py.into()) } else { ctx.line_to(px.into(), py.into()) }
        }
        ctx.close_path();
        ctx.set_fill_style_str(colour);
        ctx.fill();
        ctx.set_stroke_style_str("rgba(20, 16, 14, 0.4)");
        ctx.set_line_width(0.8);
        ctx.stroke();
    };
    // Each side by the way it faces: (1, 0) is the side towards larger x.
    for (nx, ny) in [(1.0f32, 0.0f32), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
        let (fx, fy) = swung((nx, ny), angle);
        // Nearer is further down the picture: a side that faces away is behind the square.
        if fx + fy <= 0.001 {
            continue;
        }
        // The light is at the picture's upper left: a side turned to the right is in the shade.
        let shade = ((fx - fy) / std::f32::consts::SQRT_2 + 1.0) / 2.0;
        let colour = crate::colour::mix("#958c7f", "#6b645b", shade);
        // The side's two corners: half a square along it either way.
        let (ax, ay) = (nx * 0.5 - ny * 0.5, ny * 0.5 + nx * 0.5);
        let (bx, by) = (nx * 0.5 + ny * 0.5, ny * 0.5 - nx * 0.5);
        face([(ax, ay, 0.0), (bx, by, 0.0), (bx, by, BLOCK), (ax, ay, BLOCK)], &colour);
    }
    face([(-0.5, -0.5, BLOCK), (0.5, -0.5, BLOCK), (0.5, 0.5, BLOCK), (-0.5, 0.5, BLOCK)], "#a69e92");
}

/// How many motes rise from the Bard's crown.
const MOTES: usize = 14;

/// Where a mote of the Bard's aura is at a time: how far along its rise it is (0 to 1),
/// and how far to the side of him, in squares. Each one rises again and again.
fn mote(i: usize, time: f32) -> (f32, f32) {
    let rise = (time * 0.45 + i as f32 * 0.618).fract();
    let sway = (i as f32 * 2.4 + time * 1.3).sin() * (0.1 + 0.22 * rise);
    (rise, sway)
}

/// Smoke in the colour the Bard sings in, rising from his crown: the colour of the towers
/// that are in tune, black among them. It is drawn over everything on the board, so that he
/// is found behind a tower, and each puff has a line round it that tells it from the ground.
fn aura(ctx: &CanvasRenderingContext2d, g: &Game, bard: (f32, f32), height: f32) {
    const HEAD: f32 = 1.3;
    // The middle shade of a family, which is nearest to its tower, and the line round it.
    let look = |f: Family| (f.shades()[2].1, f.edge());
    // As the next colour nears, it climbs the plume from his crown: this is what the ring
    // round him tells on the flat board.
    let coming = g.tune.blend();
    let of = |rise: f32| look(if rise < coming { g.tune.next } else { g.tune.now });
    let (px, py) = project(bard.0, bard.1, height + HEAD);
    let (px, py) = (f64::from(px), f64::from(py));
    // The oldest puffs are drawn first: the young ones, low and dense, lie over them.
    let mut puffs: Vec<(f32, f32)> = (0..MOTES).map(|i| mote(i, g.time)).collect();
    puffs.sort_by(|a, b| b.0.total_cmp(&a.0));
    ctx.save();
    // First the line round the whole plume, then the smoke itself: a ring round every puff
    // would make it a string of beads.
    for line in [true, false] {
        for &(rise, sway) in &puffs {
            let (colour, edge) = of(rise);
            ctx.set_fill_style_str(if line { edge } else { colour });
            // Sideways is along the picture, whichever way the board is turned.
            let x = px + f64::from(sway * TILE * 0.7);
            let y = py - f64::from(rise * 1.1 * SHEET_UP * SCALE);
            // A puff swells as it rises and thins out at the end.
            let r = 2.5 + 6.5 * f64::from(rise) + if line { 1.2 } else { 0.0 };
            let thin = 1.0 - rise * rise;
            ctx.set_global_alpha(f64::from(if line { 0.8 * thin } else { 0.4 + 0.6 * thin }));
            ctx.begin_path();
            let _ = ctx.arc(x, y, r, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
    }
    ctx.restore();
}

/// How wide the shadow under a model is, in squares; nothing for the ground and the shapes.
fn shadow(s: Sprite) -> f32 {
    match s {
        Sprite::Block => 0.0,
        Sprite::Tower(_) => 0.52,
        Sprite::Crescendo => 0.58,
        Sprite::Bard(..) => 0.34,
        Sprite::Pest(Kind::Boss, ..) => 0.6,
        Sprite::Pest(..) => 0.3,
    }
}

/// Which half of its stride a walker is in, 0 or 1. Like `step` it comes from where it is, and
/// changes when the feet are down.
fn stride(at: (f32, f32)) -> u8 {
    u8::from(((at.0 + at.1) * 9.0).sin() > 0.0)
}

/// Which half of its step or wingbeat a pest is in. Walkers step as they go; wings beat and
/// flames flicker by the clock, each pest in its own time, and a fungus only breathes.
fn gait(kind: Kind, at: (f32, f32), time: f32, i: usize) -> u8 {
    let beats = |a_second: f32| u8::from((time * a_second + i as f32 * 0.37).fract() < 0.5);
    match kind {
        Kind::Blue | Kind::Purple => beats(6.0),
        Kind::Red => beats(4.0),
        Kind::Orange => beats(1.2),
        _ => stride(at),
    }
}

/// How far a walker is off the ground in its step, in squares. It comes from where it is,
/// so one that stands still does not bob. Moths fly, and so ride higher.
fn step(s: Sprite, at: (f32, f32)) -> f32 {
    let beat = ((at.0 + at.1) * 9.0).sin().abs();
    match s {
        Sprite::Pest(Kind::Blue | Kind::Purple, ..) => 0.12 + 0.08 * beat,
        Sprite::Pest(Kind::Orange | Kind::Red, ..) => 0.0,
        Sprite::Pest(Kind::Yellow, ..) => 0.1 * beat,
        Sprite::Pest(..) | Sprite::Bard(..) => 0.03 * beat,
        _ => 0.0,
    }
}

fn sprite(ctx: &CanvasRenderingContext2d, sheet: &HtmlImageElement, s: Sprite, (x, y): (f32, f32), up: f32) {
    let i = s.index();
    let (px, py) = project(x, y, up);
    // On the globe what stands, stands away from the ball's middle: it leans as the ground does.
    let lean = if globe() {
        let tip = project(x, y, up + 1.0);
        (tip.0 - px).atan2(py - tip.1)
    } else {
        0.0
    };
    ctx.save();
    let _ = ctx.translate(px.into(), py.into());
    let _ = ctx.rotate(lean.into());
    let (px, py) = (0.0, 0.0);
    let _ = ctx.draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
        sheet,
        ((i % COLS) as f32 * CELL.0).into(),
        ((i / COLS) as f32 * CELL.1).into(),
        CELL.0.into(),
        CELL.1.into(),
        (px - ANCHOR.0 * SCALE).into(),
        (py - ANCHOR.1 * SCALE).into(),
        (CELL.0 * SCALE).into(),
        (CELL.1 * SCALE).into(),
    );
    ctx.restore();
}

/// A circle on the ground, which is an ellipse from here. `r` is in squares.
fn ground_circle(ctx: &CanvasRenderingContext2d, (x, y): (f32, f32), up: f32, r: f32) {
    let (px, py) = project(x, y, up);
    let wide = r * TILE / std::f32::consts::SQRT_2;
    ctx.begin_path();
    let _ = ctx.ellipse(px.into(), py.into(), wide.into(), (wide / 2.0).into(), 0.0, 0.0, std::f64::consts::TAU);
}

fn label(ctx: &CanvasRenderingContext2d, s: &str, (x, y): (f32, f32), up: f32, px: f32, colour: &str) {
    let (sx, sy) = project(x, y, up);
    ctx.set_font(&format!("bold {px}px sans-serif"));
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    ctx.set_fill_style_str(colour);
    let _ = ctx.fill_text(s, sx.into(), sy.into());
}

/// Where a square of the board is on the canvas as it is shown now, as parts of its width and height.
pub fn shown_at(cell: (usize, usize)) -> (f32, f32) {
    let (x, y) = camera().show(project(cell.0 as f32 + 0.5, cell.1 as f32 + 0.5, BLOCK));
    let (w, h) = view();
    (x / w, y / h)
}

/// The outline of a square, for marking it.
fn diamond(ctx: &CanvasRenderingContext2d, x: usize, y: usize, up: f32) {
    let (x, y) = (x as f32, y as f32);
    ctx.begin_path();
    for (i, (dx, dy)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].into_iter().enumerate() {
        let (px, py) = project(x + dx, y + dy, up);
        if i == 0 { ctx.move_to(px.into(), py.into()) } else { ctx.line_to(px.into(), py.into()) }
    }
    ctx.close_path();
}

/// Draws the board. `glows` are the squares a lesson points at.
pub fn draw(g: &Game, ctx: &CanvasRenderingContext2d, sheet: &HtmlImageElement, glows: &[(usize, usize)]) {
    // The eye glides to where it was sent.
    set_camera(camera().stepped());
    ctx.set_fill_style_str("#12100e");
    let (w, h) = view();
    ctx.fill_rect(0.0, 0.0, w.into(), h.into());
    if !sheet.complete() || sheet.natural_width() == 0 {
        return;
    }
    let cam = camera();
    let corner = cam.show((0.0, 0.0));
    ctx.save();
    let _ = ctx.translate(corner.0.into(), corner.1.into());
    let _ = ctx.scale(cam.zoom.into(), cam.zoom.into());
    // The ground lies under everything, so it goes first: its rim, its top, and the lines
    // between its squares. It is drawn and not a picture, so that it can be seen from any side.
    if globe() {
        past_the_rim(g, ctx, sheet);
        ground_ball(ctx);
    } else {
        ground_flat(ctx);
    }
    ground_marks(g, ctx, sheet, glows);
    ctx.restore();
}

/// The globe's ground: every square of the ball that faces the eye and is in sight, as the ball
/// bends it. The ball goes on past the world's last squares, to its own rim.
fn ground_ball(ctx: &CanvasRenderingContext2d) {
    let (c, cam, (wide, high)) = (grid_w() as f32 / 2.0, camera(), view());
    // As far round the ball as the eye can see on its far side, and a little more.
    let reach = (RADIUS * 1.2) as i32;
    ctx.set_fill_style_str("#56704f");
    ctx.set_stroke_style_str("#33452f");
    ctx.set_line_width(1.6);
    for j in -reach..reach {
        // A row at a time: one path of them all is more than a canvas fills.
        ctx.begin_path();
        for i in -reach..reach {
            let (dx, dy) = (i as f32 + 0.5, j as f32 + 0.5);
            let r = (dx * dx + dy * dy).sqrt();
            if r > reach as f32 {
                continue;
            }
            // The ground here faces away from the eye, or is out of sight.
            let facing = faces((c + dx, c + dy));
            let (sx, sy) = cam.show(project(c + dx, c + dy, 0.0));
            if facing < 0.03 || sx < -80.0 || sy < -80.0 || sx > wide + 80.0 || sy > high + 80.0 {
                continue;
            }
            let (x, y) = (c + i as f32, c + j as f32);
            for (n, (cx, cy)) in [(x, y), (x + 1.0, y), (x + 1.0, y + 1.0), (x, y + 1.0)].into_iter().enumerate() {
                let (px, py) = project(cx, cy, 0.0);
                if n == 0 { ctx.move_to(px.into(), py.into()) } else { ctx.line_to(px.into(), py.into()) }
            }
            ctx.close_path();
        }
        ctx.fill();
        ctx.stroke();
    }
}

/// The flat board's ground.
fn ground_flat(ctx: &CanvasRenderingContext2d) {
    let (w, h) = (grid_w() as f32, grid_h() as f32);
    let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
    let quad = |points: [(f32, f32, f32); 4]| {
        ctx.begin_path();
        for (i, (x, y, up)) in points.into_iter().enumerate() {
            let (px, py) = project(x, y, up);
            if i == 0 { ctx.move_to(px.into(), py.into()) } else { ctx.line_to(px.into(), py.into()) }
        }
        ctx.close_path();
    };
    ctx.set_fill_style_str("#2b3828");
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        quad([(a.0, a.1, 0.0), (b.0, b.1, 0.0), (b.0, b.1, -RIM), (a.0, a.1, -RIM)]);
        ctx.fill();
    }
    quad(corners.map(|(x, y)| (x, y, 0.0)));
    ctx.set_fill_style_str("#56704f");
    ctx.fill();
    ctx.begin_path();
    for i in 0..=grid_w().max(grid_h()) {
        let n = i as f32;
        for (from, to) in [((n, 0.0), (n, h)), ((0.0, n), (w, n))] {
            let (a, b) = (project(from.0, from.1, 0.0), project(to.0, to.1, 0.0));
            ctx.move_to(a.0.into(), a.1.into());
            ctx.line_to(b.0.into(), b.1.into());
        }
    }
    ctx.set_stroke_style_str("#33452f");
    ctx.set_line_width(1.6);
    ctx.stroke();
}

/// All that lies and stands on the ground.
fn ground_marks(g: &Game, ctx: &CanvasRenderingContext2d, sheet: &HtmlImageElement, glows: &[(usize, usize)]) {
    for i in g.entrances() {
        let (x, y) = spawns()[i];
        if faces((x as f32 + 0.5, y as f32 + 0.5)) < 0.0 {
            continue;
        }
        diamond(ctx, x, y, 0.0);
        ctx.set_fill_style_str("rgba(255, 82, 82, 0.55)");
        ctx.fill();
    }
    let raised = |x: usize, y: usize| g.grid.get(x, y).is_some_and(|c| c.piece.is_some());
    RAISED.with_borrow_mut(|r| {
        r.clear();
        r.extend((0..grid_w() * grid_h()).map(|i| raised(i % grid_w(), i / grid_w())));
    });
    let top = |x: usize, y: usize| if raised(x, y) { BLOCK } else { 0.0 };
    let middle = |x: usize, y: usize| (x as f32 + 0.5, y as f32 + 0.5);
    // The board is on its way to its other side, or rolling.
    let moving = g.turned() < 1.0;
    // A marker: its colour on the square, and its letter if it has one.
    let marker = |x: usize, y: usize| {
        let Some(b) = g.boosts_at(x, y).into_iter().next() else { return };
        diamond(ctx, x, y, top(x, y));
        ctx.set_global_alpha(0.8);
        ctx.set_fill_style_str(b.color());
        ctx.fill();
        ctx.set_global_alpha(1.0);
        ctx.set_stroke_style_str("#14100e");
        ctx.set_line_width(1.0);
        ctx.stroke();
        let letter = b.letter();
        label(ctx, if letter.len() == 1 { letter } else { "◆" }, middle(x, y), top(x, y), 11.0, "#14100e");
    };
    for y in 0..grid_h() {
        for x in 0..grid_w() {
            if !raised(x, y) && !moving {
                marker(x, y);
            }
        }
    }
    if let Some(t) = g.selected_tower.and_then(|i| g.towers[i].as_ref()) {
        ground_circle(ctx, middle(t.cell.0, t.cell.1), 0.0, g.tower_stats(t).range);
        ctx.set_fill_style_str("rgba(255, 255, 255, 0.10)");
        ctx.fill();
        ctx.set_stroke_style_str("rgba(255, 255, 255, 0.55)");
        ctx.set_line_width(1.5);
        ctx.stroke();
    }
    if let Some((x, y)) = g.goal {
        diamond(ctx, x, y, 0.0);
        ctx.set_stroke_style_str("#ffd54f");
        ctx.set_line_width(2.5);
        ctx.stroke();
    }
    // Between waves: where the next one comes in and the way it will take, and the Bard's walk.
    if g.phase == Phase::Build && g.turned() >= 1.0 && g.grid.view == g.wave_view() {
        let dot = |at: (f32, f32), r: f64, colour: &str| {
            if faces(at) < 0.0 {
                return;
            }
            let (px, py) = project(at.0, at.1, 0.0);
            ctx.begin_path();
            let _ = ctx.ellipse(px.into(), py.into(), r, r * 0.6, 0.0, 0.0, std::f64::consts::TAU);
            ctx.set_fill_style_str(colour);
            ctx.fill();
        };
        if let Some(goal) = g.goal {
            let dist = path::flow_to(&g.grid, goal);
            for e in g.entrances() {
                for (x, y) in path::route(&g.grid, &dist, spawns()[e]).unwrap_or_default() {
                    dot(middle(x, y), 2.0, "rgba(255, 154, 60, 0.55)");
                }
            }
            for (x, y) in g.walk_route().into_iter().skip(1) {
                dot(middle(x, y), 4.0, "#efe6d2");
            }
        }
        for (i, edge) in g.entrances().into_iter().enumerate() {
            let (sx, sy) = spawns()[edge];
            let route = path::route(&g.grid, &g.dist, (sx, sy));
            let colour = match (&route, i) {
                (None, _) => "#ef5350",
                (_, 0) => "#ff9a3c",
                _ => "#9fd0ff",
            };
            if let Some(cells) = &route {
                // Dots drift along the way to show its direction.
                let t = (g.time * 1.5).fract();
                for w in cells.windows(2) {
                    let (a, b) = (middle(w[0].0, w[0].1), middle(w[1].0, w[1].1));
                    dot((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), 3.2, colour);
                }
            }
            if globe() {
                // The way in is a portal in the sky, drawn later with its word.
                continue;
            }
            ground_circle(ctx, middle(sx, sy), 0.0, 0.42);
            ctx.set_fill_style_str(colour);
            ctx.fill();
            label(ctx, "IN", middle(sx, sy), 0.0, 10.0, "#14100e");
            if route.is_none() {
                label(ctx, "sealed: will break walls", middle(sx.clamp(3, grid_w() - 4), sy.clamp(1, grid_h() - 2)), 0.6, 12.0, colour);
            }
        }
    }
    // One on the wing shows where it is over the ground by its shadow.
    for c in g.creeps.iter().flatten().filter(|c| c.fly && c.drop <= 0.0 && faces((c.x, c.y)) >= 0.0) {
        ground_circle(ctx, (c.x, c.y), 0.0, c.kind.radius());
        ctx.set_fill_style_str("rgba(0, 0, 0, 0.3)");
        ctx.fill();
    }
    for c in g.creeps.iter().flatten().filter(|c| c.elite && !c.fly && c.drop <= 0.0 && faces((c.x, c.y)) >= 0.0) {
        ground_circle(ctx, (c.x, c.y), 0.0, c.kind.radius() + 0.12);
        ctx.set_fill_style_str("#ffd54f");
        ctx.fill();
    }
    // The rest from the far corner to the near one, so that what is nearer covers what is behind it.
    let mut things: Vec<(f32, Sprite, (f32, f32), f32, f64)> = Vec::new();
    // While the board turns to its other side, shapes hop along their row to where that side
    // has them; while it rolls, all that stands on it goes round its middle. `on_the_way`
    // says where something is just now, and how high its hop has taken it.
    let on_the_way = |at: (f32, f32), slide: f32| -> ((f32, f32), f32) {
        if !moving {
            return (at, 0.0);
        }
        if g.rolled.is_some() {
            return (wheeled(at, render::roll_angle(g)), 0.0);
        }
        let at = if g.grid.upright() { (at.0, at.1 + slide) } else { (at.0 + slide, at.1) };
        let hop = if slide == 0.0 { 0.0 } else { (g.turned() * std::f32::consts::PI).sin() * HOP };
        (at, hop)
    };
    // A shape's square with no tower on it shows its marker: drawn with the square, so that
    // what stands in front of it covers it.
    let mut marked: Vec<(f32, usize, usize)> = Vec::new();
    for (pid, piece) in g.grid.pieces.iter().enumerate() {
        let slide = if moving { render::swing_piece(g, pid) } else { 0.0 };
        for &(x, y) in &piece.cells {
            let (at, hop) = on_the_way(middle(x, y), slide);
            things.push((depth(at), Sprite::Block, at, hop, 1.0));
            marked.push((depth(at), x, y));
        }
    }
    for t in g.towers.iter().flatten() {
        let slide = g.grid.get(t.cell.0, t.cell.1).and_then(|c| c.piece).filter(|_| moving).map_or(0.0, |pid| render::swing_piece(g, pid));
        let (at, hop) = on_the_way(middle(t.cell.0, t.cell.1), slide);
        things.push((depth(at) + 0.01, Sprite::Tower(t.family), at, BLOCK + hop, 1.0));
    }
    let (bard, height) = g.bard_at();
    let slide = if moving { render::swing(g, g.grid.on_line(g.grid.other_bard).0, g.grid.on_line(g.grid.bard).0) } else { 0.0 };
    let (bard, hop) = on_the_way(bard, slide);
    let height = height + hop;
    // He looks where he walks, and goes on looking there when he stops.
    let facing = BARD.with(|was| {
        let (x, y, old) = was.get();
        let near = (bard.0 - x).abs() + (bard.1 - y).abs() < 1.0;
        let facing = heading((x, y), bard).filter(|_| near).unwrap_or(if near { old } else { 0 });
        was.set((bard.0, bard.1, facing));
        facing
    });
    let pose = if g.bard_moving() { 1 + stride(bard) } else { 0 };
    things.push((depth(bard), Sprite::Bard(facing, pose), bard, height, 1.0));
    for c in &g.crescendos {
        let at = (c.cell.0 as f32 + 0.5, c.cell.1 as f32 + 0.5);
        things.push((depth(at) + 0.01, Sprite::Crescendo, at, BLOCK, 1.0));
    }
    // A pest looks where it is going: that is told from where it was when last drawn.
    WALKS.with_borrow_mut(|walks| {
        walks.resize(g.creeps.len(), (0.0, 0.0, 0));
        for (i, c) in g.creeps.iter().enumerate().filter_map(|(i, c)| Some((i, c.as_ref()?))) {
            let (x, y, was) = walks[i];
            // A step further than a pest walks in a frame is a new pest in an old one's place.
            let near = (c.x - x).abs() + (c.y - y).abs() < 1.0;
            let facing = heading((x, y), (c.x, c.y)).filter(|_| near).unwrap_or(if near { was } else { 0 });
            walks[i] = (c.x, c.y, facing);
            // One past the globe's rim was drawn before the ground.
            if c.drop <= crate::game::DROP_SECS && faces((c.x, c.y)) >= 0.0 {
                things.push((depth((c.x, c.y)), Sprite::Pest(c.kind, facing, gait(c.kind, (c.x, c.y), g.time, i)), (c.x, c.y), aloft(c), 1.0));
            }
        }
    });
    // The shape in the hand, where it would land.
    let mut held: Vec<(usize, usize)> = Vec::new();
    if let (true, Some((gx, gy)), Some(piece)) = (g.ghost_visible(), g.ghost, g.hand.as_ref()) {
        for &(dx, dy) in &piece.cells {
            let (x, y) = (gx as i32 + dx, gy as i32 + dy);
            if x >= 0 && y >= 0 && x < grid_w() as i32 && y < grid_h() as i32 {
                held.push((x as usize, y as usize));
                let at = (x as f32 + 0.5, y as f32 + 0.5);
                things.push((depth(at) + 0.02, Sprite::Block, at, top(x as usize, y as usize), 0.7));
            }
        }
    }
    things.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (deep, s, at, up, alpha) in things {
        ctx.set_global_alpha(alpha);
        // The light is at the picture's upper left, so the shadow lies a little to the right.
        let wide = shadow(s);
        if wide > 0.0 && !(matches!(s, Sprite::Pest(..)) && up > 0.0) {
            let lean = swung((0.06, -0.06), -camera().angle);
            ground_circle(ctx, (at.0 + lean.0, at.1 + lean.1), up, wide);
            ctx.set_fill_style_str("rgba(0, 0, 0, 0.3)");
            ctx.fill();
        }
        if matches!(s, Sprite::Block) {
            block(ctx, at, up);
        } else {
            sprite(ctx, sheet, s, at, up + step(s, at));
        }
        if matches!(s, Sprite::Block) && alpha == 1.0 && !moving {
            // Squares on one line across the picture are equally deep: the square is told by its place.
            if let Some(&(_, x, y)) = marked.iter().find(|m| m.0 == deep && middle(m.1, m.2) == at) {
                if g.grid.get(x, y).is_some_and(|c| c.tower.is_none()) {
                    marker(x, y);
                    ctx.set_global_alpha(alpha);
                }
            }
        }
    }
    ctx.set_global_alpha(1.0);
    // The squares a lesson points at, over the board as its markers are.
    let pulse = 0.55 + 0.45 * f64::from((g.time * 4.5).sin());
    for &(x, y) in glows.iter().filter(|_| !moving) {
        diamond(ctx, x, y, top(x, y));
        ctx.set_fill_style_str("rgba(105, 240, 120, 0.25)");
        ctx.fill();
        ctx.set_global_alpha(0.35);
        ctx.set_stroke_style_str("#d6ffdc");
        ctx.set_line_width(3.0 + 5.0 * pulse);
        ctx.stroke();
        ctx.set_global_alpha(1.0);
        ctx.set_stroke_style_str("#69f078");
        ctx.set_line_width(2.5);
        ctx.stroke();
    }
    aura(ctx, g, bard, height);
    for t in g.towers.iter().flatten().filter(|t| !moving && g.in_tune(t)) {
        let bob = (g.time * 4.0 + t.cell.0 as f32).sin() * 0.06;
        label(ctx, "♪", middle(t.cell.0, t.cell.1), BLOCK + 1.3 + bob, 15.0, "#ffffff");
    }
    // The flying portals, and under the near ones their light.
    if globe() {
        let ways = g.entrances();
        let sealed = |e: usize| path::route(&g.grid, &g.dist, spawns()[e]).is_none();
        let shut = g.phase == Phase::Build && ways.iter().any(|&e| sealed(e));
        portal(ctx, wormhole(), g.time, if shut { "#ef5350" } else { "#c58cff" }, if shut { "IN · sealed: will break walls" } else { "IN" });
        for (i, &e) in ways.iter().enumerate() {
            let (at, out) = ship_at(g, e);
            if out <= 0.0 {
                continue;
            }
            if out >= 1.0 && g.phase != Phase::Build && faces(at) >= 0.0 {
                beam(ctx, at);
            }
            ship(ctx, at, out, g.time, if sealed(e) { "#ef5350" } else if i == 0 { "#ff9a3c" } else { "#9fd0ff" });
        }
    }
    for c in g.creeps.iter().flatten().filter(|c| c.drop <= 0.0 && faces((c.x, c.y)) >= 0.0) {
        let (px, py) = project(c.x, c.y, c.kind.radius() * 2.0 + 0.25 + aloft(c));
        let wide = c.kind.radius() * 62.0;
        ctx.set_fill_style_str("rgba(0, 0, 0, 0.6)");
        ctx.fill_rect((px - wide / 2.0).into(), py.into(), wide.into(), 3.0);
        ctx.set_fill_style_str("#66bb6a");
        ctx.fill_rect((px - wide / 2.0).into(), py.into(), (wide * (c.hp / c.max_hp).clamp(0.0, 1.0)).into(), 3.0);
    }
    for (c, ((bx, by), at)) in g.crescendos.iter().filter_map(|c| Some((c, c.shot?))) {
        let fade = 1.0 - (g.time - at) / crate::crescendo::SHOT_SECS;
        if fade > 0.0 {
            let from = project(c.cell.0 as f32 + 0.5, c.cell.1 as f32 + 0.5, BLOCK + 1.3);
            let to = project(bx, by, 0.4);
            ctx.set_global_alpha(fade.into());
            ctx.begin_path();
            ctx.move_to(from.0.into(), from.1.into());
            ctx.line_to(to.0.into(), to.1.into());
            ctx.set_stroke_style_str("#fff3c4");
            ctx.set_line_width(3.0);
            ctx.stroke();
            ctx.set_global_alpha(1.0);
        }
    }
    // A shot starts at a tower's top and comes down on its pest.
    for p in &g.projs {
        let far = g.creeps.get(p.target).and_then(|c| c.as_ref())
            .map_or(0.0, |c| ((c.x - p.x).powi(2) + (c.y - p.y).powi(2)).sqrt());
        let (px, py) = project(p.x, p.y, 0.3 + (far / 2.5).min(1.0) * (BLOCK + 0.7));
        ctx.begin_path();
        let _ = ctx.arc(px.into(), py.into(), 4.0, 0.0, std::f64::consts::TAU);
        ctx.set_fill_style_str(p.color());
        ctx.fill();
        ctx.set_stroke_style_str("#14100e");
        ctx.set_line_width(1.0);
        ctx.stroke();
    }
    // Upgrades: a pip for each, power on the left of the tower and reach on the right.
    for t in g.towers.iter().flatten().filter(|_| !moving) {
        for (path, side) in [(Path::Power, -13.0), (Path::Reach, 9.0)] {
            ctx.set_fill_style_str(path.color());
            for i in 0..t.tiers[path as usize] {
                let (px, py) = project(t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.5, BLOCK + 0.12 + i as f32 * 0.2);
                ctx.fill_rect((px + side).into(), (py - 4.0).into(), 4.0, 4.0);
            }
        }
        if g.pending_sell {
            label(ctx, &format!("+{}", t.sale_price()), middle(t.cell.0, t.cell.1), BLOCK + 1.25, 13.0, "#ffd54f");
        }
    }
    // A gnawed shape shows how much of it is left.
    for piece in g.grid.pieces.iter().filter(|p| !moving && !p.cells.is_empty() && p.hp < p.max_hp) {
        let &(x, y) = piece.cells.first().unwrap();
        let (px, py) = project(x as f32 + 0.5, y as f32 + 0.5, BLOCK + 0.2);
        ctx.set_fill_style_str("rgba(0, 0, 0, 0.6)");
        ctx.fill_rect((px - 14.0).into(), py.into(), 28.0, 4.0);
        ctx.set_fill_style_str("#c62828");
        ctx.fill_rect((px - 14.0).into(), py.into(), (28.0 * (piece.hp / piece.max_hp).clamp(0.0, 1.0)).into(), 4.0);
    }
    for b in &g.bombs {
        let left = (b.explode_at - g.time).max(0.0);
        let (px, py) = project(b.cell.0 as f32 + 0.5, b.cell.1 as f32 + 0.5, top(b.cell.0, b.cell.1) + 0.3);
        ctx.begin_path();
        let _ = ctx.arc(px.into(), py.into(), 9.0, 0.0, std::f64::consts::TAU);
        ctx.set_fill_style_str("#0b0b0b");
        ctx.fill();
        ctx.set_stroke_style_str("#ff5252");
        ctx.set_line_width(1.5);
        ctx.stroke();
        // A spark that flickers faster as the fuse runs out.
        let flick = (g.time * (30.0 - left * 6.0)).sin() * 1.2 + 3.0;
        ctx.begin_path();
        let _ = ctx.arc((px + 7.0).into(), (py - 8.0).into(), flick.into(), 0.0, std::f64::consts::TAU);
        ctx.set_fill_style_str("#ffd54f");
        ctx.fill();
        label(ctx, &format!("{}", left.ceil()), middle(b.cell.0, b.cell.1), top(b.cell.0, b.cell.1) + 0.3, 12.0, "#ffffff");
    }
    for &((x, y), until) in &g.blasts {
        let age = 1.0 - ((until - g.time) / BLAST_SECS).clamp(0.0, 1.0);
        ground_circle(ctx, middle(x, y), 0.3, 0.4 + age * 1.3);
        ctx.set_fill_style_str(&format!("rgba(255, 154, 60, {:.2})", 0.8 * (1.0 - age)));
        ctx.fill();
    }
    if let (true, Some((x, y))) = (g.pending_bomb, g.ghost) {
        if g.grid.blocked(x, y) {
            diamond(ctx, x, y, top(x, y));
            ctx.set_fill_style_str("rgba(255, 82, 82, 0.5)");
            ctx.fill();
        }
    }
    fireworks(g, ctx, top);
    for f in &g.floats {
        let age = (f.until - g.time).max(0.0);
        label(ctx, &f.text, (f.x, f.y), 0.9 + (1.0 - age) * 0.8, 12.0, f.color);
    }
    // Marks lie on top, so that a tower in front does not hide the square it is asked for.
    let fits = g.ghost_valid();
    for &(x, y) in &held {
        diamond(ctx, x, y, top(x, y) + BLOCK);
        ctx.set_fill_style_str(if fits { "rgba(102, 187, 106, 0.5)" } else { "rgba(239, 83, 80, 0.55)" });
        ctx.fill();
    }
    if g.armed() || g.pending_walk {
        let blink = 0.35 + 0.25 * (g.time * 5.0).sin() as f64;
        for y in 0..grid_h() {
            for x in 0..grid_w() {
                if g.is_target(x, y) {
                    diamond(ctx, x, y, top(x, y));
                    ctx.set_fill_style_str(&format!("rgba(105, 240, 120, {blink:.2})"));
                    ctx.fill();
                }
            }
        }
    }
    let mark = |cell: (usize, usize), colour: &str| {
        diamond(ctx, cell.0, cell.1, top(cell.0, cell.1));
        ctx.set_stroke_style_str(colour);
        ctx.set_line_width(2.0);
        ctx.stroke();
    };
    if let Some(t) = g.selected_tower.and_then(|i| g.towers[i].as_ref()) {
        mark(t.cell, "#ffd54f");
    }
    if let (Some(cell), false) = (g.ghost, g.ghost_visible()) {
        mark(cell, "rgba(255, 255, 255, 0.6)");
    }
    ctx.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_board_and_what_stands_on_it_fit_the_canvas() {
        for (x, y) in [(0.0, 0.0), (grid_w() as f32, 0.0), (0.0, grid_h() as f32), (grid_w() as f32, grid_h() as f32)] {
            let (px, py) = project(x, y, 0.0);
            assert!((0.0..=WIDTH).contains(&px) && (0.0..=HEIGHT).contains(&py), "corner {x},{y} at {px},{py}");
        }
        // The tallest sprite, at the far corner, with a tower on a shape.
        let (_, top) = project(0.5, 0.5, BLOCK);
        assert!(top - ANCHOR.1 * SCALE >= 0.0, "cut off at the top: {top}");
        // The near corner is under the far one, and the right corner right of the left one.
        assert!(project(21.0, 21.0, 0.0).1 > project(0.0, 0.0, 0.0).1);
        assert!(project(21.0, 0.0, 0.0).0 > project(0.0, 21.0, 0.0).0);
        // Every sprite has its own place on the sheet.
        let mut seen = std::collections::HashSet::new();
        let kinds = crate::creep::DEFS.iter().map(|d| Sprite::Pest(d.kind, 0, 0));
        let towers = crate::tower::ALL_FAMILIES.into_iter().map(Sprite::Tower);
        for s in [Sprite::Block, Sprite::Bard(0, 0), Sprite::Crescendo].into_iter().chain(kinds).chain(towers) {
            // A shape's square has one place, kept from when it was a picture; the rest have eight.
            let sides = if matches!(s, Sprite::Block) { 1 } else { 8 };
            // The Bard stands or is in one of two halves of a stride; a pest has two halves of a step.
            let poses: Vec<Sprite> = match s {
                Sprite::Bard(..) => (0..3).map(|p| Sprite::Bard(0, p)).collect(),
                Sprite::Pest(k, ..) => (0..2).map(|p| Sprite::Pest(k, 0, p)).collect(),
                other => vec![other],
            };
            for (s, side) in poses.into_iter().flat_map(|s| (0..sides).map(move |side| (s, side))) {
                assert!(seen.insert(s.place(side)), "two sprites share a place");
            }
            assert_eq!(s.place(8), s.place(0), "once round is back to the start");
        }
        assert_eq!(seen.len(), 217);
        assert_eq!(seen.iter().max(), Some(&217), "the sheet ends with the last of them");
        // A walker changes feet as it goes and not while it stands; wings beat where it hangs.
        let walk: Vec<u8> = (0..40).map(|n| gait(Kind::White, (3.0 + n as f32 * 0.05, 4.0), 0.0, 0)).collect();
        assert!(walk.contains(&0) && walk.contains(&1));
        assert!((0..40).all(|n| gait(Kind::White, (3.0, 4.0), n as f32 * 0.05, 0) == walk[0]));
        let hang: Vec<u8> = (0..40).map(|n| gait(Kind::Blue, (3.0, 4.0), n as f32 * 0.05, 0)).collect();
        assert!(hang.contains(&0) && hang.contains(&1));
        // A pest walking down the board shows its front to an eye that has not moved.
        assert_eq!(heading((3.0, 3.0), (3.0, 3.2)), Some(0));
        assert_eq!(heading((3.0, 3.0), (2.8, 3.1)), Some(1));
        assert_eq!(heading((3.0, 3.0), (3.0, 2.8)), Some(2));
        assert_eq!(heading((3.0, 3.0), (3.2, 3.0)), Some(3));
        assert_eq!(heading((3.0, 3.0), (3.0, 3.0)), None);
    }

    #[test]
    fn the_camera_stays_on_the_picture_and_zooms_about_the_pointer() {
        let c = Camera::default();
        assert!(c.zoom > 1.0, "a little closer to begin with");
        let bard = project(10.5, 10.5, 0.0);
        let shown = c.show(bard);
        assert!((shown.0 - WIDTH / 2.0).abs() < 1.0 && (shown.1 - HEIGHT / 2.0).abs() < 1.0, "the Bard in the middle: {shown:?}");
        // What is under the pointer stays under it.
        let pointer = (700.0, 200.0);
        let held = c.see(pointer);
        let closer = c.zoomed(1.5, pointer);
        let again = closer.see(pointer);
        assert!((held.0 - again.0).abs() < 0.01 && (held.1 - again.1).abs() < 0.01);
        assert_eq!(closer.zoom, 2.4);
        // There and back.
        let p = closer.show(closer.see((123.0, 456.0)));
        assert!((p.0 - 123.0).abs() < 0.01 && (p.1 - 456.0).abs() < 0.01);
        // Limits: all the way out shows everything, and no pan leaves the picture.
        let out = c.zoomed(0.01, pointer);
        assert_eq!((out.zoom, out.at), (MIN_ZOOM, (WIDTH / 2.0, HEIGHT / 2.0)));
        assert_eq!(c.zoomed(100.0, pointer).zoom, MAX_ZOOM);
        let far = c.panned((1e6, -1e6));
        assert_eq!(far.see((WIDTH, 0.0)), (WIDTH, 0.0), "stopped at the corner");
        assert_eq!(far.panned((10.0, -10.0)), far);
        assert_ne!(c.panned((40.0, 0.0)), c);
    }

    #[test]
    fn going_round_the_board_keeps_it_whole_and_the_view_on_its_spot() {
        let spot = (4.5, 13.5);
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        for step in 0..16 {
            let angle = step as f32 * EIGHTH / 2.0;
            // What is seen at a point of the picture is the point that was put there.
            let (px, py) = place(spot.0, spot.1, BLOCK, angle);
            assert!(near(unplace(px, py, BLOCK, angle), spot), "angle {angle}");
            // The whole board stays in the picture, from every side.
            for (x, y) in [(0.0, 0.0), (grid_w() as f32, 0.0), (0.0, grid_h() as f32), (grid_w() as f32, grid_h() as f32)] {
                let (px, py) = place(x, y, 0.0, angle);
                assert!((0.0..=WIDTH).contains(&px) && (0.0..=HEIGHT).contains(&py), "corner {x},{y} at {px},{py}");
            }
        }
        // A quarter turn puts the far corner on the right.
        assert!(near(wheeled((0.5, 0.5), 2.0 * EIGHTH), (20.5, 0.5)));
        // The eye glides to its stop, and keeps looking at the spot it looked at.
        let c = Camera { zoom: 3.0, at: place(spot.0, spot.1, 0.0, 0.0), turn: 0, angle: 0.0 };
        let mut r = c.rotated(1);
        assert_eq!((r.turn, r.angle), (1, 0.0), "it only sets off");
        let mut frames = 0;
        while r.to_go() != 0.0 {
            let before = r.to_go().abs();
            r = r.stepped();
            assert!(r.to_go().abs() < before, "it gets nearer with every frame");
            assert!(near(unplace(r.at.0, r.at.1, 0.0, r.angle), spot), "{:?}", r);
            frames += 1;
            assert!(frames < 120, "it gets there in two seconds");
        }
        assert!((r.angle - EIGHTH).abs() < 1e-4 && r.side() == 1);
        assert_eq!(r.stepped(), r, "and stays");
        // To the left from the start is the short way to the last stop.
        let l = c.rotated(-1);
        assert_eq!(l.turn, 7);
        assert!(l.to_go() < 0.0 && l.settled().side() == 7);
        // Eight eighths are once round.
        let mut round = c;
        for _ in 0..8 {
            round = round.rotated(1).settled();
        }
        assert!(near(round.at, c.at) && round.turn == 0 && round.to_go().abs() < 1e-4);
    }

    #[test]
    fn a_roll_takes_things_round_the_middle_and_ends_where_they_belong() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4;
        assert!(near(wheeled((3.5, 7.5), 0.0), (3.5, 7.5)), "at rest at the end of the roll");
        assert!(near(wheeled((10.5, 10.5), 1.0), (10.5, 10.5)), "the middle stays");
        // A quarter back from the top's middle is the left's middle; the way round keeps its distance.
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!(near(wheeled((10.5, 0.5), -quarter), (0.5, 10.5)), "{:?}", wheeled((10.5, 0.5), -quarter));
        for i in 0..=10 {
            let (x, y) = wheeled((16.5, 4.5), quarter * i as f32 / 10.0);
            let far = ((x - 10.5).powi(2) + (y - 10.5).powi(2)).sqrt();
            assert!((far - 72f32.sqrt()).abs() < 1e-3);
        }
    }

    #[test]
    fn the_aura_rises_and_stays_by_the_bard() {
        for i in 0..MOTES {
            let mut last = None;
            for tick in 0..600 {
                let (rise, sway) = mote(i, tick as f32 / 60.0);
                assert!((0.0..1.0).contains(&rise));
                assert!(sway.abs() <= 0.33, "a mote strays {sway} squares from him");
                // It only goes up, until it starts again from his crown.
                if let Some(was) = last {
                    assert!(rise > was || rise < 0.02, "a mote fell from {was} to {rise}");
                }
                last = Some(rise);
            }
        }
        // They do not rise in step.
        let at: Vec<f32> = (0..MOTES).map(|i| mote(i, 3.0).0).collect();
        assert!(at.iter().any(|r| *r < 0.3) && at.iter().any(|r| *r > 0.7));
    }

    #[test]
    fn on_the_globe_a_click_finds_its_square_and_things_lean_away_from_the_middle() {
        crate::grid::set_globe(true);
        // The globe's middle is drawn where the flat board's is.
        let mid = grid_w() as f32 / 2.0;
        assert_eq!(place(mid, mid, 0.0, 0.0), (ORIGIN.0, ORIGIN.1 + FIELD as f32 * TILE / 4.0));
        for angle in [0.0, EIGHTH, 3.0 * EIGHTH] {
            for (x, y) in [(31.5, 31.5), (22.25, 27.5), (40.5, 19.75), (43.5, 43.5), (19.5, 31.5)] {
                for up in [0.0, BLOCK] {
                    let (px, py) = place(x, y, up, angle);
                    let (bx, by) = unplace(px, py, up, angle);
                    assert!((bx - x).abs() < 0.01 && (by - y).abs() < 0.01, "{x},{y} up {up} at {angle}: back at {bx},{by}");
                }
            }
        }
        // The ground falls away from the middle, and what stands far from it leans outward.
        let (near, far) = (place(mid, mid + 1.0, 0.0, 0.0), place(mid, mid + 12.0, 0.0, 0.0));
        assert!(far.1 > near.1);
        let flat_far = ORIGIN.1 + (FIELD as f32 + 12.0) * TILE / 4.0;
        assert!(far.1 > flat_far, "the ground drops: {} against {flat_far}", far.1);
        let (foot, head) = (place(mid + 12.0, mid - 12.0, 0.0, 0.0), place(mid + 12.0, mid - 12.0, 1.0, 0.0));
        assert!(head.0 > foot.0 + 1.0 && head.1 < foot.1, "a tower to the right leans right: {foot:?} {head:?}");
    }

    #[test]
    fn the_globes_portals_hang_in_the_sky_past_its_far_rim() {
        crate::grid::set_globe(true);
        set_camera(Camera::default());
        let at = |i: usize| (spawns()[i].0 as f32 + 0.5, spawns()[i].1 as f32 + 0.5);
        let (north, south, west, east) = (at(0), at(1), at(2), at(3));
        // The far one is over ground that is past the rim; the others are not.
        assert!(faces(north) < 0.0, "{}", faces(north));
        assert!(faces(south) > 0.0 && faces(west) > 0.0 && faces(east) > 0.0);
        // The middle, and where shapes are set out, face the eye.
        let mid = grid_w() as f32 / 2.0;
        assert!(faces((mid, mid)) > 0.5 && faces((mid - 10.0, mid - 10.0)) > 0.15);
        // The wormhole hangs there, whichever way the eye has gone round.
        let mut g = Game::new(3);
        for angle in [0.0, 3.0 * EIGHTH] {
            set_camera(Camera { angle, ..Camera::default() });
            let (at, sky) = (wormhole(), project(wormhole().0, wormhole().1, ALOFT));
            assert!(faces(at) < 0.0, "at {angle}");
            assert!(sky.0 > 300.0 && sky.0 < 480.0 && sky.1 > 60.0 && sky.1 < 330.0, "to one side: {sky:?}");
        }
        set_camera(Camera::default());
        // As a wave starts a ship flies out of it to the drop point, and after the wave back in.
        g.drops = vec![1];
        assert_eq!(ship_at(&g, 1), (wormhole(), 0.0), "in the wormhole between waves");
        g.next_wave();
        assert_eq!(ship_at(&g, 1), (wormhole(), 0.0), "sets off from it");
        g.time += crate::game::FLY_SECS / 2.0;
        let (half, out) = ship_at(&g, 1);
        assert!(out == 0.5 && (half.0 - mid).abs() < ASIDE && (half.1 - mid).abs() < ASIDE, "half-way is near the middle: {half:?}");
        g.time += crate::game::FLY_SECS;
        assert_eq!(ship_at(&g, 1), (south, 1.0));
        g.phase = Phase::Build;
        g.flown_at = g.time;
        assert_eq!(ship_at(&g, 1), (south, 1.0), "sets off for home");
        g.time += crate::game::FLY_SECS;
        assert_eq!(ship_at(&g, 1), (wormhole(), 0.0));
        // A far portal is drawn over the rim, in the picture; a pest falls from it to the ground.
        let (sky, ground) = (project(north.0, north.1, ALOFT), project(north.0, north.1, 0.0));
        assert!(sky.1 < ground.1 - 100.0 && sky.1 > 0.0 && sky.0 > 0.0 && sky.0 < 1040.0, "{sky:?} {ground:?}");
        let mut pest = crate::creep::Creep::new(Kind::White, north.0, north.1, 1.0);
        pest.drop = crate::game::DROP_SECS;
        assert_eq!(fall(&pest), ALOFT);
        pest.drop += 1.0;
        assert_eq!(fall(&pest), ALOFT, "waiting in the portal");
        pest.drop = 0.0;
        assert_eq!(fall(&pest), 0.0);
    }

    #[test]
    fn a_click_finds_the_square_it_is_drawn_on() {
        let px = |v: f32| (v / CELL_PX) as usize;
        for (x, y) in [(0, 0), (20, 0), (0, 20), (20, 20), (10, 10), (3, 17)] {
            // The middle of a square of ground.
            let (cx, cy) = project(x as f32 + 0.5, y as f32 + 0.5, 0.0);
            let at = pick(cx, cy, |_, _| false).unwrap();
            assert_eq!((px(at.0), px(at.1)), (x, y));
            // The middle of a shape's top, which is drawn higher up, over the ground behind it.
            let (tx, ty) = project(x as f32 + 0.5, y as f32 + 0.5, BLOCK);
            let at = pick(tx, ty, |a, b| (a, b) == (x, y)).unwrap();
            assert_eq!((px(at.0), px(at.1)), (x, y), "top of {x},{y}");
            let behind = pick(tx, ty, |_, _| false).map(|at| (px(at.0), px(at.1)));
            assert_ne!(behind, Some((x, y)), "without a shape the same point is other ground");
        }
        assert_eq!(pick(5.0, 5.0, |_, _| false), None, "beside the board");
        assert_eq!(pick(WIDTH - 5.0, HEIGHT - 5.0, |_, _| true), None);
    }
}
