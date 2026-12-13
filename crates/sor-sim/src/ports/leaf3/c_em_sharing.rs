//! `c_em_sharing`: per-enemy shared AI state (route search and sight
//! search requests handed to the shared enemy manager).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// The player's current area number (u16 at 0x4be2e8), used when a route
/// request passes area -1 ("where the player is").
const CURRENT_AREA: u32 = 0x004b_e2e8;

/// `sceVu0CopyVector` as `lq`/`sq`: both addresses drop their low 4 bits.
fn copy_qword(g: &mut dyn Guest, dst: u32, src: u32) {
    let v = g.read_u128(src & !0xf);
    g.write_u128(dst & !0xf, v);
}

/// Resolves area -1 to the current area.
fn area_or_current(g: &mut dyn Guest, area: i64) -> u32 {
    if area == -1 {
        u32::from(g.read_u16(CURRENT_AREA))
    } else {
        area as u32
    }
}

/// `classEM_SHARING::sight_search_check_bit_set()` at 0x32f0e0.
///
/// Sets bit 0 of the sight-search check mask (+0x72).
pub fn em_sharing_sight_search_check_bit_set(g: &mut dyn Guest, this: u32) {
    let v = g.read_u8(this.wrapping_add(0x72));
    g.write_u8(this.wrapping_add(0x72), v | 1);
}

pub fn em_sharing_sight_search_check_bit_set_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    em_sharing_sight_search_check_bit_set(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classEM_SHARING::sight_search_end()` at 0x32f0f0.
///
/// Ends a sight search: returns the target it found (+0x74), then clears the
/// target and the result byte (+0x78).
pub fn em_sharing_sight_search_end(g: &mut dyn Guest, this: u32) -> u32 {
    let target = g.read_u32(this.wrapping_add(0x74));
    g.write_u8(this.wrapping_add(0x78), 0);
    g.write_u32(this.wrapping_add(0x74), 0);
    target
}

pub fn em_sharing_sight_search_end_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = em_sharing_sight_search_end(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classEM_SHARING::sight_search(float*, float, short, short, int)` at
/// 0x32f100.
///
/// Queues a sight search from eye position `null_pos` (copied to +0x80):
/// view range `sight_rad` (+0x90), horizontal/vertical view angles
/// (+0x7e/+0x7c), direction (+0x94), and raises the request flag (+0x70).
pub fn em_sharing_sight_search(
    g: &mut dyn Guest,
    this: u32,
    null_pos: u32,
    sight_rad: Ps2F32,
    sight_ang: i16,
    sight_ang_x: i16,
    sight_dir: i32,
) {
    copy_qword(g, this.wrapping_add(0x80), null_pos);
    g.write_f32(this.wrapping_add(0x90), sight_rad);
    g.write_u16(this.wrapping_add(0x7c), sight_ang_x as u16);
    g.write_u16(this.wrapping_add(0x7e), sight_ang as u16);
    g.write_u16(this.wrapping_add(0x94), sight_dir as u16);
    g.write_u8(this.wrapping_add(0x70), 1);
}

pub fn em_sharing_sight_search_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    em_sharing_sight_search(
        g,
        i[0] as u32,
        i[1] as u32,
        f[0],
        i[2] as i16,
        i[3] as i16,
        i[4] as i32,
    );
    (0, Ps2F32::ZERO)
}

/// `classEM_SHARING::sight_search_entry(float*, classOBJ_MODEL*, float,
/// short, short, int)` at 0x32f130.
///
/// Like [`em_sharing_sight_search`] but aimed at one target model (+0x74),
/// with search mode 5 (+0x73).
#[allow(clippy::too_many_arguments)] // matches the original signature
pub fn em_sharing_sight_search_entry(
    g: &mut dyn Guest,
    this: u32,
    null_pos: u32,
    target: u32,
    sight_rad: Ps2F32,
    sight_ang: i16,
    sight_ang_x: i16,
    sight_dir: i32,
) {
    copy_qword(g, this.wrapping_add(0x80), null_pos);
    g.write_u32(this.wrapping_add(0x74), target);
    g.write_f32(this.wrapping_add(0x90), sight_rad);
    g.write_u16(this.wrapping_add(0x7c), sight_ang_x as u16);
    g.write_u16(this.wrapping_add(0x7e), sight_ang as u16);
    g.write_u16(this.wrapping_add(0x94), sight_dir as u16);
    g.write_u8(this.wrapping_add(0x70), 1);
    g.write_u8(this.wrapping_add(0x73), 5);
}

pub fn em_sharing_sight_search_entry_run(
    g: &mut dyn Guest,
    i: &[u64],
    f: &[Ps2F32],
) -> (u64, Ps2F32) {
    em_sharing_sight_search_entry(
        g,
        i[0] as u32,
        i[1] as u32,
        i[2] as u32,
        f[0],
        i[3] as i16,
        i[4] as i16,
        i[5] as i32,
    );
    (0, Ps2F32::ZERO)
}

/// `classEM_SHARING::route_search(float*, int, float*, int, float*)` at
/// 0x32f170.
///
/// Polls/updates a route search: hands back the next waypoint (+0x30) in
/// `pos_out`, stores the start area/position (+0x40/+0x10, area -1 = current
/// area) and goal area/position (+0x44/+0x20), marks the request (+0x0 = 1)
/// and returns the route state: the result byte (+0x3) while the search is
/// running or done (state +0x2 of 1 or 2), -3 when idle (0), -4 otherwise.
pub fn em_sharing_route_search(
    g: &mut dyn Guest,
    this: u32,
    pos_out: u32,
    area_now: i64,
    pos_now: u32,
    area_dst: i64,
    pos_dst: u32,
) -> i32 {
    copy_qword(g, pos_out, this.wrapping_add(0x30));
    let now = area_or_current(g, area_now);
    g.write_u32(this.wrapping_add(0x40), now);
    copy_qword(g, this.wrapping_add(0x10), pos_now);
    let dst = area_or_current(g, area_dst);
    g.write_u32(this.wrapping_add(0x44), dst);
    copy_qword(g, this.wrapping_add(0x20), pos_dst);
    g.write_u8(this, 1);
    match g.read_i8(this.wrapping_add(2)) {
        1 | 2 => i32::from(g.read_i8(this.wrapping_add(3))),
        0 => -3,
        _ => -4,
    }
}

pub fn em_sharing_route_search_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em_sharing_route_search(
        g,
        i[0] as u32,
        i[1] as u32,
        i[2] as i64,
        i[3] as u32,
        i[4] as i64,
        i[5] as u32,
    );
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classEM_SHARING::route_search_continue(int, float*, int, float*)` at
/// 0x32f220.
///
/// Re-targets a running route search: new start/goal (area -1 = current
/// area), request byte 3, saves the old result (+0x3) to +0x4b, sets state 2
/// and result 1, and makes the goal the next waypoint (+0x30).
pub fn em_sharing_route_search_continue(
    g: &mut dyn Guest,
    this: u32,
    area_now: i64,
    pos_now: u32,
    area_dst: i64,
    pos_dst: u32,
) {
    let now = area_or_current(g, area_now);
    g.write_u32(this.wrapping_add(0x40), now);
    copy_qword(g, this.wrapping_add(0x10), pos_now);
    let dst = area_or_current(g, area_dst);
    g.write_u32(this.wrapping_add(0x44), dst);
    copy_qword(g, this.wrapping_add(0x20), pos_dst);
    g.write_u8(this, 3);
    let old = g.read_u8(this.wrapping_add(3));
    g.write_u8(this.wrapping_add(0x4b), old);
    g.write_u8(this.wrapping_add(2), 2);
    g.write_u8(this.wrapping_add(3), 1);
    copy_qword(g, this.wrapping_add(0x30), pos_dst);
}

pub fn em_sharing_route_search_continue_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    em_sharing_route_search_continue(
        g,
        i[0] as u32,
        i[1] as i64,
        i[2] as u32,
        i[3] as i64,
        i[4] as u32,
    );
    (0, Ps2F32::ZERO)
}

/// `classEM_SHARING::route_search_start(int, float*, int, float*)` at
/// 0x32f290.
///
/// Starts a route search: start/goal as in [`em_sharing_route_search`],
/// request byte 1, +0x4b = 2 when start and goal areas (as passed) are the
/// same area else 1, state 2, result 1, goal as next waypoint. Returns the
/// result byte (1).
pub fn em_sharing_route_search_start(
    g: &mut dyn Guest,
    this: u32,
    area_now: i64,
    pos_now: u32,
    area_dst: i64,
    pos_dst: u32,
) -> i32 {
    let now = area_or_current(g, area_now);
    g.write_u32(this.wrapping_add(0x40), now);
    copy_qword(g, this.wrapping_add(0x10), pos_now);
    let dst = area_or_current(g, area_dst);
    g.write_u32(this.wrapping_add(0x44), dst);
    copy_qword(g, this.wrapping_add(0x20), pos_dst);
    g.write_u8(this, 1);
    let same = if area_now == area_dst { 2 } else { 1 };
    g.write_u8(this.wrapping_add(0x4b), same);
    g.write_u8(this.wrapping_add(2), 2);
    g.write_u8(this.wrapping_add(3), 1);
    copy_qword(g, this.wrapping_add(0x30), pos_dst);
    i32::from(g.read_i8(this.wrapping_add(3)))
}

pub fn em_sharing_route_search_start_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = em_sharing_route_search_start(
        g,
        i[0] as u32,
        i[1] as i64,
        i[2] as u32,
        i[3] as i64,
        i[4] as u32,
    );
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classEM_SHARING::init(classOBJ_MODEL*)` at 0x32f330.
///
/// Binds the sharing block to its owner model (+0x9c) and clears the list
/// link, route/sight request flags, sight parts id, check mask and target.
pub fn em_sharing_init(g: &mut dyn Guest, this: u32, parent: u32) {
    g.write_u32(this.wrapping_add(0x9c), parent);
    g.write_u32(this.wrapping_add(0x98), 0);
    g.write_u8(this, 0);
    g.write_u8(this.wrapping_add(4), 0);
    g.write_u8(this.wrapping_add(0x70), 0);
    g.write_u8(this.wrapping_add(0x71), 0);
    g.write_u8(this.wrapping_add(0x72), 0);
    g.write_u32(this.wrapping_add(0x74), 0);
}

pub fn em_sharing_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em_sharing_init(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}
