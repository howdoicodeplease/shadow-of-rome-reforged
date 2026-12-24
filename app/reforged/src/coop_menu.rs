//! Co-op from the title: the "Co-op" line under the game's own menu, the
//! co-op screen it opens, and the wave banner of Survive Together.
//!
//! The game side is in `sor_machine::coop_title` (the line in the game's
//! list, the confirm it swallows, New Game picked for a mode) and
//! `sor_machine::coop_modes` (the waves). A mode starts as a new game:
//! Story Together from the story's start, Survive Together in the first
//! arena (the debug tools' start point, `sor_machine::debug`). Player 2
//! sits down with Start on a second controller, as with the F1 option.
//! Back on the title, the mode ends.
//!
//! The same screen holds the solo extras when they are on (F1 > Extras >
//! Extra modes): Endless Arena (Survive Together's waves for one player,
//! with a best-wave record) and Chapter Select (`crate::chapter_unlocks`:
//! a chapter replays on the difficulty it was reached on or an easier
//! one). With either on, the title line reads "More Modes".
//!
//! Boss Rush (`crate::boss_rush`): every boss in a row, against the clock.
//! Weekly Challenge (`crate::weekly`): one set fight a week.
//!
//! Everything is drawn here (16:9, PC fonts); the game's title keeps its
//! own look. All off (F1 > Controller > "Co-op on the title menu", F1 >
//! Extras > Extra modes) = the game's title untouched.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::chapter_unlocks::{level_label, Entry};
use sor_machine::difficulty::Level;

use sor_machine::coop_look::{self, LookHandle};
use sor_machine::coop_modes::{self, Mode, ModeHandle};
use sor_machine::coop_stats::{self, StatsHandle};
use sor_machine::coop_title::{self, Line, TitleHandle};
use sor_machine::arena_mix::{self, MixHandle};
use sor_machine::team_fights::{self, TeamHandle, TEAM_NAMES, TEAM_RGB};
use sor_machine::trial::{self, TrialHandle};
use sor_machine::Machine;
use sor_platform::pad::PadInput;

use crate::gamepad::{Assign, Device};
use crate::input::btn;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// One seat on the assign screen.
#[derive(Debug, Clone, PartialEq)]
struct Seat {
    dev: Device,
    name: String,
    /// Armour colour (`COLOURS` index).
    colour: u8,
    /// Character (`CHARACTERS` index; unused for player 1).
    ch: u8,
    /// Starting gear: helmet, shoulder guard, shield (`GEAR_NAMES` index).
    gear: [u8; 3],
    /// The card row Left / Right changes (`ROWS` index).
    row: u8,
    /// Team Fights: Red or Blue.
    team: u8,
}

/// Team Fights' setup, on player 1's card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TeamSetup {
    /// Fighters a side, computer gladiators included.
    pub size: u8,
    /// The arena (`sor_machine::arena_maker::PLACES` index).
    pub place: u8,
}

impl TeamSetup {
    /// One fighter a side more or fewer (wraps).
    pub fn step_size(mut self, dir: i32) -> TeamSetup {
        let (lo, hi) = (team_fights::MIN_SIZE as i32, team_fights::MAX_SIZE as i32);
        self.size = (lo + (self.size as i32 - lo + dir).rem_euclid(hi - lo + 1)) as u8;
        self
    }

    /// The next arena.
    pub fn step_place(mut self, dir: i32) -> TeamSetup {
        self.place = (self.place as i32 + dir).rem_euclid(sor_machine::arena_maker::PLACES.len() as i32) as u8;
        self
    }

    pub fn place_name(self) -> &'static str {
        sor_machine::arena_maker::PLACES[self.place as usize % sor_machine::arena_maker::PLACES.len()].name
    }
}

impl Default for TeamSetup {
    fn default() -> TeamSetup {
        TeamSetup { size: team_fights::DEFAULT_SIZE, place: 0 }
    }
}

impl Seat {
    fn new(dev: Device, name: String, colour: u8) -> Seat {
        Seat { dev, name, colour, ch: 0, gear: [0; 3], row: 0, team: team_fights::RED }
    }
}

/// The rows of a seated card (player 1 has no Character row; the last
/// three are Team Fights').
pub const ROWS: [&str; 8] = ["Colour", "Character", "Helmet", "Shoulders", "Shield", "Team", "Fighters a side", "Arena"];
const ROW_TEAM: u8 = 5;
const ROW_SIZE: u8 = 6;
const ROW_PLACE: u8 = 7;

/// Gear choices per kind (index 0 = none); the same order as
/// `sor_machine::coop::GEAR` (choice i = its entry i - 1).
pub const GEAR_NAMES: [&[&str]; 3] = [
    &["No helmet", "Iron helmet", "Gold helmet", "Crested helmet"],
    &["No shoulder guard", "Iron guard", "Gold guard"],
    &["No shield", "Round shield"],
];

/// The rows a player's card has, in order.
fn rows_of(slot: usize, teams: bool) -> &'static [u8] {
    match (teams, slot) {
        (false, 0) => &[0, 2, 3, 4],
        (false, _) => &[0, 1, 2, 3, 4],
        // The armour takes the team's colour: no Colour row.
        (true, 0) => &[ROW_TEAM, ROW_SIZE, ROW_PLACE, 2, 3, 4],
        (true, _) => &[ROW_TEAM, 1, 2, 3, 4],
    }
}

/// One device as the assign screen sees it this frame.
#[derive(Debug, Clone)]
pub struct DevIn {
    pub dev: Device,
    pub name: String,
    /// PS2 buttons by position (Cross = bottom face button / Space).
    pub buttons: u16,
}

/// The assign screen: who plays with what.
struct AssignScreen {
    item: Item,
    /// Seats in order, no gaps.
    seats: Vec<Seat>,
    prev: Vec<(Device, u16)>,
    /// Team Fights: size and arena.
    setup: TeamSetup,
}

impl AssignScreen {
    fn need(&self) -> usize {
        if matches!(self.item, Item::Versus | Item::ArenaMaker) {
            2
        } else {
            1
        }
    }

    fn view(&self) -> AssignView {
        let mut names: [Option<String>; 4] = Default::default();
        let mut colours = [0u8; 4];
        let mut chars = [0u8; 4];
        let mut gear = [[0u8; 3]; 4];
        let mut rows = [0u8; 4];
        let mut teams = [0u8; 4];
        for (k, s) in self.seats.iter().enumerate().take(4) {
            names[k] = Some(s.name.clone());
            colours[k] = s.colour;
            chars[k] = s.ch;
            gear[k] = s.gear;
            rows[k] = s.row;
            teams[k] = s.team;
        }
        AssignView { item: self.item, names, colours, chars, gear, rows, teams, setup: self.setup, ready: self.seats.len() >= self.need() }
    }
}

/// What the assign screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssignView {
    pub item: Item,
    pub names: [Option<String>; 4],
    /// Each seat's armour colour (`COLOURS` index).
    pub colours: [u8; 4],
    /// Each seat's character (`CHARACTERS` index; player 1 keeps the
    /// level's own).
    pub chars: [u8; 4],
    /// Each seat's starting gear (`GEAR_NAMES` indices).
    pub gear: [[u8; 3]; 4],
    /// Each seat's highlighted row (`ROWS` index).
    pub rows: [u8; 4],
    /// Team Fights: each seat's side, and the setup.
    pub teams: [u8; 4],
    pub setup: TeamSetup,
    pub ready: bool,
}

/// Characters players 2-4 can be (name, the game's player id: character
/// << 4 | outfit). 0 = player 1's own. Player 1 is always the level's own
/// character: the level loads only theirs, the others are added to it.
pub const CHARACTERS: [(&str, u16); 17] = [
    ("Same as player 1", 0xffff),
    ("Agrippa", 0x00),
    ("Agrippa II", 0x01),
    ("Agrippa III", 0x02),
    ("Agrippa IV", 0x03),
    ("Agrippa V", 0x04),
    ("Agrippa VI", 0x05),
    ("Agrippa VII", 0x06),
    ("Agrippa VIII", 0x0a),
    ("Octavianus", 0x10),
    ("Octavianus II", 0x11),
    ("Octavianus III", 0x12),
    ("Octavianus IV", 0x13),
    ("Octavianus V", 0x14),
    ("Octavianus VI", 0x15),
    ("Octavianus VII", 0x16),
    ("Octavianus VIII", 0x17),
];

/// The game's player ids for the coop hook (None = the level's own).
pub fn char_ids(chars: &[u8; 4]) -> [Option<u16>; 4] {
    let mut out = [None; 4];
    for k in 1..4 {
        let id = CHARACTERS[chars[k] as usize % CHARACTERS.len()].1;
        out[k] = (id != 0xffff).then_some(id);
    }
    out
}

/// The character's name for a card (player 1: the level's own).
pub fn char_name(slot: usize, ch: u8) -> &'static str {
    if slot == 0 {
        "The story's hero"
    } else {
        CHARACTERS[ch as usize % CHARACTERS.len()].0
    }
}

/// The gear for the coop hook (`GEAR_NAMES` index = `coop::GEAR` index + 1).
pub fn gear_ids(gear: &[[u8; 3]; 4]) -> [[u8; 3]; 4] {
    let mut out = [[0; 3]; 4];
    for k in 0..4 {
        for g in 0..3 {
            let v = gear[k][g];
            out[k][g] = if (v as usize) < GEAR_NAMES[g].len() { v } else { 0 };
        }
    }
    out
}

/// Is this character Octavianus (else Agrippa)?
pub fn is_octavianus(ch: u8) -> bool {
    CHARACTERS[ch as usize % CHARACTERS.len()].1 >> 4 == 1
}

/// Armour colours a player can pick (name, RGB). 0 = the game's own.
pub const COLOURS: [(&str, u32); 9] = [
    ("Original", 0),
    ("Blue", 0x2a6cff),
    ("Red", 0xe03030),
    ("Green", 0x30c040),
    ("Gold", 0xe8c020),
    ("Purple", 0x9a48e8),
    ("Cyan", 0x30d0d8),
    ("White", 0xe8e4dc),
    ("Black", 0x383838),
];

/// The colour a new seat gets: the first (after Original) nobody has.
fn free_colour(seats: &[Seat]) -> u8 {
    (1..COLOURS.len() as u8).find(|c| !seats.iter().any(|s| s.colour == *c)).unwrap_or(1)
}

/// RGB 0..1 of a colour index (None = the game's own).
pub fn colour_rgb(i: u8) -> Option<[f32; 3]> {
    let x = COLOURS.get(i as usize).map_or(0, |c| c.1);
    (i != 0 && x != 0).then(|| [(x >> 16 & 255) as f32 / 255.0, (x >> 8 & 255) as f32 / 255.0, (x & 255) as f32 / 255.0])
}

/// A colour for text and cards (Original = the menu's gold).
pub fn colour_rgba(i: u8) -> Rgba {
    match colour_rgb(i) {
        Some(c) => [c[0], c[1], c[2], 1.0],
        None => GOLD,
    }
}

/// What the screen does with one frame of a device's buttons. Pure, for
/// tests: (seats after, begin, back). `setup`: for Team Fights.
fn assign_step(seats: &mut Vec<Seat>, d: &DevIn, new: u16, need: usize, setup: Option<&mut TeamSetup>) -> (bool, bool) {
    let teams = setup.is_some();
    let at = seats.iter().position(|s| s.dev == d.dev);
    match at {
        None => {
            if new & (btn::CROSS | btn::START) != 0 && seats.len() < 4 {
                let c = free_colour(seats);
                let slot = seats.len();
                seats.push(Seat::new(d.dev, d.name.clone(), c));
                fix_row(&mut seats[slot], slot, teams);
            } else if new & (btn::CIRCLE | btn::TRIANGLE) != 0 && seats.is_empty() {
                return (false, true);
            }
        }
        Some(k) => {
            if new & btn::START != 0 && seats.len() >= need {
                return (true, false);
            }
            if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
                seats.remove(k);
                for (slot, s) in seats.iter_mut().enumerate() {
                    fix_row(s, slot, teams);
                }
            } else if new & btn::L1 != 0 && k > 0 {
                seats.swap(k, k - 1);
                fix_row(&mut seats[k - 1], k - 1, teams);
                fix_row(&mut seats[k], k, teams);
            } else if new & btn::R1 != 0 && k + 1 < seats.len() {
                seats.swap(k, k + 1);
                fix_row(&mut seats[k + 1], k + 1, teams);
                fix_row(&mut seats[k], k, teams);
            } else if new & (btn::UP | btn::DOWN) != 0 {
                // Up / Down: the row.
                let rows = rows_of(k, teams);
                let s = &mut seats[k];
                let i = rows.iter().position(|&r| r == s.row).unwrap_or(0);
                let n = rows.len();
                s.row = rows[if new & btn::DOWN != 0 { (i + 1) % n } else { (i + n - 1) % n }];
            } else if new & (btn::LEFT | btn::RIGHT | btn::SQUARE) != 0 {
                // Left / Right: that row's value (Square: the next character).
                let back = new & btn::LEFT != 0;
                let s = &mut seats[k];
                let row = if new & btn::SQUARE != 0 && k > 0 { 1 } else { s.row };
                let step = |v: &mut u8, n: usize| {
                    let n = n as u8;
                    *v = if back { (*v + n - 1) % n } else { (*v + 1) % n };
                };
                match row {
                    0 => step(&mut s.colour, COLOURS.len()),
                    1 if k > 0 => step(&mut s.ch, CHARACTERS.len()),
                    2..=4 => {
                        let g = (row - 2) as usize;
                        step(&mut s.gear[g], GEAR_NAMES[g].len());
                    }
                    ROW_TEAM => step(&mut s.team, 2),
                    ROW_SIZE | ROW_PLACE => {
                        if let Some(t) = setup {
                            let dir = if back { -1 } else { 1 };
                            *t = if row == ROW_PLACE { t.step_place(dir) } else { t.step_size(dir) };
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    (false, false)
}

/// The highlighted row is one the card has (player 1's has no Character
/// row, only player 1's has Team Fights' setup).
fn fix_row(s: &mut Seat, slot: usize, teams: bool) {
    let rows = rows_of(slot, teams);
    if !rows.contains(&s.row) {
        s.row = rows[0];
    }
}

/// The first arena (Story: "First Battle"), where Survive Together runs.
pub const WAVES_AREA: u16 = 0x071;

pub(crate) const LIT: Rgba = rgb(0xf6f1e7, 1.0);
pub(crate) const DIM: Rgba = rgb(0xd6ccbb, 0.8);
pub(crate) const OFF: Rgba = rgb(0x9a9080, 0.55);
pub(crate) const NOTE: Rgba = rgb(0xe9dcc2, 0.92);
pub(crate) const GOLD: Rgba = rgb(0xe8c873, 1.0);
pub(crate) const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.6];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    /// Solo: Survive Together's waves for one player.
    Endless,
    /// Solo: the week's fight, the same for everyone.
    Weekly,
    /// Solo: replay a reached chapter.
    Chapters,
    /// Solo: every boss in a row, against the clock.
    BossRush,
    /// Gladiator's Trial: waves with ability picks, 1 to 4 players.
    Trial,
    Story,
    Survive,
    Versus,
    /// Red against Blue, computer gladiators in the empty places.
    TeamFights,
    HostOnline,
    JoinOnline,
    Back,
    /// Arena Maker (`crate::arena_editor`): make, play and share arenas.
    ArenaMaker,
}

/// Which entries the screen offers (F1 switches).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub coop: bool,
    pub endless: bool,
    /// Weekly Challenge.
    pub weekly: bool,
    pub chapters: bool,
    /// Gladiator's Trial.
    pub trial: bool,
    /// Arena Maker.
    pub maker: bool,
    /// Boss Rush.
    pub rush: bool,
    /// Team Fights.
    pub teams: bool,
}

impl Default for Offer {
    fn default() -> Offer {
        Offer { coop: true, endless: false, weekly: false, chapters: false, trial: false, rush: false, maker: false, teams: false }
    }
}

impl Offer {
    pub fn any(self) -> bool {
        self.coop || self.solo()
    }

    /// The title line reads "More Modes" (not just "Co-op").
    pub fn solo(self) -> bool {
        self.endless || self.weekly || self.chapters || self.trial || self.rush || self.maker || self.teams
    }

    /// The screen's lines, in order.
    pub fn items(self) -> Vec<Item> {
        let mut v = Vec::new();
        if self.endless {
            v.push(Item::Endless);
        }
        if self.weekly {
            v.push(Item::Weekly);
        }
        if self.chapters {
            v.push(Item::Chapters);
        }
        if self.rush {
            v.push(Item::BossRush);
        }
        if self.trial {
            v.push(Item::Trial);
        }
        if self.maker {
            v.push(Item::ArenaMaker);
        }
        if self.coop {
            v.extend([Item::Story, Item::Survive, Item::Versus]);
        }
        if self.teams {
            v.push(Item::TeamFights);
        }
        if self.coop {
            v.extend([Item::HostOnline, Item::JoinOnline]);
        }
        v.push(Item::Back);
        v
    }
}

/// The title line says "More Modes" (solo entries on) or "Co-op".
static MORE_MODES: AtomicBool = AtomicBool::new(false);

/// The words of the PC's extra title line.
pub fn title_word() -> &'static str {
    if MORE_MODES.load(Ordering::Relaxed) {
        "More Modes"
    } else {
        "Co-op"
    }
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Endless => "Endless Arena",
            Item::Weekly => "Weekly Challenge",
            Item::Chapters => "Chapter Select",
            Item::BossRush => "Boss Rush",
            Item::Trial => "Gladiator's Trial",
            Item::Story => "Story Together",
            Item::Survive => "Survive Together",
            Item::Versus => "Fight Each Other",
            Item::TeamFights => "Team Fights",
            Item::HostOnline => "Host an Online Game",
            Item::JoinOnline => "Join an Online Game",
            Item::Back => "Back",
            Item::ArenaMaker => "Arena Maker",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Item::Endless => "On your own: waves of gladiators that never end, one more each wave. How far can you get?",
            Item::Weekly => "On your own: one set fight a week, the same for everyone. A new one every Monday. Can you win gold?",
            Item::Chapters => "Replay any chapter you have reached, on its difficulty or an easier one.",
            Item::BossRush => "On your own: every boss of the story in a row, against the clock. Fall and you face the same boss again.",
            Item::Trial => "Alone or with friends: endless waves, and after each one every player picks a new ability. Flaming blades, triple arrows and more.",
            Item::Story => "The whole story with a friend. Player 2 can drop in at any time.",
            Item::Survive => "Endless arena waves, one more gladiator each time. Stand by a fallen friend to revive them.",
            Item::Versus => "2 to 4 players in an empty arena, last one standing takes the round. First to 3 rounds wins.",
            Item::TeamFights => "Red against Blue, alone or with friends on either side. Computer gladiators fill the empty places. First to 3 rounds wins.",
            Item::HostOnline => "Up to 4 players over the internet: open a lobby, friends join, you pick the mode.",
            Item::JoinOnline => "Join a friend's lobby: type the address they see when hosting.",
            Item::Back => "Back to the title menu.",
            Item::ArenaMaker => "Build your own fights: pick a place, put in the fighters, set the waves, play it alone or together, share the file.",
        }
    }

    fn ready(self) -> bool {
        true
    }
}

/// What the screen shows this frame.
#[derive(Debug, Clone, PartialEq)]
enum View {
    None,
    /// The "Co-op" / "Cheats" words over the game's list.
    Word(Vec<(Line, &'static str)>),
    /// The co-op screen: (cursor, player 2 seated).
    Screen(usize, bool),
    /// Survive Together's banner: the wave being fought (and Endless
    /// Arena's best), then the arena mix's lines (place, weather,
    /// modifiers).
    Banner(u32, Option<u32>, Vec<String>),
    /// Chapter Select.
    Chapters(ChapterView),
    /// Fight Each Other's scoreboard.
    Versus(Score),
    /// Team Fights' scoreboard.
    Teams(TeamScore),
    /// Who plays with what.
    Assign(AssignView),
    /// A level's end: kills per player.
    Results(Results),
    /// Boss Rush: the boss and the clock, or the end card.
    Rush(crate::boss_rush::Banner),
    RushDone(crate::boss_rush::Card),
    /// Weekly Challenge: the week's page, the dark page on the way there
    /// (its name), the line over the fight, the end card.
    Weekly(crate::weekly::Page),
    WeeklyWay(String),
    WeeklyFight(crate::weekly::Banner),
    WeeklyDone(crate::weekly::Card),
    /// Gladiator's Trial: the pick card.
    Trial(crate::trial_card::CardScreen),
    /// Gladiator's Trial: everyone fell (waves cleared, best).
    TrialOver(u32, u32),
}

/// The kills card after a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Results {
    pub kills: [u32; 4],
    pub total: [u32; 4],
    pub players: u8,
    pub colours: [u8; 4],
}

/// How long the kills card stays (ticks).
pub const RESULTS_TICKS: u32 = 8 * 60;

/// The arena mix's F1 switches (wave runs: Survive Together, Endless
/// Arena, Gladiator's Trial).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MixOpts {
    /// Move to another arena every few waves.
    pub places: bool,
    /// Rain or snow (rain: slippery footing, snow: slower steps).
    pub weather: bool,
    /// Wave modifiers (twice the gladiators, brittle steel, ...).
    pub modifiers: bool,
}

impl MixOpts {
    fn any(&self) -> bool {
        self.places || self.weather || self.modifiers
    }
}

/// The co-op extras' F1 switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extras {
    /// The kills card after each level.
    pub kills: bool,
    /// Players' armour colours.
    pub colours: bool,
    /// Names over the players.
    pub tags: bool,
}

impl Default for Extras {
    fn default() -> Extras {
        Extras { kills: true, colours: true, tags: true }
    }
}

/// Fight Each Other as the screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Score {
    pub score: [u8; 4],
    /// Players in the fight.
    pub fighters: u8,
    pub round: u32,
    /// Last round: Some(Some(p)) player p won, Some(None) both fell.
    pub result: Option<Option<u8>>,
    pub match_winner: Option<u8>,
    /// Both players are in.
    pub ready: bool,
}

/// Team Fights as the screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TeamScore {
    pub score: [u8; 2],
    /// Fighters standing.
    pub standing: [u8; 2],
    pub round: u32,
    /// Seconds left in the round.
    pub left: u32,
    /// The last round's, or the match's, winner.
    pub result: Option<Option<u8>>,
    pub match_winner: Option<u8>,
    /// Rounds have begun.
    pub ready: bool,
}

/// Chapter Select as the screen shows it.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct ChapterView {
    /// (label, difficulty shown, more than one difficulty open).
    pub rows: Vec<(String, String, bool)>,
    pub cursor: usize,
    /// First row shown.
    pub top: usize,
}

/// Chapter Select's rows on screen at once.
const CHAPTER_ROWS: usize = 9;

/// Chapter Select: the cursor and each chapter's picked difficulty
/// (index into its levels; `usize::MAX` = the hardest open).
#[derive(Debug, Default)]
struct ChapterScreen {
    cursor: usize,
    top: usize,
    level: Vec<usize>,
}

impl ChapterScreen {
    fn level_of(&self, e: &Entry, i: usize) -> usize {
        self.level.get(i).copied().unwrap_or(usize::MAX).min(e.levels.len().saturating_sub(1))
    }

    /// One frame of new buttons: Ok(Some(pick)) to play, Err(()) = back.
    fn step(&mut self, list: &[Entry], new: u16) -> Result<Option<(u8, Option<Level>)>, ()> {
        if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
            return Err(());
        }
        let n = list.len();
        self.level.resize(n, usize::MAX);
        if n == 0 {
            return Ok(None);
        }
        self.cursor = self.cursor.min(n - 1);
        if new & btn::UP != 0 {
            self.cursor = (self.cursor + n - 1) % n;
        }
        if new & btn::DOWN != 0 {
            self.cursor = (self.cursor + 1) % n;
        }
        let e = &list[self.cursor];
        let k = e.levels.len().max(1);
        let cur = self.level_of(e, self.cursor);
        if new & btn::LEFT != 0 {
            self.level[self.cursor] = (cur + k - 1) % k;
        }
        if new & btn::RIGHT != 0 {
            self.level[self.cursor] = (cur + 1) % k;
        }
        if self.cursor < self.top {
            self.top = self.cursor;
        }
        if self.cursor >= self.top + CHAPTER_ROWS {
            self.top = self.cursor + 1 - CHAPTER_ROWS;
        }
        if new & (btn::CROSS | btn::START) != 0 {
            let l = e.levels.get(self.level_of(e, self.cursor)).copied().flatten();
            return Ok(Some((e.chapter, l)));
        }
        Ok(None)
    }

    fn view(&self, list: &[Entry]) -> ChapterView {
        let rows = list
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let l = e.levels.get(self.level_of(e, i)).copied().flatten();
                (e.label.clone(), level_label(l).to_string(), e.levels.len() > 1)
            })
            .collect();
        ChapterView { rows, cursor: self.cursor, top: self.top }
    }
}

pub struct CoopMenu {
    /// The first arena's tutorial boxes kept closed while a wave run is on.
    tips: sor_machine::arena_tips::Handle,
    /// F1 > Extras: show them anyway.
    pub arena_tips_shown: bool,
    pub title: TitleHandle,
    pub modes: ModeHandle,
    debug: sor_machine::debug::Handle,
    fonts: Fonts,
    /// The screen is open (the game gets no buttons).
    pub open: bool,
    cursor: usize,
    prev: u16,
    /// A mode was started and the game has left the title since.
    in_run: bool,
    /// A mode is armed: player 2 may sit down even with the F1 option off.
    pub session: bool,
    view: View,
    painted: Option<(u32, u32, [i32; 4], u32)>,
    pub shown: bool,
    assign: Option<AssignScreen>,
    /// The assign screen's choice for the mode just started (the host
    /// takes it: player n's device).
    pub chosen: Option<Assign>,
    pub stats: StatsHandle,
    pub look: LookHandle,
    /// The players' names (their device) and colours for this run.
    pub names: [Option<String>; 4],
    pub colours: [u8; 4],
    /// Their characters (`CHARACTERS` index; player 1's is unused).
    pub chars: [u8; 4],
    /// Their starting gear (`GEAR_NAMES` indices).
    pub gear: [[u8; 3]; 4],
    pub extras: Extras,
    /// The kills card: what it shows and ticks left.
    results: Option<(Results, u32)>,
    results_seq: u32,
    /// The entries offered (F1 switches).
    pub offer: Offer,
    /// The run is Endless Arena (one player, no seats).
    pub solo: bool,
    /// Endless Arena's best: waves cleared (kept in `records`).
    pub best_wave: u32,
    /// `endless.ini` (None: not kept).
    pub records: Option<PathBuf>,
    /// Chapter Select's list (the host fills it while the screen is open).
    pub chapters: Vec<Entry>,
    /// A chapter picked to play: (chapter, difficulty); the host takes it.
    pub chapter_pick: Option<(u8, Option<Level>)>,
    chap: Option<ChapterScreen>,
    /// The title's main menu was up at the last frame.
    pub at_title: bool,
    /// The run on has been past the title screen (in the game).
    left_title: bool,
    /// The game's title task ran in the last frame.
    in_title_now: bool,
    /// Online: the tags show the players' names.
    pub online_names: bool,
    /// The co-op screen's online entries: the player picked one (the game
    /// takes it).
    pub online_pick: Option<Item>,
    /// Gladiator's Trial: the game side, the pick card's input, the best
    /// run and where it is kept (`trial.ini`).
    pub trial: TrialHandle,
    /// The arena mix (places, weather, wave modifiers) of wave runs.
    pub mix: MixHandle,
    pub mix_opts: MixOpts,
    /// Team Fights: the game side, and the setup last chosen.
    pub teams: TeamHandle,
    pub team_setup: TeamSetup,
    /// Each player's side for the run just chosen.
    pub sides: [u8; 4],
    picker: crate::trial_card::Picker,
    /// A movie is playing (no fight overlays then).
    movie: bool,
    pub trial_best: u32,
    pub trial_records: Option<PathBuf>,
    /// The run is a Trial.
    trial_run: bool,
    /// Online: this PC's player (0..3) while a shared game runs.
    pub online_me: Option<usize>,
    /// Online: what this player asks of the pick card (goes out with their
    /// input, see `trial_card::Picker::online`).
    pub trial_ask: u16,
    /// The game's pause menu is up (the host says): the pick card lets the
    /// buttons through, or nobody could close it.
    pub paused: bool,
    trial_log: bool,
    /// Arena Maker's own screens are up in place of this one.
    pub maker_up: bool,
    /// The run is an arena of its own (made, tried or played).
    maker_run: bool,
    /// The assign screen for a made arena began the game.
    pub maker_begin: bool,
    /// The editor asked to be back on the title (the host does it).
    pub end_maker: bool,
    /// Boss Rush, and the difficulty the game is on (the host fills it
    /// while a rush is on).
    pub rush: crate::boss_rush::BossRush,
    pub level: Option<Level>,
    /// Weekly Challenge, and whether any cheat is on (the host says:
    /// F1's and the debug panel's).
    pub weekly: crate::weekly::Weekly,
    pub cheating: bool,
    /// Its end card was left: its page comes up once the title is back.
    weekly_back: bool,
}

/// Endless Arena's best wave from `endless.ini`.
pub fn read_best(path: &std::path::Path) -> u32 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| {
            t.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == "best_wave").then(|| v.trim().parse().ok()).flatten()
            })
        })
        .unwrap_or(0)
}

impl CoopMenu {
    /// Installs the game-side hooks (inert until enabled / a mode starts).
    pub fn new(m: &mut Machine, enabled: bool) -> CoopMenu {
        let title = coop_title::install(m);
        title.lock().unwrap_or_else(|e| e.into_inner()).enabled = enabled;
        let modes = coop_modes::install(m);
        let debug = sor_machine::debug::install(m);
        let stats = coop_stats::install(m);
        let look = coop_look::install(m);
        coop_look::lock(&look).parts = coop_look::AGRIPPA_ARMOUR;
        let trial = trial::install(m, modes.clone());
        let mix = arena_mix::install(m, modes.clone());
        let teams = team_fights::install(m);
        let (tips, _) = sor_machine::arena_tips::install(m);
        CoopMenu {
            tips,
            arena_tips_shown: false,
            trial,
            mix,
            mix_opts: MixOpts::default(),
            teams,
            team_setup: TeamSetup::default(),
            sides: [team_fights::RED; 4],
            picker: crate::trial_card::Picker::default(),
            movie: false,
            trial_best: 0,
            trial_records: None,
            trial_run: false,
            online_me: None,
            trial_ask: 0,
            paused: false,
            trial_log: std::env::var_os("SOR_TRIAL_LOG").is_some(),
            maker_up: false,
            maker_run: false,
            maker_begin: false,
            end_maker: false,
            rush: crate::boss_rush::BossRush::new(sor_machine::boss_rush::install(m)),
            level: None,
            weekly: crate::weekly::Weekly::new(),
            cheating: false,
            weekly_back: false,
            stats,
            look,
            names: Default::default(),
            colours: [0; 4],
            chars: [0; 4],
            gear: [[0; 3]; 4],
            extras: Extras::default(),
            results: None,
            results_seq: 0,
            offer: Offer { coop: enabled, ..Offer::default() },
            solo: false,
            best_wave: 0,
            records: None,
            chapters: Vec::new(),
            chapter_pick: None,
            chap: None,
            at_title: false,
            left_title: false,
            in_title_now: false,
            online_names: false,
            online_pick: None,
            title,
            modes,
            debug,
            fonts: Fonts::new(),
            open: false,
            cursor: 0,
            prev: 0,
            in_run: false,
            session: false,
            view: View::None,
            painted: None,
            shown: false,
            assign: None,
            chosen: None,
        }
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.title.lock().unwrap_or_else(|e| e.into_inner()).enabled = on;
        if !on {
            self.open = false;
        }
    }

    /// The entries offered; the title line is on when any is (or the
    /// online host's start goes through it: `starting`).
    pub fn set_offer(&mut self, offer: Offer, starting: bool) {
        self.offer = offer;
        MORE_MODES.store(offer.solo(), Ordering::Relaxed);
        self.set_enabled(offer.any() || starting);
    }

    /// The endless record file (and the best kept there).
    pub fn set_records(&mut self, path: PathBuf) {
        self.best_wave = read_best(&path);
        self.records = Some(path);
    }

    /// Gladiator's Trial's record file.
    pub fn set_trial_records(&mut self, path: PathBuf) {
        self.trial_best = crate::trial_card::read_best(&path);
        trial::lock(&self.trial).best = self.trial_best;
        self.trial_records = Some(path);
    }

    /// The Trial's pick card is up (it wants every device's buttons).
    pub fn trial_picking(&self) -> bool {
        let s = trial::lock(&self.trial);
        s.on && s.picking
    }

    /// Other players may sit down (a co-op mode, not Endless Arena).
    pub fn arms_seats(&self) -> bool {
        self.session && !self.solo
    }

    /// A chapter is being played: the screen closes.
    pub fn close_for_chapter(&mut self) {
        self.open = false;
        self.chap = None;
        self.assign = None;
        self.title.lock().unwrap_or_else(|e| e.into_inner()).hold = false;
    }

    pub fn mode(&self) -> Mode {
        self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode
    }

    /// Before a tick. `pad`: the merged player-1 input (keyboard and pad);
    /// `pointer`: the mouse in the window, 0..1 of the window. Returns true
    /// while the screen takes the input (the game gets none).
    /// `devices`: every controller and the keyboard with their buttons this
    /// frame (for the assign screen).
    pub fn before_frame(&mut self, pad: &PadInput, pointer: Option<(f32, f32)>, moved: bool, clicked: bool, p2_seated: bool, devices: &[DevIn]) -> bool {
        let (chosen, line, cheats_line, at_main) = {
            let mut t = self.title.lock().unwrap_or_else(|e| e.into_inner());
            let in_title = std::mem::take(&mut t.in_title);
            self.in_title_now = in_title;
            if !in_title && self.in_run {
                // Past the title (in the game): from now on the title
                // coming back means the run is over.
                self.left_title = true;
            }
            (std::mem::take(&mut t.chosen), t.line, t.cheats_line, std::mem::take(&mut t.at_main))
        };
        let words: Vec<(Line, &'static str)> = [(line, title_word()), (cheats_line, "Cheats")].into_iter().filter_map(|(l, w)| l.map(|l| (l, w))).collect();
        self.at_title = at_main;
        // A run is over once the title's menu is back.
        if at_main && self.in_run && self.left_title {
            self.end_run();
        }
        if !at_main && self.session && !self.in_run {
            self.in_run = true;
        }
        if chosen {
            self.open = true;
            self.cursor = 0;
            self.prev = pad.buttons;
            println!("reforged: co-op menu opened");
        }
        if self.open && !at_main {
            self.open = false;
            self.maker_up = false;
        }
        if at_main && std::mem::take(&mut self.weekly_back) && self.offer.weekly {
            self.open = true;
            self.weekly.show();
        }
        self.weekly.open &= self.open;
        let mut take = false;
        if self.open && self.maker_up && self.assign.is_none() {
            // Arena Maker's screens have the input (`crate::arena_editor`).
            take = true;
            self.prev = pad.buttons;
        } else if self.open && self.weekly.open {
            take = true;
            self.prev = pad.buttons;
            if self.weekly.page_frame(pad.buttons, pointer, moved, clicked) == Some(crate::weekly::Pick::Fight) {
                self.start_weekly();
            }
        } else if self.open && self.chap.is_some() {
            take = true;
            let mut new = pad.buttons & !self.prev;
            self.prev = pad.buttons;
            let list = std::mem::take(&mut self.chapters);
            let mut ch = self.chap.take().expect("chapter screen");
            if let Some(i) = pointer.and_then(|p| chapter_hit(p, ch.top, list.len())) {
                if moved || clicked {
                    ch.cursor = i;
                }
                if clicked {
                    new |= btn::CROSS;
                }
            }
            match ch.step(&list, new) {
                Err(()) => println!("reforged: chapter select closed"),
                Ok(Some(p)) => {
                    println!("reforged: chapter {} picked on {}", p.0 + 1, level_label(p.1));
                    self.chapter_pick = Some(p);
                    self.chap = Some(ch);
                }
                Ok(None) => self.chap = Some(ch),
            }
            self.chapters = list;
        } else if self.open && self.assign.is_some() {
            take = true;
            self.prev = pad.buttons;
            let a = self.assign.as_mut().expect("assign");
            let need = a.need();
            let (mut begin, mut back) = (false, false);
            for d in devices {
                let old = a.prev.iter().find(|(x, _)| *x == d.dev).map_or(d.buttons, |p| p.1);
                let new = d.buttons & !old;
                let setup = (a.item == Item::TeamFights).then_some(&mut a.setup);
                let (b, k) = assign_step(&mut a.seats, d, new, need, setup);
                begin |= b;
                back |= k;
            }
            a.prev = devices.iter().map(|d| (d.dev, d.buttons)).collect();
            // A controller unplugged leaves its seat.
            a.seats.retain(|s| devices.iter().any(|d| d.dev == s.dev));
            if back {
                self.assign = None;
                println!("reforged: co-op assign screen closed");
            } else if begin {
                self.seats_taken();
            }
        } else if self.open {
            take = true;
            let new = pad.buttons & !self.prev;
            self.prev = pad.buttons;
            let items = self.offer.items();
            let n = items.len();
            self.cursor = self.cursor.min(n - 1);
            if new & btn::UP != 0 {
                self.cursor = (self.cursor + n - 1) % n;
            }
            if new & btn::DOWN != 0 {
                self.cursor = (self.cursor + 1) % n;
            }
            let mut confirm = new & (btn::CROSS | btn::START) != 0;
            if let Some(i) = pointer.and_then(|p| hit(p, n)) {
                if moved || clicked {
                    self.cursor = i;
                }
                confirm |= clicked;
            }
            if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
                self.close();
            } else if confirm {
                self.pick(items[self.cursor], devices);
            }
        }
        self.title.lock().unwrap_or_else(|e| e.into_inner()).hold = self.open;
        // Gladiator's Trial: the pick card takes player 1's buttons (and
        // every seated player's own device).
        self.trial_ask = 0;
        if self.online_names && self.session {
            // Online the shared game says whether the run is a Trial.
            self.trial_run = trial::lock(&self.trial).on;
        }
        if self.paused {
            // The game stands still behind its pause menu.
        } else if let (Some(me), true) = (self.online_me, self.trial_run && !self.open) {
            self.trial_ask = self.picker.online(&self.trial, me, pad.buttons, pointer, moved, clicked);
            take |= self.trial_ask != 0;
        } else if self.trial_run && !self.open {
            let seats = self.chosen;
            take |= self.picker.frame(&self.trial, pad.buttons, devices, seats.as_ref(), pointer, moved, clicked);
        }
        if self.in_run && self.rush.on() {
            take |= self.rush.frame(self.level, pad.buttons);
        }
        if self.in_run && self.weekly.on() {
            let (mine, home) = self.weekly.frame(pad.buttons, self.cheating, pointer, moved, clicked);
            take |= mine;
            if home {
                self.end_maker = true;
                self.weekly_back = true;
            }
            self.maker_sky(self.weekly.sky());
            arena_mix::lock(&self.mix).mods = self.weekly.mods();
        }
        self.extras_frame();
        let card = if self.trial_run && self.in_run {
            let s = trial::lock(&self.trial);
            match s.over {
                Some(w) => Some(View::TrialOver(w, self.trial_best)),
                None if self.paused => None,
                None => self.picker.view(&s, &self.colours, self.online_me.map(|me| (me, &self.names))).map(View::Trial),
            }
        } else {
            None
        };
        self.view = if let Some(c) = self.chap.as_ref().filter(|_| self.open) {
            View::Chapters(c.view(&self.chapters))
        } else if let Some(a) = self.assign.as_ref().filter(|_| self.open) {
            View::Assign(a.view())
        } else if self.open && self.maker_up {
            View::None
        } else if let Some(p) = self.weekly.page().filter(|_| self.open) {
            View::Weekly(p)
        } else if self.open {
            View::Screen(self.cursor, p2_seated)
        } else if self.session && self.weekly.way() {
            View::WeeklyWay(self.weekly.name())
        } else if at_main && !words.is_empty() {
            View::Word(words)
        } else if let Some(v) = card {
            v
        } else if let Some(c) = self.rush.card().filter(|_| self.in_run) {
            View::RushDone(c)
        } else if let Some(b) = self.rush.banner().filter(|_| self.in_run) {
            View::Rush(b)
        } else if let Some(c) = self.weekly.card().filter(|_| self.in_run) {
            View::WeeklyDone(c)
        } else if let Some(b) = self.weekly.banner().filter(|_| self.in_run) {
            View::WeeklyFight(b)
        } else if let Some((r, _)) = self.results.filter(|_| self.in_run) {
            View::Results(r)
        } else if self.in_run && self.mode() == Mode::Waves {
            let best = if self.trial_run { Some(self.trial_best) } else { self.solo.then_some(self.best_wave) };
            let lines = arena_mix::lock(&self.mix).banner();
            View::Banner(self.modes.lock().unwrap_or_else(|e| e.into_inner()).wave + 1, best, lines)
        } else if self.in_run && self.mode() == Mode::Versus {
            let m = self.modes.lock().unwrap_or_else(|e| e.into_inner());
            View::Versus(Score { score: m.score, fighters: m.fighters, round: m.round, result: m.round_result, match_winner: m.match_winner, ready: m.fighters >= 2 && m.round > 0 })
        } else if self.in_run && self.mode() == Mode::Teams {
            let t = team_fights::lock(&self.teams);
            View::Teams(TeamScore {
                score: t.score,
                standing: t.standing,
                round: t.round,
                left: t.left.div_ceil(team_fights::TICKS),
                result: t.result,
                match_winner: t.match_winner,
                ready: t.round > 0,
            })
        } else {
            View::None
        };
        // Quit from the pause menu plays the opening movie before the
        // title ends the run: no fight banner or score over it.
        if self.movie && matches!(self.view, View::Banner(..) | View::Versus(_) | View::Teams(_) | View::Rush(_) | View::WeeklyFight(_) | View::Results(_) | View::Trial(_) | View::TrialOver(..)) {
            self.view = View::None;
        }
        take
    }

    /// The game is playing a movie (set once a frame, before
    /// [`Self::before_frame`]).
    pub fn movie_on(&mut self, on: bool) {
        self.movie = on;
    }

    /// Rain or snow for the renderer (none outside a wave run).
    pub fn weather(&self) -> sor_render::precip::Weather {
        let s = arena_mix::lock(&self.mix);
        let on = s.on && self.in_run && (self.mode() == Mode::Waves || self.maker_run);
        match s.weather {
            arena_mix::Weather::Rain if on => sor_render::precip::Weather { kind: 1, strength: 1.0 },
            arena_mix::Weather::Snow if on => sor_render::precip::Weather { kind: 2, strength: 1.0 },
            _ => sor_render::precip::Weather::default(),
        }
    }

    /// Online: the game is over and its players are back in the lobby.
    pub fn online_over(&mut self) {
        self.end_run();
        self.open = false;
        self.maker_up = false;
    }

    /// A mode run ends: back to no mode, nothing kept but the records.
    fn end_run(&mut self) {
        self.in_run = false;
        self.left_title = false;
        self.session = false;
        self.solo = false;
        self.chosen = None;
        self.names = Default::default();
        self.online_names = false;
        self.results = None;
        if std::mem::take(&mut self.trial_run) {
            trial::lock(&self.trial).stop();
        }
        self.maker_run = false;
        self.rush.stop();
        self.weekly.stop();
        self.end_maker &= !self.weekly_back;
        arena_mix::lock(&self.mix).stop();
        team_fights::lock(&self.teams).stop();
        coop_stats::lock(&self.stats).reset();
        self.modes.lock().unwrap_or_else(|e| e.into_inner()).reset();
        self.debug.lock().unwrap_or_else(|e| e.into_inner()).start = None;
        println!("reforged: co-op mode over (back on the title)");
    }

    /// The title's Press Start screen is up: a mode run that went back to
    /// the title (pause menu, game over) is over, before its menu returns.
    pub fn title_press_seen(&mut self) {
        // A run just chosen (online: begun at Press Start) has not left
        // the title yet: it is starting, not over.
        // (Only when the game's title really ran: the PC title picture
        // can still show Press Start for a moment after another game
        // arrived, online.)
        if self.in_run && self.left_title && self.in_title_now {
            self.end_run();
        }
    }

    fn close(&mut self) {
        self.open = false;
        self.assign = None;
        self.chap = None;
        self.maker_up = false;
        self.weekly.open = false;
        println!("reforged: co-op menu closed");
    }

    /// Arena Maker: back to the list of modes.
    pub fn leave_maker(&mut self) {
        self.maker_up = false;
        self.prev = 0xffff;
    }

    /// Arena Maker: the title is back after a run: its list again.
    pub fn reopen_maker(&mut self) {
        self.open = true;
        self.maker_up = true;
        self.assign = None;
        self.prev = 0xffff;
        self.title.lock().unwrap_or_else(|e| e.into_inner()).hold = true;
    }

    /// Arena Maker, "Play together": who plays with what.
    pub fn assign_maker(&mut self, devices: &[DevIn]) {
        self.maker_begin = false;
        self.pick(Item::ArenaMaker, devices);
    }

    /// Begins with the seats of the assign screen.
    fn seats_taken(&mut self) {
        let Some(a) = self.assign.take() else { return };
        let mut chosen: Assign = [None; 4];
        self.names = Default::default();
        self.chars = [0; 4];
        self.gear = [[0; 3]; 4];
        self.team_setup = a.setup;
        for (k, s) in a.seats.iter().enumerate().take(4) {
            chosen[k] = Some(s.dev);
            self.names[k] = Some(s.name.clone());
            self.colours[k] = s.colour;
            self.chars[k] = s.ch;
            self.gear[k] = s.gear;
            self.sides[k] = s.team;
            println!("reforged: co-op player {} = {} ({})", k + 1, s.name, COLOURS[s.colour as usize % COLOURS.len()].0);
        }
        self.chosen = Some(chosen);
        if a.item == Item::ArenaMaker {
            self.maker_begin = true;
        } else {
            self.start(a.item);
        }
    }

    /// The play test: a second player with a controller that isn't there
    /// (player 2 stands still), and begins.
    pub fn test_seats(&mut self) -> bool {
        self.test_seats_n(2)
    }

    /// For the play test: the seats screen begins with `n` players (1:
    /// the keyboard alone; 2: and a test controller).
    pub fn test_seats_n(&mut self, n: usize) -> bool {
        let Some(a) = self.assign.as_mut().filter(|_| self.open) else { return false };
        let ghost = Device::Pad(crate::gamepad::Active::Sony(u64::MAX));
        a.seats = vec![Seat::new(Device::Keyboard, "Keyboard".into(), 0), Seat::new(ghost, "Test controller".into(), 1)];
        if n <= 1 {
            // Alone: player 1 on a device no one has, so the cards read
            // player 1's own buttons (the ones the test presses), not a
            // real keyboard's.
            let one = Device::Pad(crate::gamepad::Active::Sony(u64::MAX - 1));
            a.seats = vec![Seat::new(one, "Test controller".into(), 0)];
        }
        self.seats_taken();
        true
    }

    pub fn assigning(&self) -> bool {
        self.open && self.assign.is_some()
    }

    /// Online: the shared game is a made arena, or no longer is (every PC
    /// sees that in the game itself).
    pub fn maker_shared(&mut self, on: bool) {
        self.maker_run = on;
    }

    /// Arena Maker, "Play online": the lobby opens.
    pub fn host_maker(&mut self) {
        self.online_pick = Some(Item::HostOnline);
        self.close();
    }

    /// The run an arena was started for has ended.
    pub fn maker_over(&self) -> bool {
        !self.maker_run
    }

    /// Starts a new game in a made arena's place (the game side already
    /// has the arena, `sor_machine::arena_maker`).
    pub fn start_maker(&mut self, area: u16, scene: u8, together: bool) {
        if !together {
            self.solo = true;
            self.chosen = None;
            self.names = Default::default();
            self.colours = [0; 4];
        }
        self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Off;
        self.debug.lock().unwrap_or_else(|e| e.into_inner()).start =
            Some(sor_machine::debug::Place { area, scene: (scene != 0xff).then_some(scene as i16), ..Default::default() });
        self.maker_run = true;
        self.maker_up = false;
        self.maker_begin = false;
        self.assign = None;
        self.session = true;
        self.open = false;
        self.title.lock().unwrap_or_else(|e| e.into_inner()).pick_new_game = true;
        println!("reforged: arena maker: area {area:03x} starts");
    }

    /// Weekly Challenge: the week's fight begins.
    fn start_weekly(&mut self) {
        if let Some((area, scene)) = self.weekly.start() {
            self.start_maker(area, scene, false);
        }
    }

    /// The made arena's weather, footing included (every frame: it can be
    /// changed while the place is up).
    pub fn maker_sky(&mut self, sky: sor_machine::arena_file::Sky) {
        use sor_machine::arena_file::Sky;
        if !self.maker_run {
            return;
        }
        let mut s = arena_mix::lock(&self.mix);
        (s.on, s.places_on, s.weather_on, s.modifiers_on) = (true, false, false, false);
        s.weather = match sky {
            Sky::Clear => arena_mix::Weather::Clear,
            Sky::Rain => arena_mix::Weather::Rain,
            Sky::Snow => arena_mix::Weather::Snow,
        };
    }

    fn pick(&mut self, item: Item, devices: &[DevIn]) {
        if !item.ready() {
            return;
        }
        if item == Item::Back {
            return self.close();
        }
        if item == Item::Chapters {
            self.chap = Some(ChapterScreen::default());
            println!("reforged: chapter select opened");
            return;
        }
        if item == Item::Weekly {
            return self.weekly.show();
        }
        if item == Item::ArenaMaker && !self.maker_up {
            self.maker_up = true;
            return;
        }
        if matches!(item, Item::Endless | Item::BossRush) {
            // One player with every device as usual: no seats to pick.
            self.solo = true;
            self.chosen = None;
            self.names = Default::default();
            self.colours = [0; 4];
            return self.start(item);
        }
        if matches!(item, Item::HostOnline | Item::JoinOnline) {
            self.online_pick = Some(item);
            self.close();
            return;
        }
        // Who plays with what. The device that picked (its confirm still
        // held) sits down as player 1.
        let mut seats = Vec::new();
        if let Some(d) = devices.iter().find(|d| d.buttons & (btn::CROSS | btn::START) != 0) {
            seats.push(Seat::new(d.dev, d.name.clone(), 1));
            fix_row(&mut seats[0], 0, item == Item::TeamFights);
        }
        let prev = devices.iter().map(|d| (d.dev, d.buttons)).collect();
        self.assign = Some(AssignScreen { item, seats, prev, setup: self.team_setup });
        println!("reforged: co-op assign screen for {}", item.name());
    }

    /// A perf test's fight (`SOR_PERF_FIGHT`): Endless Arena's waves from the
    /// area being played, no title and no best score kept.
    pub fn perf_fight(&mut self) {
        self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Waves;
        self.session = true;
        self.in_run = true;
    }

    fn start(&mut self, item: Item) {
        match item {
            Item::Back | Item::HostOnline | Item::JoinOnline | Item::Chapters | Item::ArenaMaker | Item::Weekly => return self.close(),
            Item::Trial => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Waves;
                self.debug.lock().unwrap_or_else(|e| e.into_inner()).start =
                    Some(sor_machine::debug::Place { area: WAVES_AREA, ..Default::default() });
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
                let mut s = trial::lock(&self.trial);
                s.best = self.trial_best;
                s.start(seed);
                self.trial_run = true;
            }
            Item::BossRush => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Off;
                let at = self.rush.start();
                self.debug.lock().unwrap_or_else(|e| e.into_inner()).start = Some(at);
            }
            Item::Story => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Off;
            }
            Item::Survive | Item::Endless => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Waves;
                self.debug.lock().unwrap_or_else(|e| e.into_inner()).start =
                    Some(sor_machine::debug::Place { area: WAVES_AREA, ..Default::default() });
            }
            Item::TeamFights => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Teams;
                let mut t = team_fights::lock(&self.teams);
                t.start(self.team_setup.place, self.team_setup.size, self.sides);
                let p = t.place();
                self.debug.lock().unwrap_or_else(|e| e.into_inner()).start =
                    Some(sor_machine::debug::Place { area: p.area, scene: (p.scene != 0xff).then_some(p.scene as i16), ..Default::default() });
            }
            Item::Versus => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Versus;
                self.debug.lock().unwrap_or_else(|e| e.into_inner()).start =
                    Some(sor_machine::debug::Place { area: WAVES_AREA, ..Default::default() });
            }
        }
        // Wave runs: the arena mix with the F1 switches.
        if matches!(item, Item::Trial | Item::Survive | Item::Endless) && self.mix_opts.any() {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64 ^ 0x5bd1_e995);
            let mut s = arena_mix::lock(&self.mix);
            s.places_on = self.mix_opts.places;
            s.weather_on = self.mix_opts.weather;
            s.modifiers_on = self.mix_opts.modifiers;
            s.places = arena_mix::PLACES.to_vec();
            s.test_env();
            s.start(seed);
        } else {
            arena_mix::lock(&self.mix).stop();
        }
        self.session = true;
        self.open = false;
        self.title.lock().unwrap_or_else(|e| e.into_inner()).pick_new_game = true;
        println!("reforged: co-op {} starts", item.name());
    }

    /// Once a frame: kills counting, the kills card, armour colours.
    fn extras_frame(&mut self) {
        // Wave runs start in the story's first arena: its tutorial boxes
        // stay closed there (F1 > Extras can show them).
        self.tips.set(self.in_run && !self.arena_tips_shown && (matches!(self.mode(), Mode::Waves | Mode::Teams) || self.maker_run));
        let players = self.names.iter().filter(|n| n.is_some()).count().max(1) as u8;
        let (seq, last, total) = {
            let mut st = coop_stats::lock(&self.stats);
            // Online, every PC counts the same way (the counts are part
            // of the shared game state that rollbacks keep in step).
            st.enabled = self.in_run || self.online_names;
            (st.last_seq, st.last, st.total)
        };
        if seq != self.results_seq {
            self.results_seq = seq;
            if self.extras.kills && self.in_run && !matches!(self.mode(), Mode::Versus | Mode::Teams) {
                if let Some(kills) = last {
                    self.results = Some((Results { kills, total, players, colours: self.colours }, RESULTS_TICKS));
                }
            }
        }
        // Endless Arena: the best run, kept as soon as it grows.
        if self.solo && self.in_run && self.mode() == Mode::Waves {
            let cleared = self.modes.lock().unwrap_or_else(|e| e.into_inner()).wave;
            if cleared > self.best_wave {
                self.best_wave = cleared;
                if let Some(p) = &self.records {
                    let text = format!("# Endless Arena (title > More Modes): most waves cleared in one run\nbest_wave = {cleared}\n");
                    if let Err(e) = std::fs::write(p, text) {
                        eprintln!("reforged: {}: {e}", p.display());
                    }
                }
                println!("reforged: endless arena best: {cleared} waves");
            }
        }
        // Debug (SOR_TRIAL_LOG=1): what the Trial and the arena mix did
        // (online, frames played again say it again).
        let mut log = std::mem::take(&mut trial::lock(&self.trial).log);
        log.append(&mut arena_mix::lock(&self.mix).log);
        for l in log {
            if self.trial_log {
                println!("reforged: {l}");
            }
        }
        // Gladiator's Trial: its best run, kept as soon as it grows.
        if self.trial_run && self.in_run {
            let cleared = trial::lock(&self.trial).wave;
            if cleared > self.trial_best {
                self.trial_best = cleared;
                trial::lock(&self.trial).best = cleared;
                if let Some(p) = &self.trial_records {
                    crate::trial_card::write_best(p, cleared);
                }
                println!("reforged: gladiator's trial best: {cleared} waves");
            }
        }
        if let Some((_, t)) = self.results.as_mut() {
            *t = t.saturating_sub(1);
        }
        if self.results.is_some_and(|(_, t)| t == 0) || !self.extras.kills {
            self.results = None;
        }
        // Online the colours come from the lobby alone, the same on every
        // PC: drawing a tinted part leaves traces in the game's memory, so
        // one PC with colours and one without no longer matched.
        let on = if self.online_names { true } else { self.in_run && self.extras.colours };
        let sides = self.team_sides();
        let mut lk = coop_look::lock(&self.look);
        for k in 0..4 {
            lk.colour[k] = if let Some(s) = sides {
                // Team Fights: always, or nobody knows who is who.
                Some(TEAM_RGB[s[k] as usize & 1])
            } else if on && self.names[k].is_some() { colour_rgb(self.colours[k]) } else { None };
        }
    }

    /// Name tags this frame: (player 0..3, name, colour), while a run is
    /// on with two or more players and the option is on.
    pub fn tags(&self) -> Vec<(usize, String, Rgba)> {
        let n = self.names.iter().filter(|n| n.is_some()).count();
        let sides = self.team_sides();
        if !self.in_run || !self.extras.tags || n < 2 && sides.is_none() {
            return Vec::new();
        }
        (0..4)
            .filter(|&k| self.names[k].is_some())
            .map(|k| {
                let tag = match (&self.names[k], self.online_names) {
                    (Some(n), true) => n.clone(),
                    _ => format!("P{}", k + 1),
                };
                (k, tag, sides.map_or(colour_rgba(self.colours[k]), |s| team_rgba(s[k])))
            })
            .collect()
    }

    /// Team Fights on: each player's side.
    fn team_sides(&self) -> Option<[u8; 4]> {
        (self.in_run && self.mode() == Mode::Teams).then(|| team_fights::lock(&self.teams).team)
    }

    /// Team Fights: a mark over every computer fighter in their team's
    /// colour: (the character, colour).
    pub fn team_marks(&self) -> Vec<(u32, Rgba)> {
        if self.team_sides().is_none() {
            return Vec::new();
        }
        team_fights::lock(&self.teams).made.iter().map(|&(w, t)| (w, team_rgba(t))).collect()
    }

    /// A mode run (started from here or online) is on.
    /// For the play test: (More Modes screen open, a mode run on, wave
    /// number, what is drawn over the game).
    pub fn test_state(&self) -> (bool, bool, u32, &'static str) {
        // Boss Rush: the number of the boss being fought.
        let wave = match self.rush.boss_no().or_else(|| self.weekly.wave()) {
            Some(n) => n,
            None => self.modes.lock().unwrap_or_else(|e| e.into_inner()).wave,
        };
        let view = match &self.view {
            View::None => "none",
            View::Word(_) => "title words",
            View::Screen(..) => "modes screen",
            View::Banner(..) => "wave banner",
            View::Chapters(_) => "chapter select",
            View::Versus(_) => "versus score",
            View::Teams(_) => "team score",
            View::Assign(_) => "assign screen",
            View::Results(_) => "kills card",
            View::Rush(_) => "boss rush banner",
            View::RushDone(_) => "boss rush card",
            View::Weekly(_) => "weekly page",
            View::WeeklyWay(_) => "weekly way",
            View::WeeklyFight(_) => "weekly banner",
            View::WeeklyDone(_) => "weekly card",
            View::Trial(_) => "trial pick card",
            View::TrialOver(..) => "trial over card",
        };
        (self.open, self.in_run, wave, view)
    }

    /// For the play test: the More Modes screen is open and its cursor
    /// is now on the line named `name` (any case).
    pub fn test_select(&mut self, name: &str) -> bool {
        if !self.open || self.assign.is_some() || self.chap.is_some() {
            return false;
        }
        let items = self.offer.items();
        let Some(i) = items.iter().position(|it| it.name().eq_ignore_ascii_case(name)) else { return false };
        self.cursor = i;
        true
    }

    /// For the play test: a Team Fights round is decided (the score).
    pub fn test_team_over(&self) -> Option<[u8; 2]> {
        let t = team_fights::lock(&self.teams);
        (self.in_run && t.phase == team_fights::Phase::Over).then_some(t.score)
    }

    /// For the play test: the title's More Modes line is on screen (and
    /// whether the cursor is on it).
    pub fn test_title_line(&self) -> Option<bool> {
        self.title.lock().unwrap_or_else(|e| e.into_inner()).line.map(|l| l.lit)
    }

    pub fn running(&self) -> bool {
        self.in_run
    }

    /// The debug start a mode armed has been used up (or none was armed).
    pub fn start_settled(&self) -> bool {
        self.debug.lock().unwrap_or_else(|e| e.into_inner()).settled()
    }

    /// Online, host: starts lobby mode `mode` (0 Story, 1 Survive, 2
    /// Fight Each Other, 5 Team Fights: `team_setup` and `sides` set
    /// before) as a new game on this PC; the players' names and
    /// colours come from the lobby.
    pub fn start_online(&mut self, mode: u8, names: &[String], colours: &[u8], chars: &[u8], gear: &[[u8; 3]]) {
        self.online_seats(names, colours, chars, gear);
        self.title.lock().unwrap_or_else(|e| e.into_inner()).enabled = true;
        let item = match mode {
            1 => Item::Survive,
            2 => Item::Versus,
            crate::online_lobby::MODE_TEAMS => Item::TeamFights,
            crate::online_lobby::MODE_TRIAL => Item::Trial,
            _ => Item::Story,
        };
        self.chosen = None;
        self.start(item);
    }

    /// Online: the players' names and colours (tags, armour, kills card),
    /// and a co-op run on (it ends back on the title).
    pub fn online_seats(&mut self, names: &[String], colours: &[u8], chars: &[u8], gear: &[[u8; 3]]) {
        self.names = Default::default();
        for k in 0..4 {
            self.names[k] = names.get(k).cloned();
            self.colours[k] = colours.get(k).copied().unwrap_or(0);
            self.chars[k] = chars.get(k).copied().unwrap_or(0);
            self.gear[k] = gear.get(k).copied().unwrap_or([0; 3]);
        }
        self.online_names = true;
        self.session = true;
    }

    pub fn word_shown(&self) -> bool {
        matches!(self.view, View::Word(_))
    }

    /// A new canvas when the view changed: (canvas, x, y). `menu`: the
    /// game's 4:3 menu area in window pixels.
    pub fn paint(&mut self, w: u32, h: u32, menu: [f32; 4]) -> Option<(Canvas, u32, u32)> {
        let tag = match &self.view {
            View::None => 0,
            View::Word(ls) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                ls.hash(&mut h);
                0x1000_0000 | (h.finish() as u32 & 0x0fff_ffff)
            }
            View::Screen(c, s) => 100 + *c as u32 * 2 + *s as u32,
            View::Banner(n, b, lines) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (n, b, lines).hash(&mut h);
                0x2000_0000 | (h.finish() as u32 & 0x0fff_ffff)
            }
            View::Chapters(v) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.hash(&mut h);
                0x1000_0000 | (h.finish() as u32 & 0x0fff_ffff)
            }
            View::Versus(v) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.hash(&mut h);
                0x8000_0000 | (h.finish() as u32 & 0x3fff_ffff)
            }
            View::Teams(v) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.hash(&mut h);
                0x8000_0000 | (h.finish() as u32 & 0x3fff_ffff)
            }
            View::Assign(a) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                a.hash(&mut h);
                0x4000_0000 | (h.finish() as u32 & 0x3fff_ffff)
            }
            View::Results(r) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                r.hash(&mut h);
                0x2000_0000 | (h.finish() as u32 & 0x1fff_ffff)
            }
            View::Rush(b) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                b.hash(&mut h);
                0x2000_0000 | (h.finish() as u32 & 0x1fff_ffff)
            }
            View::RushDone(v) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.hash(&mut h);
                0x2000_0000 | (h.finish() as u32 & 0x1fff_ffff)
            }
            View::Weekly(_) | View::WeeklyWay(_) | View::WeeklyFight(_) | View::WeeklyDone(_) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                match &self.view {
                    View::Weekly(v) => (0, v).hash(&mut h),
                    View::WeeklyWay(v) => (1, v).hash(&mut h),
                    View::WeeklyFight(v) => (2, v).hash(&mut h),
                    View::WeeklyDone(v) => (3, v).hash(&mut h),
                    _ => {}
                }
                0x3000_0000 | (h.finish() as u32 & 0x0fff_ffff)
            }
            View::Trial(v) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.hash(&mut h);
                0x0800_0000 | (h.finish() as u32 & 0x07ff_ffff)
            }
            View::TrialOver(w, b) => 0x0400_0000 | ((*w & 0x1fff) << 13) | (*b).min(0x1fff),
        };
        let key = (w, h, menu.map(|v| v as i32), tag);
        self.shown = self.view != View::None;
        if self.painted == Some(key) {
            return None;
        }
        self.painted = Some(key);
        Some(match &self.view {
            View::None => (Canvas::new(1, 1), 0, 0),
            View::Word(ls) => paint_word(&self.fonts, menu, ls),
            View::Screen(c, s) => (paint_screen(&self.fonts, w, h, &self.offer.items(), *c, *s), 0, 0),
            View::Banner(n, b, lines) => paint_banner(&self.fonts, w, h, *n, *b, lines),
            View::Chapters(v) => (paint_chapters(&self.fonts, w, h, v), 0, 0),
            View::Versus(v) => paint_versus(&self.fonts, w, h, *v),
            View::Teams(v) => paint_teams(&self.fonts, w, h, *v),
            View::Assign(a) => (paint_assign(&self.fonts, w, h, a), 0, 0),
            View::Results(r) => paint_results(&self.fonts, w, h, *r),
            View::Rush(b) => crate::boss_rush::paint_banner(&self.fonts, w, h, b),
            View::RushDone(v) => (crate::boss_rush::paint_card(&self.fonts, w, h, v), 0, 0),
            View::Weekly(v) => (crate::weekly::paint_page(&self.fonts, w, h, v), 0, 0),
            View::WeeklyWay(n) => (crate::weekly::paint_way(&self.fonts, w, h, n), 0, 0),
            View::WeeklyFight(b) => crate::weekly::paint_banner(&self.fonts, w, h, b),
            View::WeeklyDone(v) => (crate::weekly::paint_card(&self.fonts, w, h, v), 0, 0),
            View::Trial(v) => (crate::trial_card::paint(&self.fonts, w, h, v), 0, 0),
            View::TrialOver(n, b) => {
                let (head, sub) = crate::trial_card::over_text(*n, *b);
                paint_over(&self.fonts, w, h, &head, &sub)
            }
        })
    }
}

// The co-op screen's layout, as shares of the window height (lines) and
// width (the column).
const HEAD_Y: f32 = 0.30;
const LIST_Y: f32 = 0.42;
const STEP: f32 = 0.062;

/// Header, first line and line step for `n` lines: the co-op screen's
/// own up to 6, closer together (and higher) with more.
fn layout(n: usize) -> (f32, f32, f32) {
    if n <= 6 {
        (HEAD_Y, LIST_Y, STEP)
    } else {
        (0.2, 0.31, (0.45 / n as f32).min(STEP))
    }
}

/// The item under a pointer at `p` (0..1 of the window), of `n` lines.
fn hit(p: (f32, f32), n: usize) -> Option<usize> {
    if !(0.3..=0.7).contains(&p.0) {
        return None;
    }
    let (_, list_y, step) = layout(n);
    let i = ((p.1 - list_y) / step).round();
    (i >= 0.0 && (i as usize) < n && (p.1 - (list_y + i * step)).abs() < step * 0.45).then_some(i as usize)
}

// Chapter Select's layout (shares of the window height).
const CH_LIST_Y: f32 = 0.27;
const CH_STEP: f32 = 0.06;

/// The chapter row under a pointer (index into the whole list).
fn chapter_hit(p: (f32, f32), top: usize, n: usize) -> Option<usize> {
    if !(0.15..=0.85).contains(&p.0) {
        return None;
    }
    let i = ((p.1 - CH_LIST_Y) / CH_STEP).round();
    if i < 0.0 || (p.1 - (CH_LIST_Y + i * CH_STEP)).abs() > CH_STEP * 0.45 {
        return None;
    }
    let k = top + i as usize;
    (i < CHAPTER_ROWS as f32 && k < n).then_some(k)
}

pub(crate) fn shadowed(c: &mut Canvas, f: &Fonts, face: Face, size: f32, cx: f32, y: f32, t: &str, col: Rgba) {
    let o = (size * 0.06).max(1.0);
    c.text_centred(f, face, size, cx + o, y + o, t, SHADOW);
    c.text_centred(f, face, size, cx, y, t, col);
}

fn paint_screen(f: &Fonts, w: u32, h: u32, items: &[Item], cursor: usize, p2: bool) -> Canvas {
    let (head_y, list_y, step) = layout(items.len());
    let solo = items.iter().any(|i| matches!(i, Item::Endless | Item::Weekly | Item::Chapters | Item::BossRush | Item::Trial | Item::ArenaMaker | Item::TeamFights));
    let solo_only = items.iter().any(|i| matches!(i, Item::Endless | Item::Weekly | Item::Chapters | Item::BossRush));
    let coop = items.contains(&Item::Story);
    let head = if solo { "More Modes" } else { "Co-op" };
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    // A screen of its own: the title's list is hidden under it (game.rs)
    // and only a hint of the backdrop shows at the sides.
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - 0.5) / 0.5).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.99 - 0.12 * t * t]
    });
    let cx = wf / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.075, cx, hf * head_y, head, GOLD);
    let rule = hf * head_y + hf * 0.03;
    c.line((cx - hf * 0.22, rule), (cx + hf * 0.22, rule), (hf * 0.002).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.6]);
    let cursor = cursor.min(items.len().saturating_sub(1));
    for (i, item) in items.iter().enumerate() {
        let lit = i == cursor;
        let y = hf * (list_y + step * i as f32) + hf * 0.015;
        // Solo and co-op entries: a small label left of each group's first.
        let group = match item {
            Item::Endless | Item::Weekly | Item::Chapters | Item::BossRush if i == 0 && coop => Some("Solo"),
            Item::Trial if coop || solo_only => Some("Trial"),
            Item::ArenaMaker => Some("Build"),
            Item::Story if solo => Some("Co-op"),
            _ => None,
        };
        if let Some(g) = group {
            shadowed(&mut c, f, Face::Belleza, hf * 0.026, cx - hf * 0.42, y, g, [GOLD[0], GOLD[1], GOLD[2], 0.75]);
        }
        let size = hf * if lit { 0.046 } else { 0.04 };
        let col = if !item.ready() { OFF } else if lit { LIT } else { DIM };
        if lit {
            let tw = Canvas::measure(f, Face::Cinzel, size, item.name());
            let ry = y - size * 0.33;
            for s in [-1.0f32, 1.0] {
                let a = cx + s * (tw / 2.0 + hf * 0.02);
                let b = a + s * hf * 0.06;
                c.line((a.min(b), ry), (a.max(b), ry), (hf * 0.0025).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.8]);
            }
        }
        shadowed(&mut c, f, Face::Cinzel, size, cx, y, item.name(), col);
    }
    let note_y = hf * (list_y + step * items.len() as f32) + hf * 0.02;
    let item = items.get(cursor).copied().unwrap_or(Item::Back);
    shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, note_y, item.blurb(), NOTE);
    if matches!(item, Item::Story | Item::Survive | Item::Versus | Item::TeamFights) {
        let p2_text = if p2 { "Player 2 is ready" } else { "Next: choose who plays with which controller or the keyboard" };
        shadowed(&mut c, f, Face::Belleza, hf * 0.028, cx, hf * 0.9, p2_text, if p2 { GOLD } else { DIM });
    }
    c
}

/// The added words ("Co-op", "Cheats") where the game would draw lines
/// of its list (the game's lines sit at 159 + 9.35 i of 255 rows of its
/// menu picture).
fn paint_word(f: &Fonts, menu: [f32; 4], ls: &[(Line, &'static str)]) -> (Canvas, u32, u32) {
    let [mx, my, mw, mh] = menu;
    let size = mh * 0.046;
    let cw = (mw * 0.5).max(1.0);
    let ch = (size * 1.6).max(1.0);
    let centre = |l: &Line| my + mh * (159.0 + 9.35 * l.index as f32) / 255.0;
    let first = ls.iter().map(|(l, _)| centre(l)).fold(f32::MAX, f32::min);
    let last = ls.iter().map(|(l, _)| centre(l)).fold(f32::MIN, f32::max);
    let x = mx + (mw - cw) / 2.0;
    let y = first - ch / 2.0;
    let total = (last - first + ch).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, total.ceil() as u32);
    for (l, w) in ls {
        let col = if l.lit { rgb(0xf2ecdc, 1.0) } else { rgb(0xf2ecdc, 0.5) };
        let cy = centre(l) - first + ch / 2.0;
        shadowed(&mut c, f, Face::Cinzel, size, cw / 2.0, cy + size * 0.35, w, col);
    }
    (c, x.max(0.0) as u32, y.max(0.0) as u32)
}

/// Survive Together's banner, top middle: the wave being fought.
fn paint_banner(f: &Fonts, w: u32, h: u32, wave: u32, best: Option<u32>, lines: &[String]) -> (Canvas, u32, u32) {
    let hf = h as f32;
    let cw = (hf * 0.9).min(w as f32).max(1.0);
    let line = hf * 0.07;
    let small = line * 0.42;
    let top = if best.is_some() { line * 1.5 } else { line };
    let ch = (top + lines.len() as f32 * small + if lines.is_empty() { 0.0 } else { small * 0.4 }).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    shadowed(&mut c, f, Face::Cinzel, line * 0.55, cw / 2.0, line * 0.7, &format!("Wave {wave}"), GOLD);
    // Endless Arena: the best run under it.
    if let Some(b) = best {
        let t = if b == 0 { "Best: none yet".to_string() } else { format!("Best: {b} {}", if b == 1 { "wave" } else { "waves" }) };
        shadowed(&mut c, f, Face::Belleza, line * 0.34, cw / 2.0, line * 1.28, &t, NOTE);
    }
    // The arena mix: where, the weather, this wave's modifiers.
    for (i, l) in lines.iter().enumerate() {
        let col = if i == 0 { NOTE } else { DIM };
        shadowed(&mut c, f, Face::Belleza, line * 0.3, cw / 2.0, top + small * (i as f32 + 0.85), l, col);
    }
    let x = (w as f32 - cw) / 2.0;
    (c, x.max(0.0) as u32, (hf * 0.03) as u32)
}

/// Gladiator's Trial is over: the waves cleared and the best, high in the
/// middle (the game's own game over runs below it).
fn paint_over(f: &Fonts, w: u32, h: u32, head: &str, sub: &str) -> (Canvas, u32, u32) {
    let hf = h as f32;
    let cw = (hf * 1.1).min(w as f32).max(1.0);
    let line = hf * 0.07;
    let ch = (line * 1.9).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    c.rect_with(0.0, 0.0, cw, ch, |x, _| {
        let t = ((x - cw * 0.5) / (cw * 0.5)).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.75 * (1.0 - t * t)]
    });
    shadowed(&mut c, f, Face::Cinzel, line * 0.62, cw / 2.0, line * 0.85, head, GOLD);
    shadowed(&mut c, f, Face::Belleza, line * 0.38, cw / 2.0, line * 1.5, sub, NOTE);
    let x = (w as f32 - cw) / 2.0;
    (c, x.max(0.0) as u32, (hf * 0.12) as u32)
}

/// Chapter Select: the reached chapters, a page at a time, each with the
/// difficulty it will be played on (Left / Right change it).
fn paint_chapters(f: &Fonts, w: u32, h: u32, v: &ChapterView) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - 0.5) / 0.5).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.99 - 0.12 * t * t]
    });
    let cx = wf / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.065, cx, hf * 0.14, "Chapter Select", GOLD);
    let rule = hf * 0.17;
    c.line((cx - hf * 0.3, rule), (cx + hf * 0.3, rule), (hf * 0.002).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.6]);
    if v.rows.is_empty() {
        shadowed(&mut c, f, Face::Belleza, hf * 0.034, cx, hf * 0.42, "No chapters reached yet.", NOTE);
        shadowed(&mut c, f, Face::Belleza, hf * 0.028, cx, hf * 0.48, "Play the story: each chapter you reach opens here for its difficulty and every easier one.", DIM);
    }
    // Two columns: the chapter left, its difficulty right.
    let name_x = cx - hf * 0.62;
    let level_x = cx + hf * 0.5;
    for (k, (label, level, more)) in v.rows.iter().enumerate().skip(v.top).take(CHAPTER_ROWS) {
        let i = k - v.top;
        let lit = k == v.cursor;
        let y = hf * (CH_LIST_Y + CH_STEP * i as f32) + hf * 0.012;
        if lit {
            c.rect(name_x - hf * 0.03, y - hf * 0.04, (level_x - name_x) + hf * 0.24, hf * 0.054, [GOLD[0] * 0.3, GOLD[1] * 0.25, GOLD[2] * 0.15, 0.55]);
        }
        let mut s = hf * if lit { 0.036 } else { 0.032 };
        while s > hf * 0.02 && Canvas::measure(f, Face::Cinzel, s, label) > (level_x - name_x) - hf * 0.2 {
            s *= 0.92;
        }
        let o = (s * 0.06).max(1.0);
        c.text(f, Face::Cinzel, s, name_x + o, y + o, label, SHADOW);
        c.text(f, Face::Cinzel, s, name_x, y, label, if lit { LIT } else { DIM });
        let shown = if lit && *more { format!("\u{2039}  {level}  \u{203a}") } else { level.clone() };
        shadowed(&mut c, f, Face::Belleza, hf * 0.03, level_x, y, &shown, if lit { GOLD } else { DIM });
    }
    if v.rows.len() > CHAPTER_ROWS {
        let more = format!("{}-{} of {}", v.top + 1, (v.top + CHAPTER_ROWS).min(v.rows.len()), v.rows.len());
        shadowed(&mut c, f, Face::Belleza, hf * 0.024, cx, hf * (CH_LIST_Y + CH_STEP * CHAPTER_ROWS as f32), &more, DIM);
    }
    shadowed(&mut c, f, Face::Belleza, hf * 0.027, cx, hf * 0.86, "A chapter opens on the difficulty you reached it on and every easier one", NOTE);
    shadowed(&mut c, f, Face::Belleza, hf * 0.025, cx, hf * 0.91, "Up / Down: chapter   Left / Right: difficulty   Cross / Enter: play   Circle / Esc: back", DIM);
    c
}

/// The assign screen: four seats; each controller (or the keyboard) sits
/// down with Cross / A (Space), moves with Left / Right, leaves with
/// Circle / B (Esc); Start (Enter) begins.
fn paint_assign(f: &Fonts, w: u32, h: u32, a: &AssignView) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - 0.5) / 0.5).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.99 - 0.12 * t * t]
    });
    let cx = wf / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.06, cx, hf * 0.2, a.item.name(), GOLD);
    shadowed(&mut c, f, Face::Belleza, hf * 0.032, cx, hf * 0.26, "Choose who plays with what", NOTE);
    // Four cards side by side (16:9: they fit the width at any aspect).
    let cw = (wf * 0.8 / 4.0).min(hf * 0.42);
    let gap = cw * 0.08;
    let total = 4.0 * cw + 3.0 * gap;
    let ch = hf * 0.36;
    let top = hf * 0.34;
    for k in 0..4 {
        let x = cx - total / 2.0 + k as f32 * (cw + gap);
        let name = a.names[k].as_deref();
        let edge = if name.is_some() && a.item == Item::TeamFights { team_rgba(a.teams[k]) } else if name.is_some() { [GOLD[0], GOLD[1], GOLD[2], 0.9] } else { [OFF[0], OFF[1], OFF[2], 0.5] };
        c.rect(x, top, cw, ch, if name.is_some() { [0.16, 0.12, 0.07, 0.85] } else { [0.06, 0.05, 0.04, 0.7] });
        let t = (hf * 0.003).max(1.0);
        c.line((x, top), (x + cw, top), t, edge);
        c.line((x, top + ch), (x + cw, top + ch), t, edge);
        c.line((x, top), (x, top + ch), t, edge);
        c.line((x + cw, top), (x + cw, top + ch), t, edge);
        let mid = x + cw / 2.0;
        shadowed(&mut c, f, Face::Cinzel, hf * 0.042, mid, top + ch * 0.2, &format!("Player {}", k + 1), if name.is_some() { LIT } else { DIM });
        match name {
            Some(n) => {
                let mut size = hf * 0.032;
                while size > hf * 0.016 && Canvas::measure(f, Face::Belleza, size, n) > cw * 0.9 {
                    size *= 0.9;
                }
                shadowed(&mut c, f, Face::Belleza, size, mid, top + ch * 0.33, n, GOLD);
                let ci = a.colours[k];
                let size = a.setup.size.to_string();
                let col = colour_rgba(ci);
                // The rows: the highlighted one in gold between arrows.
                let teams = a.item == Item::TeamFights;
                let rows = rows_of(k, teams);
                let step = ch * if rows.len() > 5 { 0.074 } else { 0.085 };
                let y0 = top + ch * 0.44;
                for (i, &r) in rows.iter().enumerate() {
                    let y = y0 + step * i as f32;
                    let on = a.rows[k] == r;
                    let value = match r {
                        0 => COLOURS[ci as usize % COLOURS.len()].0,
                        1 => char_name(k, a.chars[k]),
                        ROW_TEAM => TEAM_NAMES[a.teams[k] as usize & 1],
                        ROW_SIZE => size.as_str(),
                        ROW_PLACE => a.setup.place_name(),
                        _ => {
                            let g = (r - 2) as usize;
                            GEAR_NAMES[g][a.gear[k][g] as usize % GEAR_NAMES[g].len()]
                        }
                    };
                    if on {
                        c.rect(x + cw * 0.04, y - step * 0.62, cw * 0.92, step * 0.82, [0.3, 0.22, 0.1, 0.55]);
                    }
                    let lx = x + cw * 0.08;
                    let size = hf * 0.019;
                    c.text(f, Face::Belleza, size, lx, y, ROWS[r as usize], if on { LIT } else { DIM });
                    let mut vsize = hf * 0.019;
                    let room = cw * 0.52;
                    while vsize > hf * 0.012 && Canvas::measure(f, Face::Belleza, vsize, value) > room {
                        vsize *= 0.92;
                    }
                    let vx = x + cw * 0.67;
                    shadowed(&mut c, f, Face::Belleza, vsize, vx, y, value, if on { GOLD } else { LIT });
                    if r == 0 || r == ROW_TEAM {
                        let col = if r == 0 { col } else { team_rgba(a.teams[k]) };
                        c.rect(x + cw * 0.3, y - step * 0.42, cw * 0.05, step * 0.5, [col[0], col[1], col[2], 0.95]);
                    }
                    if on {
                        shadowed(&mut c, f, Face::Belleza, size, x + cw * 0.41, y, "<", GOLD);
                        shadowed(&mut c, f, Face::Belleza, size, x + cw * 0.93, y, ">", GOLD);
                    }
                }
                shadowed(&mut c, f, Face::Belleza, hf * 0.016, mid, top + ch * 0.89, "Up / Down: row   Left / Right: change", DIM);
                shadowed(&mut c, f, Face::Belleza, hf * 0.016, mid, top + ch * 0.95, "L1 / R1 (Q / E): move   Circle / Esc: leave", DIM);
            }
            None => {
                shadowed(&mut c, f, Face::Belleza, hf * 0.026, mid, top + ch * 0.52, "Press Cross / A", NOTE);
                shadowed(&mut c, f, Face::Belleza, hf * 0.026, mid, top + ch * 0.62, "or Space to join", NOTE);
            }
        }
    }
    if a.item == Item::TeamFights {
        shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, hf * 0.745, &lineup_text(a), NOTE);
    }
    let need = if a.item == Item::Versus { 2 } else { 1 };
    let (text, col) = if a.ready {
        ("Press Start / Enter to begin".to_string(), GOLD)
    } else {
        (format!("Needs {need} player{}", if need == 1 { "" } else { "s" }), DIM)
    };
    shadowed(&mut c, f, Face::Cinzel, hf * 0.038, cx, hf * 0.8, &text, col);
    shadowed(&mut c, f, Face::Belleza, hf * 0.026, cx, hf * 0.87, "Circle / B or Esc with nobody seated: back", DIM);
    c
}

/// The kills card after a level: each player's kills this level (and the
/// run's total), top middle.
fn paint_results(f: &Fonts, w: u32, h: u32, r: Results) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let n = r.players.clamp(1, 4) as usize;
    let col_w = hf * 0.24;
    let cw = (col_w * n as f32 + hf * 0.1).max(hf * 0.6).min(wf).max(1.0);
    let ch = (hf * 0.26).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    c.rect(0.0, 0.0, cw, ch, [0.03, 0.02, 0.01, 0.72]);
    let t = (hf * 0.003).max(1.0);
    let edge = [GOLD[0], GOLD[1], GOLD[2], 0.8];
    c.line((0.0, t / 2.0), (cw, t / 2.0), t, edge);
    c.line((0.0, ch - t / 2.0), (cw, ch - t / 2.0), t, edge);
    let cx = cw / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.045, cx, ch * 0.2, "Level complete", GOLD);
    let best = r.kills.iter().take(n).copied().max().unwrap_or(0);
    for k in 0..n {
        let x = cx + (k as f32 - (n as f32 - 1.0) / 2.0) * col_w;
        let col = colour_rgba(r.colours[k]);
        shadowed(&mut c, f, Face::Cinzel, hf * 0.032, x, ch * 0.42, &format!("Player {}", k + 1), [col[0], col[1], col[2], 1.0]);
        let kc = if best > 0 && r.kills[k] == best { GOLD } else { LIT };
        let word = if r.kills[k] == 1 { "kill" } else { "kills" };
        shadowed(&mut c, f, Face::Cinzel, hf * 0.05, x, ch * 0.68, &format!("{} {word}", r.kills[k]), kc);
        shadowed(&mut c, f, Face::Belleza, hf * 0.024, x, ch * 0.87, &format!("{} in all", r.total[k]), DIM);
    }
    let x = (wf - cw) / 2.0;
    (c, x.max(0.0) as u32, (hf * 0.12) as u32)
}

/// Fight Each Other: the score top middle; a round's or the match's result
/// across the middle while the next round waits.
fn paint_versus(f: &Fonts, w: u32, h: u32, v: Score) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let cw = (hf * 1.3).min(wf).max(1.0);
    let ch = (hf * 0.62).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    let cx = cw / 2.0;
    let top = hf * 0.07;
    if v.ready {
        let size = hf * 0.05;
        let n = v.fighters.clamp(2, 4) as usize;
        if n == 2 {
            shadowed(&mut c, f, Face::Cinzel, size, cx, top, &format!("{}  \u{2013}  {}", v.score[0], v.score[1]), GOLD);
            let gap = hf * 0.16;
            shadowed(&mut c, f, Face::Cinzel, size * 0.6, cx - gap, top - size * 0.1, "Player 1", LIT);
            shadowed(&mut c, f, Face::Cinzel, size * 0.6, cx + gap, top - size * 0.1, "Player 2", LIT);
        } else {
            // Free-for-all: each player's rounds side by side.
            let step = hf * 0.2;
            for k in 0..n {
                let x = cx + (k as f32 - (n as f32 - 1.0) / 2.0) * step;
                shadowed(&mut c, f, Face::Cinzel, size * 0.5, x, top - size * 0.2, &format!("P{}", k + 1), LIT);
                shadowed(&mut c, f, Face::Cinzel, size, x, top + size * 0.75, &v.score[k].to_string(), GOLD);
            }
        }
        let ry = if n == 2 { top + size * 0.8 } else { top + size * 1.55 };
        shadowed(&mut c, f, Face::Belleza, size * 0.5, cx, ry, &format!("Round {}", v.round.max(1)), NOTE);
    } else {
        shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, top, "Waiting for a second player", NOTE);
    }
    let big = match (v.match_winner, v.result) {
        (Some(p), _) => Some(format!("Player {} wins the match!", p + 1)),
        (None, Some(Some(p))) => Some(format!("Player {} wins the round", p + 1)),
        (None, Some(None)) => Some("Nobody left standing: no point".to_string()),
        _ => None,
    };
    if let Some(t) = big {
        let size = hf * if v.match_winner.is_some() { 0.085 } else { 0.065 };
        shadowed(&mut c, f, Face::Cinzel, size, cx, ch * 0.62, &t, GOLD);
    }
    let x = (wf - cw) / 2.0;
    (c, x.max(0.0) as u32, (hf * 0.02) as u32)
}

pub(crate) fn team_rgba(t: u8) -> Rgba {
    let c = TEAM_RGB[t as usize & 1];
    [c[0], c[1], c[2], 1.0]
}

/// The two sides in words: "Red: 1 player, 3 gladiators   Blue: ...".
fn lineup_text(a: &AssignView) -> String {
    let have = |t: u8| (0..4).filter(|&k| a.names[k].is_some() && a.teams[k] == t).count();
    let n = (a.setup.size as usize).max(have(0)).max(have(1));
    let side = |t: u8| {
        let (p, g) = (have(t), n - have(t));
        let part = |n: usize, word: &str| (n > 0).then(|| format!("{n} {word}{}", if n == 1 { "" } else { "s" }));
        format!("{}: {}", TEAM_NAMES[t as usize], [part(p, "player"), part(g, "computer gladiator")].into_iter().flatten().collect::<Vec<_>>().join(" + "))
    };
    format!("{}     {}", side(0), side(1))
}

/// Team Fights: the rounds won, who still stands and the time left, top
/// middle; a round's or the match's result across the middle.
fn paint_teams(f: &Fonts, w: u32, h: u32, v: TeamScore) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let big = match (v.match_winner, v.result) {
        (Some(t), _) => Some((format!("{} wins the match!", TEAM_NAMES[t as usize & 1]), team_rgba(t), 0.085)),
        (None, Some(Some(t))) => Some((format!("{} wins the round", TEAM_NAMES[t as usize & 1]), team_rgba(t), 0.065)),
        (None, Some(None)) => Some(("A draw: no point".to_string(), GOLD, 0.065)),
        _ => None,
    };
    // Small while nobody has won: it is painted again every second.
    let cw = (hf * if big.is_some() { 1.3 } else { 0.8 }).min(wf).max(1.0);
    let ch = (hf * if big.is_some() { 0.62 } else { 0.18 }).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    let cx = cw / 2.0;
    let top = hf * 0.06;
    if v.ready {
        let size = hf * 0.05;
        shadowed(&mut c, f, Face::Cinzel, size, cx, top, &format!("{}  \u{2013}  {}", v.score[0], v.score[1]), GOLD);
        for t in [0usize, 1] {
            let s = if t == 0 { -1.0 } else { 1.0 };
            let col = team_rgba(t as u8);
            shadowed(&mut c, f, Face::Cinzel, size * 0.72, cx + s * hf * 0.17, top - size * 0.05, TEAM_NAMES[t], col);
            // One bar for each fighter standing.
            let n = v.standing[t].min(12) as f32;
            let (bw, gap) = (hf * 0.009, hf * 0.015);
            for i in 0..n as u32 {
                let x = cx + s * hf * 0.17 + (i as f32 - (n - 1.0) / 2.0) * gap - bw / 2.0;
                c.rect(x - 1.0, top + size * 0.32 - 1.0, bw + 2.0, size * 0.4 + 2.0, SHADOW);
                c.rect(x, top + size * 0.32, bw, size * 0.4, col);
            }
        }
        shadowed(&mut c, f, Face::Belleza, size * 0.5, cx, top + size * 0.72, &format!("Round {}   {}:{:02}", v.round, v.left / 60, v.left % 60), NOTE);
    } else {
        shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, top, "Red against Blue: get ready", NOTE);
    }
    if let Some((t, col, size)) = big {
        shadowed(&mut c, f, Face::Cinzel, hf * size, cx, ch * 0.62, &t, col);
    }
    let x = (wf - cw) / 2.0;
    // (Below the end of the game's life bar.)
    (c, x.max(0.0) as u32, (hf * 0.055) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_matches_the_hook() {
        for g in 0..3 {
            assert_eq!(GEAR_NAMES[g].len(), sor_machine::coop::GEAR[g].len() + 1);
        }
    }

    #[test]
    fn assign_seats_join_move_leave_begin() {
        let kb = DevIn { dev: Device::Keyboard, name: "Keyboard".into(), buttons: 0 };
        let mut seats = Vec::new();
        assert_eq!(assign_step(&mut seats, &kb, btn::CROSS, 2, None), (false, false));
        assert_eq!(seats.len(), 1);
        // One player is not enough for Fight Each Other.
        assert_eq!(assign_step(&mut seats, &kb, btn::START, 2, None), (false, false));
        let pad = DevIn { dev: Device::Pad(crate::gamepad::Active::Sony(7)), name: "DualSense".into(), buttons: 0 };
        assign_step(&mut seats, &pad, btn::CROSS, 2, None);
        assert_eq!(seats[1].dev, pad.dev);
        assert_eq!(seats[1].colour, 2, "second seat gets the next free colour");
        assign_step(&mut seats, &pad, btn::RIGHT, 2, None);
        assert_eq!(seats[1].colour, 3, "row 0: colour");
        assign_step(&mut seats, &pad, btn::SQUARE, 2, None);
        assert_eq!(seats[1].ch, 1, "Square: the next character");
        assign_step(&mut seats, &pad, btn::DOWN, 2, None);
        assign_step(&mut seats, &pad, btn::LEFT, 2, None);
        assign_step(&mut seats, &pad, btn::LEFT, 2, None);
        assert_eq!(seats[1].ch, CHARACTERS.len() as u8 - 1, "Left goes back (wrapping)");
        assign_step(&mut seats, &pad, btn::DOWN, 2, None);
        assign_step(&mut seats, &pad, btn::RIGHT, 2, None);
        assign_step(&mut seats, &pad, btn::RIGHT, 2, None);
        assert_eq!(seats[1].gear, [2, 0, 0], "helmet row");
        assign_step(&mut seats, &pad, btn::UP, 2, None);
        assign_step(&mut seats, &pad, btn::UP, 2, None);
        assign_step(&mut seats, &pad, btn::UP, 2, None);
        assign_step(&mut seats, &pad, btn::RIGHT, 2, None);
        assert_eq!(seats[1].gear, [2, 0, 1], "rows wrap: shield");
        assign_step(&mut seats, &kb, btn::UP, 2, None);
        assign_step(&mut seats, &kb, btn::UP, 2, None);
        assert_eq!(seats[0].row, 3, "player 1 has no character row");
        assign_step(&mut seats, &pad, btn::DOWN, 2, None);
        assign_step(&mut seats, &pad, btn::DOWN, 2, None);
        assert_eq!(seats[1].row, 1);
        assign_step(&mut seats, &pad, btn::L1, 2, None);
        assert_eq!(seats[0].dev, pad.dev);
        assert_eq!(seats[0].colour, 3, "the colour moves with the seat");
        assert_eq!(seats[0].row, 0, "no character row as player 1");
        assert_eq!(assign_step(&mut seats, &kb, btn::START, 2, None), (true, false));
        assign_step(&mut seats, &pad, btn::CIRCLE, 2, None);
        assign_step(&mut seats, &kb, btn::CIRCLE, 2, None);
        assert!(seats.is_empty());
        assert_eq!(assign_step(&mut seats, &kb, btn::CIRCLE, 2, None), (false, true));
    }

    /// Team Fights' cards: sides for everyone, the setup on player 1's.
    #[test]
    fn team_cards() {
        let kb = DevIn { dev: Device::Keyboard, name: "Keyboard".into(), buttons: 0 };
        let pad = DevIn { dev: Device::Pad(crate::gamepad::Active::Sony(7)), name: "DualSense".into(), buttons: 0 };
        let (mut seats, mut t) = (Vec::new(), TeamSetup::default());
        assign_step(&mut seats, &kb, btn::CROSS, 1, Some(&mut t));
        assign_step(&mut seats, &pad, btn::CROSS, 1, Some(&mut t));
        assert!(seats.iter().all(|s| s.row == ROW_TEAM && s.team == 0));
        assign_step(&mut seats, &pad, btn::RIGHT, 1, Some(&mut t));
        assert_eq!(seats[1].team, 1);
        assign_step(&mut seats, &kb, btn::DOWN, 1, Some(&mut t));
        for want in [5, 6, 1, 2] {
            assign_step(&mut seats, &kb, btn::RIGHT, 1, Some(&mut t));
            assert_eq!(t.size, want);
        }
        assign_step(&mut seats, &kb, btn::DOWN, 1, Some(&mut t));
        assign_step(&mut seats, &kb, btn::LEFT, 1, Some(&mut t));
        assert_eq!(t.place as usize, sor_machine::arena_maker::PLACES.len() - 1);
        // As player 2 the setup rows are gone; the side stays.
        assign_step(&mut seats, &kb, btn::R1, 1, Some(&mut t));
        assert_eq!((seats[1].dev, seats[1].row, seats[1].team, seats[0].team), (kb.dev, ROW_TEAM, 0, 1));
        assert_eq!(assign_step(&mut seats, &pad, btn::START, 1, Some(&mut t)), (true, false));
    }

    #[test]
    fn chapter_screen_picks_open_levels_only() {
        use crate::chapter_unlocks::allowed;
        let list = vec![
            Entry { chapter: 0, label: "1. A".into(), levels: allowed(Some(3)) },
            Entry { chapter: 4, label: "5. B".into(), levels: allowed(None) },
        ];
        let mut s = ChapterScreen::default();
        // Starts on the hardest open level.
        assert_eq!(s.step(&list, btn::CROSS), Ok(Some((0, Some(Level::Hard)))));
        s.step(&list, btn::LEFT).unwrap();
        assert_eq!(s.step(&list, btn::CROSS), Ok(Some((0, Some(Level::Normal)))));
        // Right past the hardest wraps to the easiest, never beyond Hard.
        s.step(&list, btn::RIGHT).unwrap();
        s.step(&list, btn::RIGHT).unwrap();
        assert_eq!(s.step(&list, btn::CROSS), Ok(Some((0, Some(Level::Story)))));
        s.step(&list, btn::DOWN).unwrap();
        s.step(&list, btn::RIGHT).unwrap();
        assert_eq!(s.step(&list, btn::CROSS), Ok(Some((4, None))), "an old checkpoint: as saved only");
        assert_eq!(s.step(&list, btn::CIRCLE), Err(()));
        assert_eq!(s.view(&list).rows[0].1, "Story");
    }

    #[test]
    fn offer_lists_and_word() {
        assert_eq!(Offer::default().items().first(), Some(&Item::Story));
        let solo = Offer { coop: false, endless: true, weekly: false, chapters: false, trial: false, rush: false, maker: false, teams: false };
        assert_eq!(solo.items(), vec![Item::Endless, Item::Back]);
        let rush = Offer { endless: false, rush: true, ..solo };
        assert_eq!(rush.items(), vec![Item::BossRush, Item::Back]);
        assert!(rush.any() && rush.solo());
        let weekly = Offer { endless: false, weekly: true, ..solo };
        assert_eq!(weekly.items(), vec![Item::Weekly, Item::Back]);
        assert!(weekly.any() && weekly.solo());
        assert!(!Offer { rush: false, ..rush }.any());
        let teams = Offer { coop: true, teams: true, ..solo };
        assert_eq!(teams.items()[3..6], [Item::Versus, Item::TeamFights, Item::HostOnline]);
    }

    #[test]
    fn pointer_hits_each_line() {
        for n in [4, 6, 8, 10, 11, 12] {
            let (_, y0, st) = layout(n);
            for i in 0..n {
                assert_eq!(hit((0.5, y0 + st * i as f32), n), Some(i));
            }
            assert_eq!(hit((0.1, y0), n), None);
            assert_eq!(hit((0.5, y0 - st), n), None);
        }
        // Everything fits above the note line with all entries.
        let n = Offer { coop: true, endless: true, weekly: true, chapters: true, trial: true, rush: true, maker: true, teams: true }.items().len();
        let (_, y0, st) = layout(n);
        assert!(y0 + st * (n as f32) < 0.85);
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged coop_menu_shots -- --ignored`
    #[test]
    #[ignore]
    fn coop_menu_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let f = Fonts::new();
        let (sw, sh) = crate::ui::shot_size();
        let save = |c: &Canvas, name: &str| {
            let file = std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        };
        let coop = Offer::default().items();
        let all = Offer { coop: true, endless: true, weekly: true, chapters: true, trial: true, rush: true, maker: true, teams: true }.items();
        save(&paint_screen(&f, sw, sh, &coop, 1, false), "coop-screen.png");
        save(&paint_screen(&f, sw, sh, &coop, 0, true), "coop-screen-p2.png");
        save(&paint_screen(&f, sw, sh, &all, 0, false), "more-modes.png");
        save(&paint_screen(&f, sw, sh, &Offer { coop: false, endless: true, weekly: true, chapters: true, trial: true, rush: true, maker: true, teams: true }.items(), 2, false), "more-modes-solo.png");
        save(&paint_over(&f, sw, sh, "Trial over: 7 waves cleared", "A new best!").0, "trial-over.png");
        save(&paint_banner(&f, sw, sh, 7, Some(12), &[]).0, "endless-banner.png");
        let mix: Vec<String> = ["The Arena: the siege engines", "Snow", "Twice the gladiators", "Burning blades: every blow sets fire"].map(String::from).to_vec();
        save(&paint_banner(&f, sw, sh, 9, Some(12), &mix).0, "mix-banner.png");
        let rows: Vec<(String, String, bool)> = (1..=14).map(|i| (format!("{i}. Chapter name {i}"), if i < 4 { "Hard".to_string() } else { "Normal".to_string() }, i != 9)).collect();
        save(&paint_chapters(&f, sw, sh, &ChapterView { rows: rows.clone(), cursor: 2, top: 0 }), "chapter-select.png");
        save(&paint_chapters(&f, sw, sh, &ChapterView { rows, cursor: 12, top: 5 }), "chapter-select-scrolled.png");
        save(&paint_chapters(&f, sw, sh, &ChapterView { rows: Vec::new(), cursor: 0, top: 0 }), "chapter-select-empty.png");
        save(&paint_word(&f, [(sw as f32 - sh as f32 * 4.0 / 3.0) / 2.0, 0.0, sh as f32 * 4.0 / 3.0, sh as f32], &[(Line { index: 4, count: 6, lit: true }, "Co-op"), (Line { index: 5, count: 6, lit: false }, "Cheats")]).0, "coop-word.png");
        save(&paint_banner(&f, sw, sh, 3, None, &[]).0, "coop-banner.png");
        let v = Score { score: [2, 1, 0, 0], fighters: 2, round: 4, result: Some(Some(0)), match_winner: None, ready: true };
        save(&paint_versus(&f, sw, sh, v).0, "versus-round.png");
        save(&paint_versus(&f, sw, sh, Score { score: [3, 1, 0, 0], match_winner: Some(0), ..v }).0, "versus-match.png");
        save(&paint_versus(&f, sw, sh, Score { result: None, ..v }).0, "versus-score.png");
        save(&paint_versus(&f, sw, sh, Score { score: [1, 2, 0, 1], fighters: 4, result: Some(Some(1)), ..v }).0, "versus-4.png");
        let names = [Some("Keyboard".to_string()), Some("DualSense".to_string()), Some("Xbox Wireless Controller".to_string()), None];
        save(&paint_assign(&f, sw, sh, &AssignView { item: Item::Versus, names, colours: [1, 2, 4, 0], chars: [0, 9, 4, 0], gear: [[1, 2, 1], [2, 0, 0], [3, 1, 1], [0; 3]], rows: [0, 2, 1, 0], teams: [0; 4], setup: TeamSetup::default(), ready: true }), "coop-assign.png");
        let names = [Some("Keyboard".to_string()), Some("DualSense".to_string()), Some("Xbox Wireless Controller".to_string()), None];
        save(&paint_assign(&f, sw, sh, &AssignView { item: Item::TeamFights, names, colours: [1, 2, 4, 0], chars: [0, 9, 4, 0], gear: [[1, 2, 1], [2, 0, 0], [3, 1, 1], [0; 3]], rows: [7, 5, 1, 0], teams: [0, 0, 1, 0], setup: TeamSetup { size: 5, place: 4 }, ready: true }), "team-assign.png");
        let t = TeamScore { score: [2, 1], standing: [3, 2], round: 4, left: 83, result: None, match_winner: None, ready: true };
        save(&paint_teams(&f, sw, sh, t).0, "team-score.png");
        save(&paint_teams(&f, sw, sh, TeamScore { result: Some(Some(1)), ..t }).0, "team-round.png");
        save(&paint_teams(&f, sw, sh, TeamScore { result: Some(Some(0)), match_winner: Some(0), score: [3, 1], ..t }).0, "team-match.png");
        let r = Results { kills: [7, 4, 9, 0], total: [21, 15, 19, 0], players: 3, colours: [1, 2, 3, 0] };
        save(&paint_results(&f, sw, sh, r).0, "coop-results.png");
        save(&paint_results(&f, sw, sh, Results { players: 2, ..r }).0, "coop-results-2.png");
    }
}
