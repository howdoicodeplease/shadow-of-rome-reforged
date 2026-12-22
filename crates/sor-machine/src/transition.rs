//! Fast area transitions: when the game sits behind a fully faded-out
//! screen between areas, the PC may run its ticks back to back instead of
//! one per 1/60 s.
//!
//! The game itself is untouched (every tick runs, in order, with the same
//! input), so RAM stays bit-exact with a normal run; only wall time and the
//! host's sound output for those ticks change. On the PS2 the screen stays
//! black for ~2 s after each area change while the music fades out
//! (`classGAME_TASK::task_move_clear` 0x141730 waits on `bgm_fade_ck_all`
//! and the fade), then the next area loads (`task_move_init` 0x142750).
//!
//! Read only; see [`covered`].

use crate::Machine;

/// Ticks without a movie frame before running ahead (movies fetch one
/// every other tick).
const MOVIE_QUIET: u32 = 8;
/// `classFADE_TASK` object (the full-screen fade).
const FADE: usize = 0x503b40;
/// `classFADE_TASK::mFade_attr`: bit 0 running, bit 1 finished, bit 2
/// fading out. All three: the screen is fully covered by the fade colour.
const FADE_ATTR: usize = FADE + 8;
/// The program the game's main task runs (its entry address, kept in the
/// kernel's thread list), and the one that is the title: the opening movie,
/// Press Start and the title's menu.
const MAIN_TASK_ENTRY: usize = 0x4bd774;
const TITLE_TASK: u32 = 0x14_05c0;
/// Game task step bytes (`mRno0`, `mRno1`): 1,1 = playing an area.
const GAME_RNO: usize = 0x4c45b0;

/// The game has gone back to its title (its opening movie included).
pub fn at_title(m: &Machine) -> bool {
    let r = &m.ram.main;
    u32::from_le_bytes([r[MAIN_TASK_ENTRY], r[MAIN_TASK_ENTRY + 1], r[MAIN_TASK_ENTRY + 2], r[MAIN_TASK_ENTRY + 3]]) == TITLE_TASK
}

/// The screen is fully faded out and the game is between areas (not in an
/// area's own play step), so ticks can run back to back with nothing to see
/// or hear missed.
pub fn covered(m: &Machine) -> bool {
    // A movie plays above a full fade (one starts inside the first
    // area's load): never while one has shown a frame lately.
    if m.movie_quiet < MOVIE_QUIET {
        return false;
    }
    let ram = &m.ram.main;
    let attr = u32::from_le_bytes([ram[FADE_ATTR], ram[FADE_ATTR + 1], ram[FADE_ATTR + 2], ram[FADE_ATTR + 3]]);
    if attr & 7 != 7 {
        return false;
    }
    // Only the game task's own between-areas steps: 0 loading the next
    // area, 2 leaving one (music fade), 3 handing over. Title, movies,
    // results and menus (mRno0 other than 1) never run ahead, even when a
    // fade covers the screen (movies play above a full fade).
    ram[GAME_RNO] == 1 && matches!(ram[GAME_RNO + 1], 0 | 2 | 3)
}

/// The game's own task has started: a game is loading, playing or between
/// areas. Not while the game boots, nor at the title before New Game,
/// Continue or a save is picked.
pub fn game_on(m: &Machine) -> bool {
    m.ram.main[GAME_RNO] == 1
}

/// Where an area change stands, for seamless travel (see [`travel`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Travel {
    /// The game task is leaving an area (`task_move_clear`, step 1,2):
    /// the wipe and the "Now Loading" screen follow.
    pub leaving: bool,
    /// Playing an area (step 1,1).
    pub in_area: bool,
    /// The fade fully covers the screen.
    pub covered: bool,
    /// The fade is fading out or covers the screen.
    pub darkening: bool,
    /// A fade is running (fading in or out).
    pub fading: bool,
    /// A movie has shown a frame lately.
    pub movie: bool,
}

/// The game's area-change state, read only.
pub fn travel(m: &Machine) -> Travel {
    let ram = &m.ram.main;
    let attr = u32::from_le_bytes([ram[FADE_ATTR], ram[FADE_ATTR + 1], ram[FADE_ATTR + 2], ram[FADE_ATTR + 3]]);
    let (r0, r1) = (ram[GAME_RNO], ram[GAME_RNO + 1]);
    Travel {
        leaving: r0 == 1 && r1 == 2,
        in_area: r0 == 1 && r1 == 1,
        covered: attr & 7 == 7,
        darkening: attr & 4 != 0,
        fading: attr & 1 != 0,
        movie: m.movie_quiet < MOVIE_QUIET,
    }
}
