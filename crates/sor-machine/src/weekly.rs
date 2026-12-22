//! Weekly Challenge: one fight a week, the same for everyone.
//!
//! The week's set-up (place, fighters, weapons, special rule) is worked
//! out from the date alone ([`Week::of`], [`challenge`]): whole-number
//! maths on the number of Mondays since 1970, so every PC gets the same
//! fight and nothing is asked over the internet. A week starts on Monday
//! at 00:00 UTC. The fight is an arena file ([`crate::arena_file`]) played
//! by the Arena Maker's game side ([`crate::arena_maker`]); this module
//! picks it, gives the player the week's gear and full life on every try,
//! and scores it.
//!
//! A try ends with the win or the player's fall ([`Phase::Won`],
//! [`Phase::Fell`]): the game's own way out (the Continue question, the
//! arena's script) is held back while the host shows the end card, until
//! it asks for another try ([`Run::again`]) or takes the title back. The
//! pause menu's Quit is left to the game.
//!
//! Changing [`challenge`] or its tables changes what a week is: raise
//! [`GEN`] with it, so old scores are not measured against a new fight.
//!
//! Off: nothing is touched.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::arena_file::{Arena, Fighter, Item, Side, Sky, Spot, Wave, What, When, Win};
use crate::arena_maker::{self, MakerHandle};
use crate::hooks::{Call, CallHook, HookCx};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// Which set of rules and tables made the week's fight.
pub const GEN: u32 = 1;

const DAY: u64 = 86_400;

/// Weeks since the one with 1 January 1970 in it; each starts on a Monday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Week(pub u32);

impl Week {
    /// The week of a time (seconds since 1970, UTC).
    pub fn of(secs: u64) -> Week {
        // 1 January 1970 was a Thursday, three days after its Monday.
        Week(((secs / DAY + 3) / 7) as u32)
    }

    /// Seconds from `now` until the next week begins.
    pub fn left(self, now: u64) -> u64 {
        ((self.0 as u64 + 1) * 7 * DAY).saturating_sub(now + 3 * DAY)
    }

    /// Its Monday: year, month, day.
    pub fn monday(self) -> (i64, u32, u32) {
        civil(self.0 as i64 * 7 - 3)
    }

    /// `2026-12-21`, the Monday.
    pub fn key(self) -> String {
        let (y, m, d) = self.monday();
        format!("{y:04}-{m:02}-{d:02}")
    }

    /// `21 December 2026`, the Monday.
    pub fn text(self) -> String {
        const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let (y, m, d) = self.monday();
        format!("{d} {} {y}", MONTHS[m as usize - 1])
    }
}

/// Year, month, day of a day number (0 = 1 January 1970).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

/// The week's special rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Twist {
    #[default]
    None,
    Glass,
    Brittle,
    Burning,
    Frail,
}

impl Twist {
    pub const ALL: [Twist; 5] = [Twist::None, Twist::Glass, Twist::Brittle, Twist::Burning, Twist::Frail];

    /// One line for the player ("" = no special rule).
    pub fn text(self) -> &'static str {
        match self {
            Twist::None => "",
            Twist::Glass => "Glass bones: every hit hurts half as much again, yours too",
            Twist::Brittle => "Brittle steel: weapons wear out three times as fast",
            Twist::Burning => "Burning blades: every blow sets fire, theirs too",
            Twist::Frail => "Wounded: you start with half your life",
        }
    }

    /// The arena mix's switch that does it ([`crate::arena_mix`]).
    pub fn mods(self) -> u32 {
        use crate::arena_mix::Modifier as M;
        match self {
            Twist::Glass => 1 << M::Glass as u32,
            Twist::Brittle => 1 << M::Brittle as u32,
            Twist::Burning => 1 << M::Burning as u32,
            Twist::None | Twist::Frail => 0,
        }
    }
}

/// One week's fight.
#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    pub week: Week,
    pub arena: Arena,
    pub twist: Twist,
    /// Weapon ids in the player's right and left hand at the start.
    pub gear: [Option<u8>; 2],
    /// Seconds a good run takes (silver medal, time points). 0: the fight
    /// has a clock of its own.
    pub par: u32,
    /// Survival: enemies to beat for silver.
    pub target: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Medal {
    #[default]
    None,
    Bronze,
    Silver,
    Gold,
}

impl Medal {
    pub const ALL: [Medal; 4] = [Medal::None, Medal::Bronze, Medal::Silver, Medal::Gold];
    pub fn name(self) -> &'static str {
        ["none", "bronze", "silver", "gold"][self as usize]
    }
}

/// Points for one beaten enemy, for finishing, for every second under
/// par, for every percent of life left.
pub const PER_FOE: u32 = 100;
pub const FOR_WIN: u32 = 1000;
pub const PER_SECOND: u32 = 10;
pub const PER_LIFE: u32 = 10;

/// How a try went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Score {
    pub won: bool,
    pub beaten: u32,
    pub secs: u32,
    /// Percent of the life the try began with that is left.
    pub life: u32,
    /// Seconds under par.
    pub under: u32,
    pub medal: Medal,
}

impl Score {
    pub fn new(c: &Challenge, won: bool, beaten: u32, secs: u32, life: u32) -> Score {
        let survive = c.par == 0;
        let under = if won && !survive { c.par.saturating_sub(secs) } else { 0 };
        let quick = if survive { beaten >= c.target } else { secs <= c.par };
        let medal = match (won, quick) {
            (false, _) => Medal::None,
            (true, false) => Medal::Bronze,
            (true, true) if life < 50 => Medal::Silver,
            (true, true) => Medal::Gold,
        };
        Score { won, beaten, secs, life: if won { life.min(100) } else { 0 }, under, medal }
    }

    pub fn total(&self) -> u32 {
        let win = if self.won { FOR_WIN + PER_SECOND * self.under + PER_LIFE * self.life } else { 0 };
        PER_FOE * self.beaten + win
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Off,
    /// On the way to the place, or lining up in it.
    Going,
    Fight,
    Won,
    Fell,
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub phase: Phase,
    pub challenge: Option<Arc<Challenge>>,
    pub score: Score,
    /// Tries begun in this run.
    pub tries: u32,
    /// The move to the place has not been asked for yet.
    ask: bool,
    /// Not there yet: what is still fought is not this try.
    away: bool,
    /// Quit from the pause menu: on the way back to the title.
    pub gone: bool,
    /// Back to the title by the game's own way (the pause menu's Quit).
    pub leave: bool,
    /// Headless tests: the player falls this many ticks into the fight.
    pub test_die: Option<u32>,
    pub log: Vec<String>,
}

impl Run {
    /// Starts a challenge. `ask`: jump to its place from the area being
    /// played; else the new game being started goes there itself.
    pub fn start(&mut self, c: Challenge, ask: bool) {
        *self = Run { phase: Phase::Going, challenge: Some(Arc::new(c)), ask, away: true, test_die: self.test_die, ..Default::default() };
    }

    pub fn stop(&mut self) {
        *self = Run { log: std::mem::take(&mut self.log), ..Default::default() };
    }

    /// Another try, from the end card.
    pub fn again(&mut self) {
        if matches!(self.phase, Phase::Won | Phase::Fell) {
            self.phase = Phase::Going;
            self.ask = true;
            self.away = true;
        }
    }

    fn over(&mut self, won: bool, beaten: u32, secs: u32, life: u32) {
        let Some(c) = self.challenge.clone() else { return };
        self.score = Score::new(&c, won, beaten, secs, life);
        self.phase = if won { Phase::Won } else { Phase::Fell };
        let s = &self.score;
        self.log.push(format!("WEEKLY {} {}: {} beaten, {} s of {}, life {}%, {} points, medal {}", c.week.key(), if won { "won" } else { "lost" }, s.beaten, s.secs, c.par, life, s.total(), s.medal.name()));
    }
}

pub type Handle = Arc<Mutex<Run>>;

pub fn lock(h: &Handle) -> MutexGuard<'_, Run> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

// --- What a week holds ----------------------------------------------------

/// Whole-number random numbers (splitmix64): the same on every machine.
struct Rng(u64);

impl Rng {
    /// A stream of its own for `what` in week (or block of weeks) `n`.
    fn new(what: u64, n: u32) -> Rng {
        let mut r = Rng((GEN as u64) << 48 ^ what << 32 ^ n as u64);
        r.next();
        r
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// Which of `N` things week `n` has: all of them once in every `N` weeks,
/// in a new order each time, never the same twice in a row.
fn turn_of<const N: usize>(what: u64, n: u32) -> usize {
    let order = |block: u32| {
        let mut v: [usize; N] = std::array::from_fn(|i| i);
        Rng::new(what, block).shuffle(&mut v);
        v
    };
    let (block, i) = (n / N as u32, n as usize % N);
    let mut v = order(block);
    if block > 0 && v[0] == order(block - 1)[N - 1] {
        v.swap(0, 1);
    }
    v[i]
}

const GIANT: u8 = 0;
const GLADIATOR: u8 = 1;
const PRISONER: u8 = 2;
const AMAZON: u8 = 3;
const GREEN: u8 = 11;

/// Weapon ids (`crate::arena_catalog::weapon_name`).
const GLADIUS: u8 = 0;
const SCIMITAR: u8 = 1;
const MACE: u8 = 2;
const HALBERD: u8 = 3;
const MAUL: u8 = 4;
const DAGGER: u8 = 6;
const SPEAR: u8 = 10;
const BOW: u8 = 12;
const PARMA: u8 = 48;
const SPIKES: u8 = 49;
const SAI: u8 = 184;
const GRAND: u8 = 214;
const STAR: u8 = 215;
const FOOD: [u8; 3] = [37, 38, 39];

/// A kind of fighter a place can have: body, weapons in the right and left
/// hand, how much of a wave it takes up, seconds it takes to beat.
#[derive(Debug, Clone, Copy)]
struct Kind {
    body: u8,
    right: Option<u8>,
    left: Option<u8>,
    cost: u32,
    secs: u32,
}

const fn kind(body: u8, right: Option<u8>, left: Option<u8>, cost: u32, secs: u32) -> Kind {
    Kind { body, right, left, cost, secs }
}

/// One of the Arena Maker's places, as the challenge uses it. Only what
/// the place has loaded, and only ground the player and the fighters can
/// walk to (`place_survey` below).
struct Ring {
    area: u16,
    /// Where the player starts.
    start: [i16; 3],
    turn: i16,
    /// Fighters come in here.
    spots: &'static [[i16; 3]],
    /// Weapons and food lie here.
    things: &'static [[i16; 3]],
    kinds: &'static [Kind],
    champion: &'static [Kind],
    /// What the player may start with.
    gear: &'static [[Option<u8>; 2]],
    weapons: &'static [u8],
    helmets: &'static [u8],
    armour: &'static [u8],
    /// The place has wooden crates.
    crates: bool,
}

const RINGS: [Ring; 6] = [
    Ring {
        area: 0x71,
        start: [3191, 0, -2332],
        turn: 2060,
        spots: &[[2123, 0, -2978], [3863, 0, -2978], [3843, 0, -2558], [2163, 0, -2498], [2683, 0, -2738], [3303, 0, -2938], [4283, 0, -2978], [3003, 0, -2978], [4283, 0, -2558]],
        things: &[[2503, 0, -2158], [3703, 0, -2158], [2803, 0, -2378], [3543, 0, -2678], [2443, 0, -2978], [3083, 0, -2658], [4063, 0, -2338]],
        kinds: &[
            kind(GLADIATOR, Some(GLADIUS), None, 2, 20),
            kind(GLADIATOR, Some(MACE), None, 2, 20),
            kind(GREEN, Some(SCIMITAR), None, 2, 20),
            kind(GREEN, Some(MACE), None, 2, 20),
            kind(GLADIATOR, Some(GLADIUS), Some(PARMA), 3, 26),
            kind(GLADIATOR, Some(MAUL), None, 3, 24),
            kind(GIANT, Some(MAUL), None, 5, 45),
        ],
        champion: &[kind(GIANT, Some(GRAND), None, 5, 60), kind(GLADIATOR, Some(MACE), Some(PARMA), 3, 45)],
        gear: &[[Some(GLADIUS), Some(PARMA)], [Some(MACE), Some(PARMA)], [Some(MAUL), None], [Some(SCIMITAR), None]],
        weapons: &[GLADIUS, SCIMITAR, MACE, MAUL, PARMA, GRAND],
        helmets: &[54, 55, 144],
        armour: &[52],
        crates: false,
    },
    Ring {
        area: 0x72,
        start: [3147, 0, -2047],
        turn: 2048,
        spots: &[[3243, 0, -2978], [2123, 0, -3378], [4143, 0, -3618], [4283, 0, -2598], [2563, 0, -2838], [3203, 0, -3878], [2803, 0, -3458], [3523, 0, -3538], [3863, 0, -3038], [2123, 0, -2538]],
        things: &[[2503, 0, -2158], [3543, 0, -2178], [3023, 0, -2438], [3583, 0, -2658], [2803, 0, -3138], [3463, 0, -3098], [2343, 0, -2978]],
        kinds: &[
            kind(GLADIATOR, Some(GLADIUS), None, 2, 20),
            kind(GLADIATOR, Some(SCIMITAR), None, 2, 20),
            kind(GLADIATOR, Some(MACE), None, 2, 20),
            kind(GLADIATOR, Some(GLADIUS), Some(PARMA), 3, 26),
            kind(GLADIATOR, Some(HALBERD), None, 3, 24),
            kind(GLADIATOR, Some(MAUL), None, 3, 24),
            kind(GIANT, Some(HALBERD), None, 5, 45),
        ],
        champion: &[kind(GIANT, Some(GRAND), None, 5, 60), kind(GLADIATOR, Some(HALBERD), None, 3, 45)],
        gear: &[[Some(GLADIUS), Some(PARMA)], [Some(SCIMITAR), Some(PARMA)], [Some(HALBERD), None], [Some(MACE), Some(PARMA)], [Some(MAUL), None]],
        weapons: &[GLADIUS, SCIMITAR, MACE, HALBERD, MAUL, DAGGER, PARMA, GRAND],
        helmets: &[54, 55],
        armour: &[52],
        crates: false,
    },
    Ring {
        area: 0x73,
        start: [2878, 0, -4938],
        turn: 2048,
        spots: &[[2943, 0, -4078], [3923, 0, -5338], [3463, 0, -4758], [2683, 0, -3598], [3943, 0, -4198], [3463, 0, -4098], [2523, 0, -4198], [3783, 0, -4978], [2943, 0, -3758], [3603, 0, -5258]],
        things: &[[2483, 0, -5338], [2463, 0, -4618], [2583, 0, -4978], [3663, 0, -4438], [2803, 0, -5238], [2823, 0, -4458], [3203, 0, -5058]],
        kinds: &[
            kind(GLADIATOR, Some(GLADIUS), None, 2, 20),
            kind(GLADIATOR, Some(SCIMITAR), None, 2, 20),
            kind(GLADIATOR, Some(MACE), None, 2, 20),
            kind(GLADIATOR, Some(GLADIUS), Some(PARMA), 3, 26),
            kind(AMAZON, None, Some(BOW), 2, 20),
            kind(GIANT, Some(MACE), None, 5, 45),
        ],
        champion: &[kind(GIANT, Some(HALBERD), None, 5, 60), kind(GLADIATOR, Some(SCIMITAR), Some(PARMA), 3, 45)],
        gear: &[[Some(GLADIUS), Some(PARMA)], [Some(SCIMITAR), Some(PARMA)], [Some(MACE), Some(PARMA)], [Some(HALBERD), None]],
        weapons: &[GLADIUS, SCIMITAR, MACE, HALBERD, PARMA],
        helmets: &[54, 55],
        armour: &[52],
        crates: true,
    },
    Ring {
        area: 0x76,
        start: [3166, 0, -2282],
        turn: 2124,
        spots: &[[3955, 0, -2210], [3915, 0, -3030], [2775, 0, -2690], [3835, 0, -2750], [3115, -100, -3090], [3435, -100, -3310], [2975, -100, -3310], [3835, 0, -3270]],
        things: &[[2955, 0, -2190], [3335, 0, -2590], [3515, 0, -2190], [3035, 0, -2490], [2775, 0, -2410], [3155, 0, -2650]],
        kinds: &[
            kind(GLADIATOR, Some(GLADIUS), None, 2, 20),
            kind(GLADIATOR, Some(SPEAR), None, 2, 22),
            kind(GREEN, Some(SAI), None, 2, 20),
            kind(GREEN, Some(SPEAR), None, 2, 22),
            kind(AMAZON, Some(SAI), None, 2, 20),
            kind(AMAZON, None, Some(BOW), 2, 20),
            kind(GIANT, Some(HALBERD), None, 5, 45),
        ],
        champion: &[kind(GIANT, Some(GRAND), None, 5, 60), kind(AMAZON, Some(SAI), None, 3, 45)],
        gear: &[[Some(GLADIUS), None], [Some(SAI), None], [Some(SPEAR), None], [Some(HALBERD), None]],
        weapons: &[GLADIUS, HALBERD, SPEAR, SAI, GRAND],
        helmets: &[55],
        armour: &[52],
        crates: false,
    },
    Ring {
        area: 0x107,
        start: [1466, -293, 688],
        turn: 1958,
        spots: &[[2365, -301, 326], [465, -296, 366], [2385, -301, 1106], [565, -301, 1106], [2745, -301, -334], [465, -294, -974], [2025, -298, -1034], [1105, -301, -1414], [105, -294, -294], [3265, -301, 106]],
        things: &[[1405, -301, 1106], [1905, -301, 786], [985, -298, 726], [1665, -301, 1066], [1145, -301, 1066], [2125, -301, 946], [745, -300, 726]],
        kinds: &[
            kind(PRISONER, Some(DAGGER), None, 1, 14),
            kind(PRISONER, Some(GLADIUS), None, 2, 16),
            kind(GLADIATOR, Some(GLADIUS), None, 2, 20),
            kind(GLADIATOR, Some(SPEAR), None, 2, 22),
            kind(GREEN, Some(GLADIUS), Some(SPIKES), 3, 26),
            kind(GREEN, Some(MAUL), None, 3, 24),
        ],
        champion: &[kind(GREEN, Some(STAR), None, 4, 50), kind(GLADIATOR, Some(MAUL), None, 3, 45)],
        gear: &[[Some(GLADIUS), Some(SPIKES)], [Some(MAUL), None], [Some(SPEAR), None], [Some(STAR), None]],
        weapons: &[GLADIUS, MAUL, DAGGER, SPEAR, SPIKES, STAR],
        helmets: &[],
        armour: &[],
        crates: true,
    },
    Ring {
        area: 0x103,
        start: [3170, -300, -1041],
        turn: 2839,
        spots: &[[2445, -301, -854], [2585, -301, -1694], [3505, -301, -574], [2565, -301, -574], [2485, -301, -1314], [3105, -301, -1554], [2945, -301, -594]],
        things: &[[3105, -301, -1294], [2865, -301, -1394], [3285, -301, -814], [2765, -301, -1094], [2865, -301, -834], [3385, -301, -1014]],
        kinds: &[
            kind(PRISONER, Some(GLADIUS), None, 2, 16),
            kind(PRISONER, Some(MACE), None, 2, 16),
            kind(GLADIATOR, Some(GLADIUS), None, 2, 20),
            kind(GLADIATOR, Some(MACE), None, 2, 20),
            kind(GLADIATOR, Some(SPEAR), None, 2, 22),
            kind(GREEN, Some(GLADIUS), Some(PARMA), 3, 26),
            kind(GIANT, Some(MACE), None, 5, 45),
        ],
        champion: &[kind(GIANT, Some(MACE), None, 5, 60), kind(GREEN, Some(MACE), Some(PARMA), 3, 45)],
        gear: &[[Some(GLADIUS), Some(PARMA)], [Some(MACE), Some(PARMA)], [Some(SPEAR), None]],
        weapons: &[GLADIUS, MACE, SPEAR, PARMA],
        helmets: &[54, 55],
        armour: &[52],
        crates: false,
    },
];

/// Seconds a survival week lasts.
const HOLD: [u16; 3] = [120, 150, 180];
/// Seconds between its waves.
const EVERY: u16 = 30;

/// Facing `to` from `at`, to the nearest eighth of a turn.
fn face(at: [i16; 3], to: [i16; 3]) -> i16 {
    let (x, z) = (to[0] as i32 - at[0] as i32, to[2] as i32 - at[2] as i32);
    let side = |v: i32, o: i32| if v.abs() * 2 < o.abs() { 0 } else { v.signum() };
    match (side(x, z), side(z, x)) {
        (0, 1) => 0,
        (1, 1) => 512,
        (1, 0) => 1024,
        (1, -1) => 1536,
        (0, -1) => 2048,
        (-1, -1) => -1536,
        (-1, 0) => -1024,
        (-1, 1) => -512,
        _ => 0,
    }
}

fn spot(at: [i16; 3], turn: i16) -> Spot {
    Spot { at: at.map(f32::from), turn }
}

/// Week `w`'s fight.
pub fn challenge(w: Week) -> Challenge {
    let ring = &RINGS[turn_of::<6>(1, w.0)];
    let twist = Twist::ALL[turn_of::<5>(2, w.0)];
    let r = &mut Rng::new(3, w.0);
    let win = match r.below(4) {
        0 | 1 => Win::All,
        2 => Win::Champion,
        _ => Win::Survive(*r.pick(&HOLD)),
    };
    let survive = matches!(win, Win::Survive(_));
    let sky = match r.below(4) {
        0 => Sky::Rain,
        1 => Sky::Snow,
        _ => Sky::Clear,
    };
    // These hurt the player more than they hurt a crowd.
    let hard = matches!(twist, Twist::Glass | Twist::Burning | Twist::Frail);
    let gear = *r.pick(ring.gear);
    let ally = !survive && r.below(4) == 0;

    let count = if survive { 4 } else { 3 + r.below(3) };
    let mut waves = Vec::new();
    let mut par = 20;
    for i in 0..count {
        let last = i + 1 == count;
        // (Survival: a pair every half minute, beaten or not.)
        let mut left = if survive { 4 } else { (4 + i as u32 + u32::from(!hard)).min(8) };
        let mut spots = ring.spots.to_vec();
        r.shuffle(&mut spots);
        let mut at = spots.into_iter();
        let mut fighters = Vec::new();
        let mut put = |r: &mut Rng, k: &Kind, side: Side, life: u16, champion: bool| {
            let p = at.next().expect("more spots than fighters");
            // Later waves (and champions) come better dressed.
            let dressed = k.body != GIANT && (champion || i >= 2 && r.below(3) == 0);
            let wear = |r: &mut Rng, v: &[u8]| if dressed && !v.is_empty() { Some(*r.pick(v)) } else { None };
            fighters.push(Fighter {
                body: k.body,
                look: r.below(4) as u8,
                right: k.right,
                left: k.left,
                armour: [wear(r, ring.helmets), None, None, if champion { wear(r, ring.armour) } else { None }],
                side,
                life,
                champion,
                spot: spot(p, if side == Side::Ally { ring.turn } else { face(p, ring.start) }),
            });
        };
        if win == Win::Champion && last {
            let c = r.pick(ring.champion);
            put(r, c, Side::Enemy, if c.body == GIANT { 110 } else { 180 }, true);
            par += c.secs;
            left = 2;
        }
        // One giant and two archers in a wave at most, five in all.
        let (mut giant, mut bows, mut n) = (i == 0 || survive || win == Win::Champion && last, 0, 0);
        while left > 0 && n < 5 {
            let fit: Vec<&Kind> = ring.kinds.iter().filter(|k| k.cost <= left && !(giant && k.body == GIANT) && !(bows == 2 && k.left == Some(BOW))).collect();
            if fit.is_empty() {
                break;
            }
            let k = **r.pick(&fit);
            giant |= k.body == GIANT;
            bows += u32::from(k.left == Some(BOW));
            put(r, &k, Side::Enemy, [60, 70, 80][i.min(2)] - if hard { 10 } else { 0 }, false);
            par += k.secs;
            left -= k.cost;
            n += 1;
        }
        if ally && i == 0 {
            let k = ring.kinds.iter().find(|k| k.body == GLADIATOR).expect("every place has gladiators");
            put(r, k, Side::Ally, 150, false);
        }
        par += 6;
        waves.push(Wave { when: if survive { When::After(EVERY) } else { When::Clear }, fighters });
    }

    let mut things = ring.things.to_vec();
    r.shuffle(&mut things);
    let mut items = Vec::new();
    // Food twice (once more every wave), three weapons, a crate.
    for (n, at) in things.into_iter().enumerate() {
        let (what, refill) = match n {
            0 => (What::Weapon(*r.pick(&FOOD)), true),
            1 => (What::Weapon(FOOD[0]), hard),
            2..=4 => (What::Weapon(*r.pick(ring.weapons)), twist == Twist::Brittle),
            5 if ring.crates => (What::Crate(*r.pick(&FOOD)), false),
            _ => break,
        };
        items.push(Item { what, spot: spot(at, (r.below(8) * 512) as i16), refill });
    }

    let target = match win {
        Win::Survive(s) => s as u32 / 24,
        _ => 0,
    };
    Challenge {
        week: w,
        arena: Arena { name: title(r, twist, sky, win), author: String::new(), place: ring.area, scene: 0xff, sky, win, start: Some(spot(ring.start, ring.turn)), items, waves },
        twist,
        gear,
        par: if survive { 0 } else { par },
        target,
    }
}

/// The fight's name, from what it holds.
fn title(r: &mut Rng, twist: Twist, sky: Sky, win: Win) -> String {
    let how: &[&str] = match (twist, sky) {
        (Twist::Glass, _) => &["Glass", "Brittle-Boned", "Shattered"],
        (Twist::Brittle, _) => &["Rusted", "Broken", "Blunted"],
        (Twist::Burning, _) => &["Burning", "Scorched", "Blazing"],
        (Twist::Frail, _) => &["Wounded", "Bleeding", "Desperate"],
        (_, Sky::Rain) => &["Drowned", "Rain-Soaked", "Storm"],
        (_, Sky::Snow) => &["Frozen", "Winter", "White"],
        _ => &["Bronze", "Crimson", "Iron", "Golden"],
    };
    let what: &[&str] = match win {
        Win::All => &["Gauntlet", "Trial", "Games", "Procession"],
        Win::Champion => &["Duel", "Crown", "Reckoning", "Champion"],
        Win::Survive(_) => &["Stand", "Vigil", "Siege", "Hour"],
    };
    format!("The {} {}", r.pick(how), r.pick(what))
}

// --- The game side --------------------------------------------------------

/// `classGAME_TASK::game_clear_check`: once a frame in play.
const GAME_CLEAR_CHECK: u32 = 0x0014_0c10;
const PLAYER_MOVE: u32 = 0x0016_e870;
const AREA_INIT: u32 = 0x001e_7250;
/// `Pl_wep_set(player, part, weapon id)`: gear for the next area.
const PL_WEP_SET: u32 = 0x001e_6230;
const GLOBAL: u32 = 0x004b_e200;
const AREA: u32 = 0x004e_a0d0;
const PLAYER: u32 = 0x004e_6e60;
const LEAVE_DOOR: u32 = 0x100_0000;
/// Scene cleared, and the scripts' other ways out.
const LEAVE_CLEAR: u32 = 0x8000 | 0x1000 | 0x80 | 0x20;
/// Player data carried between areas: life, life max, vital, vital max
/// (i16 each), then the 13 gear slots.
const CARRY_LIFE: u32 = 0x004b_e348;
const CARRY_GEAR: u32 = 0x004b_e354;
const LIFE_MAX: u32 = 0x380;
const LIFE: u32 = 0x382;

struct WeeklyHook {
    st: Handle,
    maker: MakerHandle,
}

impl WeeklyHook {
    /// Before `game_clear_check`; true: nothing is over this frame.
    fn check(&mut self, g: &mut dyn Guest) -> bool {
        use crate::boss_rush::{LEAVE, LEAVE_REASON, REASON};
        let mut s = lock(&self.st);
        let bits = g.read_u32(LEAVE);
        // The pause menu's way out and the soft reset are the game's.
        if bits & LEAVE_REASON != 0 && matches!(g.read_u8(REASON), 0 | 9) {
            s.gone = true;
            return false;
        }
        if s.leave {
            (s.leave, s.gone) = (false, true);
            g.write_u8(REASON, 0);
            g.write_u8(GLOBAL + 0xfa, 1);
            g.write_u32(LEAVE, bits & !(LEAVE_CLEAR | LEAVE_DOOR) | LEAVE_REASON);
            return false;
        }
        if s.ask {
            let Some(c) = s.challenge.as_ref() else { return false };
            let area = c.arena.place;
            s.ask = false;
            // The door jump `classAREA::area_main` makes, asked for or not
            // by an area whose player is down.
            g.write_u8(AREA + 0x65, 0);
            g.write_u8(AREA + 0x35, 1);
            g.write_u8(AREA + 0x36, 0);
            g.write_u8(AREA + 0x37, 0);
            g.write_u16(GLOBAL + 0xea, area);
            g.write_u8(GLOBAL + 0xf5, 0);
            g.write_u8(GLOBAL + 0xfa, 1);
            g.write_u32(LEAVE, bits & !(LEAVE_REASON | LEAVE_CLEAR) | LEAVE_DOOR);
            return false;
        }
        if s.phase == Phase::Going {
            return false;
        }
        g.write_u32(LEAVE, bits & !(LEAVE_REASON | LEAVE_CLEAR | LEAVE_DOOR));
        true
    }

    /// Full life and the week's gear for the area about to start: every
    /// try begins the same.
    fn arrive(&mut self, g: &mut dyn Guest) {
        let c = {
            let mut s = lock(&self.st);
            let Some(c) = s.challenge.clone() else { return };
            if s.ask || g.read_u16(GLOBAL + 0xe8) != c.arena.place {
                return;
            }
            s.phase = Phase::Going;
            s.away = false;
            s.tries += 1;
            c
        };
        for k in [0, 4] {
            let max = g.read_u16(CARRY_LIFE + 2 + k);
            g.write_u16(CARRY_LIFE + k, max);
        }
        for k in 0..13 {
            g.write_u16(CARRY_GEAR + 8 * k, 0xffff);
            g.write_u16(CARRY_GEAR + 8 * k + 2, 0);
            g.write_u16(CARRY_GEAR + 8 * k + 6, 0xffff);
        }
        for (k, id) in c.gear.into_iter().enumerate() {
            if let Some(id) = id {
                g.call(PL_WEP_SET, &[0, k as u64, id as u64], &[]);
            }
        }
    }

    /// Once a frame in play: how the fight goes.
    fn frame(&mut self, g: &mut dyn Guest) {
        let pl = g.read_u32(PLAYER);
        let (phase, clock, beaten) = {
            let m = arena_maker::lock(&self.maker);
            (m.phase, m.clock, m.beaten)
        };
        let mut s = lock(&self.st);
        let Some(c) = s.challenge.clone() else { return };
        if pl == 0 || s.away || g.read_u16(GLOBAL + 0xe8) != c.arena.place {
            return;
        }
        let (life, max) = (g.read_i16(pl + LIFE) as i32, g.read_i16(pl + LIFE_MAX) as i32);
        // What the try began with is all of it.
        let full = if c.twist == Twist::Frail { max / 2 } else { max };
        match s.phase {
            Phase::Going if phase == arena_maker::Phase::Fight && clock > 0 => {
                s.phase = Phase::Fight;
                if life > full {
                    g.write_u16(pl + LIFE, full as u16);
                }
                let line = format!("WEEKLY {} try {}: life {} of {max}", c.week.key(), s.tries, g.read_i16(pl + LIFE));
                s.log.push(line);
            }
            Phase::Fight => {
                if s.test_die == Some(clock) {
                    crate::coop::fall(g);
                    return;
                }
                let secs = clock / arena_maker::TICKS;
                if life < 0 {
                    s.over(false, beaten, secs, 0);
                } else if phase == arena_maker::Phase::Won {
                    s.over(true, beaten, secs, (life * 100 / full.max(1)).clamp(1, 100) as u32);
                }
            }
            _ => {}
        }
    }
}

impl CallHook for WeeklyHook {
    fn name(&self) -> &str {
        "weekly challenge"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![GAME_CLEAR_CHECK, PLAYER_MOVE, AREA_INIT]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).phase == Phase::Off {
            return;
        }
        let g = cx.guest();
        match call.addr {
            GAME_CLEAR_CHECK => {
                if self.check(g) {
                    call.ret = Some((0, Ps2F32::ZERO));
                }
            }
            AREA_INIT => self.arrive(g),
            PLAYER_MOVE => self.frame(g),
            _ => {}
        }
    }

    // Never on in an online game (the entry is only offered offline): the
    // rewind copy keeps instant replays of the game in step.
    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(Run { log: Vec::new(), ..lock(&self.st).clone() }))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<Run>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            *st = Run { log, ..s.clone() };
        }
    }
}

/// Installs the hook (off until [`Run::start`]). `maker`: the Arena
/// Maker's game side, which plays the fight.
pub fn install(m: &mut crate::Machine, maker: MakerHandle) -> Handle {
    let st = Handle::default();
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(WeeklyHook { st: st.clone(), maker }));
    st
}

/// Test programs: SOR_WEEK=N plays the challenge of week N from the area
/// being played, SOR_WEEK_DIE=F: the player falls F ticks into the first
/// try, SOR_ARENA_SLAY=N: one foe falls every N ticks. (The arena maker's
/// handle, this module's.)
pub fn from_env(m: &mut crate::Machine) -> Option<(MakerHandle, Handle)> {
    let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok());
    let c = challenge(Week(num("SOR_WEEK")?));
    println!("WEEK {} {}: {} fighters, twist {:?}, gear {:?}, par {}, target {}\n{}", c.week.key(), c.arena.name, c.arena.fighters(), c.twist, c.gear, c.par, c.target, c.arena.print());
    let maker = arena_maker::install(m);
    let h = install(m, maker.clone());
    {
        let mut s = arena_maker::lock(&maker);
        s.set(c.arena.clone(), None);
        s.test_slay = num("SOR_ARENA_SLAY").unwrap_or(0);
    }
    let mut s = lock(&h);
    s.test_die = num("SOR_WEEK_DIE");
    s.start(c, true);
    drop(s);
    Some((maker, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_week_begins_on_monday() {
        // 22 December 2026 is a Tuesday.
        let tue = 1_797_897_600;
        let w = Week::of(tue);
        assert_eq!((w.key().as_str(), w.text().as_str()), ("2026-12-21", "21 December 2026"));
        assert_eq!(w.left(tue), 6 * DAY);
        assert_eq!(Week::of(tue - DAY), w);
        assert_eq!(Week::of(tue - DAY - 1), Week(w.0 - 1));
        assert_eq!(Week::of(tue + 6 * DAY - 1), w);
        assert_eq!(Week::of(tue + 6 * DAY), Week(w.0 + 1));
        assert_eq!(Week::of(0).monday(), (1969, 12, 29));
        assert_eq!(Week::of(951_782_400).key(), "2000-02-28", "a leap day's week");
    }

    fn many() -> impl Iterator<Item = Challenge> {
        (2900..4000).map(|w| challenge(Week(w)))
    }

    /// Everyone has the same week. If this changes, raise [`GEN`].
    #[test]
    fn weeks_stay_what_they_are() {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for c in many() {
            assert_eq!(c, challenge(c.week));
            let t = format!("{}{:?}{:?}{}{}", c.arena.print(), c.twist, c.gear, c.par, c.target);
            h = t.bytes().fold(h, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
        }
        assert_eq!((GEN, h), (1, 1_016_389_606_072_713_932));
    }

    /// Every week can be played as an arena file, uses its place's own
    /// tables, and nobody shares a spot.
    #[test]
    fn every_week_is_sound() {
        let (mut wins, mut places, mut names) = ([0; 3], [0; 6], std::collections::HashSet::new());
        let mut last: Option<Challenge> = None;
        for c in many() {
            let (a, id) = (&c.arena, c.week.0);
            assert_eq!(a.problem(), None, "week {id}");
            assert_eq!(Arena::parse(&a.print()).as_ref(), Ok(a), "week {id}");
            assert!(arena_maker::place(a).is_some());
            let k = RINGS.iter().position(|r| r.area == a.place).unwrap();
            places[k] += 1;
            wins[match a.win {
                Win::All => 0,
                Win::Champion => 1,
                Win::Survive(_) => 2,
            }] += 1;
            names.insert(a.name.clone());
            for w in &a.waves {
                let foes: Vec<_> = w.fighters.iter().filter(|f| f.side == Side::Enemy).collect();
                assert!((1..=5).contains(&foes.len()), "week {id}: {} foes", foes.len());
                assert!(foes.iter().filter(|f| f.body == GIANT).count() <= 1, "week {id}");
                for (i, f) in w.fighters.iter().enumerate() {
                    assert!(w.fighters[..i].iter().all(|o| o.spot.at != f.spot.at), "week {id}");
                }
            }
            let champions = a.waves.iter().flat_map(|w| &w.fighters).filter(|f| f.champion).count();
            assert_eq!(champions, usize::from(a.win == Win::Champion), "week {id}");
            assert!(a.waves.last().unwrap().fighters.iter().filter(|f| f.champion).count() == champions, "week {id}: the champion comes last");
            assert_eq!(c.par == 0, matches!(a.win, Win::Survive(_)));
            assert!(c.par == 0 || (90..=420).contains(&c.par), "week {id}: par {}", c.par);
            assert!(a.items.len() >= 5 && c.gear[0].is_some());
            if let Some(l) = last.replace(c.clone()) {
                assert!(l.arena.place != a.place && l.twist != c.twist, "week {id}: the same as the week before");
            }
        }
        assert!(places.iter().all(|&n| n > 150) && wins.iter().all(|&n| n > 200) && names.len() > 60, "{places:?} {wins:?} {}", names.len());
    }

    /// Things and fighters keep clear of each other and of the start.
    #[test]
    fn the_places_have_room() {
        for r in &RINGS {
            let d = |a: &[i16; 3], b: &[i16; 3]| ((a[0] as i32 - b[0] as i32).pow(2) + (a[2] as i32 - b[2] as i32).pow(2)).isqrt();
            for (i, s) in r.spots.iter().enumerate() {
                assert!((330..=2300).contains(&d(s, &r.start)), "{:03x} {s:?}: {}", r.area, d(s, &r.start));
                assert!(r.spots[..i].iter().chain(r.things).all(|o| d(o, s) >= 120), "{:03x} {s:?}", r.area);
            }
            assert!(r.spots.len() > 6 && r.things.len() >= 6);
        }
    }

    #[test]
    fn scores_and_medals() {
        let c = Challenge { par: 100, target: 0, ..challenge(Week(2970)) };
        let s = |won, secs, life| Score::new(&c, won, 9, secs, life);
        assert_eq!((s(true, 80, 60).medal, s(true, 80, 60).total()), (Medal::Gold, 900 + 1000 + 200 + 600));
        assert_eq!(s(true, 80, 49).medal, Medal::Silver);
        assert_eq!((s(true, 101, 100).medal, s(true, 101, 100).total()), (Medal::Bronze, 2900));
        assert_eq!((s(false, 10, 0).medal, s(false, 10, 0).total()), (Medal::None, 900));
        let hold = Challenge { par: 0, target: 6, ..c.clone() };
        assert_eq!(Score::new(&hold, true, 6, 120, 80).medal, Medal::Gold);
        assert_eq!(Score::new(&hold, true, 5, 120, 80).medal, Medal::Bronze);
    }

    #[test]
    fn everyone_faces_the_start() {
        assert_eq!([face([0, 0, 0], [0, 0, 9]), face([0, 0, 0], [9, 0, 8]), face([0, 0, 0], [9, 0, 1]), face([0, 0, 0], [-1, 0, -9]), face([0, 0, 0], [-9, 0, -9])], [0, 512, 1024, 2048, -1536]);
    }

    /// What a place holds and where a fight can be put in it, for the
    /// tables: SOR_WEEK_RAM=memory dumps of the places (`sor-boot
    /// --dump-ram`), `cargo test -p sor-machine place_survey -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn place_survey() {
        use crate::arena_ground::{seeds, Ground};
        for f in std::env::var("SOR_WEEK_RAM").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
            let ram = std::fs::read(f).unwrap();
            let (t, l) = arena_maker::from_ram(&ram);
            let from = seeds(&ram);
            let g = Ground::build(&crate::minimap::level(&ram), &from);
            let area = u16::from_le_bytes(ram[GLOBAL as usize + 0xe8..][..2].try_into().unwrap());
            let p = u32::from_le_bytes(ram[PLAYER as usize..][..4].try_into().unwrap()) as usize;
            let turn = i16::from_le_bytes(ram[p + 0xb2..][..2].try_into().unwrap());
            println!("\n{area:03x} {f}: start {:.0?} turn {turn}, bodies {:?}, weapons {:?}, objects {:?}", from[0], l.fighters, l.weapons, l.objects);
            let mut looks: Vec<_> = t.fighters.iter().map(|e| (e.bytes[2], e.bytes[3])).collect();
            looks.sort_unstable();
            looks.dedup();
            println!("  looks {looks:?}");
            println!("  crates {:?}", t.objects.iter().filter(|e| (e.bytes[1] == 0xc) || e.bytes[1] < 16).map(|e| e.bytes[1]).collect::<std::collections::BTreeSet<_>>());
            let on = g.joined(from[0][0], from[0][2]);
            let at = |k: usize| [g.x0 + (k % g.w) as f32 * Ground::CELL + 10.0, g.z0 + (k / g.w) as f32 * Ground::CELL + 10.0];
            // Room for a fighter: open, level ground all round.
            let roomy = |k: usize| {
                let (i, j) = ((k % g.w) as i32, (k / g.w) as i32);
                let y = g.cell(k % g.w, k / g.w).unwrap_or(f32::NAN);
                (-7..=7).all(|a| (-7..=7).all(|b| i + a >= 0 && j + b >= 0 && on.get(((j + b) as usize) * g.w + (i + a) as usize) == Some(&true) && g.cell((i + a) as usize, (j + b) as usize).is_some_and(|v| (v - y).abs() < 30.0)))
            };
            let good: Vec<usize> = (0..g.w * g.h).filter(|&k| on[k] && roomy(k)).collect();
            println!("  {} cells to walk to, {} roomy", on.iter().filter(|b| **b).count(), good.len());
            // The furthest apart, the middle of the good ground first.
            let n = good.len().max(1) as f32;
            let mid = good.iter().fold([0.0; 2], |m, &k| [m[0] + at(k)[0] / n, m[1] + at(k)[1] / n]);
            let d = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
            let mut out: Vec<usize> = Vec::new();
            for _ in 0..28 {
                let far = |k: usize| out.iter().map(|&o| d(at(o), at(k))).fold(f32::MAX, f32::min);
                let Some(&k) = (if out.is_empty() { good.iter().min_by(|a, b| d(at(**a), mid).total_cmp(&d(at(**b), mid))) } else { good.iter().max_by(|a, b| far(**a).total_cmp(&far(**b))) }) else { break };
                if !out.is_empty() && far(k) < 200.0 {
                    break;
                }
                out.push(k);
            }
            for k in out {
                println!("  [{:.0}, {:.0}, {:.0}], // {:.0} from the start", at(k)[0], g.cell(k % g.w, k / g.w).unwrap(), at(k)[1], d(at(k), [from[0][0], from[0][2]]));
            }
            let mut o = format!("P5\n{} {}\n255\n", g.w, g.h).into_bytes();
            o.extend((0..g.w * g.h).map(|k| if g.cell(k % g.w, k / g.w).is_none() { 0 } else if good.contains(&k) { 255 } else if on[k] { 160 } else { 60 }));
            std::fs::write(format!("{f}.pgm"), o).unwrap();
        }
    }
}
