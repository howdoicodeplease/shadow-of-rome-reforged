//! Game functions on the boot path that no earlier batch ported.
//!
//! The boot runtime (`crates/sor-machine`) reached these through calls from
//! already-ported code. Each one started as a `tools/decomp2rs` draft, or is
//! written by hand as value-level Rust where the function has no decomp
//! source; none uses assembly. An entry is listed in [`PORTS`] only after
//! `tools/port-check` verified it against the original in 1,000 cases.

#![allow(
    unused_mut,
    unused_labels,
    unreachable_patterns,
    unused_imports,
    unused_macros,
    while_true,
    unused_variables,
    unused_assignments,
    unused_parens,
    unused_braces,
    unreachable_code,
    dead_code,
    non_snake_case,
    clippy::all,
    clippy::pedantic
)]

use crate::gen::GenPort;

/// Offset of a member in its generated `sor-types` layout.
macro_rules! off {
    ($t:ident, $f:ident) => {
        core::mem::offset_of!(sor_types::$t, $f) as u32
    };
}

pub mod c_effect;
pub mod c_em_controller;
pub mod c_shadow;
pub mod cms_ee;
pub mod c_rigidbody;
pub mod c_em_ctrlcode;
pub mod c_efc1c;
pub mod c_free_man;
pub mod om0a;
pub mod c_motion_spline;
pub mod c_efc18;
pub mod c_fade_task;
pub mod c_world_route;
pub mod c_emnpc_core;
pub mod c_character;
pub mod c_message;
pub mod c_pad;
pub mod cms_movie;
pub mod bzip2;
pub mod libc;

/// Verified ports.
pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x2376d0,
        name: "Em_control_code_cmd_prog__FP16classEM_CTRLCODEUi",
        run: c_em_controller::run_2376d0,
    },
    GenPort {
        addr: 0x22e4b0,
        name: "value_calc__16classEM_CTRLCODEFlli",
        run: c_em_ctrlcode::run_22e4b0,
    },
    GenPort {
        addr: 0x3c1be0,
        name: "shadowmap_draw__11classSHADOWFP17SHADOW_MODEL_WORK",
        run: c_shadow::run_3c1be0,
    },
    GenPort {
        addr: 0x27e670,
        name: "Cms_PulSendData__Fv",
        run: cms_ee::run_27e670,
    },
    GenPort {
        addr: 0x32dec0,
        name: "move__14classRIGIDBODYFf",
        run: c_rigidbody::run_32dec0,
    },
    GenPort {
        addr: 0x22e890,
        name: "emc_read_core__16classEM_CTRLCODEFv",
        run: c_em_ctrlcode::run_22e890,
    },
    GenPort {
        addr: 0x32ff00,
        name: "efc1c00_move__10classEFC1CFv",
        run: c_efc1c::run_32ff00,
    },
    GenPort {
        addr: 0x2efbe0,
        name: "background_load_main__13classFREE_MANFv",
        run: c_free_man::run_2efbe0,
    },
    GenPort {
        addr: 0x293740,
        name: "Om0a_hit_work_set__FP7classOMif",
        run: om0a::run_293740,
    },
    GenPort {
        addr: 0x23fb80,
        name: "ik_world_calc__18classMOTION_SPLINEFv",
        run: c_motion_spline::run_23fb80,
    },
    GenPort {
        addr: 0x2f3f60,
        name: "efc1806_blood_stick__10classEFC18Fv",
        run: c_efc18::run_2f3f60,
    },
    GenPort {
        addr: 0x21d520,
        name: "fade_trans02__14classFADE_TASKFUiUcUiUi",
        run: c_fade_task::run_21d520,
    },
    GenPort {
        addr: 0x297800,
        name: "area_rect_suspend_set__16classWORLD_ROUTEFiiPA4_fPfPf",
        run: c_world_route::run_297800,
    },
    GenPort {
        addr: 0x2976d0,
        name: "area_rect_suspend_set__16classWORLD_ROUTEFiiPfiPfPf",
        run: c_world_route::run_2976d0,
    },
    GenPort {
        addr: 0x24ed10,
        name: "init_param_hit_init__15classEMNPC_COREFP15EM_HIT_INIT_TBL",
        run: c_emnpc_core::run_24ed10,
    },
    GenPort {
        addr: 0x1b8890,
        name: "com_damage_life_set__14classCHARACTERFUli",
        run: c_character::run_1b8890,
    },
    GenPort {
        addr: 0x1b5b00,
        name: "weapon_throw_spd_set__14classCHARACTERFP14classOBJ_MODELP11classWEAPONPfPf",
        run: c_character::run_1b5b00,
    },
    GenPort {
        addr: 0x12d3c0,
        name: "data_read__8classPADFP8PAD_WORK",
        run: c_pad::run_12d3c0,
    },
    GenPort {
        addr: 0x18fdc0,
        name: "init__12classEFC_SYSFv",
        run: c_effect::run_18fdc0,
    },
    GenPort {
        addr: 0x215120,
        name: "disp_char_sub__12classMESSAGEFPUiP15classTEX_HANDLEUiUcUsUsUsUsUsUsUi",
        run: c_message::run_215120,
    },
    GenPort {
        addr: 0x30f820,
        name: "Cms_MovieDemux__FP16CMS_MOVIE_STREAMi",
        run: cms_movie::run_30f820,
    },
    GenPort {
        addr: 0x2a13c0,
        name: "decompress__FP6DState",
        run: bzip2::run_2a13c0,
    },
    GenPort {
        addr: 0x129ae0,
        name: "__muldi3",
        run: libc::run_129ae0,
    },
    GenPort {
        addr: 0x129b58,
        name: "__divdi3",
        run: libc::run_129b58,
    },
];
