//! The port's side of a test: a [`Guest`] over the oracle's memory.
//!
//! The port reads the same memory the original will see (the loaded ELF plus
//! the case's arenas). Its stores go to an overlay, so the oracle's memory
//! is untouched until the original runs, and every store and call is logged
//! for comparison.

use std::collections::BTreeMap;

use ee_oracle::mem::RAM_SIZE;
use ee_oracle::Memory;
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::respond::Responder;

/// Canonical form of an address, so the kernel and uncached mirrors of main
/// RAM compare equal to the plain address.
pub fn canonical(addr: u32) -> u32 {
    match addr >> 28 {
        0x0 | 0x2 | 0x3 | 0x8 | 0x9 | 0xA | 0xB if addr & 0x0FFF_FFFF < RAM_SIZE => {
            addr & 0x0FFF_FFFF
        }
        _ => addr,
    }
}

/// A call the port made through [`Guest::call`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortCall {
    /// 1 for a call made by the function under test.
    pub depth: u32,
    pub target: u32,
    pub ints: Vec<u64>,
    pub floats: Vec<Ps2F32>,
    /// For an isolated call: the arguments as compared, with the bytes
    /// behind stack pointers.
    pub isolated: Option<crate::respond::CallArgs>,
}

/// The first thing the port did that the original could not have done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortFault {
    /// A load or store at an unmapped or misaligned address.
    Access { addr: u32, size: u32, write: bool },
    /// A call to a function that is neither isolated nor ported.
    Call { target: u32 },
    /// Calls nested deeper than [`MAX_DEPTH`].
    TooDeep,
    /// More loads, stores and calls than the budget (a runaway loop).
    OverBudget,
    /// The port panicked (index out of range, overflow, ...).
    Panic(String),
}

/// Panic payload that stops a port which went over its budget. The runner
/// catches it; nothing else should.
pub struct Stop;

/// Stack-band accesses that cost the port one unit of budget. A port keeps
/// its locals in its own frame, and `rt::Mem` writes the whole frame out
/// and back around every call, so a function with large local vectors
/// makes many times the original's frame traffic for the same work. The
/// original's limit counts instructions, which that traffic is not part
/// of. Frame accesses still cost something, so a loop over locals alone
/// is still stopped.
pub const STACK_PER_STEP: u32 = 64;

/// Port-to-port call nesting limit.
pub const MAX_DEPTH: u32 = 64;

/// Ported functions the guest can dispatch a non-isolated call to.
pub type Dispatch = BTreeMap<u32, crate::PortFn>;

pub struct PortGuest<'a> {
    base: &'a Memory,
    overlay: BTreeMap<u32, u8>,
    /// Every store in program order: (canonical address, size, value).
    pub writes: Vec<(u32, u32, u128)>,
    pub calls: Vec<PortCall>,
    pub fault: Option<PortFault>,
    responder: &'a Responder,
    dispatch: &'a Dispatch,
    depth: u32,
    /// Loads, stores and calls left before the port is stopped.
    pub budget: u64,
    /// Stack-band accesses since the last one that spent budget (see
    /// [`STACK_PER_STEP`]).
    stack_ops: u32,
    /// The port reached a stop callee (see `Signature::stop_at`).
    pub stopped: bool,
    /// Hardware registers: loads and stores in the model's windows go here
    /// instead of faulting (see [`crate::hw`]).
    pub hw: Option<sor_platform::hw::Hardware>,
}

impl<'a> PortGuest<'a> {
    pub fn new(base: &'a Memory, responder: &'a Responder, dispatch: &'a Dispatch) -> Self {
        PortGuest {
            base,
            overlay: BTreeMap::new(),
            writes: Vec::new(),
            calls: Vec::new(),
            fault: None,
            responder,
            dispatch,
            depth: 0,
            budget: u64::MAX,
            stack_ops: 0,
            stopped: false,
            hw: None,
        }
    }

    /// Count one access; stop the port when the budget is spent.
    fn spend(&mut self) {
        if self.budget == 0 {
            self.fault(PortFault::OverBudget);
        }
        self.budget -= 1;
    }

    /// Record the fault and stop the port: what it does after a fault means
    /// nothing, and a loop over a wild count would run for 2^32 rounds.
    fn fault(&mut self, f: PortFault) -> ! {
        if self.fault.is_none() {
            self.fault = Some(f);
        }
        std::panic::panic_any(Stop);
    }

    fn check(&mut self, addr: u32, size: u32, write: bool) -> bool {
        if ee_oracle::is_stack(addr) {
            self.stack_ops += 1;
            if self.stack_ops >= STACK_PER_STEP {
                self.stack_ops = 0;
                self.spend();
            }
        } else {
            self.spend();
        }
        // Mapped and aligned exactly when the oracle's memory accepts it.
        if self.base.read(addr, size).is_err() {
            self.fault(PortFault::Access { addr, size, write });
        }
        true
    }

    fn read(&mut self, addr: u32, size: u32) -> u128 {
        if self.hw.is_some() && addr % size == 0 && crate::hw::claims(addr, size) {
            self.spend();
            let hw = self.hw.as_mut().expect("checked");
            return crate::hw::read(hw, addr, size);
        }
        if !self.check(addr, size, false) {
            return 0;
        }
        let mut v = 0u128;
        for i in (0..size).rev() {
            let a = canonical(addr + i);
            let b = match self.overlay.get(&a) {
                Some(&b) => b,
                None => self.base.read(addr + i, 1).map(|b| b as u8).unwrap_or(0),
            };
            v = (v << 8) | u128::from(b);
        }
        v
    }

    /// Bytes as the port sees them now, without spending budget; empty when
    /// any of them is unmapped.
    pub fn peek(&self, addr: u32, len: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(len as usize);
        for i in 0..len {
            let a = addr.wrapping_add(i);
            match self.overlay.get(&canonical(a)) {
                Some(&b) => out.push(b),
                None => match self.base.read(a, 1) {
                    Ok(b) => out.push(b as u8),
                    Err(_) => return Vec::new(),
                },
            }
        }
        out
    }

    fn write(&mut self, addr: u32, size: u32, v: u128) {
        if self.hw.is_some() && addr % size == 0 && crate::hw::claims(addr, size) {
            self.spend();
            let mut hw = self.hw.take().expect("checked");
            crate::hw::write(&mut hw, &mut PortMem(self), addr, size, v);
            self.hw = Some(hw);
            return;
        }
        if !self.check(addr, size, true) {
            return;
        }
        let c = canonical(addr);
        for i in 0..size {
            self.overlay.insert(c + i, (v >> (8 * i)) as u8);
        }
        self.writes.push((c, size, v & mask(size)));
    }
}

/// The port's memory as the hardware model's DMA sees it: like the
/// original's side, a byte outside memory reads as zero and is not written.
struct PortMem<'g, 'a>(&'g mut PortGuest<'a>);

impl sor_platform::GuestMem for PortMem<'_, '_> {
    // A transfer is the hardware's work, not the port's: it spends none of
    // the port's budget, as it takes the original no instructions.
    fn read_u8(&mut self, addr: u32) -> u8 {
        if ee_oracle::is_stack(addr) {
            return 0;
        }
        self.0.peek(addr, 1).first().copied().unwrap_or(0)
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        if self.0.base.read(addr, 1).is_ok() {
            let c = canonical(addr);
            self.0.overlay.insert(c, v);
            self.0.writes.push((c, 1, u128::from(v)));
        }
    }
}

fn mask(size: u32) -> u128 {
    if size >= 16 {
        u128::MAX
    } else {
        (1u128 << (8 * size)) - 1
    }
}

impl Guest for PortGuest<'_> {
    fn read_u8(&mut self, addr: u32) -> u8 {
        self.read(addr, 1) as u8
    }
    fn read_u16(&mut self, addr: u32) -> u16 {
        self.read(addr, 2) as u16
    }
    fn read_u32(&mut self, addr: u32) -> u32 {
        self.read(addr, 4) as u32
    }
    fn read_u64(&mut self, addr: u32) -> u64 {
        self.read(addr, 8) as u64
    }
    fn read_u128(&mut self, addr: u32) -> u128 {
        self.read(addr, 16)
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        self.write(addr, 1, v.into());
    }
    fn write_u16(&mut self, addr: u32, v: u16) {
        self.write(addr, 2, v.into());
    }
    fn write_u32(&mut self, addr: u32, v: u32) {
        self.write(addr, 4, v.into());
    }
    fn write_u64(&mut self, addr: u32, v: u64) {
        self.write(addr, 8, v.into());
    }
    fn write_u128(&mut self, addr: u32, v: u128) {
        self.write(addr, 16, v);
    }

    fn call(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        self.spend();
        if self.responder.isolates(addr) {
            let responder = self.responder;
            let (args, answer) = responder.respond(addr, int, float, &mut |a, n| self.peek(a, n));
            self.calls.push(PortCall {
                depth: self.depth + 1,
                target: addr,
                ints: int.to_vec(),
                floats: float.to_vec(),
                isolated: Some(args),
            });
            if responder.stops_at(addr) {
                self.stopped = true;
                std::panic::panic_any(Stop);
            }
            return answer;
        }
        self.calls.push(PortCall {
            depth: self.depth + 1,
            target: addr,
            ints: int.to_vec(),
            floats: float.to_vec(),
            isolated: None,
        });
        let Some(&run) = self.dispatch.get(&addr) else {
            self.fault(PortFault::Call { target: addr });
        };
        if self.depth >= MAX_DEPTH {
            self.fault(PortFault::TooDeep);
        }
        self.depth += 1;
        let r = run(self, int, float);
        self.depth -= 1;
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_reads_back_and_leaves_base_alone() {
        let mut mem = Memory::new();
        mem.write_u32(0x1000, 0x1122_3344).unwrap();
        let resp = Responder::default();
        let dispatch = Dispatch::new();
        let mut g = PortGuest::new(&mem, &resp, &dispatch);
        assert_eq!(g.read_u32(0x1000), 0x1122_3344);
        g.write_u8(0x2000_1001, 0xAA); // uncached mirror
        assert_eq!(g.read_u32(0x8000_1000), 0x1122_AA44);
        assert_eq!(g.writes, vec![(0x1001, 1, 0xAA)]);
        assert_eq!(mem.read_u32(0x1000).unwrap(), 0x1122_3344);
        assert!(g.fault.is_none());
        let stop = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.read_u32(0x1002)));
        assert!(stop.unwrap_err().is::<Stop>());
        assert_eq!(
            g.fault,
            Some(PortFault::Access {
                addr: 0x1002,
                size: 4,
                write: false
            })
        );
    }

    #[test]
    fn unknown_call_faults() {
        let mem = Memory::new();
        let resp = Responder::default();
        let dispatch = Dispatch::new();
        let mut g = PortGuest::new(&mem, &resp, &dispatch);
        let stop = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            g.call(0x123456, &[1], &[]);
        }));
        assert!(stop.unwrap_err().is::<Stop>());
        assert_eq!(g.fault, Some(PortFault::Call { target: 0x123456 }));
        assert_eq!(g.calls.len(), 1);
    }

    #[test]
    fn budget_stops_a_runaway_port() {
        let mem = Memory::new();
        let resp = Responder::default();
        let dispatch = Dispatch::new();
        let mut g = PortGuest::new(&mem, &resp, &dispatch);
        g.budget = 10;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| loop {
            g.write_u32(0x1000, 1);
        }));
        assert!(r.unwrap_err().is::<Stop>());
        assert_eq!(g.fault, Some(PortFault::OverBudget));
        assert_eq!(g.writes.len(), 10);
    }

    #[test]
    fn frame_traffic_costs_a_fraction_of_the_budget() {
        let mem = Memory::new();
        let resp = Responder::default();
        let dispatch = Dispatch::new();
        let mut g = PortGuest::new(&mem, &resp, &dispatch);
        let sp = ee_oracle::STACK_TOP - 0x100;
        assert!(ee_oracle::is_stack(sp));
        g.budget = 10;
        for _ in 0..(STACK_PER_STEP * 9) {
            g.write_u32(sp, 1);
        }
        assert_eq!(g.fault, None);
        assert_eq!(g.budget, 1);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| loop {
            g.write_u32(sp, 1);
        }));
        assert!(r.unwrap_err().is::<Stop>());
        assert_eq!(g.fault, Some(PortFault::OverBudget));
    }
}
