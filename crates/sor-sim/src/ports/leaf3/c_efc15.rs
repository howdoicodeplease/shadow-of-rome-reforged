//! `c_efc15`: effect 15, the flower-petal shower.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Guest address of the 64-entry table of random fractions in [0, 1).
pub const RAND_FRAC_TBL: u32 = 0x0042_72f0;
/// Guest address of the global random seed.
pub const G_RNG: u32 = 0x004e_c270;
/// Scratchpad word holding the shower's remaining-time counter; petals fade
/// once it reaches 0.
pub const SPR_TIMER: u32 = 0x7000_02e0;

/// Per-frame gravity added to a petal's vertical speed (-0.1633).
const PETAL_GRAVITY: u32 = 0xbe27_381d;
/// Spin step of a petal (angle units per frame).
const PETAL_SPIN: u16 = 13;
/// Size a petal grows to, and its growth per frame.
const PETAL_SIZE_MAX: u16 = 384;
const PETAL_GROW: u16 = 16;

/// Steps the global random seed as the game's `RAND_STEP` does.
fn rand_step(g: &mut dyn Guest) -> u32 {
    let rng = g.read_u32(G_RNG);
    let rng = (rng << 1).wrapping_add(rng >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(G_RNG, rng);
    rng
}

/// Random flutter in [-3, 3): `6 * frac[rng & 63] - 3`.
fn flutter(g: &mut dyn Guest) -> Ps2F32 {
    let r = rand_step(g);
    let frac = g.read_f32(RAND_FRAC_TBL.wrapping_add((r & 0x3f) << 2));
    Ps2F32::from_bits(0x40c0_0000) * frac - Ps2F32::from_bits(0x4040_0000)
}

/// Damps speed component at `spd` by `sway` (stopping it once smaller).
fn damp(g: &mut dyn Guest, spd: u32, sway: u32) {
    let zero = Ps2F32::ZERO;
    let s = g.read_f32(sway);
    let s_abs = if s.ps2_lt(zero) { -s } else { s };
    let mut v = g.read_f32(spd);
    if v.ps2_lt(zero) {
        v = -v;
    }
    if v.ps2_lt(s_abs) {
        g.write_u32(spd, 0);
    } else {
        let v = g.read_f32(spd) - s;
        g.write_f32(spd, v);
    }
}

/// `efc1500_pckt_move(EFC_PCKT_HEAD*)` at 0x2e67e0.
///
/// Moves one petal: position (+0x20) += speed (+0x30) plus a random XZ
/// flutter and a random 0/1 lift, gravity on the vertical speed, sideways
/// speed damped by the sway values (+0x8, +0xc), spin (+0x1e, direction by
/// bit 0 of +0x4) and growth (+0x1c up to 384). Once the scratchpad shower
/// timer is 0 the alpha (+0x1b) fades by +0x7 per frame. Finally steps the
/// animation sequence (+0x14, frame counter +0x11; a sequence entry with
/// bit 4 of +0x3 loops back). Returns 0 when the petal is done, else 1.
pub fn efc1500_pckt_move(g: &mut dyn Guest, h: u32) -> u32 {
    let at = |o: u32| h.wrapping_add(o);
    // X.
    let f = flutter(g);
    let spd = g.read_f32(at(48));
    let pos = g.read_f32(at(32));
    g.write_f32(at(32), pos + (spd + f));
    // Y: a random 0/1 lift.
    let lift = Ps2F32::from_i32(((rand_step(g) >> 9) & 1) as i32);
    let spd = g.read_f32(at(52));
    let pos = g.read_f32(at(36));
    g.write_f32(at(36), pos + (spd + lift));
    // Z.
    let f = flutter(g);
    let spd = g.read_f32(at(56));
    let pos = g.read_f32(at(40));
    g.write_f32(at(40), pos + (spd + f));
    let spd = g.read_f32(at(52));
    g.write_f32(at(52), spd + Ps2F32::from_bits(PETAL_GRAVITY));
    damp(g, at(48), at(8));
    damp(g, at(56), at(12));
    let spin = g.read_u16(at(30));
    if g.read_i16(at(4)) & 1 != 0 {
        g.write_u16(at(30), spin.wrapping_add(PETAL_SPIN));
    } else {
        g.write_u16(at(30), spin.wrapping_sub(PETAL_SPIN));
    }
    let size = g.read_u16(at(28));
    if size < PETAL_SIZE_MAX {
        g.write_u16(at(28), size + PETAL_GROW);
    }
    if g.read_u32(SPR_TIMER) == 0 {
        let fade = g.read_u8(at(7));
        let alpha = g.read_u8(at(27));
        if fade >= alpha {
            return 0;
        }
        g.write_u8(at(27), alpha - fade);
    }
    // Sequence step.
    let cnt = g.read_u8(at(17)).wrapping_sub(1);
    g.write_u8(at(17), cnt);
    if cnt != 0 {
        return 1;
    }
    let p = g.read_u32(at(20)).wrapping_add(4);
    g.write_u32(at(20), p);
    let p = g.read_u32(at(20));
    let len = g.read_u8(p.wrapping_add(2));
    if len == 0 {
        return 0;
    }
    if g.read_u8(p.wrapping_add(3)) & 0x10 != 0 {
        g.write_u32(at(20), p.wrapping_sub((len as u32) << 2));
        let q = g.read_u32(at(20));
        let n = g.read_u8(q.wrapping_add(2));
        g.write_u8(at(17), n);
    } else {
        g.write_u8(at(17), len);
    }
    1
}

pub fn efc1500_pckt_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = efc1500_pckt_move(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
