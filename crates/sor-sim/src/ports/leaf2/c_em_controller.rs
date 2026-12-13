//! `c_em_controller.cpp`: enemy controller (`classEM_CONTROLLER`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classEM_CONTROLLER::task_dst_emr_node_set(EMPLOT_EMR_NODE_WORK*)` at
/// 0x234030: makes `node` the destination of the current task.
///
/// With a node: the node's position quadword (`+0x20`) is copied with
/// `lq`/`sq` to `+0xb60`, and its radius (`+0xc`) with `lwc1`/`swc1` to
/// `+0xb80`. Both are bit copies (no FPU arithmetic touches them), so the
/// float moves as raw bits: a denormal pattern is stored unchanged.
/// Without a node the radius becomes 10.0.
pub fn task_dst_emr_node_set(g: &mut dyn Guest, this: u32, node: u32) {
    if node != 0 {
        let pos = g.read_u128(node + 0x20);
        g.write_u128(this + 0xb60, pos);
        let radius_bits = g.read_u32(node + 0xc);
        g.write_u32(this + 0xb80, radius_bits);
    } else {
        g.write_u32(this + 0xb80, 0x4120_0000); // 10.0
    }
    g.write_u8(this + 0xb73, 1);
    g.write_u32(this + 0xb90, node);
}

pub(crate) fn task_dst_emr_node_set_gen(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    task_dst_emr_node_set(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}
