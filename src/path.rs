use crate::grid::{Grid, GRID_H, GRID_W};

pub const INF: u16 = u16::MAX;

/// The open neighbour closest to the flame, if any is closer than `(x, y)`.
pub fn next_cell(grid: &Grid, dist: &[u16], x: usize, y: usize) -> Option<(usize, usize)> {
    let mut best = None;
    let mut best_d = dist[y * GRID_W + x];
    for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
        if nx < 0 || ny < 0 || nx >= GRID_W as i32 || ny >= GRID_H as i32 {
            continue;
        }
        let (nx, ny) = (nx as usize, ny as usize);
        let d = dist[ny * GRID_W + nx];
        if !grid.blocked(nx, ny) && d < best_d {
            best_d = d;
            best = Some((nx, ny));
        }
    }
    best
}

/// Cells a creep walks from `start` to the flame; `None` if walled off.
pub fn route(grid: &Grid, dist: &[u16], start: (usize, usize)) -> Option<Vec<(usize, usize)>> {
    if dist[start.1 * GRID_W + start.0] == INF {
        return None;
    }
    let mut cells = vec![start];
    let mut cur = start;
    while let Some(next) = next_cell(grid, dist, cur.0, cur.1) {
        cells.push(next);
        cur = next;
    }
    Some(cells)
}

pub fn flow(grid: &Grid) -> Vec<u16> {
    flow_to(grid, grid.bard)
}

/// Steps to `goal` from every cell.
pub fn flow_to(grid: &Grid, goal: (usize, usize)) -> Vec<u16> {
    flow_where(goal, |x, y| grid.blocked(x, y))
}

/// Steps to `goal` from every cell, given which cells are blocked.
pub fn flow_where(goal: (usize, usize), blocked: impl Fn(usize, usize) -> bool) -> Vec<u16> {
    let mut dist = vec![INF; GRID_W * GRID_H];
    let mut queue = std::collections::VecDeque::new();
    let (fx, fy) = goal;
    dist[fy * GRID_W + fx] = 0;
    queue.push_back((fx, fy));
    while let Some((x, y)) = queue.pop_front() {
        let d = dist[y * GRID_W + x];
        for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= GRID_W as i32 || ny >= GRID_H as i32 {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            let i = ny * GRID_W + nx;
            if blocked(nx, ny) || dist[i] != INF {
                continue;
            }
            dist[i] = d + 1;
            queue.push_back((nx, ny));
        }
    }
    dist
}
