//! A trial: the same game drawn as an isometric board, with sprites that
//! Bloodshot rendered (iso/sprites.blood, scripts/iso-sprites.py). It only
//! looks; the flat board above it is still the one that is played.
//! Shown when the page's address ends in `?iso`.

use crate::creep::Kind;
use crate::game::Game;
use crate::grid::{GRID_H, GRID_W, SPAWNS};
use crate::tower::Family;

use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

pub const SHEET: &str = "art/iso/sprites.png";
/// The canvas.
pub const WIDTH: f32 = 1040.0;
pub const HEIGHT: f32 = 640.0;

// The sheet, as scripts/iso-sprites.py packs it.
const CELL: (f32, f32) = (144.0, 256.0);
const ANCHOR: (f32, f32) = (72.0, 192.0);
const COLS: usize = 6;
/// A square's width in the sheet, and a unit of height.
const SHEET_TILE: f32 = 128.0;
const SHEET_UP: f32 = 78.384;

/// A square's width on the canvas; it is half as high.
const TILE: f32 = 48.0;
const SCALE: f32 = TILE / SHEET_TILE;
/// Where the board's far corner is.
const ORIGIN: (f32, f32) = (WIDTH / 2.0, 104.0);
/// How high a shape stands, in squares.
const BLOCK: f32 = 0.5;

#[derive(Clone, Copy)]
enum Sprite {
    Tile,
    Block,
    Tower(Family),
    Bard,
    Pest(Kind),
}

impl Sprite {
    fn index(self) -> usize {
        match self {
            Sprite::Tile => 0,
            Sprite::Block => 1,
            Sprite::Tower(f) => 2 + f as usize,
            Sprite::Bard => 9,
            Sprite::Pest(k) => 10 + match k {
                Kind::White => 0,
                Kind::Red => 1,
                Kind::Blue => 2,
                Kind::Yellow => 3,
                Kind::Orange => 4,
                Kind::Purple => 5,
                Kind::Slate => 6,
                Kind::Boss => 7,
            },
        }
    }
}

/// Where a point of the board is on the canvas. `x` and `y` are in squares,
/// `up` is its height in squares.
pub fn project(x: f32, y: f32, up: f32) -> (f32, f32) {
    (ORIGIN.0 + (x - y) * TILE / 2.0, ORIGIN.1 + (x + y) * TILE / 4.0 - up * SHEET_UP * SCALE)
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

/// The outline of a square, for marking it.
fn diamond(ctx: &CanvasRenderingContext2d, x: usize, y: usize) {
    let (x, y) = (x as f32, y as f32);
    ctx.begin_path();
    for (i, (dx, dy)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].into_iter().enumerate() {
        let (px, py) = project(x + dx, y + dy, 0.0);
        if i == 0 { ctx.move_to(px.into(), py.into()) } else { ctx.line_to(px.into(), py.into()) }
    }
    ctx.close_path();
}

pub fn draw(g: &Game, ctx: &CanvasRenderingContext2d, sheet: &HtmlImageElement) {
    ctx.set_fill_style_str("#12100e");
    ctx.fill_rect(0.0, 0.0, WIDTH.into(), HEIGHT.into());
    if !sheet.complete() || sheet.natural_width() == 0 {
        return;
    }
    // The ground lies under everything, so it goes first.
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            sprite(ctx, sheet, Sprite::Tile, (x as f32 + 0.5, y as f32 + 0.5), 0.0);
        }
    }
    for i in g.entrances() {
        let (x, y) = SPAWNS[i];
        diamond(ctx, x, y);
        ctx.set_fill_style_str("rgba(255, 82, 82, 0.55)");
        ctx.fill();
    }
    // The rest from the far corner to the near one, so that what is nearer covers what is behind it.
    let mut things: Vec<(f32, Sprite, (f32, f32), f32)> = Vec::new();
    for piece in &g.grid.pieces {
        for &(x, y) in &piece.cells {
            let at = (x as f32 + 0.5, y as f32 + 0.5);
            things.push((at.0 + at.1, Sprite::Block, at, 0.0));
        }
    }
    for t in g.towers.iter().flatten() {
        let at = (t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.5);
        things.push((at.0 + at.1 + 0.01, Sprite::Tower(t.family), at, BLOCK));
    }
    let (bard, height) = g.bard_at();
    things.push((bard.0 + bard.1, Sprite::Bard, bard, height));
    for c in g.creeps.iter().flatten() {
        things.push((c.x + c.y, Sprite::Pest(c.kind), (c.x, c.y), 0.0));
    }
    things.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, s, at, up) in things {
        sprite(ctx, sheet, s, at, up);
    }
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
        let kinds = crate::creep::DEFS.iter().map(|d| Sprite::Pest(d.kind));
        let towers = crate::tower::ALL_FAMILIES.into_iter().map(Sprite::Tower);
        for s in [Sprite::Tile, Sprite::Block, Sprite::Bard].into_iter().chain(kinds).chain(towers) {
            assert!(seen.insert(s.index()), "two sprites share a place");
        }
        assert_eq!(seen.len(), 18);
    }
}
