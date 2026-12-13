//! Placement `operator new(unsigned int, void*)`.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `operator new(unsigned int size, void* mem)` at 0x226b20: returns `mem`
/// (`move v0, a1`, the full 64-bit register).
pub fn placement_new(_size: u64, mem: u64) -> u64 {
    mem
}

pub(crate) fn placement_new_gen(_: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    (placement_new(i[0], i[1]), Ps2F32::ZERO)
}
