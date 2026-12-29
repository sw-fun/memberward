//! What makes a sound, and how often. Playing it is up to `audio`.

use crate::tower::Family;

/// Something that happened in the game and can be heard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    PiecePlace,
    PieceTurn,
    TowerBuild,
    TowerUpgrade,
    TowerSell,
    /// Not enough gold, or no room.
    Refused,
    WaveStart,
    WaveClear,
    BoardTurn,
    BardHurt,
    BardClimb,
    BardStep,
    Shot(Family),
    PestDie,
    BombFuse,
    BombBlast,
    Crescendo,
}

pub struct Spec {
    /// The file, in `sound/fx`, without its ending.
    pub file: &'static str,
    pub volume: f32,
    /// Shortest time between two plays, in seconds.
    pub gap: f64,
}

pub const COUNT: usize = 23;

/// Every sound, by `Sound::index`.
pub const SPECS: [Spec; COUNT] = [
    spec("piece-place", 0.8, 0.0),
    spec("piece-turn", 0.5, 0.0),
    spec("tower-build", 0.8, 0.0),
    spec("tower-upgrade", 0.7, 0.0),
    spec("tower-sell", 0.6, 0.0),
    spec("refused", 0.5, 0.3),
    spec("wave-start", 0.7, 0.0),
    spec("wave-clear", 0.7, 0.0),
    spec("board-turn", 0.6, 0.0),
    spec("bard-hurt", 0.9, 0.6),
    spec("bard-climb", 0.8, 0.4),
    spec("bard-step", 0.5, 0.4),
    spec("shot-white", 0.25, 0.12),
    spec("shot-blue", 0.25, 0.12),
    spec("shot-red", 0.25, 0.12),
    spec("shot-yellow", 0.25, 0.12),
    spec("shot-orange", 0.25, 0.12),
    spec("shot-purple", 0.25, 0.12),
    spec("shot-black", 0.3, 0.12),
    spec("pest-die", 0.35, 0.08),
    spec("bomb-fuse", 0.5, 0.0),
    spec("bomb-blast", 0.9, 0.0),
    spec("crescendo", 0.7, 0.3),
];

const fn spec(file: &'static str, volume: f32, gap: f64) -> Spec {
    Spec { file, volume, gap }
}

impl Sound {
    pub fn index(self) -> usize {
        use Sound::*;
        match self {
            PiecePlace => 0,
            PieceTurn => 1,
            TowerBuild => 2,
            TowerUpgrade => 3,
            TowerSell => 4,
            Refused => 5,
            WaveStart => 6,
            WaveClear => 7,
            BoardTurn => 8,
            BardHurt => 9,
            BardClimb => 10,
            BardStep => 11,
            Shot(f) => 12 + f as usize,
            PestDie => 19,
            BombFuse => 20,
            BombBlast => 21,
            Crescendo => 22,
        }
    }

    /// Heard often enough that missing one doesn't matter.
    fn common(self) -> bool {
        matches!(self, Sound::Shot(_) | Sound::PestDie)
    }
}

/// Most sounds at once. Common ones leave some of these to the others.
const VOICES: usize = 8;
const COMMON_VOICES: usize = 5;

/// Keeps a busy wave bearable: decides which sounds are heard.
pub struct Mixer {
    last: [f64; COUNT],
    ends: Vec<f64>,
}

impl Default for Mixer {
    fn default() -> Self {
        Mixer { last: [f64::NEG_INFINITY; COUNT], ends: Vec::new() }
    }
}

impl Mixer {
    /// Whether to play a sound of this length now, in real seconds.
    pub fn admit(&mut self, sound: Sound, now: f64, secs: f64) -> bool {
        self.ends.retain(|&e| e > now);
        let i = sound.index();
        let room = if sound.common() { COMMON_VOICES } else { VOICES };
        // Two of the same in one frame are one sound, only louder.
        if now - self.last[i] < SPECS[i].gap.max(0.02) || self.ends.len() >= room {
            return false;
        }
        self.last[i] = now;
        self.ends.push(now + secs);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tower::ALL_FAMILIES;

    #[test]
    fn every_sound_has_its_own_file() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sound/fx");
        for (i, s) in SPECS.iter().enumerate() {
            let size = std::fs::metadata(dir.join(format!("{}.mp3", s.file))).map(|m| m.len()).unwrap_or(0);
            assert!(size > 500, "{} is missing or empty", s.file);
            assert!(SPECS[..i].iter().all(|o| o.file != s.file));
        }
        for f in ALL_FAMILIES {
            let file = SPECS[Sound::Shot(f).index()].file;
            assert_eq!(file, format!("shot-{}", f.name().to_lowercase()));
        }
        assert_eq!(SPECS[Sound::PestDie.index()].file, "pest-die");
        assert_eq!(SPECS[Sound::BombBlast.index()].file, "bomb-blast");
        assert_eq!(SPECS[Sound::Crescendo.index()].file, "crescendo");
    }

    #[test]
    fn a_busy_wave_stays_within_limits_and_leaves_room_for_news() {
        let mut m = Mixer::default();
        let (mut shots, mut most) = (0, 0);
        // Every tower type firing in every frame, for two seconds.
        for frame in 0..120 {
            let now = frame as f64 / 60.0;
            for f in ALL_FAMILIES {
                shots += m.admit(Sound::Shot(f), now, 0.3) as u32;
            }
            most = most.max(m.ends.len());
        }
        assert!(most <= COMMON_VOICES && shots <= 40, "{shots} shots, {most} at once");
        assert!(m.admit(Sound::BardHurt, 2.0, 0.5), "drowned out");
        assert!(!m.admit(Sound::BardHurt, 2.3, 0.5), "too soon");
        assert!(m.admit(Sound::BardHurt, 2.7, 0.5));
    }
}
