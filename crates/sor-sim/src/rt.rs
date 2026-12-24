//! Runtime support for translated code (`sor_sim::gen`).
//!
//! [`Mem`] is what a translated function works on: guest memory through a
//! [`Guest`] and a frame for its address-taken locals. There is no register
//! model: the recomp holds no assembly (ADR 0001), and the `vu0.h` helpers
//! the retail game runs as inline assembly are value-level Rust in
//! [`crate::vu0lib`].

use crate::guest::Guest;
use sor_ps2::Ps2F32;

/// Guest address of the first frame. It lies in the region `ee-oracle`
/// uses for the call stack, so frame stores are never compared as visible
/// effects, just like the original's stack stores.
pub const FRAME_BASE: u32 = 0x01FE_0000;
const FRAME_LIMIT: u32 = 0x0001_0000;

std::thread_local! {
    /// How many translated calls are active on this thread. A translated
    /// function called from another one gets the frame region below its
    /// caller's, so the caller's locals stay intact while it runs.
    static DEPTH: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    /// Top of this host thread's frame bands and how many bands it has.
    /// Defaults to the oracle's stack region; the boot runtime gives every
    /// guest thread a region of its own ([`set_frame_region`]).
    /// Loop budget for calls started on this thread ([`set_loop_budget`]).
    static BUDGET: core::cell::Cell<u64> = const { core::cell::Cell::new(LOOP_BUDGET) };
    static REGION: core::cell::Cell<(u32, u32)> = const { core::cell::Cell::new((FRAME_BASE, 15)) };
    /// Buffers of calls that returned, for the next calls with a frame: a
    /// new one per call was a tenth of the game's allocations. They hold
    /// nothing a call can see, so guest threads may share them.
    static SPARE: core::cell::RefCell<Vec<Vec<u8>>> = const { core::cell::RefCell::new(Vec::new()) };
}

/// Gives translated calls on this host thread their own frame region: band
/// `n` (call depth `n`) starts at `top - n * 0x10000`, for `bands` levels.
/// The boot runtime runs each guest thread on its own host thread, so their
/// address-taken locals never share guest addresses. Port-check never calls
/// this and keeps the default region.
pub fn set_frame_region(top: u32, bands: u32) {
    REGION.with(|r| r.set((top, bands)));
}

/// Sets the loop budget for translated calls started on this host thread.
/// The boot runtime lifts it: a game thread's main loop never returns, and
/// the runtime watches for stuck frames itself.
pub fn set_loop_budget(budget: u64) {
    BUDGET.with(|b| b.set(budget));
}

/// The state translated calls keep per host thread ([`set_frame_region`],
/// [`set_loop_budget`] and the calls active), for a runtime that runs
/// several guest threads on one host thread.
#[derive(Clone, Copy)]
pub struct FrameState {
    depth: u32,
    budget: u64,
    region: (u32, u32),
}

impl Default for FrameState {
    /// As on a new host thread.
    fn default() -> FrameState {
        FrameState { depth: 0, budget: LOOP_BUDGET, region: (FRAME_BASE, 15) }
    }
}

impl FrameState {
    /// As in a call `depth` levels down on a thread whose frame bands start
    /// at `top` (a trial of a step where the game itself runs it).
    pub fn at(depth: u32, budget: u64, top: u32, bands: u32) -> FrameState {
        FrameState { depth, budget, region: (top, bands) }
    }
}

/// Puts `next` in place on this host thread; returns what was there.
pub fn swap_frame_state(next: FrameState) -> FrameState {
    FrameState {
        depth: DEPTH.with(|d| d.replace(next.depth)),
        budget: BUDGET.with(|b| b.replace(next.budget)),
        region: REGION.with(|r| r.replace(next.region)),
    }
}

/// Translated calls active on this host thread.
pub fn depth() -> u32 {
    DEPTH.with(|d| d.get())
}

/// Memory and frame for a translated function.
pub struct Mem<'a> {
    pub g: &'a mut dyn Guest,
    frame: Vec<u8>,
    /// Guest address of this call's frame region.
    base: u32,
    /// Loop iterations left before [`Mem::step`] gives up.
    budget: u64,
    /// The argument registers this call was entered with (`$a0`-`$t3`,
    /// `$f12`-`$f19`), for calls through pointers that pass them on.
    pub args: ([u64; 8], [Ps2F32; 8]),
}

/// Loop iterations one translated call may run. The original would hang
/// where a translated loop runs out (random test data can make a loop run
/// forever); stopping lets a tester report it instead of hanging too.
pub const LOOP_BUDGET: u64 = 50_000_000;

impl<'a> Mem<'a> {
    pub fn new(g: &'a mut dyn Guest) -> Mem<'a> {
        Mem {
            g,
            frame: Vec::new(),
            base: DEPTH.with(|d| {
                let n = d.get();
                let (top, bands) = REGION.with(|r| r.get());
                assert!(
                    n < bands,
                    "translated calls nested deeper than the stack band allows"
                );
                d.set(n + 1);
                top - n * FRAME_LIMIT
            }),
            budget: BUDGET.with(|b| b.get()),
            args: ([0; 8], [Ps2F32::ZERO; 8]),
        }
    }

    /// Like [`Mem::new`], recording every argument register the caller set.
    pub fn with_args(g: &'a mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> Mem<'a> {
        let mut m = Mem::new(g);
        for (d, s) in m.args.0.iter_mut().zip(int) {
            *d = *s;
        }
        for (d, s) in m.args.1.iter_mut().zip(float) {
            *d = *s;
        }
        m
    }

    /// Counts one loop iteration.
    ///
    /// # Panics
    ///
    /// After [`LOOP_BUDGET`] iterations in one call.
    #[inline]
    pub fn step(&mut self) {
        self.budget = self
            .budget
            .checked_sub(1)
            .expect("translated loop exceeded its iteration budget");
    }

    /// Opens a zeroed frame of `size` bytes, 16-byte aligned; returns its
    /// guest address.
    pub fn enter(&mut self, size: u32) -> u32 {
        let base = (self.frame.len() as u32).next_multiple_of(16);
        let end = base + size.next_multiple_of(16);
        assert!(
            end <= FRAME_LIMIT,
            "translated frames exceed {FRAME_LIMIT:#x} bytes"
        );
        if self.frame.capacity() == 0 {
            if let Some(f) = SPARE.with(|s| s.borrow_mut().pop()) {
                self.frame = f;
            }
        }
        self.frame.resize(end as usize, 0);
        self.base + base
    }

    /// Closes the frame opened at `base`.
    pub fn leave(&mut self, base: u32) {
        self.frame.truncate((base - self.base) as usize);
    }

    fn in_frame(&self, addr: u32, size: u32) -> Option<usize> {
        let a = addr & 0x1FFF_FFFF;
        let len = self.frame.len() as u32;
        (a >= self.base && a + size <= self.base + len).then(|| (a - self.base) as usize)
    }

    pub fn read(&mut self, addr: u32, size: u32) -> u128 {
        if let Some(o) = self.in_frame(addr, size) {
            let mut b = [0u8; 16];
            b[..size as usize].copy_from_slice(&self.frame[o..o + size as usize]);
            return u128::from_le_bytes(b);
        }
        match size {
            1 => self.g.read_u8(addr) as u128,
            2 => self.g.read_u16(addr) as u128,
            4 => self.g.read_u32(addr) as u128,
            8 => self.g.read_u64(addr) as u128,
            _ => self.g.read_u128(addr),
        }
    }

    pub fn write(&mut self, addr: u32, size: u32, v: u128) {
        if let Some(o) = self.in_frame(addr, size) {
            self.frame[o..o + size as usize].copy_from_slice(&v.to_le_bytes()[..size as usize]);
            return;
        }
        match size {
            1 => self.g.write_u8(addr, v as u8),
            2 => self.g.write_u16(addr, v as u16),
            4 => self.g.write_u32(addr, v as u32),
            8 => self.g.write_u64(addr, v as u64),
            _ => self.g.write_u128(addr, v),
        }
    }

    pub fn r_u8(&mut self, a: u32) -> u8 {
        self.read(a, 1) as u8
    }
    pub fn r_i8(&mut self, a: u32) -> i8 {
        self.read(a, 1) as i8
    }
    pub fn r_u16(&mut self, a: u32) -> u16 {
        self.read(a, 2) as u16
    }
    pub fn r_i16(&mut self, a: u32) -> i16 {
        self.read(a, 2) as i16
    }
    pub fn r_u32(&mut self, a: u32) -> u32 {
        self.read(a, 4) as u32
    }
    pub fn r_i32(&mut self, a: u32) -> i32 {
        self.read(a, 4) as i32
    }
    pub fn r_u64(&mut self, a: u32) -> u64 {
        self.read(a, 8) as u64
    }
    pub fn r_i64(&mut self, a: u32) -> i64 {
        self.read(a, 8) as i64
    }
    pub fn r_u128(&mut self, a: u32) -> u128 {
        self.read(a & !15, 16)
    }
    pub fn r_i128(&mut self, a: u32) -> i128 {
        self.read(a & !15, 16) as i128
    }
    /// `lwc1`: a denormal pattern reads as a signed zero.
    pub fn r_f32(&mut self, a: u32) -> Ps2F32 {
        Ps2F32::from_bits(self.read(a, 4) as u32)
    }
    pub fn w_u8(&mut self, a: u32, v: u8) {
        self.write(a, 1, v as u128)
    }
    pub fn w_i8(&mut self, a: u32, v: i8) {
        self.write(a, 1, v as u8 as u128)
    }
    pub fn w_u16(&mut self, a: u32, v: u16) {
        self.write(a, 2, v as u128)
    }
    pub fn w_i16(&mut self, a: u32, v: i16) {
        self.write(a, 2, v as u16 as u128)
    }
    pub fn w_u32(&mut self, a: u32, v: u32) {
        self.write(a, 4, v as u128)
    }
    pub fn w_i32(&mut self, a: u32, v: i32) {
        self.write(a, 4, v as u32 as u128)
    }
    pub fn w_u64(&mut self, a: u32, v: u64) {
        self.write(a, 8, v as u128)
    }
    pub fn w_i64(&mut self, a: u32, v: i64) {
        self.write(a, 8, v as u64 as u128)
    }
    pub fn w_u128(&mut self, a: u32, v: u128) {
        self.write(a & !15, 16, v)
    }
    pub fn w_i128(&mut self, a: u32, v: i128) {
        self.write(a & !15, 16, v as u128)
    }
    pub fn w_f32(&mut self, a: u32, v: Ps2F32) {
        self.write(a, 4, v.to_bits() as u128)
    }

    /// Struct assignment: copies `n` bytes.
    pub fn copy(&mut self, dst: u32, src: u32, n: u32) {
        let mut i = 0;
        while i < n {
            let step = if (dst | src | i) & 3 == 0 && n - i >= 4 {
                4
            } else {
                1
            };
            let v = self.read(src + i, step);
            self.write(dst + i, step, v);
            i += step;
        }
    }

    /// Calls another game function by its original address.
    pub fn call(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        self.flush_frame();
        let r = self.g.call(addr, int, float);
        self.reload_frame();
        r
    }

    /// Snapshot resume: the call this frame was parked in returns (see
    /// [`crate::resume`]). Takes back the locals the callee stored, as
    /// [`Mem::call`] does.
    pub fn resume_call(&mut self) -> (u64, Ps2F32) {
        let r = self.g.resume_next();
        self.reload_frame();
        r
    }

    /// Snapshot resume: refills the frame just opened with [`Mem::enter`]
    /// from guest memory, where the parked call left it.
    pub fn reload(&mut self) {
        self.reload_frame();
    }

    /// Before a call: writes the frame into guest memory, so a callee given
    /// `&local` reads (and can write) the local where its address points.
    fn flush_frame(&mut self) {
        if !self.frame.is_empty() {
            self.g.write_words(self.base, &self.frame);
        }
    }

    /// After a call: takes back whatever the callee stored into the locals.
    fn reload_frame(&mut self) {
        if !self.frame.is_empty() {
            self.g.read_words(self.base, &mut self.frame);
        }
    }

    /// A call through a pointer. The declared arguments go in the first
    /// registers; the rest keep this function's own incoming values, as the
    /// original leaves `$a1`.. untouched when the pointer's type declares
    /// fewer arguments than the target takes (jump-table dispatchers).
    pub fn call_through(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        let (mut i, mut f) = self.args;
        i[..int.len().min(8)].copy_from_slice(&int[..int.len().min(8)]);
        f[..float.len().min(8)].copy_from_slice(&float[..float.len().min(8)]);
        self.call(addr, &i, &f)
    }

    // ---------- `double` ----------
    //
    // The EE has no double-precision FPU. MWCC compiles every `double`
    // operation into a call to the runtime library linked into the game,
    // and a double travels as its raw IEEE-754 bits in one 64-bit GPR. The
    // ports make the same calls, so the oracle sees the same sequence; a
    // value-level port of the library can replace them later without
    // touching the generated code.

    /// `fptodp` (0x12b880): `float` to `double`.
    pub fn fptodp(&mut self, x: Ps2F32) -> u64 {
        self.call(FPTODP, &[], &[x]).0
    }
    /// `dptofp` (0x12c438): `double` to `float`.
    pub fn dptofp(&mut self, x: u64) -> Ps2F32 {
        self.call(DPTOFP, &[x], &[]).1
    }
    /// `litodp` (0x12c2b0): `long` to `double`.
    pub fn litodp(&mut self, x: i64) -> u64 {
        self.call(LITODP, &[x as u64], &[]).0
    }
    /// `_d_utod` (0x100230): `unsigned int` to `double`.
    pub fn utodp(&mut self, x: u32) -> u64 {
        self.call(UTODP, &[sx(x)], &[]).0
    }
    /// `dptoli` (0x12c368): `double` to `long`, truncating.
    pub fn dptoli(&mut self, x: u64) -> i64 {
        self.call(DPTOLI, &[x], &[]).0 as i64
    }
    /// `dpadd` (0x12bcb8).
    pub fn dp_add(&mut self, a: u64, b: u64) -> u64 {
        self.call(DPADD, &[a, b], &[]).0
    }
    /// `dpsub` (0x12bd10).
    pub fn dp_sub(&mut self, a: u64, b: u64) -> u64 {
        self.call(DPSUB, &[a, b], &[]).0
    }
    /// `dpmul` (0x12bd78).
    pub fn dp_mul(&mut self, a: u64, b: u64) -> u64 {
        self.call(DPMUL, &[a, b], &[]).0
    }
    /// `dpdiv` (0x12c000).
    pub fn dp_div(&mut self, a: u64, b: u64) -> u64 {
        self.call(DPDIV, &[a, b], &[]).0
    }
}

/// Addresses of the soft-double runtime routines MWCC calls.
pub const FPTODP: u32 = 0x12b880;
/// `_d_utod`.
pub const UTODP: u32 = 0x100230;
/// `dpadd`.
pub const DPADD: u32 = 0x12bcb8;
/// `dpsub`.
pub const DPSUB: u32 = 0x12bd10;
/// `dpmul`.
pub const DPMUL: u32 = 0x12bd78;
/// `dpdiv`.
pub const DPDIV: u32 = 0x12c000;
/// `litodp`.
pub const LITODP: u32 = 0x12c2b0;
/// `dptoli`.
pub const DPTOLI: u32 = 0x12c368;
/// `dptofp`.
pub const DPTOFP: u32 = 0x12c438;

/// Sign-extends a 32-bit result into a 64-bit register value, as the EE
/// does for every 32-bit integer operation.
#[inline]
pub fn sx(v: u32) -> u64 {
    v as i32 as i64 as u64
}

/// `div`: the R5900 result for a zero divisor and `MIN / -1` (the original
/// code has no zero check of its own).
#[inline]
pub fn div_s32(a: i32, b: i32) -> i32 {
    if b == 0 {
        if a >= 0 {
            -1
        } else {
            1
        }
    } else {
        a.wrapping_div(b)
    }
}

#[inline]
pub fn rem_s32(a: i32, b: i32) -> i32 {
    if b == 0 {
        a
    } else {
        a.wrapping_rem(b)
    }
}

#[inline]
pub fn div_u32(a: u32, b: u32) -> u32 {
    a.checked_div(b).unwrap_or(u32::MAX)
}

#[inline]
pub fn rem_u32(a: u32, b: u32) -> u32 {
    a.checked_rem(b).unwrap_or(a)
}

/// `(float)u` for an unsigned int. UNVERIFIED: the compiler's sequence for
/// values with the top bit set has not been checked.
#[inline]
pub fn f32_from_u32(v: u32) -> Ps2F32 {
    if (v as i32) >= 0 {
        Ps2F32::from_i32(v as i32)
    } else {
        let half = Ps2F32::from_i32(((v >> 1) | (v & 1)) as i32);
        half + half
    }
}

/// `(unsigned int)f`, as MWCC compiles it: below 2^31 a plain `cvt.w.s`;
/// from 2^31 up, `cvt.w.s(f - 2^31) | 0x80000000` (checked against
/// `screfc_depth_of_field` at 0x2d08c8).
#[inline]
pub fn u32_from_f32(v: Ps2F32) -> u32 {
    let two31 = Ps2F32::from_bits(0x4f00_0000);
    if two31.ps2_le(v) {
        ((v - two31).to_i32() as u32) | 0x8000_0000
    } else {
        v.to_i32() as u32
    }
}

/// Truthiness of a float the way `c.eq.s` against 0.0 sees it.
#[inline]
pub fn ftrue(v: Ps2F32) -> bool {
    !v.ps2_eq(Ps2F32::ZERO)
}

/// Total order of raw FPU bits for `min.s`/`max.s`: sign-magnitude, -0 < +0.
#[inline]
fn minmax_key(bits: u32) -> i64 {
    let mag = (bits & 0x7FFF_FFFF) as i64;
    if bits & 0x8000_0000 != 0 {
        -mag - 1
    } else {
        mag
    }
}

/// `max.s` on raw register bits.
#[inline]
pub fn fmax_bits(a: u32, b: u32) -> u32 {
    if minmax_key(a) >= minmax_key(b) {
        a
    } else {
        b
    }
}

/// `min.s` on raw register bits.
#[inline]
pub fn fmin_bits(a: u32, b: u32) -> u32 {
    if minmax_key(a) <= minmax_key(b) {
        a
    } else {
        b
    }
}

/// Words of a 128-bit value, lowest first.
#[inline]
pub fn words(v: u128) -> [u32; 4] {
    [0, 1, 2, 3].map(|i| (v >> (32 * i)) as u32)
}

/// Packs four words into a 128-bit value, lowest first.
#[inline]
pub fn pack(w: [u32; 4]) -> u128 {
    w.iter()
        .enumerate()
        .fold(0u128, |acc, (i, &x)| acc | (x as u128) << (32 * i))
}

/// One translated function, for `tools/port-check`.
pub use crate::gen::{GenFn, GenPort};

impl Drop for Mem<'_> {
    fn drop(&mut self) {
        if self.frame.capacity() != 0 {
            let mut f = std::mem::take(&mut self.frame);
            f.clear();
            let _ = SPARE.try_with(|s| s.borrow_mut().push(f));
        }
        DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}
