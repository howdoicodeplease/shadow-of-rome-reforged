//! Arena Maker files (`arenas\NAME.arena`): what a player-made arena
//! holds. Plain text, one thing a line, so a file can be shared, read and
//! put together by hand. Reading never trusts the file (it may come from
//! anyone): every number is checked against its limits and there are caps
//! on how much of everything a file can hold.
//!
//! ```text
//! arena 1
//! name The Pit
//! author Marcus
//! place 071
//! weather rain
//! win all
//! start 3370 0 -3183 0
//! item weapon 2 at 3000 0 -2900 512
//! item crate 12 at 3100 0 -2900 0
//! wave after-clear
//! fighter body 1.0 right 2 left 48 armour 54 50 - - side enemy life 100 at 3370 0 -2800 0
//! ```

use std::fmt::Write as _;

pub const VERSION: u32 = 1;
pub const EXT: &str = "arena";
pub const MAX_FILE: usize = 256 * 1024;
pub const MAX_WAVES: usize = 20;
pub const MAX_FIGHTERS: usize = 12;
pub const MAX_ITEMS: usize = 32;
pub const MAX_NAME: usize = 40;
/// Furthest from the middle of the world anything may stand.
const MAX_AT: f32 = 60_000.0;

/// A spot on the ground and the way it faces (4096 = a full turn).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Spot {
    pub at: [f32; 3],
    pub turn: i16,
}

/// Whose side a fighter is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Side {
    #[default]
    Enemy,
    /// Fights beside the players.
    Ally,
    /// Fights everyone.
    Wild,
}

impl Side {
    pub const ALL: [Side; 3] = [Side::Enemy, Side::Ally, Side::Wild];
    pub fn key(self) -> &'static str {
        ["enemy", "ally", "wild"][self as usize]
    }
    pub fn name(self) -> &'static str {
        ["Enemy", "Ally", "Fights everyone"][self as usize]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fighter {
    /// The game's body and its colours (`ENEMY_SET_INFO` id, kind).
    pub body: u8,
    pub look: u8,
    /// Weapon ids in the right and left hand.
    pub right: Option<u8>,
    pub left: Option<u8>,
    /// Helmet, right shoulder, left shoulder, body armour (weapon ids).
    pub armour: [Option<u8>; 4],
    pub side: Side,
    /// Life in percent of the usual.
    pub life: u16,
    /// Win rule "beat the champion": this one.
    pub champion: bool,
    pub spot: Spot,
}

impl Default for Fighter {
    fn default() -> Self {
        Fighter { body: 1, look: 0, right: Some(0), left: None, armour: [None; 4], side: Side::Enemy, life: 100, champion: false, spot: Spot::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum What {
    /// A weapon (or food) lying on the ground, by the game's weapon id.
    Weapon(u8),
    /// A wooden crate with that weapon or food in it.
    Crate(u8),
    /// One of the place's own objects (`OM_SET_INFO` id, type, kind and
    /// its four settings).
    Object([u8; 7]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    pub what: What,
    pub spot: Spot,
    /// Put back at the start of every wave.
    pub refill: bool,
}

/// When a wave walks in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Once the wave before it is beaten.
    Clear,
    /// This many seconds after the wave before it, beaten or not.
    After(u16),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wave {
    pub when: When,
    pub fighters: Vec<Fighter>,
}

impl Default for Wave {
    fn default() -> Self {
        Wave { when: When::Clear, fighters: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Win {
    /// Beat every wave.
    All,
    /// Stay alive this many seconds (the waves start over when they run
    /// out).
    Survive(u16),
    /// Beat the fighters marked as champions.
    Champion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sky {
    #[default]
    Clear,
    Rain,
    Snow,
}

impl Sky {
    pub const ALL: [Sky; 3] = [Sky::Clear, Sky::Rain, Sky::Snow];
    pub fn key(self) -> &'static str {
        ["clear", "rain", "snow"][self as usize]
    }
    pub fn name(self) -> &'static str {
        ["Clear", "Rain (slippery)", "Snow (slower)"][self as usize]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arena {
    pub name: String,
    pub author: String,
    /// The game's area number, and the scene of it (0xff: its first).
    pub place: u16,
    pub scene: u8,
    pub sky: Sky,
    pub win: Win,
    /// Where the players start (`None`: the place's own spot).
    pub start: Option<Spot>,
    pub items: Vec<Item>,
    pub waves: Vec<Wave>,
}

impl Default for Arena {
    fn default() -> Self {
        Arena { name: "New arena".into(), author: String::new(), place: 0x71, scene: 0xff, sky: Sky::Clear, win: Win::All, start: None, items: Vec::new(), waves: vec![Wave::default()] }
    }
}

/// Letters, digits and simple punctuation only, one line, not too long.
pub fn clean(s: &str) -> String {
    let t: String = s.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect::<String>().trim_end().to_string()
}

/// A file name for an arena called `name` (no path parts, nothing Windows
/// refuses).
pub fn file_stem(name: &str) -> String {
    let t: String = clean(name).chars().map(|c| if c.is_ascii_alphanumeric() || " -_'!()".contains(c) { c } else { '_' }).collect();
    let t = t.trim_matches([' ', '.']).to_string();
    let reserved = ["con", "prn", "aux", "nul"].contains(&t.to_ascii_lowercase().as_str())
        || (t.len() == 4 && ["com", "lpt"].contains(&t[..3].to_ascii_lowercase().as_str()) && t.as_bytes()[3].is_ascii_digit());
    match (t.is_empty(), reserved) {
        (true, _) => "arena".into(),
        (_, true) => format!("{t}_"),
        _ => t,
    }
}

fn opt(v: Option<u8>) -> String {
    v.map_or("-".into(), |v| v.to_string())
}

fn spot(s: &Spot) -> String {
    format!("{:.1} {:.1} {:.1} {}", s.at[0], s.at[1], s.at[2], s.turn)
}

impl Arena {
    pub fn fighters(&self) -> usize {
        self.waves.iter().map(|w| w.fighters.len()).sum()
    }

    /// What keeps the arena from being played, if anything.
    pub fn problem(&self) -> Option<&'static str> {
        let foes = |w: &Wave| w.fighters.iter().any(|f| f.side != Side::Ally);
        if self.fighters() == 0 {
            return Some("Place at least one fighter");
        }
        if !self.waves.iter().any(foes) {
            return Some("Every fighter is an ally: add an enemy");
        }
        if self.win == Win::Champion && !self.waves.iter().flat_map(|w| &w.fighters).any(|f| f.champion && f.side != Side::Ally) {
            return Some("Mark an enemy as the champion, or change the win rule");
        }
        None
    }

    pub fn print(&self) -> String {
        let mut o = String::new();
        let _ = writeln!(o, "arena {VERSION}\nname {}\nauthor {}", clean(&self.name), clean(&self.author));
        let _ = match self.scene {
            0xff => writeln!(o, "place {:03x}", self.place),
            n => writeln!(o, "place {:03x} scene {n}", self.place),
        };
        let _ = writeln!(o, "weather {}", self.sky.key());
        let _ = match self.win {
            Win::All => writeln!(o, "win all"),
            Win::Survive(s) => writeln!(o, "win survive {s}"),
            Win::Champion => writeln!(o, "win champion"),
        };
        if let Some(s) = &self.start {
            let _ = writeln!(o, "start {}", spot(s));
        }
        for i in &self.items {
            let what = match i.what {
                What::Weapon(id) => format!("weapon {id}"),
                What::Crate(id) => format!("crate {id}"),
                What::Object(b) => format!("object {}", b.map(|v| v.to_string()).join(".")),
            };
            let _ = writeln!(o, "item {what}{} at {}", if i.refill { " refill" } else { "" }, spot(&i.spot));
        }
        for w in &self.waves {
            let _ = match w.when {
                When::Clear => writeln!(o, "wave after-clear"),
                When::After(s) => writeln!(o, "wave after {s}"),
            };
            for f in &w.fighters {
                let _ = writeln!(
                    o,
                    "fighter body {}.{} right {} left {} armour {} side {} life {}{} at {}",
                    f.body,
                    f.look,
                    opt(f.right),
                    opt(f.left),
                    f.armour.map(opt).join(" "),
                    f.side.key(),
                    f.life,
                    if f.champion { " champion" } else { "" },
                    spot(&f.spot)
                );
            }
        }
        o
    }

    /// Reads an arena file. The error names the line that is wrong.
    pub fn parse(text: &str) -> Result<Arena, String> {
        if text.len() > MAX_FILE {
            return Err("the file is too big".into());
        }
        let mut a = Arena { waves: Vec::new(), ..Arena::default() };
        let mut version = None;
        for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            a.line(line, &mut version).map_err(|e| format!("line {}: {e}", n + 1))?;
        }
        if version.is_none() {
            return Err("not an arena file".into());
        }
        if a.waves.is_empty() {
            a.waves.push(Wave::default());
        }
        Ok(a)
    }

    fn line(&mut self, line: &str, version: &mut Option<u32>) -> Result<(), String> {
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let mut t = Words(rest.split_whitespace());
        if version.is_none() {
            if key != "arena" {
                return Err("not an arena file".into());
            }
            let v: u32 = t.num("version", 1, 1_000_000)?;
            if v > VERSION {
                return Err("made with a newer version of the game".into());
            }
            *version = Some(v);
            return Ok(());
        }
        match key {
            "name" => self.name = clean(rest),
            "author" => self.author = clean(rest),
            "place" => {
                self.place = u16::from_str_radix(t.word("place")?, 16).map_err(|_| "place is not an area number")?;
                self.scene = match t.0.next() {
                    Some("scene") => t.num("scene", 0, 255)?,
                    _ => 0xff,
                };
            }
            "weather" => self.sky = Sky::ALL.into_iter().find(|s| s.key() == rest.trim()).ok_or("unknown weather")?,
            "win" => {
                self.win = match t.word("rule")? {
                    "all" => Win::All,
                    "survive" => Win::Survive(t.num("seconds", 10, 3600)?),
                    "champion" => Win::Champion,
                    _ => return Err("unknown win rule".into()),
                }
            }
            "start" => self.start = Some(t.spot()?),
            "item" => {
                if self.items.len() >= MAX_ITEMS {
                    return Err(format!("more than {MAX_ITEMS} items"));
                }
                let what = match t.word("item")? {
                    "weapon" => What::Weapon(t.num("weapon", 0, 255)?),
                    "crate" => What::Crate(t.num("weapon", 0, 255)?),
                    "object" => {
                        let v: Vec<u8> = t.word("object")?.split('.').map(|x| x.parse()).collect::<Result<_, _>>().map_err(|_| "bad object")?;
                        What::Object(v.try_into().map_err(|_| "bad object")?)
                    }
                    _ => return Err("unknown item".into()),
                };
                let mut refill = false;
                loop {
                    match t.word("at")? {
                        "refill" => refill = true,
                        "at" => break,
                        w => return Err(format!("unknown word {w:?}")),
                    }
                }
                self.items.push(Item { what, spot: t.spot()?, refill });
            }
            "wave" => {
                if self.waves.len() >= MAX_WAVES {
                    return Err(format!("more than {MAX_WAVES} waves"));
                }
                let when = match t.word("when")? {
                    "after-clear" => When::Clear,
                    "after" => When::After(t.num("seconds", 1, 600)?),
                    _ => return Err("unknown wave start".into()),
                };
                self.waves.push(Wave { when, fighters: Vec::new() });
            }
            "fighter" => {
                let w = self.waves.last_mut().ok_or("a fighter before the first wave")?;
                if w.fighters.len() >= MAX_FIGHTERS {
                    return Err(format!("more than {MAX_FIGHTERS} fighters in a wave"));
                }
                let mut f = Fighter::default();
                loop {
                    match t.word("at")? {
                        "body" => {
                            let (b, l) = t.word("body")?.split_once('.').ok_or("bad body")?;
                            (f.body, f.look) = (b.parse().map_err(|_| "bad body")?, l.parse().map_err(|_| "bad body")?);
                        }
                        "right" => f.right = t.opt("weapon")?,
                        "left" => f.left = t.opt("weapon")?,
                        "armour" => {
                            for a in &mut f.armour {
                                *a = t.opt("armour")?;
                            }
                        }
                        "side" => {
                            let s = t.word("side")?;
                            f.side = Side::ALL.into_iter().find(|x| x.key() == s).ok_or("unknown side")?;
                        }
                        "life" => f.life = t.num("life", 10, 1000)?,
                        "champion" => f.champion = true,
                        "at" => break,
                        w => return Err(format!("unknown word {w:?}")),
                    }
                }
                f.spot = t.spot()?;
                w.fighters.push(f);
            }
            _ => return Err(format!("unknown word {key:?}")),
        }
        Ok(())
    }
}

struct Words<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Words<'a> {
    fn word(&mut self, what: &str) -> Result<&'a str, String> {
        self.0.next().ok_or_else(|| format!("{what} is missing"))
    }

    fn num<T: TryFrom<i64>>(&mut self, what: &str, lo: i64, hi: i64) -> Result<T, String> {
        let bad = || format!("{what} is not a number from {lo} to {hi}");
        let v: i64 = self.word(what)?.parse().map_err(|_| bad())?;
        if !(lo..=hi).contains(&v) {
            return Err(bad());
        }
        T::try_from(v).map_err(|_| bad())
    }

    fn opt(&mut self, what: &str) -> Result<Option<u8>, String> {
        let w = self.word(what)?;
        if w == "-" {
            return Ok(None);
        }
        w.parse().map(Some).map_err(|_| format!("bad {what}"))
    }

    fn spot(&mut self) -> Result<Spot, String> {
        let mut at = [0f32; 3];
        for v in &mut at {
            *v = self.word("position")?.parse().map_err(|_| "bad position")?;
            if !v.is_finite() || v.abs() > MAX_AT {
                return Err("a position is out of the world".into());
            }
        }
        Ok(Spot { at, turn: self.num("turn", i16::MIN as i64, i16::MAX as i64)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Arena {
        let at = |x: f32, z: f32| Spot { at: [x, 0.0, z], turn: 512 };
        Arena {
            name: "The Pit".into(),
            author: "Marcus".into(),
            place: 0x107,
            scene: 23,
            sky: Sky::Snow,
            win: Win::Survive(90),
            start: Some(at(1.5, -2.0)),
            items: vec![
                Item { what: What::Weapon(2), spot: at(3.0, 4.0), refill: true },
                Item { what: What::Crate(12), spot: at(5.0, 4.0), refill: false },
                Item { what: What::Object([0x3a, 0, 0, 1, 2, 3, 4]), spot: at(6.0, 4.0), refill: false },
            ],
            waves: vec![
                Wave { when: When::Clear, fighters: vec![Fighter { spot: at(9.0, 9.0), ..Fighter::default() }] },
                Wave {
                    when: When::After(30),
                    fighters: vec![Fighter { body: 3, look: 2, right: None, left: Some(12), armour: [Some(54), None, Some(1), None], side: Side::Ally, life: 250, champion: true, spot: at(-9.0, 9.5) }],
                },
            ],
        }
    }

    #[test]
    fn a_file_reads_back_the_same() {
        for win in [Win::All, Win::Champion, Win::Survive(90)] {
            let a = Arena { win, ..sample() };
            assert_eq!(Arena::parse(&a.print()).unwrap(), a);
        }
    }

    #[test]
    fn bad_files_are_refused_by_line() {
        assert!(Arena::parse("").is_err());
        assert!(Arena::parse("hello").is_err());
        assert!(Arena::parse("arena 99").unwrap_err().contains("newer"));
        for (l, want) in [
            ("item weapon 300 at 0 0 0 0", "weapon"),
            ("item weapon 3 at NaN 0 0 0", "position"),
            ("item weapon 3 at 0 inf 0 0", "position"),
            ("item weapon 3 at 0 0 9e9 0", "position"),
            ("fighter at 0 0 0 0", "before the first wave"),
            ("win survive 0", "seconds"),
            ("item object 1.2 at 0 0 0 0", "object"),
            ("nonsense", "unknown"),
        ] {
            let e = Arena::parse(&format!("arena 1\n{l}")).unwrap_err();
            assert!(e.starts_with("line 2") && e.contains(want), "{l}: {e}");
        }
        let many = "wave after-clear\n".repeat(MAX_WAVES + 1);
        assert!(Arena::parse(&format!("arena 1\n{many}")).is_err());
        let crowd = "fighter at 0 0 0 0\n".repeat(MAX_FIGHTERS + 1);
        assert!(Arena::parse(&format!("arena 1\nwave after-clear\n{crowd}")).is_err());
    }

    #[test]
    fn names_make_safe_files() {
        let s = file_stem("..\\..\\evil/../x");
        assert!(s.contains("evil") && !s.contains(['.', '/', '\\', ':']), "{s}");
        assert_eq!(file_stem("nul"), "nul_");
        assert_eq!(file_stem("COM1"), "COM1_");
        assert_eq!(file_stem("  "), "arena");
        assert_eq!(clean("a\nb\tc  d"), "abc d");
    }

    #[test]
    fn says_what_is_missing() {
        assert!(Arena::default().problem().is_some());
        let mut a = sample();
        assert_eq!(a.problem(), None);
        a.win = Win::Champion;
        assert!(a.problem().is_some(), "an ally cannot be the champion to beat");
        a.waves.remove(0);
        a.win = Win::All;
        assert!(a.problem().is_some(), "only allies");
    }
}
