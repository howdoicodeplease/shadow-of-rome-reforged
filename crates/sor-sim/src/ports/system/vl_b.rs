//! Small value-level helpers shared by the group B system ports.

use crate::rt::{sx, Mem};

/// Calls the game function at `addr` with 32-bit integer arguments (each
/// goes in its register sign-extended, as the original's 32-bit moves leave
/// it); returns `$v0` as the callee left it.
pub(super) fn call(m: &mut Mem<'_>, addr: u32, args: &[u32]) -> u64 {
    // Arguments past the eighth are the callee's stack arguments.
    let mut ints = [0u64; 12];
    for (slot, &a) in ints.iter_mut().zip(args) {
        *slot = sx(a);
    }
    m.call(addr, &ints[..args.len()], &[]).0
}

/// [`call`] for a callee whose result is a pointer or a 32-bit integer.
pub(super) fn call32(m: &mut Mem<'_>, addr: u32, args: &[u32]) -> u32 {
    call(m, addr, args) as u32
}

/// Whether a callee's `int` result is greater than zero. The original
/// tests the whole 64-bit register (`blez`/`bgtz`).
pub(super) fn positive(ret: u64) -> bool {
    (ret as i64) > 0
}
