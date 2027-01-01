use crate::path;
use crate::rng::Rng;
use crate::tower::Family;

/// The flat board's side in squares, and the side of the part of any board that a game is set out on.
pub const FIELD: usize = 21;
/// The globe's world: far more than is ever in sight, so that its edges are never met.
pub const GLOBE: usize = 63;
/// How many squares across the flat picture shows of the globe.
pub const SIGHT: usize = 31;
/// How many rows and as many columns from the Bard's first place the globe's portals hang: on
/// the corners of what is in sight, so that in the 2.5D view one is straight past the ball's far rim.
pub const PORTAL: usize = 14;
/// How far straight north, south, east and west the last wave's four more drop points are.
pub const STRAIGHT: usize = 20;
/// The endless wave's eight more drop points lie this far by row and column, either way round.
pub const BETWEEN: (usize, usize) = (18, 8);
pub const CELL_PX: f32 = 34.0;
/// The flat canvas's side, whatever the world's size.
pub const CANVAS_PX: f32 = FIELD as f32 * CELL_PX;

/// The Bard keeps to this many rows and columns around its start.
const GROVE: usize = 6;

thread_local! {
    /// The world's side in squares. It is set before a game is made and not while one is played.
    static SIDE: std::cell::Cell<usize> = const { std::cell::Cell::new(FIELD) };
}

/// Makes the world the globe's (or the flat board's again). Games made before do not fit after.
pub fn set_globe(on: bool) {
    SIDE.with(|s| s.set(if on { GLOBE } else { FIELD }));
}

/// The world has no edge in reach: pests drop from flying portals, not from a side.
pub fn globe() -> bool {
    grid_w() != FIELD
}

pub fn grid_w() -> usize {
    SIDE.with(|s| s.get())
}

pub fn grid_h() -> usize {
    grid_w()
}

/// The whole world's side in the flat picture's pixels.
pub fn world_px() -> f32 {
    grid_w() as f32 * CELL_PX
}

/// The Bard's first place: the world's middle.
pub fn flame() -> (usize, usize) {
    (grid_w() / 2, grid_h() / 2)
}

/// Where pests come in: the middle of each side of the flat board, or the globe's four portals.
pub fn spawns() -> Vec<(usize, usize)> {
    let c = grid_w() / 2;
    if globe() {
        // Four over the corners of what is in sight, for the last wave four between them, and
        // for the endless wave eight more between those.
        let (p, s, (a, b)) = (PORTAL, STRAIGHT, BETWEEN);
        return vec![
            (c - p, c - p), (c + p, c + p), (c - p, c + p), (c + p, c - p),
            (c, c - s), (c, c + s), (c - s, c), (c + s, c),
            (c - a, c - b), (c + a, c + b), (c - a, c + b), (c + a, c - b),
            (c - b, c - a), (c + b, c + a), (c - b, c + a), (c + b, c - a),
        ];
    }
    vec![(c, 0), (c, 2 * c), (0, c), (2 * c, c)]
}

/// The first row or column in sight on the flat picture, and how many are: all of the flat board,
/// or the globe's middle. The Bard keeps to his grove, so he is always in it.
pub fn seen() -> (usize, usize) {
    if globe() { (grid_w() / 2 - SIGHT / 2, SIGHT) } else { (0, FIELD) }
}

/// The first and last row or column of the part a game is set out on: the flat board, or as much round the globe's middle.
pub fn field() -> (usize, usize) {
    (grid_w() / 2 - FIELD / 2, grid_w() / 2 + FIELD / 2)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Boost {
    Range,
    FireRate,
    Damage,
    Gold,
    Protected,
    Blue,
    Red,
    Yellow,
    Purple,
    Orange,
}

pub const ALL_BOOSTS: [Boost; 10] = [
    Boost::Range,
    Boost::FireRate,
    Boost::Damage,
    Boost::Gold,
    Boost::Protected,
    Boost::Blue,
    Boost::Red,
    Boost::Yellow,
    Boost::Purple,
    Boost::Orange,
];

impl Boost {
    pub fn name(self) -> &'static str {
        match self {
            Boost::Range => "range",
            Boost::FireRate => "fire rate",
            Boost::Damage => "damage",
            Boost::Gold => "gold/kill",
            Boost::Protected => "protected",
            Boost::Blue => "blue dmg",
            Boost::Red => "red dmg",
            Boost::Yellow => "yellow dmg",
            Boost::Purple => "purple dmg",
            Boost::Orange => "orange dmg",
        }
    }

    /// What the marker does, for tooltips and the legend.
    pub fn desc(self) -> &'static str {
        match self {
            Boost::Range => "+20% range",
            Boost::FireRate => "+20% fire rate",
            Boost::Damage => "+20% damage",
            Boost::Gold => "+1 gold per kill",
            Boost::Protected => "creeps break other pieces first",
            Boost::Blue => "Blue tower +25% dmg",
            Boost::Red => "Red tower +25% dmg",
            Boost::Yellow => "Yellow tower +25% dmg",
            Boost::Purple => "Purple tower +25% dmg",
            Boost::Orange => "Orange tower +25% dmg",
        }
    }

    /// Longer hint on how to use the marker.
    pub fn hint(self) -> &'static str {
        match self {
            Boost::Protected => "Applies to the whole piece on this cell",
            _ => "Applies to a tower built on this cell",
        }
    }

    /// Tower family the marker is for; it is drawn as that family's shape.
    pub fn family(self) -> Option<Family> {
        Some(match self {
            Boost::Blue => Family::Blue,
            Boost::Red => Family::Red,
            Boost::Yellow => Family::Yellow,
            Boost::Purple => Family::Purple,
            Boost::Orange => Family::Orange,
            _ => return None,
        })
    }

    pub fn letter(self) -> &'static str {
        match self {
            Boost::Range => "R",
            Boost::FireRate => "F",
            Boost::Damage => "D",
            Boost::Gold => "G",
            Boost::Protected => "P",
            Boost::Blue => "blue",
            Boost::Red => "red",
            Boost::Yellow => "yellow",
            Boost::Purple => "purple",
            Boost::Orange => "orange",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Boost::Range => "#4fc3f7",
            Boost::FireRate => "#ffb74d",
            Boost::Damage => "#e57373",
            Boost::Gold => "#ffd54f",
            Boost::Protected => "#b0bec5",
            Boost::Blue => "#5fbcf8",
            Boost::Red => "#ff6248",
            Boost::Yellow => "#ffe83c",
            Boost::Purple => "#bf80e3",
            Boost::Orange => "#ff9040",
        }
    }
}

#[derive(Clone)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Piece {
    pub cells: Vec<(i32, i32)>,
    pub boosts: Vec<Option<Boost>>,
}

impl Piece {
    pub fn size(&self) -> usize {
        self.cells.len()
    }

    pub fn cost(&self) -> i32 {
        6 * self.cells.len() as i32
    }

    pub fn rotate(&mut self) {
        let mut pairs: Vec<((i32, i32), Option<Boost>)> = self
            .cells
            .iter()
            .cloned()
            .zip(self.boosts.iter().cloned())
            .map(|(c, b)| ((c.1, -c.0), b))
            .collect();
        let min_y = pairs.iter().map(|(c, _)| c.1).min().unwrap();
        let min_x = pairs.iter().map(|(c, _)| c.0).min().unwrap();
        for (c, _) in pairs.iter_mut() {
            c.0 -= min_x;
            c.1 -= min_y;
        }
        pairs.sort();
        self.cells = pairs.iter().map(|(c, _)| *c).collect();
        self.boosts = pairs.iter().map(|(_, b)| *b).collect();
    }
}

const SHAPES: &[&[(i32, i32)]] = &[
    &[(0, 0)],
    &[(0, 0), (1, 0)],
    &[(0, 0), (1, 0), (2, 0)],
    &[(0, 0), (0, 1), (1, 1)],
    &[(0, 0), (1, 0), (2, 0), (3, 0)],
    &[(0, 0), (1, 0), (0, 1), (1, 1)],
    &[(0, 0), (1, 0), (2, 0), (1, 1)],
    &[(0, 0), (0, 1), (0, 2), (1, 2)],
    &[(1, 0), (2, 0), (0, 1), (1, 1)],
    &[(0, 0), (1, 0), (1, 1), (2, 1)],
    &[(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)],
    &[(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)],
];

/// Odd shapes that only turn up now and then. Creeps can't cut corners, so
/// diagonal cells still form a wall.
const RARE_SHAPES: &[&[(i32, i32)]] = &[
    &[(0, 0), (2, 0), (0, 2), (2, 2)],                 // X without its centre
    &[(1, 0), (0, 1), (2, 1), (1, 2)],                 // + without its centre
    &[(0, 0), (1, 1), (2, 2)],                         // diagonal
    &[(0, 0), (1, 1), (2, 2), (3, 3)],                 // long diagonal
    &[(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)],         // full X
    &[(0, 0), (2, 0), (0, 1), (1, 1), (2, 1)],         // U
    &[(0, 0), (1, 1), (2, 0), (3, 1)],                 // zigzag
];
const RARE_CHANCE: f32 = 0.1;

pub fn random_piece(rng: &mut Rng) -> Piece {
    let shapes = if rng.chance(RARE_CHANCE) { RARE_SHAPES } else { SHAPES };
    let shape: Vec<(i32, i32)> = rng.choose(shapes).to_vec();
    let mut times = rng.range(0, 3);
    let mut piece = Piece {
        boosts: vec![None; shape.len()],
        cells: shape,
    };
    while times > 0 {
        piece.rotate();
        times -= 1;
    }
    for b in piece.boosts.iter_mut() {
        if rng.chance(0.12) {
            *b = Some(*rng.choose(&ALL_BOOSTS));
        }
    }
    piece
}

/// Which side of the board faces the player. Turning it slides every piece
/// along its rows to its place in the other view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum View {
    Front,
    Side,
}

impl View {
    pub fn other(self) -> View {
        match self {
            View::Front => View::Side,
            View::Side => View::Front,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            View::Front => "front",
            View::Side => "side",
        }
    }
}

/// A quarter turn of the whole board, like a wheel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Roll {
    Clockwise,
    Counterclockwise,
}

impl Roll {
    pub fn back(self) -> Roll {
        match self {
            Roll::Clockwise => Roll::Counterclockwise,
            Roll::Counterclockwise => Roll::Clockwise,
        }
    }

    /// Where a cell goes. Entrances land on entrances, the center stays.
    pub fn cell(self, (x, y): (usize, usize)) -> (usize, usize) {
        match self {
            Roll::Clockwise => (grid_h() - 1 - y, x),
            Roll::Counterclockwise => (y, grid_w() - 1 - x),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Roll::Clockwise => "clockwise",
            Roll::Counterclockwise => "counterclockwise",
        }
    }
}

#[derive(Clone)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct PlacedPiece {
    /// Cells to move along the depth line to be where the other view shows it.
    pub shift: i32,
    pub cells: Vec<(usize, usize)>,
    pub boosts: Vec<Option<Boost>>,
    pub hp: f32,
    pub max_hp: f32,
    pub protected: bool,
}

#[derive(Clone, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Cell {
    pub piece: Option<usize>,
    pub piece_cell_idx: Option<usize>,
    pub tower: Option<usize>,
    pub boost: Option<Boost>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Grid {
    pub cells: Vec<Cell>,
    pub pieces: Vec<PlacedPiece>,
    pub view: View,
    /// The Bard's cell in this view and in the other one.
    pub bard: (usize, usize),
    pub other_bard: (usize, usize),
    /// Map markers of the other view.
    other_boosts: Vec<Option<Boost>>,
    /// Clockwise quarter turns so far, 0 to 3. After an odd number the depth
    /// line, along which pieces move between the views, runs up and down.
    pub quarters: u8,
}

fn reserved(cell: (usize, usize)) -> bool {
    cell == flame() || spawns().contains(&cell)
}

/// Average steps from the entrances to the Bard; none if any is walled off.
fn walk(dist: &[u16]) -> Option<f32> {
    let steps: Vec<u16> = spawns().into_iter().map(|(x, y)| dist[y * grid_w() + x]).collect();
    (!steps.contains(&path::INF)).then(|| steps.iter().map(|&d| d as f32).sum::<f32>() / steps.len() as f32)
}

impl Grid {
    /// It is as large as the world is now: a saved board of the other world is not.
    pub fn fits_world(&self) -> bool {
        let (w, h) = (grid_w(), grid_h());
        let inside = |(x, y): (usize, usize)| x < w && y < h;
        self.cells.len() == w * h && self.other_boosts.len() == w * h && inside(self.bard) && inside(self.other_bard) && self.quarters < 4
    }
}

impl Grid {
    pub fn new(rng: &mut Rng) -> Self {
        let mut cells = vec![Cell::default(); grid_w() * grid_h()];
        let protected: Vec<(usize, usize)> = spawns();
        let mut placed = 0;
        while placed < 7 {
            // On the globe too the markers lie where the game is played, round its middle.
            let (low, high) = field();
            let x = rng.range(low as i32, high as i32) as usize;
            let y = rng.range(low as i32, high as i32) as usize;
            if (x, y) == flame() || protected.contains(&(x, y)) {
                continue;
            }
            let i = y * grid_w() + x;
            if cells[i].boost.is_none() {
                cells[i].boost = Some(*rng.choose(&ALL_BOOSTS));
                placed += 1;
            }
        }
        // Each marker keeps its row and has another column in the other view.
        let mut other_boosts = vec![None; grid_w() * grid_h()];
        for i in 0..cells.len() {
            while let Some(b) = cells[i].boost {
                let x = rng.range(field().0 as i32, field().1 as i32) as usize;
                let y = i / grid_w();
                if !reserved((x, y)) && other_boosts[y * grid_w() + x].is_none() {
                    other_boosts[y * grid_w() + x] = Some(b);
                    break;
                }
            }
        }
        Grid {
            cells,
            pieces: Vec::new(),
            view: View::Front,
            bard: flame(),
            other_bard: flame(),
            other_boosts,
            quarters: 0,
        }
    }

    /// Whether the depth line runs up and down.
    pub fn upright(&self) -> bool {
        self.quarters % 2 == 1
    }

    /// A cell's place on the depth line, and which line that is.
    pub fn on_line(&self, (x, y): (usize, usize)) -> (usize, usize) {
        if self.upright() { (y, x) } else { (x, y) }
    }

    /// A cell some way along the depth line, if that is still on the board.
    pub fn along(&self, (x, y): (usize, usize), shift: i32) -> Option<(usize, usize)> {
        let (dx, dy) = if self.upright() { (0, shift) } else { (shift, 0) };
        let (x, y) = (x as i32 + dx, y as i32 + dy);
        let inside = (0..grid_w() as i32).contains(&x) && (0..grid_h() as i32).contains(&y);
        inside.then_some((x as usize, y as usize))
    }

    /// Rolls the board a quarter turn, both views together as one solid block.
    pub fn roll(&mut self, way: Roll) {
        let was = std::mem::replace(&mut self.cells, vec![Cell::default(); grid_w() * grid_h()]);
        let markers = std::mem::replace(&mut self.other_boosts, vec![None; grid_w() * grid_h()]);
        for (i, (c, m)) in was.into_iter().zip(markers).enumerate() {
            let (x, y) = way.cell((i % grid_w(), i / grid_w()));
            self.cells[y * grid_w() + x] = c;
            self.other_boosts[y * grid_w() + x] = m;
        }
        // On screen, right becomes down and down becomes left when clockwise.
        let flips = self.upright() == (way == Roll::Clockwise);
        for p in &mut self.pieces {
            for c in &mut p.cells {
                *c = way.cell(*c);
            }
            if flips {
                p.shift = -p.shift;
            }
        }
        self.bard = way.cell(self.bard);
        self.other_bard = way.cell(self.other_bard);
        self.quarters = (self.quarters + if way == Roll::Clockwise { 1 } else { 3 }) % 4;
    }

    /// Cells of the other view that hold a piece, with the tower on them.
    pub fn other_cells(&self) -> Vec<((usize, usize), Option<usize>)> {
        let mut out = Vec::new();
        for p in &self.pieces {
            for &c in &p.cells {
                let tower = self.get(c.0, c.1).and_then(|c| c.tower);
                out.extend(self.along(c, p.shift).map(|o| (o, tower)));
            }
        }
        out
    }

    fn other_blocked(&self) -> Vec<bool> {
        let mut blocked = vec![false; grid_w() * grid_h()];
        for ((x, y), _) in self.other_cells() {
            blocked[y * grid_w() + x] = true;
        }
        blocked
    }

    /// Shifts at which a piece on `cells` has room in the other view.
    fn free_shifts(&self, cells: &[(usize, usize)]) -> Vec<i32> {
        let blocked = self.other_blocked();
        let free = |c| !spawns().contains(&c) && c != self.other_bard && !blocked[c.1 * grid_w() + c.0];
        let w = grid_w() as i32;
        (1 - w..w).filter(|&s| cells.iter().all(|&c| self.along(c, s).is_some_and(free))).collect()
    }

    pub fn has_depth(&self, cells: &[(usize, usize)]) -> bool {
        !self.free_shifts(cells).is_empty()
    }

    /// Picks the depth of a piece about to go on `cells`, as a shift. It leaves
    /// a way to the Bard in the other view if it can, and otherwise aims for
    /// walks as long as in this view and towers as near to the Bard.
    pub fn depth_for(&self, cells: &[(usize, usize)]) -> Option<i32> {
        let blocked = self.other_blocked();
        let here = walk(&path::flow_where(self.bard, |x, y| self.blocked(x, y) || cells.contains(&(x, y))));
        let mid = cells.iter().map(|&c| self.on_line(c).0 as f32).sum::<f32>() / cells.len() as f32;
        let off = |x: f32, bard: (usize, usize)| (x - self.on_line(bard).0 as f32).abs();
        let cost = |s: i32| {
            let put: Vec<_> = cells.iter().filter_map(|&c| self.along(c, s)).collect();
            let there = walk(&path::flow_where(self.other_bard, |x, y| blocked[y * grid_w() + x] || put.contains(&(x, y))));
            let uneven = match (here, there) {
                (_, None) => 1000.0,
                (None, Some(_)) => 0.0,
                (Some(a), Some(b)) => (a - b).abs() * 0.5,
            };
            // Staying put would make both views look the same.
            let dull = if s.abs() < 2 { 3.0 } else { 0.0 };
            let vary = ((self.pieces.len() as i32 * 7 + s * 13).rem_euclid(10)) as f32 * 0.1;
            uneven + dull + vary + (off(mid + s as f32, self.other_bard) - off(mid, self.bard)).abs()
        };
        self.free_shifts(cells)
            .into_iter()
            .map(|s| (s, cost(s)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(s, _)| s)
    }

    /// Shows the other view. Returns where each piece cell went.
    pub fn turn(&mut self) -> Vec<((usize, usize), (usize, usize))> {
        let mut moves = Vec::new();
        let mut cells = vec![Cell::default(); grid_w() * grid_h()];
        for (c, b) in cells.iter_mut().zip(&self.other_boosts) {
            c.boost = *b;
        }
        let mut pieces = std::mem::take(&mut self.pieces);
        for (id, p) in pieces.iter_mut().enumerate() {
            for (j, c) in p.cells.iter_mut().enumerate() {
                let Some(to) = self.along(*c, p.shift) else { continue };
                let new = &mut cells[to.1 * grid_w() + to.0];
                new.piece = Some(id);
                new.piece_cell_idx = Some(j);
                new.tower = self.cells[c.1 * grid_w() + c.0].tower;
                moves.push((*c, to));
                *c = to;
            }
            p.shift = -p.shift;
        }
        self.pieces = pieces;
        self.other_boosts = self.cells.iter().map(|c| c.boost).collect();
        self.cells = cells;
        self.view = self.view.other();
        std::mem::swap(&mut self.bard, &mut self.other_bard);
        for id in 0..self.pieces.len() {
            self.pieces[id].protected = self.shielded(id);
        }
        moves
    }

    /// Whether the Bard may stand on a cell: open, and not out by the edge.
    pub fn bard_fits(&self, c: (usize, usize)) -> bool {
        c.0.abs_diff(flame().0) <= GROVE && c.1.abs_diff(flame().1) <= GROVE && !self.blocked(c.0, c.1)
    }

    /// Moves the Bard. In the other view it goes to the same line, or as near
    /// to it as there is room.
    pub fn move_bard(&mut self, to: (usize, usize)) {
        self.bard = to;
        let blocked = self.other_blocked();
        let (at, line) = (self.on_line(self.other_bard).0, self.on_line(to).1);
        self.other_bard = (0..grid_w() * grid_h())
            .map(|i| (i % grid_w(), i / grid_w()))
            .filter(|&c| !blocked[c.1 * grid_w() + c.0] && !spawns().contains(&c))
            .min_by_key(|&c| self.on_line(c).0.abs_diff(at) + 3 * self.on_line(c).1.abs_diff(line))
            .unwrap_or(self.other_bard);
    }

    /// Whether a protection marker is on or under a piece.
    fn shielded(&self, id: usize) -> bool {
        let p = &self.pieces[id];
        p.boosts.contains(&Some(Boost::Protected))
            || p.cells.iter().any(|&(x, y)| self.get(x, y).and_then(|c| c.boost) == Some(Boost::Protected))
    }

    pub fn get(&self, x: usize, y: usize) -> Option<&Cell> {
        if x >= grid_w() || y >= grid_h() {
            None
        } else {
            Some(&self.cells[y * grid_w() + x])
        }
    }

    pub fn get_mut(&mut self, x: usize, y: usize) -> Option<&mut Cell> {
        if x >= grid_w() || y >= grid_h() {
            None
        } else {
            Some(&mut self.cells[y * grid_w() + x])
        }
    }

    pub fn blocked(&self, x: usize, y: usize) -> bool {
        self.get(x, y).map(|c| c.piece.is_some()).unwrap_or(true)
    }

    pub fn can_place(&self, cells: &[(usize, usize)]) -> bool {
        for &(x, y) in cells {
            if x >= grid_w() || y >= grid_h() {
                return false;
            }
            if spawns().contains(&(x, y)) || (x, y) == self.bard {
                return false;
            }
            let c = &self.cells[y * grid_w() + x];
            if c.piece.is_some() {
                return false;
            }
        }
        true
    }

    pub fn place(&mut self, piece: &Piece, ox: usize, oy: usize) -> usize {
        let cells: Vec<(usize, usize)> = piece
            .cells
            .iter()
            .map(|(dx, dy)| ((ox + *dx as usize), (oy + *dy as usize)))
            .collect();
        let boosts = piece.boosts.clone();
        let protected = boosts.contains(&Some(Boost::Protected))
            || cells.iter().any(|&(x, y)| self.get(x, y).and_then(|c| c.boost) == Some(Boost::Protected));
        let shift = self.depth_for(&cells).unwrap_or(0);
        let id = self.pieces.len();
        let hp = 3.0 * piece.cells.len() as f32;
        self.pieces.push(PlacedPiece {
            shift,
            cells: cells.clone(),
            boosts,
            hp,
            max_hp: hp,
            protected,
        });
        for (j, &(x, y)) in cells.iter().enumerate() {
            let c = &mut self.cells[y * grid_w() + x];
            c.piece = Some(id);
            c.piece_cell_idx = Some(j);
        }
        id
    }

    /// Removes one cell of a piece, leaving the rest standing. Returns the
    /// tower that stood on it.
    pub fn remove_cell(&mut self, x: usize, y: usize) -> Option<usize> {
        let cell = self.get_mut(x, y)?;
        let (pid, idx) = (cell.piece.take()?, cell.piece_cell_idx.take()?);
        let tower = cell.tower.take();
        let piece = &mut self.pieces[pid];
        let left = (piece.cells.len() - 1) as f32 / piece.cells.len() as f32;
        piece.cells.remove(idx);
        piece.boosts.remove(idx);
        piece.hp *= left;
        piece.max_hp *= left;
        let cells = piece.cells.clone();
        for (j, (cx, cy)) in cells.into_iter().enumerate() {
            self.cells[cy * grid_w() + cx].piece_cell_idx = Some(j);
        }
        self.pieces[pid].protected = self.shielded(pid);
        tower
    }

    pub fn destroy_piece(&mut self, id: usize) -> Vec<usize> {
        let mut lost_towers = Vec::new();
        if let Some(p) = self.pieces.get_mut(id) {
            // Cells refer to pieces by index, so keep the slot but empty it.
            p.boosts.clear();
            for (x, y) in std::mem::take(&mut p.cells) {
                let c = &mut self.cells[y * grid_w() + x];
                c.piece = None;
                c.piece_cell_idx = None;
                if let Some(t) = c.tower.take() {
                    lost_towers.push(t);
                }
            }
        }
        lost_towers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(seed: u64, n: usize) -> Grid {
        let mut rng = Rng::new(seed);
        let mut g = Grid::new(&mut rng);
        let (mut placed, mut tries) = (0, 0);
        while placed < n && tries < 5000 {
            tries += 1;
            let p = random_piece(&mut rng);
            let (ox, oy) = (rng.range(3, 14) as usize, rng.range(3, 14) as usize);
            let cells: Vec<_> = p.cells.iter().map(|c| (ox + c.0 as usize, oy + c.1 as usize)).collect();
            let open = walk(&path::flow_where(g.bard, |x, y| g.blocked(x, y) || cells.contains(&(x, y)))).is_some();
            if open && g.can_place(&cells) && g.has_depth(&cells) {
                g.place(&p, ox, oy);
                placed += 1;
            }
        }
        g
    }

    #[test]
    fn turning_twice_changes_nothing() {
        for seed in 1..40 {
            let mut g = filled(seed, 18);
            let look = |g: &Grid| -> Vec<_> { g.cells.iter().map(|c| (c.piece, c.piece_cell_idx, c.boost)).collect() };
            let before = look(&g);
            let count = g.cells.iter().filter(|c| c.piece.is_some()).count();
            g.turn();
            assert_eq!(g.view, View::Side);
            assert_ne!(look(&g), before);
            assert_eq!(g.cells.iter().filter(|c| c.piece.is_some()).count(), count, "pieces overlap");
            assert!(!g.blocked(flame().0, flame().1) && spawns().iter().all(|s| !g.blocked(s.0, s.1)));
            g.turn();
            assert_eq!(look(&g), before);
        }
    }

    #[test]
    fn a_roll_turns_both_views_alike_and_four_undo_it() {
        for seed in 1..20 {
            for way in [Roll::Clockwise, Roll::Counterclockwise] {
                let mut g = filled(seed, 18);
                let look = |g: &Grid| -> Vec<_> { g.cells.iter().map(|c| (c.piece, c.piece_cell_idx, c.boost)).collect() };
                let spots = |g: &Grid| {
                    let mut v: Vec<_> = g.other_cells().into_iter().map(|c| c.0).collect();
                    v.sort();
                    v
                };
                let (before, other) = (look(&g), spots(&g));
                for n in 1..=4 {
                    let mut want: Vec<_> = spots(&g).into_iter().map(|c| way.cell(c)).collect();
                    want.sort();
                    g.roll(way);
                    assert_eq!(spots(&g), want, "the other view rolled differently");
                    assert_eq!(look(&g) == before, n == 4);
                    // The board still turns, and shapes can still be added.
                    let here = look(&g);
                    g.turn();
                    g.turn();
                    assert_eq!(look(&g), here);
                }
                assert_eq!((spots(&g), g.quarters), (other, 0));
                g.roll(way);
                g.roll(way.back());
                assert_eq!(look(&g), before);
            }
        }
        assert!(spawns().iter().all(|&s| spawns().contains(&Roll::Clockwise.cell(s))) && Roll::Clockwise.cell(flame()) == flame());
        assert_eq!(Roll::Clockwise.cell((10, 0)), (20, 10), "top goes to the right");
    }

    #[test]
    fn shapes_get_a_depth_on_a_rolled_board() {
        let mut g = filled(3, 10);
        g.roll(Roll::Clockwise);
        let dot = Piece { cells: vec![(0, 0)], boosts: vec![None] };
        let spot = (4..17).flat_map(|x| (4..17).map(move |y| (x, y))).find(|&c| g.can_place(&[c]) && g.has_depth(&[c])).unwrap();
        let id = g.place(&dot, spot.0, spot.1);
        g.turn();
        let to = g.pieces[id].cells[0];
        assert!(to.0 == spot.0 && to.1 != spot.1, "it moves up or down: {spot:?} to {to:?}");
    }

    #[test]
    fn the_other_view_nearly_always_has_a_way_in() {
        let open = (1..=100).filter(|&s| {
            let mut g = filled(s, 20);
            g.turn();
            walk(&path::flow(&g)).is_some()
        });
        assert!(open.count() >= 98);
    }

    #[test]
    fn both_views_make_for_a_similar_walk() {
        let (mut front, mut side) = (0.0, 0.0);
        for seed in 1..=60 {
            let mut g = filled(seed, 20);
            front += walk(&path::flow(&g)).unwrap();
            g.turn();
            side += walk(&path::flow(&g)).unwrap_or(0.0);
        }
        assert!((side / front - 1.0).abs() < 0.15, "front {front} side {side}");
    }
}
