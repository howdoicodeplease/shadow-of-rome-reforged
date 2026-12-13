//! The game's three static constructors. They sit outside the function
//! map (the linker put them after the last mapped function, at 0x4af480),
//! so the translator never saw them. `mwInit` runs them through the table
//! at 0x4b0930. Written from the retail code; `tests/ctors.rs` in the
//! scratch harness compares all 32 MB of RAM with the original run on
//! ee-oracle.

use sor_platform::GuestMem;

/// Constructor addresses, in table order.
pub const CTORS: [u32; 3] = [0x004a_f480, 0x004a_f4d0, 0x004a_f670];

/// Runs the constructor at `addr` against `m`; false if `addr` is not one.
pub fn run(addr: u32, m: &mut dyn GuestMem) -> bool {
    match addr {
        0x004a_f480 => vtables(m),
        0x004a_f4d0 => mt_seed(m),
        0x004a_f670 => random_table(m),
        _ => return false,
    }
    true
}

/// 0x4af480: two global objects (stride 0x2220 from 0x4c45c0) get their
/// vtable pointer: the base class's first, then the derived class's.
fn vtables(m: &mut dyn GuestMem) {
    let mut obj = 0x004c_45c0u32;
    while obj != 0x004c_8a00 {
        m.write_u32(obj + 0x1c0, 0x004b_0940);
        m.write_u32(obj + 0x1c0, 0x004b_0960);
        obj += 0x2220;
    }
}

/// 0x4af4d0: Mersenne Twister `sgenrand(4357)` (Knuth's LCG seeding) into
/// `mt[624]` at 0x544840, then `mti = 624` at 0x545200.
fn mt_seed(m: &mut dyn GuestMem) {
    let mut seed: u32 = 4357;
    for i in 0..624u32 {
        let mut v = seed & 0xffff_0000;
        seed = seed.wrapping_mul(69069).wrapping_add(1);
        v |= (seed & 0xffff_0000) >> 16;
        seed = seed.wrapping_mul(69069).wrapping_add(1);
        m.write_u32(0x0054_4840 + 4 * i, v);
    }
    m.write_u32(0x0054_5200, 624);
}

/// Elements of the 96-entry, 64-byte table at 0x475fa0 whose halfword at
/// +0x2e the constructor fills (all but 0x20, 0x3a, 0x3b and 0x41).
fn random_table_slots() -> impl Iterator<Item = u32> {
    (0..0x60u32).filter(|i| !matches!(i, 0x20 | 0x3a | 0x3b | 0x41))
}

/// 0x4af670 (unrolled in the original): for each slot, step the 32-bit
/// generator at 0x4ec270 (`x = (rotl(x, 1) + 1) ^ 0x873ca9e5`, stored back
/// each step) and store `(x & 31) + 50`.
fn random_table(m: &mut dyn GuestMem) {
    for i in random_table_slots() {
        let x = m.read_u32(0x004e_c270);
        let x = (x.rotate_left(1).wrapping_add(1)) ^ 0x873c_a9e5;
        m.write_u32(0x004e_c270, x);
        m.write_u16(0x0047_5fce + 0x40 * i, ((x & 31) + 50) as u16);
    }
}
