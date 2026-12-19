//! Cheats (F1 > Cheats, and the "Cheats" line on the title menu), kept in
//! `cheats.ini` beside `display.ini`.
//!
//! The list holds the game's own six cheats (the ones the original
//! unlocks with event ranks in Secrets of Rome; here they are all
//! available at once) and some PC ones just for fun. Each has an on / off
//! switch and a button code: entered on the controller (or the keys bound
//! to those buttons) anywhere, on the title, in a menu or while playing,
//! a code switches its cheat and a note says so.
//!
//! Every cheat starts off, and with all of them off the game plays as the
//! original (the game-side hook writes nothing). Online co-op runs with
//! every cheat off, so both PCs play the same game.

use std::path::{Path, PathBuf};

use sor_machine::cheats::{self as mc, GameCheat};

use crate::input::btn;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    HGame,
    DemiGod,
    InstantKills,
    Juggernaut,
    Unbreakable,
    Invisible,
    Gauge,
    HFun,
    OneHit,
    Vampire,
    Crowd,
    Double,
    Disco,
    Speed,
    HSettings,
    TitleLine,
    Codes,
    AllOff,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Header,
    Toggle,
    Choice(&'static [&'static str]),
    Action(&'static str),
}

pub struct Row {
    pub id: Id,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    /// The cheat's button code (empty: none).
    pub code: &'static [u16],
    /// The game's own cheat this row switches.
    pub game: Option<GameCheat>,
}

/// Game speed choices and the speed each runs the game at.
pub const SPEEDS: &[&str] = &["Normal", "Slow motion (half speed)", "Fast (1.5x)"];
pub const SPEED_FACTOR: [f32; 3] = [1.0, 0.5, 1.5];

use btn::{DOWN as D, L1, L2, LEFT as L, R1, R2, RIGHT as R, UP as U};

const fn row(id: Id, label: &'static str, help: &'static str, kind: Kind, code: &'static [u16], game: Option<GameCheat>) -> Row {
    Row { id, label, help, kind, code, game }
}

const fn head(id: Id, label: &'static str) -> Row {
    Row { id, label, help: "", kind: Kind::Header, code: &[], game: None }
}

pub const ROWS: &[Row] = &[
    head(Id::HGame, "The game's own (Secrets of Rome)"),
    row(Id::DemiGod, "Demi-god", "You take no damage at all. The original unlocks it with gold ranks on every Extreme event; here it is always there.", Kind::Toggle, &[U, U, D, D, L1, R1, L1, R1], Some(mc::DEMI_GOD)),
    row(Id::InstantKills, "Instant kills", "Every hit kills, yours and theirs alike: one blow downs an enemy, and one blow downs you. The game's own cheat (gold ranks on every Extreme event).", Kind::Toggle, &[R1, R1, L1, L1, U, D, U, D], Some(mc::INSTANT_KILLS)),
    row(Id::Juggernaut, "Juggernaut", "No guard holds: every attack gets through a block, for everyone. The game's own cheat (silver ranks on every Extreme event).", Kind::Toggle, &[L, L, R, R, R2, R2, L2, L2], Some(mc::JUGGERNAUT)),
    row(Id::Unbreakable, "Unbreakable weapons", "Weapons and shields never wear out or break. The game's own cheat (silver ranks on every Extreme event).", Kind::Toggle, &[L2, R2, L2, R2, D, U, D, U], Some(mc::UNBREAKABLE)),
    row(Id::Invisible, "Invisible opponents", "Enemies are not drawn: fight by their shadows, sounds and the lock-on. The game's own cheat (an extra option for bronze ranks on every Extreme gladiator event).", Kind::Toggle, &[L1, L2, R1, R2, L, U, R, D], Some(mc::INVISIBLE)),
    row(Id::Gauge, "Opponent vitality gauge", "Shows the life of the enemy you are locked on to, above their head. The game's own extra option.", Kind::Toggle, &[R, D, L, U, L1, L1, R1, R1], Some(mc::VITALITY_GAUGE)),
    head(Id::HFun, "Just for fun"),
    row(Id::OneHit, "One-hit kills", "Any hit on an enemy kills it, but you take damage as usual (unlike Instant kills).", Kind::Toggle, &[R2, L2, R2, L2, D, U, U, U], None),
    row(Id::Vampire, "Vampire", "Every wound you deal to an enemy heals you by 30% of the damage. In co-op it heals every player.", Kind::Toggle, &[D, D, L, L, L2, L1, R1, R2], None),
    row(Id::Crowd, "Crowd always roaring", "The arena crowd meter fills up at once and keeps filling, so the crowd throws you weapons and food all fight long.", Kind::Toggle, &[U, L1, U, R1, U, L2, U, R2], None),
    row(Id::Double, "Double enemies", "Twice as many enemies in every fight (bosses and story characters stay single; at most 16 up at once). Starts with the next room or fight.", Kind::Toggle, &[L2, L2, R2, R2, D, D, U, U], None),
    row(Id::Disco, "Disco armour", "Agrippa's armour cycles through the colours of the rainbow. Only the picture changes.", Kind::Toggle, &[L, R, L, R, L1, L2, R2, R1], None),
    row(Id::Speed, "Game speed", "Slow motion runs the whole game at half speed, Fast at one and a half; menus keep their speed. The code steps through the speeds.", Kind::Choice(SPEEDS), &[R, R, R, R1, R1, R1, U, D], None),
    head(Id::HSettings, "Cheats settings"),
    row(Id::TitleLine, "Cheats on the title menu", "Adds a Cheats line under the title's menu that opens this page.", Kind::Toggle, &[], None),
    row(Id::Codes, "Button codes", "Lets the button codes switch cheats: press a code's eight buttons in a row (within five seconds), on the title, in a menu or while playing. Each row's help shows its code. The keys bound to those buttons work too (on Xbox pads L1 / R1 / L2 / R2 are LB / RB / LT / RT).", Kind::Toggle, &[], None),
    row(Id::AllOff, "Turn every cheat off", "Back to the game as it plays without cheats. Online co-op always plays with every cheat off.", Kind::Action("All off"), &[], None),
];

pub fn row_of(id: Id) -> &'static Row {
    ROWS.iter().find(|r| r.id == id).expect("cheat row")
}

/// The rows that are cheats (have a code).
fn cheat_rows() -> impl Iterator<Item = &'static Row> {
    ROWS.iter().filter(|r| !r.code.is_empty())
}

/// A button's name as the help line shows it.
pub fn button_name(b: u16) -> &'static str {
    match b {
        btn::UP => "Up",
        btn::DOWN => "Down",
        btn::LEFT => "Left",
        btn::RIGHT => "Right",
        btn::L1 => "L1",
        btn::R1 => "R1",
        btn::L2 => "L2",
        btn::R2 => "R2",
        _ => "?",
    }
}

pub fn code_text(code: &[u16]) -> String {
    code.iter().map(|&b| button_name(b)).collect::<Vec<_>>().join(", ")
}

/// The buttons codes are made of.
const CODE_BITS: u16 = btn::UP | btn::DOWN | btn::LEFT | btn::RIGHT | btn::L1 | btn::R1 | btn::L2 | btn::R2;
/// Order presses in one frame are counted in.
const ORDER: [u16; 8] = [btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT, btn::L1, btn::R1, btn::L2, btn::R2];
/// A code's presses must all fall within this many host ticks (5 s).
const CODE_TICKS: u64 = 300;

/// The cheats settings.
#[derive(Debug, Clone)]
pub struct Cheats {
    pub demi_god: bool,
    pub instant_kills: bool,
    pub juggernaut: bool,
    pub unbreakable: bool,
    pub invisible: bool,
    pub gauge: bool,
    pub one_hit: bool,
    pub vampire: bool,
    pub crowd: bool,
    pub double: bool,
    pub disco: bool,
    /// Index into [`SPEEDS`].
    pub speed: u8,
    pub title_line: bool,
    pub codes: bool,
    path: PathBuf,
}

impl Default for Cheats {
    fn default() -> Self {
        Cheats {
            demi_god: false,
            instant_kills: false,
            juggernaut: false,
            unbreakable: false,
            invisible: false,
            gauge: false,
            one_hit: false,
            vampire: false,
            crowd: false,
            double: false,
            disco: false,
            speed: 0,
            title_line: true,
            codes: true,
            path: PathBuf::new(),
        }
    }
}

const KEYS: [(Id, &str); 13] = [
    (Id::DemiGod, "demi_god"),
    (Id::InstantKills, "instant_kills"),
    (Id::Juggernaut, "juggernaut"),
    (Id::Unbreakable, "unbreakable_weapons"),
    (Id::Invisible, "invisible_opponents"),
    (Id::Gauge, "vitality_gauge"),
    (Id::OneHit, "one_hit_kills"),
    (Id::Vampire, "vampire"),
    (Id::Crowd, "crowd_always_roaring"),
    (Id::Double, "double_enemies"),
    (Id::Disco, "disco_armour"),
    (Id::TitleLine, "title_line"),
    (Id::Codes, "button_codes"),
];
const SPEED_KEYS: [&str; 3] = ["normal", "slow", "fast"];

impl Cheats {
    pub fn load(dir: &Path) -> Cheats {
        let path = dir.join("cheats.ini");
        let mut c = std::fs::read_to_string(&path).map(|t| Cheats::parse(&t)).unwrap_or_default();
        c.path = path;
        c
    }

    pub fn parse(text: &str) -> Cheats {
        let mut c = Cheats::default();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim().to_ascii_lowercase());
            if k == "game_speed" {
                c.speed = SPEED_KEYS.iter().position(|&s| s == v).unwrap_or(0) as u8;
                continue;
            }
            if let Some((id, _)) = KEYS.iter().find(|(_, n)| *n == k) {
                *c.flag_mut(*id).expect("toggle") = matches!(v.as_str(), "on" | "true" | "1" | "yes");
            }
        }
        c
    }

    pub fn to_ini(&self) -> String {
        let mut s = String::from("# Shadow of Rome cheats (F1 > Cheats). on / off; game_speed = normal | slow | fast.\n");
        for (id, k) in KEYS {
            s += &format!("{k} = {}\n", if self.flag(id) { "on" } else { "off" });
        }
        s += &format!("game_speed = {}\n", SPEED_KEYS[self.speed.min(2) as usize]);
        s
    }

    pub fn save(&self) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        if let Err(e) = std::fs::write(&self.path, self.to_ini()) {
            eprintln!("reforged: {}: {e}", self.path.display());
        }
    }

    fn flag_mut(&mut self, id: Id) -> Option<&mut bool> {
        Some(match id {
            Id::DemiGod => &mut self.demi_god,
            Id::InstantKills => &mut self.instant_kills,
            Id::Juggernaut => &mut self.juggernaut,
            Id::Unbreakable => &mut self.unbreakable,
            Id::Invisible => &mut self.invisible,
            Id::Gauge => &mut self.gauge,
            Id::OneHit => &mut self.one_hit,
            Id::Vampire => &mut self.vampire,
            Id::Crowd => &mut self.crowd,
            Id::Double => &mut self.double,
            Id::Disco => &mut self.disco,
            Id::TitleLine => &mut self.title_line,
            Id::Codes => &mut self.codes,
            _ => return None,
        })
    }

    pub fn flag(&self, id: Id) -> bool {
        let mut c = self.clone();
        c.flag_mut(id).map(|b| *b).unwrap_or(false)
    }

    /// The game's own cheat bits wanted.
    pub fn game_bits(&self) -> u32 {
        ROWS.iter().filter_map(|r| r.game.filter(|_| self.flag(r.id))).fold(0, |a, g| a | g.bit())
    }

    /// Takes bits the game's Secrets of Rome screen set.
    pub fn set_game_bits(&mut self, bits: u32) {
        for r in ROWS {
            if let Some(g) = r.game {
                if let Some(b) = self.flag_mut(r.id) {
                    *b = bits & g.bit() != 0;
                }
            }
        }
    }

    /// Any cheat on.
    pub fn any(&self) -> bool {
        cheat_rows().any(|r| self.flag(r.id)) || self.speed != 0
    }

    pub fn all_off(&mut self) {
        for r in cheat_rows() {
            if let Some(b) = self.flag_mut(r.id) {
                *b = false;
            }
        }
        self.speed = 0;
    }

    /// Changes a row (`dir` 0: Enter / click). Returns a note to show.
    pub fn step(&mut self, id: Id, dir: i32) -> Option<String> {
        match row_of(id).kind {
            Kind::Header => None,
            Kind::Toggle => {
                let b = self.flag_mut(id)?;
                *b = !*b;
                None
            }
            Kind::Choice(list) => {
                let d = if dir == 0 { 1 } else { dir };
                self.speed = (self.speed as i32 + d).rem_euclid(list.len() as i32) as u8;
                None
            }
            Kind::Action(_) => {
                if dir != 0 {
                    return None;
                }
                self.all_off();
                Some("Every cheat is off".into())
            }
        }
    }

    pub fn text(&self, id: Id) -> String {
        match row_of(id).kind {
            Kind::Header => String::new(),
            Kind::Toggle => if self.flag(id) { "On" } else { "Off" }.into(),
            Kind::Choice(list) => list.get(self.speed as usize).copied().unwrap_or("").into(),
            Kind::Action(a) => a.into(),
        }
    }

    /// The help line: what it does, and its code.
    pub fn help(id: Id) -> String {
        let r = row_of(id);
        if r.code.is_empty() {
            r.help.into()
        } else {
            format!("{} Code: {}.", r.help, code_text(r.code))
        }
    }

    /// A code was entered for row `id`: switches it. Returns the note.
    pub fn code_entered(&mut self, id: Id) -> String {
        let r = row_of(id);
        self.step(id, 1);
        format!("Cheat: {} {}", r.label, if matches!(r.kind, Kind::Choice(_)) { self.text(id) } else { self.text(id).to_lowercase() })
    }

    pub fn speed_factor(&self) -> f32 {
        SPEED_FACTOR[self.speed.min(2) as usize]
    }
}

/// Button presses, for the codes.
#[derive(Debug, Default)]
pub struct CodeReader {
    prev: u16,
    presses: Vec<(u16, u64)>,
}

impl CodeReader {
    /// One frame of player 1's buttons (PS2 bits) at host tick `tick`.
    /// Returns the cheat whose code was just finished.
    pub fn feed(&mut self, buttons: u16, tick: u64) -> Option<Id> {
        let new = buttons & !self.prev;
        self.prev = buttons;
        if new == 0 {
            return None;
        }
        // Any other button breaks a code.
        if new & !CODE_BITS != 0 {
            self.presses.clear();
        }
        let mut hit = None;
        for b in ORDER {
            if new & b == 0 {
                continue;
            }
            self.presses.push((b, tick));
            if self.presses.len() > 8 {
                self.presses.remove(0);
            }
            if let Some(r) = cheat_rows().find(|r| self.ends_with(r.code, tick)) {
                hit = Some(r.id);
                self.presses.clear();
            }
        }
        hit
    }

    fn ends_with(&self, code: &[u16], tick: u64) -> bool {
        let n = code.len();
        if n == 0 || self.presses.len() < n {
            return false;
        }
        let tail = &self.presses[self.presses.len() - n..];
        tail.iter().map(|p| p.0).eq(code.iter().copied()) && tick.saturating_sub(tail[0].1) <= CODE_TICKS
    }
}

/// The cheats running in the game: installs the game-side hooks once and
/// feeds them the settings every frame.
#[derive(Default)]
pub struct Runtime {
    hook: Option<mc::Handle>,
    debug: Option<sor_machine::debug::Handle>,
    pub codes: CodeReader,
    /// The double-enemies override is ours.
    enemies_set: bool,
    acc: f32,
    disco_t: u32,
}

impl Runtime {
    /// Before each game tick. `online`: every cheat off. Returns a note
    /// when the game's own Secrets of Rome screen changed the settings.
    pub fn before_frame(&mut self, m: &mut sor_machine::Machine, c: &mut Cheats, online: bool, enemies: &sor_machine::enemies::Override) -> Option<String> {
        let hook = self.hook.get_or_insert_with(|| mc::install(m)).clone();
        let debug = self.debug.get_or_insert_with(|| sor_machine::debug::install(m)).clone();
        let mut note = None;
        {
            let mut s = mc::lock(&hook);
            if let Some(bits) = s.adopted.take() {
                if !online && bits != c.game_bits() {
                    c.set_game_bits(bits);
                    c.save();
                    note = Some("Cheats: taken from Secrets of Rome (F1 > Cheats shows them)".to_string());
                }
            }
            s.game = if online { 0 } else { c.game_bits() };
            s.vampire = !online && c.vampire;
            s.crowd = !online && c.crowd;
        }
        if let Ok(mut d) = debug.lock() {
            d.one_hit = !online && c.one_hit;
        }
        let want = !online && c.double;
        let mut o = enemies.lock().unwrap_or_else(|e| e.into_inner());
        if want {
            *o = Some(sor_machine::enemies::Scale::percent(200));
            self.enemies_set = true;
        } else if self.enemies_set {
            *o = None;
            self.enemies_set = false;
        }
        note
    }

    /// Game ticks to run for `n` due ones at the chosen game speed
    /// (`playing`: not in a menu or movie; otherwise the normal speed).
    pub fn ticks(&mut self, n: u32, c: &Cheats, playing: bool, online: bool) -> u32 {
        let k = c.speed_factor();
        if !playing || online || k == 1.0 {
            self.acc = 0.0;
            return n;
        }
        self.acc += n as f32 * k;
        let whole = self.acc.floor();
        self.acc -= whole;
        whole as u32
    }

    /// Disco armour: player 1's armour colour this frame (`None`: off).
    pub fn disco(&mut self, c: &Cheats, online: bool) -> Option<[f32; 3]> {
        if !c.disco || online {
            return None;
        }
        self.disco_t = self.disco_t.wrapping_add(1);
        let h = (self.disco_t % 240) as f32 / 240.0 * 6.0;
        let x = 1.0 - ((h % 2.0) - 1.0).abs();
        Some(match h as u32 {
            0 => [1.0, x, 0.0],
            1 => [x, 1.0, 0.0],
            2 => [0.0, 1.0, x],
            3 => [0.0, x, 1.0],
            4 => [x, 0.0, 1.0],
            _ => [1.0, 0.0, x],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_and_not_inside_each_other() {
        let codes: Vec<&[u16]> = cheat_rows().map(|r| r.code).collect();
        assert_eq!(codes.len(), 12);
        for (i, a) in codes.iter().enumerate() {
            assert_eq!(a.len(), 8);
            for (j, b) in codes.iter().enumerate() {
                if i != j {
                    // No code ends with the start of another (a finished
                    // code would cut the other one short).
                    for k in 1..8 {
                        assert!(a[8 - k..] != b[..k] || k < 3, "{i} {j} overlap {k}");
                    }
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn a_code_switches_its_cheat() {
        let mut r = CodeReader::default();
        let code = row_of(Id::DemiGod).code;
        let mut got = None;
        for (k, &b) in code.iter().enumerate() {
            got = r.feed(b, k as u64 * 10);
            r.feed(0, k as u64 * 10 + 5);
        }
        assert_eq!(got, Some(Id::DemiGod));
        // Too slow: nothing.
        let mut r = CodeReader::default();
        let mut got = None;
        for (k, &b) in code.iter().enumerate() {
            got = r.feed(b, k as u64 * 60);
            r.feed(0, k as u64 * 60 + 5);
        }
        assert_eq!(got, None);
        // Another button in between breaks it.
        let mut r = CodeReader::default();
        let mut got = None;
        for (k, &b) in code.iter().enumerate() {
            if k == 4 {
                r.feed(btn::CROSS, 39);
                r.feed(0, 39);
            }
            got = r.feed(b, k as u64 * 10);
            r.feed(0, k as u64 * 10 + 5);
        }
        assert_eq!(got, None);
    }

    #[test]
    fn ini_round_trip_and_game_bits() {
        let mut c = Cheats::default();
        assert!(!c.any());
        assert_eq!(c.game_bits(), 0);
        c.demi_god = true;
        c.vampire = true;
        c.speed = 1;
        let d = Cheats::parse(&c.to_ini());
        assert!(d.demi_god && d.vampire && !d.one_hit && d.title_line && d.codes);
        assert_eq!(d.speed, 1);
        assert_eq!(d.game_bits(), 0x800);
        let mut e = Cheats::default();
        e.set_game_bits(0x100 | 0x40);
        assert!(e.instant_kills && e.gauge && !e.demi_god);
        e.all_off();
        assert!(!e.any());
    }

    #[test]
    fn code_note_names_the_cheat() {
        let mut c = Cheats::default();
        assert_eq!(c.code_entered(Id::Vampire), "Cheat: Vampire on");
        assert_eq!(c.code_entered(Id::Vampire), "Cheat: Vampire off");
        assert_eq!(c.code_entered(Id::Speed), "Cheat: Game speed Slow motion (half speed)");
    }
}
