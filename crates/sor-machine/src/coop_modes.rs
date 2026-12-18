//! Co-op modes on top of the game's arena fights.
//!
//! - Survive Together (`Mode::Waves`): an arena fight that never runs
//!   out. When the arena script asks whether a team is all dead
//!   (`classCOLOSSEUM::all_die_check`) and the answer would be yes, a new,
//!   bigger wave of the fight's own gladiators walks in instead (made by
//!   the same `classENEMY_MAN::character_set` call the fight used, as the
//!   more-enemies module does), and the answer is no. The run ends when
//!   both players are down (the game's own game over).
//! - Off: nothing is touched.

use std::sync::{Arc, Mutex};

use crate::enemies::{self, CHARACTER_SET};
use crate::hooks::{Call, CallHook, HookCx};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// `classCOLOSSEUM::all_die_check(team)`: 1 when that team is all dead.
pub const ALL_DIE_CHECK: u32 = 0x0036_e190;
/// `classCOLOSSEUM::all_kill_check(team)`.
pub const ALL_KILL_CHECK: u32 = 0x0036_e210;
/// `classENEMY_MAN::scene_die_cnt_get(team)`: fallen so far. Arena
/// scripts end a fight when it equals `scene_set_num_get`.
pub const SCENE_DIE_CNT_GET: u32 = 0x001d_3420;
/// `classWORK_MAN::player_move`: once a frame while playing.
const PLAYER_MOVE: u32 = 0x0016_e870;
/// `classAREA::area_init`: a new area (or the same one again after a
/// Continue): the fight's placements and the wave count start over.
const AREA_INIT: u32 = 0x001e_7250;
/// Breather between waves (frames).
pub const WAVE_GAP: u32 = 180;
const EM_SET_POS: u32 = 0x390;
const EM_FILE_ID: u32 = 0x12;
const PLAYER: u32 = 0x004e_6e60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Off,
    /// Survive Together.
    Waves,
    /// Fight Each Other.
    Versus,
}

/// One gladiator as the fight placed it: the call that made it.
#[derive(Debug, Clone)]
struct Placed {
    int: Vec<u64>,
    float: Vec<Ps2F32>,
    pos: [Ps2F32; 3],
    file_id: u8,
}

#[derive(Debug, Clone, Default)]
pub struct ModeState {
    pub mode: Mode,
    /// Waves cleared so far (0 during the fight's own first wave).
    pub wave: u32,
    /// Gladiators the waves added.
    pub spawned: u32,
    /// Most gladiators up at once.
    pub max_alive: u8,
    pub log: Vec<String>,
    placed: Vec<Placed>,
    /// Frames since the field was found empty.
    quiet: u32,
}

impl ModeState {
    /// Back to Off, nothing remembered.
    pub fn reset(&mut self) {
        let max_alive = self.max_alive;
        *self = ModeState { max_alive, ..Default::default() };
    }

    /// Gladiators in wave `w` (1 = the first added wave): one more each
    /// wave over the fight's own count.
    pub fn wave_size(base: usize, w: u32) -> usize {
        base + w as usize
    }
}

pub type ModeHandle = Arc<Mutex<ModeState>>;

fn lock(h: &ModeHandle) -> std::sync::MutexGuard<'_, ModeState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

fn read_vec(g: &mut dyn Guest, a: u32) -> [Ps2F32; 3] {
    [g.read_f32(a), g.read_f32(a + 4), g.read_f32(a + 8)]
}

struct ModeHooks {
    st: ModeHandle,
}

impl ModeHooks {
    fn next_wave(&mut self, g: &mut dyn Guest) -> bool {
        // Spawned straight from here (no game caller): not recorded.
        let (placed, wave, cap) = {
            let s = lock(&self.st);
            (s.placed.clone(), s.wave + 1, s.max_alive.max(1))
        };
        if placed.is_empty() {
            return false;
        }
        let n = ModeState::wave_size(placed.len(), wave);
        let pl = g.read_u32(PLAYER);
        let player = (pl != 0).then(|| read_vec(g, pl + 0x90));
        let mut made = 0u32;
        for k in 0..n {
            if enemies::alive(g) >= cap as usize {
                break;
            }
            let p = &placed[k % placed.len()];
            let (w, _) = g.call(CHARACTER_SET, &p.int, &p.float);
            let w = w as u32;
            if w == 0 {
                break;
            }
            let at = enemies::spot(p.pos, player, (k / placed.len()) as u32 * 3, 70.0);
            for (i, v) in at.iter().enumerate() {
                g.write_f32(w + EM_SET_POS + 4 * i as u32, *v);
            }
            g.write_u8(w + EM_FILE_ID, p.file_id);
            made += 1;
        }
        let mut s = lock(&self.st);
        if made == 0 {
            return false;
        }
        s.wave = wave;
        s.spawned += made;
        s.log.push(format!("WAVES wave {wave}: {made} gladiators"));
        true
    }
}

impl CallHook for ModeHooks {
    fn name(&self) -> &str {
        "coop modes"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![CHARACTER_SET, ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET, PLAYER_MOVE, AREA_INIT]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).mode != Mode::Waves {
            return;
        }
        if call.addr == AREA_INIT {
            let mut s = lock(&self.st);
            s.placed.clear();
            s.wave = 0;
            s.quiet = 0;
            return;
        }
        if call.addr != PLAYER_MOVE {
            return;
        }
        // Once a frame: the field empty for WAVE_GAP frames -> next wave.
        let g = cx.guest();
        let empty = enemies::alive(g) == 0;
        let due = {
            let mut s = lock(&self.st);
            if s.placed.is_empty() || !empty {
                s.quiet = 0;
                false
            } else {
                s.quiet += 1;
                s.quiet >= WAVE_GAP
            }
        };
        if due {
            lock(&self.st).quiet = 0;
            self.next_wave(g);
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).mode != Mode::Waves {
            return;
        }
        match call.addr {
            CHARACTER_SET => {
                // The fight's own placements (not the waves' calls, which
                // run from this hook with no game caller in between).
                if !matches!(call.caller, enemies::ENEMY_SET_BY_FILE | enemies::APPEND_CHARACTER_SET) {
                    return;
                }
                let w = call.ret.map_or(0, |r| r.0 as u32);
                let g = cx.guest();
                if w == 0 || !enemies::copyable(g, w, call.int.get(5).copied().unwrap_or(u64::MAX) as i32) {
                    return;
                }
                let p = Placed { int: call.int.clone(), float: call.float.clone(), pos: read_vec(g, w + EM_SET_POS), file_id: g.read_u8(w + EM_FILE_ID) };
                let mut s = lock(&self.st);
                s.log.push(format!("WAVES placed {w:x} args {:x?}", &p.int));
                s.placed.push(p);
            }
            // The arena script never sees the field cleared: the waves
            // go on until both players are down.
            ALL_DIE_CHECK | ALL_KILL_CHECK => call.ret = Some((0, Ps2F32::ZERO)),
            SCENE_DIE_CNT_GET => {
                if !lock(&self.st).placed.is_empty() {
                    let r = call.ret.map_or(0, |r| r.0) as i32;
                    call.ret = Some(((r - 1) as i64 as u64, Ps2F32::ZERO));
                }
            }
            _ => {}
        }
    }
}

/// Installs the hook (mode Off: does nothing).
pub fn install(m: &mut crate::Machine) -> ModeHandle {
    let st: ModeHandle = Arc::new(Mutex::new(ModeState { max_alive: 12, ..Default::default() }));
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(ModeHooks { st: st.clone() }));
    st
}
