//! `c_queue`: `classQUEUE`, a 64-slot LRU list of pending flags.
//!
//! Layout: the count at +0, then 65 nodes of 12 bytes (`addr`, `next`,
//! `prev`) from +4. Node 0 is the list head; nodes 1..=64 are the slots.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Nodes after the head.
const SLOTS: u32 = 64;

/// Links `node` (already holding its `addr`) at the tail of the list and
/// counts it, in the original's store order.
fn link_tail(g: &mut dyn Guest, q: u32, node: u32) {
    let head = q.wrapping_add(4);
    g.write_u32(node.wrapping_add(4), head);
    let tail = g.read_u32(q.wrapping_add(12));
    g.write_u32(node.wrapping_add(8), tail);
    let tail = g.read_u32(q.wrapping_add(12));
    g.write_u32(tail.wrapping_add(4), node);
    g.write_u32(q.wrapping_add(12), node);
    let n = g.read_u32(q);
    g.write_u32(q, n.wrapping_add(1));
}

/// `classQUEUE::Queue_set(unsigned char*)` at 0x350e60.
///
/// Queues the flag byte at `addr`. When all 64 slots are in use, the oldest
/// node is recycled: its flag byte is first set to 1, then the node is
/// unlinked and requeued at the tail. Otherwise the first free slot is
/// used. Returns the node, or 0 if no free slot was found.
pub fn queue_set(g: &mut dyn Guest, q: u32, addr: u32) -> u32 {
    if g.read_u32(q) >= SLOTS {
        let node = g.read_u32(q.wrapping_add(8));
        let flag = g.read_u32(node);
        g.write_u8(flag, 1);
        let prev = g.read_u32(node.wrapping_add(8));
        let next = g.read_u32(node.wrapping_add(4));
        g.write_u32(next.wrapping_add(8), prev);
        let next = g.read_u32(node.wrapping_add(4));
        let prev = g.read_u32(node.wrapping_add(8));
        g.write_u32(prev.wrapping_add(4), next);
        g.write_u32(node, 0);
        let n = g.read_u32(q);
        g.write_u32(q, n.wrapping_sub(1));
        g.write_u32(node, addr);
        link_tail(g, q, node);
        return node;
    }
    for i in 1..=SLOTS {
        let node = q.wrapping_add(4 + 12 * i);
        if g.read_u32(node) == 0 {
            g.write_u32(node, addr);
            link_tail(g, q, node);
            return node;
        }
    }
    0
}

pub fn queue_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = queue_set(g, i[0] as u32, i[1] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classQUEUE::init()` at 0x350f50: empties the list (head linked to
/// itself) and clears every node's `addr`.
pub fn queue_init(g: &mut dyn Guest, q: u32) {
    g.write_u32(q, 0);
    let head = q.wrapping_add(4);
    g.write_u32(q.wrapping_add(8), head);
    g.write_u32(q.wrapping_add(12), head);
    for i in 0..=SLOTS {
        g.write_u32(q.wrapping_add(4 + 12 * i), 0);
    }
}

pub fn queue_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    queue_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
