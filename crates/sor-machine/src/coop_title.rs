//! Extra lines on the title menu: "Co-op" and "Cheats", under the game's
//! own (New Game, Load Game, ...). The game's menu runs as ever; this adds
//! entries to its list, keeps the game from drawing them (the host draws
//! the words in their place) and, when one is confirmed, swallows the
//! confirm and tells the host, which opens the PC co-op menu or the
//! Cheats page. Both off = the game's title untouched.
//!
//! Every added entry is a second New Game id (0) at the end of the list;
//! which word each one is follows the fixed order [`Extra::ALL`] over the
//! lines turned on ([`EXTRA_WORDS`] tells the title screen).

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
/// `mRno2` while Press Start waits for a press (1 after the fade-in).
const PRESS_START: u8 = 1;
/// The pad word Press Start tests (any pad's new presses), and its Start.
const PRESS_TRG: u32 = 0x004b_d2f4;
const START: u32 = 8;

/// The lines this can add, in their order on the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    Coop,
    Cheats,
}

impl Extra {
    pub const ALL: [Extra; 2] = [Extra::Coop, Extra::Cheats];

    pub fn word(self) -> &'static str {
        match self {
            Extra::Coop => "Co-op",
            Extra::Cheats => "Cheats",
        }
    }
}

/// The added lines on the menu now (bit per [`Extra::ALL`] entry), for the
/// title screen's words.
pub static EXTRA_WORDS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// The words of the added lines, in menu order, for a mask from
/// [`EXTRA_WORDS`].
pub fn words(mask: u8) -> Vec<&'static str> {
    Extra::ALL.iter().enumerate().filter(|(i, _)| mask & 1 << i != 0).map(|(_, e)| e.word()).collect()
}

/// Where the added line is, for the host to draw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    /// Offer the "Cheats" line.
    pub cheats: bool,
    /// The "Cheats" line was confirmed (the host takes it).
    pub cheats_chosen: bool,
    /// The "Cheats" line as drawn this frame.
    pub cheats_line: Option<Line>,
    /// The host's menu is up: the title idles (no attract movie).
    pub hold: bool,
    /// Host asks: confirm New Game now (a co-op mode starts as a new
    /// game). Taken when the title's menu next waits for a choice.
    pub pick_new_game: bool,
    /// The title's main menu ran this frame (a run is over: back home).
    pub at_main: bool,
    /// The title task ran this frame (any of its screens).
    pub in_title: bool,
    /// Probe log (SOR_COOP_TITLE_PROBE).
    pub log: Vec<String>,
}

pub type TitleHandle = Arc<Mutex<TitleState>>;

struct CoopTitle {
    st: TitleHandle,
    last: Vec<u8>,
    /// Inside title_trans type 2: our lines' sprite y.
    drawing: Vec<i32>,
    /// The pad trigger word taken away for one move_main call.
    trg_saved: Option<(u32, u32)>,
    /// Our lines seen in a frame's draw (in menu order).
    seen: Vec<Line>,
}

impl TitleState {
    /// The lines wanted, in menu order.
    fn wanted(&self) -> Vec<Extra> {
        Extra::ALL.into_iter().filter(|e| match e {
            Extra::Coop => self.enabled,
            Extra::Cheats => self.cheats,
        }).collect()
    }
}

fn mask_of(v: &[Extra]) -> u8 {
    v.iter().map(|e| 1u8 << Extra::ALL.iter().position(|x| x == e).unwrap_or(0)).fold(0, |a, b| a | b)
}

fn lock(h: &TitleHandle) -> std::sync::MutexGuard<'_, TitleState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Our first line in the task's list, if any is there: our lines are the
/// New Game ids after the game's own one, all at the end (the game's own
/// list never holds an id twice).
fn our_index(g: &mut dyn sor_sim::guest::Guest, this: u32) -> Option<u8> {
    let n = g.read_u8(this + T_MENU_NUM);
    if !(2..=MENU_MAX).contains(&n) {
        return None;
    }
    let ids: Vec<u8> = (0..n).map(|k| g.read_u8(this + T_MENU + k as u32)).collect();
    extras_start(&ids).map(|k| k as u8)
}

/// Where our lines start in a list of ids: the run of New Game ids at the
/// end, after the game's own New Game.
fn extras_start(ids: &[u8]) -> Option<usize> {
    let first = ids.iter().position(|&x| x == ENTRY_ID)?;
    let mut start = ids.len();
    while start > first + 1 && ids[start - 1] == ENTRY_ID {
        start -= 1;
    }
    (start < ids.len()).then_some(start)
}

/// The words for line `i` of a title menu holding `menu` ids, when it is
/// one of our lines (`mask`: [`EXTRA_WORDS`]).
pub fn extra_word(menu: &[u8], i: usize, mask: u8) -> Option<&'static str> {
    if menu.get(i) != Some(&ENTRY_ID) {
        return None;
    }
    let start = extras_start(menu)?;
    if i < start {
        return None;
    }
    let w = words(mask);
    Some(w.get(i - start).copied().unwrap_or("Co-op"))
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
        let want = lock(&self.st).wanted();
        let rno2 = g.read_u8(this + T_RNO2);
        // A mode picked while the title waits at Press Start (an online
        // host's Begin there): press Start for the player, then New Game
        // below once the menu is up.
        if rno2 == PRESS_START && lock(&self.st).pick_new_game && self.trg_saved.is_none() {
            let trg = g.read_u32(PRESS_TRG);
            g.write_u32(PRESS_TRG, trg | START);
            self.trg_saved = Some((PRESS_TRG, trg));
            return;
        }
        let n = g.read_u8(this + T_MENU_NUM);
        let idx = our_index(g, this);
        let base = idx.unwrap_or(n);
        let have = n.saturating_sub(base) as usize;
        if want.len() < have {
            // Turned off while the list holds our lines: take them out.
            let keep = base + want.len() as u8;
            for j in keep..n {
                g.write_u8(this + T_MENU + j as u32, 0xff);
            }
            g.write_u8(this + T_MENU_NUM, keep);
            if g.read_u8(this + T_CURSOR) as i8 >= keep as i8 {
                g.write_u8(this + T_CURSOR, 0);
            }
        }
        if want.is_empty() {
            return;
        }
        EXTRA_WORDS.store(mask_of(&want), std::sync::atomic::Ordering::Relaxed);
        if rno2 != MAIN {
            return;
        }
        if want.len() > have {
            // Needs the game's own New Game id in the list to copy.
            let has_new = (0..base).any(|k| g.read_u8(this + T_MENU + k as u32) == ENTRY_ID);
            let total = base as usize + want.len();
            if base == 0 || !has_new || total > MENU_MAX as usize {
                return;
            }
            for j in base as usize + have..total {
                g.write_u8(this + T_MENU + j as u32, ENTRY_ID);
            }
            g.write_u8(this + T_MENU_NUM, total as u8);
        }
        let i = base;
        if lock(&self.st).hold {
            g.write_u16(this + T_TIMER, 0);
        }
        // The host chose a mode: New Game, as if picked by the player.
        if g.read_u8(this + T_RNO3) == 1 && std::mem::take(&mut lock(&self.st).pick_new_game) {
            if let Some(k) = (0..i).find(|&k| g.read_u8(this + T_MENU + k as u32) == ENTRY_ID) {
                g.write_u8(this + T_CURSOR, k);
                let trg = g.read_u32(PAD_TRG);
                g.write_u32(PAD_TRG, trg | 0x40);
                self.trg_saved = Some((PAD_TRG, trg));
                return;
            }
        }
        // A confirm on one of our lines: the host's, not the game's.
        let cur = g.read_u8(this + T_CURSOR);
        if g.read_u8(this + T_RNO3) == 1 && cur >= i {
            let Some(&which) = want.get((cur - i) as usize) else { return };
            let trg = g.read_u32(PAD_TRG);
            if trg & DECIDE != 0 {
                g.write_u32(PAD_TRG, trg & !DECIDE);
                self.trg_saved = Some((PAD_TRG, trg));
                let mut s = lock(&self.st);
                match which {
                    Extra::Coop => s.chosen = true,
                    Extra::Cheats => s.cheats_chosen = true,
                }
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
                let seen = std::mem::take(&mut self.seen);
                {
                    let mut s = lock(&self.st);
                    let want = s.wanted();
                    let at = |e: Extra| want.iter().position(|&x| x == e).and_then(|k| seen.get(k).copied());
                    s.line = at(Extra::Coop);
                    s.cheats_line = at(Extra::Cheats);
                    s.at_main = cx.guest().read_u8(this + T_RNO2) == MAIN;
                    s.in_title = true;
                }
                let g = cx.guest();
                self.main_before(g, this);
            }
            TITLE_TRANS if arg(1) as u8 == 2 => {
                let this = arg(0) as u32;
                let g = cx.guest();
                if let Some(i) = our_index(g, this) {
                    let sel = arg(2) as u8;
                    let n = g.read_u8(this + T_MENU_NUM);
                    self.seen = (i..n).map(|k| Line { index: k, count: n, lit: sel == k }).collect();
                    self.drawing = (i..n).map(|k| 62 + 18 * k as i32).collect();
                }
            }
            SPR_DRAW => {
                // title_trans draws each line twice over (measure, then
                // draw); only the draw at our line's y is skipped.
                if self.drawing.contains(&(arg(4) as i32)) {
                    call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        match call.addr {
            TITLE_MAIN => {
                if let Some((a, t)) = self.trg_saved.take() {
                    cx.guest().write_u32(a, t);
                }
            }
            TITLE_TRANS => self.drawing.clear(),
            _ => {}
        }
    }
}

/// Adds the hook; `enabled` / `cheats` in the returned state turn the
/// lines on.
pub fn install(m: &mut crate::Machine) -> TitleHandle {
    let st: TitleHandle = Default::default();
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(CoopTitle { st: st.clone(), last: Vec::new(), drawing: Vec::new(), trg_saved: None, seen: Vec::new() }));
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_follow_the_lines_turned_on() {
        let both = [0u8, 2, 5, 3, 0, 0];
        assert_eq!(extra_word(&both, 4, 3), Some("Co-op"));
        assert_eq!(extra_word(&both, 5, 3), Some("Cheats"));
        assert_eq!(extra_word(&both, 0, 3), None);
        assert_eq!(extra_word(&both, 1, 3), None);
        let cheats = [0u8, 2, 5, 3, 0];
        assert_eq!(extra_word(&cheats, 4, 2), Some("Cheats"));
        assert_eq!(extra_word(&cheats, 4, 1), Some("Co-op"));
        assert_eq!(extra_word(&[1u8, 0, 2, 5, 3, 0], 5, 1), Some("Co-op"));
        assert_eq!(extras_start(&[0, 2, 5, 3]), None);
        assert_eq!(extras_start(&[0, 2, 5, 3, 0, 0]), Some(4));
        assert_eq!(extras_start(&[2, 5, 3, 0]), None);
        assert_eq!(extras_start(&[0, 0]), Some(1));
    }
}
