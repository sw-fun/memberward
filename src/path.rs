use crate::grid::{Grid, grid_h, grid_w};

pub const INF: u16 = u16::MAX;

/// The open neighbour closest to the flame, if any is closer than `(x, y)`.
pub fn next_cell(grid: &Grid, dist: &[u16], x: usize, y: usize) -> Option<(usize, usize)> {
    let mut best = None;
    let mut best_d = dist[y * grid_w() + x];
    for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
        if nx < 0 || ny < 0 || nx >= grid_w() as i32 || ny >= grid_h() as i32 {
            continue;
        }
        let (nx, ny) = (nx as usize, ny as usize);
        let d = dist[ny * grid_w() + nx];
        if !grid.blocked(nx, ny) && d < best_d {
            best_d = d;
            best = Some((nx, ny));
        }
    }
    best
}

/// Cells a creep walks from `start` to the flame; `None` if walled off.
pub fn route(grid: &Grid, dist: &[u16], start: (usize, usize)) -> Option<Vec<(usize, usize)>> {
    if dist[start.1 * grid_w() + start.0] == INF {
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
    let mut dist = vec![INF; grid_w() * grid_h()];
    let mut queue = std::collections::VecDeque::new();
    let (fx, fy) = goal;
    dist[fy * grid_w() + fx] = 0;
    queue.push_back((fx, fy));
    while let Some((x, y)) = queue.pop_front() {
        let d = dist[y * grid_w() + x];
        for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= grid_w() as i32 || ny >= grid_h() as i32 {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            let i = ny * grid_w() + nx;
            if blocked(nx, ny) || dist[i] != INF {
                continue;
            }
            dist[i] = d + 1;
            queue.push_back((nx, ny));
        }
    }
    dist
}

/// Where the Bard can go in one step: the open cells next to it, and those
/// just beyond a single block, which it strides over. Two blocks stop it.
pub fn strides(grid: &Grid, (x, y): (usize, usize)) -> Vec<(usize, usize)> {
    let cell = |dx: i32, dy: i32| {
        let (x, y) = (x as i32 + dx, y as i32 + dy);
        let inside = x >= 0 && y >= 0 && x < grid_w() as i32 && y < grid_h() as i32;
        inside.then_some((x as usize, y as usize))
    };
    let open = |c: &(usize, usize)| !grid.blocked(c.0, c.1);
    let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let ground = dirs.iter().filter_map(|&(dx, dy)| cell(dx, dy).filter(open));
    let over = dirs.iter().filter_map(|&(dx, dy)| {
        cell(dx, dy).filter(|c| !open(c))?;
        cell(2 * dx, 2 * dy).filter(open)
    });
    ground.chain(over).collect()
}

/// Steps the Bard needs from `start` to every cell.
pub fn stride_flow(grid: &Grid, start: (usize, usize)) -> Vec<u16> {
    let mut dist = vec![INF; grid_w() * grid_h()];
    dist[start.1 * grid_w() + start.0] = 0;
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some(c) = queue.pop_front() {
        for n in strides(grid, c) {
            let i = n.1 * grid_w() + n.0;
            if dist[i] == INF {
                dist[i] = dist[c.1 * grid_w() + c.0] + 1;
                queue.push_back(n);
            }
        }
    }
    dist
}

/// The Bard's way from `start` to `goal`, both included; empty if there is none.
pub fn stride_route(grid: &Grid, start: (usize, usize), goal: (usize, usize)) -> Vec<(usize, usize)> {
    if grid.blocked(goal.0, goal.1) {
        return Vec::new();
    }
    // Strides work both ways, so measure from the goal and walk down to it.
    let dist = stride_flow(grid, goal);
    let at = |c: (usize, usize)| dist[c.1 * grid_w() + c.0];
    if at(start) == INF {
        return Vec::new();
    }
    let mut way = vec![start];
    let mut cur = start;
    while cur != goal {
        // On the ground first, where that is as short.
        let Some(next) = strides(grid, cur).into_iter().find(|&n| at(n) < at(cur)) else { break };
        way.push(next);
        cur = next;
    }
    way
}
