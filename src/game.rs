use crate::cards::{Card, ALL_CARDS};
use crate::creep::{self, Creep, Kind};
use crate::grid::{Boost, Grid, Piece, CELL_PX, FLAME, SPAWNS};
use crate::path;
use crate::rng::Rng;
use crate::tower::{tower_def, Buff, Family, Path, Proj, Tower};
use crate::waves;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Build,
    Combat,
}

/// How long an ice hit slows a creep, in seconds.
const ICE_SLOW_SECS: f32 = 1.5;
/// First wave that also uses the side entrance.
const SIDE_ENTRANCE_WAVE: u32 = 6;
/// Extra gold per kill for each gold boost under a tower.
const GOLD_BOOST: i32 = 1;

pub const BOMB_COST: i32 = 60;
/// Seconds from placing a bomb to the blast.
const BOMB_FUSE: f32 = 3.0;
/// How long the blast is drawn.
pub const BLAST_SECS: f32 = 0.4;

pub struct Bomb {
    pub cell: (usize, usize),
    pub explode_at: f32,
}

pub struct FloatText {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: &'static str,
    pub until: f32,
}

pub struct Game {
    pub rng: Rng,
    pub grid: Grid,
    pub dist: Vec<u16>,
    pub towers: Vec<Option<Tower>>,
    pub creeps: Vec<Option<Creep>>,
    pub projs: Vec<Proj>,
    pub flame_hp: i32,
    pub gold: i32,
    pub wave: u32,
    pub phase: Phase,
    pub spawn_queue: Vec<(Kind, f32, f32)>,
    pub hand: Option<Piece>,
    pub offer: Piece,
    /// Offer to bring back after a returned piece is bought again, so that
    /// buying and returning is not a free reroll.
    pub shelved_offer: Option<Piece>,
    pub ghost: Option<(usize, usize)>,
    pub mouse: (f32, f32),
    pub pending_family: Option<Family>,
    pub selected_tower: Option<usize>,
    pub card_targeting: Option<Card>,
    pub pending_bomb: bool,
    pub bombs: Vec<Bomb>,
    /// Recent blasts: cell and when to stop drawing.
    pub blasts: Vec<((usize, usize), f32)>,
    pub hand_cards: Vec<Card>,
    pub time: f32,
    pub over: Option<bool>,
    pub kills: u32,
    pub gold_bonus: i32,
    pub overcharge_until: f32,
    pub chill_flame_until: f32,
    pub gravity: Option<((f32, f32), f32)>,
    pub floats: Vec<FloatText>,
    pub banner: Option<(String, f32)>,
    pub spawn_edges: [usize; 2],
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let grid = Grid::new(&mut rng);
        let offer = crate::grid::random_piece(&mut rng);
        let e1 = rng.range(0, 3) as usize;
        let e2 = rng.range(0, 3) as usize;
        let mut game = Game {
            rng,
            grid,
            dist: Vec::new(),
            towers: Vec::new(),
            creeps: Vec::new(),
            projs: Vec::new(),
            flame_hp: 20,
            gold: 200,
            wave: 0,
            phase: Phase::Build,
            spawn_queue: Vec::new(),
            hand: None,
            offer,
            shelved_offer: None,
            ghost: None,
            mouse: (-1.0, -1.0),
            pending_family: None,
            selected_tower: None,
            card_targeting: None,
            pending_bomb: false,
            bombs: Vec::new(),
            blasts: Vec::new(),
            hand_cards: vec![Card::Kindling],
            time: 0.0,
            over: None,
            kills: 0,
            gold_bonus: 0,
            overcharge_until: 0.0,
            chill_flame_until: 0.0,
            gravity: None,
            floats: Vec::new(),
            banner: None,
            spawn_edges: [e1, e2],
        };
        game.recompute();
        game
    }

    pub fn recompute(&mut self) {
        self.dist = path::flow(&self.grid);
    }

    pub fn wave_started(&self) -> u32 {
        self.wave
    }

    fn float(&mut self, x: f32, y: f32, text: String, color: &'static str) {
        self.floats.push(FloatText {
            x,
            y,
            text,
            color,
            until: self.time + 1.0,
        });
    }

    pub fn next_wave(&mut self) {
        if self.phase != Phase::Build || self.over.is_some() {
            return;
        }
        self.wave += 1;
        self.phase = Phase::Combat;
        let hp_mult = waves::wave_hp_mult(self.wave);
        for s in waves::composition(self.wave) {
            self.spawn_queue.push((s.kind, hp_mult, s.delay));
        }
        self.banner = Some((format!("Wave {}", self.wave), self.time + 2.5));
    }

    /// Entrances of the wave being built for or fought: the main one, then the
    /// side one that later waves also use.
    pub fn entrances(&self) -> Vec<usize> {
        let wave = if self.phase == Phase::Build { self.wave + 1 } else { self.wave };
        let [main, side] = self.spawn_edges;
        if wave >= SIDE_ENTRANCE_WAVE && side != main {
            vec![main, side]
        } else {
            vec![main]
        }
    }

    fn spawn_creep(&mut self, kind: Kind, hp_mult: f32) {
        let edge = if self.wave >= SIDE_ENTRANCE_WAVE && self.rng.chance(0.4) {
            self.spawn_edges[1]
        } else {
            self.spawn_edges[0]
        };
        let (sx, sy) = SPAWNS[edge];
        let id = self.creeps.len();
        self.creeps
            .push(Some(Creep::new(kind, sx as f32 + 0.5, sy as f32 + 0.5, hp_mult, self.time)));
        let _ = id;
    }

    pub fn update(&mut self, dt: f32) {
        if self.over.is_some() {
            return;
        }
        self.time += dt;

        // Whatever the gold went on, don't leave an unaffordable tower armed.
        if self.pending_family.map(|f| self.gold < tower_def(f).cost).unwrap_or(false) {
            self.pending_family = None;
        }
        if self.gold < BOMB_COST {
            self.pending_bomb = false;
        }

        self.update_bombs();

        if self.phase == Phase::Combat {
            let now = self.time;
            for e in self.spawn_queue.iter_mut() {
                e.2 -= dt;
            }
            let due: Vec<(Kind, f32)> = self
                .spawn_queue
                .iter()
                .filter(|e| e.2 <= 0.0)
                .map(|e| (e.0, e.1))
                .collect();
            self.spawn_queue.retain(|e| e.2 > 0.0);
            for (kind, hp) in due {
                self.spawn_creep(kind, hp);
            }
            let _ = now;
        }

        self.update_creeps(dt);
        self.update_towers(dt);
        self.update_projs(dt);

        // Burn, poison and chain damage only lower hp; pay out for those here.
        for cid in 0..self.creeps.len() {
            if self.creeps[cid].as_ref().map(|c| c.hp <= 0.0).unwrap_or(false) {
                self.on_kill(cid);
            }
        }

        if self.phase == Phase::Combat
            && self.spawn_queue.is_empty()
            && self.creeps.iter().all(|c| c.is_none())
            && self.projs.is_empty()
        {
            self.gold_bonus = 0;
            let bonus = 10 + 2 * self.wave as i32;
            self.gold += bonus;
            self.float(
                FLAME.0 as f32 + 0.5,
                FLAME.1 as f32 + 0.5,
                format!("+{}", bonus),
                "#ffd54f",
            );
            if self.hand_cards.len() < 6 {
                self.draw_card();
            }
            if self.wave >= waves::WIN_WAVE {
                self.over = Some(true);
            } else {
                self.phase = Phase::Build;
                self.offer = crate::grid::random_piece(&mut self.rng);
                self.shelved_offer = None;
                // Picked now so the build phase can show them.
                self.spawn_edges =
                    [self.rng.range(0, 3) as usize, self.rng.range(0, 3) as usize];
            }
        }

        self.floats.retain(|f| f.until > self.time);
        if let Some((_, until)) = self.banner {
            if until < self.time {
                self.banner = None;
            }
        }

        if self.flame_hp <= 0 && self.over.is_none() {
            self.over = Some(false);
        }
    }

    fn update_bombs(&mut self) {
        let time = self.time;
        self.blasts.retain(|b| b.1 > time);
        let due: Vec<(usize, usize)> =
            self.bombs.iter().filter(|b| b.explode_at <= time).map(|b| b.cell).collect();
        if due.is_empty() {
            return;
        }
        self.bombs.retain(|b| b.explode_at > time);
        for (x, y) in due {
            if let Some(slot) = self.grid.remove_cell(x, y) {
                self.towers[slot] = None;
                if self.selected_tower == Some(slot) {
                    self.selected_tower = None;
                }
            }
            self.blasts.push(((x, y), time + BLAST_SECS));
        }
        self.recompute();
    }

    pub fn toggle_pending_bomb(&mut self) {
        let arm = !self.pending_bomb;
        self.cancel_modes();
        self.selected_tower = None;
        self.pending_bomb = arm;
    }

    /// Lights a bomb on a piece cell; the blast takes the block and any tower.
    pub fn place_bomb(&mut self, x: usize, y: usize) {
        let taken = self.bombs.iter().any(|b| b.cell == (x, y));
        let on_piece = self.grid.get(x, y).map(|c| c.piece.is_some()).unwrap_or(false);
        if self.gold < BOMB_COST || taken || !on_piece {
            return;
        }
        self.gold -= BOMB_COST;
        self.bombs.push(Bomb { cell: (x, y), explode_at: self.time + BOMB_FUSE });
        // One at a time: a stray second click would be an expensive mistake.
        self.pending_bomb = false;
    }

    /// Open ground with no creep standing on it.
    fn can_place(&self, cells: &[(usize, usize)]) -> bool {
        self.grid.can_place(cells)
            && !self
                .creeps
                .iter()
                .flatten()
                .any(|c| cells.contains(&(c.x as usize, c.y as usize)))
    }

    fn update_creeps(&mut self, dt: f32) {
        let time = self.time;
        let mut need_recompute = false;
        for cid in 0..self.creeps.len() {
            let Some(creep) = self.creeps[cid].as_mut() else {
                continue;
            };
            if creep.hp <= 0.0 {
                continue;
            }
            if time < creep.burn_until {
                creep.hp -= creep.burn_dps * dt;
            }
            if time < creep.poison_until {
                creep.hp -= creep.poison_dps * dt;
            }
            if creep.hp <= 0.0 {
                continue;
            }
            if creep.flash > 0.0 {
                creep.flash -= dt;
            }
            let (cx, cy) = (creep.x as usize, creep.y as usize);
            if (cx, cy) == FLAME {
                let d = creep::def(creep.kind).dmg;
                self.flame_hp -= d;
                self.float(
                    FLAME.0 as f32 + 0.5,
                    FLAME.1 as f32,
                    format!("-{}", d),
                    "#ff5252",
                );
                self.creeps[cid] = None;
                continue;
            }
            let cur = self.dist[cy * crate::grid::GRID_W + cx];
            let mut speed = creep.effective_speed(time);
            if time < self.chill_flame_until {
                let dx = creep.x - (FLAME.0 as f32 + 0.5);
                let dy = creep.y - (FLAME.1 as f32 + 0.5);
                if dx * dx + dy * dy < 2.5 * 2.5 {
                    speed *= 0.7;
                }
            }
            if let Some(((gx, gy), until)) = self.gravity {
                if time < until {
                    let dx = creep.x - gx;
                    let dy = creep.y - gy;
                    if dx * dx + dy * dy < 2.5 * 2.5 {
                        speed *= 0.5;
                    }
                }
            }
            if cur == path::INF {
                let mut target = None;
                for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx < 0 || ny < 0 {
                        continue;
                    }
                    let (nx, ny) = (nx as usize, ny as usize);
                    if let Some(cell) = self.grid.get(nx, ny) {
                        if let Some(pid) = cell.piece {
                            if !self.grid.pieces[pid].protected {
                                target = Some((nx, ny));
                                break;
                            }
                        }
                    }
                }
                if let Some((tx, ty)) = target {
                    creep.attack_cd -= dt;
                    if creep.attack_cd <= 0.0 {
                        creep.attack_cd = 1.0;
                        let pid = self.grid.get(tx, ty).unwrap().piece.unwrap();
                        let piece = &mut self.grid.pieces[pid];
                        piece.hp -= 1.0;
                        if piece.hp <= 0.0 {
                            let lost = self.grid.destroy_piece(pid);
                            for lt in lost {
                                let cell = self.towers[lt].as_ref().unwrap().cell;
                                self.towers[lt] = None;
                                if let Some(c) = self.grid.get_mut(cell.0, cell.1) {
                                    c.tower = None;
                                }
                                if self.selected_tower == Some(lt) {
                                    self.selected_tower = None;
                                }
                            }
                            need_recompute = true;
                        }
                    }
                    creep.attacking = Some((tx, ty));
                } else {
                    let mut nearest: Option<((f32, f32), f32)> = None;
                    for piece in self.grid.pieces.iter() {
                        if piece.protected {
                            continue;
                        }
                        for &(x, y) in &piece.cells {
                            let dx = x as f32 + 0.5 - creep.x;
                            let dy = y as f32 + 0.5 - creep.y;
                            let d2 = dx * dx + dy * dy;
                            if nearest.map(|(_, bd)| d2 < bd).unwrap_or(true) {
                                nearest = Some(((x as f32 + 0.5, y as f32 + 0.5), d2));
                            }
                        }
                    }
                    if let Some(((tx, ty), _)) = nearest {
                        let dx = tx - creep.x;
                        let dy = ty - creep.y;
                        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                        let step = speed * dt;
                        if step >= len {
                            creep.x = tx;
                            creep.y = ty;
                        } else {
                            creep.x += dx / len * step;
                            creep.y += dy / len * step;
                        }
                    }
                    creep.attacking = None;
                }
                continue;
            }
            creep.attacking = None;
            if let Some((nx, ny)) = path::next_cell(&self.grid, &self.dist, cx, cy) {
                let tx = nx as f32 + 0.5;
                let ty = ny as f32 + 0.5;
                let dx = tx - creep.x;
                let dy = ty - creep.y;
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let step = speed * dt;
                if step >= len {
                    creep.x = tx;
                    creep.y = ty;
                } else {
                    creep.x += dx / len * step;
                    creep.y += dy / len * step;
                }
            }
        }
        if need_recompute {
            self.recompute();
        }
    }

    pub fn tower_stats_ref(&self, t: &Tower) -> (f32, f32, f32) {
        self.tower_stats(t)
    }

    fn update_towers(&mut self, dt: f32) {
        for t in self.towers.iter_mut().flatten() {
            if t.flash > 0.0 {
                t.flash -= dt;
            }
            t.cd_left -= dt;
        }
        let mut fires: Vec<(usize, f32, Proj)> = Vec::new();
        for (slot, t) in self.towers.iter().enumerate() {
            let Some(t) = t else { continue };
            if t.cd_left > 0.0 {
                continue;
            }
            let (dmg, rate, range) = self.tower_stats(t);
            let (tx, ty) = (t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.5);
            let mut target: Option<(usize, f32)> = None;
            for (cid, c) in self.creeps.iter().enumerate() {
                let Some(c) = c else { continue };
                if c.hp <= 0.0 {
                    continue;
                }
                let dx = c.x - tx;
                let dy = c.y - ty;
                if dx * dx + dy * dy > range * range {
                    continue;
                }
                let (cx, cy) = (c.x as usize, c.y as usize);
                let d = self.dist[cy * crate::grid::GRID_W + cx];
                let key = if d == path::INF {
                    10000.0 + dx * dx + dy * dy
                } else {
                    d as f32
                };
                if target.map(|(_, bk)| key < bk).unwrap_or(true) {
                    target = Some((cid, key));
                }
            }
            if let Some((cid, _)) = target {
                fires.push((
                    slot,
                    1.0 / rate,
                    Proj {
                        x: tx,
                        y: ty,
                        target: cid,
                        speed: 8.0,
                        dmg,
                        family: t.family,
                        dead: false,
                        chain: if t.family == Family::Electric { 2 } else { 0 },
                        slow: t.family == Family::Ice,
                        burn: t.family == Family::Fire,
                        poison: t.family == Family::Poison,
                        pierce: t.family == Family::Arcane,
                        bounty: GOLD_BOOST
                            * self.tower_boosts(t).iter().filter(|b| **b == Boost::Gold).count() as i32,
                    },
                ));
            }
        }
        for (slot, cd, proj) in fires {
            if let Some(t) = self.towers[slot].as_mut() {
                t.cd_left = cd;
            }
            self.projs.push(proj);
        }
    }

    fn tower_boosts(&self, t: &Tower) -> Vec<Boost> {
        self.boosts_at(t.cell.0, t.cell.1)
    }

    /// Boosts on a cell: the map tile's and the piece's.
    pub fn boosts_at(&self, x: usize, y: usize) -> Vec<Boost> {
        let mut boosts = Vec::new();
        if let Some(cell) = self.grid.get(x, y) {
            boosts.extend(cell.boost);
            if let (Some(pid), Some(idx)) = (cell.piece, cell.piece_cell_idx) {
                boosts.extend(self.grid.pieces[pid].boosts[idx]);
            }
        }
        boosts
    }

    fn tower_stats(&self, t: &Tower) -> (f32, f32, f32) {
        let mut dmg_mult = 1.0f32;
        let mut rate_mult = 1.0f32;
        let mut range_add = 0.0f32;
        let mut family_mult = 1.0f32;
        for b in self.tower_boosts(t) {
            match b {
                Boost::Range => range_add += 0.2 * tower_def(t.family).range,
                Boost::FireRate => rate_mult *= 1.2,
                Boost::Damage => dmg_mult *= 1.2,
                Boost::Chill => {
                    if t.family == Family::Ice {
                        family_mult *= 1.25
                    }
                }
                Boost::Fire => {
                    if t.family == Family::Fire {
                        family_mult *= 1.25
                    }
                }
                Boost::Electric => {
                    if t.family == Family::Electric {
                        family_mult *= 1.25
                    }
                }
                Boost::Arcane => {
                    if t.family == Family::Arcane {
                        family_mult *= 1.25
                    }
                }
                Boost::Poison => {
                    if t.family == Family::Poison {
                        family_mult *= 1.25
                    }
                }
                _ => {}
            }
        }
        if self.time < self.overcharge_until && t.family == Family::Electric {
            family_mult *= 1.5;
        }
        let (mut dmg, rate, mut range) = t.stats(self.time, family_mult);
        dmg *= dmg_mult;
        range += range_add;
        let rate = rate * rate_mult;
        (dmg, rate, range)
    }

    fn update_projs(&mut self, dt: f32) {
        for i in 0..self.projs.len() {
            let target = self.projs[i].target;
            let Some(creep) = self.creeps.get(target).and_then(|c| c.as_ref()) else {
                self.projs[i].dead = true;
                continue;
            };
            if creep.hp <= 0.0 {
                self.projs[i].dead = true;
                continue;
            }
            let (cx, cy) = (creep.x, creep.y);
            let dx = cx - self.projs[i].x;
            let dy = cy - self.projs[i].y;
            let len = (dx * dx + dy * dy).sqrt();
            if len < 0.35 {
                self.projs[i].dead = true;
                let p = self.projs[i].clone();
                self.hit_creep(target, &p);
                continue;
            }
            let step = self.projs[i].speed * dt;
            self.projs[i].x += dx / len * step;
            self.projs[i].y += dy / len * step;
        }
        self.projs.retain(|p| !p.dead);
    }

    fn hit_creep(&mut self, cid: usize, p: &Proj) {
        let mut mult = creep::resist_mult(self.creeps[cid].as_ref().unwrap().kind, p.family);
        if p.pierce {
            mult = 1.0 - (1.0 - mult) * 0.5;
        }
        let dmg = p.dmg * mult;
        let time = self.time;
        let is_boss = self.creeps[cid].as_ref().unwrap().kind == Kind::Boss;
        let mut dmg = dmg;
        if is_boss && p.family == Family::Fragile {
            dmg *= 2.0;
        }
        {
            let c = self.creeps[cid].as_mut().unwrap();
            c.hp -= dmg;
            c.bounty = p.bounty;
            c.flash = 0.1;
            if p.slow {
                c.slow_until = (time + ICE_SLOW_SECS).max(c.slow_until);
                c.slow_factor = 0.4;
            }
            if p.burn {
                c.burn_dps = 3.0;
                c.burn_until = time + 3.0;
            }
            if p.poison {
                c.poison_dps = (c.poison_dps + 2.0).min(10.0);
                c.poison_until = time + 3.0;
            }
        }
        if p.chain > 0 {
            let (sx, sy) = {
                let c = self.creeps[cid].as_ref().unwrap();
                (c.x, c.y)
            };
            let mut chained: Vec<usize> = Vec::new();
            for (oid, oc) in self.creeps.iter().enumerate() {
                if oid == cid || chained.len() >= p.chain as usize {
                    continue;
                }
                if let Some(oc) = oc {
                    if oc.hp <= 0.0 {
                        continue;
                    }
                    let dx = oc.x - sx;
                    let dy = oc.y - sy;
                    if dx * dx + dy * dy < 4.0 {
                        chained.push(oid);
                    }
                }
            }
            for oid in chained {
                let omult = creep::resist_mult(
                    self.creeps[oid].as_ref().unwrap().kind,
                    p.family,
                );
                let odmg = p.dmg * 0.6 * omult;
                let oc = self.creeps[oid].as_mut().unwrap();
                oc.hp -= odmg;
                oc.bounty = p.bounty;
                oc.flash = 0.1;
            }
        }
        if self.creeps[cid].as_ref().unwrap().hp <= 0.0 {
            self.on_kill(cid);
        }
    }

    fn on_kill(&mut self, cid: usize) {
        let (kind, x, y, bounty) = {
            let c = self.creeps[cid].as_ref().unwrap();
            (c.kind, c.x, c.y, c.bounty)
        };
        let g = creep::def(kind).gold + self.gold_bonus + bounty;
        self.gold += g;
        self.kills += 1;
        self.creeps[cid] = None;
        self.float(x, y, format!("+{}", g), "#ffd54f");
    }

    pub fn buy_offer(&mut self) {
        let cost = self.offer.cost();
        if self.gold < cost || self.hand.is_some() {
            return;
        }
        self.gold -= cost;
        self.hand = Some(self.offer.clone());
        self.cancel_modes();
        self.offer = match self.shelved_offer.take() {
            Some(p) => p,
            None => crate::grid::random_piece(&mut self.rng),
        };
    }

    /// Puts the held piece back in the shop for a full refund.
    pub fn return_hand(&mut self) {
        if let Some(p) = self.hand.take() {
            self.gold += p.cost();
            self.shelved_offer = Some(std::mem::replace(&mut self.offer, p));
        }
    }

    /// Esc: drop an armed tower or card first, otherwise return the held piece.
    pub fn escape(&mut self) {
        if self.armed() {
            self.cancel_modes();
        } else {
            self.return_hand();
        }
    }

    pub fn reroll_offer(&mut self) {
        if self.gold < 6 {
            return;
        }
        self.gold -= 6;
        self.offer = crate::grid::random_piece(&mut self.rng);
    }

    pub fn rotate_hand(&mut self) {
        if let Some(p) = self.hand.as_mut() {
            p.rotate();
        }
    }

    pub fn place_hand(&mut self, x: usize, y: usize) {
        let Some(piece) = self.hand.clone() else {
            return;
        };
        let cells: Vec<(usize, usize)> = piece
            .cells
            .iter()
            .map(|(dx, dy)| (x + *dx as usize, y + *dy as usize))
            .collect();
        if !self.can_place(&cells) {
            return;
        }
        self.grid.place(&piece, x, y);
        self.hand = None;
        self.recompute();
    }

    pub fn buy_tower(&mut self, family: Family, x: usize, y: usize) {
        let d = tower_def(family);
        if self.gold < d.cost {
            return;
        }
        let info = self
            .grid
            .get(x, y)
            .map(|c| (c.piece, c.tower, c.boost));
        let Some((pid, tower, boost)) = info else {
            return;
        };
        if pid.is_none() || tower.is_some() {
            return;
        }
        let slot = self.towers.len();
        if let Some(cell) = self.grid.get_mut(x, y) {
            cell.tower = Some(slot);
        }
        if boost == Some(Boost::Protected) {
            self.grid.pieces[pid.unwrap()].protected = true;
        }
        self.towers.push(Some(Tower::new(family, (x, y))));
        self.gold -= d.cost;
    }

    pub fn upgrade_tower(&mut self, path: Path) {
        let Some(idx) = self.selected_tower else {
            return;
        };
        let Some(t) = self.towers[idx].as_mut() else {
            return;
        };
        if t.levels >= 3 || (t.path != Path::None && t.path != path) {
            return;
        }
        let cost = t.upgrade_cost();
        if self.gold < cost {
            return;
        }
        self.gold -= cost;
        t.path = path;
        t.levels += 1;
    }

    pub fn sell_tower(&mut self) {
        let Some(idx) = self.selected_tower else {
            return;
        };
        let Some(t) = self.towers[idx].as_ref() else {
            return;
        };
        let refund = (tower_def(t.family).cost as f32 * 0.5) as i32 + 10 * t.levels as i32;
        self.gold += refund;
        let (x, y) = t.cell;
        self.towers[idx] = None;
        if let Some(c) = self.grid.get_mut(x, y) {
            c.tower = None;
        }
        self.selected_tower = None;
    }

    pub fn repair_flame(&mut self) {
        if self.gold < 40 || self.flame_hp >= 40 {
            return;
        }
        self.gold -= 40;
        self.flame_hp = (self.flame_hp + 5).min(40);
        self.float(
            FLAME.0 as f32 + 0.5,
            FLAME.1 as f32 + 0.5,
            "+5".to_string(),
            "#ff9a3c",
        );
    }

    pub fn draw_card(&mut self) {
        let card = *self.rng.choose(&ALL_CARDS);
        self.hand_cards.push(card);
    }

    pub fn start_card(&mut self, card: Card) {
        if self.card_targeting == Some(card) {
            self.card_targeting = None;
            return;
        }
        if card.needs_tower() {
            self.cancel_modes();
            self.card_targeting = Some(card);
        } else {
            self.play_card(card, None);
        }
    }

    pub fn toggle_pending_family(&mut self, family: Family) {
        self.card_targeting = None;
        self.pending_bomb = false;
        self.selected_tower = None;
        self.pending_family = if self.pending_family == Some(family) {
            None
        } else {
            Some(family)
        };
    }

    /// A tower, card or bomb is waiting for a click on the board.
    fn armed(&self) -> bool {
        self.pending_family.is_some() || self.card_targeting.is_some() || self.pending_bomb
    }

    pub fn cancel_modes(&mut self) {
        self.pending_bomb = false;
        self.card_targeting = None;
        self.pending_family = None;
    }

    pub fn play_card(&mut self, card: Card, tower_slot: Option<usize>) {
        match card {
            Card::Kindling => {
                self.flame_hp = (self.flame_hp + 5).min(40);
                self.float(FLAME.0 as f32 + 0.5, FLAME.1 as f32 + 0.5, "+5".into(), "#ff9a3c");
            }
            Card::ChillFlame => self.chill_flame_until = self.time + 60.0,
            Card::Overcharge => self.overcharge_until = self.time + 45.0,
            Card::FrostNova => {
                for c in self.creeps.iter_mut().flatten() {
                    c.slow_until = self.time + 5.0;
                    c.slow_factor = 0.5;
                }
            }
            Card::GoldRush => self.gold_bonus += 2,
            Card::PowerSurge => {
                if let Some(i) = tower_slot {
                    if let Some(t) = self.towers[i].as_mut() {
                        t.buff = Some(Buff { dmg_mult: 2.0, rate_mult: 1.0, add_range: 0.0, until: self.time + 20.0 });
                    }
                }
            }
            Card::Farsight => {
                if let Some(i) = tower_slot {
                    if let Some(t) = self.towers[i].as_mut() {
                        t.buff = Some(Buff { dmg_mult: 1.0, rate_mult: 1.0, add_range: 2.0, until: self.time + 20.0 });
                    }
                }
            }
            Card::Haste => {
                if let Some(i) = tower_slot {
                    if let Some(t) = self.towers[i].as_mut() {
                        t.buff = Some(Buff { dmg_mult: 1.0, rate_mult: 2.0, add_range: 0.0, until: self.time + 20.0 });
                    }
                }
            }
            Card::GravityWell => {
                if let Some(i) = tower_slot {
                    if let Some(t) = self.towers[i].as_ref() {
                        self.gravity = Some(((t.cell.0 as f32 + 0.5, t.cell.1 as f32 + 0.5), self.time + 12.0));
                    }
                }
            }
        }
        if let Some(pos) = self.hand_cards.iter().position(|c| *c == card) {
            self.hand_cards.remove(pos);
        }
        self.card_targeting = None;
    }

    /// A held piece goes on open ground, while towers, cards and bombs target
    /// piece cells, so an armed one never blocks placing the piece.
    fn hand_takes_cell(&self, x: usize, y: usize) -> bool {
        self.hand.is_some() && !self.grid.blocked(x, y)
    }

    pub fn ghost_visible(&self) -> bool {
        self.hand.is_some()
            && self.ghost.map(|(x, y)| !self.armed() || self.hand_takes_cell(x, y)).unwrap_or(false)
    }

    pub fn ghost_valid(&self) -> bool {
        let Some((gx, gy)) = self.ghost else {
            return false;
        };
        let Some(piece) = self.hand.as_ref() else {
            return false;
        };
        let cells: Vec<(usize, usize)> = piece
            .cells
            .iter()
            .map(|(dx, dy)| (gx + *dx as usize, gy + *dy as usize))
            .collect();
        self.can_place(&cells)
    }

    pub fn click(&mut self, px: f32, py: f32) {
        if self.over.is_some() {
            return;
        }
        let gx = (px / CELL_PX) as isize;
        let gy = (py / CELL_PX) as isize;
        if gx < 0 || gy < 0 || gx >= crate::grid::GRID_W as isize || gy >= crate::grid::GRID_H as isize {
            return;
        }
        let (gx, gy) = (gx as usize, gy as usize);

        if self.hand_takes_cell(gx, gy) {
            self.place_hand(gx, gy);
            return;
        }

        if self.pending_bomb {
            self.place_bomb(gx, gy);
            return;
        }

        if let Some(card) = self.card_targeting {
            if let Some(cell) = self.grid.get(gx, gy) {
                if let Some(slot) = cell.tower {
                    self.play_card(card, Some(slot));
                    return;
                }
            }
            return;
        }

        if let Some(family) = self.pending_family {
            self.buy_tower(family, gx, gy);
            return;
        }

        if self.hand.is_some() {
            self.place_hand(gx, gy);
            if self.hand.is_some() {
                if let Some(cell) = self.grid.get(gx, gy) {
                    if let Some(slot) = cell.tower {
                        self.selected_tower = Some(slot);
                    }
                }
            }
            return;
        }

        if let Some(cell) = self.grid.get(gx, gy) {
            self.selected_tower = cell.tower;
        }
    }

    pub fn hover(&mut self, px: f32, py: f32) {
        self.mouse = (px, py);
        if px < 0.0 || py < 0.0 || px >= crate::grid::CANVAS_PX || py >= crate::grid::CANVAS_PX {
            self.ghost = None;
            return;
        }
        let gx = (px / CELL_PX) as usize;
        let gy = (py / CELL_PX) as usize;
        self.ghost = Some((gx.min(crate::grid::GRID_W - 1), gy.min(crate::grid::GRID_H - 1)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Grid, FLAME, SPAWNS};

    #[test]
    fn path_reaches_flame() {
        let mut g = Game::new(42);
        g.recompute();
        let (sx, sy) = SPAWNS[0];
        let d = g.dist[sy * crate::grid::GRID_W + sx];
        assert!(d != path::INF && d > 0);
        assert_eq!(g.dist[FLAME.1 * crate::grid::GRID_W + FLAME.0], 0);
    }

    #[test]
    fn placement_blocks_and_reroutes() {
        let mut g = Game::new(7);
        let piece = crate::grid::random_piece(&mut g.rng);
        let px = FLAME.0;
        let py = FLAME.1 - 1;
        let cells: Vec<(usize, usize)> = piece
            .cells
            .iter()
            .map(|(dx, dy)| ((px as i32 + *dx) as usize, (py as i32 + *dy) as usize))
            .collect();
        let can = g.grid.can_place(&cells);
        if can {
            let before = g.dist[(FLAME.1 - 2) * crate::grid::GRID_W + FLAME.0];
            g.grid.place(&piece, px, py);
            g.recompute();
            let after = g.dist[(FLAME.1 - 2) * crate::grid::GRID_W + FLAME.0];
            assert!(before == path::INF || after > before || after == path::INF);
            assert!(g.grid.blocked(px, py));
        }
    }

    #[test]
    fn creeps_damage_flame_when_unopposed() {
        let mut g = Game::new(99);
        g.next_wave();
        let flame0 = g.flame_hp;
        for _ in 0..6000 {
            g.update(0.05);
            if g.flame_hp < flame0 {
                break;
            }
        }
        assert!(g.flame_hp < flame0, "creeps should reach and damage the flame");
    }

    #[test]
    fn towers_kill_creeps() {
        let mut g = Game::new(123);
        g.gold = 10000;
        for wy in [FLAME.1 - 1, FLAME.1 + 1] {
            g.grid.place(
                &crate::grid::Piece {
                    cells: vec![(0, 0), (1, 0), (2, 0)],
                    boosts: vec![None; 3],
                },
                FLAME.0 - 1,
                wy,
            );
        }
        g.recompute();
        for dx in 0..3 {
            g.buy_tower(Family::Fragile, FLAME.0 - 1 + dx, FLAME.1 - 1);
            g.buy_tower(Family::Fragile, FLAME.0 - 1 + dx, FLAME.1 + 1);
        }
        g.next_wave();
        let mut killed_any = false;
        for _ in 0..6000 {
            g.update(0.05);
            if g.kills > 0 {
                killed_any = true;
                break;
            }
        }
        assert!(killed_any, "towers should kill creeps");
        assert!(g.flame_hp >= 20 - 3);
    }

    #[test]
    fn sealed_creeps_attack_pieces() {
        let mut g = Game::new(5);
        g.gold = 10000;
        let walls: Vec<((usize, usize), usize)> = vec![
            ((9, 9), 0), ((9, 10), 0), ((9, 11), 0), ((10, 9), 1), ((10, 11), 2), ((11, 9), 3),
            ((11, 10), 4), ((11, 11), 5),
        ];
        for ((x, y), id) in &walls {
            g.grid.place(
                &crate::grid::Piece { cells: vec![(0, 0)], boosts: vec![None] },
                *x, *y,
            );
            let _ = id;
        }
        g.recompute();
        let (sx, sy) = SPAWNS[0];
        assert_eq!(g.dist[sy * crate::grid::GRID_W + sx], path::INF);
        g.next_wave();
        let mut piece_destroyed = false;
        for _ in 0..12000 {
            g.update(0.05);
            if g.grid.pieces.iter().any(|p| p.hp < p.max_hp) {
                piece_destroyed = true;
                break;
            }
        }
        assert!(piece_destroyed, "sealed creeps must break pieces");
    }

    #[test]
    fn full_game_survivable() {
        let mut g = Game::new(2024);
        g.gold = 5000;
        for wy in [FLAME.1 - 1, FLAME.1 + 1] {
            g.grid.place(
                &crate::grid::Piece {
                    cells: vec![(0, 0), (1, 0), (2, 0), (3, 0)],
                    boosts: vec![None; 4],
                },
                FLAME.0 - 2,
                wy,
            );
        }
        g.recompute();
        for dx in 0..4 {
            g.buy_tower(Family::Fire, FLAME.0 - 2 + dx, FLAME.1 - 1);
            g.buy_tower(Family::Ice, FLAME.0 - 2 + dx, FLAME.1 + 1);
        }
        let mut waves_done = 0;
        for _ in 0..120000 {
            g.update(0.05);
            if g.phase == Phase::Build {
                waves_done += 1;
                if waves_done >= 3 {
                    break;
                }
                g.gold += 200;
                for dx in 0..4 {
                    for wy in [FLAME.1 - 2, FLAME.1 + 2] {
                        g.grid.place(
                            &crate::grid::Piece { cells: vec![(0, 0)], boosts: vec![None] },
                            FLAME.0 - 2 + dx, wy,
                        );
                        g.buy_tower(Family::Electric, FLAME.0 - 2 + dx, wy);
                    }
                }
                g.recompute();
            }
            if g.over.is_some() {
                break;
            }
        }
        assert!(waves_done >= 3, "should clear at least 3 waves, got {}", waves_done);
    }

    #[test]
    fn grid_and_rng_sanity() {
        let mut g = Game::new(1);
        assert_eq!(g.grid.cells.len(), crate::grid::GRID_W * crate::grid::GRID_H);
        assert!(g.grid.pieces.is_empty());
        let mut rng = crate::rng::Rng::new(9);
        let a = rng.next_u64();
        let b = rng.next_u64();
        assert_ne!(a, b);
    }

    fn px(c: usize) -> f32 {
        (c as f32 + 0.5) * CELL_PX
    }

    fn dot() -> Piece {
        Piece { cells: vec![(0, 0)], boosts: vec![None] }
    }

    fn add_creep(g: &mut Game, hp: f32) -> usize {
        let mut c = Creep::new(Kind::Normal, 3.5, 3.5, 1.0, g.time);
        c.hp = hp;
        g.creeps.push(Some(c));
        g.creeps.len() - 1
    }

    fn shot(family: Family, dmg: f32) -> Proj {
        Proj {
            x: 3.5,
            y: 3.5,
            target: 0,
            speed: 8.0,
            dmg,
            family,
            dead: false,
            chain: if family == Family::Electric { 2 } else { 0 },
            slow: family == Family::Ice,
            burn: family == Family::Fire,
            poison: family == Family::Poison,
            pierce: family == Family::Arcane,
            bounty: 0,
        }
    }

    #[test]
    fn ice_slow_lasts_then_expires() {
        let mut g = Game::new(3);
        let c = add_creep(&mut g, 20.0);
        g.hit_creep(c, &shot(Family::Ice, 1.0));
        let base = creep::def(Kind::Normal).speed;
        let creep = g.creeps[c].as_ref().unwrap();
        assert!(creep.effective_speed(g.time + 1.0) < base);
        assert_eq!(creep.effective_speed(g.time + ICE_SLOW_SECS + 0.1), base);
    }

    #[test]
    fn dot_and_chain_kills_pay_once() {
        for family in [Family::Fire, Family::Poison, Family::Electric] {
            let mut g = Game::new(3);
            let gold = g.gold;
            let main = add_creep(&mut g, if family == Family::Electric { 1000.0 } else { 1.0 });
            if family == Family::Electric {
                add_creep(&mut g, 1.0);
            }
            g.hit_creep(main, &shot(family, if family == Family::Electric { 7.0 } else { 0.0 }));
            for _ in 0..60 {
                g.update(0.05);
            }
            assert_eq!(g.kills, 1, "{family:?}");
            assert_eq!(g.gold - gold, creep::def(Kind::Normal).gold, "{family:?}");
        }
    }

    #[test]
    fn gold_boost_pays_extra() {
        let mut g = Game::new(3);
        g.grid.get_mut(3, 4).unwrap().boost = None;
        g.grid.place(&Piece { cells: vec![(0, 0)], boosts: vec![Some(Boost::Gold)] }, 3, 4);
        g.buy_tower(Family::Normal, 3, 4);
        let gold = g.gold;
        add_creep(&mut g, 1.0);
        for _ in 0..40 {
            g.update(0.05);
        }
        assert_eq!(g.gold - gold, creep::def(Kind::Normal).gold + GOLD_BOOST);
    }

    #[test]
    fn gold_rush_in_build_covers_next_wave_only() {
        let mut g = Game::new(3);
        g.play_card(Card::GoldRush, None);
        g.next_wave();
        assert_eq!(g.gold_bonus, 2);
        g.spawn_queue.clear();
        g.update(0.05);
        assert!(g.phase == Phase::Build);
        assert_eq!(g.gold_bonus, 0);
    }

    #[test]
    fn destroyed_piece_leaves_no_cells() {
        let mut g = Game::new(3);
        let id = g.grid.place(&dot(), 5, 5);
        g.grid.destroy_piece(id);
        assert!(g.grid.pieces[id].cells.is_empty());
        assert!(!g.grid.blocked(5, 5));
        assert_ne!(g.grid.place(&dot(), 5, 5), id);
    }

    #[test]
    fn armed_tower_or_card_does_not_block_piece() {
        // Armed before buying the piece, then armed while holding it.
        for arm_first in [true, false] {
            for card in [true, false] {
                let mut g = Game::new(3);
                g.offer = dot();
                let arm = |g: &mut Game| {
                    if card {
                        g.start_card(Card::Haste)
                    } else {
                        g.toggle_pending_family(Family::Normal)
                    }
                };
                if arm_first {
                    arm(&mut g);
                    g.buy_offer();
                } else {
                    g.buy_offer();
                    arm(&mut g);
                }
                g.hover(px(8), px(8));
                assert!(g.ghost_visible());
                g.click(px(8), px(8));
                assert!(g.hand.is_none() && g.grid.blocked(8, 8));
            }
        }
    }

    #[test]
    fn armed_tower_still_builds_while_holding_piece() {
        let mut g = Game::new(3);
        g.grid.place(&dot(), 5, 5);
        g.buy_offer();
        g.toggle_pending_family(Family::Normal);
        g.click(px(5), px(5));
        assert!(g.grid.get(5, 5).unwrap().tower.is_some());
        assert!(g.hand.is_some());
    }

    #[test]
    fn creeps_use_the_previewed_entrances() {
        for seed in 1..30 {
            for wave in [0, 6] {
                let mut g = Game::new(seed);
                g.wave = wave;
                let shown: Vec<_> = g.entrances().iter().map(|e| SPAWNS[*e]).collect();
                g.next_wave();
                for _ in 0..40 {
                    g.spawn_creep(Kind::Normal, 1.0);
                }
                for c in g.creeps.iter().flatten() {
                    assert!(shown.contains(&(c.x as usize, c.y as usize)));
                }
            }
        }
    }

    #[test]
    fn route_reaches_flame_or_reports_sealed() {
        let mut g = Game::new(3);
        let route = path::route(&g.grid, &g.dist, SPAWNS[0]).unwrap();
        assert_eq!((route[0], *route.last().unwrap()), (SPAWNS[0], FLAME));
        for (x, y) in [(9, 10), (11, 10), (10, 9), (10, 11)] {
            g.grid.place(&dot(), x, y);
        }
        g.recompute();
        assert!(path::route(&g.grid, &g.dist, SPAWNS[0]).is_none());
    }

    #[test]
    fn returning_a_piece_refunds_without_a_free_reroll() {
        let mut g = Game::new(3);
        let (gold, first) = (g.gold, g.offer.cells.clone());
        g.buy_offer();
        let second = g.offer.cells.clone();
        g.toggle_pending_family(Family::Normal);
        g.escape();
        assert!(g.hand.is_some() && g.pending_family.is_none());
        g.escape();
        assert!(g.hand.is_none());
        assert_eq!((g.gold, &g.offer.cells), (gold, &first));
        g.buy_offer();
        assert_eq!(g.offer.cells, second);
    }

    #[test]
    fn tower_disarms_once_unaffordable() {
        let mut g = Game::new(3);
        g.grid.place(&dot(), 5, 5);
        g.grid.place(&dot(), 6, 5);
        let cost = tower_def(Family::Normal).cost;
        g.gold = 3 * cost - 1;
        g.toggle_pending_family(Family::Normal);
        g.click(px(5), px(5));
        g.update(0.05);
        assert!(g.pending_family.is_some(), "can still afford another");
        g.click(px(6), px(5));
        g.update(0.05);
        assert!(g.pending_family.is_none());
    }

    #[test]
    fn protected_marker_on_map_or_piece_protects() {
        let mut g = Game::new(3);
        for x in 5..8 {
            g.grid.get_mut(x, 5).unwrap().boost = None;
        }
        g.grid.get_mut(6, 5).unwrap().boost = Some(Boost::Protected);
        let marked = Piece { cells: vec![(0, 0)], boosts: vec![Some(Boost::Protected)] };
        let on_piece = g.grid.place(&marked, 5, 5);
        let on_map = g.grid.place(&dot(), 6, 5);
        let plain = g.grid.place(&dot(), 7, 5);
        assert!(g.grid.pieces[on_piece].protected);
        assert!(g.grid.pieces[on_map].protected);
        assert!(!g.grid.pieces[plain].protected);
    }

    #[test]
    fn boosts_at_lists_map_and_piece_markers() {
        let mut g = Game::new(3);
        g.grid.get_mut(5, 5).unwrap().boost = Some(Boost::Range);
        assert_eq!(g.boosts_at(5, 5), vec![Boost::Range]);
        let p = Piece { cells: vec![(0, 0)], boosts: vec![Some(Boost::Damage)] };
        g.grid.place(&p, 5, 5);
        assert_eq!(g.boosts_at(5, 5), vec![Boost::Range, Boost::Damage]);
    }

    fn wait(g: &mut Game, secs: f32) {
        for _ in 0..(secs / 0.05).ceil() as u32 {
            g.update(0.05);
        }
    }

    #[test]
    fn bomb_removes_one_cell_and_its_tower_after_the_fuse() {
        let mut g = Game::new(3);
        g.gold = 500;
        let bar = Piece {
            cells: vec![(0, 0), (1, 0), (2, 0)],
            boosts: vec![Some(Boost::Protected), None, Some(Boost::Damage)],
        };
        for x in 5..8 {
            g.grid.get_mut(x, 5).unwrap().boost = None;
        }
        let id = g.grid.place(&bar, 5, 5);
        g.buy_tower(Family::Normal, 5, 5);
        g.buy_tower(Family::Normal, 7, 5);
        g.click(px(5), px(5));
        assert!(g.selected_tower.is_some());
        let gold = g.gold;
        g.toggle_pending_bomb();
        g.click(px(5), px(5));
        assert_eq!(g.gold, gold - BOMB_COST);
        assert!(!g.pending_bomb);
        g.click(px(5), px(5)); // selects the doomed tower
        wait(&mut g, BOMB_FUSE - 0.5);
        assert!(g.grid.blocked(5, 5), "fuse still burning");
        wait(&mut g, 1.0);
        assert!(!g.grid.blocked(5, 5));
        assert!(g.selected_tower.is_none());
        assert_eq!(g.towers.iter().flatten().count(), 1);
        // The rest of the piece still works, minus the lost protection.
        assert!(g.grid.blocked(6, 5) && g.grid.blocked(7, 5));
        assert_eq!(g.boosts_at(7, 5), vec![Boost::Damage]);
        assert!(!g.grid.pieces[id].protected);
        assert_eq!(g.grid.pieces[id].max_hp, 6.0);
    }

    #[test]
    fn bomb_needs_a_piece_and_enough_gold() {
        let mut g = Game::new(3);
        let gold = g.gold;
        g.place_bomb(5, 5);
        assert!(g.bombs.is_empty() && g.gold == gold);
        g.grid.place(&dot(), 5, 5);
        g.toggle_pending_bomb();
        g.gold = BOMB_COST - 1;
        g.update(0.05);
        assert!(!g.pending_bomb);
    }

    #[test]
    fn bomb_mode_excludes_others_and_does_not_block_a_held_piece() {
        let mut g = Game::new(3);
        g.toggle_pending_bomb();
        g.toggle_pending_family(Family::Normal);
        assert!(!g.pending_bomb);
        g.toggle_pending_bomb();
        assert!(g.pending_family.is_none());
        g.start_card(Card::Haste);
        assert!(!g.pending_bomb);
        g.offer = dot();
        g.buy_offer();
        g.toggle_pending_bomb();
        g.click(px(8), px(8));
        assert!(g.hand.is_none() && g.grid.blocked(8, 8));
    }

    #[test]
    fn bombing_and_blocking_reroutes_creeps() {
        let mut g = Game::new(3);
        // Wall across the board with a single gap at x = 0.
        for x in 1..crate::grid::GRID_W {
            g.grid.place(&dot(), x, 5);
        }
        g.recompute();
        let c = add_creep(&mut g, 1.0e6);
        {
            let c = g.creeps[c].as_mut().unwrap();
            (c.x, c.y) = (3.5, 3.5);
        }
        wait(&mut g, 1.0);
        assert!(g.creeps[c].as_ref().unwrap().x < 3.0, "heads for the gap");
        g.gold = 500;
        g.place_bomb(10, 5);
        g.offer = dot();
        g.buy_offer();
        // Close the old gap just before the new one opens.
        g.place_hand(0, 5);
        wait(&mut g, BOMB_FUSE + 3.0);
        assert!(g.creeps[c].as_ref().unwrap().x > 3.0, "turns back to the new gap");
    }

    #[test]
    fn pieces_cannot_land_on_creeps() {
        let mut g = Game::new(3);
        add_creep(&mut g, 20.0);
        g.offer = dot();
        g.buy_offer();
        g.hover(px(3), px(3));
        assert!(!g.ghost_valid());
        g.place_hand(3, 3);
        assert!(g.hand.is_some());
        g.place_hand(5, 5);
        assert!(g.hand.is_none());
    }

    #[test]
    fn hollow_x_turns_up_rarely_and_places() {
        let mut rng = Rng::new(77);
        let x = vec![(0, 0), (0, 2), (2, 0), (2, 2)];
        let mut found = Vec::new();
        for _ in 0..4000 {
            let mut p = crate::grid::random_piece(&mut rng);
            assert!(p.cells.iter().all(|c| (0..4).contains(&c.0) && (0..4).contains(&c.1)));
            p.cells.sort();
            if p.cells == x {
                found.push(p);
            }
        }
        assert!((20..120).contains(&found.len()), "{}", found.len());
        let mut g = Game::new(3);
        g.grid.place(&found[0], 5, 5);
        assert!(g.grid.blocked(5, 5) && g.grid.blocked(7, 7) && !g.grid.blocked(6, 6));
    }
}
