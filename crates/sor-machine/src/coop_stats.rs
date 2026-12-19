//! Co-op stats: kills per player.
//!
//! An enemy's damage is settled in `emnpc_damage_result_check` 0x24b590
//! (pEm = int[0]); the hit it took is its HIT_WORK[0] (pointer at
//! `classCHARACTER` +0x434), whose `pDamage_work` +0x88 is the model that
//! landed it (a player, or a player's weapon). When the enemy's life goes
//! from 0 or more to below 0 across that call, the player behind the hit
//! gets the kill. Read only: changes nothing in the game.
//!
//! `classAREA::area_init` ends a level: the level's kills are kept as the
//! last results (for the results card) and counting starts again.

use std::sync::{Arc, Mutex};

use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};

/// `classEMNPC_CORE::emnpc_damage_result_check` (pEm).
pub const DAMAGE_RESULT: u32 = 0x0024_b590;
/// `classAREA::area_init`.
const AREA_INIT: u32 = 0x001e_7250;
/// `classCHARACTER` pointer to HIT_WORK[0].
const HIT_WORK: u32 = 0x434;
/// `HIT_WORK::pDamage_work`.
const DAMAGE_WORK: u32 = 0x88;
/// `classCHARACTER::mLife` (i16).
const LIFE: u32 = 0x382;
/// `classPLAYER::mpWeapon` (right hand), next one the left.
const WEAPONS: [u32; 2] = [0x51c, 0x520];

#[derive(Debug, Default, Clone)]
pub struct StatsState {
    /// Counting on (a co-op session).
    pub enabled: bool,
    /// Kills this level, per player.
    pub level: [u32; 4],
    /// Kills this session, per player.
    pub total: [u32; 4],
    /// The last finished level's kills (shown on the results card), and a
    /// counter that goes up each time a level finishes with kills.
    pub last: Option<[u32; 4]>,
    pub last_seq: u32,
    /// Hits on enemies nobody could be credited with (for tests).
    pub unknown: u32,
    pub log: Vec<String>,
    /// Headless probe: log every damage settle.
    pub probe: bool,
}

impl StatsState {
    pub fn reset(&mut self) {
        let probe = self.probe;
        *self = StatsState { probe, ..Default::default() };
    }
}

pub type StatsHandle = Arc<Mutex<StatsState>>;

pub fn lock(h: &StatsHandle) -> std::sync::MutexGuard<'_, StatsState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Which player (0..3) is behind model `w`: the player itself or one of
/// its weapons.
pub fn player_of(g: &mut dyn Guest, w: u32) -> Option<usize> {
    if w == 0 {
        return None;
    }
    let ps = crate::coop::real_players(g);
    for (k, &p) in ps.iter().enumerate() {
        if p == 0 {
            continue;
        }
        if p == w || WEAPONS.iter().any(|&o| g.read_u32(p + o) == w) {
            return Some(k);
        }
    }
    None
}

struct StatsHooks {
    st: StatsHandle,
    /// (enemy, life before) per open damage call, innermost last.
    open: Vec<(u32, i16)>,
}

impl CallHook for StatsHooks {
    fn name(&self) -> &str {
        "coop-stats"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.bool(s.enabled);
        for v in s.level.iter().chain(&s.total) {
            w.u32(*v);
        }
        w.bool(s.last.is_some());
        for v in s.last.unwrap_or_default() {
            w.u32(v);
        }
        w.u32(s.last_seq);
        w.u32(s.unknown);
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let enabled = r.bool()?;
        let mut v = [0u32; 8];
        for x in &mut v {
            *x = r.u32()?;
        }
        let has_last = r.bool()?;
        let mut last = [0u32; 4];
        for x in &mut last {
            *x = r.u32()?;
        }
        let (last_seq, unknown) = (r.u32()?, r.u32()?);
        let mut s = lock(&self.st);
        s.enabled = enabled;
        s.level.copy_from_slice(&v[..4]);
        s.total.copy_from_slice(&v[4..]);
        s.last = has_last.then_some(last);
        s.last_seq = last_seq;
        s.unknown = unknown;
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut s = lock(&self.st).clone();
        s.log = Vec::new();
        Some(Box::new(s))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<StatsState>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            let probe = st.probe;
            *st = StatsState { log, probe, ..s.clone() };
        }
    }

    fn addrs(&self) -> Vec<u32> {
        vec![DAMAGE_RESULT, AREA_INIT]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr == AREA_INIT {
            let mut s = lock(&self.st);
            if s.level.iter().any(|&k| k > 0) {
                s.last = Some(s.level);
                s.last_seq += 1;
                let l = s.level;
                s.log.push(format!("KILLS level {l:?}"));
            }
            s.level = [0; 4];
            return;
        }
        let em = call.int.first().copied().unwrap_or(0) as u32;
        let g = cx.guest();
        let life = if em != 0 { g.read_i16(em + LIFE) } else { -1 };
        self.open.push((em, life));
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != DAMAGE_RESULT {
            return;
        }
        let Some((em, before)) = self.open.pop() else { return };
        if em == 0 || !lock(&self.st).enabled {
            return;
        }
        let g = cx.guest();
        let after = g.read_i16(em + LIFE);
        let hw = g.read_u32(em + HIT_WORK);
        let dw = if hw != 0 { g.read_u32(hw + DAMAGE_WORK) } else { 0 };
        let who = player_of(g, dw);
        let mut s = lock(&self.st);
        if s.probe && before != after {
            s.log.push(format!("DMG em {em:x} life {before} -> {after} by {dw:x} = {who:?}"));
        }
        if before >= 0 && after < 0 {
            match who {
                Some(k) => {
                    s.level[k] += 1;
                    s.total[k] += 1;
                    let (l, t) = (s.level, s.total);
                    s.log.push(format!("KILL by P{} level {l:?} total {t:?}", k + 1));
                }
                None => s.unknown += 1,
            }
        }
    }
}

/// Installs the hook (counting off until `enabled`).
pub fn install(m: &mut crate::Machine) -> StatsHandle {
    let st: StatsHandle = Arc::new(Mutex::new(StatsState::default()));
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(StatsHooks { st: st.clone(), open: Vec::new() }));
    st
}
