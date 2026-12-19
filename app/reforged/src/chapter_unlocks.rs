//! Chapter select unlocks by difficulty.
//!
//! Reaching a chapter in play unlocks it for the difficulty being played
//! and every easier one: reach chapter 5 on Hard and it can be replayed on
//! Story, Easy, Normal or Hard, but not on Extreme or harder. The record
//! is `unlocks.ini` beside the chapter checkpoints
//! (`<snapshots>/chapters/unlocks.ini`, `chapterNN = <level>`), the
//! hardest level each chapter was reached on.
//!
//! Checkpoints kept before this record existed have no entry: they replay
//! only "as saved" (the difficulty inside the checkpoint) until the
//! chapter is reached again.

use std::path::{Path, PathBuf};

use sor_machine::difficulty::{Bytes, Level, Tuning};

/// How hard a level is, for unlocks (higher = harder). Custom counts as
/// the game level it is built on.
pub fn rank(level: Level, custom: &Tuning) -> u8 {
    match level {
        Level::Story => 0,
        Level::Easy => 1,
        Level::Normal => 2,
        Level::Hard => 3,
        Level::Extreme => 4,
        Level::Nightmare => 5,
        Level::Insane => 6,
        Level::ShadowOfRome => 7,
        Level::Custom => match custom.base {
            sor_machine::difficulty::EASY => 1,
            sor_machine::difficulty::HARD => 3,
            sor_machine::difficulty::EXTREME => 4,
            _ => 2,
        },
    }
}

/// The levels a chapter can be replayed on, easiest first (Custom is
/// never offered: it changes whenever its sliders do).
pub const REPLAY_ORDER: [Level; 8] = [
    Level::Story,
    Level::Easy,
    Level::Normal,
    Level::Hard,
    Level::Extreme,
    Level::Nightmare,
    Level::Insane,
    Level::ShadowOfRome,
];

/// Levels open for a chapter reached at `best` (None: no record, only the
/// checkpoint's own difficulty, shown as `None` in the list).
pub fn allowed(best: Option<u8>) -> Vec<Option<Level>> {
    match best {
        None => vec![None],
        Some(r) => REPLAY_ORDER
            .into_iter()
            .filter(|&l| rank(l, &Tuning::default()) <= r)
            .map(Some)
            .collect(),
    }
}

/// A replay choice's name.
pub fn level_label(l: Option<Level>) -> &'static str {
    l.map_or("As saved", |l| l.name())
}

/// One chapter in the select: number (0-based), label, the levels it is
/// open on (easiest first).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub chapter: u8,
    pub label: String,
    pub levels: Vec<Option<Level>>,
}

/// The record: hardest rank each chapter was reached on.
#[derive(Debug, Clone, PartialEq)]
pub struct Unlocks {
    best: [Option<u8>; 64],
}

impl Default for Unlocks {
    fn default() -> Unlocks {
        Unlocks { best: [None; 64] }
    }
}

impl Unlocks {
    pub fn file(dir: &Path) -> PathBuf {
        dir.join("unlocks.ini")
    }

    pub fn load(dir: &Path) -> Unlocks {
        std::fs::read_to_string(Self::file(dir)).map(|t| Unlocks::parse(&t)).unwrap_or_default()
    }

    pub fn parse(text: &str) -> Unlocks {
        let mut u = Unlocks::default();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else { continue };
            let Some(n) = k.trim().strip_prefix("chapter").and_then(|n| n.parse::<usize>().ok()) else { continue };
            // Chapter numbers in the file count from 1, as on screen.
            let Some(slot) = n.checked_sub(1).and_then(|i| u.best.get_mut(i)) else { continue };
            if let Some(l) = Level::parse(v.trim()) {
                *slot = Some(rank(l, &Tuning::default()));
            }
        }
        u
    }

    pub fn to_ini(&self) -> String {
        let mut s = String::from(
            "# Chapter select unlocks: the hardest difficulty each chapter was reached on.\n\
             # A chapter replays on that difficulty and every easier one. Delete to lock them again.\n",
        );
        for (i, b) in self.best.iter().enumerate() {
            if let Some(r) = b {
                let name = REPLAY_ORDER.iter().find(|&&l| rank(l, &Tuning::default()) == *r).map_or("Normal", |l| l.name());
                s.push_str(&format!("chapter{:02} = {}\n", i + 1, name));
            }
        }
        s
    }

    pub fn best(&self, chapter: u8) -> Option<u8> {
        self.best.get(chapter as usize).copied().flatten()
    }

    /// Notes `chapter` reached at rank `r`; true when that opened more.
    pub fn reach(&mut self, chapter: u8, r: u8) -> bool {
        let Some(slot) = self.best.get_mut(chapter as usize) else { return false };
        if slot.is_some_and(|b| b >= r) {
            return false;
        }
        *slot = Some(r);
        true
    }

    pub fn save(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        if let Err(e) = std::fs::write(Self::file(dir), self.to_ini()) {
            eprintln!("reforged: chapter unlocks: {e}");
        }
    }

    /// The select's entries for the chapters that have a checkpoint.
    pub fn entries(&self, chapters: &[(u8, String)]) -> Vec<Entry> {
        chapters
            .iter()
            .map(|(c, label)| Entry { chapter: *c, label: label.clone(), levels: allowed(self.best(*c)) })
            .collect()
    }
}

/// Puts `level` in the game that was just loaded: the game's own byte and
/// the PC level block, as the difficulty select would have. Enemies
/// already standing keep what they were made with; everything made from
/// here on (and the PC level's hooks) follows the new level.
pub fn set_level(m: &mut (impl Bytes + ?Sized), level: Level, custom: &Tuning) {
    use sor_machine::difficulty::{write_active, Active, GAME_LEVEL};
    match level.tuning(custom) {
        Some(t) => {
            m.wr8(GAME_LEVEL, t.base);
            write_active(m, Some(Active { level, tuning: t }));
        }
        None => {
            m.wr8(GAME_LEVEL, level.original().unwrap_or(sor_machine::difficulty::NORMAL));
            write_active(m, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_opens_hard_and_easier_only() {
        let r = rank(Level::Hard, &Tuning::default());
        let v = allowed(Some(r));
        assert_eq!(v, vec![Some(Level::Story), Some(Level::Easy), Some(Level::Normal), Some(Level::Hard)]);
        assert!(!v.contains(&Some(Level::Extreme)));
        assert_eq!(allowed(Some(rank(Level::Story, &Tuning::default()))), vec![Some(Level::Story)]);
        assert_eq!(allowed(None), vec![None]);
        assert_eq!(allowed(Some(7)).len(), 8);
    }

    #[test]
    fn reach_keeps_the_hardest_and_round_trips() {
        let mut u = Unlocks::default();
        assert!(u.reach(4, rank(Level::Hard, &Tuning::default())));
        assert!(!u.reach(4, rank(Level::Easy, &Tuning::default())), "an easier run does not lower it");
        assert!(u.reach(4, rank(Level::Insane, &Tuning::default())));
        assert!(u.reach(0, rank(Level::Story, &Tuning::default())));
        let back = Unlocks::parse(&u.to_ini());
        assert_eq!(back, u);
        assert!(u.to_ini().contains("chapter05 = Insane"));
        assert_eq!(back.best(4), Some(6));
        assert_eq!(back.best(3), None);
    }

    #[test]
    fn custom_counts_as_its_base() {
        let mut t = Tuning::default();
        t.base = sor_machine::difficulty::HARD;
        assert_eq!(rank(Level::Custom, &t), rank(Level::Hard, &t));
    }

    struct Ram(Vec<u8>);
    impl Bytes for Ram {
        fn rd8(&mut self, a: u32) -> u8 {
            self.0[a as usize]
        }
        fn wr8(&mut self, a: u32, v: u8) {
            self.0[a as usize] = v
        }
    }

    #[test]
    fn set_level_writes_what_the_select_would() {
        use sor_machine::difficulty::{current, BLOCK, GAME_LEVEL, HARD};
        let mut m = Ram(vec![0; (BLOCK + 64) as usize]);
        set_level(&mut m, Level::Nightmare, &Tuning::default());
        assert_eq!(current(&mut m), Some(Level::Nightmare));
        assert_eq!(m.0[GAME_LEVEL as usize], HARD);
        set_level(&mut m, Level::Easy, &Tuning::default());
        assert_eq!(current(&mut m), Some(Level::Easy));
        assert!((0..32).all(|i| m.0[(BLOCK + i) as usize] == 0), "an original level leaves no block");
    }
}
