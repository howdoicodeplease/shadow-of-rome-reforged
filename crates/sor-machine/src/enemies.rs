//! More enemies: extra copies of the enemies the game places, for the
//! "Shadow of Rome" difficulty, Custom's "Enemy numbers", and later modes
//! (co-op and the like) that want bigger fights.
//!
//! # How the game places enemies
//!
//! Every enemy of a stage comes out of `classENEMY_MAN::character_set`
//! (0x1d68f0): it takes a work slot from `classWORK_MAN` (0x4e69e0), puts
//! the enemy at a position (`mSet_pos`, +0x390), arms it from its
//! `ENEMY_SET_INFO` and counts it in the per-group placed / alive tables.
//! Two callers matter:
//!
//! * `enemy_set_by_file` (0x1d6cc0): the enemies a room or arena starts with.
//! * `append_character_set` (0x1d4890): reinforcements from the room's
//!   append schedule (generators, gates, waves). It refuses to place one
//!   while anything stands within the generator's radius of its spot.
//!
//! Story scripts (`ctrl02`, area 0x0f4) call `character_set` themselves;
//! those are left alone.
//!
//! # What this does
//!
//! After one of those two callers places an enemy, the hook asks the
//! game's own `character_set` again with the same arguments, so each copy
//! is a real game enemy (its own weapons, AI, life, counted alive like the
//! original), then moves the copy a little beside the original, away from
//! the player. The callers' own bookkeeping (append rest counts, schedule
//! flags) still sees one enemy, so waves and fight ends run as written;
//! the copies have to be beaten as well, and the game's "everyone down"
//! checks wait for them.
//!
//! Never copied: enemies with a story message (`msg_no >= 0`), bosses
//! with a life gauge (the ids `classCOCKPIT::area_init` gives a gauge),
//! and anything once `max_alive` enemies are up (the work pool also simply
//! runs out: the game's create then answers 0 and nothing happens).
//!
//! # Using it
//!
//! [`install`] takes a [`ScaleSource`]: where the percentage comes from.
//! The difficulty levels use one that reads the PC block in guest RAM
//! (`crate::difficulty`), so saves and snapshots carry it and runs stay
//! deterministic. A mode can pass its own source, or set the
//! [`Override`] handle (which wins over the source) while it runs.
//! With no scale (every original level) the hook changes nothing: the
//! game plays bit for bit as before.

use std::sync::{Arc, Mutex};

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};

/// `classENEMY_MAN::character_set`.
pub const CHARACTER_SET: u32 = 0x001d_68f0;
/// `classENEMY_MAN::enemy_set_by_file`.
pub const ENEMY_SET_BY_FILE: u32 = 0x001d_6cc0;
/// `classENEMY_MAN::append_character_set`.
pub const APPEND_CHARACTER_SET: u32 = 0x001d_4890;
/// `classWORK_MAN` and its enemy list head (`mpEm_list`, +4).
pub const WORK_MAN: u32 = 0x004e_69e0;
pub const EM_LIST: u32 = WORK_MAN + 4;
pub const NPC_LIST: u32 = WORK_MAN + 8;
const LISTS: [u32; 2] = [EM_LIST, NPC_LIST];
/// Pointer to the player (`PLW`); position at +0x90.
pub const PLAYER: u32 = 0x004e_6e60;

// classEMNPC_CORE
const EM_FLAG: u32 = 0x0;
const EM_ID: u32 = 0x2;
const EM_FILE_ID: u32 = 0x12;
const EM_SET_POS: u32 = 0x390;
/// `classCHARACTER::mLife`.
const EM_LIFE: u32 = 0x382;
/// `mFlag` bit of a work that is going away.
const EM_GONE: u8 = 8;

/// Enemy ids `classCOCKPIT::area_init` puts a boss life gauge on.
const BOSS_IDS: [u8; 2] = [0x11, 0x12];

/// How many enemies a fight gets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    /// Enemies per enemy the game places, in percent (100 = as the game;
    /// 200 = each one doubled; 150 = every other one doubled).
    pub percent: u16,
    /// No copies once this many enemies are alive.
    pub max_alive: u8,
    /// How far beside the original a copy stands (game units; the
    /// generators keep 100 clear).
    pub spacing: f32,
}

impl Scale {
    pub const MIN_PERCENT: u16 = 100;
    pub const MAX_PERCENT: u16 = 400;
    pub const DEFAULT_MAX_ALIVE: u8 = 16;
    pub const DEFAULT_SPACING: f32 = 60.0;

    pub fn percent(percent: u16) -> Scale {
        Scale {
            percent,
            max_alive: Self::DEFAULT_MAX_ALIVE,
            spacing: Self::DEFAULT_SPACING,
        }
    }

    /// Copies to add for one placed enemy. `seed` picks which enemies get
    /// the fractional part (the same seed always answers the same).
    pub fn extra(&self, seed: u32) -> u32 {
        let p = self.percent.clamp(Self::MIN_PERCENT, Self::MAX_PERCENT) as u32 - 100;
        let whole = p / 100;
        let frac = p % 100;
        whole + u32::from(frac > 0 && mix(seed) % 100 < frac)
    }
}

/// Where the scale comes from, asked at each placement.
pub trait ScaleSource: Send {
    fn scale(&mut self, g: &mut dyn Guest) -> Option<Scale>;
}

impl<F: FnMut(&mut dyn Guest) -> Option<Scale> + Send> ScaleSource for F {
    fn scale(&mut self, g: &mut dyn Guest) -> Option<Scale> {
        self(g)
    }
}

/// A scale a mode (or a test) sets from the host; wins over the source.
pub type Override = Arc<Mutex<Option<Scale>>>;

/// Counts, for logs and tests.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Enemies the game placed through the two callers.
    pub placed: u64,
    /// Copies added.
    pub added: u64,
    /// Copies wanted but not made (cap reached, pool full).
    pub refused: u64,
    /// Placements left alone (story enemies, bosses).
    pub kept: u64,
}

pub type StatsHandle = Arc<Mutex<Stats>>;

/// Fighters alive now: the works on `classWORK_MAN`'s two character
/// lists (+4 and +8; the arena's gladiators are on the second) with life
/// left, without works going away (bodies stay on the list with life -1).
/// Allies count too: it is only a cap.
pub fn alive(g: &mut dyn Guest) -> usize {
    let mut n = 0;
    for head in LISTS {
        let mut p = g.read_u32(head);
        let mut guard = 0;
        while p != 0 && guard < 4096 {
            let w = g.read_u32(p + 4);
            if w != 0 && g.read_u8(w + EM_FLAG) & EM_GONE == 0 && g.read_i16(w + EM_LIFE) > 0 {
                n += 1;
            }
            p = g.read_u32(p);
            guard += 1;
        }
    }
    n
}

/// One work on a `classWORK_MAN` list, read from the host: (address, id,
/// `mFlag`, character group, life).
pub fn works_in(m: &mut crate::Machine, head: u32) -> Vec<(u32, u8, u8, u8, i16)> {
    let rd32 =
        |m: &mut crate::Machine, a: u32| u32::from_le_bytes([0, 1, 2, 3].map(|i| m.ram.rd(a + i)));
    let mut v = Vec::new();
    let mut p = rd32(m, head);
    while p != 0 && v.len() < 4096 {
        let w = rd32(m, p + 4);
        if w != 0 {
            let life = i16::from_le_bytes([m.ram.rd(w + EM_LIFE), m.ram.rd(w + EM_LIFE + 1)]);
            v.push((
                w,
                m.ram.rd(w + EM_ID),
                m.ram.rd(w + EM_FLAG),
                m.ram.rd(w + 0x450),
                life,
            ));
        }
        p = rd32(m, p);
    }
    v
}

/// [`alive`] from the host, between frames.
pub fn alive_in(m: &mut crate::Machine) -> usize {
    LISTS
        .iter()
        .map(|&h| {
            works_in(m, h)
                .iter()
                .filter(|w| w.2 & EM_GONE == 0 && w.4 > 0)
                .count()
        })
        .sum()
}

/// Whether `em` (an enemy just placed) is one copies may be made of.
pub fn copyable(g: &mut dyn Guest, em: u32, msg_no: i32) -> bool {
    if msg_no >= 0 {
        return false;
    }
    !BOSS_IDS.contains(&g.read_u8(em + EM_ID))
}

/// Where copy `k` (from 0) of the enemy at `orig` stands: beside it, then
/// behind it as seen from `player`, on the same height.
pub fn spot(orig: [Ps2F32; 3], player: Option<[Ps2F32; 3]>, k: u32, spacing: f32) -> [Ps2F32; 3] {
    let f = Ps2F32::from_f32_bits;
    let (mut ux, mut uz) = (f(1.0), Ps2F32::ZERO);
    if let Some(p) = player {
        let (dx, dz) = (orig[0] - p[0], orig[2] - p[2]);
        let len = (dx * dx + dz * dz).sqrt();
        if len.to_f64() > 1.0 {
            ux = dx / len;
            uz = dz / len;
        }
    }
    // (along, across) steps: right, left, behind, behind right, behind
    // left, then further back.
    const STEPS: [(i32, i32); 6] = [(0, 1), (0, -1), (1, 0), (1, 1), (1, -1), (2, 0)];
    let (a, c) = STEPS
        .get(k as usize)
        .copied()
        .unwrap_or((2 + k as i32 - 5, 0));
    let s = f(spacing);
    let a = f(a as f32) * s;
    let c = f(c as f32) * s;
    // Across is the direction turned a quarter: (-uz, ux).
    [
        orig[0] + ux * a - uz * c,
        orig[1],
        orig[2] + uz * a + ux * c,
    ]
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn read_vec(g: &mut dyn Guest, a: u32) -> [Ps2F32; 3] {
    [g.read_f32(a), g.read_f32(a + 4), g.read_f32(a + 8)]
}

/// The hook (see the module notes).
pub struct EnemyHooks {
    source: Box<dyn ScaleSource>,
    over: Override,
    stats: StatsHandle,
    /// (original, copy) placed during the current caller; the caller sets
    /// the original's file id after `character_set`, the copies get it when
    /// the caller returns.
    pending: Vec<(u32, u32)>,
    /// Inside one of the two callers.
    depth: u32,
}

impl EnemyHooks {
    pub fn new(source: Box<dyn ScaleSource>, over: Override, stats: StatsHandle) -> EnemyHooks {
        EnemyHooks {
            source,
            over,
            stats,
            pending: Vec::new(),
            depth: 0,
        }
    }

    fn stats(&self) -> std::sync::MutexGuard<'_, Stats> {
        self.stats.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn scale(&mut self, g: &mut dyn Guest) -> Option<Scale> {
        let over = *self.over.lock().unwrap_or_else(|e| e.into_inner());
        over.or_else(|| self.source.scale(g))
            .filter(|s| s.percent > 100)
    }

    fn placed(&mut self, cx: &mut HookCx<'_>, call: &Call, em: u32) {
        let g = cx.guest();
        let Some(scale) = self.scale(g) else { return };
        self.stats().placed += 1;
        let msg_no = call.int.get(5).copied().unwrap_or(u64::MAX) as i32;
        if !copyable(g, em, msg_no) {
            self.stats().kept += 1;
            return;
        }
        let orig = read_vec(g, em + EM_SET_POS);
        let seed = em
            ^ (call.int.get(1).copied().unwrap_or(0) as u32).wrapping_mul(0x9e37_79b9)
            ^ orig[0].to_bits()
            ^ orig[2].to_bits().rotate_left(13);
        let n = scale.extra(seed);
        if n == 0 {
            return;
        }
        let pl = g.read_u32(PLAYER);
        let player = (pl != 0).then(|| read_vec(g, pl + 0x90));
        for k in 0..n {
            if alive(g) >= scale.max_alive as usize {
                self.stats().refused += (n - k) as u64;
                return;
            }
            let (copy, _) = g.call(CHARACTER_SET, &call.int, &call.float);
            let copy = copy as u32;
            if copy == 0 {
                self.stats().refused += (n - k) as u64;
                return;
            }
            let p = spot(orig, player, k, scale.spacing);
            for (i, v) in p.iter().enumerate() {
                g.write_f32(copy + EM_SET_POS + 4 * i as u32, *v);
            }
            self.pending.push((em, copy));
            self.stats().added += 1;
        }
    }
}

impl CallHook for EnemyHooks {
    fn name(&self) -> &str {
        "more-enemies"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = *self.stats();
        w.u64(s.placed);
        w.u64(s.added);
        w.u64(s.refused);
        w.u64(s.kept);
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let s = Stats { placed: r.u64()?, added: r.u64()?, refused: r.u64()?, kept: r.u64()? };
        *self.stats() = s;
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(*self.stats()))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<Stats>() {
            *self.stats() = *s;
        }
    }

    fn addrs(&self) -> Vec<u32> {
        vec![CHARACTER_SET, ENEMY_SET_BY_FILE, APPEND_CHARACTER_SET]
    }

    fn before(&mut self, _cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != CHARACTER_SET {
            self.depth += 1;
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        match call.addr {
            CHARACTER_SET => {
                let em = call.ret.map_or(0, |r| r.0 as u32);
                if em != 0
                    && self.depth > 0
                    && matches!(call.caller, ENEMY_SET_BY_FILE | APPEND_CHARACTER_SET)
                {
                    self.placed(cx, call, em);
                }
            }
            _ => {
                self.depth = self.depth.saturating_sub(1);
                let g = cx.guest();
                for (orig, copy) in self.pending.drain(..) {
                    let id = g.read_u8(orig + EM_FILE_ID);
                    g.write_u8(copy + EM_FILE_ID, id);
                }
            }
        }
    }
}

/// Installs the hook in `m`. Returns the override handle and the counts.
pub fn install(m: &mut crate::Machine, source: Box<dyn ScaleSource>) -> (Override, StatsHandle) {
    let over: Override = Default::default();
    let stats: StatsHandle = Default::default();
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(EnemyHooks::new(
        source,
        over.clone(),
        stats.clone(),
    )));
    (over, stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_copies_by_percent() {
        assert_eq!(Scale::percent(100).extra(7), 0);
        assert_eq!(Scale::percent(200).extra(7), 1);
        assert_eq!(Scale::percent(300).extra(7), 2);
        assert_eq!(Scale::percent(9000).extra(7), 3);
        // 150%: about half the placements get one copy, always the same ones.
        let n: u32 = (0..1000).map(|s| Scale::percent(150).extra(s)).sum();
        assert!((400..600).contains(&n), "{n}");
        assert_eq!(Scale::percent(150).extra(42), Scale::percent(150).extra(42));
    }

    #[test]
    fn copies_stand_beside_then_behind() {
        let f = Ps2F32::from_f32_bits;
        let o = [f(100.0), f(5.0), f(0.0)];
        let p = Some([f(0.0), f(0.0), f(0.0)]);
        let at = |k| spot(o, p, k, 60.0).map(|v| v.to_f64() as f32);
        // Away from the player is +x; across is +z.
        assert_eq!(at(0), [100.0, 5.0, 60.0]);
        assert_eq!(at(1), [100.0, 5.0, -60.0]);
        assert_eq!(at(2), [160.0, 5.0, 0.0]);
        // No player: still a spot, on the same height.
        assert_eq!(spot(o, None, 0, 60.0)[1].to_f64() as f32, 5.0);
    }
}
