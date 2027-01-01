#![allow(deprecated)]

use crate::crescendo;
use crate::creep::Kind;
use crate::game::{Game, Phase, BLAST_SECS, WELL_RANGE};
use crate::grid::{Boost, Roll, View, CELL_PX, flame, grid_h, grid_w, spawns};
use crate::path;
use crate::colour::mix;
use crate::tune::TUNE_SECS;
use crate::tower::{Family, Path, Tower, ALL_FAMILIES};

use web_sys::{CanvasRenderingContext2d, Path2d};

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

/// Runs `f` with the origin at a board position and `unit` boxes to `size` cells.
fn boxed(ctx: &CanvasRenderingContext2d, (x, y): (f32, f32), size: f32, unit: f32, f: impl FnOnce()) {
    let k = size * CELL_PX / unit;
    ctx.save();
    let _ = ctx.translate(((x - size / 2.0) * CELL_PX).into(), ((y - size / 2.0) * CELL_PX).into());
    let _ = ctx.scale(k.into(), k.into());
    f();
    ctx.restore();
}

fn fill_path(ctx: &CanvasRenderingContext2d, d: &str, color: &str) {
    if let Ok(p) = Path2d::new_with_path_string(d) {
        ctx.set_fill_style(&color.into());
        ctx.fill_with_path_2d(&p);
    }
}

fn stroke_path(ctx: &CanvasRenderingContext2d, d: &str, color: &str, width: f64) {
    if let Ok(p) = Path2d::new_with_path_string(d) {
        ctx.set_stroke_style(&color.into());
        ctx.set_line_width(width);
        ctx.stroke_with_path(&p);
    }
}

/// Where the Crescendo's colours circle it.
fn ring(cell: (usize, usize), i: usize) -> (f32, f32) {
    let turn = i as f32 * std::f32::consts::TAU / ALL_FAMILIES.len() as f32;
    (cell.0 as f32 + 0.5 + turn.sin() * 0.62, cell.1 as f32 + 0.5 - turn.cos() * 0.62)
}

/// A tower: its family's shape and texture, bigger and richer with each tier.
/// Power tiers grow a bright core, Reach tiers a ring around it.
fn draw_tower(ctx: &CanvasRenderingContext2d, t: &Tower) {
    let at = (t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.5);
    let (color, shape) = (t.shade().1, t.family.shape());
    let size = 0.62 + 0.06 * t.rank() as f32;
    let [power, reach] = t.tiers;
    if reach >= 3 {
        for i in 3..=reach {
            circle(ctx, at.0, at.1, 0.40 + 0.06 * (i - 3) as f32);
            ctx.set_stroke_style(&t.family.ink(color).into());
            ctx.set_line_width(1.5);
            let _ = ctx.stroke();
        }
        ctx.set_line_width(1.0);
    }
    boxed(ctx, at, size, 24.0, || {
        fill_path(ctx, shape, color);
        stroke_path(ctx, t.family.texture(), t.family.edge(), 1.3);
        stroke_path(ctx, shape, if t.rank() >= 2 { "#ffffff" } else { t.family.edge() }, 1.5);
    });
    if power >= 3 {
        let core = if power >= 4 { "#ffffff" } else { "rgba(255,255,255,0.6)" };
        boxed(ctx, at, size * 0.42, 24.0, || fill_path(ctx, shape, core));
    }
}

/// Parts of the Bard in a 48 by 48 box, after the pictures in `art/`: root
/// feet, legs, branching crown, head, robe, arms and lute.
const BARD: [(&str, &str); 7] = [
    ("M18 33L16 42L8 46L13 47L17 45L18 48L21 45L23 47L22 33ZM26 33L27 45L26 47L30 45L33 48L34 45L40 47L33 41L31 33Z", "#aaa59f"),
    ("M20 13L16 9L11 8L15 7L12 1L17 6L19 9L19 2L22 8L24 0L26 8L30 2L29 9L32 6L37 1L34 7L38 8L32 10L28 13Z", "#c9c5c0"),
    ("M19 9H29L30 16L27 22H21L18 16Z", "#dedbd6"),
    ("M20 20H28L36 25L34 30L31 28L33 40L30 37L28 41L25 37L22 41L20 37L15 40L17 28L14 30L12 25Z", "#7a4f2e"),
    ("M13 26L9 31L20 34L21 31L14 30ZM35 26L38 31L34 32L33 29Z", "#c9c5c0"),
    ("M26 29L39 22L41 24L28 32Z", "#5b371f"),
    ("M16 31C18 26 26 26 29 30C28 36 20 39 17 36C15 35 15 33 16 31Z", "#c08345"),
];

/// Which of those parts are bark: legs, crown, head and arms.
const BARK: [usize; 4] = [0, 1, 2, 4];

fn draw_bard(g: &Game, ctx: &CanvasRenderingContext2d) {
    let ((x, y), height) = g.bard_at();
    let by = swing(g, g.grid.on_line(g.grid.other_bard).0, g.grid.on_line(g.grid.bard).0);
    let (x, y) = if g.grid.upright() { (x, y + by) } else { (x + by, y) };
    ctx.save();
    spin(ctx, (x, y), -roll_angle(g));
    // A soft light underneath keeps it easy to find.
    let glow = (g.time * 2.0).sin() * 0.05 + 0.75;
    let (now, next) = (g.tune.now, g.tune.next);
    let light = mix(now.ink(now.color()), next.ink(next.color()), g.tune.blend());
    circle(ctx, x, y, glow);
    ctx.set_global_alpha(0.32);
    ctx.set_fill_style(&light.as_str().into());
    let _ = ctx.fill();
    ctx.set_global_alpha(1.0);
    // The ring runs down as the next colour nears.
    let _ = ctx.begin_path();
    let turn = std::f64::consts::TAU * (g.tune.left / TUNE_SECS) as f64;
    let top = -std::f64::consts::FRAC_PI_2;
    let _ = ctx.arc((x * CELL_PX).into(), (y * CELL_PX).into(), (0.86 * CELL_PX).into(), top, top + turn);
    ctx.set_stroke_style(&light.as_str().into());
    ctx.set_line_width(2.5);
    let _ = ctx.stroke();
    ctx.set_line_width(1.0);
    let bark = mix(now.color(), next.color(), g.tune.blend());
    // Sways a little; feet stay on the cell.
    let sway = (g.time * 1.3).sin() * 0.02;
    boxed(ctx, (x + sway, y - 0.2 - height), 1.45, 48.0, || {
        for (i, (d, color)) in BARD.into_iter().enumerate() {
            // Bark takes on the colour; robe and lute don't.
            if BARK.contains(&i) {
                fill_path(ctx, d, &mix(color, &bark, 0.5));
            } else {
                fill_path(ctx, d, color);
            }
        }
        for ex in [21.6, 26.4] {
            let _ = ctx.begin_path();
            let _ = ctx.arc(ex, 15.0, 1.1, 0.0, 6.2832);
            ctx.set_fill_style(&"#14100e".into());
            let _ = ctx.fill();
        }
    });
    ctx.restore();
}

/// A boost marker: its family's shape, or a letter for general boosts.
fn boost_mark(ctx: &CanvasRenderingContext2d, b: Boost, x: usize, y: usize, color: &str) {
    match b.family() {
        // Hollow, so it can't be taken for a tower.
        Some(f) => boxed(ctx, (x as f32 + 0.5, y as f32 + 0.5), 0.46, 24.0, || {
            stroke_path(ctx, f.shape(), color, 4.0)
        }),
        None => boost_letter(ctx, b.letter(), x, y, color),
    }
}

fn boost_letter(ctx: &CanvasRenderingContext2d, letter: &str, x: usize, y: usize, color: &str) {
    ctx.set_font("bold 18px sans-serif");
    ctx.set_text_align("center");
    ctx.set_fill_style(&color.into());
    let p = CELL_PX;
    let _ = ctx.fill_text(letter, ((x as f32 + 0.5) * p).into(), ((y as f32 + 0.69) * p).into());
}

/// Angle the board still has to roll, in radians.
pub fn roll_angle(g: &Game) -> f32 {
    let t = g.turned();
    let left = (1.0 - t * t * (3.0 - 2.0 * t)) * std::f32::consts::FRAC_PI_2;
    match g.rolled {
        Some(Roll::Clockwise) => -left,
        Some(Roll::Counterclockwise) => left,
        None => 0.0,
    }
}

/// Rotates what is drawn next around a board position.
fn spin(ctx: &CanvasRenderingContext2d, (x, y): (f32, f32), angle: f32) {
    if angle != 0.0 {
        let _ = ctx.translate((x * CELL_PX).into(), (y * CELL_PX).into());
        let _ = ctx.rotate(angle.into());
        let _ = ctx.translate((-x * CELL_PX).into(), (-y * CELL_PX).into());
    }
}

/// A boost marker that stays upright while the board rolls.
fn upright_mark(g: &Game, ctx: &CanvasRenderingContext2d, b: Boost, (x, y): (usize, usize), color: &str) {
    ctx.save();
    spin(ctx, (x as f32 + 0.5, y as f32 + 0.5), -roll_angle(g));
    boost_mark(ctx, b, x, y, color);
    ctx.restore();
}

/// Moves what is drawn next along the depth line.
fn slide(g: &Game, ctx: &CanvasRenderingContext2d, by: f32) {
    let by = f64::from(by * CELL_PX);
    let _ = if g.grid.upright() { ctx.translate(0.0, by) } else { ctx.translate(by, 0.0) };
}

/// Cells a piece is away from its place while the board turns. Its depth
/// swings round into view as if the board were a solid block.
pub fn swing_piece(g: &Game, pid: usize) -> f32 {
    let p = &g.grid.pieces[pid];
    p.cells.first().map_or(0.0, |&c| {
        let to = g.grid.on_line(c).0;
        swing(g, (to as i32 + p.shift) as usize, to)
    })
}

/// The same for anything that goes from one place on the depth line to another.
pub fn swing(g: &Game, from: usize, to: usize) -> f32 {
    let t = g.turned();
    if t >= 1.0 || g.rolled.is_some() {
        return 0.0;
    }
    let a = t * t * (3.0 - 2.0 * t) * std::f32::consts::FRAC_PI_2;
    let (from, to) = (from as f32 - flame().0 as f32, to as f32 - flame().0 as f32);
    from * a.cos() + to * a.sin() - to
}

/// The Bard's planned walk, and faintly the way creeps take once it is there.
fn draw_walk(g: &Game, ctx: &CanvasRenderingContext2d) {
    let Some(goal) = g.goal else { return };
    let dist = path::flow_to(&g.grid, goal);
    ctx.set_fill_style(&"rgba(255,154,60,0.4)".into());
    for e in g.entrances() {
        for (x, y) in path::route(&g.grid, &dist, spawns()[e]).unwrap_or_default() {
            circle(ctx, x as f32 + 0.5, y as f32 + 0.5, 0.05);
            let _ = ctx.fill();
        }
    }
    ctx.set_fill_style(&"#efe6d2".into());
    for (x, y) in g.walk_route().into_iter().skip(1) {
        for (dx, dy) in [(0.4, 0.42), (0.6, 0.58)] {
            circle(ctx, x as f32 + dx, y as f32 + dy, 0.09);
            let _ = ctx.fill();
        }
    }
    circle(ctx, goal.0 as f32 + 0.5, goal.1 as f32 + 0.5, 0.42);
    ctx.set_stroke_style(&"#efe6d2".into());
    ctx.set_line_width(2.0);
    let _ = ctx.stroke();
    ctx.set_line_width(1.0);
}

/// Marks where the next wave enters and the route it will walk.
fn draw_entrances(g: &Game, ctx: &CanvasRenderingContext2d) {
    for (i, edge) in g.entrances().into_iter().enumerate() {
        let (sx, sy) = spawns()[edge];
        let route = path::route(&g.grid, &g.dist, (sx, sy));
        let color = match (&route, i) {
            (None, _) => "#ef5350",
            (_, 0) => "#ff9a3c",
            _ => "#9fd0ff",
        };
        ctx.set_fill_style(&color.into());
        if let Some(cells) = &route {
            // Dots drift along the route to show direction.
            let t = (g.time * 1.5).fract();
            for w in cells.windows(2) {
                let (ax, ay) = (w[0].0 as f32 + 0.5, w[0].1 as f32 + 0.5);
                let (bx, by) = (w[1].0 as f32 + 0.5, w[1].1 as f32 + 0.5);
                circle(ctx, ax + (bx - ax) * t, ay + (by - ay) * t, 0.08);
                let _ = ctx.fill();
            }
        }
        // A portal past what is in sight is marked where its pests come into sight.
        let (first, across) = crate::grid::seen();
        let (sx, sy) = (sx.clamp(first, first + across - 1), sy.clamp(first, first + across - 1));
        circle(ctx, sx as f32 + 0.5, sy as f32 + 0.5, 0.42);
        let _ = ctx.fill();
        text(ctx, "IN", sx as f32 + 0.5, sy as f32 + 0.66, 14.0, "#14100e", true);
        if route.is_none() {
            let x = (sx as f32 + 0.5).clamp(first as f32 + 3.0, (first + across) as f32 - 3.0);
            let y = if sy == first { first as f32 + 1.6 } else { sy as f32 - 0.3 };
            text(ctx, "sealed: will break walls", x, y, 13.0, color, true);
        }
    }
}

/// Blinks the squares the current mode can be used on in green, and dims
/// towers that can't take the picked upgrade.
fn draw_targets(g: &Game, ctx: &CanvasRenderingContext2d) {
    let on = (g.time * 6.0).sin() * 0.5 + 0.5;
    for y in 0..grid_h() {
        for x in 0..grid_w() {
            if g.is_target(x, y) {
                // Whole areas light up for blocks, so keep those calmer.
                let (line, fill) = if g.pending_upgrade.is_some() || g.card_targeting.is_some() || g.pending_sell {
                    (3.0, 0.1 + 0.35 * on)
                } else {
                    (1.5, 0.12 * on)
                };
                ctx.set_fill_style(&format!("rgba(105,240,120,{fill:.2})").into());
                cell_rect(ctx, x, y, 1.5);
                ctx.set_stroke_style(&format!("rgba(105,240,120,{:.2})", 0.35 + 0.65 * on).into());
                ctx.set_line_width(line);
                stroke_rect(ctx, x, y, 1.5);
                ctx.set_line_width(1.0);
            } else if g.pending_upgrade.is_some() && g.grid.get(x, y).map(|c| c.tower.is_some()).unwrap_or(false) {
                ctx.set_fill_style(&"rgba(20,16,14,0.6)".into());
                cell_rect(ctx, x, y, 1.5);
            }
        }
    }
}

pub fn draw(g: &Game, ctx: &CanvasRenderingContext2d) {
    // The canvas shows the squares in sight: all of the flat board, or the globe's middle.
    let (first, across) = crate::grid::seen();
    let k = f64::from(crate::grid::FIELD as f32 / across as f32);
    ctx.save();
    let _ = ctx.scale(k, k);
    let _ = ctx.translate((-(first as f32) * CELL_PX).into(), (-(first as f32) * CELL_PX).into());
    draw_world(g, ctx);
    ctx.restore();
}

/// A place on the canvas's flat board, as a place in the world: they differ on the globe.
fn far(x: f32, y: f32) -> (f32, f32) {
    let (first, across) = crate::grid::seen();
    let k = across as f32 / crate::grid::FIELD as f32;
    (first as f32 + x * k, first as f32 + y * k)
}

fn draw_world(g: &Game, ctx: &CanvasRenderingContext2d) {
    let front = g.grid.view == View::Front;
    ctx.set_fill_style(&if front { "#1a1512" } else { "#11171c" }.into());
    let _ = ctx.fill_rect(0.0, 0.0, (grid_w() as f32 * CELL_PX).into(), (grid_h() as f32 * CELL_PX).into());

    for y in 0..grid_h() {
        for x in 0..grid_w() {
            ctx.set_stroke_style(&if front { "#2a221c" } else { "#1d2932" }.into());
            stroke_rect(ctx, x, y, 0.0);
        }
    }
    text(ctx, if front { "FRONT VIEW" } else { "SIDE VIEW" }, far(19.2, 20.72).0, far(19.2, 20.72).1, 13.0, "rgba(232,220,200,0.45)", true);

    // Everything on the board rolls with it; entrances and grid stay.
    ctx.save();
    spin(ctx, (grid_w() as f32 / 2.0, grid_h() as f32 / 2.0), roll_angle(g));
    ctx.set_global_alpha(if g.rolled.is_some() { 1.0 } else { g.turned().into() });

    for y in 0..grid_h() {
        for x in 0..grid_w() {
            let Some(cell) = g.grid.get(x, y) else { continue };
            if let Some(b) = cell.boost {
                if cell.piece.is_none() {
                    ctx.set_fill_style(&b.color().into());
                    cell_rect(ctx, x, y, 5.0);
                    upright_mark(g, ctx, b, (x, y), "#14100e");
                }
            }
        }
    }

    ctx.set_global_alpha(1.0);

    for (pid, piece) in g.grid.pieces.iter().enumerate() {
        if piece.cells.is_empty() {
            continue; // destroyed
        }
        ctx.save();
        slide(g, ctx, swing_piece(g, pid));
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
                upright_mark(g, ctx, b, (x, y), b.color());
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
        ctx.restore();
    }

    if g.time < g.chill_flame_until {
        circle(ctx, g.grid.bard.0 as f32 + 0.5, g.grid.bard.1 as f32 + 0.5, 2.5);
        ctx.set_fill_style(&"rgba(129,212,250,0.10)".into());
        let _ = ctx.fill();
    }
    for (x, y) in g.wells() {
        circle(ctx, x, y, WELL_RANGE);
        ctx.set_fill_style(&"rgba(206,147,216,0.12)".into());
        let _ = ctx.fill();
    }

    if g.phase == Phase::Build && g.turned() >= 1.0 {
        if g.grid.view == g.wave_view() {
            draw_entrances(g, ctx);
            draw_walk(g, ctx);
        } else {
            let to = g.wave_view().name();
            let note = format!("Wave {} comes from the {to}. Press T to turn the board.", g.wave + 1);
            text(ctx, &note, far(10.5, 19.4).0, far(10.5, 19.4).1, 16.0, "#ffd54f", true);
        }
    }

    draw_bard(g, ctx);

    for t in g.towers.iter().flatten() {
        let (x, y) = t.cell;
        ctx.save();
        slide(g, ctx, g.grid.get(x, y).and_then(|c| c.piece).map_or(0.0, |pid| swing_piece(g, pid)));
        spin(ctx, (x as f32 + 0.5, y as f32 + 0.5), -roll_angle(g));
        if g.selected_tower.map(|s| g.towers[s].as_ref().map(|st| st.cell) == Some(t.cell)).unwrap_or(false) {
            let range = g.tower_stats(t).range;
            circle(ctx, x as f32 + 0.5, y as f32 + 0.5, range);
            ctx.set_fill_style(&"rgba(255,255,255,0.07)".into());
            let _ = ctx.fill();
            ctx.set_stroke_style(&t.family.ink(t.family.color()).into());
            ctx.set_line_width(3.0);
            stroke_rect(ctx, x, y, 1.0);
            ctx.set_line_width(1.0);
        }
        let tuned = g.in_tune(t);
        if tuned {
            // A glow, and a note for those who can't tell the colour.
            let color = t.family.ink(t.family.color());
            ctx.save();
            ctx.set_shadow_color(color);
            ctx.set_shadow_blur(12.0 + 5.0 * (g.time as f64 * 4.0).sin());
            ctx.set_stroke_style(&color.into());
            ctx.set_line_width(2.0);
            stroke_rect(ctx, x, y, 1.0);
            ctx.restore();
        }
        draw_tower(ctx, t);
        if tuned {
            let bob = (g.time * 4.0 + x as f32).sin() * 0.06;
            text(ctx, "♪", x as f32 + 0.86, y as f32 + 0.3 + bob, 15.0, "#ffffff", true);
        }
        // Upgrade pips: red along the left edge, blue along the right.
        for (path, px) in [(Path::Power, 0.06), (Path::Reach, 0.84)] {
            ctx.set_fill_style(&path.color().into());
            for i in 0..t.tiers[path as usize] {
                let py = y as f32 + 0.78 - i as f32 * 0.21;
                let _ = ctx.fill_rect(
                    ((x as f32 + px) * CELL_PX).into(),
                    (py * CELL_PX).into(),
                    (0.1 * CELL_PX).into(),
                    (0.14 * CELL_PX).into(),
                );
            }
        }
        if !t.temporary.is_empty() {
            ctx.set_fill_style(&"#ffd54f".into());
            circle(ctx, x as f32 + 0.5, y as f32 + 0.08, 0.08);
            let _ = ctx.fill();
        }
        ctx.restore();
    }
    ctx.restore();

    if let Some(c) = &g.crescendo {
        let (x, y) = (c.cell.0 as f32 + 0.5, c.cell.1 as f32 + 0.5);
        // The seven colours light up as it gathers strength.
        let lit = (1.0 - c.cd / crescendo::RELOAD) * ALL_FAMILIES.len() as f32;
        for (i, f) in ALL_FAMILIES.into_iter().enumerate() {
            let (rx, ry) = ring(c.cell, i);
            circle(ctx, rx, ry, if (i as f32) < lit { 0.11 } else { 0.05 });
            ctx.set_fill_style(&f.ink(f.color()).into());
            let _ = ctx.fill();
        }
        boxed(ctx, (x, y), 0.95, 24.0, || {
            fill_path(ctx, crescendo::FRAME, "#ffd54f");
            stroke_path(ctx, crescendo::STRINGS, "#ffffff", 1.0);
            stroke_path(ctx, crescendo::FRAME, "#14100e", 1.0);
        });
    }

    if g.armed() {
        draw_targets(g, ctx);
    }

    if g.pending_sell {
        for t in g.towers.iter().flatten() {
            let (x, y) = (t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.72);
            ctx.set_fill_style(&"rgba(20,16,14,0.8)".into());
            cell_rect(ctx, t.cell.0, t.cell.1, 5.0);
            text(ctx, &format!("+{}", t.sale_price()), x, y, 17.0, "#ffd54f", true);
        }
    }

    for b in &g.bombs {
        let (x, y) = (b.cell.0 as f32 + 0.5, b.cell.1 as f32 + 0.5);
        let left = (b.explode_at - g.time).max(0.0);
        circle(ctx, x, y + 0.04, 0.36);
        ctx.set_fill_style(&"#0b0b0b".into());
        let _ = ctx.fill();
        ctx.set_stroke_style(&"#ff5252".into());
        let _ = ctx.stroke();
        // Spark that flickers faster as the fuse runs out.
        let flick = (g.time * (30.0 - left * 6.0)).sin() * 0.04 + 0.1;
        circle(ctx, x + 0.28, y - 0.32, flick);
        ctx.set_fill_style(&"#ffd54f".into());
        let _ = ctx.fill();
        text(ctx, &format!("{}", left.ceil()), x, y + 0.22, 16.0, "#ffffff", true);
    }
    for &((x, y), until) in &g.blasts {
        let age = 1.0 - ((until - g.time) / BLAST_SECS).clamp(0.0, 1.0);
        circle(ctx, x as f32 + 0.5, y as f32 + 0.5, 0.3 + age * 0.9);
        ctx.set_fill_style(&format!("rgba(255,154,60,{:.2})", 0.8 * (1.0 - age)).into());
        let _ = ctx.fill();
    }
    if let (true, Some((x, y))) = (g.pending_bomb, g.ghost) {
        if g.grid.blocked(x, y) {
            ctx.set_fill_style(&"rgba(255,82,82,0.45)".into());
            cell_rect(ctx, x, y, 1.5);
        }
    }

    for (cid, c) in g.creeps.iter().enumerate().filter_map(|(i, c)| Some((i, c.as_ref()?))) {
        let r = c.kind.radius();
        if let Some((tx, ty)) = c.attacking {
            ctx.set_stroke_style(&"#ff5252".into());
            stroke_rect(ctx, tx, ty, 2.0);
        }
        if c.fly {
            // On the wing: a shadow under it, and a pale ring round it.
            circle(ctx, c.x + 0.14, c.y + 0.2, r);
            ctx.set_fill_style(&"rgba(0,0,0,0.4)".into());
            let _ = ctx.fill();
            // The ring goes when it is hit and hops on.
            if !c.hop {
                circle(ctx, c.x, c.y, r + 0.16);
                ctx.set_stroke_style(&"rgba(255,255,255,0.8)".into());
                ctx.set_line_width(1.5);
                let _ = ctx.stroke();
            }
        }
        if c.elite {
            circle(ctx, c.x, c.y, r + 0.09);
            ctx.set_fill_style(&"#ffd54f".into());
            let _ = ctx.fill();
        }
        let dark = c.kind.family() == Family::Black;
        let line = if dark { Family::Black.edge() } else { c.kind.color() };
        boxed(ctx, (c.x, c.y), r * 48.0 / 14.0, 48.0, || {
            // Pests waddle as they walk.
            let _ = ctx.translate(24.0, 24.0);
            let _ = ctx.rotate(((g.time * 9.0 + cid as f32).sin() * 0.12).into());
            let _ = ctx.translate(-24.0, -24.0);
            stroke_path(ctx, c.kind.legs(), line, 2.5);
            fill_path(ctx, c.kind.wings(), c.kind.color());
            stroke_path(ctx, c.kind.wings(), if dark { line } else { "rgba(20,16,14,0.7)" }, 1.5);
        });
        ctx.set_line_width(1.0);
        circle(ctx, c.x, c.y, r);
        ctx.set_fill_style(&c.kind.color().into());
        let _ = ctx.fill();
        ctx.set_stroke_style(&"rgba(20,16,14,0.7)".into());
        let _ = ctx.stroke();
        if dark {
            ctx.set_stroke_style(&Family::Black.edge().into());
            let _ = ctx.stroke();
        }
        if c.flash > 0.0 {
            ctx.set_stroke_style(&"#ffffff".into());
            let _ = ctx.stroke();
        }
        boxed(ctx, (c.x, c.y), r * 1.15, 24.0, || {
            fill_path(ctx, c.kind.family().shape(), if dark { "rgba(205,198,216,0.6)" } else { "rgba(20,16,14,0.6)" })
        });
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

    if let Some((c, ((bx, by), at))) = g.crescendo.as_ref().and_then(|c| Some((c, c.shot?))) {
        let fade = 1.0 - (g.time - at) / crescendo::SHOT_SECS;
        if fade > 0.0 {
            ctx.save();
            ctx.set_global_alpha(fade.into());
            for (i, f) in ALL_FAMILIES.into_iter().enumerate() {
                let (x, y) = ring(c.cell, i);
                let _ = ctx.begin_path();
                ctx.move_to((x * CELL_PX).into(), (y * CELL_PX).into());
                ctx.line_to((bx * CELL_PX).into(), (by * CELL_PX).into());
                ctx.set_stroke_style(&f.ink(f.color()).into());
                ctx.set_line_width(2.5);
                let _ = ctx.stroke();
            }
            circle(ctx, bx, by, 0.4 + 0.6 * (1.0 - fade));
            ctx.set_stroke_style(&"#ffffff".into());
            let _ = ctx.stroke();
            ctx.restore();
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
        for (&(dx, dy), boost) in piece.cells.iter().zip(&piece.boosts) {
            let (x, y) = (gx as i32 + dx, gy as i32 + dy);
            if x < 0 || y < 0 || x >= grid_w() as i32 || y >= grid_h() as i32 {
                continue;
            }
            ctx.set_fill_style(&color.into());
            cell_rect(ctx, x as usize, y as usize, 1.5);
            if let Some(b) = boost {
                boost_mark(ctx, *b, x as usize, y as usize, b.color());
            }
        }
        if g.touch {
            // Firm edges: this is a thing to drag, not only a hint.
            ctx.set_stroke_style(&(if valid { "#69f078" } else { "#ef5350" }).into());
            ctx.set_line_width(4.0);
            for &(dx, dy) in &piece.cells {
                stroke_rect(ctx, (gx as i32 + dx as i32) as usize, (gy as i32 + dy as i32) as usize, 2.0);
            }
            ctx.set_line_width(1.0);
        } else {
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
    }

    if g.phase == Phase::Build && g.wave == 0 {
        text(ctx, "Buy a piece, place it, add towers, then NEXT WAVE", far(10.5, 3.2).0, far(10.5, 3.2).1, 16.0, "#e8dcc8", true);
    }
    if let Some((banner, until)) = &g.banner {
        if g.time < *until {
            text(ctx, banner, far(10.5, 10.5).0, far(10.5, 10.5).1, 40.0, "rgba(232,220,200,0.9)", true);
        }
    }
    if let Some(won) = g.over {
        ctx.set_fill_style(&"rgba(10,8,6,0.75)".into());
        let _ = ctx.fill_rect(0.0, 0.0, (grid_w() as f32 * CELL_PX).into(), (grid_h() as f32 * CELL_PX).into());
        // Fireworks after the win: a rocket's spark climbs from each square, then bursts in rings.
        if let Some((sites, party)) = g.fireworks() {
            for (i, (x, y)) in sites.into_iter().enumerate() {
                let (turn, _, colour) = crate::iso::rocket(i, party);
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                ctx.set_fill_style(&colour.into());
                if turn < 0.35 {
                    circle(ctx, cx, cy, 0.1 + turn * 0.3);
                    let _ = ctx.fill();
                    continue;
                }
                let age = (turn - 0.35) / 0.65;
                ctx.set_global_alpha((1.0 - age).max(0.0).into());
                for ring in 1..=2 {
                    let (sparks, reach) = (6 + ring * 5, ring as f32 * 0.7 * (1.0 - (1.0 - age).powi(3)));
                    for n in 0..sparks {
                        let angle = n as f32 * 6.2832 / sparks as f32 + ring as f32;
                        circle(ctx, cx + angle.cos() * reach, cy + angle.sin() * reach, 0.07);
                        let _ = ctx.fill();
                    }
                }
                ctx.set_global_alpha(1.0);
            }
        }
        let msg = if won { "THE BARD SINGS ON!" } else { "THE BARD FALLS SILENT" };
        text(ctx, msg, far(10.5, 10.0).0, far(10.5, 10.0).1, 36.0, if won { "#ffd54f" } else { "#ef5350" }, true);
        let tally = match g.held() {
            Some(held) => format!("{}: held {}:{:02}  kills: {}", crate::game::ENDLESS_NAME, held as u32 / 60, held as u32 % 60, g.kills),
            None => format!("waves: {}  kills: {}", g.wave, g.kills),
        };
        text(ctx, &tally, far(10.5, 11.2).0, far(10.5, 11.2).1, 18.0, "#e8dcc8", true);
        text(ctx, crate::story::ending(won), far(10.5, 12.1).0, far(10.5, 12.1).1, 18.0, "#efe6d2", true);
    }
}
