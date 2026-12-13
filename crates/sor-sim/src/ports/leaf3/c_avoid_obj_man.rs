//! `c_avoid_obj_man`: `classAVOID_OBJ_MAN`, the double-buffered queue of
//! obstacles registered each frame.
//!
//! Layout: two queues of 64 entries of 48 bytes (0xc00 bytes each) at +0,
//! the entry counts of both queues as halves at +0x1800/+0x1802, and the
//! index of the queue being filled as a signed byte at +0x1804.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

const COUNTS: u32 = 0x1800;
const QUEUE_INDEX: u32 = 0x1804;
/// Entries per queue.
const QUEUE_CAPACITY: i32 = 64;

/// `classAVOID_OBJ_MAN::entry(classAVOID_OBJ*)` at 0x328ac0.
///
/// Appends an enabled obstacle to the queue being filled: its model, shape
/// kind and byte +6, its position (the model's at +0x90 when it has one,
/// else its own at +0x40) and its extents (+0x50). Returns the new entry, or
/// 0 when the queue is full or the obstacle is disabled.
pub fn avoid_obj_man_entry(g: &mut dyn Guest, man: u32, obj: u32) -> u32 {
    let q = g.read_i8(man.wrapping_add(QUEUE_INDEX)) as i32;
    let count_at = man
        .wrapping_add((q as u32).wrapping_mul(2))
        .wrapping_add(COUNTS);
    let n = g.read_i16(count_at) as i32;
    if n >= QUEUE_CAPACITY {
        return 0;
    }
    if g.read_i8(obj.wrapping_add(4)) == 0 {
        return 0;
    }
    let queue = man.wrapping_add((q as u32).wrapping_mul(3) << 10);
    g.write_u16(count_at, (n + 1) as u16);
    let e = queue.wrapping_add((n as u32).wrapping_mul(3) << 4);
    let model = g.read_u32(obj);
    g.write_u32(e, model);
    let kind = g.read_u8(obj.wrapping_add(5));
    g.write_u8(e.wrapping_add(4), kind);
    let b6 = g.read_u8(obj.wrapping_add(6));
    g.write_u8(e.wrapping_add(5), b6);
    let model = g.read_u32(obj);
    let pos = if model != 0 {
        g.read_u128(model.wrapping_add(144) & !15)
    } else {
        g.read_u128(obj.wrapping_add(64) & !15)
    };
    g.write_u128(e.wrapping_add(16) & !15, pos);
    let size = g.read_u128(obj.wrapping_add(80) & !15);
    g.write_u128(e.wrapping_add(32) & !15, size);
    e
}

pub fn avoid_obj_man_entry_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = avoid_obj_man_entry(g, i[0] as u32, i[1] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classAVOID_OBJ_MAN::prepare()` at 0x328ba0.
///
/// Flips to the other queue and empties it, ready for this frame's entries.
pub fn avoid_obj_man_prepare(g: &mut dyn Guest, man: u32) {
    let q = g.read_i8(man.wrapping_add(QUEUE_INDEX)) ^ 1;
    g.write_u8(man.wrapping_add(QUEUE_INDEX), q as u8);
    let q = g.read_i8(man.wrapping_add(QUEUE_INDEX)) as i32;
    g.write_u16(
        man.wrapping_add((q as u32).wrapping_mul(2))
            .wrapping_add(COUNTS),
        0,
    );
}

pub fn avoid_obj_man_prepare_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    avoid_obj_man_prepare(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classAVOID_OBJ_MAN::init()` at 0x328bc0: empties both queues and selects
/// queue 0.
pub fn avoid_obj_man_init(g: &mut dyn Guest, man: u32) {
    g.write_u16(man.wrapping_add(COUNTS), 0);
    g.write_u16(man.wrapping_add(COUNTS + 2), 0);
    g.write_u8(man.wrapping_add(QUEUE_INDEX), 0);
}

pub fn avoid_obj_man_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    avoid_obj_man_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
