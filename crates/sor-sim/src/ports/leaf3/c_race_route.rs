//! `c_race_route`: chariot race route (`classRACE_ROUTE`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classRACE_ROUTE::node_num_get()` at 0x2b1340.
///
/// Returns the number of route nodes (`mNode_num`, +0x0).
pub fn race_route_node_num_get(g: &mut dyn Guest, route: u32) -> i32 {
    g.read_i32(route)
}

pub fn race_route_node_num_get_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = race_route_node_num_get(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classRACE_ROUTE::init()` at 0x2b16f0.
///
/// Empties the route: node count and node array pointer to 0.
pub fn race_route_init(g: &mut dyn Guest, route: u32) {
    g.write_u32(route, 0);
    g.write_u32(route.wrapping_add(4), 0);
}

pub fn race_route_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    race_route_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `lq`: quadword load; the EE ignores the low 4 address bits.
fn lq(g: &mut dyn Guest, addr: u32) -> u128 {
    g.read_u128(addr & !15)
}

/// The raw bits of float lane `lane` (0..4) of a quadword.
fn lane(q: u128, lane: u32) -> u32 {
    (q >> (lane * 32)) as u32
}

/// `border_rect_calc(RACE_ROUTE_NODE*, RACE_ROUTE_NODE*)` at 0x2b1350.
///
/// Computes the XZ bounding rectangle of the four border points (left and
/// right edge, +0x30 and +0x40) of node `a` and the next node `b`, storing
/// min x, min z, max x, max z at `a` +0x50..+0x5c. The points are copied
/// first, then the rectangle starts at (FLT_MAX, FLT_MAX, -FLT_MAX,
/// -FLT_MAX) and grows point by point.
pub fn race_route_border_rect_calc(g: &mut dyn Guest, a: u32, b: u32) {
    let pts = [
        lq(g, a.wrapping_add(48)),
        lq(g, a.wrapping_add(64)),
        lq(g, b.wrapping_add(48)),
        lq(g, b.wrapping_add(64)),
    ];
    let (min_x, min_z) = (a.wrapping_add(80), a.wrapping_add(84));
    let (max_x, max_z) = (a.wrapping_add(88), a.wrapping_add(92));
    g.write_u32(min_x, 0x7f7f_ffff);
    g.write_u32(min_z, 0x7f7f_ffff);
    g.write_u32(max_x, 0xff7f_ffff);
    g.write_u32(max_z, 0xff7f_ffff);
    // `swc1` stores the loaded register bits unchanged (denormals too), so
    // the winners are stored as raw bits and only compared as floats.
    for p in pts {
        let (xb, zb) = (lane(p, 0), lane(p, 2));
        let (x, z) = (Ps2F32::from_bits(xb), Ps2F32::from_bits(zb));
        if !g.read_f32(min_x).ps2_le(x) {
            g.write_u32(min_x, xb);
        }
        if g.read_f32(max_x).ps2_lt(x) {
            g.write_u32(max_x, xb);
        }
        if !g.read_f32(min_z).ps2_le(z) {
            g.write_u32(min_z, zb);
        }
        if g.read_f32(max_z).ps2_lt(z) {
            g.write_u32(max_z, zb);
        }
    }
}

pub fn race_route_border_rect_calc_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    race_route_border_rect_calc(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}
