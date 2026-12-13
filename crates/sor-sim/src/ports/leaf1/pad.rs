//! `c_pad.cpp`: `classPAD`, the pad reader and its menu helpers.

use sor_ps2::Ps2F32;

use super::abi::{a, r32, void};
use crate::gen::GenPort;
use crate::guest::Guest;

/// `classPAD::input_data` (0x12c830): steps a menu value with up/down keys
/// and wraps or clamps it to `[num_min, num_max]`.
///
/// `flag` bit 0 picks the raw pad words (`PAD_DATA`, +0xeec) or the custom
/// mapping (`PAD_CUSTOM`, +0xf00); bits 2-3 pick On (8), Trg (4) or Rep (0)
/// of virtual pad `pad_id` (60-byte stride). For bits 2-3 = 0xc the
/// original reads no key word and tests the keys against the register that
/// still holds `this`; the port reproduces that.
#[allow(clippy::too_many_arguments)]
pub fn input_data(
    g: &mut dyn Guest,
    this: u32,
    now: i32,
    up_key: u32,
    down_key: u32,
    num_max: i32,
    num_min: i32,
    add: i32,
    flag: u8,
    pad_id: u32,
) -> i32 {
    let flag = flag as u32;
    let base = this.wrapping_add(pad_id.wrapping_mul(60));
    let sel = flag & 0xc;
    let off = match (flag & 1 != 0, sel) {
        (true, 8) => Some(0xeec),
        (true, 4) => Some(0xef4),
        (true, 0) => Some(0xefc),
        (false, 8) => Some(0xf10),
        (false, 4) => Some(0xf18),
        (false, 0) => Some(0xf1c),
        _ => None,
    };
    let key = match off {
        Some(o) => g.read_u32(base.wrapping_add(o)),
        None => this,
    };
    let mut now = now;
    if key & up_key != 0 {
        now = now.wrapping_add(add);
    }
    if key & down_key != 0 {
        now = now.wrapping_sub(add);
    }
    if now < num_min {
        if flag & 2 != 0 {
            num_min
        } else if flag & 0x10 != 0 {
            num_max.wrapping_add(now.wrapping_sub(num_min))
        } else {
            num_max
        }
    } else if num_max < now {
        if flag & 2 != 0 {
            num_max
        } else if flag & 0x10 != 0 {
            num_min.wrapping_add(now.wrapping_sub(num_max).wrapping_sub(1))
        } else {
            num_min
        }
    } else {
        now
    }
}

/// `classPAD::custom_add` (0x12d1c0): appends an (output, input) pair to
/// pad `no`'s custom mapping table (at most 32 entries).
pub fn custom_add(g: &mut dyn Guest, this: u32, no: u32, output: u32, input: u32) {
    let p = this
        .wrapping_add(no.wrapping_mul(0x1fc))
        .wrapping_add(0x5f8);
    let n = g.read_u32(p.wrapping_add(0x100));
    if n == 0x20 {
        return;
    }
    g.write_u32(p.wrapping_add(n << 2), output);
    let n = g.read_u32(p.wrapping_add(0x100));
    g.write_u32((n << 2).wrapping_add(p).wrapping_add(0x80), input);
    let n = g.read_u32(p.wrapping_add(0x100));
    g.write_u32(p.wrapping_add(0x100), n.wrapping_add(1));
}

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x12c830,
        name: "input_data__8classPADFiUiUiiiiUcUi",
        run: |g, i, _: &[Ps2F32]| {
            r32(input_data(
                g,
                a(i, 0),
                a(i, 1) as i32,
                a(i, 2),
                a(i, 3),
                a(i, 4) as i32,
                a(i, 5) as i32,
                a(i, 6) as i32,
                i[7] as u8,
                a(i, 8),
            ) as u32)
        },
    },
    GenPort {
        addr: 0x12d1c0,
        name: "custom_add__8classPADFiUiUi",
        run: |g, i, _: &[Ps2F32]| {
            custom_add(g, a(i, 0), a(i, 1), a(i, 2), a(i, 3));
            void()
        },
    },
];
