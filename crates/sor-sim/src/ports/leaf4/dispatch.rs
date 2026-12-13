//! Jump-table dispatchers of batch 4: each sets up nothing or a few routine
//! bytes, then ends in a tail jump (`jr`) through a function table or a
//! vtable. Generated from the retail instruction sequences by a one-off
//! script and verified like every other port: port-check isolates the jump
//! target and compares it like a call (target, then arguments).

use sor_ps2::Ps2F32;

use super::a32;
use crate::gen::GenPort;
use crate::guest::Guest;

/// A 32-bit register value as the EE holds it (sign-extended).
fn sx(v: u32) -> u64 {
    v as i32 as i64 as u64
}

/// Incoming argument register `n`; 0 where the caller set none.
fn arg(i: &[u64], n: usize) -> u64 {
    i.get(n).copied().unwrap_or(0)
}

/// Argument registers at the jump: a0-a3 as the dispatcher left them, the
/// rest (t0-t3, stack) passed through unchanged.
fn tail_args(i: &[u64], a: [u64; 4]) -> Vec<u64> {
    let mut v = a.to_vec();
    v.extend(i.iter().skip(4));
    v
}

/// `func_353d00` (0x353d00): state dispatch, a tail jump through a function table.
pub fn dispatch_353d00(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b15d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_353e20` (0x353e20): state dispatch, a tail jump through a function table.
pub fn dispatch_353e20(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x472d30);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_353e60` (0x353e60): state dispatch, a tail jump through a function table.
pub fn dispatch_353e60(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x472d30);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_353e80` (0x353e80): state dispatch, a tail jump through a function table.
pub fn dispatch_353e80(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x472d30);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_353ec0` (0x353ec0): state dispatch, a tail jump through a function table.
pub fn dispatch_353ec0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b15d8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_373090` (0x373090): state dispatch, a tail jump through a function table.
pub fn dispatch_373090(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x16)) as u32;
    let t2: u32 = t1.wrapping_sub(0x30);
    let t3: u32 = t2 & 0xffff;
    let t4: u32 = t3 << 2;
    let t5: u32 = t4.wrapping_add(0x473470);
    let t6: u32 = g.read_u32(t5);
    g.call(
        t6,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_374d80` (0x374d80): state dispatch, a tail jump through a function table.
pub fn dispatch_374d80(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x16)) as u32;
    let t2: u32 = t1.wrapping_sub(0x20);
    let t3: u32 = t2 & 0xffff;
    let t4: u32 = t3 << 2;
    let t5: u32 = t4.wrapping_add(0x4733a0);
    let t6: u32 = g.read_u32(t5);
    g.call(
        t6,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3801f0` (0x3801f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3801f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x473b30);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3817e0` (0x3817e0): state dispatch, a tail jump through a function table.
pub fn dispatch_3817e0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4739a0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_382bd0` (0x382bd0): state dispatch, a tail jump through a function table.
pub fn dispatch_382bd0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x473930);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383350` (0x383350): state dispatch, a tail jump through a function table.
pub fn dispatch_383350(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x474bc0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383390` (0x383390): state dispatch, a tail jump through a function table.
pub fn dispatch_383390(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x474bc0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3833b0` (0x3833b0): state dispatch, a tail jump through a function table.
pub fn dispatch_3833b0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x474bc0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3833f0` (0x3833f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3833f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b16b0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3834f0` (0x3834f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3834f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x474cb0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383530` (0x383530): state dispatch, a tail jump through a function table.
pub fn dispatch_383530(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x474cb0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383550` (0x383550): state dispatch, a tail jump through a function table.
pub fn dispatch_383550(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x474cb0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383590` (0x383590): state dispatch, a tail jump through a function table.
pub fn dispatch_383590(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b16b8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383840` (0x383840): state dispatch, a tail jump through a function table.
pub fn dispatch_383840(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475200);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383880` (0x383880): state dispatch, a tail jump through a function table.
pub fn dispatch_383880(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475200);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3838a0` (0x3838a0): state dispatch, a tail jump through a function table.
pub fn dispatch_3838a0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475200);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3838e0` (0x3838e0): state dispatch, a tail jump through a function table.
pub fn dispatch_3838e0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b16c0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383ce0` (0x383ce0): state dispatch, a tail jump through a function table.
pub fn dispatch_383ce0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475b40);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383d20` (0x383d20): state dispatch, a tail jump through a function table.
pub fn dispatch_383d20(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475b40);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383d40` (0x383d40): state dispatch, a tail jump through a function table.
pub fn dispatch_383d40(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475b40);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383d80` (0x383d80): state dispatch, a tail jump through a function table.
pub fn dispatch_383d80(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b16c8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383f10` (0x383f10): state dispatch, a tail jump through a function table.
pub fn dispatch_383f10(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475df0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383f50` (0x383f50): state dispatch, a tail jump through a function table.
pub fn dispatch_383f50(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475df0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383f70` (0x383f70): state dispatch, a tail jump through a function table.
pub fn dispatch_383f70(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x475df0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_383fb0` (0x383fb0): state dispatch, a tail jump through a function table.
pub fn dispatch_383fb0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b16d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_386d30` (0x386d30): state dispatch, a tail jump through a function table.
pub fn dispatch_386d30(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x478630);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_386d70` (0x386d70): state dispatch, a tail jump through a function table.
pub fn dispatch_386d70(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x478630);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_386d90` (0x386d90): state dispatch, a tail jump through a function table.
pub fn dispatch_386d90(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x478630);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_386dd0` (0x386dd0): state dispatch, a tail jump through a function table.
pub fn dispatch_386dd0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b16e0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38a8f0` (0x38a8f0): state dispatch, a tail jump through a function table.
pub fn dispatch_38a8f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47def0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38a910` (0x38a910): state dispatch, a tail jump through a function table.
pub fn dispatch_38a910(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47def0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38a950` (0x38a950): state dispatch, a tail jump through a function table.
pub fn dispatch_38a950(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1728);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38af90` (0x38af90): state dispatch, a tail jump through a function table.
pub fn dispatch_38af90(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47df00);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38afb0` (0x38afb0): state dispatch, a tail jump through a function table.
pub fn dispatch_38afb0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47df00);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38afe0` (0x38afe0): state dispatch, a tail jump through a function table.
pub fn dispatch_38afe0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1738);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38b390` (0x38b390): state dispatch, a tail jump through a function table.
pub fn dispatch_38b390(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e010);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38b3d0` (0x38b3d0): state dispatch, a tail jump through a function table.
pub fn dispatch_38b3d0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e010);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38b3f0` (0x38b3f0): state dispatch, a tail jump through a function table.
pub fn dispatch_38b3f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e010);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38b430` (0x38b430): state dispatch, a tail jump through a function table.
pub fn dispatch_38b430(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1740);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c360` (0x38c360): state dispatch, a tail jump through a function table.
pub fn dispatch_38c360(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e030);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c410` (0x38c410): state dispatch, a tail jump through a function table.
pub fn dispatch_38c410(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1748);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c5e0` (0x38c5e0): state dispatch, a tail jump through a function table.
pub fn dispatch_38c5e0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e270);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c620` (0x38c620): state dispatch, a tail jump through a function table.
pub fn dispatch_38c620(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e270);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c640` (0x38c640): state dispatch, a tail jump through a function table.
pub fn dispatch_38c640(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e270);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c680` (0x38c680): state dispatch, a tail jump through a function table.
pub fn dispatch_38c680(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1750);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c800` (0x38c800): state dispatch, a tail jump through a function table.
pub fn dispatch_38c800(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e3d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c840` (0x38c840): state dispatch, a tail jump through a function table.
pub fn dispatch_38c840(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e3d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c860` (0x38c860): state dispatch, a tail jump through a function table.
pub fn dispatch_38c860(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e3d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c8a0` (0x38c8a0): state dispatch, a tail jump through a function table.
pub fn dispatch_38c8a0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1760);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38c9c0` (0x38c9c0): state dispatch, a tail jump through a function table.
pub fn dispatch_38c9c0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e450);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38ca00` (0x38ca00): state dispatch, a tail jump through a function table.
pub fn dispatch_38ca00(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e450);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38ca20` (0x38ca20): state dispatch, a tail jump through a function table.
pub fn dispatch_38ca20(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e450);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38ca60` (0x38ca60): state dispatch, a tail jump through a function table.
pub fn dispatch_38ca60(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1770);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_38f940` (0x38f940): state dispatch, a tail jump through a function table.
pub fn dispatch_38f940(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e580);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_391260` (0x391260): state dispatch, a tail jump through a function table.
pub fn dispatch_391260(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e540);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_391790` (0x391790): state dispatch, a tail jump through a function table.
pub fn dispatch_391790(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e510);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `em30_move_elephant` (0x395230): state dispatch, a tail jump through a function table.
pub fn dispatch_395230(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_i8(a0.wrapping_add(0x730)) as i32 as u32;
    let t2: u32 = t1 | 0x1;
    g.write_u8(a0.wrapping_add(0x730), t2 as u8);
    let t3: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t4: u32 = t3 << 2;
    let t5: u32 = t4.wrapping_add(0x47e900);
    let t6: u32 = g.read_u32(t5);
    g.call(
        t6,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_395890` (0x395890): state dispatch, a tail jump through a function table.
pub fn dispatch_395890(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1798);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_396690` (0x396690): state dispatch, a tail jump through a function table.
pub fn dispatch_396690(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e8b0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3971e0` (0x3971e0): state dispatch, a tail jump through a function table.
pub fn dispatch_3971e0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x47e860);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_399da0` (0x399da0): state dispatch, a tail jump through a function table.
pub fn dispatch_399da0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x481a10);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_399de0` (0x399de0): state dispatch, a tail jump through a function table.
pub fn dispatch_399de0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x481a10);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_399e00` (0x399e00): state dispatch, a tail jump through a function table.
pub fn dispatch_399e00(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x481a10);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_399e40` (0x399e40): state dispatch, a tail jump through a function table.
pub fn dispatch_399e40(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b17a8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_39e220` (0x39e220): state dispatch, a tail jump through a function table.
pub fn dispatch_39e220(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x481fc0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_39e260` (0x39e260): state dispatch, a tail jump through a function table.
pub fn dispatch_39e260(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x481fc0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_39e280` (0x39e280): state dispatch, a tail jump through a function table.
pub fn dispatch_39e280(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x481fc0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_39e2c0` (0x39e2c0): state dispatch, a tail jump through a function table.
pub fn dispatch_39e2c0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b17e8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a0290` (0x3a0290): state dispatch, a tail jump through a function table.
pub fn dispatch_3a0290(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4820a0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a02d0` (0x3a02d0): state dispatch, a tail jump through a function table.
pub fn dispatch_3a02d0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4820a0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a02f0` (0x3a02f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3a02f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4820a0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a0330` (0x3a0330): state dispatch, a tail jump through a function table.
pub fn dispatch_3a0330(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b17f8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a1f20` (0x3a1f20): state dispatch, a tail jump through a function table.
pub fn dispatch_3a1f20(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4831c0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a1f60` (0x3a1f60): state dispatch, a tail jump through a function table.
pub fn dispatch_3a1f60(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4831c0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a1f80` (0x3a1f80): state dispatch, a tail jump through a function table.
pub fn dispatch_3a1f80(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4831c0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a1fc0` (0x3a1fc0): state dispatch, a tail jump through a function table.
pub fn dispatch_3a1fc0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1808);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a7190` (0x3a7190): state dispatch, a tail jump through a function table.
pub fn dispatch_3a7190(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4833d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3a9c20` (0x3a9c20): state dispatch, a tail jump through a function table.
pub fn dispatch_3a9c20(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x483370);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3aa7b0` (0x3aa7b0): state dispatch, a tail jump through a function table.
pub fn dispatch_3aa7b0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x483320);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3ab9f0` (0x3ab9f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3ab9f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484060);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3abb00` (0x3abb00): state dispatch, a tail jump through a function table.
pub fn dispatch_3abb00(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1820);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3ae110` (0x3ae110): state dispatch, a tail jump through a function table.
pub fn dispatch_3ae110(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484450);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3aeb20` (0x3aeb20): state dispatch, a tail jump through a function table.
pub fn dispatch_3aeb20(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484410);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3af2d0` (0x3af2d0): state dispatch, a tail jump through a function table.
pub fn dispatch_3af2d0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4843d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3b9b00` (0x3b9b00): state dispatch, a tail jump through a function table.
pub fn dispatch_3b9b00(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484a60);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3b9b40` (0x3b9b40): state dispatch, a tail jump through a function table.
pub fn dispatch_3b9b40(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484a60);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3b9b60` (0x3b9b60): state dispatch, a tail jump through a function table.
pub fn dispatch_3b9b60(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484a60);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3b9ba0` (0x3b9ba0): state dispatch, a tail jump through a function table.
pub fn dispatch_3b9ba0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1840);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3bcdd0` (0x3bcdd0): state dispatch, a tail jump through a function table.
pub fn dispatch_3bcdd0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x16)) as u32;
    let t2: u32 = t1.wrapping_sub(0x30);
    let t3: u32 = t2 & 0xffff;
    let t4: u32 = t3 << 2;
    let t5: u32 = t4.wrapping_add(0x484c60);
    let t6: u32 = g.read_u32(t5);
    g.call(
        t6,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3bd260` (0x3bd260): state dispatch, a tail jump through a function table.
pub fn dispatch_3bd260(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x16)) as u32;
    let t2: u32 = t1.wrapping_sub(0x20);
    let t3: u32 = t2 & 0xffff;
    let t4: u32 = t3 << 2;
    let t5: u32 = t4.wrapping_add(0x4b1860);
    let t6: u32 = g.read_u32(t5);
    g.call(
        t6,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3bed70` (0x3bed70): state dispatch, a tail jump through a function table.
pub fn dispatch_3bed70(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484cd0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c8e60` (0x3c8e60): state dispatch, a tail jump through a function table.
pub fn dispatch_3c8e60(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484e80);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c8ea0` (0x3c8ea0): state dispatch, a tail jump through a function table.
pub fn dispatch_3c8ea0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484e80);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c8ec0` (0x3c8ec0): state dispatch, a tail jump through a function table.
pub fn dispatch_3c8ec0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484e80);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c8f00` (0x3c8f00): state dispatch, a tail jump through a function table.
pub fn dispatch_3c8f00(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1888);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c9130` (0x3c9130): state dispatch, a tail jump through a function table.
pub fn dispatch_3c9130(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484f00);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c9170` (0x3c9170): state dispatch, a tail jump through a function table.
pub fn dispatch_3c9170(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484f00);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c9190` (0x3c9190): state dispatch, a tail jump through a function table.
pub fn dispatch_3c9190(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x484f00);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3c91d0` (0x3c91d0): state dispatch, a tail jump through a function table.
pub fn dispatch_3c91d0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1898);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `emf8_move__FP15classEMNPC_CORE` (0x3c9cd0): state dispatch, a tail jump through a function table.
pub fn dispatch_3c9cd0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = a0.wrapping_add(0x90);
    let t2: u32 = g.read_u32(a0.wrapping_add(0x218));
    let t3: u32 = g.read_u32(t2);
    let t4: u32 = g.read_u32(t3.wrapping_add(0x18));
    g.call(t4, &tail_args(i, [sx(t2), sx(t1), arg(i, 2), arg(i, 3)]), f)
}

/// `func_3d0e50` (0x3d0e50): state dispatch, a tail jump through a function table.
pub fn dispatch_3d0e50(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x738)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x485420);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d1a30` (0x3d1a30): state dispatch, a tail jump through a function table.
pub fn dispatch_3d1a30(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x485520);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d1a70` (0x3d1a70): state dispatch, a tail jump through a function table.
pub fn dispatch_3d1a70(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x485520);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d1a90` (0x3d1a90): state dispatch, a tail jump through a function table.
pub fn dispatch_3d1a90(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x485520);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d1ad0` (0x3d1ad0): state dispatch, a tail jump through a function table.
pub fn dispatch_3d1ad0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b18d8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d2060` (0x3d2060): state dispatch, a tail jump through a function table.
pub fn dispatch_3d2060(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b18f0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d20a0` (0x3d20a0): state dispatch, a tail jump through a function table.
pub fn dispatch_3d20a0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b18e8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d6990` (0x3d6990): state dispatch, a tail jump through a function table.
pub fn dispatch_3d6990(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x485790);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d8130` (0x3d8130): state dispatch, a tail jump through a function table.
pub fn dispatch_3d8130(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x485740);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3d8850` (0x3d8850): state dispatch, a tail jump through a function table.
pub fn dispatch_3d8850(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x739)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x485700);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3dfdb0` (0x3dfdb0): state dispatch, a tail jump through a function table.
pub fn dispatch_3dfdb0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488540);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3dfdf0` (0x3dfdf0): state dispatch, a tail jump through a function table.
pub fn dispatch_3dfdf0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488540);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3dfe10` (0x3dfe10): state dispatch, a tail jump through a function table.
pub fn dispatch_3dfe10(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488540);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3dfe50` (0x3dfe50): state dispatch, a tail jump through a function table.
pub fn dispatch_3dfe50(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1910);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e01a0` (0x3e01a0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e01a0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488550);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e01e0` (0x3e01e0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e01e0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488550);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e0200` (0x3e0200): state dispatch, a tail jump through a function table.
pub fn dispatch_3e0200(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488550);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e0240` (0x3e0240): state dispatch, a tail jump through a function table.
pub fn dispatch_3e0240(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1920);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e05f0` (0x3e05f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e05f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1938);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e0630` (0x3e0630): state dispatch, a tail jump through a function table.
pub fn dispatch_3e0630(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1930);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e4630` (0x3e4630): state dispatch, a tail jump through a function table.
pub fn dispatch_3e4630(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x18), 0);
    g.write_u8(a0.wrapping_add(0x15), 0x1);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488798);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e4670` (0x3e4670): state dispatch, a tail jump through a function table.
pub fn dispatch_3e4670(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488798);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e4690` (0x3e4690): state dispatch, a tail jump through a function table.
pub fn dispatch_3e4690(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488798);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e46d0` (0x3e46d0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e46d0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1988);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e4880` (0x3e4880): state dispatch, a tail jump through a function table.
pub fn dispatch_3e4880(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4887a8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e48a0` (0x3e48a0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e48a0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4887a8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e48e0` (0x3e48e0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e48e0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1998);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e7390` (0x3e7390): state dispatch, a tail jump through a function table.
pub fn dispatch_3e7390(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488a40);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e73b0` (0x3e73b0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e73b0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488a40);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e73f0` (0x3e73f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e73f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b19a8);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e88c0` (0x3e88c0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e88c0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x488a60);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e88f0` (0x3e88f0): state dispatch, a tail jump through a function table.
pub fn dispatch_3e88f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b19b0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e9430` (0x3e9430): state dispatch, a tail jump through a function table.
pub fn dispatch_3e9430(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4938d0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3e9460` (0x3e9460): state dispatch, a tail jump through a function table.
pub fn dispatch_3e9460(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1a50);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3ea930` (0x3ea930): state dispatch, a tail jump through a function table.
pub fn dispatch_3ea930(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4938e0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3ea950` (0x3ea950): state dispatch, a tail jump through a function table.
pub fn dispatch_3ea950(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4938e0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3ea990` (0x3ea990): state dispatch, a tail jump through a function table.
pub fn dispatch_3ea990(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1a58);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3f08a0` (0x3f08a0): state dispatch, a tail jump through a function table.
pub fn dispatch_3f08a0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x493fc0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3f0a30` (0x3f0a30): state dispatch, a tail jump through a function table.
pub fn dispatch_3f0a30(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x493fd0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3f0a50` (0x3f0a50): state dispatch, a tail jump through a function table.
pub fn dispatch_3f0a50(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    g.write_u8(a0.wrapping_add(0x14), 0x1);
    g.write_u8(a0.wrapping_add(0x15), 0);
    g.write_u8(a0.wrapping_add(0x16), 0);
    g.write_u8(a0.wrapping_add(0x17), 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x15)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x493fd0);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3f0a90` (0x3f0a90): state dispatch, a tail jump through a function table.
pub fn dispatch_3f0a90(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1a60);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3f7670` (0x3f7670): state dispatch, a tail jump through a function table.
pub fn dispatch_3f7670(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x494470);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_3fca10` (0x3fca10): state dispatch, a tail jump through a function table.
pub fn dispatch_3fca10(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x16)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1a78);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_4001f0` (0x4001f0): state dispatch, a tail jump through a function table.
pub fn dispatch_4001f0(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1b00);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

/// `func_400310` (0x400310): state dispatch, a tail jump through a function table.
pub fn dispatch_400310(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    let a0 = a32(i, 0);
    let t1: u32 = g.read_u8(a0.wrapping_add(0x14)) as u32;
    let t2: u32 = t1 << 2;
    let t3: u32 = t2.wrapping_add(0x4b1b08);
    let t4: u32 = g.read_u32(t3);
    g.call(
        t4,
        &tail_args(i, [sx(a0), arg(i, 1), arg(i, 2), arg(i, 3)]),
        f,
    )
}

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x353d00,
        name: "func_353d00",
        run: dispatch_353d00,
    },
    GenPort {
        addr: 0x353e20,
        name: "func_353e20",
        run: dispatch_353e20,
    },
    GenPort {
        addr: 0x353e60,
        name: "func_353e60",
        run: dispatch_353e60,
    },
    GenPort {
        addr: 0x353e80,
        name: "func_353e80",
        run: dispatch_353e80,
    },
    GenPort {
        addr: 0x353ec0,
        name: "func_353ec0",
        run: dispatch_353ec0,
    },
    GenPort {
        addr: 0x3801f0,
        name: "func_3801f0",
        run: dispatch_3801f0,
    },
    GenPort {
        addr: 0x3817e0,
        name: "func_3817e0",
        run: dispatch_3817e0,
    },
    GenPort {
        addr: 0x382bd0,
        name: "func_382bd0",
        run: dispatch_382bd0,
    },
    GenPort {
        addr: 0x383350,
        name: "func_383350",
        run: dispatch_383350,
    },
    GenPort {
        addr: 0x383390,
        name: "func_383390",
        run: dispatch_383390,
    },
    GenPort {
        addr: 0x3833b0,
        name: "func_3833b0",
        run: dispatch_3833b0,
    },
    GenPort {
        addr: 0x3833f0,
        name: "func_3833f0",
        run: dispatch_3833f0,
    },
    GenPort {
        addr: 0x3834f0,
        name: "func_3834f0",
        run: dispatch_3834f0,
    },
    GenPort {
        addr: 0x383530,
        name: "func_383530",
        run: dispatch_383530,
    },
    GenPort {
        addr: 0x383550,
        name: "func_383550",
        run: dispatch_383550,
    },
    GenPort {
        addr: 0x383590,
        name: "func_383590",
        run: dispatch_383590,
    },
    GenPort {
        addr: 0x383840,
        name: "func_383840",
        run: dispatch_383840,
    },
    GenPort {
        addr: 0x383880,
        name: "func_383880",
        run: dispatch_383880,
    },
    GenPort {
        addr: 0x3838a0,
        name: "func_3838a0",
        run: dispatch_3838a0,
    },
    GenPort {
        addr: 0x3838e0,
        name: "func_3838e0",
        run: dispatch_3838e0,
    },
    GenPort {
        addr: 0x383ce0,
        name: "func_383ce0",
        run: dispatch_383ce0,
    },
    GenPort {
        addr: 0x383d20,
        name: "func_383d20",
        run: dispatch_383d20,
    },
    GenPort {
        addr: 0x383d40,
        name: "func_383d40",
        run: dispatch_383d40,
    },
    GenPort {
        addr: 0x383d80,
        name: "func_383d80",
        run: dispatch_383d80,
    },
    GenPort {
        addr: 0x383f10,
        name: "func_383f10",
        run: dispatch_383f10,
    },
    GenPort {
        addr: 0x383f50,
        name: "func_383f50",
        run: dispatch_383f50,
    },
    GenPort {
        addr: 0x383f70,
        name: "func_383f70",
        run: dispatch_383f70,
    },
    GenPort {
        addr: 0x383fb0,
        name: "func_383fb0",
        run: dispatch_383fb0,
    },
    GenPort {
        addr: 0x386d30,
        name: "func_386d30",
        run: dispatch_386d30,
    },
    GenPort {
        addr: 0x386d70,
        name: "func_386d70",
        run: dispatch_386d70,
    },
    GenPort {
        addr: 0x386d90,
        name: "func_386d90",
        run: dispatch_386d90,
    },
    GenPort {
        addr: 0x38a8f0,
        name: "func_38a8f0",
        run: dispatch_38a8f0,
    },
    GenPort {
        addr: 0x38a910,
        name: "func_38a910",
        run: dispatch_38a910,
    },
    GenPort {
        addr: 0x38af90,
        name: "func_38af90",
        run: dispatch_38af90,
    },
    GenPort {
        addr: 0x38afb0,
        name: "func_38afb0",
        run: dispatch_38afb0,
    },
    GenPort {
        addr: 0x38b390,
        name: "func_38b390",
        run: dispatch_38b390,
    },
    GenPort {
        addr: 0x38b3d0,
        name: "func_38b3d0",
        run: dispatch_38b3d0,
    },
    GenPort {
        addr: 0x38b3f0,
        name: "func_38b3f0",
        run: dispatch_38b3f0,
    },
    GenPort {
        addr: 0x38c360,
        name: "func_38c360",
        run: dispatch_38c360,
    },
    GenPort {
        addr: 0x38c5e0,
        name: "func_38c5e0",
        run: dispatch_38c5e0,
    },
    GenPort {
        addr: 0x38c620,
        name: "func_38c620",
        run: dispatch_38c620,
    },
    GenPort {
        addr: 0x38c640,
        name: "func_38c640",
        run: dispatch_38c640,
    },
    GenPort {
        addr: 0x38c680,
        name: "func_38c680",
        run: dispatch_38c680,
    },
    GenPort {
        addr: 0x38c800,
        name: "func_38c800",
        run: dispatch_38c800,
    },
    GenPort {
        addr: 0x38c840,
        name: "func_38c840",
        run: dispatch_38c840,
    },
    GenPort {
        addr: 0x38c860,
        name: "func_38c860",
        run: dispatch_38c860,
    },
    GenPort {
        addr: 0x38c8a0,
        name: "func_38c8a0",
        run: dispatch_38c8a0,
    },
    GenPort {
        addr: 0x38c9c0,
        name: "func_38c9c0",
        run: dispatch_38c9c0,
    },
    GenPort {
        addr: 0x38ca00,
        name: "func_38ca00",
        run: dispatch_38ca00,
    },
    GenPort {
        addr: 0x38ca20,
        name: "func_38ca20",
        run: dispatch_38ca20,
    },
    GenPort {
        addr: 0x38f940,
        name: "func_38f940",
        run: dispatch_38f940,
    },
    GenPort {
        addr: 0x391260,
        name: "func_391260",
        run: dispatch_391260,
    },
    GenPort {
        addr: 0x391790,
        name: "func_391790",
        run: dispatch_391790,
    },
    GenPort {
        addr: 0x395230,
        name: "em30_move_elephant",
        run: dispatch_395230,
    },
    GenPort {
        addr: 0x395890,
        name: "func_395890",
        run: dispatch_395890,
    },
    GenPort {
        addr: 0x396690,
        name: "func_396690",
        run: dispatch_396690,
    },
    GenPort {
        addr: 0x3971e0,
        name: "func_3971e0",
        run: dispatch_3971e0,
    },
    GenPort {
        addr: 0x399da0,
        name: "func_399da0",
        run: dispatch_399da0,
    },
    GenPort {
        addr: 0x399de0,
        name: "func_399de0",
        run: dispatch_399de0,
    },
    GenPort {
        addr: 0x399e00,
        name: "func_399e00",
        run: dispatch_399e00,
    },
    GenPort {
        addr: 0x39e220,
        name: "func_39e220",
        run: dispatch_39e220,
    },
    GenPort {
        addr: 0x39e260,
        name: "func_39e260",
        run: dispatch_39e260,
    },
    GenPort {
        addr: 0x39e280,
        name: "func_39e280",
        run: dispatch_39e280,
    },
    GenPort {
        addr: 0x39e2c0,
        name: "func_39e2c0",
        run: dispatch_39e2c0,
    },
    GenPort {
        addr: 0x3a0290,
        name: "func_3a0290",
        run: dispatch_3a0290,
    },
    GenPort {
        addr: 0x3a02d0,
        name: "func_3a02d0",
        run: dispatch_3a02d0,
    },
    GenPort {
        addr: 0x3a02f0,
        name: "func_3a02f0",
        run: dispatch_3a02f0,
    },
    GenPort {
        addr: 0x3a1f20,
        name: "func_3a1f20",
        run: dispatch_3a1f20,
    },
    GenPort {
        addr: 0x3a1f60,
        name: "func_3a1f60",
        run: dispatch_3a1f60,
    },
    GenPort {
        addr: 0x3a1f80,
        name: "func_3a1f80",
        run: dispatch_3a1f80,
    },
    GenPort {
        addr: 0x3a7190,
        name: "func_3a7190",
        run: dispatch_3a7190,
    },
    GenPort {
        addr: 0x3a9c20,
        name: "func_3a9c20",
        run: dispatch_3a9c20,
    },
    GenPort {
        addr: 0x3aa7b0,
        name: "func_3aa7b0",
        run: dispatch_3aa7b0,
    },
    GenPort {
        addr: 0x3ab9f0,
        name: "func_3ab9f0",
        run: dispatch_3ab9f0,
    },
    GenPort {
        addr: 0x3ae110,
        name: "func_3ae110",
        run: dispatch_3ae110,
    },
    GenPort {
        addr: 0x3aeb20,
        name: "func_3aeb20",
        run: dispatch_3aeb20,
    },
    GenPort {
        addr: 0x3af2d0,
        name: "func_3af2d0",
        run: dispatch_3af2d0,
    },
    GenPort {
        addr: 0x3b9b00,
        name: "func_3b9b00",
        run: dispatch_3b9b00,
    },
    GenPort {
        addr: 0x3b9b40,
        name: "func_3b9b40",
        run: dispatch_3b9b40,
    },
    GenPort {
        addr: 0x3b9b60,
        name: "func_3b9b60",
        run: dispatch_3b9b60,
    },
    GenPort {
        addr: 0x3c8e60,
        name: "func_3c8e60",
        run: dispatch_3c8e60,
    },
    GenPort {
        addr: 0x3c8ea0,
        name: "func_3c8ea0",
        run: dispatch_3c8ea0,
    },
    GenPort {
        addr: 0x3c8ec0,
        name: "func_3c8ec0",
        run: dispatch_3c8ec0,
    },
    GenPort {
        addr: 0x3c9130,
        name: "func_3c9130",
        run: dispatch_3c9130,
    },
    GenPort {
        addr: 0x3c9170,
        name: "func_3c9170",
        run: dispatch_3c9170,
    },
    GenPort {
        addr: 0x3c9190,
        name: "func_3c9190",
        run: dispatch_3c9190,
    },
    GenPort {
        addr: 0x3d0e50,
        name: "func_3d0e50",
        run: dispatch_3d0e50,
    },
    GenPort {
        addr: 0x3d1a30,
        name: "func_3d1a30",
        run: dispatch_3d1a30,
    },
    GenPort {
        addr: 0x3d1a70,
        name: "func_3d1a70",
        run: dispatch_3d1a70,
    },
    GenPort {
        addr: 0x3d1a90,
        name: "func_3d1a90",
        run: dispatch_3d1a90,
    },
    GenPort {
        addr: 0x3d1ad0,
        name: "func_3d1ad0",
        run: dispatch_3d1ad0,
    },
    GenPort {
        addr: 0x3d6990,
        name: "func_3d6990",
        run: dispatch_3d6990,
    },
    GenPort {
        addr: 0x3d8130,
        name: "func_3d8130",
        run: dispatch_3d8130,
    },
    GenPort {
        addr: 0x3d8850,
        name: "func_3d8850",
        run: dispatch_3d8850,
    },
    GenPort {
        addr: 0x3dfdb0,
        name: "func_3dfdb0",
        run: dispatch_3dfdb0,
    },
    GenPort {
        addr: 0x3dfdf0,
        name: "func_3dfdf0",
        run: dispatch_3dfdf0,
    },
    GenPort {
        addr: 0x3dfe10,
        name: "func_3dfe10",
        run: dispatch_3dfe10,
    },
    GenPort {
        addr: 0x3e01a0,
        name: "func_3e01a0",
        run: dispatch_3e01a0,
    },
    GenPort {
        addr: 0x3e01e0,
        name: "func_3e01e0",
        run: dispatch_3e01e0,
    },
    GenPort {
        addr: 0x3e0200,
        name: "func_3e0200",
        run: dispatch_3e0200,
    },
    GenPort {
        addr: 0x3e4630,
        name: "func_3e4630",
        run: dispatch_3e4630,
    },
    GenPort {
        addr: 0x3e4670,
        name: "func_3e4670",
        run: dispatch_3e4670,
    },
    GenPort {
        addr: 0x3e4690,
        name: "func_3e4690",
        run: dispatch_3e4690,
    },
    GenPort {
        addr: 0x3e4880,
        name: "func_3e4880",
        run: dispatch_3e4880,
    },
    GenPort {
        addr: 0x3e48a0,
        name: "func_3e48a0",
        run: dispatch_3e48a0,
    },
    GenPort {
        addr: 0x3e7390,
        name: "func_3e7390",
        run: dispatch_3e7390,
    },
    GenPort {
        addr: 0x3e73b0,
        name: "func_3e73b0",
        run: dispatch_3e73b0,
    },
    GenPort {
        addr: 0x3e88c0,
        name: "func_3e88c0",
        run: dispatch_3e88c0,
    },
    GenPort {
        addr: 0x3ea930,
        name: "func_3ea930",
        run: dispatch_3ea930,
    },
    GenPort {
        addr: 0x3ea950,
        name: "func_3ea950",
        run: dispatch_3ea950,
    },
    GenPort {
        addr: 0x3f0a50,
        name: "func_3f0a50",
        run: dispatch_3f0a50,
    },
];

/// Ported from the retail code but not verified: an out-of-range state byte
/// from random test data sends the original into the middle of another
/// function (or a vtable call follows a random pointer), which cannot be
/// compared. Not registered, so they do not count as ported.
pub const PENDING: &[GenPort] = &[
    GenPort {
        addr: 0x373090,
        name: "func_373090",
        run: dispatch_373090,
    },
    GenPort {
        addr: 0x374d80,
        name: "func_374d80",
        run: dispatch_374d80,
    },
    GenPort {
        addr: 0x386dd0,
        name: "func_386dd0",
        run: dispatch_386dd0,
    },
    GenPort {
        addr: 0x38a950,
        name: "func_38a950",
        run: dispatch_38a950,
    },
    GenPort {
        addr: 0x38afe0,
        name: "func_38afe0",
        run: dispatch_38afe0,
    },
    GenPort {
        addr: 0x38b430,
        name: "func_38b430",
        run: dispatch_38b430,
    },
    GenPort {
        addr: 0x38c410,
        name: "func_38c410",
        run: dispatch_38c410,
    },
    GenPort {
        addr: 0x38ca60,
        name: "func_38ca60",
        run: dispatch_38ca60,
    },
    GenPort {
        addr: 0x399e40,
        name: "func_399e40",
        run: dispatch_399e40,
    },
    GenPort {
        addr: 0x3a0330,
        name: "func_3a0330",
        run: dispatch_3a0330,
    },
    GenPort {
        addr: 0x3a1fc0,
        name: "func_3a1fc0",
        run: dispatch_3a1fc0,
    },
    GenPort {
        addr: 0x3abb00,
        name: "func_3abb00",
        run: dispatch_3abb00,
    },
    GenPort {
        addr: 0x3b9ba0,
        name: "func_3b9ba0",
        run: dispatch_3b9ba0,
    },
    GenPort {
        addr: 0x3bcdd0,
        name: "func_3bcdd0",
        run: dispatch_3bcdd0,
    },
    GenPort {
        addr: 0x3bd260,
        name: "func_3bd260",
        run: dispatch_3bd260,
    },
    GenPort {
        addr: 0x3bed70,
        name: "func_3bed70",
        run: dispatch_3bed70,
    },
    GenPort {
        addr: 0x3c8f00,
        name: "func_3c8f00",
        run: dispatch_3c8f00,
    },
    GenPort {
        addr: 0x3c91d0,
        name: "func_3c91d0",
        run: dispatch_3c91d0,
    },
    GenPort {
        addr: 0x3c9cd0,
        name: "emf8_move__FP15classEMNPC_CORE",
        run: dispatch_3c9cd0,
    },
    GenPort {
        addr: 0x3d2060,
        name: "func_3d2060",
        run: dispatch_3d2060,
    },
    GenPort {
        addr: 0x3d20a0,
        name: "func_3d20a0",
        run: dispatch_3d20a0,
    },
    GenPort {
        addr: 0x3dfe50,
        name: "func_3dfe50",
        run: dispatch_3dfe50,
    },
    GenPort {
        addr: 0x3e0240,
        name: "func_3e0240",
        run: dispatch_3e0240,
    },
    GenPort {
        addr: 0x3e05f0,
        name: "func_3e05f0",
        run: dispatch_3e05f0,
    },
    GenPort {
        addr: 0x3e0630,
        name: "func_3e0630",
        run: dispatch_3e0630,
    },
    GenPort {
        addr: 0x3e46d0,
        name: "func_3e46d0",
        run: dispatch_3e46d0,
    },
    GenPort {
        addr: 0x3e48e0,
        name: "func_3e48e0",
        run: dispatch_3e48e0,
    },
    GenPort {
        addr: 0x3e73f0,
        name: "func_3e73f0",
        run: dispatch_3e73f0,
    },
    GenPort {
        addr: 0x3e88f0,
        name: "func_3e88f0",
        run: dispatch_3e88f0,
    },
    GenPort {
        addr: 0x3e9430,
        name: "func_3e9430",
        run: dispatch_3e9430,
    },
    GenPort {
        addr: 0x3e9460,
        name: "func_3e9460",
        run: dispatch_3e9460,
    },
    GenPort {
        addr: 0x3ea990,
        name: "func_3ea990",
        run: dispatch_3ea990,
    },
    GenPort {
        addr: 0x3f08a0,
        name: "func_3f08a0",
        run: dispatch_3f08a0,
    },
    GenPort {
        addr: 0x3f0a30,
        name: "func_3f0a30",
        run: dispatch_3f0a30,
    },
    GenPort {
        addr: 0x3f0a90,
        name: "func_3f0a90",
        run: dispatch_3f0a90,
    },
    GenPort {
        addr: 0x3f7670,
        name: "func_3f7670",
        run: dispatch_3f7670,
    },
    GenPort {
        addr: 0x3fca10,
        name: "func_3fca10",
        run: dispatch_3fca10,
    },
    GenPort {
        addr: 0x4001f0,
        name: "func_4001f0",
        run: dispatch_4001f0,
    },
    GenPort {
        addr: 0x400310,
        name: "func_400310",
        run: dispatch_400310,
    },
];
