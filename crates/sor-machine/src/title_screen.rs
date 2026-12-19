//! The PC title screen: the host draws the title (16:9 backdrop, a sharp
//! drawn "Shadow of Rome", the menu, Press Start) in place of the game's
//! 4:3 sprites. The game's title task runs as ever; this hook only keeps
//! its sprites off screen and reports what it would have drawn: which
//! screen, which menu lines, which one is lit, the Press Start pulse.
//!
//! Off (the default) = the game's title untouched.

use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

/// `classTITLE_TASK::title_trans(type, sel)`: draws the title each frame.
/// Type 1 = Press Start, 2 = main menu, 3 = difficulty select, 4 = a
/// two-line question; every type ends with the backdrop (`mpSpr0` id 2).
pub const TITLE_TRANS: u32 = 0x0013_da70;
/// The sprite draw it uses (`this`, id, ...).
const SPR_DRAW: u32 = 0x0033_4c00;
/// `classFADE_TASK` (the screen fade): `mFade_attr` +8, `mFade_rgba` +0xc.
pub const FADE_TASK: u32 = 0x0050_3b40;

const T_CNT: u32 = 0x1c;
const T_MENU_NUM: u32 = 0x26;
const T_MENU: u32 = 0x28;
const T_DIF_NUM: u32 = 0x24;
const T_DIF: u32 = 0x2f;
const T_SPR0: u32 = 0x8;
const T_SPR1: u32 = 0xc;

/// Menu ids (`TITLE_MENU_TBL` 0x428350 rows) the host has words for.
pub fn menu_name(id: u8) -> Option<&'static str> {
    Some(match id {
        0 => "New Game",
        1 => "Continue",
        2 => "Load Game",
        3 => "Options",
        5 => "Secrets of Rome",
        _ => return None,
    })
}

/// What the title drew in its last frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct View {
    /// `title_trans` type: 1 Press Start, 2 menu, 3 difficulty, 4 question.
    pub kind: u8,
    /// Lit line.
    pub sel: u8,
    /// The menu's ids, in order (type 2); difficulty ids (type 3: 0
    /// Normal, 1 Hard, 2 Extreme, 3 Easy).
    pub menu: Vec<u8>,
    /// Press Start pulse: the game's alpha for it, 0..=128.
    pub pulse: u8,
    /// A line the host has no words for: the game draws this screen.
    pub game_lines: bool,
    /// The title task's steps (mRno0..3).
    pub rno: [u8; 4],
    /// The host draws this screen (its sprites are hidden).
    pub host: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TitleScreenState {
    /// Draw the title on the PC side (the game's sprites hidden).
    pub enabled: bool,
    /// The last frame's title, and a count of title frames (changes every
    /// frame the title is drawn: the host shows its title while it moves).
    pub view: Option<View>,
    pub frames: u64,
    /// The game's screen fade over the title: 0 none .. 1 black.
    pub fade: f32,
    /// The fade task's words (attr, rgba, timer/max), for tests.
    pub fade_raw: [u32; 3],
    /// Every title frame, on or off: its `title_trans` type and a frame
    /// count (Esc does nothing on Press Start, with either title).
    pub any_kind: u8,
    pub any_frames: u64,
}

pub type TitleScreenHandle = Arc<Mutex<TitleScreenState>>;

pub fn lock(h: &TitleScreenHandle) -> std::sync::MutexGuard<'_, TitleScreenState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

struct TitleScreen {
    st: TitleScreenHandle,
    /// Inside `title_trans`: (spr0, spr1, hide the menu lines).
    inside: Option<(u32, u32)>,
}

/// The fade task's black over the screen, as the game works it out
/// (`classFADE_TASK::task_move` 0x21e390): running (attr bit 0), a fade
/// to black (bit 2) goes 0 -> 1 as the timer runs down, a fade in 1 -> 0.
fn fade_of(g: &mut dyn sor_sim::guest::Guest) -> f32 {
    let attr = g.read_u32(FADE_TASK + 8);
    if attr & 1 == 0 {
        return 0.0;
    }
    let t = g.read_i16(FADE_TASK + 0x14) as f32;
    let max = (g.read_i16(FADE_TASK + 0x16) as f32).max(1.0);
    let k = (t / max).clamp(0.0, 1.0);
    if attr & 4 != 0 {
        1.0 - k
    } else {
        k
    }
}

impl CallHook for TitleScreen {
    fn name(&self) -> &str {
        "title screen"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![TITLE_TRANS, SPR_DRAW]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        match call.addr {
            TITLE_TRANS => {
                let this = arg(0) as u32;
                let kind = arg(1) as u8;
                let sel = arg(2) as u8;
                let g = cx.guest();
                let n = (g.read_u8(this + T_MENU_NUM) as i8).clamp(0, 8) as u32;
                let menu: Vec<u8> = match kind {
                    2 => (0..n).map(|i| g.read_u8(this + T_MENU + i)).collect(),
                    // Difficulty select: mDif_num (+0x24) ids at mDif (+0x2f).
                    3 => {
                        let d = (g.read_u8(this + T_DIF_NUM) as i8).clamp(0, 4) as u32;
                        (0..d).map(|i| g.read_u8(this + T_DIF + i)).collect()
                    }
                    _ => Vec::new(),
                };
                let game_lines = match kind {
                    2 => menu.iter().any(|&id| menu_name(id).is_none()),
                    3 => menu.iter().any(|&id| id > 3),
                    _ => true,
                };
                let cnt = g.read_u8(this + T_CNT) as i32;
                let rno = [g.read_u8(this), g.read_u8(this + 1), g.read_u8(this + 2), g.read_u8(this + 3)];
                let mut view = View { kind, sel, menu, pulse: (cnt - 128).unsigned_abs().min(128) as u8, game_lines, rno, host: false };
                let fade = fade_of(g);
                let fade_raw = [g.read_u32(FADE_TASK + 8), g.read_u32(FADE_TASK + 0xc), g.read_u32(FADE_TASK + 0x14)];
                let spr0 = g.read_u32(this + T_SPR0);
                let spr1 = g.read_u32(this + T_SPR1);
                let mut s = lock(&self.st);
                s.any_kind = kind;
                s.any_frames = s.any_frames.wrapping_add(1);
                if !s.enabled {
                    return;
                }
                s.frames = s.frames.wrapping_add(1);
                s.fade = fade;
                s.fade_raw = fade_raw;
                // Press Start, the menu and the difficulty select are the
                // host's (when it has words for every line); anything else
                // (the question screen, the backdrop under the opening
                // movie) stays the game's.
                // The list draws on under other title steps (Load Game's
                // card screen is mRno2 4): only the menu's own step (2) and
                // the difficulty select's (5) are the host's.
                let step_ok = match kind {
                    2 => rno[2] == 2,
                    3 => rno[2] == 5,
                    _ => true,
                };
                let host = kind == 1 || (matches!(kind, 2 | 3) && !game_lines && step_ok);
                view.host = host;
                s.view = Some(view);
                self.inside = host.then_some((spr0, spr1));
            }
            SPR_DRAW => {
                let Some((spr0, spr1)) = self.inside else { return };
                let set = arg(0) as u32;
                // Backdrop, logo and copyright (spr0), Press Start and the
                // menu lines (spr1).
                if set == spr0 || set == spr1 {
                    call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, _cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr == TITLE_TRANS {
            self.inside = None;
        }
    }
}

/// Adds the hook; `enabled` in the returned state turns it on.
pub fn install(m: &mut crate::Machine) -> TitleScreenHandle {
    let st: TitleScreenHandle = Default::default();
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(TitleScreen { st: st.clone(), inside: None }));
    st
}
