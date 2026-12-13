//! System-boundary functions: the game functions that `ee-oracle callgraph`
//! classes as `system` because something they call (directly or further
//! down) reaches a Sony library routine, a syscall or a hardware register.
//!
//! Each body here started as a `tools/decomp2rs` draft (run with `--addrs`
//! over the system class) and is kept in this batch, outside the generated
//! `gen/` tree, so the translator's runs do not touch it. The 32 functions
//! the translator could not draft (`hand_b_*` modules) are written by hand as
//! value-level Rust (typed locals, structured control flow, no register
//! model), following the retail code's behaviour; the project has no
//! assembly in any form. Drafts whose locals are
//! passed by pointer to a callee use [`lcall`], so the callee sees them.
//!
//! An entry is listed in [`PORTS`] only after `tools/port-check` verified it
//! against the original (in its first 500 and in 1,000 cases); the rest are
//! in [`PENDING`] with the reason in `docs/porting/SYSTEM_BATCH.md`. The
//! check works here because the Sony routines are reached through `Guest::call` like any
//! other callee, so port-check isolates them and compares the calls the game
//! makes to them (target and arguments) bit for bit. At run time those
//! calls go to `sor-platform`'s HLE implementations.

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

/// A call that passes pointers to the caller's locals.
///
/// [`crate::rt::Mem`] keeps address-taken locals in a private frame, which
/// a callee cannot see. This writes the frame `[fp, fp + size)` to guest
/// memory at its own address before the call (the callee reads the locals
/// there) and reads it back afterwards (the callee may have filled them in).
pub(crate) fn lcall(
    m: &mut crate::rt::Mem<'_>,
    fp: u32,
    size: u32,
    addr: u32,
    int: &[u64],
    float: &[sor_ps2::Ps2F32],
) -> (u64, sor_ps2::Ps2F32) {
    let end = fp + size.next_multiple_of(16);
    let mut a = fp;
    while a < end {
        let v = m.r_u128(a);
        m.g.write_u128(a, v);
        a += 16;
    }
    let r = m.g.call(addr, int, float);
    let mut a = fp;
    while a < end {
        let v = m.g.read_u128(a);
        m.w_u128(a, v);
        a += 16;
    }
    r
}

pub mod area024;
pub mod area08b;
pub mod area08c;
pub mod area0a4;
pub mod area0b5;
pub mod area0b7;
pub mod area0c9;
pub mod area0e3;
pub mod area0f5;
pub mod area107;
pub mod c_area;
pub mod resume_table;
pub mod c_battle_select_task;
pub mod c_bgm_task;
pub mod c_biography;
pub mod c_briefing_task;
pub mod c_cockpit;
pub mod c_complete_demo_task;
pub mod c_config;
pub mod c_credit_task;
pub mod c_demo01_task;
pub mod c_dvd;
pub mod c_dvd_task;
pub mod c_eff_anim;
pub mod c_em_controller;
pub mod c_event;
pub mod c_fade_task;
pub mod c_free_man;
pub mod c_game_task;
pub mod c_gameover_task;
pub mod c_init_task;
pub mod c_jump_map_task;
pub mod c_light;
pub mod c_map;
pub mod c_memcd;
pub mod c_mimeseq;
pub mod c_mission_demo_task;
pub mod c_motion_spline;
pub mod c_movie_task;
pub mod c_omake_task;
pub mod c_pad;
pub mod c_palselect_task;
pub mod c_pause_menu;
pub mod c_pl_change;
pub mod c_recovered;
pub mod c_resource;
pub mod c_result_task;
pub mod c_salvo_list;
pub mod c_savedata;
pub mod c_saveload;
pub mod c_screfc;
pub mod c_se;
pub mod c_shadow;
pub mod c_shop;
pub mod c_snddrv;
pub mod c_sndsys;
pub mod c_story_task;
pub mod c_sub_task;
pub mod c_subtitle_task;
pub mod c_system;
pub mod c_task;
pub mod c_thread;
pub mod c_thunk;
pub mod c_title_task;
pub mod c_vram;
pub mod c_water;
pub mod c_water_ctrl;
pub mod cms_ee;
pub mod cms_movie;
pub mod cms_text;
pub mod cpsnd_e;
pub mod ctrl01;
pub mod em_human_func;
pub mod emc_env_func;
pub mod npc00;
pub mod om02;
pub mod om1a;
pub mod om42;
pub mod om49;
pub mod om52;
pub mod om56;
pub mod om80;
pub mod omc5;
pub mod small_units;

// --- hand_b modules ---
pub mod hand_b_c_actor;
pub mod hand_b_c_emnpc_unit;
pub mod hand_b_c_game_task;
pub mod hand_b_c_math_tbl;
pub mod hand_b_c_omake_task;
pub mod hand_b_c_physics;
pub mod hand_b_c_player;
pub mod hand_b_c_resource;
pub mod hand_b_c_saveload;
pub mod hand_b_c_screfc;
pub mod hand_b_c_shadow;
pub mod hand_b_c_task;
pub mod hand_b_c_title_task;
pub mod hand_b_c_vram;
pub mod hand_b_c_water;
pub mod hand_b_cms_ee;
pub mod hand_b_em23;
pub mod hand_b_em44;
pub mod hand_b_om80;
pub mod hand_b_pl10;
// --- end hand_b modules ---
// Shared value-level helpers.
pub mod vl_b;
pub mod vl_d;

/// Verified system-boundary ports.
pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x100218,
        name: "func_100218",
        run: c_thunk::run_100218,
    },
    GenPort {
        addr: 0x12d0d0,
        name: "vib_reset__8classPADFi",
        run: c_pad::run_12d0d0,
    },
    GenPort {
        addr: 0x12d650,
        name: "pad_vib__8classPADFP8PAD_WORK",
        run: c_pad::run_12d650,
    },
    GenPort {
        addr: 0x12d7e0,
        name: "pad_read__8classPADFP8PAD_WORK",
        run: c_pad::run_12d7e0,
    },
    GenPort {
        addr: 0x12dd40,
        name: "main__8classPADFv",
        run: c_pad::run_12dd40,
    },
    GenPort {
        addr: 0x12de60,
        name: "open__8classPADFiiUi",
        run: c_pad::run_12de60,
    },
    GenPort {
        addr: 0x12e010,
        name: "init__8classPADFv",
        run: c_pad::run_12e010,
    },
    GenPort {
        addr: 0x12e130,
        name: "kill__9classTASKFUc",
        run: c_recovered::run_12e130,
    },
    GenPort {
        addr: 0x12e180,
        name: "func_12e180",
        run: c_thunk::run_12e180,
    },
    GenPort {
        addr: 0x12e190,
        name: "sleep__9classTASKFUc",
        run: c_task::run_12e190,
    },
    GenPort {
        addr: 0x12e1d0,
        name: "chain",
        run: c_thread::run_12e1d0,
    },
    GenPort {
        addr: 0x12e350,
        name: "init__9classTASKFv",
        run: c_task::run_12e350,
    },
    GenPort {
        addr: 0x1300f0,
        name: "init__9classVRAMFv",
        run: c_vram::run_1300f0,
    },
    GenPort {
        addr: 0x133670,
        name: "main",
        run: small_units::run_133670,
    },
    GenPort {
        addr: 0x137a60,
        name: "mcd_sys_mkdir__12classMEMCARDFii",
        run: c_memcd::run_137a60,
    },
    GenPort {
        addr: 0x137c00,
        name: "mcd_sys_chgdir__12classMEMCARDFii",
        run: c_memcd::run_137c00,
    },
    GenPort {
        addr: 0x137d90,
        name: "mcd_sys_getdir__12classMEMCARDFii",
        run: c_memcd::run_137d90,
    },
    GenPort {
        addr: 0x137f30,
        name: "mcd_sys_write__12classMEMCARDFii",
        run: c_memcd::run_137f30,
    },
    GenPort {
        addr: 0x1380d0,
        name: "mcd_sys_read__12classMEMCARDFii",
        run: c_memcd::run_1380d0,
    },
    GenPort {
        addr: 0x138260,
        name: "mcd_sys_seek__12classMEMCARDFii",
        run: c_memcd::run_138260,
    },
    GenPort {
        addr: 0x1383e0,
        name: "mcd_sys_close__12classMEMCARDFii",
        run: c_memcd::run_1383e0,
    },
    GenPort {
        addr: 0x138550,
        name: "mcd_sys_open__12classMEMCARDFii",
        run: c_memcd::run_138550,
    },
    GenPort {
        addr: 0x138720,
        name: "mcd_sys_format__12classMEMCARDFii",
        run: c_memcd::run_138720,
    },
    GenPort {
        addr: 0x1388a0,
        name: "mcd_sys_info__12classMEMCARDFii",
        run: c_memcd::run_1388a0,
    },
    GenPort {
        addr: 0x138a30,
        name: "mcd_sys_check__12classMEMCARDFii",
        run: c_memcd::run_138a30,
    },
    GenPort {
        addr: 0x138ad0,
        name: "mcd_sys_init__12classMEMCARDFv",
        run: c_memcd::run_138ad0,
    },
    GenPort {
        addr: 0x13b120,
        name: "set_vram__13classRESOURCEFPUcUcUi",
        run: c_resource::run_13b120,
    },
    GenPort {
        addr: 0x13b370,
        name: "resource_set__13classRESOURCEFiUcPc",
        run: c_resource::run_13b370,
    },
    GenPort {
        addr: 0x13b970,
        name: "world_data_load__13classRESOURCEFUi",
        run: c_resource::run_13b970,
    },
    GenPort {
        addr: 0x13ba00,
        name: "subscreen_data_load__13classRESOURCEFPUcUcUc",
        run: c_resource::run_13ba00,
    },
    GenPort {
        addr: 0x13bb30,
        name: "etc_data_load__13classRESOURCEFUiUi",
        run: c_resource::run_13bb30,
    },
    GenPort {
        addr: 0x13bbc0,
        name: "area_data_load__13classRESOURCEFUi",
        run: c_resource::run_13bbc0,
    },
    GenPort {
        addr: 0x13bdc0,
        name: "player_data_load__13classRESOURCEFUcUc",
        run: c_resource::run_13bdc0,
    },
    GenPort {
        addr: 0x13c030,
        name: "demo_data_load__13classRESOURCEFUcUc",
        run: c_resource::run_13c030,
    },
    GenPort {
        addr: 0x13c580,
        name: "title_data_load__13classRESOURCEFv",
        run: c_resource::run_13c580,
    },
    GenPort {
        addr: 0x13c5c0,
        name: "palselect_data_load__13classRESOURCEFi",
        run: c_resource::run_13c5c0,
    },
    GenPort {
        addr: 0x13c640,
        name: "init_data_load__13classRESOURCEFv",
        run: c_resource::run_13c640,
    },
    GenPort {
        addr: 0x13e560,
        name: "move_to_continue__15classTITLE_TASKFv",
        run: c_title_task::run_13e560,
    },
    GenPort {
        addr: 0x13e6b0,
        name: "move_opmovie__15classTITLE_TASKFv",
        run: c_title_task::run_13e6b0,
    },
    GenPort {
        addr: 0x13e950,
        name: "move_main__15classTITLE_TASKFv",
        run: c_title_task::run_13e950,
    },
    GenPort {
        addr: 0x13f8d0,
        name: "move_init__15classTITLE_TASKFv",
        run: c_title_task::run_13f8d0,
    },
    GenPort {
        addr: 0x13f9c0,
        name: "task_exit__15classTITLE_TASKFv",
        run: c_title_task::run_13f9c0,
    },
    GenPort {
        addr: 0x13fb60,
        name: "task_move__15classTITLE_TASKFv",
        run: c_title_task::run_13fb60,
    },
    GenPort {
        addr: 0x13fc30,
        name: "task_init__15classTITLE_TASKFv",
        run: c_title_task::run_13fc30,
    },
    GenPort {
        addr: 0x140080,
        name: "game_sys_init__15classTITLE_TASKFUc",
        run: c_title_task::run_140080,
    },
    GenPort {
        addr: 0x141730,
        name: "task_move_clear__14classGAME_TASKFv",
        run: c_game_task::run_141730,
    },
    GenPort {
        addr: 0x142180,
        name: "task_move_main__14classGAME_TASKFv",
        run: c_game_task::run_142180,
    },
    GenPort {
        addr: 0x142750,
        name: "task_move_init__14classGAME_TASKFv",
        run: c_game_task::run_142750,
    },
    GenPort {
        addr: 0x147880,
        name: "Rpc_package_Signal",
        run: cpsnd_e::run_147880,
    },
    GenPort {
        addr: 0x147d10,
        name: "CpCreateEEComPublishThread",
        run: cpsnd_e::run_147d10,
    },
    GenPort {
        addr: 0x147f10,
        name: "_CpDivideEECom__FUiPvi",
        run: cpsnd_e::run_147f10,
    },
    GenPort {
        addr: 0x148070,
        name: "_CpEEComReceiveThread__FPv",
        run: cpsnd_e::run_148070,
    },
    GenPort {
        addr: 0x148130,
        name: "CpCheckEE_IOPComEnd",
        run: cpsnd_e::run_148130,
    },
    GenPort {
        addr: 0x1482b0,
        name: "CpSifDmaTransEEToIOP",
        run: cpsnd_e::run_1482b0,
    },
    GenPort {
        addr: 0x1484c0,
        name: "CpCall_IOPSndDriver_3",
        run: cpsnd_e::run_1484c0,
    },
    GenPort {
        addr: 0x148830,
        name: "CpCall_IOPSndDriver_2",
        run: cpsnd_e::run_148830,
    },
    GenPort {
        addr: 0x148da0,
        name: "CpCall_IOPSndDriver",
        run: cpsnd_e::run_148da0,
    },
    GenPort {
        addr: 0x148e70,
        name: "CpCreateEEComReceiveThread",
        run: cpsnd_e::run_148e70,
    },
    GenPort {
        addr: 0x148f40,
        name: "CpExchangeTransBuffer",
        run: cpsnd_e::run_148f40,
    },
    GenPort {
        addr: 0x149260,
        name: "_CpCB_CpDelayThread__FiUsPv",
        run: cpsnd_e::run_149260,
    },
    GenPort {
        addr: 0x149290,
        name: "CpMakeSnddrvInitStr",
        run: cpsnd_e::run_149290,
    },
    GenPort {
        addr: 0x1e7250,
        name: "area_init__9classAREAFv",
        run: c_area::run_1e7250,
    },
    GenPort {
        addr: 0x1e7d00,
        name: "ClearVRAM__FUcUcUcUc",
        run: c_system::run_1e7d00,
    },
    GenPort {
        addr: 0x1e8750,
        name: "change_display_mode__11classSYSTEMFi",
        run: c_system::run_1e8750,
    },
    GenPort {
        addr: 0x1e8f50,
        name: "vsync_callback__11classSYSTEMFi",
        run: c_system::run_1e8f50,
    },
    GenPort {
        addr: 0x1e8fc0,
        name: "wbuf_make_init_tag__11classSYSTEMFssssss",
        run: c_system::run_1e8fc0,
    },
    GenPort {
        addr: 0x2064f0,
        name: "entry_new_salvo_name__12classCOCKPITFUcUc",
        run: c_cockpit::run_2064f0,
    },
    GenPort {
        addr: 0x207490,
        name: "level_disp_trans__12classCOCKPITFv",
        run: c_cockpit::run_207490,
    },
    GenPort {
        addr: 0x20c230,
        name: "entry__12classCOCKPITFv",
        run: c_cockpit::run_20c230,
    },
    GenPort {
        addr: 0x219ce0,
        name: "Npc00_move__FP13classEMNPC_EX",
        run: npc00::run_219ce0,
    },
    GenPort {
        addr: 0x21a440,
        name: "task_init__16classDEMO01_TASKFv",
        run: c_demo01_task::run_21a440,
    },
    GenPort {
        addr: 0x21a5a0,
        name: "main_loop__16classDEMO01_TASKFv",
        run: c_demo01_task::run_21a5a0,
    },
    GenPort {
        addr: 0x21e390,
        name: "task_move__14classFADE_TASKFv",
        run: c_fade_task::run_21e390,
    },
    GenPort {
        addr: 0x226700,
        name: "set_data__10classLIGHTFPUc",
        run: c_light::run_226700,
    },
    GenPort {
        addr: 0x228450,
        name: "sdTransToIOPSPU_move__11classSNDDRVFv",
        run: c_snddrv::run_228450,
    },
    GenPort {
        addr: 0x228630,
        name: "sdTransToIOP_move__11classSNDDRVFv",
        run: c_snddrv::run_228630,
    },
    GenPort {
        addr: 0x228f40,
        name: "manager__11classSNDDRVFv",
        run: c_snddrv::run_228f40,
    },
    GenPort {
        addr: 0x229400,
        name: "data_divide_move__11classSNDDRVFv",
        run: c_snddrv::run_229400,
    },
    GenPort {
        addr: 0x2297c0,
        name: "set_vch_keyoff",
        run: c_se::run_2297c0,
    },
    GenPort {
        addr: 0x2297e0,
        name: "set_dsp_condition",
        run: c_se::run_2297e0,
    },
    GenPort {
        addr: 0x229800,
        name: "set_sevoicech",
        run: c_se::run_229800,
    },
    GenPort {
        addr: 0x229820,
        name: "set_outputmode",
        run: c_se::run_229820,
    },
    GenPort {
        addr: 0x229890,
        name: "set_mastervol__11classSNDDRVFiii",
        run: c_snddrv::run_229890,
    },
    GenPort {
        addr: 0x229940,
        name: "set_effect__11classSNDDRVFUiUiUiUi",
        run: c_snddrv::run_229940,
    },
    GenPort {
        addr: 0x2299c0,
        name: "drv_init__11classSNDDRVFv",
        run: c_snddrv::run_2299c0,
    },
    GenPort {
        addr: 0x229d00,
        name: "sevol_clear__Fv",
        run: c_sndsys::run_229d00,
    },
    GenPort {
        addr: 0x229d50,
        name: "secall_clear__FUc",
        run: c_sndsys::run_229d50,
    },
    GenPort {
        addr: 0x22c890,
        name: "data_divide_set__11classSNDSYSFP14FILE_LINK_INFOPUcUc",
        run: c_sndsys::run_22c890,
    },
    GenPort {
        addr: 0x22cf50,
        name: "system__11classSNDSYSFv",
        run: c_sndsys::run_22cf50,
    },
    GenPort {
        addr: 0x22cf90,
        name: "init__11classSNDSYSFUi",
        run: c_sndsys::run_22cf90,
    },
    GenPort {
        addr: 0x237470,
        name: "prepare__18classEM_CONTROLLERFv",
        run: c_em_controller::run_237470,
    },
    GenPort {
        addr: 0x241b30,
        name: "set__18classMOTION_SPLINEFUiUi",
        run: c_motion_spline::run_241b30,
    },
    GenPort {
        addr: 0x256160,
        name: "Human_move_myself__FP13classEMNPC_EX",
        run: em_human_func::run_256160,
    },
    GenPort {
        addr: 0x27da90,
        name: "Cms_SetBgmVolume__FUs",
        run: cms_text::run_27da90,
    },
    GenPort {
        addr: 0x27db20,
        name: "Cms_CreateCmsThread__11classCMS_EEFPvPvUi",
        run: cms_ee::run_27db20,
    },
    GenPort {
        addr: 0x27e230,
        name: "CMST_ReadFile__FP14CMS_BGM_STREAMPUcUiUi",
        run: cms_ee::run_27e230,
    },
    GenPort {
        addr: 0x27e560,
        name: "Cms_CallRpcIOPServer__FUiPviPvi",
        run: cms_ee::run_27e560,
    },
    GenPort {
        addr: 0x281000,
        name: "Cms_DvdMain0__Fv",
        run: cms_ee::run_281000,
    },
    GenPort {
        addr: 0x281870,
        name: "Cms_SysInit__11classCMS_EEFiiiUc",
        run: cms_ee::run_281870,
    },
    GenPort {
        addr: 0x281e10,
        name: "Dvd_CreateCmsThread",
        run: c_dvd::run_281e10,
    },
    GenPort {
        addr: 0x281e30,
        name: "Dvd_iWakeupCmsThread__Fv",
        run: c_dvd_task::run_281e30,
    },
    GenPort {
        addr: 0x28ffc0,
        name: "Emc_env_damage_target_search__FP18classEM_CONTROLLER",
        run: emc_env_func::run_28ffc0,
    },
    GenPort {
        addr: 0x298660,
        name: "task_init__14classINIT_TASKFv",
        run: c_init_task::run_298660,
    },
    GenPort {
        addr: 0x29aba0,
        name: "om80_init_normal__FP7classOM",
        run: om80::run_29aba0,
    },
    GenPort {
        addr: 0x29b180,
        name: "om80_init__FP7classOM",
        run: om80::run_29b180,
    },
    GenPort {
        addr: 0x29b490,
        name: "parts_break__FP9classCTRL",
        run: ctrl01::run_29b490,
    },
    GenPort {
        addr: 0x2bbf60,
        name: "screen_capture__11classSCREFCFv",
        run: c_screfc::run_2bbf60,
    },
    GenPort {
        addr: 0x2bdb70,
        name: "screfc_gamma_correct__11classSCREFCFP20SCREFC_GAMMA_CORRECT",
        run: c_screfc::run_2bdb70,
    },
    GenPort {
        addr: 0x2e29b0,
        name: "call_module__11classSCREFCFUc",
        run: c_screfc::run_2e29b0,
    },
    GenPort {
        addr: 0x2e30e0,
        name: "begin_module__11classSCREFCFP13SCREFC_MODULE",
        run: c_screfc::run_2e30e0,
    },
    GenPort {
        addr: 0x2e5460,
        name: "move__11classSCREFCFv",
        run: c_screfc::run_2e5460,
    },
    GenPort {
        addr: 0x2e6170,
        name: "create__11classSCREFCF9SCREFC_IDb",
        run: c_screfc::run_2e6170,
    },
    GenPort {
        addr: 0x2e6390,
        name: "init__11classSCREFCFv",
        run: c_screfc::run_2e6390,
    },
    GenPort {
        addr: 0x2e6460,
        name: "application_move__11classSCREFCFv",
        run: c_screfc::run_2e6460,
    },
    GenPort {
        addr: 0x2ec4b0,
        name: "chain_to_game__22classMISSION_DEMO_TASKFv",
        run: c_mission_demo_task::run_2ec4b0,
    },
    GenPort {
        addr: 0x2ed1a0,
        name: "main_loop__22classMISSION_DEMO_TASKFv",
        run: c_mission_demo_task::run_2ed1a0,
    },
    GenPort {
        addr: 0x2ed880,
        name: "task_exit__13classSUB_TASKFv",
        run: c_sub_task::run_2ed880,
    },
    GenPort {
        addr: 0x2edc40,
        name: "task_move__13classSUB_TASKFv",
        run: c_sub_task::run_2edc40,
    },
    GenPort {
        addr: 0x2ede50,
        name: "task_init__13classSUB_TASKFv",
        run: c_sub_task::run_2ede50,
    },
    GenPort {
        addr: 0x2ee150,
        name: "chain__13classSUB_TASKFUc",
        run: c_sub_task::run_2ee150,
    },
    GenPort {
        addr: 0x2f0450,
        name: "free_mem_load__13classFREE_MANFiPcUc",
        run: c_free_man::run_2f0450,
    },
    GenPort {
        addr: 0x2f2520,
        name: "config_update__15classCONFIGDATAFv",
        run: c_savedata::run_2f2520,
    },
    GenPort {
        addr: 0x2f26d0,
        name: "config_reset__15classCONFIGDATAFv",
        run: c_savedata::run_2f26d0,
    },
    GenPort {
        addr: 0x2f3720,
        name: "om42_init__FP7classOM",
        run: om42::run_2f3720,
    },
    GenPort {
        addr: 0x2f6d00,
        name: "task_move__18classGAMEOVER_TASKFv",
        run: c_gameover_task::run_2f6d00,
    },
    GenPort {
        addr: 0x2f70c0,
        name: "task_init__18classGAMEOVER_TASKFv",
        run: c_gameover_task::run_2f70c0,
    },
    GenPort {
        addr: 0x2f7460,
        name: "set_bgm_volume",
        run: c_se::run_2f7460,
    },
    GenPort {
        addr: 0x2fa340,
        name: "operation__11classCONFIGFUc",
        run: c_config::run_2fa340,
    },
    GenPort {
        addr: 0x2fa5d0,
        name: "scrpos__11classCONFIGFv",
        run: c_config::run_2fa5d0,
    },
    GenPort {
        addr: 0x2fafa0,
        name: "restore__11classCONFIGFv",
        run: c_config::run_2fafa0,
    },
    GenPort {
        addr: 0x2fb060,
        name: "ope_data_load__11classCONFIGFi",
        run: c_config::run_2fb060,
    },
    GenPort {
        addr: 0x2fb440,
        name: "main__11classCONFIGFv",
        run: c_config::run_2fb440,
    },
    GenPort {
        addr: 0x2fda40,
        name: "data_load__8classMAPFi",
        run: c_map::run_2fda40,
    },
    GenPort {
        addr: 0x306570,
        name: "param_update__18classWATER_SURFACEFv",
        run: c_water::run_306570,
    },
    GenPort {
        addr: 0x306980,
        name: "init__18classWATER_SURFACEFv",
        run: c_water::run_306980,
    },
    GenPort {
        addr: 0x306ae0,
        name: "make_draw_tag__18classWATER_SURFACEFv",
        run: c_water::run_306ae0,
    },
    GenPort {
        addr: 0x307c80,
        name: "delete_water__10classWATERFP18classWATER_SURFACE",
        run: c_water::run_307c80,
    },
    GenPort {
        addr: 0x307cd0,
        name: "create_water__10classWATERFv",
        run: c_water::run_307cd0,
    },
    GenPort {
        addr: 0x308b20,
        name: "task_move_wait__15classMOVIE_TASKFv",
        run: c_movie_task::run_308b20,
    },
    GenPort {
        addr: 0x308ca0,
        name: "task_move__15classMOVIE_TASKFv",
        run: c_movie_task::run_308ca0,
    },
    GenPort {
        addr: 0x309620,
        name: "task_init__15classMOVIE_TASKFv",
        run: c_movie_task::run_309620,
    },
    GenPort {
        addr: 0x30b860,
        name: "data_load__9classSHOPFi",
        run: c_shop::run_30b860,
    },
    GenPort {
        addr: 0x30d9d0,
        name: "chain_to_game__18classJUMP_MAP_TASKFv",
        run: c_jump_map_task::run_30d9d0,
    },
    GenPort {
        addr: 0x30e1c0,
        name: "task_init__18classJUMP_MAP_TASKFv",
        run: c_jump_map_task::run_30e1c0,
    },
    GenPort {
        addr: 0x30e6d0,
        name: "Cms_MovieStream__FP16CMS_MOVIE_STREAM",
        run: cms_movie::run_30e6d0,
    },
    GenPort {
        addr: 0x30ede0,
        name: "CmsMpegNodata__FP7sceMpegP13sceMpegCbDataP16CMS_MOVIE_STREAM",
        run: cms_movie::run_30ede0,
    },
    GenPort {
        addr: 0x30ee90,
        name: "CmsMpegError__FP7sceMpegP13sceMpegCbDataP16CMS_MOVIE_STREAM",
        run: cms_movie::run_30ee90,
    },
    GenPort {
        addr: 0x30eef0,
        name: "Cms_MovieBGMSend__FP16CMS_MOVIE_STREAM",
        run: cms_movie::run_30eef0,
    },
    GenPort {
        addr: 0x30f9f0,
        name: "Cms_MovieGetPicture__FP16CMS_MOVIE_STREAMPUii",
        run: cms_movie::run_30f9f0,
    },
    GenPort {
        addr: 0x30fbb0,
        name: "Cms_MovieInit__FP16CMS_MOVIE_STREAMUiPUcPUcPUcUiPUcUiUiUiUiUi",
        run: cms_movie::run_30fbb0,
    },
    GenPort {
        addr: 0x30fd70,
        name: "Cms_MovieEnd",
        run: cms_text::run_30fd70,
    },
    GenPort {
        addr: 0x310050,
        name: "main__14classPL_CHANGEFv",
        run: c_pl_change::run_310050,
    },
    GenPort {
        addr: 0x310fe0,
        name: "chain_to_game__23classCOMPLETE_DEMO_TASKFv",
        run: c_complete_demo_task::run_310fe0,
    },
    GenPort {
        addr: 0x3111a0,
        name: "move_main__23classCOMPLETE_DEMO_TASKFv",
        run: c_complete_demo_task::run_3111a0,
    },
    GenPort {
        addr: 0x311390,
        name: "move_init__23classCOMPLETE_DEMO_TASKFv",
        run: c_complete_demo_task::run_311390,
    },
    GenPort {
        addr: 0x311700,
        name: "task_init__23classCOMPLETE_DEMO_TASKFv",
        run: c_complete_demo_task::run_311700,
    },
    GenPort {
        addr: 0x3120f0,
        name: "om1a_init__FP7classOM",
        run: om1a::run_3120f0,
    },
    GenPort {
        addr: 0x312e50,
        name: "area0a4_prog__FP9classAREAi",
        run: area0a4::run_312e50,
    },
    GenPort {
        addr: 0x31c4a0,
        name: "init__12classMIMESEQFPvP15classMODEL_BASE",
        run: c_mimeseq::run_31c4a0,
    },
    GenPort {
        addr: 0x32acd0,
        name: "move_pos_adjust__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32acd0,
    },
    GenPort {
        addr: 0x32b330,
        name: "move_memcd_check__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32b330,
    },
    GenPort {
        addr: 0x32b490,
        name: "move_freq_test__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32b490,
    },
    GenPort {
        addr: 0x32b600,
        name: "move_freq_select__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32b600,
    },
    GenPort {
        addr: 0x32b7d0,
        name: "move_init__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32b7d0,
    },
    GenPort {
        addr: 0x32ba00,
        name: "task_move__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32ba00,
    },
    GenPort {
        addr: 0x32bc40,
        name: "task_init__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32bc40,
    },
    GenPort {
        addr: 0x32bf30,
        name: "main_loop__19classPALSELECT_TASKFv",
        run: c_palselect_task::run_32bf30,
    },
    GenPort {
        addr: 0x3366f0,
        name: "task_init__18classBRIEFING_TASKFv",
        run: c_briefing_task::run_3366f0,
    },
    GenPort {
        addr: 0x336860,
        name: "main_loop__18classBRIEFING_TASKFv",
        run: c_briefing_task::run_336860,
    },
    GenPort {
        addr: 0x33dbd0,
        name: "save_user_file__13classSAVELOADFv",
        run: c_saveload::run_33dbd0,
    },
    GenPort {
        addr: 0x33e0a0,
        name: "save_system_file__13classSAVELOADFv",
        run: c_saveload::run_33e0a0,
    },
    GenPort {
        addr: 0x33e260,
        name: "load_user_file__13classSAVELOADFv",
        run: c_saveload::run_33e260,
    },
    GenPort {
        addr: 0x33e5e0,
        name: "load_index_file__13classSAVELOADFv",
        run: c_saveload::run_33e5e0,
    },
    GenPort {
        addr: 0x33e930,
        name: "load_system_file__13classSAVELOADFv",
        run: c_saveload::run_33e930,
    },
    GenPort {
        addr: 0x33ec20,
        name: "create_save_file__13classSAVELOADFv",
        run: c_saveload::run_33ec20,
    },
    GenPort {
        addr: 0x33f1a0,
        name: "create_icon_file__13classSAVELOADFPcPvi",
        run: c_saveload::run_33f1a0,
    },
    GenPort {
        addr: 0x33fc10,
        name: "error_sub02__13classSAVELOADFv",
        run: c_saveload::run_33fc10,
    },
    GenPort {
        addr: 0x340530,
        name: "error_sub01__13classSAVELOADFv",
        run: c_saveload::run_340530,
    },
    GenPort {
        addr: 0x340df0,
        name: "sys_save_sub02__13classSAVELOADFv",
        run: c_saveload::run_340df0,
    },
    GenPort {
        addr: 0x341090,
        name: "sys_save_sub01__13classSAVELOADFv",
        run: c_saveload::run_341090,
    },
    GenPort {
        addr: 0x341390,
        name: "sys_save_sub00__13classSAVELOADFv",
        run: c_saveload::run_341390,
    },
    GenPort {
        addr: 0x3420a0,
        name: "save_sub02__13classSAVELOADFv",
        run: c_saveload::run_3420a0,
    },
    GenPort {
        addr: 0x3424a0,
        name: "save_sub01__13classSAVELOADFv",
        run: c_saveload::run_3424a0,
    },
    GenPort {
        addr: 0x342a00,
        name: "save_sub00__13classSAVELOADFv",
        run: c_saveload::run_342a00,
    },
    GenPort {
        addr: 0x343790,
        name: "load_sub02__13classSAVELOADFv",
        run: c_saveload::run_343790,
    },
    GenPort {
        addr: 0x343a70,
        name: "load_sub01__13classSAVELOADFv",
        run: c_saveload::run_343a70,
    },
    GenPort {
        addr: 0x344070,
        name: "load_sub00__13classSAVELOADFv",
        run: c_saveload::run_344070,
    },
    GenPort {
        addr: 0x344f90,
        name: "boot_sub01__13classSAVELOADFv",
        run: c_saveload::run_344f90,
    },
    GenPort {
        addr: 0x345540,
        name: "boot_sub00__13classSAVELOADFv",
        run: c_saveload::run_345540,
    },
    GenPort {
        addr: 0x348360,
        name: "move_main__15classSTORY_TASKFv",
        run: c_story_task::run_348360,
    },
    GenPort {
        addr: 0x348a40,
        name: "task_init__15classSTORY_TASKFv",
        run: c_story_task::run_348a40,
    },
    GenPort {
        addr: 0x349390,
        name: "main__15classPAUSE_MENUFi",
        run: c_pause_menu::run_349390,
    },
    GenPort {
        addr: 0x34aa50,
        name: "data_load__15classPAUSE_MENUFi",
        run: c_pause_menu::run_34aa50,
    },
    GenPort {
        addr: 0x351120,
        name: "Torch_SE_Controler_0b7_Small__Fi",
        run: area0b7::run_351120,
    },
    GenPort {
        addr: 0x351330,
        name: "Torch_SE_Controler_0b7__Fi",
        run: area0b7::run_351330,
    },
    GenPort {
        addr: 0x351550,
        name: "area0b7_main__FP9classAREAi",
        run: area0b7::run_351550,
    },
    GenPort {
        addr: 0x351920,
        name: "area0b7_init__FP9classAREAi",
        run: area0b7::run_351920,
    },
    GenPort {
        addr: 0x351eb0,
        name: "area0b7_prog",
        run: c_area::run_351eb0,
    },
    GenPort {
        addr: 0x361850,
        name: "set_data__15classWATER_CTRLFP19WATER_CTRL_DATA_HDR",
        run: c_water_ctrl::run_361850,
    },
    GenPort {
        addr: 0x3620c0,
        name: "move__15classWATER_CTRLFv",
        run: c_water_ctrl::run_3620c0,
    },
    GenPort {
        addr: 0x362840,
        name: "area0e3_prog__FP9classAREAi",
        run: area0e3::run_362840,
    },
    GenPort {
        addr: 0x363fc0,
        name: "main_loop__18classSUBTITLE_TASKFv",
        run: c_subtitle_task::run_363fc0,
    },
    GenPort {
        addr: 0x386df0,
        name: "area107_prog__FP9classAREAi",
        run: area107::run_386df0,
    },
    GenPort {
        addr: 0x392110,
        name: "area0b5_main__FP9classAREAi",
        run: area0b5::run_392110,
    },
    GenPort {
        addr: 0x392df0,
        name: "area0b5_prog",
        run: c_area::run_392df0,
    },
    GenPort {
        addr: 0x3c1a80,
        name: "draw__11classSHADOWFv",
        run: c_shadow::run_3c1a80,
    },
    GenPort {
        addr: 0x3cf0b0,
        name: "om52_init__FP7classOM",
        run: om52::run_3cf0b0,
    },
    GenPort {
        addr: 0x3d0180,
        name: "om56_init__FP7classOM",
        run: om56::run_3d0180,
    },
    GenPort {
        addr: 0x3d0580,
        name: "area08c_prog__FP9classAREAi",
        run: area08c::run_3d0580,
    },
    GenPort {
        addr: 0x3dbae0,
        name: "save_screen__16classRESULT_TASKFv",
        run: c_result_task::run_3dbae0,
    },
    GenPort {
        addr: 0x3dcef0,
        name: "chain_to_game__16classRESULT_TASKFv",
        run: c_result_task::run_3dcef0,
    },
    GenPort {
        addr: 0x3dd0e0,
        name: "move_main__16classRESULT_TASKFv",
        run: c_result_task::run_3dd0e0,
    },
    GenPort {
        addr: 0x3dd5d0,
        name: "task_exit__16classRESULT_TASKFv",
        run: c_result_task::run_3dd5d0,
    },
    GenPort {
        addr: 0x3dd7f0,
        name: "task_init__16classRESULT_TASKFv",
        run: c_result_task::run_3dd7f0,
    },
    GenPort {
        addr: 0x3de650,
        name: "area0c9_prog__FP9classAREAi",
        run: area0c9::run_3de650,
    },
    GenPort {
        addr: 0x3e4440,
        name: "data_load__14classBIOGRAPHYFv",
        run: c_biography::run_3e4440,
    },
    GenPort {
        addr: 0x3e5340,
        name: "load__12classEFFANIMFPvUiUcUcUc",
        run: c_eff_anim::run_3e5340,
    },
    GenPort {
        addr: 0x3edbf0,
        name: "init__15classSALVO_LISTFUc",
        run: c_salvo_list::run_3edbf0,
    },
    GenPort {
        addr: 0x3f4040,
        name: "omc5_init__FP7classOM",
        run: omc5::run_3f4040,
    },
    GenPort {
        addr: 0x3f6050,
        name: "chain_to_game__23classBATTLE_SELECT_TASKFv",
        run: c_battle_select_task::run_3f6050,
    },
    GenPort {
        addr: 0x3f6ab0,
        name: "task_move__23classBATTLE_SELECT_TASKFv",
        run: c_battle_select_task::run_3f6ab0,
    },
    GenPort {
        addr: 0x3f6d30,
        name: "task_init__23classBATTLE_SELECT_TASKFv",
        run: c_battle_select_task::run_3f6d30,
    },
    GenPort {
        addr: 0x3f70f0,
        name: "main_loop__23classBATTLE_SELECT_TASKFv",
        run: c_battle_select_task::run_3f70f0,
    },
    GenPort {
        addr: 0x3f84a0,
        name: "task_init__16classCREDIT_TASKFv",
        run: c_credit_task::run_3f84a0,
    },
    GenPort {
        addr: 0x3f85c0,
        name: "main_loop__16classCREDIT_TASKFv",
        run: c_credit_task::run_3f85c0,
    },
    GenPort {
        addr: 0x3f8810,
        name: "move_main_salvo__15classOMAKE_TASKFv",
        run: c_omake_task::run_3f8810,
    },
    GenPort {
        addr: 0x3f9160,
        name: "move_main_game__15classOMAKE_TASKFv",
        run: c_omake_task::run_3f9160,
    },
    GenPort {
        addr: 0x3fa8a0,
        name: "move_main_art__15classOMAKE_TASKFv",
        run: c_omake_task::run_3fa8a0,
    },
    GenPort {
        addr: 0x3fbd10,
        name: "task_move__15classOMAKE_TASKFv",
        run: c_omake_task::run_3fbd10,
    },
    GenPort {
        addr: 0x3fbf70,
        name: "task_init__15classOMAKE_TASKFv",
        run: c_omake_task::run_3fbf70,
    },
    GenPort {
        addr: 0x3fc300,
        name: "main_loop__15classOMAKE_TASKFv",
        run: c_omake_task::run_3fc300,
    },
    GenPort {
        addr: 0x3fd2b0,
        name: "RoundEdge_SE_Controler_0f5__Fi",
        run: area0f5::run_3fd2b0,
    },
    GenPort {
        addr: 0x3fd950,
        name: "area0f5_prog__FP9classAREAi",
        run: area0f5::run_3fd950,
    },
    GenPort {
        addr: 0x40b9e0,
        name: "area08b_main__FP9classAREA",
        run: area08b::run_40b9e0,
    },
    GenPort {
        addr: 0x40bd50,
        name: "area08b_prog__FP9classAREAi",
        run: area08b::run_40bd50,
    },
    GenPort {
        addr: 0x12e230,
        name: "manager__9classTASKFv",
        run: hand_b_c_task::run_12e230,
    },
    GenPort {
        addr: 0x138ca0,
        name: "resource_set_core__13classRESOURCEFPUcP14FILE_LINK_INFO",
        run: hand_b_c_resource::run_138ca0,
    },
    GenPort {
        addr: 0x13e0b0,
        name: "move_to_game__15classTITLE_TASKFv",
        run: hand_b_c_title_task::run_13e0b0,
    },
    GenPort {
        addr: 0x27caf0,
        name: "Cms_OnMemoryStream__FP14CMS_BGM_STREAM",
        run: hand_b_cms_ee::run_27caf0,
    },
    GenPort {
        addr: 0x27dc20,
        name: "Cms_BgmCommand__FP14CMS_BGM_STREAM",
        run: hand_b_cms_ee::run_27dc20,
    },
    GenPort {
        addr: 0x27f710,
        name: "CmsStrLoadQueMain__Fv",
        run: hand_b_cms_ee::run_27f710,
    },
    GenPort {
        addr: 0x27fd80,
        name: "Cms_DvdMain__Fv",
        run: hand_b_cms_ee::run_27fd80,
    },
    GenPort {
        addr: 0x2815b0,
        name: "Cms_ImageRegist__11classCMS_EEFUcPcPUiPPc",
        run: hand_b_cms_ee::run_2815b0,
    },
    GenPort {
        addr: 0x282ad0,
        name: "pl10_move_roll_taru__FP11classPLAYER",
        run: hand_b_pl10::run_282ad0,
    },
    GenPort {
        addr: 0x28d0d0,
        name: "unit_move__15classEMNPC_UNITFv",
        run: hand_b_c_emnpc_unit::run_28d0d0,
    },
    GenPort {
        addr: 0x2992a0,
        name: "om80_child_door_set__FP7classOM",
        run: hand_b_om80::run_2992a0,
    },
    GenPort {
        addr: 0x29f850,
        name: "em44_move_damage__FP13classEMNPC_EX",
        run: hand_b_em44::run_29f850,
    },
    GenPort {
        addr: 0x2affe0,
        name: "__ct__13classMATH_TBLFv",
        run: hand_b_c_math_tbl::run_2affe0,
    },
    GenPort {
        addr: 0x2d8b40,
        name: "screfc_after_image__11classSCREFCFP18SCREFC_AFTER_IMAGE",
        run: hand_b_c_screfc::run_2d8b40,
    },
    GenPort {
        addr: 0x2e3240,
        name: "init_work__11classSCREFCFP10SCREFC_HDRUc",
        run: hand_b_c_screfc::run_2e3240,
    },
    GenPort {
        addr: 0x2e5940,
        name: "set_data__11classSCREFCFPUc",
        run: hand_b_c_screfc::run_2e5940,
    },
    GenPort {
        addr: 0x306810,
        name: "release__18classWATER_SURFACEFv",
        run: hand_b_c_water::run_306810,
    },
    GenPort {
        addr: 0x32c340,
        name: "physics_jnt_enable__12classPHYSICSFUiPff",
        run: hand_b_c_physics::run_32c340,
    },
    GenPort {
        addr: 0x32c640,
        name: "physics_jnt_enable__12classPHYSICSFUiPfPf",
        run: hand_b_c_physics::run_32c640,
    },
    GenPort {
        addr: 0x341750,
        name: "sys_save__13classSAVELOADFv",
        run: hand_b_c_saveload::run_341750,
    },
    GenPort {
        addr: 0x342dd0,
        name: "save__13classSAVELOADFUc",
        run: hand_b_c_saveload::run_342dd0,
    },
    GenPort {
        addr: 0x344440,
        name: "load__13classSAVELOADFv",
        run: hand_b_c_saveload::run_344440,
    },
    GenPort {
        addr: 0x345a80,
        name: "boot__13classSAVELOADFv",
        run: hand_b_c_saveload::run_345a80,
    },
    GenPort {
        addr: 0x3d55a0,
        name: "em23_special_berserk__FP15classEMNPC_CORE",
        run: hand_b_em23::run_3d55a0,
    },
    GenPort {
        addr: 0x3fb920,
        name: "chain_to_game__15classOMAKE_TASKFv",
        run: hand_b_c_omake_task::run_3fb920,
    },
    // --- verified with port-check stop/global clauses and pointer answers ---
    GenPort {
        addr: 0x12e850,
        name: "Mapping_oim_clut__FUiUiUiUi",
        run: c_vram::run_12e850,
    },
    GenPort {
        addr: 0x12ebc0,
        name: "tex_trans_set__9classVRAMFP10FRAME_INFOP8TEX_INFOUi",
        run: c_vram::run_12ebc0,
    },
    GenPort {
        addr: 0x12ee10,
        name: "tex_trans_set__9classVRAMFP10FRAME_INFOP14_TEX_INFO_HEAD",
        run: c_vram::run_12ee10,
    },
    GenPort {
        addr: 0x1405c0,
        name: "Title_task_main__Fv",
        run: c_title_task::run_1405c0,
    },
    GenPort {
        addr: 0x141f10,
        name: "movie_play_wait__14classGAME_TASKFv",
        run: c_game_task::run_141f10,
    },
    GenPort {
        addr: 0x143dd0,
        name: "task_init__14classGAME_TASKFv",
        run: c_game_task::run_143dd0,
    },
    GenPort {
        addr: 0x144150,
        name: "Game_main__Fv",
        run: c_game_task::run_144150,
    },
    GenPort {
        addr: 0x1478b0,
        name: "_CpEEComPublishThread__FPv",
        run: cpsnd_e::run_1478b0,
    },
    GenPort {
        addr: 0x148fc0,
        name: "CpEEInit_RpcClient",
        run: cpsnd_e::run_148fc0,
    },
    GenPort {
        addr: 0x1b2030,
        name: "om02_init__FP7classOM",
        run: om02::run_1b2030,
    },
    GenPort {
        addr: 0x1e9430,
        name: "init__11classSYSTEMFv",
        run: c_system::run_1e9430,
    },
    GenPort {
        addr: 0x21a7b0,
        name: "Demo01_task_main__Fv",
        run: c_demo01_task::run_21a7b0,
    },
    GenPort {
        addr: 0x21e950,
        name: "Fade_task_main__Fv",
        run: c_fade_task::run_21e950,
    },
    GenPort {
        addr: 0x281c30,
        name: "Dvd_part_load_sub__FiPUcUiUiPcUc",
        run: c_dvd_task::run_281c30,
    },
    GenPort {
        addr: 0x281e60,
        name: "Dvd_task_main__Fv",
        run: c_dvd_task::run_281e60,
    },
    GenPort {
        addr: 0x2987c0,
        name: "Init_task_main__Fv",
        run: c_init_task::run_2987c0,
    },
    GenPort {
        addr: 0x29c150,
        name: "ctrl01_move_main__FP9classCTRL",
        run: ctrl01::run_29c150,
    },
    GenPort {
        addr: 0x2a81b0,
        name: "ev_focus_set__10classEVENTFv",
        run: c_event::run_2a81b0,
    },
    GenPort {
        addr: 0x2a9bc0,
        name: "ev_cross_fade__10classEVENTFv",
        run: c_event::run_2a9bc0,
    },
    GenPort {
        addr: 0x2bd0e0,
        name: "rgb_to_alpha__11classSCREFCFUiUiUiUiUi",
        run: c_screfc::run_2bd0e0,
    },
    GenPort {
        addr: 0x2e4960,
        name: "apply_effect__11classSCREFCFP11SCREFC_WORK",
        run: c_screfc::run_2e4960,
    },
    GenPort {
        addr: 0x2ec630,
        name: "move_main__22classMISSION_DEMO_TASKFv",
        run: c_mission_demo_task::run_2ec630,
    },
    GenPort {
        addr: 0x2ed3c0,
        name: "Mission_demo_task_main__Fv",
        run: c_mission_demo_task::run_2ed3c0,
    },
    GenPort {
        addr: 0x2ee6e0,
        name: "Sub_task_main__Fv",
        run: c_sub_task::run_2ee6e0,
    },
    GenPort {
        addr: 0x2f72b0,
        name: "Gameover_task_main__Fv",
        run: c_gameover_task::run_2f72b0,
    },
    GenPort {
        addr: 0x2f8060,
        name: "Bgm_task_main__Fv",
        run: c_bgm_task::run_2f8060,
    },
    GenPort {
        addr: 0x307b80,
        name: "move__10classWATERFv",
        run: c_water::run_307b80,
    },
    GenPort {
        addr: 0x309850,
        name: "Movie_task_main__Fv",
        run: c_movie_task::run_309850,
    },
    GenPort {
        addr: 0x30e3b0,
        name: "Jump_map_task_main__Fv",
        run: c_jump_map_task::run_30e3b0,
    },
    GenPort {
        addr: 0x30fb30,
        name: "Cms_MovieSetVolume__FP16CMS_MOVIE_STREAMUs",
        run: cms_movie::run_30fb30,
    },
    GenPort {
        addr: 0x30ff40,
        name: "exit__14classPL_CHANGEFv",
        run: c_pl_change::run_30ff40,
    },
    GenPort {
        addr: 0x3118d0,
        name: "Complete_demo_task_main__Fv",
        run: c_complete_demo_task::run_3118d0,
    },
    GenPort {
        addr: 0x32c080,
        name: "Palselect_task_main__Fv",
        run: c_palselect_task::run_32c080,
    },
    GenPort {
        addr: 0x336a90,
        name: "Briefing_task_main__Fv",
        run: c_briefing_task::run_336a90,
    },
    GenPort {
        addr: 0x348bd0,
        name: "Story_task_main__Fv",
        run: c_story_task::run_348bd0,
    },
    GenPort {
        addr: 0x361ae0,
        name: "create__15classWATER_CTRLFv",
        run: c_water_ctrl::run_361ae0,
    },
    GenPort {
        addr: 0x3641e0,
        name: "Subtitle_task_main__Fv",
        run: c_subtitle_task::run_3641e0,
    },
    GenPort {
        addr: 0x37a480,
        name: "area024_prog__FP9classAREAi",
        run: area024::run_37a480,
    },
    GenPort {
        addr: 0x3b95f0,
        name: "om49_init__FP7classOM",
        run: om49::run_3b95f0,
    },
    GenPort {
        addr: 0x3dda90,
        name: "Result_task_main__Fv",
        run: c_result_task::run_3dda90,
    },
    GenPort {
        addr: 0x3f7220,
        name: "Battle_select_task_main__Fv",
        run: c_battle_select_task::run_3f7220,
    },
    GenPort {
        addr: 0x3f87c0,
        name: "Credit_task_main__Fv",
        run: c_credit_task::run_3f87c0,
    },
    GenPort {
        addr: 0x3fc430,
        name: "Omake_task_main__Fv",
        run: c_omake_task::run_3fc430,
    },
    GenPort {
        addr: 0x12f1d0,
        name: "alloc__9classVRAMFPvUcUiUi",
        run: hand_b_c_vram::run_12f1d0,
    },
    GenPort {
        addr: 0x143020,
        name: "task_exit__14classGAME_TASKFv",
        run: hand_b_c_game_task::run_143020,
    },
    GenPort {
        addr: 0x281730,
        name: "Cms_SysReset__Fiiii",
        run: hand_b_cms_ee::run_281730,
    },
    GenPort {
        addr: 0x14d2a0,
        name: "player_init__11classPLAYERFiiiP12PL_START_POS",
        run: hand_b_c_player::run_14d2a0,
    },
    GenPort {
        addr: 0x2ac740,
        name: "actor_init__10classACTORFv",
        run: hand_b_c_actor::run_2ac740,
    },
    GenPort {
        addr: 0x2f5f30,
        name: "move_direct__18classGAMEOVER_TASKFv",
        run: c_gameover_task::run_2f5f30,
    },
    GenPort {
        addr: 0x307300,
        name: "array_resize__18classWATER_SURFACEFv",
        run: hand_b_c_water::run_307300,
    },
    GenPort {
        addr: 0x1e79d0,
        name: "draw_to_disp__11classSYSTEMFv",
        run: c_system::run_1e79d0,
    },
    GenPort {
        addr: 0x1e8c20,
        name: "init_gs_reg__11classSYSTEMFv",
        run: c_system::run_1e8c20,
    },
    GenPort {
        addr: 0x1e92d0,
        name: "wbuf_swap__11classSYSTEMFv",
        run: c_system::run_1e92d0,
    },
    GenPort {
        addr: 0x21eb10,
        name: "trans__17classDISPLAY_LISTFUi",
        run: small_units::run_21eb10,
    },
    GenPort {
        addr: 0x30f5d0,
        name: "Cms_MovieDMA4Req__FP16CMS_MOVIE_STREAM",
        run: cms_movie::run_30f5d0,
    },
    GenPort {
        addr: 0x3c5dd0,
        name: "shadowpanel_draw__11classSHADOWFv",
        run: hand_b_c_shadow::run_3c5dd0,
    },
];

/// Ported and registered nowhere yet: `port-check` cannot compare enough
/// cases of the original (it traps on a hardware register, a callee-returned
/// pointer, a wait loop on a global, or an infinite task loop; see
/// `docs/porting/SYSTEM_BATCH.md`). Moved to [`PORTS`] once a tool change
/// makes them comparable and they verify.
pub const PENDING: &[GenPort] = &[GenPort {
    addr: 0x1e9eb0,
    name: "main_loop__11classSYSTEMFv",
    run: c_system::run_1e9eb0,
}];
