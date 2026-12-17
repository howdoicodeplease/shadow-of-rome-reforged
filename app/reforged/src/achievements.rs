//! Achievements and lifetime stats (F1 > Extras), kept on this PC in
//! `achievements.ini` beside `display.ini`. The counts come from
//! read-only hooks (`sor_machine::stats`) and the host (play time,
//! photos), so they never change the game. Shown as rows in the Extras
//! tab; a pop-up note when one is earned (Extras > Achievement pop-ups).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Lifetime totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub kills: u64,
    pub birds: u64,
    pub salvos: u64,
    pub damage_taken: u64,
    pub damage_dealt: u64,
    pub food: u64,
    pub missions: u64,
    pub hard_missions: u64,
    pub game_overs: u64,
    pub photos: u64,
    pub play_seconds: u64,
}

const KEYS: [&str; 11] = [
    "kills",
    "birds",
    "salvos",
    "damage_taken",
    "damage_dealt",
    "food",
    "missions",
    "hard_missions",
    "game_overs",
    "photos",
    "play_seconds",
];

impl Totals {
    fn get(&self, i: usize) -> u64 {
        [
            self.kills,
            self.birds,
            self.salvos,
            self.damage_taken,
            self.damage_dealt,
            self.food,
            self.missions,
            self.hard_missions,
            self.game_overs,
            self.photos,
            self.play_seconds,
        ][i]
    }
    fn set(&mut self, i: usize, v: u64) {
        let f = [
            &mut self.kills,
            &mut self.birds,
            &mut self.salvos,
            &mut self.damage_taken,
            &mut self.damage_dealt,
            &mut self.food,
            &mut self.missions,
            &mut self.hard_missions,
            &mut self.game_overs,
            &mut self.photos,
            &mut self.play_seconds,
        ];
        *f.into_iter().nth(i).expect("key") = v;
    }
}

/// Which total an achievement counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Kills,
    Birds,
    Salvos,
    Food,
    Missions,
    HardMissions,
    GameOvers,
    Photos,
    Hours,
}

impl Stat {
    fn value(self, t: &Totals) -> u64 {
        match self {
            Stat::Kills => t.kills,
            Stat::Birds => t.birds,
            Stat::Salvos => t.salvos,
            Stat::Food => t.food,
            Stat::Missions => t.missions,
            Stat::HardMissions => t.hard_missions,
            Stat::GameOvers => t.game_overs,
            Stat::Photos => t.photos,
            Stat::Hours => t.play_seconds / 3600,
        }
    }
}

pub struct Achievement {
    pub name: &'static str,
    pub what: &'static str,
    pub stat: Stat,
    pub goal: u64,
}

pub const ACHIEVEMENTS: &[Achievement] = &[
    Achievement { name: "First Blood", what: "Defeat your first enemy.", stat: Stat::Kills, goal: 1 },
    Achievement { name: "Gladiator", what: "Defeat 100 enemies.", stat: Stat::Kills, goal: 100 },
    Achievement { name: "Champion of the Colosseum", what: "Defeat 500 enemies.", stat: Stat::Kills, goal: 500 },
    Achievement { name: "Legend of Rome", what: "Defeat 2,000 enemies.", stat: Stat::Kills, goal: 2000 },
    Achievement { name: "Crowd Pleaser", what: "Earn 10,000 Salvos.", stat: Stat::Salvos, goal: 10_000 },
    Achievement { name: "Darling of the Mob", what: "Earn 100,000 Salvos.", stat: Stat::Salvos, goal: 100_000 },
    Achievement { name: "Augury", what: "Bring down 10 birds.", stat: Stat::Birds, goal: 10 },
    Achievement { name: "Feast", what: "Eat 25 pieces of food.", stat: Stat::Food, goal: 25 },
    Achievement { name: "Victor", what: "Finish a mission.", stat: Stat::Missions, goal: 1 },
    Achievement { name: "Veteran", what: "Finish 10 missions.", stat: Stat::Missions, goal: 10 },
    Achievement { name: "Campaigner", what: "Finish 40 missions.", stat: Stat::Missions, goal: 40 },
    Achievement { name: "Nightmare of Rome", what: "Finish a mission on Nightmare or harder.", stat: Stat::HardMissions, goal: 1 },
    Achievement { name: "Thumbs Down", what: "Fall in battle.", stat: Stat::GameOvers, goal: 1 },
    Achievement { name: "Painter of Battles", what: "Take a picture in photo mode.", stat: Stat::Photos, goal: 1 },
    Achievement { name: "Marathon", what: "Play for 10 hours.", stat: Stat::Hours, goal: 10 },
];

/// The lifetime stats shown under the achievements: label and value.
pub fn stat_rows(t: &Totals) -> Vec<(&'static str, String)> {
    let h = t.play_seconds / 3600;
    let m = t.play_seconds / 60 % 60;
    vec![
        ("Time played", format!("{h} h {m:02} min")),
        ("Enemies defeated", t.kills.to_string()),
        ("Salvos earned", t.salvos.to_string()),
        ("Damage taken", t.damage_taken.to_string()),
        ("Missions finished", t.missions.to_string()),
        ("Falls in battle", t.game_overs.to_string()),
        ("Food eaten", t.food.to_string()),
        ("Birds brought down", t.birds.to_string()),
        ("Photos taken", t.photos.to_string()),
    ]
}

pub fn earned(a: &Achievement, t: &Totals) -> bool {
    a.stat.value(t) >= a.goal
}

/// "Earned" or progress, for the menu.
pub fn progress(a: &Achievement, t: &Totals) -> String {
    let v = a.stat.value(t);
    if v >= a.goal {
        "Earned".into()
    } else {
        format!("{v} / {}", a.goal)
    }
}

/// Totals as the menu last saw them (the game updates this).
static SHOWN: Mutex<Totals> = Mutex::new(Totals {
    kills: 0,
    birds: 0,
    salvos: 0,
    damage_taken: 0,
    damage_dealt: 0,
    food: 0,
    missions: 0,
    hard_missions: 0,
    game_overs: 0,
    photos: 0,
    play_seconds: 0,
});

pub fn shown() -> Totals {
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The kept totals and where they live.
pub struct Book {
    pub totals: Totals,
    path: PathBuf,
    dirty: bool,
    /// Play time not yet a whole second.
    frac: f64,
}

impl Book {
    pub fn load(dir: &Path) -> Book {
        let path = dir.join("achievements.ini");
        let totals = std::fs::read_to_string(&path).map(|t| parse(&t)).unwrap_or_default();
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = totals;
        Book { totals, path, dirty: false, frac: 0.0 }
    }

    /// Adds counts; returns the achievements this earned.
    pub fn add(&mut self, f: impl FnOnce(&mut Totals)) -> Vec<&'static Achievement> {
        let before = self.totals;
        f(&mut self.totals);
        if self.totals == before {
            return Vec::new();
        }
        self.dirty = true;
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = self.totals;
        ACHIEVEMENTS.iter().filter(|a| !earned(a, &before) && earned(a, &self.totals)).collect()
    }

    /// Play time while the game runs.
    pub fn play(&mut self, secs: f64) -> Vec<&'static Achievement> {
        self.frac += secs;
        let whole = self.frac.floor();
        if whole < 1.0 {
            return Vec::new();
        }
        self.frac -= whole;
        self.add(|t| t.play_seconds += whole as u64)
    }

    /// Writes the file when something changed.
    pub fn save(&mut self) {
        if !self.dirty || self.path.as_os_str().is_empty() {
            return;
        }
        self.dirty = false;
        if let Err(e) = std::fs::write(&self.path, to_ini(&self.totals)) {
            eprintln!("reforged: {}: {e}", self.path.display());
        }
    }
}

pub fn parse(text: &str) -> Totals {
    let mut t = Totals::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        if let (Some(i), Ok(n)) = (KEYS.iter().position(|&x| x == k.trim()), v.trim().parse::<u64>()) {
            t.set(i, n);
        }
    }
    t
}

pub fn to_ini(t: &Totals) -> String {
    let mut s = String::from("# Shadow of Rome Reforged: lifetime stats (achievements are worked out from these)\n");
    for (i, k) in KEYS.iter().enumerate() {
        s.push_str(&format!("{k} = {}\n", t.get(i)));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_unlocks() {
        let mut b = Book { totals: Totals::default(), path: PathBuf::new(), dirty: false, frac: 0.0 };
        let got = b.add(|t| t.kills += 1);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "First Blood");
        assert!(b.add(|t| t.kills += 1).is_empty());
        b.add(|t| t.salvos = 12_345);
        assert_eq!(parse(&to_ini(&b.totals)), b.totals);
        assert_eq!(b.play(0.6).len(), 0);
        b.play(0.6);
        assert_eq!(b.totals.play_seconds, 1);
    }
}
