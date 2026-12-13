//! `c_work_man.cpp`: `classWORK_MAN`, placement of stage work objects.

use sor_ps2::Ps2F32;

use super::abi::{a, void};
use crate::gen::GenPort;
use crate::guest::Guest;

/// Copies a WORK_INIT_TBL position (+0xc, 3 floats) to `obj + pos`, sets w
/// to 1.0, and the rotation at `obj + rot` to (0, dir, 0).
///
/// The floats move through `lwc1`/`swc1` with no arithmetic, which keeps
/// every bit pattern (denormals included), so they are copied as words.
fn place(g: &mut dyn Guest, obj: u32, tbl: u32, pos: u32, rot: u32) {
    for k in 0..3u32 {
        let v = g.read_u32(tbl.wrapping_add(0xc + 4 * k));
        g.write_u32(obj.wrapping_add(pos + 4 * k), v);
    }
    g.write_u32(obj.wrapping_add(pos + 0xc), 0x3f80_0000);
    g.write_u16(obj.wrapping_add(rot), 0);
    let dir = g.read_u16(tbl.wrapping_add(0x18));
    g.write_u16(obj.wrapping_add(rot + 2), dir);
    g.write_u16(obj.wrapping_add(rot + 4), 0);
}

/// `classWORK_MAN::work_group_init` (0x16e8e0): initial placement of an
/// object by its table entry's type (byte +1).
pub fn work_group_init(g: &mut dyn Guest, _this: u32, obj: u32, tbl: u32) {
    match g.read_u8(tbl.wrapping_add(1)) {
        0xc => place(g, obj, tbl, 0x90, 0xb0),
        8 => {
            place(g, obj, tbl, 0x390, 0x3a0);
            g.write_u32(obj.wrapping_add(0x690), 0);
        }
        4 => {
            place(g, obj, tbl, 0x3c0, 0x3d0);
            g.write_u32(obj.wrapping_add(0x384), 0);
        }
        1 | 0 => place(g, obj, tbl, 0x390, 0x3a0),
        2 => {
            place(g, obj, tbl, 0x390, 0x3a0);
            g.write_u8(obj.wrapping_add(0x450), 1);
            g.write_u8(obj.wrapping_add(0x451), 1);
        }
        _ => {}
    }
}

pub const PORTS: &[GenPort] = &[GenPort {
    addr: 0x16e8e0,
    name: "work_group_init__13classWORK_MANFP14classOBJ_MODELP13WORK_INIT_TBL",
    run: |g, i, _: &[Ps2F32]| {
        work_group_init(g, a(i, 0), a(i, 1), a(i, 2));
        void()
    },
}];
