//! Leaf-function ports, batch 2 of 4: the 348 leaf functions from
//! 0x208c90 to 0x2934f0 (`ee-oracle callgraph`, leaf class, sorted by
//! address, second quarter).
//!
//! Each child module holds the functions of one decomp source unit. Ports
//! follow the retail instruction sequence; member offsets are the ones the
//! original code uses (named in comments after the DWARF members).
//!
//! Findings for the engineering plan live in [`notes`].

use crate::gen::GenPort;

pub mod c_em_controller;
pub mod c_world_map;
pub mod notes;
pub mod placement_new;

/// This batch's verified ports.
pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x226b20,
        name: "__nw__FUiPv",
        run: placement_new::placement_new_gen,
    },
    GenPort {
        addr: 0x234030,
        name: "task_dst_emr_node_set__18classEM_CONTROLLERFP20EMPLOT_EMR_NODE_WORK",
        run: c_em_controller::task_dst_emr_node_set_gen,
    },
    GenPort {
        addr: 0x2896c0,
        name: "appear_point_info_calc__14classWORLD_MAPFii",
        run: c_world_map::appear_point_info_calc_gen,
    },
];
