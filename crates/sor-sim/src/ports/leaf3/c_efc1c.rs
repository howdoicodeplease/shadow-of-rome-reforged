//! `c_efc1c`: effect 0x1c packet movers.

use sor_ps2::Ps2F32;

use super::c_efc1b::{fall, pckt_move};
use crate::guest::Guest;

/// `efc1c00_pckt_move(EFC_PCKT_HEAD*)` at 0x32fdf0.
///
/// Grows the packet's size (+0x1c) by its growth rate (+8), counts its
/// life (+0xa) down by the decay (+0xc) and derives the alpha (+0x1b)
/// from the life's high byte, steps the animation and lets it fall with
/// gravity 0.8. Returns 0 once its life is spent or the animation ended,
/// else 1.
pub fn efc1c00_pckt_move(g: &mut dyn Guest, head: u32) -> u32 {
    let size = g.read_u16(head.wrapping_add(28));
    let grow = g.read_u16(head.wrapping_add(8));
    g.write_u16(head.wrapping_add(28), size.wrapping_add(grow));
    let life = g.read_u16(head.wrapping_add(10));
    let decay = g.read_u16(head.wrapping_add(12));
    if life <= decay {
        return 0;
    }
    g.write_u16(head.wrapping_add(10), life - decay);
    let life = g.read_u16(head.wrapping_add(10));
    g.write_u8(head.wrapping_add(27), (life >> 8) as u8);
    if !pckt_move(g, head) {
        return 0;
    }
    fall(g, head, Ps2F32::from_bits(0x3f4c_cccd));
    1
}

pub fn efc1c00_pckt_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = efc1c00_pckt_move(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
