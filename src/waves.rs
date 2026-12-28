use crate::creep::Kind;

pub const WIN_WAVE: u32 = 20;

pub struct Spawn {
    pub kind: Kind,
    pub delay: f32,
}

pub fn wave_hp_mult(wave: u32) -> f32 {
    1.0 + 0.18 * (wave as f32 - 1.0)
}

pub fn composition(wave: u32) -> Vec<Spawn> {
    let mut out = Vec::new();
    let mut t = 0.0;
    let mut push = |out: &mut Vec<Spawn>, kind: Kind, n: u32, t: &mut f32| {
        for _ in 0..n {
            out.push(Spawn { kind, delay: *t });
            *t += 0.8;
        }
    };
    match wave {
        1 => push(&mut out, Kind::Normal, 8, &mut t),
        2 => push(&mut out, Kind::Normal, 12, &mut t),
        3 => {
            push(&mut out, Kind::Normal, 8, &mut t);
            push(&mut out, Kind::Fire, 6, &mut t);
        }
        4 => {
            push(&mut out, Kind::Ice, 8, &mut t);
            push(&mut out, Kind::Electric, 6, &mut t);
        }
        5 => {
            push(&mut out, Kind::Normal, 6, &mut t);
            out.push(Spawn { kind: Kind::Boss, delay: t + 1.0 });
            t += 1.0;
            push(&mut out, Kind::Poison, 4, &mut t);
        }
        n => {
            let pool: &[Kind] = if n % 2 == 0 {
                &[Kind::Normal, Kind::Fire, Kind::Ice]
            } else {
                &[Kind::Electric, Kind::Poison, Kind::Arcane]
            };
            let count = 8 + 2 * n.min(12);
            for i in 0..count {
                let kind = pool[(i as usize) % pool.len()];
                out.push(Spawn { kind, delay: t });
                t += 0.7;
            }
            if n % 5 == 0 {
                out.push(Spawn { kind: Kind::Boss, delay: t + 1.5 });
            }
            if n >= 7 {
                out.push(Spawn { kind: Kind::Armored, delay: t * 0.5 });
                out.push(Spawn { kind: Kind::Armored, delay: t * 0.5 + 2.0 });
            }
        }
    }
    out
}

/// How many of each creep kind a wave holds, in order of first appearance.
pub fn summary(wave: u32) -> Vec<(Kind, u32)> {
    let mut out: Vec<(Kind, u32)> = Vec::new();
    for s in composition(wave) {
        match out.iter_mut().find(|(k, _)| *k == s.kind) {
            Some((_, n)) => *n += 1,
            None => out.push((s.kind, 1)),
        }
    }
    out
}
