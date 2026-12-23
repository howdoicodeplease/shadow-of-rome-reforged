//! PC boot: skips the console-only screens before the intro.
//!
//! On a PS2 the European disc opens with the language select, a 50/60 Hz
//! choice and a memory-card check (with a "not enough space, begin anyway?"
//! prompt when there is no card). None of that means anything on a PC, so
//! when [`PcBoot`] is set the boot goes straight to the content warning,
//! the intro and the title screen, with the language and refresh mode taken
//! from the settings instead.
//!
//! This is a host-level replacement of the flow, not a port: it does not
//! try to match the original, and it touches no game logic past the boot.
//! With [`crate::BootOptions::pc_boot`] unset the original screens run.

use sor_sim::guest::Guest;

/// Settings the skipped screens would have asked for.
#[derive(Clone, Copy, Debug)]
pub struct PcBoot {
    pub language: Language,
    /// Run in the game's 60 Hz mode (the PAL disc's "Change video mode").
    pub sixty_hz: bool,
    /// Skip the content warning and the Capcom logo.
    pub skip_logos: bool,
    /// Skip the opening movie before the title menu (the title's own
    /// attract movie, after a while without input, still plays).
    pub skip_intro: bool,
}

impl Default for PcBoot {
    fn default() -> Self {
        PcBoot { language: Language::English, sixty_hz: true, skip_logos: false, skip_intro: false }
    }
}

/// The five languages on the European disc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    French,
    German,
    Spanish,
    Italian,
}

impl Language {
    /// Parses a name such as `english` or `de`.
    pub fn parse(s: &str) -> Option<Language> {
        Some(match s.to_ascii_lowercase().as_str() {
            "english" | "en" => Language::English,
            "french" | "fr" => Language::French,
            "german" | "de" => Language::German,
            "spanish" | "es" => Language::Spanish,
            "italian" | "it" => Language::Italian,
            _ => return None,
        })
    }

    /// The game's language code (the language screen's table at 0x4b14f0).
    fn code(self) -> u8 {
        match self {
            Language::English => 2,
            Language::French => 5,
            Language::German => 4,
            Language::Spanish => 6,
            Language::Italian => 7,
        }
    }
}

/// `classPALSELECT_TASK::task_move`, the boot screens' step function.
pub const PALSELECT_TASK_MOVE: u32 = 0x0032_ba00;
/// `classSAVELOAD::boot`, the memory-card check; returns nonzero when done.
pub const SAVELOAD_BOOT: u32 = 0x0034_5a80;
/// `classSYSTEM::change_display_mode(mode)` and the system object.
const CHANGE_DISPLAY_MODE: u32 = 0x001e_8750;
const SYSTEM: u32 = 0x004e_a140;
/// `classFADE_TASK::fade_out(...)` and the fade task object.
const FADE_OUT: u32 = 0x0021_e780;
const FADE_TASK: u32 = 0x0050_3b40;

/// `CONFIGDATA` fields (the object is at 0x551400).
const CFG_FREQ_MODE: u32 = 0x0055_1402;
const CFG_LANGUAGE: u32 = 0x0055_1404;
const CFG_MESS_TYPE: u32 = 0x0055_140f;

/// `classPALSELECT_TASK::move_alert_disp`: the content warning.
const ALERT_DISP: u32 = 0x0032_b170;
/// `classPALSELECT_TASK::mTimer`.
const PALSELECT_TIMER: u32 = 0x1c;
/// `classTITLE_TASK::move_cap_logo`: the Capcom logo, which then moves to
/// the opening movie (`mRno1` 2) or, skipped here, the title menu (1).
pub const CAP_LOGO: u32 = 0x0013_e370;
pub const TITLE_STEP_MOVIE: u8 = 2;
pub const TITLE_STEP_MAIN: u8 = 1;

/// `classPALSELECT_TASK` step numbers (`mRno1` at +1).
pub const STEP_LANGUAGE: u8 = 1;
const STEP_MEMCARD: u8 = 4;

/// Every function [`hook`] (and the runtime around it) looks at.
pub(crate) const HOOKED: &[u32] = &[PALSELECT_TASK_MOVE, SAVELOAD_BOOT, ALERT_DISP, CAP_LOGO];

/// Handles a call the PC boot replaces; `None` lets the game run it.
/// `card` says whether memory card 1 holds saves (from the save folder).
pub fn hook(g: &mut dyn Guest, pc: PcBoot, card: bool, addr: u32, int: &[u64]) -> Option<u64> {
    match addr {
        PALSELECT_TASK_MOVE => {
            let this = int.first().copied().unwrap_or(0) as u32;
            // The language screen is the first screen; the original's own
            // step 0 (logo wait and fade) still runs before it.
            if g.read_u8(this + 1) != STEP_LANGUAGE {
                return None;
            }
            let lang = pc.language.code();
            g.write_u8(CFG_LANGUAGE, lang);
            g.write_u8(CFG_MESS_TYPE, u8::from(lang == 2));
            g.write_u8(CFG_FREQ_MODE, u8::from(pc.sixty_hz));
            g.call(CHANGE_DISPLAY_MODE, &[u64::from(SYSTEM), u64::from(pc.sixty_hz)], &[]);
            // Fade out as "Start Game" does, then go to the memory-card
            // step, which loads the warning screen's data and (with the
            // check below answered at once) moves on to it.
            g.call(FADE_OUT, &[u64::from(FADE_TASK), 1, 0, 0, 255, 0x00ff_fffd], &[]);
            g.write_u8(this, 1);
            g.write_u8(this + 1, STEP_MEMCARD);
            g.write_u8(this + 2, 0);
            g.write_u8(this + 3, 0);
            Some(0)
        }
        // With no saves there is nothing to load: skip the check and its
        // "begin anyway?" / "create a save file?" prompts (the game creates
        // the save the first time the player saves). With saves in the
        // folder, the game's own check runs and loads them.
        SAVELOAD_BOOT if !card => Some(1),
        // The content warning: the boot screens end at once (the screen is
        // still faded out from the card step), as after its own fade-out.
        ALERT_DISP if pc.skip_logos => {
            let this = int.first().copied().unwrap_or(0) as u32;
            g.write_u8(this, 2);
            g.write_u8(this + 1, 0);
            g.write_u8(this + 2, 0);
            g.write_u8(this + 3, 0);
            g.write_u16(this + PALSELECT_TIMER, 0);
            Some(0)
        }
        // The Capcom logo: on to the opening movie, or with that skipped
        // too, the title menu, as the movie's own end does.
        CAP_LOGO if pc.skip_logos => {
            let this = int.first().copied().unwrap_or(0) as u32;
            g.write_u8(this, 1);
            g.write_u8(this + 1, if pc.skip_intro { TITLE_STEP_MAIN } else { TITLE_STEP_MOVIE });
            g.write_u8(this + 2, 0);
            g.write_u8(this + 3, 0);
            Some(0)
        }
        _ => None,
    }
}
