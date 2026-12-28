use crate::rng::Rng;

pub const GRID_W: usize = 21;
pub const GRID_H: usize = 21;
pub const CELL_PX: f32 = 34.0;
pub const CANVAS_PX: f32 = GRID_W as f32 * CELL_PX;

pub const FLAME: (usize, usize) = (10, 10);
pub const SPAWNS: [(usize, usize); 4] = [(10, 0), (10, 20), (0, 10), (20, 10)];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Boost {
    Range,
    FireRate,
    Damage,
    Gold,
    Protected,
    Chill,
    Fire,
    Electric,
    Arcane,
    Poison,
}

pub const ALL_BOOSTS: [Boost; 10] = [
    Boost::Range,
    Boost::FireRate,
    Boost::Damage,
    Boost::Gold,
    Boost::Protected,
    Boost::Chill,
    Boost::Fire,
    Boost::Electric,
    Boost::Arcane,
    Boost::Poison,
];

impl Boost {
    pub fn letter(self) -> &'static str {
        match self {
            Boost::Range => "R",
            Boost::FireRate => "F",
            Boost::Damage => "D",
            Boost::Gold => "G",
            Boost::Protected => "P",
            Boost::Chill => "C",
            Boost::Fire => "!",
            Boost::Electric => "Z",
            Boost::Arcane => "A",
            Boost::Poison => "x",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Boost::Range => "#4fc3f7",
            Boost::FireRate => "#ffb74d",
            Boost::Damage => "#e57373",
            Boost::Gold => "#ffd54f",
            Boost::Protected => "#b0bec5",
            Boost::Chill => "#81d4fa",
            Boost::Fire => "#ff8a65",
            Boost::Electric => "#fff176",
            Boost::Arcane => "#ce93d8",
            Boost::Poison => "#a5d6a7",
        }
    }
}

#[derive(Clone)]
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

pub fn random_piece(rng: &mut Rng) -> Piece {
    let shape: Vec<(i32, i32)> = rng.choose(SHAPES).to_vec();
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

#[derive(Clone)]
pub struct PlacedPiece {
    pub cells: Vec<(usize, usize)>,
    pub boosts: Vec<Option<Boost>>,
    pub hp: f32,
    pub max_hp: f32,
    pub protected: bool,
}

#[derive(Clone, Default)]
pub struct Cell {
    pub piece: Option<usize>,
    pub piece_cell_idx: Option<usize>,
    pub tower: Option<usize>,
    pub boost: Option<Boost>,
}

pub struct Grid {
    pub cells: Vec<Cell>,
    pub pieces: Vec<PlacedPiece>,
}

impl Grid {
    pub fn new(rng: &mut Rng) -> Self {
        let mut cells = vec![Cell::default(); GRID_W * GRID_H];
        let protected: Vec<(usize, usize)> = SPAWNS.to_vec();
        let mut placed = 0;
        while placed < 7 {
            let x = rng.range(0, GRID_W as i32 - 1) as usize;
            let y = rng.range(0, GRID_H as i32 - 1) as usize;
            if (x, y) == FLAME || protected.contains(&(x, y)) {
                continue;
            }
            let i = y * GRID_W + x;
            if cells[i].boost.is_none() {
                cells[i].boost = Some(*rng.choose(&ALL_BOOSTS));
                placed += 1;
            }
        }
        Grid {
            cells,
            pieces: Vec::new(),
        }
    }

    pub fn get(&self, x: usize, y: usize) -> Option<&Cell> {
        if x >= GRID_W || y >= GRID_H {
            None
        } else {
            Some(&self.cells[y * GRID_W + x])
        }
    }

    pub fn get_mut(&mut self, x: usize, y: usize) -> Option<&mut Cell> {
        if x >= GRID_W || y >= GRID_H {
            None
        } else {
            Some(&mut self.cells[y * GRID_W + x])
        }
    }

    pub fn blocked(&self, x: usize, y: usize) -> bool {
        self.get(x, y).map(|c| c.piece.is_some()).unwrap_or(true)
    }

    pub fn can_place(&self, cells: &[(usize, usize)]) -> bool {
        for &(x, y) in cells {
            if x >= GRID_W || y >= GRID_H {
                return false;
            }
            if SPAWNS.contains(&(x, y)) || (x, y) == FLAME {
                return false;
            }
            let c = &self.cells[y * GRID_W + x];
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
        let protected = cells
            .iter()
            .any(|&(x, y)| self.get(x, y).and_then(|c| c.boost) == Some(Boost::Protected));
        let id = self.pieces.len();
        let hp = 3.0 * piece.cells.len() as f32;
        self.pieces.push(PlacedPiece {
            cells: cells.clone(),
            boosts,
            hp,
            max_hp: hp,
            protected,
        });
        for (j, &(x, y)) in cells.iter().enumerate() {
            let c = &mut self.cells[y * GRID_W + x];
            c.piece = Some(id);
            c.piece_cell_idx = Some(j);
        }
        id
    }

    pub fn destroy_piece(&mut self, id: usize) -> Vec<usize> {
        let mut lost_towers = Vec::new();
        if let Some(p) = self.pieces.get_mut(id) {
            // Cells refer to pieces by index, so keep the slot but empty it.
            p.boosts.clear();
            for (x, y) in std::mem::take(&mut p.cells) {
                let c = &mut self.cells[y * GRID_W + x];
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
