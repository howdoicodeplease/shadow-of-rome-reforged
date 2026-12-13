//! `c_random`: `classRANDOM`, the game's Mersenne Twister (MT19937, 1998
//! seeding): a 624-word table at +0 and the read index `mti` at +0x9c0.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Table length.
const N: u32 = 624;
/// Twist offset.
const M: u32 = 397;
/// Offset of `mti`.
const MTI: u32 = 0x9c0;
/// The function-local static `mag01 = { 0, 0x9908b0df }` (gp-30296).
const MAG01: u32 = 0x4b_1418;

/// Fills the table from `seed` with the 1998 Knuth LCG seeding.
fn seed_table(g: &mut dyn Guest, this: u32, mut seed: u32) {
    for i in 0..N {
        let p = this.wrapping_add(i * 4);
        g.write_u32(p, seed & 0xffff_0000);
        seed = seed.wrapping_mul(69069).wrapping_add(1);
        let v = g.read_u32(p);
        g.write_u32(p, v | ((seed & 0xffff_0000) >> 16));
        seed = seed.wrapping_mul(69069).wrapping_add(1);
    }
    g.write_u32(this.wrapping_add(MTI), N);
}

/// `classRANDOM::init(unsigned int)` at 0x2b0600: seeds the generator.
pub fn random_init(g: &mut dyn Guest, this: u32, seed: u32) {
    seed_table(g, this, seed);
}

pub fn random_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    random_init(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// One twist step: `mt[kk] = mt[other] ^ (y >> 1) ^ mag01[y & 1]`.
fn twist(g: &mut dyn Guest, this: u32, kk: u32, next: u32, other: u32) {
    let upper = g.read_u32(this.wrapping_add(kk * 4)) & 0x8000_0000;
    let lower = g.read_u32(this.wrapping_add(next * 4)) & 0x7fff_ffff;
    let y = upper | lower;
    let o = g.read_u32(this.wrapping_add(other * 4));
    let mag = g.read_u32(MAG01.wrapping_add((y & 1) << 2));
    g.write_u32(this.wrapping_add(kk * 4), o ^ (y >> 1) ^ mag);
}

/// `classRANDOM::next_table()` at 0x2b00e0.
///
/// Regenerates all 624 words (seeding with 4357 first when `mti` is 625,
/// "never seeded") and rewinds `mti` to 0.
pub fn random_next_table(g: &mut dyn Guest, this: u32) {
    if g.read_u32(this.wrapping_add(MTI)) == N + 1 {
        seed_table(g, this, 4357);
    }
    for kk in 0..N - M {
        twist(g, this, kk, kk + 1, kk + M);
    }
    for kk in N - M..N - 1 {
        twist(g, this, kk, kk + 1, kk + M - N);
    }
    twist(g, this, N - 1, 0, M - 1);
    g.write_u32(this.wrapping_add(MTI), 0);
}

pub fn random_next_table_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    random_next_table(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
