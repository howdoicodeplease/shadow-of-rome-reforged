//! `c_efc18`: effect family 0x18 particle packets.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Scratchpad word holding the current effect context pointer.
const SPR_EFC_CTX: u32 = 0x7000_02e4;

/// Steps a packet's texture animation: counts down the frame timer (+0x11)
/// and on expiry advances the 4-byte frame cursor (+0x14). A frame with zero
/// duration ends the animation (returns false); a frame with flag 0x10 loops
/// back by its duration in frames.
pub(super) fn pckt_anim_step(g: &mut dyn Guest, pk: u32) -> bool {
    let t = g.read_u8(pk.wrapping_add(17)).wrapping_sub(1);
    g.write_u8(pk.wrapping_add(17), t);
    if t != 0 {
        return true;
    }
    let cur = g.read_u32(pk.wrapping_add(20));
    g.write_u32(pk.wrapping_add(20), cur.wrapping_add(4));
    let frame = g.read_u32(pk.wrapping_add(20));
    let n = g.read_u8(frame.wrapping_add(2));
    if n == 0 {
        return false;
    }
    if g.read_u8(frame.wrapping_add(3)) & 0x10 != 0 {
        g.write_u32(pk.wrapping_add(20), frame.wrapping_sub((n as u32) << 2));
        let frame = g.read_u32(pk.wrapping_add(20));
        let n = g.read_u8(frame.wrapping_add(2));
        g.write_u8(pk.wrapping_add(17), n);
    } else {
        g.write_u8(pk.wrapping_add(17), n);
    }
    true
}

/// `efc1804_pckt_move(EFC_PCKT_HEAD*)` at 0x2f4660.
///
/// Spins the packet (+0x1c) by four times the context's rate, fades its
/// life (+8) by 1024 per frame with alpha (+0x1b) = life >> 8, and steps its
/// animation. Returns 0 once the packet has expired, else 1.
pub fn efc1804_pckt_move(g: &mut dyn Guest, pk: u32) -> u32 {
    let rot = g.read_u16(pk.wrapping_add(28));
    let ctx = g.read_u32(SPR_EFC_CTX);
    let rate = g.read_u16(ctx.wrapping_add(28));
    g.write_u16(pk.wrapping_add(28), rot.wrapping_add(rate << 2));
    let life = g.read_u32(pk.wrapping_add(8));
    if life < 1025 {
        return 0;
    }
    g.write_u32(pk.wrapping_add(8), life - 1024);
    let life = g.read_u32(pk.wrapping_add(8));
    g.write_u8(pk.wrapping_add(27), (life >> 8) as u8);
    pckt_anim_step(g, pk) as u32
}

pub fn efc1804_pckt_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = efc1804_pckt_move(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
