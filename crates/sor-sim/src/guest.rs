//! The guest-memory seam between ported code and whatever backs it.
//!
//! Ported functions see the game's memory the way the original code did:
//! 32-bit guest addresses, little-endian, with loads and stores of fixed
//! widths. They never hold host pointers. A [`Guest`] supplies that memory
//! and dispatches calls to other game functions by their original address.
//!
//! Two implementations are expected: the sim's own memory (dispatching calls
//! to ported Rust functions), and the differential tester (`tools/port-check`),
//! which logs every store and call and compares them with `ee-oracle`.

use sor_ps2::Ps2F32;

/// Guest memory and calls, as seen by ported code.
///
/// Reads take `&mut self` so implementations may log or fault without
/// interior mutability. Misaligned or unmapped accesses are the
/// implementation's business: the original would raise an exception, so a
/// test implementation should report it as a failure.
pub trait Guest {
    fn read_u8(&mut self, addr: u32) -> u8;
    fn read_u16(&mut self, addr: u32) -> u16;
    fn read_u32(&mut self, addr: u32) -> u32;
    fn read_u64(&mut self, addr: u32) -> u64;
    fn read_u128(&mut self, addr: u32) -> u128;
    fn write_u8(&mut self, addr: u32, v: u8);
    fn write_u16(&mut self, addr: u32, v: u16);
    fn write_u32(&mut self, addr: u32, v: u32);
    fn write_u64(&mut self, addr: u32, v: u64);
    fn write_u128(&mut self, addr: u32, v: u128);

    /// Calls the game function at `addr` with integer arguments (a0-a3,
    /// t0-t3, then the stack) and float arguments (f12-f19). Returns `$v0`
    /// (all 64 bits, as the callee left it) and `$f0`.
    fn call(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32);

    /// Snapshot resume (see [`crate::resume`]): finishes the call this
    /// frame was parked in when the snapshot was taken, by resuming the
    /// next frame down the parked chain, and returns its result. Only a
    /// resume variant calls this, and only a guest that is rebuilding a
    /// thread from a snapshot supports it.
    fn resume_next(&mut self) -> (u64, Ps2F32) {
        panic!("resume_next outside a snapshot resume")
    }

    /// Stores `bytes` (whole words) from `addr` up: the same as one
    /// [`Guest::write_u32`] per word, which is what the default does. A call
    /// writes its caller's address-taken locals out this way, so the
    /// runtime does it in one copy.
    fn write_words(&mut self, addr: u32, bytes: &[u8]) {
        for (i, w) in bytes.chunks_exact(4).enumerate() {
            self.write_u32(addr.wrapping_add(4 * i as u32), u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
        }
    }
    /// Loads whole words from `addr` up: the same as one
    /// [`Guest::read_u32`] per word (see [`Guest::write_words`]).
    fn read_words(&mut self, addr: u32, out: &mut [u8]) {
        for (i, w) in out.chunks_exact_mut(4).enumerate() {
            w.copy_from_slice(&self.read_u32(addr.wrapping_add(4 * i as u32)).to_le_bytes());
        }
    }

    /// Four quadwords from `addr` up: the same as one [`Guest::read_u128`]
    /// each, first to last (a matrix).
    fn read_qw4(&mut self, addr: u32) -> [u128; 4] {
        [0, 16, 32, 48].map(|o| self.read_u128(addr.wrapping_add(o)))
    }
    /// Stores four quadwords from `addr` up: the same as one
    /// [`Guest::write_u128`] each, first to last.
    fn write_qw4(&mut self, addr: u32, v: [u128; 4]) {
        for (i, q) in v.into_iter().enumerate() {
            self.write_u128(addr.wrapping_add(16 * i as u32), q);
        }
    }
    /// The four quadwords at `src`, for a caller that stores each result at
    /// `dst` before it loads the next one: `Some` when loading all four now
    /// and storing with [`Guest::write_qw4`] afterwards is the same thing.
    fn read_qw4_for(&mut self, _dst: u32, _src: u32) -> Option<[u128; 4]> {
        None
    }

    /// `lwc1`: a float load into the FPU. A denormal pattern reads as a
    /// signed zero (ADR 0003).
    fn read_f32(&mut self, addr: u32) -> Ps2F32 {
        Ps2F32::from_bits(self.read_u32(addr))
    }
    /// `swc1`: stores the register bits unchanged.
    fn write_f32(&mut self, addr: u32, v: Ps2F32) {
        self.write_u32(addr, v.to_bits());
    }
    fn read_i8(&mut self, addr: u32) -> i8 {
        self.read_u8(addr) as i8
    }
    fn read_i16(&mut self, addr: u32) -> i16 {
        self.read_u16(addr) as i16
    }
    fn read_i32(&mut self, addr: u32) -> i32 {
        self.read_u32(addr) as i32
    }
    fn read_i64(&mut self, addr: u32) -> i64 {
        self.read_u64(addr) as i64
    }
}
