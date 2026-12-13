//! VU1 micro-mode interpreter with a pipeline timing model.
//!
//! What it is for: running the game's VU1 programs on synthetic inputs, to
//! check the formulas in `docs/vu1/`, and to report every place where a
//! program's result depends on a pipeline latency (flag reads, Q reads).
//!
//! Arithmetic goes through [`sor_ps2::Ps2F32`], the EE FPU model (no
//! denormals/NaN/Inf, truncation). VU rounding is believed to be close but
//! is NOT verified to be identical; results are a model, like the EE one.
//!
//! Timing model (from the VU user's manual; these numbers are assumptions,
//! which is exactly why every read that depends on them is reported):
//! * One instruction pair issues per cycle; both halves read their inputs at
//!   issue. The upper result, LOI and every lower write land after the lower
//!   half has read its inputs (so an `LOI` is seen from the next slot on).
//! * VF writes (upper FMAC results and lower MOVE/MR32/LQ/MFIR/MFP...) are
//!   usable `fmac` cycles later. Reads of a field still in flight stall the
//!   whole pair (hardware interlock), so VF values follow program order.
//! * MAC and clip flags are NOT interlocked: a flag reader at cycle `t` sees
//!   the newest flag value whose producer issued at or before `t - flag`.
//! * Q is NOT interlocked: DIV/SQRT write Q `div` cycles after issue, RSQRT
//!   `rsqrt` cycles. A new DIV while one is in flight, and WAITQ, stall.
//! * VI results are usable by the next pair.

use crate::vu::Flags;
use sor_ps2::Ps2F32;
use std::collections::BTreeMap;

/// VU1 data memory size in quadwords.
pub const MEM_QW: usize = 1024;

/// Pipeline latencies in cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Latency {
    pub fmac: u64,
    pub flag: u64,
    pub div: u64,
    pub rsqrt: u64,
}

impl Default for Latency {
    fn default() -> Self {
        Latency {
            fmac: 4,
            flag: 4,
            div: 7,
            rsqrt: 13,
        }
    }
}

/// One GIF tag and the qwords that follow it, as XGKICK would send them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GifBlock {
    pub tag: [u32; 4],
    pub data: Vec<[u32; 4]>,
}

impl GifBlock {
    pub fn nloop(&self) -> u32 {
        self.tag[0] & 0x7fff
    }
    pub fn eop(&self) -> bool {
        self.tag[0] & 0x8000 != 0
    }
    pub fn pre(&self) -> bool {
        self.tag[1] & (1 << 14) != 0
    }
    pub fn prim(&self) -> u32 {
        (self.tag[1] >> 15) & 0x7ff
    }
    pub fn flg(&self) -> u32 {
        (self.tag[1] >> 26) & 3
    }
    pub fn nreg(&self) -> u32 {
        let n = self.tag[1] >> 28;
        if n == 0 {
            16
        } else {
            n
        }
    }
    /// Register descriptor `k` (4 bits each, from bit 64).
    pub fn reg(&self, k: u32) -> u32 {
        let bits = u64::from(self.tag[2]) | (u64::from(self.tag[3]) << 32);
        ((bits >> (4 * k)) & 0xf) as u32
    }
}

/// One XGKICK: the address it was issued with and the GIF packet it sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kick {
    pub slot: u32,
    pub addr: u32,
    pub blocks: Vec<GifBlock>,
}

/// What a timing-sensitive read depended on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HazardKind {
    Clip,
    Mac,
    Q,
    /// A branch reads a VI written by the immediately preceding pair.
    BranchVi,
}

/// One dynamic observation of a latency-dependent read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hazard {
    pub kind: HazardKind,
    pub slot: u32,
    /// Slot of the producer whose value was seen (None: the initial value).
    pub seen: Option<u32>,
    /// Cycles from the seen producer becoming visible to this read (>= 0).
    pub slack_old: Option<u64>,
    /// A newer producer still in flight: its slot and the cycles it still needed.
    pub newer: Option<(u32, u64)>,
}

/// Per-slot summary of [`Hazard`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HazardSummary {
    pub count: u64,
    pub seen: Option<u32>,
    pub min_slack_old: Option<u64>,
    pub newer: Option<u32>,
    pub min_newer_wait: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimError {
    Unimplemented { slot: u32, what: String },
    StepLimit,
    PcOutOfRange(u32),
}

impl std::fmt::Display for SimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SimError::Unimplemented { slot, what } => {
                write!(f, "slot {slot}: not implemented: {what}")
            }
            SimError::StepLimit => write!(f, "step limit reached"),
            SimError::PcOutOfRange(pc) => write!(f, "pc {pc} outside the program"),
        }
    }
}

impl std::error::Error for SimError {}

#[derive(Debug, Clone, Copy)]
struct FlagWrite {
    visible: u64,
    slot: u32,
    value: u32,
}

/// The VU1 state.
#[derive(Debug, Clone)]
pub struct Vu1 {
    pub vf: [[u32; 4]; 32],
    pub vi: [u16; 16],
    pub acc: [u32; 4],
    pub q: u32,
    pub i: u32,
    pub p: u32,
    pub mem: Vec<[u32; 4]>,
    pub code: Vec<(u32, u32)>,
    pub top: u16,
    pub itop: u16,
    pub pc: u32,
    pub lat: Latency,
    pub cycle: u64,
    pub kicks: Vec<Kick>,
    pub hazards: Vec<Hazard>,
    /// Slots executed, for coverage.
    pub executed: Vec<u64>,
    clip_hist: Vec<FlagWrite>,
    mac_hist: Vec<FlagWrite>,
    clip_latest: u32,
    vf_ready: [[u64; 4]; 32],
    q_pending: Option<(u64, u32, u32, u64)>, // (ready, value, slot, issue)
    q_src: Option<(u32, u64)>,               // (slot, ready) of the visible Q
    vi_written_at: [Option<(u32, u64)>; 16],
    last_issue: u64,
}

fn f(bits: u32) -> Ps2F32 {
    Ps2F32::from_bits(bits)
}

fn pow2(e: i32) -> Ps2F32 {
    Ps2F32::from_bits(((127 + e) as u32) << 23)
}

const LANES: [u32; 4] = [8, 4, 2, 1];

/// Everything an instruction reads and writes, decoded from the raw words.
struct Pair {
    lower: u32,
    upper: u32,
    flags: Flags,
}

enum UpperOut {
    None,
    Vf(u32, u32, [u32; 4]), // reg, dest, value
    Acc(u32, [u32; 4]),
}

#[derive(Default)]
struct LowerOut {
    vf: Option<(u32, u32, [u32; 4])>,
    vi: Option<(u32, u16)>,
    stores: Vec<(u32, u32, [u32; 4])>, // addr, dest mask, value
    i: Option<u32>,
    p: Option<u32>,
    branch: Option<u32>,
    q_issue: Option<(u32, u64)>, // value, latency
    kick: Option<u32>,
    wait_q: bool,
}

impl Vu1 {
    pub fn new(code: Vec<(u32, u32)>) -> Vu1 {
        let mut vf = [[0u32; 4]; 32];
        vf[0][3] = 0x3f80_0000;
        let n = code.len();
        Vu1 {
            vf,
            vi: [0; 16],
            acc: [0; 4],
            q: 0,
            i: 0,
            p: 0,
            mem: vec![[0; 4]; MEM_QW],
            code,
            top: 0,
            itop: 0,
            pc: 0,
            lat: Latency::default(),
            cycle: 0,
            kicks: Vec::new(),
            hazards: Vec::new(),
            executed: vec![0; n],
            clip_hist: Vec::new(),
            mac_hist: Vec::new(),
            clip_latest: 0,
            vf_ready: [[0; 4]; 32],
            q_pending: None,
            q_src: None,
            vi_written_at: [None; 16],
            last_issue: 0,
        }
    }

    /// Writes a qword of floats.
    pub fn set_f(&mut self, addr: u32, v: [f32; 4]) {
        self.mem[(addr as usize) & (MEM_QW - 1)] = v.map(f32::to_bits);
    }

    pub fn set_u(&mut self, addr: u32, v: [u32; 4]) {
        self.mem[(addr as usize) & (MEM_QW - 1)] = v;
    }

    /// The final 64-bit flag state for tests.
    pub fn clip_flag(&self) -> u32 {
        self.clip_latest
    }

    fn qw(&self, addr: u32) -> [u32; 4] {
        self.mem[(addr as usize) & (MEM_QW - 1)]
    }

    /// Runs from `start` (MSCAL) or from the current pc (MSCNT) until the
    /// E-bit delay slot retires.
    pub fn run(&mut self, start: Option<u32>, max_steps: u64) -> Result<(), SimError> {
        if let Some(s) = start {
            self.pc = s;
        }
        let mut pending_branch: Option<u32> = None;
        let mut end_after: bool = false;
        for _ in 0..max_steps {
            let slot = self.pc;
            let &(lower, upper) = self
                .code
                .get(slot as usize)
                .ok_or(SimError::PcOutOfRange(slot))?;
            self.executed[slot as usize] += 1;
            let pair = Pair {
                lower,
                upper,
                flags: Flags::from_upper(upper),
            };
            let branch = self.step(slot, &pair)?;
            let next = match pending_branch.take() {
                Some(t) => t,
                None => slot + 1,
            };
            if end_after {
                self.pc = next;
                self.drain_q();
                return Ok(());
            }
            if let Some(t) = branch {
                pending_branch = Some(t);
            }
            if pair.flags.e {
                end_after = true;
            }
            self.pc = next;
        }
        Err(SimError::StepLimit)
    }

    fn drain_q(&mut self) {
        // Programs end; the pipeline keeps running, so a pending DIV lands.
        if let Some((ready, v, slot, _)) = self.q_pending.take() {
            self.q = v;
            self.q_src = Some((slot, ready));
        }
    }

    /// VF fields an instruction reads: (reg, lane mask).
    fn reads(&self, p: &Pair) -> Vec<(u32, u32)> {
        let mut r = Vec::new();
        let u = p.upper;
        let (dest, ft, fs) = ((u >> 21) & 0xf, (u >> 16) & 31, (u >> 11) & 31);
        let bcm = LANES[(u & 3) as usize];
        match u & 0x3f {
            0x00..=0x1b => {
                r.push((fs, dest));
                r.push((ft, bcm));
            }
            0x1c..=0x27 => r.push((fs, dest)),
            0x28..=0x2f => {
                if u & 0x3f == 0x2e {
                    r.push((fs, 0xe));
                    r.push((ft, 0xe));
                } else {
                    r.push((fs, dest));
                    r.push((ft, dest));
                }
            }
            0x3c..=0x3f => {
                let idx = (((u >> 6) & 31) << 2) | (u & 3);
                match idx {
                    0x00..=0x0f | 0x18..=0x1b => {
                        r.push((fs, dest));
                        r.push((ft, bcm));
                    }
                    0x10..=0x17 | 0x1d | 0x1c | 0x1e | 0x20..=0x27 => r.push((fs, dest)),
                    0x1f => {
                        r.push((fs, 0xe));
                        r.push((ft, 1));
                    }
                    0x28..=0x2d => {
                        r.push((fs, dest));
                        r.push((ft, dest));
                    }
                    0x2e => {
                        r.push((fs, 0xe));
                        r.push((ft, 0xe));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if !p.flags.i {
            let l = p.lower;
            let (ld, lt, ls) = ((l >> 21) & 0xf, (l >> 16) & 31, (l >> 11) & 31);
            let fsf = LANES[((l >> 21) & 3) as usize];
            let ftf = LANES[((l >> 23) & 3) as usize];
            match l >> 25 {
                0x01 => r.push((ls, ld)), // SQ
                0x40 => {
                    let idx = (((l >> 6) & 31) << 2) | (l & 3);
                    match (l & 0x3f, idx) {
                        (0x3c..=0x3f, 0x30) => r.push((ls, ld)), // MOVE
                        (0x3c..=0x3f, 0x31) => r.push((ls, (ld >> 1) | ((ld & 1) << 3))), // MR32
                        (0x3c..=0x3f, 0x35 | 0x37) => r.push((ls, ld)), // SQI/SQD
                        (0x3c..=0x3f, 0x38 | 0x3a) => {
                            r.push((ls, fsf));
                            r.push((lt, ftf));
                        }
                        (0x3c..=0x3f, 0x39) => r.push((lt, ftf)),
                        (0x3c..=0x3f, 0x3c) => r.push((ls, fsf)), // MTIR
                        (0x3c..=0x3f, 0x70..=0x7e) => r.push((ls, 0xf)),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        r.retain(|&(reg, _)| reg != 0);
        r
    }

    fn step(&mut self, slot: u32, p: &Pair) -> Result<Option<u32>, SimError> {
        // ---- issue cycle ----
        let mut t = self.last_issue + 1;
        for (reg, mask) in self.reads(p) {
            for (lane, &bit) in LANES.iter().enumerate() {
                if mask & bit != 0 {
                    t = t.max(self.vf_ready[reg as usize][lane]);
                }
            }
        }
        let lower_id = if p.flags.i {
            None
        } else {
            Some((p.lower >> 25, ((p.lower >> 6) & 31) << 2 | (p.lower & 3)))
        };
        let is_q_op = matches!(lower_id, Some((0x40, 0x38..=0x3a)));
        if is_q_op || matches!(lower_id, Some((0x40, 0x3b))) {
            if let Some((ready, ..)) = self.q_pending {
                t = t.max(ready);
            }
        }
        self.last_issue = t;
        self.cycle = t;
        // Land a finished DIV.
        if let Some((ready, v, s, _)) = self.q_pending {
            if ready <= t {
                self.q = v;
                self.q_src = Some((s, ready));
                self.q_pending = None;
            }
        }

        // ---- execute both halves on the old state ----
        let up = self.exec_upper(slot, p.upper, t)?;
        let lo = if p.flags.i {
            LowerOut {
                i: Some(p.lower),
                ..LowerOut::default()
            }
        } else {
            self.exec_lower(slot, p.lower, t)?
        };

        // ---- write back ----
        let mut upper_reg = None;
        match up {
            UpperOut::None => {}
            UpperOut::Vf(reg, dest, v) => {
                upper_reg = Some(reg);
                self.write_vf(reg, dest, v, t + self.lat.fmac);
            }
            UpperOut::Acc(dest, v) => {
                for (lane, &bit) in LANES.iter().enumerate() {
                    if dest & bit != 0 {
                        self.acc[lane] = v[lane];
                    }
                }
            }
        }
        if let Some((reg, dest, v)) = lo.vf {
            // When both halves write the same register the upper result wins.
            if upper_reg != Some(reg) {
                self.write_vf(reg, dest, v, t + self.lat.fmac);
            }
        }
        if let Some((reg, v)) = lo.vi {
            if reg != 0 {
                self.vi[reg as usize] = v;
                self.vi_written_at[reg as usize] = Some((slot, t));
            }
        }
        for (addr, dest, v) in lo.stores {
            let q = &mut self.mem[(addr as usize) & (MEM_QW - 1)];
            for (lane, &bit) in LANES.iter().enumerate() {
                if dest & bit != 0 {
                    q[lane] = v[lane];
                }
            }
        }
        if let Some(i) = lo.i {
            self.i = i;
        }
        if let Some(pv) = lo.p {
            self.p = pv;
        }
        if let Some((v, lat)) = lo.q_issue {
            self.q_pending = Some((t + lat, v, slot, t));
        }
        if lo.wait_q {
            self.drain_q();
        }
        if let Some(addr) = lo.kick {
            let blocks = self.gif_packet(addr);
            self.kicks.push(Kick { slot, addr, blocks });
        }
        Ok(lo.branch)
    }

    fn write_vf(&mut self, reg: u32, dest: u32, v: [u32; 4], ready: u64) {
        if reg == 0 {
            return;
        }
        for (lane, &bit) in LANES.iter().enumerate() {
            if dest & bit != 0 {
                self.vf[reg as usize][lane] = v[lane];
                self.vf_ready[reg as usize][lane] = ready;
            }
        }
    }

    fn gif_packet(&self, addr: u32) -> Vec<GifBlock> {
        let mut a = addr;
        let mut out = Vec::new();
        for _ in 0..64 {
            let tag = self.qw(a);
            a += 1;
            let mut b = GifBlock {
                tag,
                data: Vec::new(),
            };
            let n = match b.flg() {
                0 => b.nloop() * b.nreg(),
                1 => (b.nloop() * b.nreg()).div_ceil(2),
                _ => b.nloop(),
            };
            for _ in 0..n {
                b.data.push(self.qw(a));
                a += 1;
            }
            let eop = b.eop();
            out.push(b);
            if eop {
                break;
            }
        }
        out
    }

    fn flag_read(&mut self, kind: HazardKind, slot: u32, t: u64) -> u32 {
        let hist = match kind {
            HazardKind::Clip => &self.clip_hist,
            _ => &self.mac_hist,
        };
        let seen = hist.iter().rev().find(|w| w.visible <= t).copied();
        let newer = hist
            .iter()
            .rev()
            .take_while(|w| w.visible > t)
            .last()
            .map(|w| (w.slot, w.visible - t));
        self.hazards.push(Hazard {
            kind,
            slot,
            seen: seen.map(|w| w.slot),
            slack_old: seen.map(|w| t - w.visible),
            newer,
        });
        seen.map_or(0, |w| w.value)
    }

    fn q_read(&mut self, slot: u32, t: u64) -> u32 {
        let newer = self
            .q_pending
            .filter(|&(ready, ..)| ready > t)
            .map(|(ready, _, s, _)| (s, ready - t));
        self.hazards.push(Hazard {
            kind: HazardKind::Q,
            slot,
            seen: self.q_src.map(|(s, _)| s),
            slack_old: self.q_src.map(|(_, r)| t - r),
            newer,
        });
        self.q
    }

    fn push_flag(&mut self, clip: bool, slot: u32, t: u64, value: u32) {
        let w = FlagWrite {
            visible: t + self.lat.flag,
            slot,
            value,
        };
        let h = if clip {
            &mut self.clip_hist
        } else {
            &mut self.mac_hist
        };
        h.push(w);
        if h.len() > 64 {
            h.drain(..32);
        }
    }

    fn exec_upper(&mut self, slot: u32, u: u32, t: u64) -> Result<UpperOut, SimError> {
        let dest = (u >> 21) & 0xf;
        let ft = self.vf[((u >> 16) & 31) as usize];
        let fs = self.vf[((u >> 11) & 31) as usize];
        let fd = (u >> 6) & 31;
        let ftr = (u >> 16) & 31;
        let bc = (u & 3) as usize;
        let bcv = [ft[bc]; 4];
        let acc = self.acc;
        let i4 = [self.i; 4];
        let lanes = |op: &dyn Fn(usize) -> Ps2F32| -> [u32; 4] {
            let mut r = [0u32; 4];
            for (k, &bit) in LANES.iter().enumerate() {
                if dest & bit != 0 {
                    r[k] = op(k).to_bits();
                }
            }
            r
        };
        #[derive(Clone, Copy)]
        enum K {
            Add,
            Sub,
            Mul,
            Madd,
            Msub,
            Max,
            Mini,
        }
        let arith = |k: K, a: [u32; 4], b: [u32; 4]| -> [u32; 4] {
            lanes(&|l| {
                let (x, y) = (f(a[l]), f(b[l]));
                match k {
                    K::Add => x + y,
                    K::Sub => x - y,
                    K::Mul => x * y,
                    K::Madd => x.mul_add(y, f(acc[l])),
                    K::Msub => f(acc[l]) - x * y,
                    K::Max => x.max(y),
                    K::Mini => x.min(y),
                }
            })
        };
        let sets_mac = |k: K| !matches!(k, K::Max | K::Mini);
        let mut q4 = None;
        let mut qv =
            |me: &mut Self| -> [u32; 4] { *q4.get_or_insert_with(|| [me.q_read(slot, t); 4]) };
        let (out, mac) = match u & 0x3f {
            0x00..=0x1b => {
                let k = [K::Add, K::Sub, K::Madd, K::Msub, K::Max, K::Mini, K::Mul]
                    [(u as usize & 0x3f) >> 2];
                let v = arith(k, fs, bcv);
                (UpperOut::Vf(fd, dest, v), sets_mac(k))
            }
            0x1c..=0x27 => {
                let (k, src) = match u & 0x3f {
                    0x1c => (K::Mul, qv(self)),
                    0x1d => (K::Max, i4),
                    0x1e => (K::Mul, i4),
                    0x1f => (K::Mini, i4),
                    0x20 => (K::Add, qv(self)),
                    0x21 => (K::Madd, qv(self)),
                    0x22 => (K::Add, i4),
                    0x23 => (K::Madd, i4),
                    0x24 => (K::Sub, qv(self)),
                    0x25 => (K::Msub, qv(self)),
                    0x26 => (K::Sub, i4),
                    _ => (K::Msub, i4),
                };
                (UpperOut::Vf(fd, dest, arith(k, fs, src)), sets_mac(k))
            }
            0x28..=0x2f => {
                let k = match u & 0x3f {
                    0x28 => K::Add,
                    0x29 => K::Madd,
                    0x2a => K::Mul,
                    0x2b => K::Max,
                    0x2c => K::Sub,
                    0x2d => K::Msub,
                    0x2f => K::Mini,
                    _ => {
                        // OPMSUB.xyz fd = ACC - fs.yzx * ft.zxy
                        let v = lanes(&|l| match l {
                            0 => f(acc[0]) - f(fs[1]) * f(ft[2]),
                            1 => f(acc[1]) - f(fs[2]) * f(ft[0]),
                            2 => f(acc[2]) - f(fs[0]) * f(ft[1]),
                            _ => f(0),
                        });
                        let r = UpperOut::Vf(fd, dest, v);
                        self.mac_from(slot, t, dest, &v);
                        return Ok(r);
                    }
                };
                (UpperOut::Vf(fd, dest, arith(k, fs, ft)), sets_mac(k))
            }
            0x3c..=0x3f => {
                let idx = (fd << 2) | (u & 3);
                let conv = |n: i32, to_int: bool| -> [u32; 4] {
                    let mut r = [0u32; 4];
                    for (k, &bit) in LANES.iter().enumerate() {
                        if dest & bit != 0 {
                            r[k] = if to_int {
                                (f(fs[k]) * pow2(n)).to_i32() as u32
                            } else if n == 0 {
                                Ps2F32::from_i32(fs[k] as i32).to_bits()
                            } else {
                                (Ps2F32::from_i32(fs[k] as i32) * pow2(-n)).to_bits()
                            };
                        }
                    }
                    r
                };
                match idx {
                    0x00..=0x0f | 0x18..=0x1b => {
                        let k = match idx >> 2 {
                            0 => K::Add,
                            1 => K::Sub,
                            2 => K::Madd,
                            3 => K::Msub,
                            _ => K::Mul,
                        };
                        (UpperOut::Acc(dest, arith(k, fs, bcv)), true)
                    }
                    0x10..=0x13 => {
                        let n = [0, 4, 12, 15][(idx & 3) as usize];
                        (UpperOut::Vf(ftr, dest, conv(n, false)), false)
                    }
                    0x14..=0x17 => {
                        let n = [0, 4, 12, 15][(idx & 3) as usize];
                        (UpperOut::Vf(ftr, dest, conv(n, true)), false)
                    }
                    0x1c => (UpperOut::Acc(dest, arith(K::Mul, fs, qv(self))), true),
                    0x1d => (UpperOut::Vf(ftr, dest, lanes(&|l| f(fs[l]).abs())), false),
                    0x1e => (UpperOut::Acc(dest, arith(K::Mul, fs, i4)), true),
                    0x1f => {
                        let w = f(ft[3]).abs();
                        let mut bits = 0u32;
                        for (k, lane) in fs.iter().take(3).enumerate() {
                            let x = f(*lane);
                            if w.ps2_lt(x) {
                                bits |= 1 << (2 * k);
                            }
                            if x.ps2_lt(-w) {
                                bits |= 1 << (2 * k + 1);
                            }
                        }
                        self.clip_latest = ((self.clip_latest << 6) | bits) & 0xff_ffff;
                        let v = self.clip_latest;
                        self.push_flag(true, slot, t, v);
                        (UpperOut::None, false)
                    }
                    0x20..=0x27 => {
                        let src = if idx & 2 == 0 { qv(self) } else { i4 };
                        let k = match idx {
                            0x20 | 0x22 => K::Add,
                            0x21 | 0x23 => K::Madd,
                            0x24 | 0x26 => K::Sub,
                            _ => K::Msub,
                        };
                        (UpperOut::Acc(dest, arith(k, fs, src)), true)
                    }
                    0x28 => (UpperOut::Acc(dest, arith(K::Add, fs, ft)), true),
                    0x29 => (UpperOut::Acc(dest, arith(K::Madd, fs, ft)), true),
                    0x2a => (UpperOut::Acc(dest, arith(K::Mul, fs, ft)), true),
                    0x2c => (UpperOut::Acc(dest, arith(K::Sub, fs, ft)), true),
                    0x2d => (UpperOut::Acc(dest, arith(K::Msub, fs, ft)), true),
                    0x2e => {
                        // OPMULA.xyz ACC = fs.yzx * ft.zxy
                        let v = lanes(&|l| match l {
                            0 => f(fs[1]) * f(ft[2]),
                            1 => f(fs[2]) * f(ft[0]),
                            2 => f(fs[0]) * f(ft[1]),
                            _ => f(0),
                        });
                        (UpperOut::Acc(dest, v), true)
                    }
                    0x2f => (UpperOut::None, false),
                    _ => {
                        return Err(SimError::Unimplemented {
                            slot,
                            what: format!("upper {u:#010x}"),
                        })
                    }
                }
            }
            _ => {
                return Err(SimError::Unimplemented {
                    slot,
                    what: format!("upper {u:#010x}"),
                })
            }
        };
        if mac {
            let v = match &out {
                UpperOut::Vf(_, _, v) | UpperOut::Acc(_, v) => *v,
                UpperOut::None => [0; 4],
            };
            self.mac_from(slot, t, dest, &v);
        }
        Ok(out)
    }

    fn mac_from(&mut self, slot: u32, t: u64, dest: u32, v: &[u32; 4]) {
        let mut mac = 0u32;
        for (k, &bit) in LANES.iter().enumerate() {
            if dest & bit != 0 {
                let x = f(v[k]);
                if x.is_zero() {
                    mac |= 1 << (3 - k);
                }
                if v[k] & 0x8000_0000 != 0 {
                    mac |= 1 << (7 - k);
                }
            }
        }
        self.push_flag(false, slot, t, mac);
    }

    fn exec_lower(&mut self, slot: u32, l: u32, t: u64) -> Result<LowerOut, SimError> {
        let dest = (l >> 21) & 0xf;
        let ft = (l >> 16) & 31;
        let fs = (l >> 11) & 31;
        let it = ft & 15;
        let is = fs & 15;
        let id = (l >> 6) & 15;
        let vis = self.vi;
        let vi = |r: u32| vis[r as usize];
        let imm11 = ((l << 21) as i32 >> 21) as u16;
        let target = (slot as i32 + 1 + ((l << 21) as i32 >> 21)) as u32;
        let fsf = ((l >> 21) & 3) as usize;
        let ftf = ((l >> 23) & 3) as usize;
        let mut o = LowerOut::default();
        let unimpl = |what: &str| SimError::Unimplemented {
            slot,
            what: format!("{what} ({l:#010x})"),
        };
        match l >> 25 {
            0x00 => o.vf = Some((ft, dest, self.qw(u32::from(vi(is).wrapping_add(imm11))))),
            0x01 => o.stores.push((
                u32::from(vi(it).wrapping_add(imm11)),
                dest,
                self.vf[fs as usize],
            )),
            0x04 | 0x05 => {
                let addr = u32::from(vi(is).wrapping_add(imm11));
                if l >> 25 == 0x04 {
                    let q = self.qw(addr);
                    let lane = LANES.iter().position(|&b| dest & b != 0).unwrap_or(0);
                    o.vi = Some((it, q[lane] as u16));
                } else {
                    o.stores.push((addr, dest, [u32::from(vi(it)); 4]));
                }
            }
            0x08 | 0x09 => {
                let imm15 = ((l & 0x7ff) | (((l >> 21) & 0xf) << 11)) as u16;
                let v = if l >> 25 == 0x08 {
                    vi(is).wrapping_add(imm15)
                } else {
                    vi(is).wrapping_sub(imm15)
                };
                o.vi = Some((it, v));
            }
            0x10 | 0x12 | 0x13 => {
                let imm = l & 0xff_ffff;
                let c = self.flag_read(HazardKind::Clip, slot, t);
                let r = match l >> 25 {
                    0x10 => c == imm,
                    0x12 => c & imm != 0,
                    _ => (c | imm) & 0xff_ffff == 0xff_ffff,
                };
                o.vi = Some((1, u16::from(r)));
            }
            0x1c => {
                let c = self.flag_read(HazardKind::Clip, slot, t);
                o.vi = Some((it, (c & 0xfff) as u16));
            }
            0x18 | 0x1a | 0x1b => {
                let m = self.flag_read(HazardKind::Mac, slot, t) as u16;
                let s = vi(is);
                let r = match l >> 25 {
                    0x18 => u16::from(m == s),
                    0x1a => m & s,
                    _ => m | s,
                };
                o.vi = Some((it, r));
            }
            0x20 => o.branch = Some(target),
            0x21 => {
                o.vi = Some((it, (slot + 2) as u16));
                o.branch = Some(target);
            }
            0x24 => o.branch = Some(u32::from(vi(is))),
            0x25 => {
                o.vi = Some((it, (slot + 2) as u16));
                o.branch = Some(u32::from(vi(is)));
            }
            0x28..=0x2f => {
                self.note_branch_vi(slot, t, &[is, it]);
                let (a, b) = (vi(it) as i16, vi(is) as i16);
                let take = match l >> 25 {
                    0x28 => a == b,
                    0x29 => a != b,
                    0x2c => b < 0,
                    0x2d => b > 0,
                    0x2e => b <= 0,
                    0x2f => b >= 0,
                    _ => return Err(unimpl("branch")),
                };
                if take {
                    o.branch = Some(target);
                }
            }
            0x40 => match l & 0x3f {
                0x30 => o.vi = Some((id, vi(is).wrapping_add(vi(it)))),
                0x31 => o.vi = Some((id, vi(is).wrapping_sub(vi(it)))),
                0x32 => {
                    let imm5 = (((l >> 6) & 31) << 27) as i32 >> 27;
                    o.vi = Some((it, vi(is).wrapping_add(imm5 as u16)));
                }
                0x34 => o.vi = Some((id, vi(is) & vi(it))),
                0x35 => o.vi = Some((id, vi(is) | vi(it))),
                0x3c..=0x3f => {
                    let idx = (((l >> 6) & 31) << 2) | (l & 3);
                    let src = self.vf[fs as usize];
                    match idx {
                        0x30 => o.vf = Some((ft, dest, src)),
                        0x31 => o.vf = Some((ft, dest, [src[1], src[2], src[3], src[0]])),
                        0x34 => {
                            o.vf = Some((ft, dest, self.qw(u32::from(vi(is)))));
                            o.vi = Some((is, vi(is).wrapping_add(1)));
                        }
                        0x35 => {
                            o.stores.push((u32::from(vi(it)), dest, src));
                            o.vi = Some((it, vi(it).wrapping_add(1)));
                        }
                        0x36 => {
                            let a = vi(is).wrapping_sub(1);
                            o.vf = Some((ft, dest, self.qw(u32::from(a))));
                            o.vi = Some((is, a));
                        }
                        0x37 => {
                            let a = vi(it).wrapping_sub(1);
                            o.stores.push((u32::from(a), dest, src));
                            o.vi = Some((it, a));
                        }
                        0x38 => {
                            let v = f(src[fsf]) / f(self.vf[ft as usize][ftf]);
                            o.q_issue = Some((v.to_bits(), self.lat.div));
                        }
                        0x39 => {
                            let v = f(self.vf[ft as usize][ftf]).sqrt();
                            o.q_issue = Some((v.to_bits(), self.lat.div));
                        }
                        0x3a => {
                            let v = f(src[fsf]) / f(self.vf[ft as usize][ftf]).sqrt();
                            o.q_issue = Some((v.to_bits(), self.lat.rsqrt));
                        }
                        0x3b => o.wait_q = true,
                        0x3c => o.vi = Some((it, src[fsf] as u16)),
                        0x3d => {
                            let v = vi(is) as i16 as i32 as u32;
                            o.vf = Some((ft, dest, [v; 4]));
                        }
                        0x3e => {
                            let q = self.qw(u32::from(vi(is)));
                            let lane = LANES.iter().position(|&b| dest & b != 0).unwrap_or(0);
                            o.vi = Some((it, q[lane] as u16));
                        }
                        0x3f => o
                            .stores
                            .push((u32::from(vi(is)), dest, [u32::from(vi(it)); 4])),
                        0x64 => o.vf = Some((ft, dest, [self.p; 4])),
                        0x68 => o.vi = Some((it, self.top)),
                        0x69 => o.vi = Some((it, self.itop)),
                        0x6c => o.kick = Some(u32::from(vi(is))),
                        0x73 => {
                            // ERLENG: 1/sqrt(x^2+y^2+z^2) (latency not modelled).
                            let s = f(src[0]) * f(src[0])
                                + f(src[1]) * f(src[1])
                                + f(src[2]) * f(src[2]);
                            o.p = Some((Ps2F32::ONE / s.sqrt()).to_bits());
                        }
                        0x7b => {}
                        _ => return Err(unimpl("lower special")),
                    }
                    if idx == 0x30 && l == 0x8000_033c {
                        o.vf = None;
                    }
                }
                _ => return Err(unimpl("lower op")),
            },
            _ => return Err(unimpl("lower")),
        }
        Ok(o)
    }

    fn note_branch_vi(&mut self, slot: u32, t: u64, regs: &[u32]) {
        for &r in regs {
            if let Some((_, wt)) = self.vi_written_at[r as usize] {
                if wt + 1 == t {
                    self.hazards.push(Hazard {
                        kind: HazardKind::BranchVi,
                        slot,
                        seen: self.vi_written_at[r as usize].map(|(s, _)| s),
                        slack_old: Some(0),
                        newer: None,
                    });
                }
            }
        }
    }

    /// Hazards grouped by (kind, reader slot).
    pub fn hazard_summary(&self) -> BTreeMap<(HazardKind, u32), HazardSummary> {
        let mut m: BTreeMap<(HazardKind, u32), HazardSummary> = BTreeMap::new();
        for h in &self.hazards {
            let e = m.entry((h.kind, h.slot)).or_insert(HazardSummary {
                count: 0,
                seen: h.seen,
                min_slack_old: None,
                newer: None,
                min_newer_wait: None,
            });
            e.count += 1;
            if let Some(s) = h.slack_old {
                e.min_slack_old = Some(e.min_slack_old.map_or(s, |m| m.min(s)));
            }
            if let Some((s, w)) = h.newer {
                e.newer = Some(s);
                e.min_newer_wait = Some(e.min_newer_wait.map_or(w, |m| m.min(w)));
            }
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Hand-assembled helpers (no game data).
    const NOP_U: u32 = 0x0000_02ff;
    const NOP_L: u32 = 0x8000_033c;
    const E: u32 = 1 << 30;

    fn loi(x: f32) -> (u32, u32) {
        (x.to_bits(), NOP_U | (1 << 31))
    }
    /// ADDi.dest fd, fs, I
    fn addi(dest: u32, fd: u32, fs: u32) -> u32 {
        (dest << 21) | (fs << 11) | (fd << 6) | 0x22
    }
    fn div(fs: u32, fsf: u32, ft: u32, ftf: u32) -> u32 {
        (1 << 31) | (ftf << 23) | (fsf << 21) | (ft << 16) | (fs << 11) | (14 << 6) | 0x3c
    }
    fn mulq(dest: u32, fd: u32, fs: u32) -> u32 {
        (dest << 21) | (fs << 11) | (fd << 6) | 0x1c
    }
    fn clip(fs: u32, ft: u32) -> u32 {
        (0xe << 21) | (ft << 16) | (fs << 11) | (7 << 6) | 0x3f
    }
    fn fcand(imm: u32) -> u32 {
        (0x12 << 25) | imm
    }
    fn sq(dest: u32, fs: u32, it: u32, imm: u32) -> u32 {
        (0x01 << 25) | (dest << 21) | (it << 16) | (fs << 11) | (imm & 0x7ff)
    }

    fn fl(v: &Vu1, r: usize) -> [f32; 4] {
        v.vf[r].map(f32::from_bits)
    }

    #[test]
    fn loi_is_seen_from_the_next_slot() {
        // slot0: ADDi VF01 = VF00 + I (old I = 0) ; LOI 2.0
        // slot1: ADDi VF02 = VF00 + I (I = 2)
        let code = vec![
            (2.0f32.to_bits(), addi(0xf, 1, 0) | (1 << 31)),
            (NOP_L, addi(0xf, 2, 0) | E),
            (NOP_L, NOP_U),
        ];
        let mut v = Vu1::new(code);
        v.run(Some(0), 100).unwrap();
        assert_eq!(fl(&v, 1), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(fl(&v, 2), [2.0, 2.0, 2.0, 3.0]);
    }

    #[test]
    fn q_is_not_interlocked() {
        // VF01 = (4,4,4,5) via LOI; DIV Q = 1/VF01x; MULq after 2 slots sees
        // old Q (0); after the DIV latency sees 0.25.
        let mut code = vec![loi(4.0), (NOP_L, addi(0xf, 1, 0))];
        code.push((div(0, 3, 1, 0), NOP_U)); // slot 2 issues at ~t+4 (VF01 stall)
        code.push((NOP_L, mulq(0xf, 2, 1))); // reads old Q
        for _ in 0..5 {
            code.push((NOP_L, NOP_U));
        }
        code.push((NOP_L, mulq(0xf, 3, 1) | E));
        code.push((NOP_L, NOP_U));
        let mut v = Vu1::new(code);
        v.run(Some(0), 100).unwrap();
        assert_eq!(fl(&v, 2), [0.0; 4]);
        assert_eq!(fl(&v, 3), [1.0, 1.0, 1.0, 1.25]);
        let s = v.hazard_summary();
        let early = s[&(HazardKind::Q, 3)];
        assert_eq!(early.newer, Some(2));
        assert_eq!(early.min_newer_wait, Some(6));
        let late = s[&(HazardKind::Q, 9)];
        assert_eq!(late.seen, Some(2));
        assert_eq!(late.min_slack_old, Some(0));
    }

    #[test]
    fn clip_flag_latency_and_shift() {
        // VF01 = (2,2,2,3): x,y,z inside |w| = 3? 2 < 3 -> no flags.
        // VF02 = (5,5,5,6) via I=5: inside too. Use VF03 = (5,5,5,6) vs w of VF01 (3): +x+y+z.
        let mut code = vec![
            loi(2.0),
            (NOP_L, addi(0xf, 1, 0)),
            loi(5.0),
            (NOP_L, addi(0xf, 3, 0)),
        ];
        for _ in 0..4 {
            code.push((NOP_L, NOP_U));
        }
        code.push((NOP_L, clip(3, 1))); // slot 8: flags 0b010101
        code.push((fcand(0x3f), NOP_U)); // slot 9: too early -> 0
        code.push((NOP_L, NOP_U));
        code.push((NOP_L, NOP_U));
        code.push((fcand(0x15), NOP_U | E)); // slot 12: sees it -> 1
        code.push((NOP_L, NOP_U));
        let mut v = Vu1::new(code);
        v.run(Some(0), 100).unwrap();
        assert_eq!(v.vi[1], 1);
        assert_eq!(v.clip_flag(), 0b01_0101);
        let s = v.hazard_summary();
        assert_eq!(s[&(HazardKind::Clip, 9)].newer, Some(8));
        assert_eq!(s[&(HazardKind::Clip, 12)].min_slack_old, Some(0));
    }

    #[test]
    fn delay_slot_end_bit_and_stores() {
        // slot0: SQ VF00 -> 5(VI00) [E]; slot1 (delay): SQ VF00 -> 6(VI00); slot2 never runs.
        let code = vec![
            (sq(0xf, 0, 0, 5), NOP_U | E),
            (sq(0xf, 0, 0, 6), NOP_U),
            (sq(0xf, 0, 0, 7), NOP_U),
        ];
        let mut v = Vu1::new(code);
        v.run(Some(0), 10).unwrap();
        assert_eq!(v.mem[5][3], 0x3f80_0000);
        assert_eq!(v.mem[6][3], 0x3f80_0000);
        assert_eq!(v.mem[7], [0; 4]);
        assert_eq!(v.pc, 2);
    }
}
