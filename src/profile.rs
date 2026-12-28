//! Progress kept between games: player level unlocks towers and high tiers,
//! and using a family unlocks its upgrades one by one.

use crate::tower::{Family, Path, ALL_FAMILIES};
use crate::upgrades::{upgrade, TIERS};

/// Mastery needed per path and tier. Staggered so they open one at a time.
const MASTERY: [[u32; TIERS]; 2] = [[30, 150, 600, 1500], [80, 300, 1000, 2100]];
/// Player level needed per tier.
const TIER_LEVEL: [u32; TIERS] = [1, 1, 4, 7];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lock {
    Mastery { have: u32, need: u32 },
    Level(u32),
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Profile {
    pub xp: u32,
    pub mastery: [u32; 7],
}

/// Total xp at which `level` starts.
pub fn xp_for_level(level: u32) -> u32 {
    50 * level * (level - 1)
}

pub fn unlock_level(family: Family) -> u32 {
    match family {
        Family::Normal | Family::Ice => 1,
        Family::Fragile => 2,
        Family::Fire => 3,
        Family::Electric => 4,
        Family::Poison => 5,
        Family::Arcane => 6,
    }
}

impl Profile {
    /// Everything unlocked.
    #[cfg(test)]
    pub fn maxed() -> Self {
        Profile { xp: 1_000_000, mastery: [1_000_000; 7] }
    }

    pub fn level(&self) -> u32 {
        let mut l = 1;
        while self.xp >= xp_for_level(l + 1) {
            l += 1;
        }
        l
    }

    pub fn has_tower(&self, family: Family) -> bool {
        self.level() >= unlock_level(family)
    }

    /// What still blocks an upgrade tier (1-based), if anything.
    pub fn lock(&self, family: Family, path: Path, tier: u8) -> Option<Lock> {
        let t = tier as usize - 1;
        let have = self.mastery[family as usize];
        let need = MASTERY[path as usize][t];
        if !self.has_tower(family) {
            Some(Lock::Level(unlock_level(family)))
        } else if self.level() < TIER_LEVEL[t] {
            Some(Lock::Level(TIER_LEVEL[t]))
        } else if have < need {
            Some(Lock::Mastery { have, need })
        } else {
            None
        }
    }

    /// Adds player xp, plus mastery for every family set in `families`.
    /// Returns the names of anything newly unlocked.
    pub fn gain(&mut self, xp: u32, families: u8) -> Vec<String> {
        let old = self.clone();
        self.xp += xp;
        for f in ALL_FAMILIES {
            if families & (1 << f as u8) != 0 {
                self.mastery[f as usize] += xp;
            }
        }
        let mut news = Vec::new();
        if self.level() > old.level() {
            news.push(format!("Level {}!", self.level()));
        }
        for f in ALL_FAMILIES {
            if self.has_tower(f) && !old.has_tower(f) {
                news.push(format!("New tower: {}", f.name()));
            }
            for path in [Path::Red, Path::Blue] {
                for tier in 1..=TIERS as u8 {
                    if old.lock(f, path, tier).is_some() && self.lock(f, path, tier).is_none() {
                        news.push(format!("{} upgrade: {}", f.name(), upgrade(f, path, tier).name));
                    }
                }
            }
        }
        news
    }

    pub fn to_save(&self) -> String {
        let m: Vec<String> = self.mastery.iter().map(|v| v.to_string()).collect();
        format!("1;{};{}", self.xp, m.join(","))
    }

    /// `None` for anything that isn't a complete save.
    pub fn from_save(s: &str) -> Option<Self> {
        let mut parts = s.split(';');
        if parts.next()? != "1" {
            return None;
        }
        let xp = parts.next()?.parse().ok()?;
        let m: Vec<u32> = parts.next()?.split(',').map(|v| v.parse().ok()).collect::<Option<_>>()?;
        Some(Profile { xp, mastery: m.try_into().ok()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_player_has_two_towers_and_no_upgrades() {
        let p = Profile::default();
        let have: Vec<_> = ALL_FAMILIES.into_iter().filter(|f| p.has_tower(*f)).collect();
        assert_eq!(have, [Family::Normal, Family::Ice]);
        for path in [Path::Red, Path::Blue] {
            assert!(p.lock(Family::Normal, path, 1).is_some());
        }
    }

    #[test]
    fn upgrades_of_a_used_tower_unlock_one_at_a_time() {
        let mut p = Profile { xp: xp_for_level(10), mastery: [0; 7] };
        let mut unlocked = 0;
        for _ in 0..4000 {
            let news = p.gain(1, 1 << Family::Fire as u8);
            let ups = news.iter().filter(|n| n.contains("upgrade")).count();
            assert!(ups <= 1, "{news:?}");
            unlocked += ups;
        }
        assert_eq!(unlocked, 8);
        assert!(p.lock(Family::Ice, Path::Red, 1).is_some(), "unused towers stay locked");
    }

    #[test]
    fn high_tiers_also_need_player_level() {
        let mut p = Profile { xp: 0, mastery: [100_000; 7] };
        assert_eq!(p.lock(Family::Normal, Path::Red, 2), None);
        assert_eq!(p.lock(Family::Normal, Path::Red, 3), Some(Lock::Level(4)));
        p.xp = xp_for_level(4);
        assert_eq!(p.lock(Family::Normal, Path::Red, 3), None);
        assert_eq!(p.lock(Family::Normal, Path::Red, 4), Some(Lock::Level(7)));
    }

    #[test]
    fn save_round_trips_and_rejects_junk() {
        let p = Profile { xp: 345, mastery: [1, 2, 3, 4, 5, 6, 7] };
        assert_eq!(Profile::from_save(&p.to_save()), Some(p));
        for bad in ["", "1", "1;5", "1;5;1,2", "2;5;1,2,3,4,5,6,7", "1;x;1,2,3,4,5,6,7"] {
            assert_eq!(Profile::from_save(bad), None, "{bad}");
        }
    }
}
