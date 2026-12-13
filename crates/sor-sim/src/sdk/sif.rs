//! SIF RPC bookkeeping from libkernel / sifrpc that only links lists in
//! guest RAM (the EE-side RPC server set-up), and two library resets.
//! The original brackets the list updates with `DIntr`/`EIntr`; there is
//! no interrupt to hold off in the port, so those calls are left out.

use crate::guest::Guest;
use crate::rt::sx;
use sor_ps2::Ps2F32;

fn a(int: &[u64], i: usize) -> u32 {
    int.get(i).copied().unwrap_or(0) as u32
}

/// Appends `node` to a list whose head is at `head` and whose nodes link
/// through `+next`.
fn append(g: &mut dyn Guest, head: u32, next: u32, node: u32) {
    let first = g.read_u32(head);
    if first == 0 {
        g.write_u32(head, node);
        return;
    }
    let mut n = first;
    loop {
        let nx = g.read_u32(n.wrapping_add(next));
        if nx == 0 {
            break;
        }
        n = nx;
    }
    g.write_u32(n.wrapping_add(next), node);
}

/// `sceSifCheckStatRpc(cd)` at 0x112e28: 1 while the call is in flight.
pub fn check_stat_rpc(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let cd = a(int, 0);
    let server = g.read_u32(cd);
    if server == 0 {
        return (0, Ps2F32::ZERO);
    }
    let id = g.read_u32(cd.wrapping_add(4));
    if id != g.read_u32(server.wrapping_add(0x18)) {
        return (0, Ps2F32::ZERO);
    }
    let busy = g.read_u32(server.wrapping_add(0x10)) & 1 != 0;
    (u64::from(busy), Ps2F32::ZERO)
}

/// `sceSifSetRpcQueue(qd, thread)` at 0x112e68.
pub fn set_rpc_queue(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (qd, thread) = (a(int, 0), a(int, 1));
    g.write_u32(qd, thread);
    for o in [4u32, 8, 0xc, 0x10, 0x14] {
        g.write_u32(qd.wrapping_add(o), 0);
    }
    append(g, 0x004b_4b80 + 0x28, 0x14, qd);
    (1, Ps2F32::ZERO)
}

/// `sceSifRegisterRpc(sd, cmd, func, buf, cfunc, cbuf, qd)` at 0x112f00.
pub fn register_rpc(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let sd = a(int, 0);
    let qd = a(int, 6);
    g.write_u32(sd.wrapping_add(0x3c), 0);
    g.write_u32(sd.wrapping_add(0x38), 0);
    g.write_u32(sd, a(int, 1));
    g.write_u32(sd.wrapping_add(4), a(int, 2));
    g.write_u32(sd.wrapping_add(8), a(int, 3));
    g.write_u32(sd.wrapping_add(0x10), a(int, 4));
    g.write_u32(sd.wrapping_add(0x14), a(int, 5));
    g.write_u32(sd.wrapping_add(0x40), qd);
    append(g, qd.wrapping_add(8), 0x38, sd);
    (1, Ps2F32::ZERO)
}

/// 0x113e00: a library reset (`*(int*)0x41f91c = 0`, clears 4 bytes at
/// 0x4b6328); returns 0.
pub fn reset_113e00(g: &mut dyn Guest, _int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(0x0041_f91c, 0);
    g.write_u32(0x004b_6328, 0);
    (0, Ps2F32::ZERO)
}

/// 0x117670: a library reset (`*(int*)0x41f940 = -1`, clears 4 bytes at
/// 0x4b67e8); returns 0.
pub fn reset_117670(g: &mut dyn Guest, _int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(0x0041_f940, u32::MAX);
    g.write_u32(0x004b_67e8, 0);
    (sx(0), Ps2F32::ZERO)
}
