//! `c_mess_seq`: `classMESS_SEQ`, timed caption/message sequences for
//! cutscenes.
//!
//! Layout: four sequence headers at +0 (`m0`, `mNum`, `m8`, `mOfs`), the
//! previous event counter at +0x10 and the current entry index at +0x14.
//! Each sequence is `mNum` 6-byte entries at `head + mOfs`: event count
//! (u16), message id (i16), flags (u8), pad.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

const OLD_COUNT: u32 = 0x10;
const CUR_INDEX: u32 = 0x14;

/// `classMESS_SEQ::seq_move(int, unsigned short, unsigned char)` at 0x308990.
///
/// Advances sequence `seq` to event counter `cnt`. Returns the message id of
/// the first entry at or after `cnt` when that entry falls in the window
/// since the previous call and is shown (captions on, or the entry's own
/// flag bit 0); -2 when `cnt` is past the last entry; -1 otherwise.
pub fn mess_seq_seq_move(g: &mut dyn Guest, ms: u32, seq: i32, cnt: u16, caption: u8) -> i32 {
    let cnt = cnt as i32;
    let ret = seq_lookup(g, ms, seq, cnt, caption);
    g.write_u32(ms.wrapping_add(OLD_COUNT), cnt as u32);
    ret
}

fn seq_lookup(g: &mut dyn Guest, ms: u32, seq: i32, cnt: i32, caption: u8) -> i32 {
    if cnt < g.read_i32(ms.wrapping_add(OLD_COUNT)) {
        g.write_u32(ms.wrapping_add(OLD_COUNT), cnt as u32);
    }
    if seq >= 4 {
        return -1;
    }
    let head = g.read_u32(ms.wrapping_add((seq as u32) << 2));
    if head == 0 {
        return -1;
    }
    let num = g.read_i32(head.wrapping_add(4));
    if num <= 0 {
        return -1;
    }
    let ofs = g.read_u32(head.wrapping_add(12));
    let param = head.wrapping_add(ofs);
    let last = param
        .wrapping_add((num as u32).wrapping_mul(6))
        .wrapping_sub(6);
    if (g.read_u16(last) as i32) < cnt {
        return -2;
    }
    let n = num as i16;
    let mut found: i16 = -1;
    let mut i: i16 = 0;
    while i < n {
        let e = param.wrapping_add((i as i32 as u32).wrapping_mul(6));
        if g.read_u16(e) as i32 >= cnt {
            found = i;
            break;
        }
        i = i.wrapping_add(1);
    }
    g.write_u32(ms.wrapping_add(CUR_INDEX), found as i32 as u32);
    let idx = g.read_i32(ms.wrapping_add(CUR_INDEX));
    if idx < 0 {
        return -1;
    }
    let e = param.wrapping_add((idx as u32).wrapping_mul(6));
    let at = g.read_u16(e) as i32;
    if at < g.read_i32(ms.wrapping_add(OLD_COUNT)) || cnt < at {
        return -1;
    }
    if caption == 1 || g.read_u8(e.wrapping_add(4)) & 1 != 0 {
        g.read_i16(e.wrapping_add(2)) as i32
    } else {
        -1
    }
}

pub fn mess_seq_seq_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = mess_seq_seq_move(g, i[0] as u32, i[1] as i32, i[2] as u16, i[3] as u8);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classMESS_SEQ::seq_init()` at 0x308ad0: clears all four sequences and
/// both counters. Returns 0.
pub fn mess_seq_seq_init(g: &mut dyn Guest, ms: u32) -> i32 {
    g.write_u32(ms.wrapping_add(20), 0);
    g.write_u32(ms.wrapping_add(16), 0);
    g.write_u32(ms, 0);
    g.write_u32(ms.wrapping_add(4), 0);
    g.write_u32(ms.wrapping_add(8), 0);
    g.write_u32(ms.wrapping_add(12), 0);
    0
}

pub fn mess_seq_seq_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = mess_seq_seq_init(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classMESS_SEQ::seq_entry(unsigned int*, unsigned int)` at 0x308af0.
///
/// Installs sequence data `data` in slot `id` (0..=3). Returns 0, or -1 for
/// an invalid slot.
pub fn mess_seq_seq_entry(g: &mut dyn Guest, ms: u32, data: u32, id: u32) -> i32 {
    if id < 4 {
        g.write_u32(ms.wrapping_add(id << 2), data);
        0
    } else {
        -1
    }
}

pub fn mess_seq_seq_entry_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = mess_seq_seq_entry(g, i[0] as u32, i[1] as u32, i[2] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}
