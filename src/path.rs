use crate::grid::{Grid, FLAME, GRID_H, GRID_W};

pub const INF: u16 = u16::MAX;

pub fn flow(grid: &Grid) -> Vec<u16> {
    let mut dist = vec![INF; GRID_W * GRID_H];
    let mut queue = std::collections::VecDeque::new();
    let (fx, fy) = FLAME;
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
            if grid.blocked(nx, ny) || dist[i] != INF {
                continue;
            }
            dist[i] = d + 1;
            queue.push_back((nx, ny));
        }
    }
    dist
}
