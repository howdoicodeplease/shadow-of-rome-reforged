//! The game's own Options screen (`classCONFIG`), folded into the PC
//! settings menu.
//!
//! The original screen keeps its settings in `classCONFIGDATA` at
//! 0x551400, which is saved with the game's system data. The PC menu shows
//! the same fields as rows (Game and Controller tabs) and writes them
//! straight into that block between frames, so a save keeps them as the
//! original screen would.
//!
//! This module also:
//! - sets which buttons confirm and go back in every game screen (the
//!   game's "custom" pad table, which every menu, map, message and prompt
//!   reads), for the New / Old menu button choice;
//! - tells which character is being played (Agrippa, Octavianus or the
//!   chariot) from which player routine ran, for the per-character
//!   controls.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

use sor_machine::Machine;

/// `classCONFIGDATA`.
const CFG: u32 = 0x0055_1400;
const REGION: u32 = CFG + 0x1;
const AGE_LIMIT: u32 = CFG + 0x3;
const CAPTION: u32 = CFG + 0x7;
const VIBRATION: u32 = CFG + 0xc;
const CAM_TYPE: u32 = CFG + 0xd;
const LOCK_TYPE: u32 = CFG + 0x11;
const TUTORIAL: u32 = CFG + 0x12;
/// `classSYSTEM::mFlg`: 0x200000 turns the game's vibration off
/// (`classSAVEDATA::config_update` sets it from `mVibration`).
const SYSTEM_FLG: u32 = 0x004e_a168;
const NO_VIBRATION: u32 = 0x0020_0000;

/// Violence bits of `mAge_limit` (`classCONFIG::age_limit`): all of them
/// = Violence OFF; the region's value = ON.
const VIOLENCE_MASK: u8 = 94;
/// Blood bits (`classCONFIG::blood_type`): none = ON, 1 = OFF, 32 = Green.
const BLOOD_MASK: u8 = 33;

/// The settings of the game's Options screen that the PC menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GameCfg {
    pub subtitles: bool,
    pub tutorial: bool,
    pub vibration: bool,
    /// U/D Camera Control: Reverse.
    pub cam_ud_reverse: bool,
    /// L/R Camera Control: Reverse.
    pub cam_lr_reverse: bool,
    pub auto_camera: bool,
    pub auto_lock: bool,
    /// The game's own Lock-on Icon.
    pub lock_icon: bool,
    pub violence: bool,
    /// 0 On, 1 Off, 2 Green Blood.
    pub blood: u8,
}

pub const BLOOD_NAMES: [&str; 3] = ["On", "Off", "Green blood"];

struct State {
    cfg: GameCfg,
    /// The game's settings have been read (a save or the defaults are in).
    known: bool,
    /// The menu changed something: write it before the next frame.
    pending: bool,
}

static STATE: Mutex<State> = Mutex::new(State { cfg: cfg_default(), known: false, pending: false });

const fn cfg_default() -> GameCfg {
    GameCfg {
        subtitles: true,
        tutorial: true,
        vibration: true,
        cam_ud_reverse: false,
        cam_lr_reverse: false,
        auto_camera: true,
        auto_lock: false,
        lock_icon: false,
        violence: true,
        blood: 0,
    }
}

/// The game's settings as last read, or `None` before the game has any.
pub fn get() -> Option<GameCfg> {
    let s = STATE.lock().ok()?;
    s.known.then_some(s.cfg)
}

/// Changes the game's settings; they reach the game before the next frame.
/// Does nothing before the game has its settings.
pub fn set(f: impl FnOnce(&mut GameCfg)) -> bool {
    let Ok(mut s) = STATE.lock() else { return false };
    if !s.known {
        return false;
    }
    let before = s.cfg;
    f(&mut s.cfg);
    if s.cfg != before {
        s.pending = true;
    }
    true
}

fn read(m: &mut Machine) -> GameCfg {
    let rd = |m: &mut Machine, a: u32| m.ram.rd(a);
    let age = rd(m, AGE_LIMIT);
    let cam = rd(m, CAM_TYPE);
    let lock = rd(m, LOCK_TYPE);
    GameCfg {
        subtitles: rd(m, CAPTION) != 0,
        tutorial: rd(m, TUTORIAL) != 0,
        vibration: rd(m, VIBRATION) != 0,
        cam_ud_reverse: cam & 2 != 0,
        cam_lr_reverse: cam & 1 != 0,
        auto_camera: lock & 1 != 0,
        auto_lock: lock & 2 != 0,
        lock_icon: lock & 4 != 0,
        violence: age & VIOLENCE_MASK != VIOLENCE_MASK,
        blood: if age & 1 != 0 {
            1
        } else if age & 32 != 0 {
            2
        } else {
            0
        },
    }
}

fn write(m: &mut Machine, c: &GameCfg) {
    let wr_if = |m: &mut Machine, a: u32, v: u8| {
        if m.ram.rd(a) != v {
            m.ram.wr(a, v);
        }
    };
    wr_if(m, CAPTION, u8::from(c.subtitles));
    wr_if(m, TUTORIAL, u8::from(c.tutorial));
    wr_if(m, VIBRATION, u8::from(c.vibration));
    let flg = rd32(m, SYSTEM_FLG);
    let want = if c.vibration { flg & !NO_VIBRATION } else { flg | NO_VIBRATION };
    if want != flg {
        wr32(m, SYSTEM_FLG, want);
    }
    let cam = (m.ram.rd(CAM_TYPE) & !3) | u8::from(c.cam_lr_reverse) | u8::from(c.cam_ud_reverse) << 1;
    wr_if(m, CAM_TYPE, cam);
    let lock = (m.ram.rd(LOCK_TYPE) & !7) | u8::from(c.auto_camera) | u8::from(c.auto_lock) << 1 | u8::from(c.lock_icon) << 2;
    wr_if(m, LOCK_TYPE, lock);
    let mut age = m.ram.rd(AGE_LIMIT);
    let now_on = age & VIOLENCE_MASK != VIOLENCE_MASK;
    if now_on != c.violence {
        // As the original screen: the region's level for ON.
        let on = if m.ram.rd(REGION) == 1 { 26 } else { 80 };
        age = (age & !VIOLENCE_MASK) | if c.violence { on } else { VIOLENCE_MASK };
    }
    age = (age & !BLOOD_MASK) | [0, 1, 32][c.blood.min(2) as usize];
    wr_if(m, AGE_LIMIT, age);
}

fn rd32(m: &mut Machine, a: u32) -> u32 {
    u32::from_le_bytes([m.ram.rd(a), m.ram.rd(a + 1), m.ram.rd(a + 2), m.ram.rd(a + 3)])
}

fn wr32(m: &mut Machine, a: u32, v: u32) {
    for (i, b) in v.to_le_bytes().into_iter().enumerate() {
        m.ram.wr(a + i as u32, b);
    }
}

/// Between frames: writes the menu's changes, or reads the game's
/// settings (a save may have brought new ones).
pub fn sync(m: &mut Machine) {
    let Ok(mut s) = STATE.lock() else { return };
    // `mVersion` is 1 once the game has set up its settings.
    if m.ram.rd(CFG) == 0 {
        s.known = false;
        return;
    }
    if s.pending && s.known {
        let c = s.cfg;
        write(m, &c);
        s.pending = false;
    }
    s.cfg = read(m);
    s.known = true;
}

// ---------------------------------------------------------------------
// Menu buttons

/// `classPAD`, and each pad's custom table (`PAD_CUSTOM_INFO`: keys at +0,
/// values at +0x80, count at +0x100), which `Pad_custom` fills.
const PAD: u32 = 0x004b_c400;
const CUSTOM: u32 = 0x5f8;
const PAD_STRIDE: u32 = 0x1fc;
/// Custom keys: 1 confirms ("decide"), 2 goes back.
const KEY_DECIDE: u32 = 1;
const KEY_CANCEL: u32 = 2;
/// PS2 button bits as the game reads them.
const PS_TRIANGLE: u32 = 0x1000;
const PS_CIRCLE: u32 = 0x2000;
const PS_CROSS: u32 = 0x4000;

/// Sets the buttons every game screen confirms and goes back with: New
/// (`modern`): Cross confirms, Circle (or Triangle) goes back; Old: the
/// original table (PAL: Cross or Circle confirm, Triangle back).
pub fn menu_buttons(m: &mut Machine, modern: bool) {
    let (new_decide, new_cancel) = (PS_CROSS, PS_CIRCLE | PS_TRIANGLE);
    let mut orig = ORIG_BUTTONS.lock().unwrap_or_else(|e| e.into_inner());
    for no in 0..4u32 {
        let t = PAD + no * PAD_STRIDE + CUSTOM;
        let n = rd32(m, t + 0x100).min(32);
        for i in 0..n {
            let key = rd32(m, t + 4 * i);
            let slot = match key {
                KEY_DECIDE => 0,
                KEY_CANCEL => 1,
                _ => continue,
            };
            let at = t + 0x80 + 4 * i;
            let v = rd32(m, at);
            let ours = if slot == 0 { new_decide } else { new_cancel };
            // Remember the game's own value (it differs by region) the
            // first time it is seen; anything else the game writes later
            // (a new table) is taken as its own too.
            let o = &mut orig[no as usize][slot];
            if v != ours {
                *o = Some(v);
            }
            // Ours already (a snapshot taken with New): the game's usual.
            let game = o.unwrap_or(if slot == 0 { PS_CROSS | PS_CIRCLE } else { PS_TRIANGLE });
            let want = if modern { ours } else { game };
            if v != want {
                wr32(m, at, want);
            }
        }
    }
}

/// The game's own decide/cancel values per pad, as first seen.
static ORIG_BUTTONS: Mutex<[[Option<u32>; 2]; 4]> = Mutex::new([[None; 2]; 4]);

// ---------------------------------------------------------------------
// Which character is played

/// `Pl00_main` (Agrippa), `Pl10_main` (Octavianus), `Pl03_main` (Agrippa
/// on the chariot, beside `classRACE_ROUTE`).
const PLAYER_MAINS: [u32; 3] = [0x0016_dc20, 0x0028_8010, 0x002a_fc90];

/// Who is played: 0 Agrippa, 1 Octavianus, 2 the chariot.
pub const CHARACTERS: [&str; 3] = ["Agrippa", "Octavianus", "Chariot"];

static CHARACTER: AtomicU8 = AtomicU8::new(0);

/// Before a frame: watch the player routines.
pub fn before_frame(m: &mut Machine) {
    for f in PLAYER_MAINS {
        if !m.menu.watch.contains(&f) {
            m.menu.watch.push(f);
        }
    }
}

/// After a frame: the character whose routine ran (the last one stays
/// through menus and cutscenes, when none runs). Returns it when it
/// changed.
pub fn after_frame(m: &Machine) -> Option<usize> {
    let ran = PLAYER_MAINS.iter().position(|f| m.menu.calls.iter().any(|c| c.0 == *f))?;
    let was = CHARACTER.swap(ran as u8, Ordering::Relaxed) as usize;
    (was != ran).then_some(ran)
}

/// The character played last (0 Agrippa, 1 Octavianus, 2 chariot).
pub fn character() -> usize {
    CHARACTER.load(Ordering::Relaxed) as usize
}

/// Tests: the game's settings read as the defaults.
#[cfg(test)]
pub fn test_known() {
    if let Ok(mut s) = STATE.lock() {
        s.known = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_game() {
        // classSAVEDATA::config_reset (PAL): subtitles, tutorial,
        // vibration and auto camera on; the rest off; violence on.
        let d = cfg_default();
        assert!(d.subtitles && d.tutorial && d.vibration && d.auto_camera && d.violence);
        assert!(!d.auto_lock && !d.lock_icon && !d.cam_ud_reverse && !d.cam_lr_reverse);
        assert_eq!(d.blood, 0);
    }
}
