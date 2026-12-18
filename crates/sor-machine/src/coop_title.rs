//! Co-op on the title menu: one more line, "Co-op", under the game's own
//! (New Game, Load Game, ...). The game's menu runs as ever; this adds an
//! entry to its list, keeps the game from drawing that entry (the host
//! draws the word in its place) and, when it is confirmed, swallows the
//! confirm and tells the host, which opens the PC co-op menu. Off (the
//! default) = the game's title untouched.

use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

/// `classTITLE_TASK::move_main`.
pub const TITLE_MAIN: u32 = 0x0013_e950;
/// `classTITLE_TASK::title_trans(type, sel)`: type 2 draws the menu list,
/// line i at y 62 + 18 i (its sprite space), lit line `sel`.
pub const TITLE_TRANS: u32 = 0x0013_da70;
/// The sprite draw `title_trans` uses for each line.
const SPR_DRAW: u32 = 0x0033_4c00;
/// The menu's custom-pad trigger word (decide = 0x40 | 0x01).
const PAD_TRG: u32 = 0x004b_d318;
const DECIDE: u32 = 0x41;

const T_RNO2: u32 = 2;
const T_RNO3: u32 = 3;
const T_TIMER: u32 = 0x1c;
const T_CURSOR: u32 = 0x22;
const T_MENU_NUM: u32 = 0x26;
const T_MENU: u32 = 0x28;
/// The entry added: the id of New Game (0), so the game measures a real
/// sprite; it is never drawn and never reaches the game's choice.
const ENTRY_ID: u8 = 0;
const MENU_MAX: u8 = 8;
/// Main menu: mRno2 2, waiting for a choice in mRno3 1.
const MAIN: u8 = 2;

/// Where the added line is, for the host to draw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    /// Line number in the game's list (0 = first).
    pub index: u8,
    /// Lines in the list.
    pub count: u8,
    /// The game's cursor is on it.
    pub lit: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TitleState {
    /// Offer the "Co-op" line.
    pub enabled: bool,
    /// The line was confirmed (the host takes it and clears it).
    pub chosen: bool,
    /// The line as drawn this frame (None: no list on screen).
    pub line: Option<Line>,
    /// The host's menu is up: the title idles (no attract movie).
    pub hold: bool,
    /// Host asks: confirm New Game now (a co-op mode starts as a new
    /// game). Taken when the title's menu next waits for a choice.
    pub pick_new_game: bool,
    /// The title's main menu ran this frame (a run is over: back home).
    pub at_main: bool,
    /// Probe log (SOR_COOP_TITLE_PROBE).
    pub log: Vec<String>,
}

pub type TitleHandle = Arc<Mutex<TitleState>>;

struct CoopTitle {
    st: TitleHandle,
    last: Vec<u8>,
    /// Inside title_trans type 2: (our line, its sprite y).
    drawing: Option<i32>,
    /// The pad trigger word taken away for one move_main call.
    trg_saved: Option<u32>,
    /// Line seen in a frame's draw.
    seen: Option<Line>,
}

fn lock(h: &TitleHandle) -> std::sync::MutexGuard<'_, TitleState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Our line in the task's list, if it is there: a second New Game id at
/// the end (the game's own list never holds an id twice).
fn our_index(g: &mut dyn sor_sim::guest::Guest, this: u32) -> Option<u8> {
    let n = g.read_u8(this + T_MENU_NUM);
    if !(2..=MENU_MAX).contains(&n) || g.read_u8(this + T_MENU + n as u32 - 1) != ENTRY_ID {
        return None;
    }
    (0..n - 1).any(|k| g.read_u8(this + T_MENU + k as u32) == ENTRY_ID).then_some(n - 1)
}

impl CoopTitle {
    fn probe(&mut self, g: &mut dyn sor_sim::guest::Guest, this: u32) {
        let mut v: Vec<u8> = (0..4).map(|i| g.read_u8(this + i)).collect();
        for o in [T_CURSOR, T_CURSOR + 1, T_MENU_NUM, 0x27] {
            v.push(g.read_u8(this + o));
        }
        for i in 0..8 {
            v.push(g.read_u8(this + T_MENU + i));
        }
        if v != self.last {
            lock(&self.st).log.push(format!("TITLE {this:x} rno {:?} cur {} old {} num {} sel {} menu {:?}", &v[0..4], v[4] as i8, v[5] as i8, v[6], v[7] as i8, &v[8..16]));
            self.last = v;
        }
    }

    fn main_before(&mut self, g: &mut dyn sor_sim::guest::Guest, this: u32) {
        if std::env::var_os("SOR_COOP_TITLE_PROBE").is_some() {
            self.probe(g, this);
        }
        let enabled = lock(&self.st).enabled;
        let rno2 = g.read_u8(this + T_RNO2);
        let mut idx = our_index(g, this);
        if !enabled {
            // Turned off while the list holds our line: take it out.
            if let Some(i) = idx {
                g.write_u8(this + T_MENU + i as u32, 0xff);
                g.write_u8(this + T_MENU_NUM, i);
                if g.read_u8(this + T_CURSOR) as i8 >= i as i8 {
                    g.write_u8(this + T_CURSOR, 0);
                }
            }
            return;
        }
        if rno2 != MAIN {
            return;
        }
        if idx.is_none() {
            let n = g.read_u8(this + T_MENU_NUM);
            if n == 0 || n >= MENU_MAX {
                return;
            }
            g.write_u8(this + T_MENU + n as u32, ENTRY_ID);
            g.write_u8(this + T_MENU_NUM, n + 1);
            idx = Some(n);
        }
        let Some(i) = idx else { return };
        if lock(&self.st).hold {
            g.write_u16(this + T_TIMER, 0);
        }
        // The host chose a mode: New Game, as if picked by the player.
        if g.read_u8(this + T_RNO3) == 1 && std::mem::take(&mut lock(&self.st).pick_new_game) {
            if let Some(k) = (0..i).find(|&k| g.read_u8(this + T_MENU + k as u32) == ENTRY_ID) {
                g.write_u8(this + T_CURSOR, k);
                let trg = g.read_u32(PAD_TRG);
                g.write_u32(PAD_TRG, trg | 0x40);
                self.trg_saved = Some(trg);
                return;
            }
        }
        // A confirm on our line: the host's, not the game's.
        if g.read_u8(this + T_RNO3) == 1 && g.read_u8(this + T_CURSOR) == i {
            let trg = g.read_u32(PAD_TRG);
            if trg & DECIDE != 0 {
                g.write_u32(PAD_TRG, trg & !DECIDE);
                self.trg_saved = Some(trg);
                lock(&self.st).chosen = true;
            }
        }
    }
}

impl CallHook for CoopTitle {
    fn name(&self) -> &str {
        "coop title"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![TITLE_MAIN, TITLE_TRANS, SPR_DRAW]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        match call.addr {
            TITLE_MAIN => {
                let this = arg(0) as u32;
                // A new frame of the title: what the last frame drew.
                let seen = self.seen.take();
                {
                    let mut s = lock(&self.st);
                    s.line = seen;
                    s.at_main = cx.guest().read_u8(this + T_RNO2) == MAIN;
                }
                let g = cx.guest();
                self.main_before(g, this);
            }
            TITLE_TRANS if arg(1) as u8 == 2 => {
                let this = arg(0) as u32;
                let g = cx.guest();
                if let Some(i) = our_index(g, this) {
                    let sel = arg(2) as u8;
                    self.seen = Some(Line { index: i, count: i + 1, lit: sel == i });
                    self.drawing = Some(62 + 18 * i as i32);
                }
            }
            SPR_DRAW => {
                // title_trans draws each line twice over (measure, then
                // draw); only the draw at our line's y is skipped.
                if let Some(y) = self.drawing {
                    if arg(4) as i32 == y {
                        call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
                    }
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        match call.addr {
            TITLE_MAIN => {
                if let Some(t) = self.trg_saved.take() {
                    cx.guest().write_u32(PAD_TRG, t);
                }
            }
            TITLE_TRANS => self.drawing = None,
            _ => {}
        }
    }
}

/// Adds the hook; `enabled` in the returned state turns the line on.
pub fn install(m: &mut crate::Machine) -> TitleHandle {
    let st: TitleHandle = Default::default();
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(CoopTitle { st: st.clone(), last: Vec::new(), drawing: None, trg_saved: None, seen: None }));
    st
}
