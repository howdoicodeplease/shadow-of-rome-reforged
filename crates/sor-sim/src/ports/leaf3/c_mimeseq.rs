//! `c_mimeseq`: `classMIMESEQ`, facial-animation (mime) sequences.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `pl_info_num` (.sdata, `gp - 0x6c30`): the package count.
const PL_INFO_NUM: u32 = 0x4b1e40;

/// `classMIMESEQ::get_eye_parts_no()` at 0x31b390.
///
/// Finds the model's first eye part (unit bit 2 set, first group without a
/// shape list) and returns the lowest matrix number its groups use, or
/// 0xffffffff when there is none.
pub fn mimeseq_get_eye_parts_no(g: &mut dyn Guest, ms: u32) -> u32 {
    let model = g.read_u32(ms.wrapping_add(16));
    let mut best: u32 = 0xffff_ffff;
    let head = g.read_u32(model.wrapping_add(120));
    let parts = g.read_u16(head) as u32;
    if parts == 0 {
        return best;
    }
    let mut part = head.wrapping_add(16);
    for _ in 0..parts {
        if g.read_u8(part.wrapping_add(0x18)) & 4 != 0 {
            let mut group = g.read_u32(part.wrapping_add(0x20));
            if g.read_u32(group.wrapping_add(0x18)) == 0 {
                let groups = g.read_u8(part.wrapping_add(0x24)) as u32;
                for _ in 0..groups {
                    let mut mat = g.read_u32(group.wrapping_add(0x10));
                    let mut i: u32 = 0;
                    while i < g.read_u16(group) as u32 {
                        let idx = (g.read_u8(mat) >> 2) as u32;
                        if idx < best {
                            best = idx;
                        }
                        i += 1;
                        mat = mat.wrapping_add(2);
                    }
                    group = group.wrapping_add(28);
                }
                return best;
            }
        }
        part = part.wrapping_add(80);
    }
    best
}

pub fn mimeseq_get_eye_parts_no_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = mimeseq_get_eye_parts_no(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classMIMESEQ::init_length()` at 0x31b460.
///
/// Stores the sequence length in frames at +0x2c. In FCE mode (+0x1d set)
/// it is the largest last-key-frame time of the eye table and of every mime
/// header; otherwise the length of sequence +0x1c from the 12-byte table at
/// `data + data[+8]`.
pub fn mimeseq_init_length(g: &mut dyn Guest, ms: u32) {
    let len = if g.read_u8(ms.wrapping_add(29)) == 0 {
        let data = g.read_u32(ms.wrapping_add(20));
        let seq = g.read_u8(ms.wrapping_add(28)) as u32;
        let ofs = g.read_u32(data.wrapping_add(8));
        g.read_u32(
            data.wrapping_add(ofs)
                .wrapping_add(seq * 12)
                .wrapping_add(4),
        )
    } else {
        let fce = g.read_u32(ms.wrapping_add(20));
        let mut len: u32 = 0;
        let keys = g.read_u32(fce.wrapping_add(20));
        let n = g.read_u16(fce.wrapping_add(16)) as u32;
        let last = g.read_u16(fce.wrapping_add(keys).wrapping_add(n << 2).wrapping_sub(4)) as u32;
        if last != 0 {
            len = last;
        }
        let mimes = g.read_u8(fce.wrapping_add(4)) as u32;
        for k in 0..mimes {
            let mh = fce.wrapping_add(8 * k);
            let keys = g.read_u32(mh.wrapping_add(28));
            let n = g.read_u16(mh.wrapping_add(24)) as u32;
            let last =
                g.read_u16(fce.wrapping_add(keys).wrapping_add(n << 2).wrapping_sub(4)) as u32;
            if len < last {
                len = last;
            }
        }
        len
    };
    g.write_u32(ms.wrapping_add(44), len);
}

pub fn mimeseq_init_length_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    mimeseq_init_length(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `init(int*)` at 0x31c7f0 (c_mimeseq.cpp): clears the two counters and the
/// global package count. Returns 0.
pub fn mimeseq_init(g: &mut dyn Guest, counters: u32) -> i32 {
    g.write_u32(counters, 0);
    g.write_u32(counters.wrapping_add(4), 0);
    g.write_u32(PL_INFO_NUM, 0);
    0
}

pub fn mimeseq_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = mimeseq_init(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}
