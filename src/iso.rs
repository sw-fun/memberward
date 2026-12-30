//! A trial: the same game drawn as an isometric board, with sprites that
//! Bloodshot rendered (iso/sprites.blood, scripts/iso-sprites.py). Clicks on
//! it are turned into the flat board's own, so both play the same game.
//! Shown when the page's address ends in `?iso`.

use crate::creep::Kind;
use crate::game::{Game, Phase, BLAST_SECS};
use crate::path;
use crate::render;
use crate::grid::{CELL_PX, GRID_H, GRID_W, SPAWNS};
use crate::tower::{Family, Path};

use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

pub const SHEET: &str = "art/iso/sprites.png";
/// The canvas.
pub const WIDTH: f32 = 1040.0;
pub const HEIGHT: f32 = 1040.0;

// The sheet, as scripts/iso-sprites.py packs it.
const CELL: (f32, f32) = (144.0, 256.0);
const ANCHOR: (f32, f32) = (72.0, 192.0);
const COLS: usize = 10;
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
    /// Quarter turns of the eye about the board's upright axis, 0 to 3.
    pub turn: u8,
}

pub const MIN_ZOOM: f32 = 1.0;
pub const MAX_ZOOM: f32 = 4.0;

impl Default for Camera {
    /// A little closer than the whole board, on the Bard's first place.
    fn default() -> Self {
        Camera { zoom: 1.6, at: place(GRID_W as f32 / 2.0, GRID_H as f32 / 2.0, 0.0, 0), turn: 0 }.kept()
    }
}

impl Camera {
    /// Where a point of the whole picture is on the canvas.
    pub fn show(self, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - self.at.0) * self.zoom + WIDTH / 2.0, (y - self.at.1) * self.zoom + HEIGHT / 2.0)
    }

    /// The point of the whole picture that is at a point of the canvas.
    pub fn see(self, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - WIDTH / 2.0) / self.zoom + self.at.0, (y - HEIGHT / 2.0) / self.zoom + self.at.1)
    }

    /// Never closer or further than allowed, and never past the picture's edges.
    fn kept(self) -> Camera {
        let zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let (half_w, half_h) = (WIDTH / 2.0 / zoom, HEIGHT / 2.0 / zoom);
        Camera { zoom, at: (self.at.0.clamp(half_w, WIDTH - half_w), self.at.1.clamp(half_h, HEIGHT - half_h)), ..self }
    }

    /// Closer or further by a factor, keeping the point of the canvas under the pointer where it is.
    pub fn zoomed(self, by: f32, about: (f32, f32)) -> Camera {
        let held = self.see(about);
        let zoom = (self.zoom * by).clamp(MIN_ZOOM, MAX_ZOOM);
        let at = (held.0 - (about.0 - WIDTH / 2.0) / zoom, held.1 - (about.1 - HEIGHT / 2.0) / zoom);
        Camera { zoom, at, ..self }.kept()
    }

    /// Round the board by quarter turns, clockwise seen from above for positive
    /// `by`, looking at the same spot of the board as before.
    pub fn rotated(self, by: i8) -> Camera {
        let turn = (self.turn as i8 + by).rem_euclid(4) as u8;
        // The spot of ground in the middle of the view, before and after.
        let across = (self.at.0 - ORIGIN.0) / (TILE / 2.0);
        let down = (self.at.1 - ORIGIN.1) / (TILE / 4.0);
        let spot = turned(((down + across) / 2.0, (down - across) / 2.0), 4 - self.turn % 4);
        let at = place(spot.0, spot.1, 0.0, turn);
        Camera { at, turn, ..self }.kept()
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
}

pub fn camera() -> Camera {
    CAMERA.get()
}

pub fn set_camera(c: Camera) {
    CAMERA.set(c);
}

#[derive(Clone, Copy)]
enum Sprite {
    Tile,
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
    /// Its place on the sheet. Models are there four times, each a quarter turn of the eye
    /// further to the right; `side` picks one of them.
    fn place(self, side: u8) -> usize {
        let side = (side % 4) as usize;
        match self {
            Sprite::Tile => 0,
            Sprite::Block => 1,
            Sprite::Tower(f) => 2 + 4 * (f as usize) + side,
            Sprite::Bard(_, pose) => 30 + 4 * (pose % 3) as usize + side,
            Sprite::Pest(k, _, pose) => 42 + side + 4 * (pose % 2) as usize + 8 * match k {
                Kind::White => 0,
                Kind::Red => 1,
                Kind::Blue => 2,
                Kind::Yellow => 3,
                Kind::Orange => 4,
                Kind::Purple => 5,
                Kind::Slate => 6,
                Kind::Boss => 7,
            },
            Sprite::Crescendo => 106 + side,
        }
    }

    /// The same for the eye where it is now: a model shows the side that is turned to it.
    fn index(self) -> usize {
        let facing = match self {
            Sprite::Pest(_, facing, _) | Sprite::Bard(facing, _) => facing,
            _ => 0,
        };
        self.place(facing + camera().turn)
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
    place(x, y, up, camera().turn)
}

/// The same, seen from a given corner.
fn place(x: f32, y: f32, up: f32, turn: u8) -> (f32, f32) {
    let (x, y) = turned((x, y), turn);
    (ORIGIN.0 + (x - y) * TILE / 2.0, ORIGIN.1 + (x + y) * TILE / 4.0 - up * SHEET_UP * SCALE)
}

/// A point of the board after so many quarter turns about its middle. The board
/// stands still; this is where the point is for an eye that went round it.
fn turned((x, y): (f32, f32), turn: u8) -> (f32, f32) {
    let (w, h) = (GRID_W as f32, GRID_H as f32);
    match turn % 4 {
        0 => (x, y),
        1 => (h - y, x),
        2 => (w - x, h - y),
        _ => (y, w - x),
    }
}

/// How high a shape hops on its way to the board's other side, in squares.
const HOP: f32 = 0.9;

/// A point of the board after the board went round its middle by an angle, as the flat board
/// shows a roll: positive is clockwise there.
fn wheeled((x, y): (f32, f32), angle: f32) -> (f32, f32) {
    let (cx, cy) = (GRID_W as f32 / 2.0, GRID_H as f32 / 2.0);
    let (dx, dy) = (x - cx, y - cy);
    (cx + dx * angle.cos() - dy * angle.sin(), cy + dx * angle.sin() + dy * angle.cos())
}

/// How near a point is to the eye: what is nearer is drawn later.
fn depth(at: (f32, f32)) -> f32 {
    let (x, y) = turned(at, camera().turn);
    x + y
}

/// The point of the board, in squares, that is drawn at a point of the canvas if it is `up` high.
fn unproject(px: f32, py: f32, up: f32) -> (f32, f32) {
    let across = (px - ORIGIN.0) / (TILE / 2.0);
    let down = (py - ORIGIN.1 + up * SHEET_UP * SCALE) / (TILE / 4.0);
    turned(((down + across) / 2.0, (down - across) / 2.0), 4 - camera().turn % 4)
}

/// Which point of the flat board, in its pixels, a point of this canvas means:
/// the top of a shape if one is drawn there, else the ground. `None` beside the board.
pub fn pick(px: f32, py: f32, raised: impl Fn(usize, usize) -> bool) -> Option<(f32, f32)> {
    let on_board = |(x, y): (f32, f32)| x >= 0.0 && y >= 0.0 && x < GRID_W as f32 && y < GRID_H as f32;
    let top = unproject(px, py, BLOCK);
    let at = if on_board(top) && raised(top.0 as usize, top.1 as usize) { top } else { unproject(px, py, 0.0) };
    on_board(at).then_some((at.0 * CELL_PX, at.1 * CELL_PX))
}

/// `pick` with the shapes as they were last drawn.
pub fn pick_drawn(px: f32, py: f32) -> Option<(f32, f32)> {
    let (px, py) = camera().see((px, py));
    RAISED.with_borrow(|r| pick(px, py, |x, y| r.get(y * GRID_W + x).copied().unwrap_or(false)))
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
        Sprite::Tile | Sprite::Block => 0.0,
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
    (x / WIDTH, y / HEIGHT)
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
    ctx.set_fill_style_str("#12100e");
    ctx.fill_rect(0.0, 0.0, WIDTH.into(), HEIGHT.into());
    if !sheet.complete() || sheet.natural_width() == 0 {
        return;
    }
    let cam = camera();
    let corner = cam.show((0.0, 0.0));
    ctx.save();
    let _ = ctx.translate(corner.0.into(), corner.1.into());
    let _ = ctx.scale(cam.zoom.into(), cam.zoom.into());
    // The ground lies under everything, so it goes first.
    // From the far corner, so that a tile's top covers the edge of the one behind it.
    let mut tiles: Vec<(f32, f32)> = (0..GRID_W * GRID_H).map(|i| ((i % GRID_W) as f32 + 0.5, (i / GRID_W) as f32 + 0.5)).collect();
    tiles.sort_by(|a, b| depth(*a).total_cmp(&depth(*b)));
    for at in tiles {
        sprite(ctx, sheet, Sprite::Tile, at, 0.0);
    }
    for i in g.entrances() {
        let (x, y) = SPAWNS[i];
        diamond(ctx, x, y, 0.0);
        ctx.set_fill_style_str("rgba(255, 82, 82, 0.55)");
        ctx.fill();
    }
    let raised = |x: usize, y: usize| g.grid.get(x, y).is_some_and(|c| c.piece.is_some());
    RAISED.with_borrow_mut(|r| {
        r.clear();
        r.extend((0..GRID_W * GRID_H).map(|i| raised(i % GRID_W, i / GRID_W)));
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
    for y in 0..GRID_H {
        for x in 0..GRID_W {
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
            let (px, py) = project(at.0, at.1, 0.0);
            ctx.begin_path();
            let _ = ctx.ellipse(px.into(), py.into(), r, r * 0.6, 0.0, 0.0, std::f64::consts::TAU);
            ctx.set_fill_style_str(colour);
            ctx.fill();
        };
        if let Some(goal) = g.goal {
            let dist = path::flow_to(&g.grid, goal);
            for e in g.entrances() {
                for (x, y) in path::route(&g.grid, &dist, SPAWNS[e]).unwrap_or_default() {
                    dot(middle(x, y), 2.0, "rgba(255, 154, 60, 0.55)");
                }
            }
            for (x, y) in g.walk_route().into_iter().skip(1) {
                dot(middle(x, y), 4.0, "#efe6d2");
            }
        }
        for (i, edge) in g.entrances().into_iter().enumerate() {
            let (sx, sy) = SPAWNS[edge];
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
            ground_circle(ctx, middle(sx, sy), 0.0, 0.42);
            ctx.set_fill_style_str(colour);
            ctx.fill();
            label(ctx, "IN", middle(sx, sy), 0.0, 10.0, "#14100e");
            if route.is_none() {
                label(ctx, "sealed: will break walls", middle(sx.clamp(3, GRID_W - 4), sy.clamp(1, GRID_H - 2)), 0.6, 12.0, colour);
            }
        }
    }
    for c in g.creeps.iter().flatten().filter(|c| c.elite) {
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
    if let Some(c) = &g.crescendo {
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
            things.push((depth((c.x, c.y)), Sprite::Pest(c.kind, facing, gait(c.kind, (c.x, c.y), g.time, i)), (c.x, c.y), 0.0, 1.0));
        }
    });
    // The shape in the hand, where it would land.
    let mut held: Vec<(usize, usize)> = Vec::new();
    if let (true, Some((gx, gy)), Some(piece)) = (g.ghost_visible(), g.ghost, g.hand.as_ref()) {
        for &(dx, dy) in &piece.cells {
            let (x, y) = (gx as i32 + dx, gy as i32 + dy);
            if x >= 0 && y >= 0 && x < GRID_W as i32 && y < GRID_H as i32 {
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
        if wide > 0.0 {
            ground_circle(ctx, (at.0 + 0.06, at.1 - 0.06), up, wide);
            ctx.set_fill_style_str("rgba(0, 0, 0, 0.3)");
            ctx.fill();
        }
        sprite(ctx, sheet, s, at, up + step(s, at));
        if matches!(s, Sprite::Block) && alpha == 1.0 && !moving {
            if let Some(&(_, x, y)) = marked.iter().find(|m| m.0 == deep) {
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
    for c in g.creeps.iter().flatten() {
        let (px, py) = project(c.x, c.y, c.kind.radius() * 2.0 + 0.25);
        let wide = c.kind.radius() * 62.0;
        ctx.set_fill_style_str("rgba(0, 0, 0, 0.6)");
        ctx.fill_rect((px - wide / 2.0).into(), py.into(), wide.into(), 3.0);
        ctx.set_fill_style_str("#66bb6a");
        ctx.fill_rect((px - wide / 2.0).into(), py.into(), (wide * (c.hp / c.max_hp).clamp(0.0, 1.0)).into(), 3.0);
    }
    if let Some((c, ((bx, by), at))) = g.crescendo.as_ref().and_then(|c| Some((c, c.shot?))) {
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
        for y in 0..GRID_H {
            for x in 0..GRID_W {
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
        for (x, y) in [(0.0, 0.0), (GRID_W as f32, 0.0), (0.0, GRID_H as f32), (GRID_W as f32, GRID_H as f32)] {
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
        for s in [Sprite::Tile, Sprite::Block, Sprite::Bard(0, 0), Sprite::Crescendo].into_iter().chain(kinds).chain(towers) {
            // The ground and the shapes look the same from every side; the rest has four.
            let sides = if matches!(s, Sprite::Tile | Sprite::Block) { 1 } else { 4 };
            // The Bard stands or is in one of two halves of a stride; a pest has two halves of a step.
            let poses: Vec<Sprite> = match s {
                Sprite::Bard(..) => (0..3).map(|p| Sprite::Bard(0, p)).collect(),
                Sprite::Pest(k, ..) => (0..2).map(|p| Sprite::Pest(k, 0, p)).collect(),
                other => vec![other],
            };
            for (s, side) in poses.into_iter().flat_map(|s| (0..sides).map(move |side| (s, side))) {
                assert!(seen.insert(s.place(side)), "two sprites share a place");
            }
            assert_eq!(s.place(4), s.place(0), "once round is back to the start");
        }
        assert_eq!(seen.len(), 110);
        assert_eq!(seen.iter().max(), Some(&109), "the sheet has no gaps");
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
        for turn in 0..4u8 {
            // A full circle of quarter turns, and each undone by the turns that are left.
            let there = turned(spot, turn);
            assert_eq!(turned(there, 4 - turn), spot, "turn {turn}");
            // Every square is still on the board, and no two share a place.
            let mut seen = std::collections::HashSet::new();
            for y in 0..GRID_H {
                for x in 0..GRID_W {
                    let (tx, ty) = turned((x as f32 + 0.5, y as f32 + 0.5), turn);
                    assert!(tx > 0.0 && ty > 0.0 && tx < GRID_W as f32 && ty < GRID_H as f32);
                    assert!(seen.insert((tx as usize, ty as usize)));
                }
            }
        }
        assert_eq!(turned((0.5, 0.5), 1), (20.5, 0.5), "the far corner goes to the right");
        // The camera keeps looking at the spot it looked at.
        let c = Camera { zoom: 3.0, at: place(spot.0, spot.1, 0.0, 0), turn: 0 };
        let r = c.rotated(1);
        assert_eq!(r.turn, 1);
        let seen = place(spot.0, spot.1, 0.0, 1);
        assert!((r.at.0 - seen.0).abs() < 0.01 && (r.at.1 - seen.1).abs() < 0.01, "{:?} {seen:?}", r.at);
        assert_eq!(c.rotated(-1).turn, 3);
        assert_eq!(c.rotated(1).rotated(1).rotated(1).rotated(1), c);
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
