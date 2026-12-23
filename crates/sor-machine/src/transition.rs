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
/// The game itself (`Game_main`), and its lose screens (`Gameover_task_main`:
/// Game Over, "You Failed!").
const GAME_TASK: u32 = 0x14_4150;
const LOSE_TASK: u32 = 0x2f_72b0;
/// `classGAMEOVER_TASK::mRno1`: 3 = done, putting the last checkpoint back
/// and starting the game again.
const LOSE_STEP: usize = 0x555621;
const LOSE_RESTARTS: u8 = 3;
/// Game task step bytes (`mRno0`, `mRno1`): 1,1 = playing an area.
const GAME_RNO: usize = 0x4c45b0;

/// The game's system word: bit 0x800 = the area is over, how is in
/// [`EXIT_MODE`]; `classGAME_TASK::task_exit` 0x143020 clears it.
const SYSTEM_FLAG: usize = 0x4ea16c;
const EXIT_ASKED: u32 = 0x800;
/// How the area ends (2 = the player has lost, 13 = a side game is lost)
/// and, after it, why (3 = Octavianus: "You Failed!"; see `task_exit`).
const EXIT_MODE: usize = 0x4be2f8;

/// The game has gone back to its title (its opening movie included).
pub fn at_title(m: &Machine) -> bool {
    main_task(m) == TITLE_TASK
}

fn main_task(m: &Machine) -> u32 {
    let r = &m.ram.main;
    u32::from_le_bytes([r[MAIN_TASK_ENTRY], r[MAIN_TASK_ENTRY + 1], r[MAIN_TASK_ENTRY + 2], r[MAIN_TASK_ENTRY + 3]])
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

/// The area is over because the player has lost (fell, was caught, ran out
/// of time, ...): the game's own lose screen follows, and only then the
/// restart. From the tick that ends it until the game task hands over.
fn lost(ram: &[u8]) -> bool {
    let flags = u32::from_le_bytes([ram[SYSTEM_FLAG], ram[SYSTEM_FLAG + 1], ram[SYSTEM_FLAG + 2], ram[SYSTEM_FLAG + 3]]);
    // Mode 2 with reason 1 or 2 goes on to another screen: not a loss.
    flags & EXIT_ASKED != 0 && matches!((ram[EXIT_MODE], ram[EXIT_MODE + 1]), (2, 0 | 3..) | (13, _))
}

/// Ends the area as a loss, as the game's own routines do (tests).
pub fn lose(m: &mut Machine, mode: u8, reason: u8) {
    let ram = &mut m.ram.main;
    ram[EXIT_MODE] = mode;
    ram[EXIT_MODE + 1] = reason;
    // How it fades: 3 for a lost fight, 1 for a side game (`pl_move_die`).
    ram[EXIT_MODE + 2] = if mode == 2 { 3 } else { 1 };
    ram[SYSTEM_FLAG + 1] |= (EXIT_ASKED >> 8) as u8;
}

/// The game's own task has started: a game is loading, playing or between
/// areas. Not while the game boots, nor at the title before New Game,
/// Continue or a save is picked.
pub fn game_on(m: &Machine) -> bool {
    m.ram.main[GAME_RNO] == 1
}

/// Where an area change stands, for seamless travel (see [`travel`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Travel {
    /// The game task is leaving an area (`task_move_clear`, step 1,2):
    /// the wipe and the "Now Loading" screen follow. Not when the player
    /// has lost: the lose screen follows then, and must be seen.
    pub leaving: bool,
    /// A lose screen is up (Game Over, "You Failed!").
    pub lose_screen: bool,
    /// The game's own task runs (loading, playing or leaving an area), or
    /// is about to again after a lose screen.
    pub game: bool,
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
    let task = main_task(m);
    Travel {
        leaving: r0 == 1 && r1 == 2 && !lost(&ram[..]),
        lose_screen: task == LOSE_TASK && ram[LOSE_STEP] != LOSE_RESTARTS,
        game: task == GAME_TASK || (task == LOSE_TASK && ram[LOSE_STEP] == LOSE_RESTARTS),
        in_area: r0 == 1 && r1 == 1,
        covered: attr & 7 == 7,
        darkening: attr & 4 != 0,
        fading: attr & 1 != 0,
        movie: m.movie_quiet < MOVIE_QUIET,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loss_is_told_from_an_area_change() {
        let mut ram = vec![0u8; 0x60_0000];
        let mut at = |flags: u32, mode: u8, why: u8| {
            ram[SYSTEM_FLAG..SYSTEM_FLAG + 4].copy_from_slice(&flags.to_le_bytes());
            ram[EXIT_MODE] = mode;
            ram[EXIT_MODE + 1] = why;
            lost(&ram)
        };
        // Agrippa falls, Octavianus fails, a reason line, a lost side game.
        for (mode, why) in [(2, 0), (2, 3), (2, 5), (2, 17), (13, 3), (13, 6)] {
            assert!(at(EXIT_ASKED, mode, why), "{mode} {why}");
        }
        // Won, on to the next scene, another screen; or old values left
        // behind while a door is taken.
        for (flags, mode, why) in [(EXIT_ASKED, 5, 0), (EXIT_ASKED, 0, 0), (EXIT_ASKED, 2, 1), (EXIT_ASKED, 2, 2), (0x100_0000, 2, 3), (0x8000, 2, 0)] {
            assert!(!at(flags, mode, why), "{flags:x} {mode} {why}");
        }
    }
}
