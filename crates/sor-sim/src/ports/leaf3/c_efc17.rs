//! `c_efc17`: effect 0x17 packet movers (em58's effect).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `DAT_004660f0`: em58 packet parameters, 0x20 bytes each: fade-in
/// time +0xc, wait time +0xe, fade-out time +0x10.
const EM58_PARAMS: u32 = 0x46_60f0;

/// `div` quotient as the R5900 leaves it in LO: a zero divisor gives -1
/// for a non-negative dividend and 1 otherwise.
fn mips_div(a: i32, b: i32) -> i32 {
    if b == 0 {
        if a >= 0 {
            -1
        } else {
            1
        }
    } else {
        a.wrapping_div(b)
    }
}

/// `efc_em58_pckt_move(EFC_PCKT_HEAD*)` at 0x2f08e0.
///
/// Fades the packet in over the parameter's in-time, holds it, then fades
/// it out (alpha +0x1b scaled from the head's alpha +6, timer +0xa, state
/// +9, parameter index +8); meanwhile grows its size (+0x1c) by +0xc and
/// spins it (+0x1e, 12-bit angle) by +0xe. Returns 0 when it has faded
/// out or shrunk to nothing, else 1.
pub fn efc_em58_pckt_move(g: &mut dyn Guest, head: u32) -> u32 {
    let no = g.read_u8(head.wrapping_add(8)) as u32;
    let rno = g.read_u8(head.wrapping_add(9));
    let param = EM58_PARAMS.wrapping_add(no << 5);
    let timer = head.wrapping_add(10);
    match rno {
        0 => {
            let t = g.read_i16(timer).wrapping_add(1);
            g.write_u16(timer, t as u16);
            let in_time = g.read_u16(param.wrapping_add(12)) as i32;
            let hold = if (t as i32) >= in_time {
                true
            } else {
                let a = g.read_u8(head.wrapping_add(6)) as i32;
                let t = g.read_i16(timer) as i32;
                let v = mips_div(a.wrapping_mul(t), in_time);
                if v < a {
                    g.write_u8(head.wrapping_add(27), v as u8);
                    false
                } else {
                    true
                }
            };
            if hold {
                let a = g.read_u8(head.wrapping_add(6));
                g.write_u8(head.wrapping_add(27), a);
                let w = g.read_u16(param.wrapping_add(14));
                g.write_u16(timer, w);
                g.write_u8(head.wrapping_add(9), 1);
            }
        }
        1 => {
            let t = g.read_i16(timer).wrapping_sub(1);
            g.write_u16(timer, t as u16);
            if t <= 0 {
                let o = g.read_u16(param.wrapping_add(16));
                g.write_u16(timer, o);
                g.write_u8(head.wrapping_add(9), 2);
            }
        }
        2 => {
            let t = g.read_i16(timer).wrapping_sub(1);
            g.write_u16(timer, t as u16);
            if t <= 0 {
                return 0;
            }
            let a = g.read_u8(head.wrapping_add(6)) as i32;
            let t = g.read_i16(timer) as i32;
            let out_time = g.read_u16(param.wrapping_add(16)) as i32;
            let v = mips_div(a.wrapping_mul(t), out_time);
            if v == 0 {
                return 0;
            }
            g.write_u8(head.wrapping_add(27), v as u8);
        }
        _ => {}
    }
    let size = g.read_u16(head.wrapping_add(28)) as i32;
    let spd = g.read_i16(head.wrapping_add(12)) as i32;
    let s = size.wrapping_add(spd);
    if s <= 0 {
        return 0;
    }
    g.write_u16(head.wrapping_add(28), s as u16);
    let rot_spd = g.read_i16(head.wrapping_add(14)) as i32;
    let rot = g.read_u16(head.wrapping_add(30)) as i32;
    g.write_u16(
        head.wrapping_add(30),
        (rot.wrapping_add(rot_spd) & 0xfff) as u16,
    );
    1
}

pub fn efc_em58_pckt_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = efc_em58_pckt_move(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
