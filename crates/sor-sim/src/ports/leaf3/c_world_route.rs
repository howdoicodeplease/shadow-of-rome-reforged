//! `c_world_route`: world-map route search (`classWORLD_ROUTE`): resets the
//! search-node work and builds the initial open list.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Offset of the search-node array (`mSearch_node`, 20-byte records).
const SEARCH_NODE: u32 = 0x2004;
/// Offset of the open-list head pointer.
const OPEN_TOP: u32 = 0x16004;
/// Offset of the open-list tail pointer.
const OPEN_END: u32 = 0x16008;
/// Size of a search-node record.
const NODE_SIZE: u32 = 20;
/// Number of search nodes reset for a local map.
const LOCAL_NODES: u32 = 256;

/// Guest address of the world map's route-node count.
pub const WORLD_NODE_NUM: u32 = 0x0052_6f20;
/// Guest address of the world map's route-node pointer table.
pub const WORLD_NODE_TBL: u32 = 0x0052_6f24;

/// Size of EE main RAM. A walk of more than `EE_RAM_SIZE / stride` records
/// must leave RAM, where the original faults; the loops stop there instead
/// of spinning through billions of bad accesses.
const EE_RAM_SIZE: u32 = 0x0200_0000;

/// Appends search node `node` to the route's open list.
fn open_list_push(g: &mut dyn Guest, route: u32, node: u32) {
    if g.read_u32(route.wrapping_add(OPEN_TOP)) == 0 {
        g.write_u32(route.wrapping_add(OPEN_TOP), node);
    } else {
        let end = g.read_u32(route.wrapping_add(OPEN_END));
        g.write_u32(end.wrapping_add(16), node);
    }
    let end = g.read_u32(route.wrapping_add(OPEN_END));
    g.write_u32(node.wrapping_add(12), end);
    g.write_u32(route.wrapping_add(OPEN_END), node);
}

/// `classWORLD_ROUTE::search_node_init_local(WMAP_LOCAL_MAP_INFO*)` at 0x297410.
///
/// Resets the 256 search nodes (flag 0, parent -1, cost 0x7fffffff, no
/// links), then for every enabled area of the local map (+0x50, 104-byte
/// records, count +0x4c re-read each step) binds it to search node `mNo`,
/// copies its start byte, and queues start areas (+0x6 == 0) on the open
/// list.
pub fn world_route_search_node_init_local(g: &mut dyn Guest, route: u32, lmap: u32) {
    g.write_u32(route.wrapping_add(OPEN_TOP), 0);
    g.write_u32(route.wrapping_add(OPEN_END), 0);
    let mut n = route.wrapping_add(SEARCH_NODE);
    for _ in 0..LOCAL_NODES {
        g.write_u8(n, 0);
        g.write_u16(n.wrapping_add(2), 0xffff);
        g.write_u32(n.wrapping_add(4), 0x7fff_ffff);
        g.write_u32(n.wrapping_add(12), 0);
        g.write_u32(n.wrapping_add(16), 0);
        n = n.wrapping_add(NODE_SIZE);
    }
    if g.read_i32(lmap.wrapping_add(76)) <= 0 {
        return;
    }
    let mut area = g.read_u32(lmap.wrapping_add(80));
    let mut i = 0i32;
    loop {
        if g.read_i8(area.wrapping_add(4)) != 0 {
            let no = g.read_u16(area) as u32;
            let sn = route.wrapping_add(no * NODE_SIZE).wrapping_add(SEARCH_NODE);
            g.write_u32(sn.wrapping_add(8), area);
            let start = g.read_u8(area.wrapping_add(6));
            g.write_u8(sn.wrapping_add(1), start);
            if g.read_i8(area.wrapping_add(6)) == 0 {
                open_list_push(g, route, sn);
            }
        }
        i += 1;
        area = area.wrapping_add(104);
        if i >= g.read_i32(lmap.wrapping_add(76)) || i >= (EE_RAM_SIZE / 104) as i32 {
            break;
        }
    }
}

pub fn world_route_search_node_init_local_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    world_route_search_node_init_local(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// `classWORLD_ROUTE::search_node_init_world()` at 0x297530.
///
/// Resets one search node per world route node (count and pointer table
/// from globals), binding each to its area, and queues the enabled start
/// areas (+0x4 != 0, +0x6 == 0) on the open list.
pub fn world_route_search_node_init_world(g: &mut dyn Guest, route: u32) {
    let mut sn = route.wrapping_add(SEARCH_NODE);
    let cnt = g.read_u32(WORLD_NODE_NUM);
    let mut pp = g.read_u32(WORLD_NODE_TBL);
    g.write_u32(route.wrapping_add(OPEN_TOP), 0);
    g.write_u32(route.wrapping_add(OPEN_END), 0);
    for _ in 0..cnt.min(EE_RAM_SIZE / NODE_SIZE + 1) {
        g.write_u8(sn, 0);
        let area = g.read_u32(pp);
        let start = g.read_u8(area.wrapping_add(6));
        g.write_u8(sn.wrapping_add(1), start);
        g.write_u16(sn.wrapping_add(2), 0xffff);
        g.write_u32(sn.wrapping_add(4), 0x7fff_ffff);
        g.write_u32(sn.wrapping_add(12), 0);
        g.write_u32(sn.wrapping_add(16), 0);
        let area = g.read_u32(pp);
        g.write_u32(sn.wrapping_add(8), area);
        let area = g.read_u32(pp);
        if g.read_i8(area.wrapping_add(4)) != 0 && g.read_i8(area.wrapping_add(6)) == 0 {
            open_list_push(g, route, sn);
        }
        sn = sn.wrapping_add(NODE_SIZE);
        pp = pp.wrapping_add(4);
    }
}

pub fn world_route_search_node_init_world_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    world_route_search_node_init_world(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
