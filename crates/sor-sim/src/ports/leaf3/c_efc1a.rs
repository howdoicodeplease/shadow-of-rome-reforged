//! `c_efc1a`: effect family 0x1a particle packets.

use sor_ps2::Ps2F32;

use super::c_efc18::pckt_anim_step;
use crate::guest::Guest;

/// Growth of the packet's scale (+0x24) per frame.
const GROW: Ps2F32 = Ps2F32::from_bits(0x3fc0_0000); // 1.5

/// `efc1a01_pckt_move(EFC_PCKT_HEAD*)` at 0x319b90.
///
/// Grows the packet by 1.5 per frame. Phase 0 (+8) fades alpha (+0x1b) in
/// by 15 per frame up to 127, then phase 1 fades it out by 7; the packet
/// dies (returns 0) when alpha drops below 8. Otherwise steps the
/// animation and returns 1, or 0 when it ended.
pub fn efc1a01_pckt_move(g: &mut dyn Guest, pk: u32) -> u32 {
    let s = g.read_f32(pk.wrapping_add(36));
    g.write_f32(pk.wrapping_add(36), s + GROW);
    match g.read_u32(pk.wrapping_add(8)) {
        1 => {
            let a = g.read_u8(pk.wrapping_add(27));
            if a < 8 {
                g.write_u8(pk.wrapping_add(27), 0);
                return 0;
            }
            g.write_u8(pk.wrapping_add(27), a - 7);
        }
        0 => {
            let a = g.read_u8(pk.wrapping_add(27));
            if a >= 127 {
                g.write_u8(pk.wrapping_add(27), 127);
                g.write_u32(pk.wrapping_add(8), 1);
            } else {
                g.write_u8(pk.wrapping_add(27), a + 15);
            }
        }
        _ => {}
    }
    pckt_anim_step(g, pk) as u32
}

pub fn efc1a01_pckt_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = efc1a01_pckt_move(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
