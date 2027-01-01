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
    /// A ship on its way from the wormhole to where it drops its pests.
    PortalFly,
}

pub struct Spec {
    /// The file, in `sound/fx`, without its ending.
    pub file: &'static str,
    pub volume: f32,
    /// Shortest time between two plays, in seconds.
    pub gap: f64,
}

pub const COUNT: usize = 24;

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
    spec("portal-fly", 0.6, 0.0),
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
            PortalFly => 23,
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

/// Music that loops until the moment changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Track {
    Title,
    Intro,
    Lessons,
    Build,
    /// A wave in the first half of the game.
    Wave,
    /// A later wave, going well or badly.
    Winning,
    Losing,
    Won,
    Lost,
    /// A wave with a queen in it.
    Boss,
    /// The last wave, or a queen while the Bard is nearly spent.
    LastStand,
}

/// A few seconds of music that lead from one track to the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sting {
    Flourish,
    Fanfare,
    Interlude,
    Warning,
    /// The whole triumphant ending, once. Over a minute long.
    Triumph,
    /// A queen comes.
    Arrival,
}

/// A file in `sound/music`, without its ending, and its length in seconds.
/// From `scripts/make-music.py`.
pub type Clip = (&'static str, f64);

/// Greensleeves as it is, darker over a drone, lopsided in seven, and as jazz in five.
pub const GREENSLEEVES: Clip = ("menu-greensleeves", 45.7143);
pub const GREENSLEEVES_IN_SHADOW: Clip = ("menu-greensleeves-aeolian", 60.0000);
pub const GREENSLEEVES_IN_SEVEN: Clip = ("play-greensleeves-seven", 38.1818);
pub const GREENSLEEVES_IN_FIVE: Clip = ("play-greensleeves-five", 90.0000);

/// The title screen's music: put another of the four here.
pub const TITLE_MUSIC: Clip = GREENSLEEVES;

/// By `Track as usize`. A loop's file starts and ends with `LOOP_PAD` seconds
/// more of itself, so that looping never touches the ends of the file.
pub const TRACKS: [Clip; 11] = [
    TITLE_MUSIC,
    ("menu-pavan", 53.3333),
    ("play-almain", 68.5714),
    ("play-ground", 38.4000),
    ("play-galliard", 40.0000),
    ("play-jig", 30.9677),
    ("doom-march", 45.7143),
    ("ending-triumph-loop", 71.1111),
    // Bells and nothing else.
    ("defeat-bells-loop", 32.0000),
    ("boss-battle", 41.7391),
    ("boss-volta", 28.2353),
];

/// By `Sting as usize`.
pub const STINGS: [Clip; 6] = [
    ("sting-flourish", 3.4182),
    ("sting-fanfare", 5.4095),
    ("sting-interlude", 8.3158),
    ("sting-warning", 3.9000),
    ("ending-triumph", 69.6667),
    ("sting-boss-arrival", 7.4174),
];

pub const LOOP_PAD: f64 = 0.5;

/// Waves from here on count as late.
pub const LATE_WAVE: u32 = 11;
/// In a late wave, the Bard at this health or less is losing.
pub const LOSING_HEALTH: i32 = 10;

/// What the music has to go by.
#[derive(Clone, Copy, Default)]
pub struct Scene {
    /// Past the title screen.
    pub started: bool,
    /// The story is being told.
    pub story: bool,
    pub lessons: bool,
    /// A wave is running.
    pub fighting: bool,
    pub wave: u32,
    /// This wave brings a queen.
    pub boss: bool,
    /// It is the last one.
    pub last: bool,
    pub health: i32,
    /// Won or lost, once the game is over.
    pub over: Option<bool>,
}

pub fn track(s: &Scene) -> Track {
    match s.over {
        _ if s.story => Track::Intro,
        _ if !s.started => Track::Title,
        Some(true) => Track::Won,
        Some(false) => Track::Lost,
        None if s.lessons => Track::Lessons,
        None if !s.fighting => Track::Build,
        None if s.last || s.boss && s.health <= LOSING_HEALTH => Track::LastStand,
        None if s.boss => Track::Boss,
        None if s.wave < LATE_WAVE => Track::Wave,
        None if s.health <= LOSING_HEALTH => Track::Losing,
        None => Track::Winning,
    }
}

/// What to play between two tracks, if anything. After silence there is none.
pub fn bridge(from: Option<Track>, to: Track) -> Option<Sting> {
    use Track::*;
    let from = from?;
    let fight = |t| matches!(t, Wave | Winning | Losing | Boss | LastStand);
    Some(match to {
        _ if TRACKS[from as usize].0 == TRACKS[to as usize].0 => return None,
        Won => Sting::Triumph,
        // The music dies away into the bells.
        Lost => return None,
        Losing => Sting::Warning,
        LastStand if fight(from) => Sting::Warning,
        Boss if fight(from) => return None,
        Boss | LastStand => Sting::Arrival,
        // It got better: no fuss.
        Winning if fight(from) => return None,
        Wave | Winning => Sting::Fanfare,
        Build if fight(from) => Sting::Interlude,
        _ => Sting::Flourish,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tower::ALL_FAMILIES;

    #[test]
    fn every_moment_has_its_music_and_a_way_into_it() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sound/music");
        let choices = [GREENSLEEVES, GREENSLEEVES_IN_SHADOW, GREENSLEEVES_IN_SEVEN, GREENSLEEVES_IN_FIVE];
        assert!(choices.contains(&TITLE_MUSIC));
        for (file, secs) in TRACKS.iter().chain(&STINGS).chain(&choices) {
            let size = std::fs::metadata(dir.join(format!("{file}.mp3"))).map(|m| m.len()).unwrap_or(0);
            // 64 kb/s: a file much shorter than its length is the wrong one.
            assert!(size as f64 > secs * 7000.0, "{file} is missing or too short");
        }
        let game = Scene { started: true, health: 20, ..Scene::default() };
        let at = |wave, health, fighting| track(&Scene { wave, health, fighting, ..game });
        assert_eq!(track(&Scene::default()), Track::Title);
        assert_eq!(track(&Scene { story: true, ..Scene::default() }), Track::Intro);
        assert_eq!(track(&Scene { story: true, ..game }), Track::Intro);
        assert_eq!(track(&Scene { lessons: true, fighting: true, wave: 1, ..game }), Track::Lessons);
        assert_eq!([at(3, 20, false), at(15, 3, false)], [Track::Build; 2]);
        assert_eq!([at(1, 20, true), at(10, 2, true)], [Track::Wave; 2]);
        assert_eq!([at(11, 11, true), at(20, 40, true)], [Track::Winning; 2]);
        assert_eq!([at(11, 10, true), at(20, 1, true)], [Track::Losing; 2]);
        let queen = |wave, health, last| track(&Scene { wave, health, last, boss: true, fighting: true, ..game });
        assert_eq!([queen(5, 20, false), queen(15, 11, false)], [Track::Boss; 2]);
        assert_eq!([queen(5, 10, false), queen(20, 40, true)], [Track::LastStand; 2]);
        assert_eq!(track(&Scene { wave: 5, boss: true, ..game }), Track::Build, "not before it starts");
        assert_eq!(track(&Scene { over: Some(true), wave: 20, last: true, boss: true, ..game }), Track::Won);
        assert_eq!(track(&Scene { over: Some(true), wave: 20, ..game }), Track::Won);
        assert_eq!(track(&Scene { over: Some(false), wave: 7, fighting: true, ..game }), Track::Lost);

        use Track::*;
        assert_eq!(bridge(None, Build), None);
        assert_eq!(bridge(Some(Title), Intro), Some(Sting::Flourish));
        assert_eq!(bridge(Some(Title), Build), Some(Sting::Flourish));
        assert_eq!(bridge(Some(Build), Wave), Some(Sting::Fanfare));
        assert_eq!(bridge(Some(Wave), Build), Some(Sting::Interlude));
        assert_eq!(bridge(Some(Winning), Losing), Some(Sting::Warning));
        assert_eq!(bridge(Some(Losing), Winning), None);
        assert_eq!(bridge(Some(Losing), Lost), None);
        assert_eq!(bridge(Some(Winning), Won), Some(Sting::Triumph));
        assert_eq!(bridge(Some(Lost), Build), Some(Sting::Flourish));
        assert_eq!(bridge(Some(Build), Boss), Some(Sting::Arrival));
        assert_eq!(bridge(Some(Build), LastStand), Some(Sting::Arrival));
        assert_eq!(bridge(Some(Boss), LastStand), Some(Sting::Warning));
        assert_eq!(bridge(Some(LastStand), Boss), None);
        assert_eq!(bridge(Some(Boss), Build), Some(Sting::Interlude));
        assert_eq!(bridge(Some(LastStand), Won), Some(Sting::Triumph));
        assert_eq!(bridge(Some(Boss), Lost), None);
    }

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
