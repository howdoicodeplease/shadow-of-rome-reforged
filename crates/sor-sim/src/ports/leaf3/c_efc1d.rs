//! `c_efc1d`: effect 0x1d (falling debris packets).

use sor_ps2::vu0::{Dest, Vf};
use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Gravity subtracted from the packet's vertical speed each frame (0.8).
const GRAVITY: Ps2F32 = Ps2F32::from_bits(0x3f4c_cccd);

fn read_vf(g: &mut dyn Guest, addr: u32) -> Vf {
    let q = g.read_u128(addr & !0xf);
    Vf::from_bits([
        q as u32,
        (q >> 32) as u32,
        (q >> 64) as u32,
        (q >> 96) as u32,
    ])
}

fn write_vf(g: &mut dyn Guest, addr: u32, v: Vf) {
    let b = v.to_bits();
    let q =
        u128::from(b[0]) | u128::from(b[1]) << 32 | u128::from(b[2]) << 64 | u128::from(b[3]) << 96;
    g.write_u128(addr & !0xf, q);
}

/// `efc1d00_pckt_move(EFC_PCKT_HEAD*)` at 0x330e90.
///
/// Moves one debris packet: position (+0x20) += velocity (+0x30), vertical
/// speed (+0x34) -= 0.8, spin angle (u16 +0x1e) += spin speed (+0x8). While
/// the life timer (+0xc) runs it counts down; afterwards the alpha byte
/// (+0x1b) fades by 8 and the packet dies (returns 0) once it is below 9.
/// Then steps the polygon animation: when the frame counter (+0x11) hits 0
/// it advances the frame pointer (+0x14) by one word; a zero-length frame
/// ends the packet, a frame with flag 0x10 loops back by its length.
/// Returns 1 while alive.
pub fn efc1d00_pckt_move(g: &mut dyn Guest, head: u32) -> u32 {
    let pos = head.wrapping_add(0x20);
    let vel = read_vf(g, head.wrapping_add(0x30));
    let p = read_vf(g, pos);
    let sum = vel.add(p, p, Dest::XYZW);
    write_vf(g, pos, sum);
    let vy = g.read_f32(head.wrapping_add(0x34));
    g.write_f32(head.wrapping_add(0x34), vy - GRAVITY);
    let spin = g.read_u32(head.wrapping_add(8));
    let ang = g.read_u16(head.wrapping_add(0x1e));
    g.write_u16(head.wrapping_add(0x1e), ang.wrapping_add(spin as u16));
    let life = g.read_u32(head.wrapping_add(0xc));
    if life != 0 {
        g.write_u32(head.wrapping_add(0xc), life.wrapping_sub(1));
    } else {
        let alpha = g.read_u8(head.wrapping_add(0x1b));
        if alpha < 9 {
            return 0;
        }
        g.write_u8(head.wrapping_add(0x1b), alpha.wrapping_sub(8));
    }
    let cnt = g.read_u8(head.wrapping_add(0x11)).wrapping_sub(1);
    g.write_u8(head.wrapping_add(0x11), cnt);
    if cnt != 0 {
        return 1;
    }
    let frame = g.read_u32(head.wrapping_add(0x14));
    g.write_u32(head.wrapping_add(0x14), frame.wrapping_add(4));
    let pckt = g.read_u32(head.wrapping_add(0x14));
    let len = g.read_u8(pckt.wrapping_add(2));
    if len == 0 {
        return 0;
    }
    if g.read_u8(pckt.wrapping_add(3)) & 0x10 != 0 {
        g.write_u32(
            head.wrapping_add(0x14),
            pckt.wrapping_sub(u32::from(len) << 2),
        );
        let back = g.read_u32(head.wrapping_add(0x14));
        let n = g.read_u8(back.wrapping_add(2));
        g.write_u8(head.wrapping_add(0x11), n);
    } else {
        g.write_u8(head.wrapping_add(0x11), len);
    }
    1
}

pub fn efc1d00_pckt_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = efc1d00_pckt_move(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
