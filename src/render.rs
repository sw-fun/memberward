#![allow(deprecated)]

use crate::creep::Kind;
use crate::game::{Game, Phase};
use crate::grid::{CELL_PX, FLAME, GRID_H, GRID_W};
use crate::tower::tower_def;

use web_sys::CanvasRenderingContext2d;

fn cell_rect(ctx: &CanvasRenderingContext2d, x: usize, y: usize, inset: f32) {
    let p = CELL_PX;
    let _ = ctx.fill_rect(
        (x as f32 * p + inset).into(),
        (y as f32 * p + inset).into(),
        ((p - inset * 2.0)).into(),
        ((p - inset * 2.0)).into(),
    );
}

fn stroke_rect(ctx: &CanvasRenderingContext2d, x: usize, y: usize, inset: f32) {
    let p = CELL_PX;
    let _ = ctx.stroke_rect(
        (x as f32 * p + inset).into(),
        (y as f32 * p + inset).into(),
        ((p - inset * 2.0)).into(),
        ((p - inset * 2.0)).into(),
    );
}

fn circle(ctx: &CanvasRenderingContext2d, x: f32, y: f32, r: f32) {
    let _ = ctx.begin_path();
    let _ = ctx.arc((x * CELL_PX).into(), (y * CELL_PX).into(), (r * CELL_PX).into(), 0.0, 6.2832);
}

fn text(ctx: &CanvasRenderingContext2d, s: &str, x: f32, y: f32, px: f32, color: &str, center: bool) {
    ctx.set_font(&format!("{}px sans-serif", px));
    ctx.set_fill_style(&color.into());
    if center {
        ctx.set_text_align("center");
    } else {
        ctx.set_text_align("left");
    }
    let _ = ctx.fill_text(s, (x * CELL_PX).into(), (y * CELL_PX).into());
}

pub fn draw(g: &Game, ctx: &CanvasRenderingContext2d) {
    ctx.set_fill_style(&"#1a1512".into());
    let _ = ctx.fill_rect(0.0, 0.0, (GRID_W as f32 * CELL_PX).into(), (GRID_H as f32 * CELL_PX).into());

    for y in 0..GRID_H {
        for x in 0..GRID_W {
            ctx.set_stroke_style(&"#2a221c".into());
            stroke_rect(ctx, x, y, 0.0);
        }
    }

    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let Some(cell) = g.grid.get(x, y) else { continue };
            if let Some(b) = cell.boost {
                if cell.piece.is_none() {
                    ctx.set_fill_style(&b.color().into());
                    cell_rect(ctx, x, y, 12.0);
                    text(ctx, b.letter(), x as f32 + 0.5, y as f32 + 0.72, 14.0, "#14100e", true);
                }
            }
        }
    }

    for (pid, piece) in g.grid.pieces.iter().enumerate() {
        if piece.cells.is_empty() {
            continue; // destroyed
        }
        for (i, &(x, y)) in piece.cells.iter().enumerate() {
            let dmg_alpha = (piece.hp / piece.max_hp).clamp(0.25, 1.0);
            ctx.set_fill_style(&format!("rgba(90,70,50,{:.2})", dmg_alpha).into());
            cell_rect(ctx, x, y, 1.5);
            ctx.set_stroke_style(&"#8a6d4f".into());
            stroke_rect(ctx, x, y, 1.5);
            let boost = piece.boosts[i];
            let map_boost = g.grid.get(x, y).and_then(|c| c.boost);
            let b = boost.or(map_boost);
            if let Some(b) = b {
                text(ctx, b.letter(), x as f32 + 0.5, y as f32 + 0.72, 14.0, b.color(), true);
            }
            if g.selected_tower.is_none() && pid == usize::MAX {
                let _ = pid;
            }
        }
        if piece.hp < piece.max_hp {
            let &(x, y) = piece.cells.first().unwrap();
            let w = CELL_PX * piece.cells.len() as f32 * 0.8;
            ctx.set_fill_style(&"#c62828".into());
            let _ = ctx.fill_rect(
                ((x as f32) * CELL_PX + 2.0).into(),
                ((y as f32) * CELL_PX - 5.0).into(),
                (w * (piece.hp / piece.max_hp)).into(),
                3.0.into(),
            );
        }
    }

    if g.time < g.chill_flame_until {
        circle(ctx, FLAME.0 as f32 + 0.5, FLAME.1 as f32 + 0.5, 2.5);
        ctx.set_fill_style(&"rgba(129,212,250,0.10)".into());
        let _ = ctx.fill();
    }
    if let Some(((gx, gy), until)) = g.gravity {
        if g.time < until {
            circle(ctx, gx, gy, 2.5);
            ctx.set_fill_style(&"rgba(206,147,216,0.12)".into());
            let _ = ctx.fill();
        }
    }

    let flick = (g.time * 6.0).sin() * 0.06 + 1.0;
    circle(ctx, FLAME.0 as f32 + 0.5, FLAME.1 as f32 + 0.5, 0.5 * flick);
    ctx.set_fill_style(&"#ff9a3c".into());
    let _ = ctx.fill();
    circle(ctx, FLAME.0 as f32 + 0.5, FLAME.1 as f32 + 0.5, 0.3 * flick);
    ctx.set_fill_style(&"#ffe082".into());
    let _ = ctx.fill();

    for t in g.towers.iter().flatten() {
        let (x, y) = t.cell;
        if g.selected_tower.map(|s| g.towers[s].as_ref().map(|st| st.cell) == Some(t.cell)).unwrap_or(false) {
            let (_, _, range) = g.tower_stats_ref(t);
            circle(ctx, x as f32 + 0.5, y as f32 + 0.5, range);
            ctx.set_fill_style(&"rgba(255,255,255,0.07)".into());
            let _ = ctx.fill();
            ctx.set_stroke_style(&tower_def(t.family).family.color().into());
            stroke_rect(ctx, x, y, 0.0);
        }
        ctx.set_fill_style(&t.family.color().into());
        circle(ctx, x as f32 + 0.5, y as f32 + 0.5, 0.3);
        let _ = ctx.fill();
        text(ctx, t.family.letter(), x as f32 + 0.5, y as f32 + 0.66, 15.0, "#14100e", true);
        for i in 0..t.levels {
            let px = x as f32 + 0.2 + i as f32 * 0.15;
            ctx.set_fill_style(&match t.path {
                crate::tower::Path::Red => "#e53935".into(),
                _ => "#1e88e5".into(),
            });
            let _ = ctx.fill_rect((px * CELL_PX).into(), ((y as f32 + 0.85) * CELL_PX).into(), (0.1 * CELL_PX).into(), (0.08 * CELL_PX).into());
        }
        if t.buff.as_ref().map(|b| g.time < b.until).unwrap_or(false) {
            ctx.set_fill_style(&"#ffd54f".into());
            circle(ctx, x as f32 + 0.5, y as f32 + 0.08, 0.08);
            let _ = ctx.fill();
        }
    }

    for c in g.creeps.iter().flatten() {
        let r = c.kind.radius();
        if let Some((tx, ty)) = c.attacking {
            ctx.set_stroke_style(&"#ff5252".into());
            stroke_rect(ctx, tx, ty, 2.0);
        }
        circle(ctx, c.x, c.y, r);
        ctx.set_fill_style(&c.kind.color().into());
        let _ = ctx.fill();
        if c.flash > 0.0 {
            ctx.set_stroke_style(&"#ffffff".into());
            let _ = ctx.stroke();
        }
        let hp_frac = (c.hp / c.max_hp).clamp(0.0, 1.0);
        let w = r * 2.2;
        ctx.set_fill_style(&"rgba(0,0,0,0.55)".into());
        let _ = ctx.fill_rect(((c.x - w / 2.0) * CELL_PX).into(), ((c.y - r - 0.22) * CELL_PX).into(), (w * CELL_PX).into(), (0.1 * CELL_PX).into());
        ctx.set_fill_style(&"#66bb6a".into());
        let _ = ctx.fill_rect(((c.x - w / 2.0) * CELL_PX).into(), ((c.y - r - 0.22) * CELL_PX).into(), (w * CELL_PX * hp_frac).into(), (0.1 * CELL_PX).into());
        if Kind::Boss == c.kind {
            text(ctx, "BOSS", c.x, c.y - r - 0.35, 11.0, "#ef5350", true);
        }
    }

    for p in &g.projs {
        circle(ctx, p.x, p.y, 0.09);
        ctx.set_fill_style(&p.color().into());
        let _ = ctx.fill();
    }

    for f in &g.floats {
        let age = (f.until - g.time).max(0.0);
        text(ctx, &f.text, f.x, f.y - (1.0 - age) * 0.8, 13.0, f.color, true);
    }

    if g.ghost_visible() {
        let (gx, gy) = g.ghost.unwrap();
        let valid = g.ghost_valid();
        let color = if valid { "rgba(102,187,106,0.45)" } else { "rgba(239,83,80,0.45)" };
        let piece = g.hand.as_ref().unwrap();
        for &(dx, dy) in &piece.cells {
            let (x, y) = (gx as i32 + dx, gy as i32 + dy);
            if x < 0 || y < 0 || x >= GRID_W as i32 || y >= GRID_H as i32 {
                continue;
            }
            ctx.set_fill_style(&color.into());
            cell_rect(ctx, x as usize, y as usize, 1.5);
        }
        text(
            ctx,
            &format!("R/r-click rotate, click to place (-{}g)", piece.cost()),
            gx as f32 + 0.5,
            gy as f32 - 0.15,
            12.0,
            "#e8dcc8",
            true,
        );
    }

    if g.phase == Phase::Build && g.wave == 0 {
        text(ctx, "Buy a piece, place it, add towers, then NEXT WAVE", 10.5, 3.2, 16.0, "#e8dcc8", true);
    }
    if g.card_targeting.is_some() {
        text(ctx, "Click a tower to target the card", 10.5, 2.0, 15.0, "#ffd54f", true);
    }
    if let Some((banner, until)) = &g.banner {
        if g.time < *until {
            text(ctx, banner, 10.5, 10.5, 40.0, "rgba(232,220,200,0.9)", true);
        }
    }
    if let Some(won) = g.over {
        ctx.set_fill_style(&"rgba(10,8,6,0.75)".into());
        let _ = ctx.fill_rect(0.0, 0.0, (GRID_W as f32 * CELL_PX).into(), (GRID_H as f32 * CELL_PX).into());
        let msg = if won { "THE FLAME SURVIVES!" } else { "THE FLAME DIED" };
        text(ctx, msg, 10.5, 10.0, 36.0, if won { "#ffd54f" } else { "#ef5350" }, true);
        text(ctx, &format!("waves: {}  kills: {}", g.wave, g.kills), 10.5, 11.2, 18.0, "#e8dcc8", true);
    }
}
