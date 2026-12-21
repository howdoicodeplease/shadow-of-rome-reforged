//! Call hooks: code outside the game that runs before or after a game
//! function, chosen by its retail address.
//!
//! This is the one seam through which anything that is not the original
//! game reacts to, or changes, a game call: mods (`sor-mod`) and, later,
//! the native renderer's item builders (`native/docs/PLAN.md`, phase 0
//! step 2). With no hooks installed ([`Machine::hooks`] is `None`) a call
//! costs one `Option` check more than before and nothing else changes.
//!
//! A hook sees the call's arguments and may change them, may answer the
//! call itself (the original then does not run) and may change the value
//! it returns. Hooks run on the guest thread that made the call, in the
//! order the game made its calls, so a run with the same hooks and input is
//! as deterministic as one without.
//!
//! While a hook runs, the hook list is out of the machine: game functions a
//! hook calls through [`HookCx::guest`] run unhooked.

use std::collections::HashMap;

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::Machine;

/// One game call, as hooks see it.
#[derive(Debug, Clone)]
pub struct Call {
    /// Retail address of the function called.
    pub addr: u32,
    /// The function that made the call (0 when not known).
    pub caller: u32,
    /// Integer arguments (`a0`-`a3`, `t0`-`t3`, then the stack).
    pub int: Vec<u64>,
    /// Float arguments (`f12`-`f19`).
    pub float: Vec<Ps2F32>,
    /// `$v0` and `$f0`. A `before` hook that sets this answers the call:
    /// the original does not run. In `after` it holds what the call
    /// returned, and changing it changes what the caller sees.
    pub ret: Option<(u64, Ps2F32)>,
}

/// What a hook can reach while it runs.
pub trait HookHost: Guest {
    /// Takes the machine out of the running guest thread, for code that
    /// needs it by value (a script engine that owns its state). Nothing may
    /// touch guest memory through [`Guest`] until [`HookHost::put_machine`]
    /// gives it back.
    fn take_machine(&mut self) -> Box<Machine>;
    fn put_machine(&mut self, m: Box<Machine>);
}

/// The running guest, lent to a hook.
pub struct HookCx<'a> {
    host: &'a mut dyn HookHost,
}

impl<'a> HookCx<'a> {
    pub fn new(host: &'a mut dyn HookHost) -> Self {
        Self { host }
    }
    /// Guest memory and game calls.
    pub fn guest(&mut self) -> &mut dyn Guest {
        // Trait upcasting (stable since Rust 1.86).
        self.host
    }
    /// Runs `f` with the machine held by value (see [`HookHost::take_machine`]).
    pub fn with_machine<R>(&mut self, f: impl FnOnce(Box<Machine>) -> (Box<Machine>, R)) -> R {
        let m = self.host.take_machine();
        let (m, r) = f(m);
        self.host.put_machine(m);
        r
    }
}

/// Something that wants to see game calls.
pub trait CallHook: Send {
    /// For logs: the mod or system that installed it.
    fn name(&self) -> &str;
    /// The retail addresses this hook wants. Read once, when the hook is
    /// added to [`Hooks`].
    fn addrs(&self) -> Vec<u32>;
    /// Before the call. Set `call.ret` to answer it instead of the game.
    fn before(&mut self, _cx: &mut HookCx<'_>, _call: &mut Call) {}
    /// After the call (also after a call a `before` hook answered).
    fn after(&mut self, _cx: &mut HookCx<'_>, _call: &mut Call) {}
    /// Online play: writes the same state as [`CallHook::rewind_save`] as
    /// bytes, for a player joining a running game. `false`: nothing.
    fn net_save(&self, _w: &mut sor_platform::Writer) -> bool {
        false
    }
    /// Reads what [`CallHook::net_save`] wrote (decode fully before
    /// changing anything).
    fn net_load(&mut self, _r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        Ok(())
    }
    /// Fast rewind (rollback): a copy of whatever state of this hook the
    /// game's future depends on. `None`: nothing (the default).
    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        None
    }
    /// Puts back a copy [`CallHook::rewind_save`] made.
    fn rewind_load(&mut self, _state: &(dyn std::any::Any + Send)) {}
}

/// Code addresses below this are tested in a bitmap (the game's code ends
/// near 0x41f000); anything above goes through the map.
const BITMAP_END: u32 = 0x0080_0000;

/// The installed hooks, with a fast "is this address hooked" test.
#[derive(Default)]
pub struct Hooks {
    bits: Vec<u64>,
    list: Vec<Box<dyn CallHook>>,
    by_addr: HashMap<u32, Vec<usize>>,
    /// Calls seen per hooked address (for the mod report).
    pub counts: HashMap<u32, u64>,
}

impl Hooks {
    pub fn new() -> Self {
        Self {
            bits: vec![0; (BITMAP_END / 4 / 64) as usize],
            ..Self::default()
        }
    }

    /// Adds a hook. Hooks on the same address run in the order added, both
    /// `before` and `after`, so with mods the one loaded last has the last
    /// word.
    pub fn add(&mut self, h: Box<dyn CallHook>) {
        // Debug: SOR_HOOKS_OFF=all or name,name (find a hook that
        // changes something).
        if let Ok(off) = std::env::var("SOR_HOOKS_OFF") {
            if off == "all" || off.split(',').any(|n| n.trim() == h.name()) {
                eprintln!("hooks: {} left out (SOR_HOOKS_OFF)", h.name());
                return;
            }
        }
        if self.bits.is_empty() {
            self.bits = vec![0; (BITMAP_END / 4 / 64) as usize];
        }
        let i = self.list.len();
        for a in h.addrs() {
            if a < BITMAP_END {
                let w = (a / 4) as usize;
                self.bits[w / 64] |= 1 << (w % 64);
            }
            let v = self.by_addr.entry(a).or_default();
            if !v.contains(&i) {
                v.push(i);
            }
        }
        self.list.push(h);
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Names of the installed hooks, in order.
    pub fn names(&self) -> Vec<String> {
        self.list.iter().map(|h| h.name().to_string()).collect()
    }

    /// Hooked addresses.
    pub fn addrs(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.by_addr.keys().copied().collect();
        v.sort_unstable();
        v
    }

    #[inline]
    pub fn wants(&self, addr: u32) -> bool {
        if addr < BITMAP_END {
            let w = (addr / 4) as usize;
            self.bits
                .get(w / 64)
                .is_some_and(|b| b & (1 << (w % 64)) != 0)
        } else {
            self.by_addr.contains_key(&addr)
        }
    }

    pub fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        *self.counts.entry(call.addr).or_default() += 1;
        let Some(ids) = self.by_addr.get(&call.addr).cloned() else {
            return;
        };
        for i in ids {
            self.list[i].before(cx, call);
            if call.ret.is_some() {
                break;
            }
        }
    }

    /// Every hook's state a joining player needs, by hook name.
    pub fn net_save(&self) -> Vec<u8> {
        let mut w = sor_platform::Writer::new();
        for h in &self.list {
            let mut one = sor_platform::Writer::new();
            if h.net_save(&mut one) {
                w.bytes(h.name().as_bytes());
                w.bytes(&one.buf);
            }
        }
        w.buf
    }

    /// Puts back [`Hooks::net_save`]'s states (hooks matched by name; one
    /// not installed here is skipped).
    pub fn net_load(&mut self, data: &[u8]) -> Result<(), String> {
        let mut r = sor_platform::Reader::new(data);
        while !r.is_empty() {
            let name = r.bytes().map_err(|e| format!("{e:?}"))?;
            let body = r.bytes().map_err(|e| format!("{e:?}"))?;
            if let Some(h) = self.list.iter_mut().find(|h| h.name().as_bytes() == &name[..]) {
                let mut hr = sor_platform::Reader::new(&body);
                h.net_load(&mut hr).map_err(|e| format!("{}: {e:?}", String::from_utf8_lossy(&name)))?;
            }
        }
        Ok(())
    }

    /// Every hook's rewind state, in hook order.
    pub fn rewind_save(&self) -> Vec<Option<Box<dyn std::any::Any + Send>>> {
        self.list.iter().map(|h| h.rewind_save()).collect()
    }

    /// Puts back [`Hooks::rewind_save`]'s states (same hooks installed).
    pub fn rewind_load(&mut self, states: &[Option<Box<dyn std::any::Any + Send>>]) {
        for (h, s) in self.list.iter_mut().zip(states) {
            if let Some(s) = s {
                h.rewind_load(&**s);
            }
        }
    }

    pub fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let Some(ids) = self.by_addr.get(&call.addr).cloned() else {
            return;
        };
        for i in ids {
            self.list[i].after(cx, call);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct H(Vec<u32>, &'static str);
    impl CallHook for H {
        fn name(&self) -> &str {
            self.1
        }
        fn addrs(&self) -> Vec<u32> {
            self.0.clone()
        }
    }

    #[test]
    fn wants_only_hooked_addresses() {
        let mut h = Hooks::new();
        assert!(!h.wants(0x12e230));
        h.add(Box::new(H(vec![0x12e230, 0x9000_0000], "a")));
        h.add(Box::new(H(vec![0x12e230], "b")));
        assert!(h.wants(0x12e230));
        assert!(h.wants(0x9000_0000));
        assert!(!h.wants(0x12e234));
        assert!(!h.wants(0x12e22c));
        assert_eq!(h.names(), vec!["a", "b"]);
        assert_eq!(h.addrs(), vec![0x12e230, 0x9000_0000]);
        assert_eq!(h.by_addr[&0x12e230], vec![0, 1]);
    }
}
