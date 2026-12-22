//! The PC pause menu: the host draws the menu in place of the game's
//! 4:3 parchment sprite and bitmap rows. The game's pause task runs as
//! ever (its input, its rows, the screens behind them); this hook only
//! keeps its list off screen and reports what it would have drawn: which
//! rows, which one is lit, how far it has slid in.
//!
//! Off (the default) = the game's menu untouched.

use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

/// `classPAUSE_MENU::menu_trans(this)`: draws the list each frame it is up
/// (`trans` draws the Memo, Stats... screens instead while one is open).
pub const MENU_TRANS: u32 = 0x0034_9000;

const P_SELECT_NO: u32 = 0x5;
const P_MENU_NUM: u32 = 0x6;
const P_MENU_POS_D: u32 = 0x7;
const P_MENU_TBL: u32 = 0x10;
/// `_PAUSE_MENU_TBL`: `menu_id` (i8), then the row's message number.
const TBL_SIZE: u32 = 4;
/// The most rows a list may have (the game's longest has 8).
const MAX_ROWS: u8 = 12;
/// `mMenu_pos_d` counts from this down to 0 as the list slides in.
pub const SLIDE_STEPS: u8 = 4;

/// The words for a row's `menu_id`; `None` for one the host does not know.
pub fn row_name(id: u8) -> Option<&'static str> {
    Some(match id {
        0 => "Continue",
        1 => "Quit Game",
        2 => "Options",
        3 => "Restart",
        4 => "Memo",
        5 => "Salvo List",
        6 => "Map",
        7 => "Profile",
        8 => "Stats",
        _ => return None,
    })
}

/// The list in its last frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct View {
    /// The rows' ids (see [`row_name`]), top to bottom.
    pub rows: Vec<u8>,
    /// The lit row.
    pub sel: u8,
    /// How far from its place: [`SLIDE_STEPS`] (just opened) to 0.
    pub slide: u8,
}

#[derive(Debug, Default)]
pub struct PauseScreenState {
    /// Draw the list on the PC side (the game's kept off screen).
    pub enabled: bool,
    /// The list, and a count of the frames it was kept off screen in (it
    /// stops when the list goes, or has a row the host has no words for).
    pub view: View,
    pub frames: u64,
}

pub type PauseScreenHandle = Arc<Mutex<PauseScreenState>>;

pub fn lock(h: &PauseScreenHandle) -> std::sync::MutexGuard<'_, PauseScreenState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

struct PauseScreen {
    st: PauseScreenHandle,
}

fn read(g: &mut dyn sor_sim::guest::Guest, this: u32) -> Option<View> {
    let n = g.read_u8(this + P_MENU_NUM);
    let sel = g.read_u8(this + P_SELECT_NO);
    if n == 0 || n > MAX_ROWS || sel >= n {
        return None;
    }
    let table = g.read_u32(this + P_MENU_TBL);
    let rows: Vec<u8> = (0..u32::from(n)).map(|i| g.read_u8(table + i * TBL_SIZE)).collect();
    if rows.iter().any(|&id| row_name(id).is_none()) {
        return None;
    }
    Some(View { rows, sel, slide: g.read_u8(this + P_MENU_POS_D).min(SLIDE_STEPS) })
}

impl CallHook for PauseScreen {
    fn name(&self) -> &str {
        "pause menu"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![MENU_TRANS]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !lock(&self.st).enabled {
            return;
        }
        let this = call.int.first().copied().unwrap_or(0) as u32;
        let Some(view) = read(cx.guest(), this) else { return };
        let mut s = lock(&self.st);
        s.view = view;
        s.frames = s.frames.wrapping_add(1);
        call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
    }
}

/// Adds the hook; `enabled` in the returned state turns it on.
pub fn install(m: &mut crate::Machine) -> PauseScreenHandle {
    let st = PauseScreenHandle::default();
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(PauseScreen { st: st.clone() }));
    st
}
