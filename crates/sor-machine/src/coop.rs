//! Co-op: a second (third, fourth) player that is a real game player.
//!
//! # What the game already has
//!
//! Shadow of Rome was written with room for more than one player, and the
//! retail code still carries it:
//!
//! * `classWORK_MAN` (0x4e69e0) keeps players on work group 0, and
//!   `mpPlayer_work` (+0x480) is `[*classPLAYER; 4]`, filled by the work's
//!   unique number (`mNo`, +0xc) as `classWORK_MAN::malloc` (0x16f040)
//!   creates it. `mPlayer_num` (+0x490) counts them. 0x4e6e60 (slot 0)
//!   is "the player" most of the game reads.
//! * `classPLAYER::mPad_no` (+0x6c2) is the controller port the player
//!   reads (`Pl_analog_data_get` hands it to `classPAD`), and per-pad
//!   save stats sit 0x88 apart in `BACKUP_TABLE` (0x4be338).
//! * `classWORK_MAN::get_pl_work_adr` (0x16e300) answers a player by
//!   number (mode 0..3) or the nearest one (mode -1).
//!
//! * `classAREA::area_init` (0x1e7250) creates `mPlayer_num` players, one
//!   per `PL_ENTRY` row (0x4be338, 0x88 apart: id, kind, type, then the
//!   per-player stats), each through `classWORK_MAN::malloc` and
//!   `classPLAYER::player_init` (0x14d2a0), which builds the model and
//!   sets `mPad_no` from `PL_KIND_TBL` (0x4b0ab0 = 0,1,2,3) by the
//!   work's number. `classGAME_TASK::task_move_init` sets `mPlayer_num`
//!   to 4 in area 1 (a leftover multi-player test area), else 1.
//!
//! # What this does
//!
//! Before `area_init` the hook sets `mPlayer_num` to the players wanted,
//! so the game makes the others itself, exactly as it makes player 1;
//! after it, the others are moved beside player 1 (all start on one
//! spot). With 1 player wanted the hook writes nothing: single player is
//! untouched.

use std::sync::{Arc, Mutex};

use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};

pub const WORK_MAN: u32 = 0x004e_69e0;
/// `classAREA::area_init`: creates `mPlayer_num` players from the
/// `PL_ENTRY` rows (0x4be338, 0x88 apart) with `player_init`.
pub const AREA_INIT: u32 = 0x001e_7250;
/// `classWORK_MAN::malloc(group, id, type, kind)`.
pub const WORK_MALLOC: u32 = 0x0016_f040;
/// `classPLAYER::player_init(id, type, kind, PL_START_POS*)`.
pub const PLAYER_INIT: u32 = 0x0014_d2a0;
/// `classWORK_MAN::player_move` (every frame, before the players move).
pub const PLAYER_MOVE: u32 = 0x0016_e870;
/// `PL_ENTRY` rows (in `Global`): +0 id, +2 kind, +4 type.
pub const PL_ENTRY: u32 = 0x004b_e338;
pub const PL_ENTRY_SIZE: u32 = 0x88;
/// `classEMNPC_CORE::emnpc_main` / `recalc`: one enemy's (or NPC's) frame.
pub const EM_MAIN: u32 = 0x0024_f9b0;
pub const EM_RECALC: u32 = 0x0024_d570;
/// `classPLAYER::player_main` / `player_after_main` / `recalc`.
pub const PL_MAIN: u32 = 0x0014_d1e0;
pub const PL_AFTER: u32 = 0x0014_cea0;
pub const PL_RECALC: u32 = 0x0014_ce60;
/// `classCAMERA_CTRL::move`: the game camera (and the PC orbit camera
/// inside it) follows "player 1"'s position.
pub const CAM_MOVE: u32 = 0x0026_9450;
/// `classWORK_MAN::get_pl_work_adr(mode, pos)`.
pub const GET_PL: u32 = 0x0016_e300;
const SPACING: f32 = 80.0;
/// `classWORK_MAN::mpPlayer_work[4]`.
pub const PLAYER_SLOTS: u32 = WORK_MAN + 0x480;
pub const PLAYER_NUM: u32 = WORK_MAN + 0x490;

// classOBJ_MODEL / classPLAYER
const POS: u32 = 0x90;
const POS_OLD: u32 = 0xa0;
const POS_B: u32 = 0x390;
pub const PAD_NO: u32 = 0x6c2;
pub const LIFE: u32 = 0x382;
/// `classCHARACTER::mpTarget`.
const TARGET: u32 = 0x514;
/// `classPLAYER::mPl_no` (the work's number, = its slot).
const PL_NO: u32 = 0xc;

/// What the host wants.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// Players wanted in all (1 = single player, nothing done).
    pub want: u8,
    /// Players made so far: (slot, work address).
    pub made: Vec<(u8, u32)>,
    /// Creates the game refused (work pool full / no resource).
    pub refused: u32,
    pub log: Vec<String>,
    /// Drop-in: make the missing players at the next frame (mid-fight).
    pub join_now: bool,
    /// Calls run with another player swapped in as "the player".
    pub swaps: u64,
    /// Enemy calls seen.
    pub enemy_calls: u64,
}

pub type Handle = Arc<Mutex<State>>;

pub struct CoopHooks {
    st: Handle,
    /// "The player" (slot 0 of `mpPlayer_work`) as it was before each
    /// swapped call, innermost last. Empty between frames.
    swapped: Vec<u32>,
    /// Player 1's position words (mPos, mPos_old) while the camera runs
    /// with the players' middle in their place.
    cam_saved: Option<(u32, [u32; 8])>,
}

fn lock(h: &Handle) -> std::sync::MutexGuard<'_, State> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Puts player `w` beside player 1 (`p1`): player 1's position, moved
/// `SPACING` per slot along x.
fn place_beside(g: &mut dyn Guest, p1: u32, w: u32, slot: u32) {
    let dx = sor_ps2::Ps2F32::from_f32_bits(SPACING * slot as f32);
    for base in [POS, POS_OLD, POS_B] {
        for i in 0..3u32 {
            let v = g.read_f32(p1 + POS + 4 * i);
            g.write_f32(w + base + 4 * i, if i == 0 { v + dx } else { v });
        }
    }
}

/// Word `i` of a player's `mPos` (0..4) then `mPos_old` (4..8).
fn pos_word(w: u32, i: u32) -> u32 {
    if i < 4 {
        w + POS + 4 * i
    } else {
        w + POS_OLD + 4 * (i - 4)
    }
}

/// Players alive now: (slot, work).
fn players(g: &mut dyn Guest) -> Vec<(u32, u32)> {
    (0..4u32)
        .filter_map(|s| {
            let w = g.read_u32(PLAYER_SLOTS + 4 * s);
            (w != 0 && g.read_u8(w) & 8 == 0).then_some((s, w))
        })
        .collect()
}

/// The player an enemy at `em` goes for. The game's own target search
/// (`classLOCKON_MAN`) already sees every player, and the enemy keeps the
/// one it picked in `mpTarget`; the code that reads "the player" directly
/// should agree with it. With no player as its target: the nearest one
/// still standing (life > 0), else the nearest; ties go to the lower slot.
/// All from guest RAM, so runs, snapshots and rollback stay
/// deterministic.
fn target_for(g: &mut dyn Guest, em: u32, ps: &[(u32, u32)]) -> u32 {
    let t = g.read_u32(em + TARGET);
    if ps.iter().any(|&(_, w)| w == t) {
        return t;
    }
    let ex = g.read_f32(em + POS).to_f64();
    let ez = g.read_f32(em + POS + 8).to_f64();
    let mut best: Option<(bool, f64, u32)> = None;
    for &(_, w) in ps {
        let dx = g.read_f32(w + POS).to_f64() - ex;
        let dz = g.read_f32(w + POS + 8).to_f64() - ez;
        let down = g.read_i16(w + LIFE) <= 0;
        let k = (down, dx * dx + dz * dz, w);
        if best.is_none_or(|b| (k.0, k.1) < (b.0, b.1)) {
            best = Some(k);
        }
    }
    best.map_or(ps[0].1, |b| b.2)
}

impl CoopHooks {
    /// Before a call that acts for one character: make "the player" the
    /// one it should see. Enemies: their target. Players 2..4: themselves
    /// (the player code reads 0x4e6e60 for "me" in places, e.g. lock-on).
    fn swap_in(&mut self, g: &mut dyn Guest, call: &Call) {
        let this = call.int.first().copied().unwrap_or(0) as u32;
        let p1 = g.read_u32(PLAYER_SLOTS);
        let who = match call.addr {
            EM_MAIN | EM_RECALC => {
                lock(&self.st).enemy_calls += 1;
                let ps = players(g);
                if ps.len() < 2 {
                    None
                } else {
                    Some(target_for(g, this, &ps))
                }
            }
            _ => (this != p1 && g.read_u32(PLAYER_SLOTS + 4) != 0).then_some(this),
        };
        match who {
            Some(w) if w != p1 => {
                lock(&self.st).swaps += 1;
                self.swapped.push(p1);
                g.write_u32(PLAYER_SLOTS, w);
            }
            _ => self.swapped.push(0),
        }
    }

    fn swap_out(&mut self, g: &mut dyn Guest) {
        if let Some(p1) = self.swapped.pop() {
            if p1 != 0 {
                g.write_u32(PLAYER_SLOTS, p1);
            }
        }
    }

    /// Shared camera: while the camera works, player 1 "stands" in the
    /// middle of all players (put back right after, so nothing else sees
    /// it). The game's camera and the PC orbit camera then frame them all.
    fn camera_in(&mut self, g: &mut dyn Guest) {
        let ps = players(g);
        if ps.len() < 2 {
            return;
        }
        let p1 = ps[0].1;
        let mut words = [0u32; 8];
        for (i, w) in words.iter_mut().enumerate() {
            *w = g.read_u32(pos_word(p1, i as u32));
        }
        let n = ps.len() as f32;
        for axis in [0u32, 2] {
            let sum: f32 = ps.iter().map(|&(_, w)| f32::from_bits(g.read_u32(w + POS + 4 * axis))).sum();
            let mid = sor_ps2::Ps2F32::from_f32_bits(sum / n);
            g.write_f32(p1 + POS + 4 * axis, mid);
            g.write_f32(p1 + POS_OLD + 4 * axis, mid);
        }
        self.cam_saved = Some((p1, words));
    }

    fn camera_out(&mut self, g: &mut dyn Guest) {
        if let Some((p1, words)) = self.cam_saved.take() {
            for (i, w) in words.iter().enumerate() {
                g.write_u32(pos_word(p1, i as u32), *w);
            }
        }
    }

    /// `get_pl_work_adr(0, ..)` ("player 1") while swapped answers the
    /// swapped-in player instead.
    fn redirect_get_pl(&mut self, g: &mut dyn Guest, call: &mut Call) {
        if self.swapped.last().is_some_and(|&p| p != 0) && call.int.get(1) == Some(&0) {
            let now = g.read_u32(PLAYER_SLOTS);
            call.int[1] = g.read_u8(now + PL_NO) as u64;
        }
    }

    /// Drop-in join: what `area_init` does for one player, now.
    fn join(&mut self, g: &mut dyn Guest) {
        let want = {
            let mut st = lock(&self.st);
            if !std::mem::take(&mut st.join_now) {
                return;
            }
            st.want.min(4)
        };
        let p1 = g.read_u32(PLAYER_SLOTS);
        if p1 == 0 {
            return;
        }
        g.write_u8(PLAYER_NUM, want.max(1));
        for slot in 1..want as u32 {
            if g.read_u32(PLAYER_SLOTS + 4 * slot) != 0 {
                continue;
            }
            let row = PL_ENTRY + PL_ENTRY_SIZE * slot;
            let (id, kind, ty) = (g.read_u16(row) as u64, g.read_u16(row + 2) as u64, g.read_u16(row + 4) as u64);
            let (w, _) = g.call(WORK_MALLOC, &[WORK_MAN as u64, 0, id, 0, kind], &[]);
            let w = w as u32;
            if w == 0 {
                let mut st = lock(&self.st);
                st.refused += 1;
                st.log.push(format!("coop: slot {slot}: no work for a player"));
                continue;
            }
            // Player 1's placement (`mPos_b`: x y z 1.0) reads as a
            // PL_START_POS (position, then a facing of 0).
            g.call(PLAYER_INIT, &[w as u64, id, ty, kind, (p1 + POS_B) as u64], &[]);
            place_beside(g, p1, w, slot);
            let mut st = lock(&self.st);
            st.made.push((slot as u8, w));
            st.log.push(format!("coop: slot {slot}: joined, player {w:#x} pad {}", g.read_u8(w + PAD_NO)));
        }
    }

    /// Before `classAREA::area_init`: how many players it creates.
    fn before_area(&mut self, g: &mut dyn Guest) {
        let want = lock(&self.st).want.min(4);
        if want > 1 {
            g.write_u8(PLAYER_NUM, want);
        }
    }

    /// After it: every player stands on the one start spot; put the
    /// others beside player 1, and note them.
    fn after_area(&mut self, g: &mut dyn Guest) {
        let want = lock(&self.st).want.min(4);
        if want <= 1 {
            return;
        }
        let p1 = g.read_u32(PLAYER_SLOTS);
        let mut st = lock(&self.st);
        st.made.clear();
        for slot in 1..want as u32 {
            let w = g.read_u32(PLAYER_SLOTS + 4 * slot);
            if w == 0 || p1 == 0 {
                st.refused += 1;
                st.log.push(format!("coop: slot {slot}: no player made"));
                continue;
            }
            place_beside(g, p1, w, slot);
            st.made.push((slot as u8, w));
            st.log.push(format!(
                "coop: slot {slot}: player {w:#x} pad {} life {}",
                g.read_u8(w + PAD_NO),
                g.read_i16(w + LIFE)
            ));
        }
    }
}

impl CallHook for CoopHooks {
    fn name(&self) -> &str {
        "coop"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![AREA_INIT, PLAYER_MOVE, CAM_MOVE, EM_MAIN, EM_RECALC, PL_MAIN, PL_AFTER, PL_RECALC, GET_PL]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).want <= 1 {
            return;
        }
        let g = cx.guest();
        match call.addr {
            AREA_INIT => self.before_area(g),
            PLAYER_MOVE => self.join(g),
            CAM_MOVE => self.camera_in(g),
            GET_PL => self.redirect_get_pl(g, call),
            _ => self.swap_in(g, call),
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).want <= 1 && self.swapped.is_empty() && self.cam_saved.is_none() {
            return;
        }
        let g = cx.guest();
        match call.addr {
            AREA_INIT => self.after_area(g),
            CAM_MOVE => self.camera_out(g),
            PLAYER_MOVE | GET_PL => {}
            _ => self.swap_out(g),
        }
    }
}

/// Installs the hook; the returned handle arms it (`want`) and reads back.
pub fn install(m: &mut crate::Machine) -> Handle {
    let st: Handle = Default::default();
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(CoopHooks { st: st.clone(), swapped: Vec::new(), cam_saved: None }));
    st
}
