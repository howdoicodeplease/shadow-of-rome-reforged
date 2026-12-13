//! `c_efc1b`: effect 0x1b packet movers.

use sor_ps2::vu0::{Dest, Vf};
use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Loads a VU register with `lqc2`.
pub(super) fn load_vf(g: &mut dyn Guest, addr: u32) -> Vf {
    let q = g.read_u128(addr);
    Vf::from_bits([
        q as u32,
        (q >> 32) as u32,
        (q >> 64) as u32,
        (q >> 96) as u32,
    ])
}

/// Stores a VU register with `sqc2`.
pub(super) fn store_vf(g: &mut dyn Guest, addr: u32, v: Vf) {
    let b = v.to_bits();
    let q = b[0] as u128 | (b[1] as u128) << 32 | (b[2] as u128) << 64 | (b[3] as u128) << 96;
    g.write_u128(addr, q);
}

/// The inline `pckt_move` shared by the effect packet movers: counts down
/// the current polygon frame's duration (+0x11) and, when it runs out,
/// steps the frame pointer (+0x14) to the next 4-byte frame entry. An
/// entry's byte 2 is its duration (0 ends the animation: returns false);
/// bit 4 of byte 3 loops back by that many entries.
pub(super) fn pckt_move(g: &mut dyn Guest, base: u32) -> bool {
    let c = g.read_u8(base.wrapping_add(17)).wrapping_sub(1);
    g.write_u8(base.wrapping_add(17), c);
    if c != 0 {
        return true;
    }
    let p = g.read_u32(base.wrapping_add(20)).wrapping_add(4);
    g.write_u32(base.wrapping_add(20), p);
    let p = g.read_u32(base.wrapping_add(20));
    let dur = g.read_u8(p.wrapping_add(2));
    if dur == 0 {
        return false;
    }
    if g.read_u8(p.wrapping_add(3)) & 0x10 != 0 {
        g.write_u32(base.wrapping_add(20), p.wrapping_sub((dur as u32) << 2));
        let q = g.read_u32(base.wrapping_add(20));
        let d = g.read_u8(q.wrapping_add(2));
        g.write_u8(base.wrapping_add(17), d);
    } else {
        g.write_u8(base.wrapping_add(17), dur);
    }
    true
}

/// Moves the packet: position (+0x20) += velocity (+0x30) with VU0,
/// then velocity y -= `gravity`.
pub(super) fn fall(g: &mut dyn Guest, base: u32, gravity: Ps2F32) {
    let vel = load_vf(g, base.wrapping_add(48));
    let pos = load_vf(g, base.wrapping_add(32));
    let r = vel.add(pos, Vf::default(), Dest::XYZW);
    store_vf(g, base.wrapping_add(32), r);
    let vy = g.read_f32(base.wrapping_add(52));
    g.write_f32(base.wrapping_add(52), vy - gravity);
}

/// `efc1b00_pckt_move(EFC_PCKT_HEAD*)` at 0x31f0f0.
///
/// In mode 0 (+8) fades the packet's alpha (+0x1b) by its fade speed
/// (+7), steps its animation and lets it fall with gravity 0.15. Returns
/// 0 once it has faded out or the animation ended, else 1.
pub fn efc1b00_pckt_move(g: &mut dyn Guest, head: u32) -> u32 {
    if g.read_u32(head.wrapping_add(8)) != 0 {
        return 1;
    }
    let a = g.read_u8(head.wrapping_add(27));
    let d = g.read_u8(head.wrapping_add(7));
    if a <= d {
        return 0;
    }
    g.write_u8(head.wrapping_add(27), a - d);
    if !pckt_move(g, head) {
        return 0;
    }
    fall(g, head, Ps2F32::from_bits(0x3e19_999a));
    1
}

pub fn efc1b00_pckt_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = efc1b00_pckt_move(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
