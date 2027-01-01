//! Playing with a finger. A held shape waits on the board, where it can be
//! dragged and turned before it is placed, because a finger can't hover.

use crate::game::Game;
use crate::grid::{CELL_PX, grid_h, grid_w};

/// How far beside a target a tap may land, in cells.
const REACH: f32 = 1.3;

/// Width and height of the held shape.
fn size(g: &Game) -> (i32, i32) {
    let cells = g.hand.iter().flat_map(|p| &p.cells);
    cells.fold((1, 1), |(w, h), &(x, y)| (w.max(x as i32 + 1), h.max(y as i32 + 1)))
}

/// Moves the waiting shape here, or as near as the board allows.
fn put(g: &mut Game, x: i32, y: i32) {
    let (w, h) = size(g);
    let at = (x.clamp(0, grid_w() as i32 - w) as usize, y.clamp(0, grid_h() as i32 - h) as usize);
    g.stage = Some(at);
    g.ghost = g.stage;
}

/// Keeps the held shape on show, at first in a free place near the Bard.
pub fn hold(g: &mut Game) {
    if g.hand.is_none() {
        g.stage = None;
    }
    if !g.touch || g.hand.is_none() || g.armed() {
        return;
    }
    let (x, y) = g.stage.unwrap_or_else(|| {
        let bard = g.grid.bard;
        (0..grid_w() * grid_h())
            .map(|i| (i % grid_w(), i / grid_w()))
            .filter(|&(x, y)| g.hand_fits(x, y))
            .min_by_key(|&(x, y)| x.abs_diff(bard.0).pow(2) + y.abs_diff(bard.1).pow(2))
            .unwrap_or(bard)
    });
    put(g, x as i32, y as i32);
}

/// Moves the middle of the shape to a cell.
pub fn centre_on(g: &mut Game, (x, y): (usize, usize)) {
    let (w, h) = size(g);
    put(g, x as i32 - (w - 1) / 2, y as i32 - (h - 1) / 2);
}

/// Moves the shape as far as the finger went from where the drag began.
pub fn drag(g: &mut Game, from: (usize, usize), (dx, dy): (i32, i32)) {
    put(g, from.0 as i32 + dx, from.1 as i32 + dy);
}

/// Turns the shape about its middle.
pub fn turn(g: &mut Game) {
    let (w, h) = size(g);
    g.rotate_hand();
    if let Some((x, y)) = g.stage {
        let (nw, nh) = size(g);
        put(g, x as i32 + (w - nw) / 2, y as i32 + (h - nh) / 2);
    }
}

pub fn place(g: &mut Game) {
    if let Some((x, y)) = g.stage {
        g.place_hand(x, y);
        if g.hand.is_none() {
            (g.stage, g.ghost) = (None, None);
        }
    }
}

/// The point a tap is meant for: squares are small for a finger, so one just
/// beside a target counts as on it.
pub fn aim(g: &Game, (px, py): (f32, f32)) -> (f32, f32) {
    let (x, y) = (px / CELL_PX, py / CELL_PX);
    if !g.armed() || x < 0.0 || y < 0.0 || g.is_target(x as usize, y as usize) {
        return (px, py);
    }
    let far = |c: &(usize, usize)| (c.0 as f32 + 0.5 - x).hypot(c.1 as f32 + 0.5 - y);
    (0..grid_w() * grid_h())
        .map(|i| (i % grid_w(), i / grid_w()))
        .filter(|c| far(c) < REACH && g.is_target(c.0, c.1))
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .map_or((px, py), |(x, y)| ((x as f32 + 0.5) * CELL_PX, (y as f32 + 0.5) * CELL_PX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tower::Family;

    #[test]
    fn a_shape_waits_on_the_board_until_it_is_placed() {
        for seed in 1..=40 {
            let mut g = Game::new(seed);
            g.touch = true;
            g.buy_offer();
            hold(&mut g);
            assert!(g.ghost_visible() && g.ghost_valid(), "seed {seed}");
            let on_board = |g: &Game| {
                let (x, y) = g.stage.unwrap();
                g.hand.as_ref().unwrap().cells.iter().all(|c| x + (c.0 as usize) < grid_w() && y + (c.1 as usize) < grid_h())
            };
            // It can't leave the board, however far it is dragged or turned.
            let from = g.stage.unwrap();
            for to in [(-99, 3), (99, 99), (4, -99)] {
                drag(&mut g, from, to);
                for _ in 0..4 {
                    assert!(on_board(&g), "seed {seed}");
                    turn(&mut g);
                }
            }
            // On the Bard it doesn't fit, or it stays in hand.
            let first = g.hand.as_ref().unwrap().cells[0];
            let bard = g.grid.bard;
            drag(&mut g, bard, (-(first.0 as i32), -(first.1 as i32)));
            place(&mut g);
            assert!(g.hand.is_some(), "seed {seed}");
            drag(&mut g, from, (0, 0));
            while !g.ghost_valid() {
                turn(&mut g);
            }
            place(&mut g);
            hold(&mut g);
            assert!(g.hand.is_none() && g.stage.is_none() && g.ghost.is_none());
        }
    }

    #[test]
    fn a_tap_beside_a_block_means_the_block() {
        let mut g = Game::new(3);
        g.touch = true;
        g.buy_offer();
        hold(&mut g);
        place(&mut g);
        let (x, y) = g.grid.pieces[0].cells[0];
        g.toggle_pending_family(Family::White);
        let near = aim(&g, ((x as f32 - 0.3) * CELL_PX, (y as f32 + 0.5) * CELL_PX));
        assert!(g.is_target((near.0 / CELL_PX) as usize, (near.1 / CELL_PX) as usize));
        assert_eq!(aim(&g, (5.0, 5.0)), (5.0, 5.0));
    }
}
