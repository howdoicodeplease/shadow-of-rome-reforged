//! `pl03`: player type 03 (`classPLAYER`) checks and init.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `pl03_check_guard_reaction(classPLAYER*)` at 0x2aee80.
///
/// This player type never reacts to guards: returns 0.
pub fn pl03_check_guard_reaction(_g: &mut dyn Guest, _pl: u32) -> u32 {
    0
}

pub fn pl03_check_guard_reaction_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = pl03_check_guard_reaction(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `pl03_check_demo_lose(classPLAYER*)` at 0x2af7a0.
///
/// No "lose" demo for this player type: returns 0.
pub fn pl03_check_demo_lose(_g: &mut dyn Guest, _pl: u32) -> u32 {
    0
}

pub fn pl03_check_demo_lose_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = pl03_check_demo_lose(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `pl03_check_demo_win(classPLAYER*)` at 0x2af7b0.
///
/// No "win" demo for this player type: returns 0.
pub fn pl03_check_demo_win(_g: &mut dyn Guest, _pl: u32) -> u32 {
    0
}

pub fn pl03_check_demo_win_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = pl03_check_demo_win(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `pl03_check_demo_start(classPLAYER*)` at 0x2af7c0.
///
/// Follows parent (+0x38c) -> +0x3a4 -> [0] -> +0x3a4 and tests the "demo
/// start" byte at +0x42. When set, rewrites the routine word at +0x14 with
/// just `mRno0` (clearing `mRno1..3`) and returns 1; otherwise returns 0.
pub fn pl03_check_demo_start(g: &mut dyn Guest, pl: u32) -> u32 {
    let parent = g.read_u32(pl.wrapping_add(908));
    let a = g.read_u32(parent.wrapping_add(932));
    let b = g.read_u32(a);
    let c = g.read_u32(b.wrapping_add(932));
    if g.read_u8(c.wrapping_add(66)) == 0 {
        return 0;
    }
    let rno0 = g.read_u8(pl.wrapping_add(20));
    g.write_u32(pl.wrapping_add(20), rno0 as u32);
    1
}

pub fn pl03_check_demo_start_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = pl03_check_demo_start(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// Guest address of the per-pad player status table (0x88-byte entries,
/// indexed by pad number): life at +0x0, max life +0x2, vital +0x4, max
/// vital +0x6.
pub const PAD_STATUS_TBL: u32 = 0x004b_e348;

/// `Pl03_init(classPLAYER*)` at 0x2aff00.
///
/// Initialises player type 03: life/vital and their maxima from the pad's
/// status entry, height 185.0, weight 80, stun points max 1000 with
/// decrement -1, vital decrement 0, attribute 0x1001 (64-bit store) and
/// object-adjust flag -1.
pub fn pl03_init(g: &mut dyn Guest, pl: u32) {
    let entry = |g: &mut dyn Guest| {
        let pad = g.read_u8(pl.wrapping_add(1730)) as u32;
        PAD_STATUS_TBL.wrapping_add(pad * 136)
    };
    let e = entry(g);
    let v = g.read_u16(e.wrapping_add(2));
    g.write_u16(pl.wrapping_add(896), v); // mLife_max
    let e = entry(g);
    let v = g.read_u16(e);
    g.write_u16(pl.wrapping_add(898), v); // mLife
    let e = entry(g);
    let v = g.read_u16(e.wrapping_add(6));
    g.write_u16(pl.wrapping_add(900), v); // mVital_max
    let e = entry(g);
    let v = g.read_u16(e.wrapping_add(4));
    g.write_u16(pl.wrapping_add(904), v); // mVital
    g.write_u32(pl.wrapping_add(768), 0x4339_0000); // mHeight = 185.0
    g.write_u16(pl.wrapping_add(772), 80); // mWeight
    g.write_u16(pl.wrapping_add(1508), 1000); // mStun_point_max
    g.write_u16(pl.wrapping_add(1512), 0xffff); // mStun_point_dec = -1
    g.write_u16(pl.wrapping_add(902), 0); // mVital_dec
    g.write_u64(pl.wrapping_add(1096), 4097); // mAttribute
    g.write_u32(pl.wrapping_add(1216), 0xffff_ffff); // mObj_adj_flag = -1
}

pub fn pl03_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    pl03_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
