//! More blood on the ground: raises the game's cap of 64 blood pools.
//!
//! Blood that lands on the floor or a wall (`classEFC18` blood_earth /
//! blood_earth2) enters a `classQUEUE` at 0x4f57f0 that holds 64 entries
//! (`Queue_set` 0x350e60). When a 65th comes, the queue sets the oldest
//! pool's `mQueue_flag` and that pool fades away. With a higher limit
//! (the host sets [`Handle`]), the pool the game pushes out keeps its flag
//! clear and waits in a host list instead; only once that list is full
//! too does its oldest pool get the flag and fade, as the game would have
//! done. The game's own queue, and what `Queue_set` returns, stay as they
//! are.
//!
//! At the original limit (64) nothing is touched, so the game runs exactly
//! as on the PS2. With more pools the fades come later, and the fade uses
//! the game's random numbers, so later random rolls differ from an
//! original run (the pools themselves are only pictures).
//!
//! The list is emptied when the game resets the queue (each area). It is
//! not kept in save snapshots (after loading one, pools that were waiting
//! stay until the area changes) but it is in online hand-overs and rewind
//! points: which pool fades next decides the game's random rolls, so two
//! PCs (or a frame played again after going back) must agree on it.
//! Before a waiting pool gets its flag it is checked to still be the same
//! blood effect.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};

/// `classQUEUE::Queue_set`.
const QUEUE_SET: u32 = 0x350e60;
/// `classQUEUE::init`.
const QUEUE_INIT: u32 = 0x350f50;
/// The blood queue (`classQUEUE`: `mNum`, then a list head and 64 entries
/// of `QUEUE { addr, next, prev }`).
const BLOOD_QUEUE: u32 = 0x4f57f0;
/// What the game keeps.
pub const ORIGINAL: u32 = 64;
/// Most pools allowed (the effect work pool holds 1024 of everything).
pub const MAX: u32 = 512;
/// `classEFC18::mQueue_flag`, from the effect's start.
const QUEUE_FLAG: u32 = 0x98;

/// How many blood pools may stay (64 = the game's own limit).
#[derive(Clone)]
pub struct Handle(Arc<AtomicU32>);

impl Default for Handle {
    fn default() -> Self {
        Handle(Arc::new(AtomicU32::new(ORIGINAL)))
    }
}

impl Handle {
    pub fn new(limit: u32) -> Self {
        let h = Handle::default();
        h.set(limit);
        h
    }
    pub fn set(&self, limit: u32) {
        self.0.store(limit.clamp(ORIGINAL, MAX), Ordering::Relaxed);
    }
    pub fn get(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

/// Hooks the blood queue; the host changes the limit through `shared`.
pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(BloodLimit { shared, waiting: VecDeque::new(), pushed: None }));
}

/// A pool waiting in the host list: its flag's address and the effect's
/// type data (`classEFC_WORK` +0, set when a work is handed out), to check
/// it is still the same effect.
#[derive(Clone)]
struct Waiting {
    flag: u32,
    id: u64,
}

fn effect_id(g: &mut dyn sor_sim::guest::Guest, flag: u32) -> u64 {
    let base = flag.wrapping_sub(QUEUE_FLAG);
    u64::from(g.read_u32(base)) | (u64::from(g.read_u32(base + 4)) << 32)
}

struct BloodLimit {
    shared: Handle,
    waiting: VecDeque<Waiting>,
    /// The flag of the pool the current `Queue_set` call pushes out.
    pushed: Option<u32>,
}

fn trace() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("SOR_BLOOD_TRACE").is_some())
}

impl CallHook for BloodLimit {
    fn name(&self) -> &str {
        "blood limit"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![QUEUE_SET, QUEUE_INIT]
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        w.len(self.waiting.len());
        for x in &self.waiting {
            w.u32(x.flag);
            w.u64(x.id);
        }
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let n = r.len(MAX as usize + 1)?;
        let mut waiting = VecDeque::with_capacity(n);
        for _ in 0..n {
            waiting.push_back(Waiting { flag: r.u32()?, id: r.u64()? });
        }
        self.waiting = waiting;
        self.pushed = None;
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(self.waiting.clone()))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(w) = state.downcast_ref::<VecDeque<Waiting>>() {
            self.waiting = w.clone();
        }
        self.pushed = None;
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.int.first().map(|&v| v as u32) != Some(BLOOD_QUEUE) {
            return;
        }
        if call.addr == QUEUE_INIT {
            if trace() {
                eprintln!("[blood] queue reset, {} waiting dropped", self.waiting.len());
            }
            self.waiting.clear();
            return;
        }
        self.pushed = None;
        let limit = self.shared.get();
        let g = cx.guest();
        if limit <= ORIGINAL && self.waiting.is_empty() {
            return;
        }
        if g.read_u32(BLOOD_QUEUE) >= ORIGINAL {
            // The oldest entry: the list head's `next`.
            let oldest = g.read_u32(BLOOD_QUEUE + 4 + 4);
            let flag = g.read_u32(oldest);
            if flag != 0 {
                self.pushed = Some(flag);
            }
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != QUEUE_SET || call.int.first().map(|&v| v as u32) != Some(BLOOD_QUEUE) {
            return;
        }
        let Some(flag) = self.pushed.take() else { return };
        let limit = self.shared.get();
        let g = cx.guest();
        if limit > ORIGINAL {
            // The game set the flag: clear it, the pool waits here.
            g.write_u32(flag, 0);
            let id = effect_id(g, flag);
            self.waiting.push_back(Waiting { flag, id });
        }
        // Over the limit (or the limit lowered): the oldest waiting pools
        // fade, as the game's queue would have made them.
        let keep = limit.saturating_sub(ORIGINAL) as usize;
        while self.waiting.len() > keep {
            let Some(w) = self.waiting.pop_front() else { break };
            let same = effect_id(g, w.flag) == w.id && g.read_u32(w.flag) == 0;
            if same {
                g.write_u32(w.flag, 1);
            }
            if trace() {
                eprintln!("[blood] pool {:#x} fades ({}), {} waiting", w.flag, if same { "ok" } else { "gone" }, self.waiting.len());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{HookCx, HookHost};
    use sor_ps2::Ps2F32;
    use sor_sim::guest::Guest;

    /// Flat RAM (8 MiB) with no game calls.
    struct Ram(Vec<u8>);

    impl Ram {
        fn rd<const N: usize>(&self, a: u32) -> [u8; N] {
            self.0[a as usize..a as usize + N].try_into().unwrap()
        }
        fn wr(&mut self, a: u32, b: &[u8]) {
            self.0[a as usize..a as usize + b.len()].copy_from_slice(b);
        }
    }

    impl Guest for Ram {
        fn read_u8(&mut self, a: u32) -> u8 {
            self.0[a as usize]
        }
        fn read_u16(&mut self, a: u32) -> u16 {
            u16::from_le_bytes(self.rd(a))
        }
        fn read_u32(&mut self, a: u32) -> u32 {
            u32::from_le_bytes(self.rd(a))
        }
        fn read_u64(&mut self, a: u32) -> u64 {
            u64::from_le_bytes(self.rd(a))
        }
        fn read_u128(&mut self, a: u32) -> u128 {
            u128::from_le_bytes(self.rd(a))
        }
        fn write_u8(&mut self, a: u32, v: u8) {
            self.wr(a, &[v])
        }
        fn write_u16(&mut self, a: u32, v: u16) {
            self.wr(a, &v.to_le_bytes())
        }
        fn write_u32(&mut self, a: u32, v: u32) {
            self.wr(a, &v.to_le_bytes())
        }
        fn write_u64(&mut self, a: u32, v: u64) {
            self.wr(a, &v.to_le_bytes())
        }
        fn write_u128(&mut self, a: u32, v: u128) {
            self.wr(a, &v.to_le_bytes())
        }
        fn call(&mut self, _: u32, _: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
            (0, Ps2F32::ZERO)
        }
    }

    impl HookHost for Ram {
        fn take_machine(&mut self) -> Box<crate::Machine> {
            unreachable!()
        }
        fn put_machine(&mut self, _: Box<crate::Machine>) {}
    }

    /// Effect `i`'s flag: fake effects 0xc0 apart from 0x600000, each with
    /// its own type data.
    fn flag(i: u32) -> u32 {
        0x60_0000 + i * 0xc0 + QUEUE_FLAG
    }

    /// Adds `n` pools through the game's `Queue_set` with the hook around
    /// it; returns which pools got the fade flag and what each call
    /// returned.
    fn run(limit: u32, n: u32) -> (Vec<bool>, Vec<u64>) {
        let mut ram = Ram(vec![0; 8 << 20]);
        for i in 0..n {
            ram.write_u32(flag(i) - QUEUE_FLAG, 0x1800_0000 + i);
        }
        sor_sim::gen::c_queue::init_350f50(&mut ram, BLOOD_QUEUE);
        let mut h = BloodLimit { shared: Handle::new(limit), waiting: VecDeque::new(), pushed: None };
        let mut rets = Vec::new();
        for i in 0..n {
            let mut call = Call { addr: QUEUE_SET, caller: 0, int: vec![u64::from(BLOOD_QUEUE), u64::from(flag(i))], float: vec![], ret: None };
            h.before(&mut HookCx::new(&mut ram), &mut call);
            rets.push(u64::from(sor_sim::gen::c_queue::queue_set_350e60(&mut ram, BLOOD_QUEUE, flag(i))));
            h.after(&mut HookCx::new(&mut ram), &mut call);
        }
        ((0..n).map(|i| ram.read_u32(flag(i)) != 0).collect(), rets)
    }

    #[test]
    fn original_limit_is_the_games() {
        let (faded, _) = run(ORIGINAL, 100);
        assert_eq!(faded.iter().filter(|&&f| f).count(), 36);
        assert!(faded[..36].iter().all(|&f| f) && faded[36..].iter().all(|&f| !f));
    }

    #[test]
    fn higher_limit_keeps_more_and_returns_the_same() {
        let (faded, rets) = run(100, 150);
        // 150 pools, 100 kept: the 50 oldest fade, in order.
        assert_eq!(faded.iter().filter(|&&f| f).count(), 50);
        assert!(faded[..50].iter().all(|&f| f) && faded[50..].iter().all(|&f| !f));
        // What the game sees from Queue_set does not change.
        assert_eq!(rets, run(ORIGINAL, 150).1);
        let (faded, _) = run(256, 200);
        assert!(faded.iter().all(|&f| !f));
    }
}
