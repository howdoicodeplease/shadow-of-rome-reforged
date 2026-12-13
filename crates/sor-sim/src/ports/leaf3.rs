//! Leaf functions, batch 3 of 4: the third quarter by address of the 1,392
//! functions `ee-oracle callgraph` classes as leaf (348 functions,
//! 0x293540..=0x353840). One child module per decomp source unit; each
//! function follows the retail instruction order.
//!
//! Every function here passed `tools/port-check` bit-exact before it was
//! listed in [`PORTS`].

use crate::gen::GenPort;

pub mod area00a;
pub mod bzip2;
pub mod c_actor;
pub mod c_anm_spr;
pub mod c_avoid_obj;
pub mod c_avoid_obj_man;
pub mod c_bgm_task;
pub mod c_briefing_memo;
pub mod c_chain;
pub mod c_cinesco;
pub mod c_control;
pub mod c_dispatch;
pub mod c_efc15;
pub mod c_efc17;
pub mod c_efc18;
pub mod c_efc1a;
pub mod c_efc1b;
pub mod c_efc1c;
pub mod c_efc1d;
pub mod c_em;
pub mod c_em_sharing;
pub mod c_em_sharing_man;
pub mod c_enemy_plot;
pub mod c_event;
pub mod c_free_man;
pub mod c_map;
pub mod c_mess_seq;
pub mod c_mimeseq;
pub mod c_mission_demo_task;
pub mod c_om_color;
pub mod c_pause_menu;
pub mod c_physics;
pub mod c_pl_change;
pub mod c_pos_info_man;
pub mod c_queue;
pub mod c_race_route;
pub mod c_random;
pub mod c_recovered;
pub mod c_rigidbody;
pub mod c_savedata;
pub mod c_saveload;
pub mod c_screen_effect;
pub mod c_screfc;
pub mod c_shop;
pub mod c_water;
pub mod c_weapon_man;
pub mod c_world_route;
pub mod c_wp_change;
pub mod cms_movie;
pub mod cms_text;
pub mod ctrl01;
pub mod ctrl02;
pub mod ctrl03;
pub mod ctrl04;
pub mod ctrl05;
pub mod ctrl06;
pub mod ctrl07;
pub mod ctrl08;
pub mod ctrl09;
pub mod ctrl0a;
pub mod ctrl0b;
pub mod ctrl0c;
pub mod ctrl0d;
pub mod ctrl0e;
pub mod ctrl0f;
pub mod ctrl10;
pub mod ctrl11;
pub mod em03;
pub mod em04;
pub mod em06;
pub mod em07;
pub mod em09;
pub mod em21;
pub mod em27;
pub mod em29;
pub mod em36;
pub mod em40;
pub mod em44;
pub mod emc_env_func;
pub mod notes;
pub mod om0a;
pub mod om10;
pub mod om18;
pub mod om40;
pub mod om46;
pub mod om80;
pub mod om85;
pub mod omfe;
pub mod omff;
pub mod pl03;

/// Builds a registry entry.
macro_rules! port {
    ($addr:expr, $name:expr, $run:path) => {
        GenPort {
            addr: $addr,
            name: $name,
            run: $run,
        }
    };
}

/// This batch's verified ports.
pub const PORTS: &[GenPort] = &[
    port!(
        0x2b5d90,
        "em06_start_wait__FP13classEMNPC_EX",
        em06::em06_start_wait_run
    ),
    port!(
        0x306670,
        "param_set_default__18classWATER_SURFACEFUi",
        c_water::water_surface_param_set_default_run
    ),
    port!(0x29f830, "func_29f830", c_dispatch::func_29f830_run),
    port!(0x2a69f0, "func_2a69f0", c_dispatch::func_2a69f0_run),
    port!(0x2efa60, "func_2efa60", c_dispatch::func_2efa60_run),
    port!(0x2efaa0, "func_2efaa0", c_dispatch::func_2efaa0_run),
    port!(0x2efbc0, "func_2efbc0", c_dispatch::func_2efbc0_run),
    port!(0x2f3b20, "func_2f3b20", c_dispatch::func_2f3b20_run),
    port!(0x3045d0, "func_3045d0", c_dispatch::func_3045d0_run),
    port!(0x30c9f0, "func_30c9f0", c_dispatch::func_30c9f0_run),
    port!(0x323960, "func_323960", c_dispatch::func_323960_run),
    port!(0x324240, "func_324240", c_dispatch::func_324240_run),
    port!(0x328480, "func_328480", c_dispatch::func_328480_run),
    port!(0x328e80, "func_328e80", c_dispatch::func_328e80_run),
    port!(0x329140, "func_329140", c_dispatch::func_329140_run),
    port!(0x329b70, "func_329b70", c_dispatch::func_329b70_run),
    port!(0x333230, "func_333230", c_dispatch::func_333230_run),
    port!(0x333490, "func_333490", c_dispatch::func_333490_run),
    port!(0x334a20, "func_334a20", c_dispatch::func_334a20_run),
    port!(0x34f860, "func_34f860", c_dispatch::func_34f860_run),
    port!(0x353840, "func_353840", c_dispatch::func_353840_run),
    port!(0x29f7f0, "func_29f7f0", c_dispatch::func_29f7f0_run),
    port!(0x2a6990, "func_2a6990", c_dispatch::func_2a6990_run),
    port!(0x2efb80, "func_2efb80", c_dispatch::func_2efb80_run),
    port!(0x2f3ae0, "func_2f3ae0", c_dispatch::func_2f3ae0_run),
    port!(0x304590, "func_304590", c_dispatch::func_304590_run),
    port!(0x30c990, "func_30c990", c_dispatch::func_30c990_run),
    port!(0x323900, "func_323900", c_dispatch::func_323900_run),
    port!(0x3241e0, "func_3241e0", c_dispatch::func_3241e0_run),
    port!(0x328440, "func_328440", c_dispatch::func_328440_run),
    port!(0x328e40, "func_328e40", c_dispatch::func_328e40_run),
    port!(0x329100, "func_329100", c_dispatch::func_329100_run),
    port!(0x329b30, "func_329b30", c_dispatch::func_329b30_run),
    port!(0x3331f0, "func_3331f0", c_dispatch::func_3331f0_run),
    port!(0x333450, "func_333450", c_dispatch::func_333450_run),
    port!(0x3347e0, "func_3347e0", c_dispatch::func_3347e0_run),
    port!(0x34f820, "func_34f820", c_dispatch::func_34f820_run),
    port!(0x3537e0, "func_3537e0", c_dispatch::func_3537e0_run),
    port!(0x333420, "func_333420", c_dispatch::func_333420_run),
    port!(0x2a69b0, "func_2a69b0", c_dispatch::func_2a69b0_run),
    port!(0x30c9b0, "func_30c9b0", c_dispatch::func_30c9b0_run),
    port!(0x323920, "func_323920", c_dispatch::func_323920_run),
    port!(0x324200, "func_324200", c_dispatch::func_324200_run),
    port!(0x34f7e0, "func_34f7e0", c_dispatch::func_34f7e0_run),
    port!(0x3537a0, "func_3537a0", c_dispatch::func_3537a0_run),
    port!(0x353800, "func_353800", c_dispatch::func_353800_run),
    port!(
        0x2f1630,
        "set_career__13classSAVEDATAFii",
        c_savedata::savedata_set_career_run
    ),
    port!(
        0x293540,
        "Emc_env_life_max_set",
        emc_env_func::emc_env_life_max_set_run
    ),
    port!(
        0x293590,
        "Emc_env_life_max_get",
        emc_env_func::emc_env_life_max_get_run
    ),
    port!(
        0x2935e0,
        "Emc_env_life_set",
        emc_env_func::emc_env_life_set_run
    ),
    port!(
        0x293650,
        "Emc_env_life_get",
        emc_env_func::emc_env_life_get_run
    ),
    port!(
        0x2936a0,
        "Emc_env_dir_get",
        emc_env_func::emc_env_dir_get_run
    ),
    port!(
        0x2936f0,
        "Emc_env_pos_get",
        emc_env_func::emc_env_pos_get_run
    ),
    port!(0x295b20, "om0a_die", om0a::om0a_die_run),
    port!(
        0x297410,
        "classWORLD_ROUTE::search_node_init_local",
        c_world_route::world_route_search_node_init_local_run
    ),
    port!(
        0x297530,
        "classWORLD_ROUTE::search_node_init_world",
        c_world_route::world_route_search_node_init_world_run
    ),
    port!(
        0x297b40,
        "classWORLD_ROUTE::all_area_resume",
        c_recovered::world_route_all_area_resume_run
    ),
    port!(
        0x298ed0,
        "classCTRL::ctrl_quit",
        c_control::ctrl_ctrl_quit_run
    ),
    port!(0x2991a0, "ctrl_dummy_quit", c_control::ctrl_dummy_quit_run),
    port!(0x2991b0, "ctrl_dummy_move", c_control::ctrl_dummy_move_run),
    port!(0x299c20, "om80_die", om80::om80_die_run),
    port!(0x29bef0, "ctrl01_move_die", ctrl01::ctrl01_move_die_run),
    port!(0x29f810, "ctrl01_init", ctrl01::ctrl01_init_run),
    port!(0x29fb10, "em44_check_damage", em44::em44_check_damage_run),
    port!(0x29fb20, "em44_check_normal", em44::em44_check_normal_run),
    port!(
        0x29fc70,
        "CPK_get_original_size",
        bzip2::cpk_get_original_size_run
    ),
    port!(0x29fc80, "BS_open", bzip2::bs_open_run),
    port!(0x29fc90, "BS_get_byte", bzip2::bs_get_byte_run),
    port!(0x29fcb0, "BS_close", bzip2::bs_close_run),
    port!(0x29ff40, "CPK_get_type", bzip2::cpk_get_type_run),
    port!(0x2a08d0, "indexIntoF", bzip2::index_into_f_run),
    port!(0x2a1370, "makeMaps_d", bzip2::make_maps_d_run),
    port!(
        0x2a3920,
        "hbCreateDecodeTables",
        bzip2::hb_create_decode_tables_run
    ),
    port!(0x2a3d20, "area00a_prog", area00a::area00a_prog_run),
    port!(
        0x2a4ab0,
        "ctrl02_get_kakashi_break_num",
        ctrl02::ctrl02_get_kakashi_break_num_run
    ),
    port!(
        0x2a4b00,
        "ctrl02_kakashi_break",
        ctrl02::ctrl02_kakashi_break_run
    ),
    port!(0x2a4b70, "ctrl02_move_die", ctrl02::ctrl02_move_die_run),
    port!(
        0x2a75a0,
        "classPOS_INFO_MAN::manager_adr_get",
        c_pos_info_man::pos_info_man_manager_adr_get_run
    ),
    port!(
        0x2a7770,
        "classPOS_INFO_MAN::init",
        c_pos_info_man::pos_info_man_init_run
    ),
    port!(
        0x2a7b80,
        "classEVENT::ev_camera_sub",
        c_event::event_ev_camera_sub_run
    ),
    port!(
        0x2a82e0,
        "classEVENT::ev_roll_jmp",
        c_event::event_ev_roll_jmp_run
    ),
    port!(
        0x2a8310,
        "classEVENT::ev_camera_spd",
        c_event::event_ev_camera_spd_run
    ),
    port!(
        0x2a83c0,
        "classEVENT::ev_parent_set",
        c_event::event_ev_parent_set_run
    ),
    port!(
        0x2a8420,
        "classEVENT::ev_status_set",
        c_event::event_ev_status_set_run
    ),
    port!(
        0x2a8570,
        "classEVENT::ev_se_call",
        c_event::event_ev_se_call_run
    ),
    port!(
        0x2a86a0,
        "classEVENT::ev_movie_play",
        c_event::event_ev_movie_play_run
    ),
    port!(
        0x2a8710,
        "classEVENT::ev_scene_set",
        c_event::event_ev_scene_set_run
    ),
    port!(
        0x2a8740,
        "classEVENT::ev_event_jmp",
        c_event::event_ev_event_jmp_run
    ),
    port!(
        0x2a8810,
        "classEVENT::ev_cpsave_jmp",
        c_event::event_ev_cpsave_jmp_run
    ),
    port!(
        0x2a8890,
        "classEVENT::ev_area_return",
        c_event::event_ev_area_return_run
    ),
    port!(
        0x2a88c0,
        "classEVENT::ev_camera_adj",
        c_event::event_ev_camera_adj_run
    ),
    port!(
        0x2a8940,
        "classEVENT::ev_result_jmp",
        c_event::event_ev_result_jmp_run
    ),
    port!(
        0x2a8980,
        "classEVENT::ev_mapselect_jmp",
        c_event::event_ev_mapselect_jmp_run
    ),
    port!(
        0x2a89a0,
        "classEVENT::ev_story_jmp",
        c_event::event_ev_story_jmp_run
    ),
    port!(
        0x2a8a20,
        "classEVENT::ev_telop_jmp",
        c_event::event_ev_telop_jmp_run
    ),
    port!(
        0x2a8e00,
        "classEVENT::ev_scene_chg",
        c_event::event_ev_scene_chg_run
    ),
    port!(
        0x2a8ef0,
        "classEVENT::ev_set_end_cut",
        c_event::event_ev_set_end_cut_run
    ),
    port!(
        0x2a8f20,
        "classEVENT::ev_set_begin_cut",
        c_event::event_ev_set_begin_cut_run
    ),
    port!(
        0x2a90d0,
        "classEVENT::ev_parts_set",
        c_event::event_ev_parts_set_run
    ),
    port!(
        0x2a9180,
        "classEVENT::ev_frame_base_set",
        c_event::event_ev_frame_base_set_run
    ),
    port!(
        0x2a92a0,
        "classEVENT::ev_no_set",
        c_event::event_ev_no_set_run
    ),
    port!(
        0x2a9b80,
        "classEVENT::ev_work_except",
        c_event::event_ev_work_except_run
    ),
    port!(
        0x2a9c80,
        "classEVENT::ev_work_set",
        c_event::event_ev_work_set_run
    ),
    port!(
        0x2a9cc0,
        "classEVENT::ev_mot_set",
        c_event::event_ev_mot_set_run
    ),
    port!(
        0x2a9d90,
        "classEVENT::ev_cap_mot_set",
        c_event::event_ev_cap_mot_set_run
    ),
    port!(
        0x2a9e40,
        "classEVENT::ev_camera",
        c_event::event_ev_camera_run
    ),
    port!(
        0x2aa040,
        "classEVENT::ev_bgm_play",
        c_event::event_ev_bgm_play_run
    ),
    port!(
        0x2aa800,
        "classEVENT::ev_camera_wait",
        c_event::event_ev_camera_wait_run
    ),
    port!(
        0x2aa9d0,
        "classEVENT::ev_sleep_until",
        c_event::event_ev_sleep_until_run
    ),
    port!(
        0x2aaa80,
        "classEVENT::ev_sleep",
        c_event::event_ev_sleep_run
    ),
    port!(
        0x2aab20,
        "classEVENT::ev_script_end",
        c_event::event_ev_script_end_run
    ),
    port!(
        0x2aab30,
        "classEVENT::ev_script_call",
        c_event::event_ev_script_call_run
    ),
    port!(0x2aaba0, "classEVENT::ev_nop", c_event::event_ev_nop_run),
    port!(0x2abe20, "classEVENT::init", c_event::event_init_run),
    port!(
        0x2acf10,
        "classACTOR::actor_nouse",
        c_actor::actor_actor_nouse_run
    ),
    port!(
        0x2aee80,
        "pl03_check_guard_reaction",
        pl03::pl03_check_guard_reaction_run
    ),
    port!(
        0x2af7a0,
        "pl03_check_demo_lose",
        pl03::pl03_check_demo_lose_run
    ),
    port!(
        0x2af7b0,
        "pl03_check_demo_win",
        pl03::pl03_check_demo_win_run
    ),
    port!(
        0x2af7c0,
        "pl03_check_demo_start",
        pl03::pl03_check_demo_start_run
    ),
    port!(0x2aff00, "Pl03_init", pl03::pl03_init_run),
    port!(0x2affd0, "Omff_prog", omff::omff_prog_run),
    port!(
        0x2b00e0,
        "classRANDOM::next_table",
        c_random::random_next_table_run
    ),
    port!(0x2b0600, "classRANDOM::init", c_random::random_init_run),
    port!(
        0x2b1340,
        "classRACE_ROUTE::node_num_get",
        c_race_route::race_route_node_num_get_run
    ),
    port!(
        0x2b1350,
        "border_rect_calc",
        c_race_route::race_route_border_rect_calc_run
    ),
    port!(
        0x2b16f0,
        "classRACE_ROUTE::init",
        c_race_route::race_route_init_run
    ),
    port!(
        0x2b22c0,
        "classCINESCO::move_out",
        c_cinesco::cinesco_move_out_run
    ),
    port!(
        0x2b2360,
        "classCINESCO::move_in",
        c_cinesco::cinesco_move_in_run
    ),
    port!(0x2b2550, "classCINESCO::init", c_cinesco::cinesco_init_run),
    port!(0x2b31a0, "em06_action_none", em06::em06_action_none_run),
    port!(0x2b4b10, "em06_none", em06::em06_none_run),
    port!(0x2b4b20, "em06_lose_run", em06::em06_lose_run_run),
    port!(0x2b4b80, "em2f_battle_run", em06::em2f_battle_run_run),
    port!(0x2b5870, "em06_battle_run", em06::em06_battle_run_run),
    port!(0x2b5c10, "em06_normal_run", em06::em06_normal_run_run),
    port!(
        0x2b9070,
        "classSCREFC::make_clut",
        c_screfc::screfc_make_clut_2b9070_run
    ),
    port!(
        0x2b9260,
        "classSCREFC::make_clut",
        c_screfc::screfc_make_clut_2b9260_run
    ),
    port!(
        0x2b9390,
        "classSCREFC::make_clut",
        c_screfc::screfc_make_clut_2b9390_run
    ),
    port!(
        0x2b9470,
        "classSCREFC::make_clut",
        c_screfc::screfc_make_clut_2b9470_run
    ),
    port!(
        0x2b97e0,
        "classSCREFC::calc_2n",
        c_screfc::screfc_calc_2n_run
    ),
    port!(
        0x2b9920,
        "classSCREFC::trans_clut",
        c_screfc::screfc_trans_clut_run
    ),
    port!(
        0x2bcdb0,
        "classSCREFC::rb_to_alpha",
        c_screfc::screfc_rb_to_alpha_run
    ),
    port!(
        0x2bded0,
        "classSCREFC::update_cross_fade",
        c_screfc::screfc_update_cross_fade_run
    ),
    port!(
        0x2d8a10,
        "classSCREFC::update_after_image",
        c_screfc::screfc_update_after_image_run
    ),
    port!(
        0x2e2640,
        "classSCREFC::screfc_base",
        c_screfc::screfc_screfc_base_run
    ),
    port!(
        0x2e5070,
        "classSCREFC::end_effect",
        c_screfc::screfc_end_effect_run
    ),
    port!(
        0x2e5310,
        "classSCREFC::begin_effect",
        c_screfc::screfc_begin_effect_run
    ),
    port!(0x2e60e0, "classSCREFC::remove", c_screfc::screfc_remove_run),
    port!(
        0x2e6320,
        "classSCREFC::get_effect",
        c_screen_effect::screfc_get_effect_run
    ),
    port!(
        0x2e67e0,
        "efc1500_pckt_move",
        c_efc15::efc1500_pckt_move_run
    ),
    port!(
        0x2e9470,
        "em07_emc_preset_func",
        em07::em07_emc_preset_func_run
    ),
    port!(
        0x2e9630,
        "em07_attack_entrypoint",
        c_em::em07_attack_entrypoint_run
    ),
    port!(0x2e9730, "func_2e9730", c_dispatch::func_2e9730_run),
    port!(0x2e9750, "em07_move", em07::em07_move_run),
    port!(
        0x2eb490,
        "classMISSION_DEMO_IMAGE::img_move_09",
        c_mission_demo_task::mission_demo_image_img_move_09_run
    ),
    port!(
        0x2eb5b0,
        "classMISSION_DEMO_IMAGE::img_move_08",
        c_mission_demo_task::mission_demo_image_img_move_08_run
    ),
    port!(
        0x2eb6c0,
        "classMISSION_DEMO_IMAGE::img_move_07",
        c_mission_demo_task::mission_demo_image_img_move_07_run
    ),
    port!(
        0x2eb830,
        "classMISSION_DEMO_IMAGE::img_move_06",
        c_mission_demo_task::mission_demo_image_img_move_06_run
    ),
    port!(
        0x2eba20,
        "classMISSION_DEMO_IMAGE::img_move_05",
        c_mission_demo_task::mission_demo_image_img_move_05_run
    ),
    port!(
        0x2ebba0,
        "classMISSION_DEMO_IMAGE::img_move_04",
        c_mission_demo_task::mission_demo_image_img_move_04_run
    ),
    port!(
        0x2ebd10,
        "classMISSION_DEMO_IMAGE::img_move_03",
        c_mission_demo_task::mission_demo_image_img_move_03_run
    ),
    port!(
        0x2ebdf0,
        "classMISSION_DEMO_IMAGE::img_move_02",
        c_mission_demo_task::mission_demo_image_img_move_02_run
    ),
    port!(
        0x2ebf10,
        "classMISSION_DEMO_IMAGE::img_move_01",
        c_mission_demo_task::mission_demo_image_img_move_01_run
    ),
    port!(
        0x2ebff0,
        "classMISSION_DEMO_IMAGE::img_move_00",
        c_mission_demo_task::mission_demo_image_img_move_00_run
    ),
    port!(
        0x2ef6c0,
        "classOM_COLOR::data_set",
        c_recovered::om_color_data_set_run
    ),
    port!(
        0x2ef6f0,
        "classOM_COLOR::init",
        c_om_color::om_color_init_run
    ),
    port!(0x2efa80, "ctrl03_init", ctrl03::ctrl03_init_run),
    port!(0x2efac0, "ctrl04_move_die", ctrl04::ctrl04_move_die_run),
    port!(0x2efba0, "ctrl04_init", ctrl04::ctrl04_init_run),
    port!(
        0x2efdc0,
        "classFREE_MAN::background_load",
        c_free_man::free_man_background_load_run
    ),
    port!(
        0x2f0730,
        "classFREE_MAN::set_free_status",
        c_free_man::free_man_set_free_status_run
    ),
    port!(
        0x2f0790,
        "classFREE_MAN::get_free_status",
        c_free_man::free_man_get_free_status_run
    ),
    port!(
        0x2f07e0,
        "classFREE_MAN::get_free_size",
        c_free_man::free_man_get_free_size_run
    ),
    port!(
        0x2f0830,
        "classFREE_MAN::get_free_adrs",
        c_free_man::free_man_get_free_adrs_run
    ),
    port!(
        0x2f0880,
        "classFREE_MAN::overwrite_check",
        c_free_man::free_man_overwrite_check_run
    ),
    port!(
        0x2f08d0,
        "classFREE_MAN::free_man_init",
        c_free_man::free_man_free_man_init_run
    ),
    port!(
        0x2f08e0,
        "efc_em58_pckt_move",
        c_efc17::efc_em58_pckt_move_run
    ),
    port!(0x2f0f30, "om10_die", om10::om10_die_run),
    port!(
        0x2f1520,
        "classSAVEDATA::gain_career",
        c_savedata::savedata_gain_career_run
    ),
    port!(
        0x2f17c0,
        "classSAVEDATA::get_career",
        c_savedata::savedata_get_career_run
    ),
    port!(
        0x2f17f0,
        "classSAVEDATA::Load_SaveData",
        c_savedata::savedata_load_save_data_run
    ),
    port!(
        0x2f1a90,
        "classSAVEDATA::Save_SaveData",
        c_savedata::savedata_save_save_data_run
    ),
    port!(
        0x2f1f10,
        "classSAVEDATA::pl_reset_sub",
        c_savedata::savedata_pl_reset_sub_run
    ),
    port!(0x2f31d0, "Em04_pushed_check", em04::em04_pushed_check_run),
    port!(0x2f3840, "ctrl05_move_die", ctrl05::ctrl05_move_die_run),
    port!(0x2f3ac0, "ctrl05_move_init", ctrl05::ctrl05_move_init_run),
    port!(0x2f3b00, "ctrl05_init", ctrl05::ctrl05_init_run),
    port!(
        0x2f4660,
        "efc1804_pckt_move",
        c_efc18::efc1804_pckt_move_run
    ),
    port!(
        0x2f74a0,
        "classBGM_TASK::voice_stop",
        c_bgm_task::bgm_task_voice_stop_run
    ),
    port!(
        0x2f75f0,
        "classBGM_TASK::Set_onmemory_stream",
        c_bgm_task::bgm_task_set_onmemory_stream_run
    ),
    port!(
        0x2f7640,
        "classBGM_TASK::bgm_fade_ck_all",
        c_bgm_task::bgm_task_bgm_fade_ck_all_run
    ),
    port!(
        0x2f76a0,
        "classBGM_TASK::bgm_play_ck_all",
        c_bgm_task::bgm_task_bgm_play_ck_all_run
    ),
    port!(
        0x2f76f0,
        "classBGM_TASK::bgm_play_end_all",
        c_bgm_task::bgm_task_bgm_play_end_all_run
    ),
    port!(
        0x2f7780,
        "classBGM_TASK::bgm_resume_all",
        c_bgm_task::bgm_task_bgm_resume_all_run
    ),
    port!(
        0x2f77d0,
        "classBGM_TASK::bgm_pause_all",
        c_bgm_task::bgm_task_bgm_pause_all_run
    ),
    port!(
        0x2f7830,
        "classBGM_TASK::bgm_resume",
        c_bgm_task::bgm_task_bgm_resume_run
    ),
    port!(
        0x2f7870,
        "classBGM_TASK::bgm_pause",
        c_bgm_task::bgm_task_bgm_pause_run
    ),
    port!(
        0x2f78b0,
        "classBGM_TASK::bgm_play_end",
        c_bgm_task::bgm_task_bgm_play_end_run
    ),
    port!(0x2fc370, "pl_control", c_map::pl_control_run),
    port!(
        0x300180,
        "Em09_alert_off_check",
        em09::em09_alert_off_check_run
    ),
    port!(0x3020a0, "func_3020a0", c_dispatch::func_3020a0_run),
    port!(0x303ce0, "func_303ce0", c_dispatch::func_303ce0_run),
    port!(0x303d00, "em09_move", em09::em09_move_run),
    port!(0x304550, "ctrl06_move_init", ctrl06::ctrl06_move_init_run),
    port!(0x3045b0, "ctrl06_init", ctrl06::ctrl06_init_run),
    port!(
        0x3045f0,
        "classWATER_SURFACE::disp_off",
        c_water::water_surface_disp_off_run
    ),
    port!(
        0x304600,
        "classWATER_SURFACE::disp_on",
        c_water::water_surface_disp_on_run
    ),
    port!(
        0x304610,
        "classWATER_SURFACE::add_impulse",
        c_water::water_surface_add_impulse_run
    ),
    port!(
        0x307c30,
        "classWATER::get_water",
        c_water::water_get_water_run
    ),
    port!(0x307d90, "classWATER::init", c_water::water_init_run),
    port!(
        0x307db0,
        "classWATER::memory_release_check",
        c_water::water_memory_release_check_run
    ),
    port!(
        0x3085a0,
        "classWEAPON_MAN::wait_wep_num_get",
        c_weapon_man::weapon_man_wait_wep_num_get_run
    ),
    port!(
        0x308920,
        "classWEAPON_MAN::area_init",
        c_weapon_man::weapon_man_area_init_run
    ),
    port!(
        0x308980,
        "classWEAPON_MAN::init",
        c_weapon_man::weapon_man_init_run
    ),
    port!(
        0x308990,
        "classMESS_SEQ::seq_move",
        c_mess_seq::mess_seq_seq_move_run
    ),
    port!(
        0x308ad0,
        "classMESS_SEQ::seq_init",
        c_mess_seq::mess_seq_seq_init_run
    ),
    port!(
        0x308af0,
        "classMESS_SEQ::seq_entry",
        c_mess_seq::mess_seq_seq_entry_run
    ),
    port!(0x30b970, "classSHOP::data_init", c_shop::shop_data_init_run),
    port!(0x30c590, "func_30c590", c_dispatch::func_30c590_run),
    port!(0x30c730, "ctrl07_move_die", ctrl07::ctrl07_move_die_run),
    port!(0x30d050, "func_30d050", c_dispatch::func_30d050_run),
    port!(0x30e530, "Om40_quit_prog", om40::om40_quit_prog_run),
    port!(0x30e540, "om40_die", om40::om40_die_run),
    port!(0x30e560, "om40_move", om40::om40_move_run),
    port!(0x30e600, "om40_init", om40::om40_init_run),
    port!(
        0x30edc0,
        "Cms_MovieGetFrame",
        cms_text::cms_movie_get_frame_run
    ),
    port!(
        0x30edd0,
        "CmsMpegBackGround",
        cms_movie::cms_mpeg_back_ground_run
    ),
    port!(
        0x30fd30,
        "Cms_MovieBgmPlayCheck",
        cms_movie::cms_movie_bgm_play_check_run
    ),
    port!(
        0x30fd60,
        "Cms_MoviePlayCheck",
        cms_movie::cms_movie_play_check_run
    ),
    port!(0x30fde0, "Cms_MoviePlay", cms_movie::cms_movie_play_run),
    port!(
        0x30fdf0,
        "Cms_MoviePreloadEndCheck",
        cms_movie::cms_movie_preload_end_check_run
    ),
    port!(
        0x30fe00,
        "Cms_MoviePreloadFileID",
        cms_movie::cms_movie_preload_file_id_run
    ),
    port!(
        0x310440,
        "classPL_CHANGE::init",
        c_pl_change::pl_change_init_run
    ),
    port!(0x3104e0, "om18_die", om18::om18_die_run),
    port!(0x3134a0, "Om46_quit_prog", om46::om46_quit_prog_run),
    port!(0x3134d0, "om46_die", om46::om46_die_run),
    port!(0x313a40, "om46_init", om46::om46_init_run),
    port!(0x313b60, "om85_die", om85::om85_die_run),
    port!(
        0x314d10,
        "em29_emc_preset_func",
        em29::em29_emc_preset_func_run
    ),
    port!(0x314d60, "em29_move", em29::em29_move_run),
    port!(
        0x316680,
        "classENEMY_PLOT::indicate_area_manage",
        c_enemy_plot::enemy_plot_indicate_area_manage_run
    ),
    port!(
        0x3166f0,
        "classENEMY_PLOT::rel_indicate_area_clear",
        c_enemy_plot::enemy_plot_rel_indicate_area_clear_run
    ),
    port!(
        0x316760,
        "classENEMY_PLOT::free_indicate_area_get_opt",
        c_enemy_plot::enemy_plot_free_indicate_area_get_opt_run
    ),
    port!(
        0x3168c0,
        "classENEMY_PLOT::free_indicate_area_get",
        c_enemy_plot::enemy_plot_free_indicate_area_get_run
    ),
    port!(
        0x316f40,
        "classENEMY_PLOT::emr_prev_node_get",
        c_enemy_plot::enemy_plot_emr_prev_node_get_run
    ),
    port!(
        0x3170c0,
        "classENEMY_PLOT::emr_next_node_get",
        c_enemy_plot::enemy_plot_emr_next_node_get_run
    ),
    port!(
        0x3173c0,
        "classENEMY_PLOT::emr_node_get",
        c_enemy_plot::enemy_plot_emr_node_get_run
    ),
    port!(
        0x3174a0,
        "classENEMY_PLOT::node_work_get_id",
        c_enemy_plot::enemy_plot_node_work_get_id_run
    ),
    port!(
        0x317500,
        "classENEMY_PLOT::course_work_get_id",
        c_enemy_plot::enemy_plot_course_work_get_id_run
    ),
    port!(
        0x3179c0,
        "classENEMY_PLOT::init",
        c_enemy_plot::enemy_plot_init_run
    ),
    port!(
        0x318a20,
        "classWP_CHANGE::equip_ex_armor",
        c_wp_change::wp_change_equip_ex_armor_run
    ),
    port!(
        0x318b50,
        "classWP_CHANGE::exit",
        c_wp_change::wp_change_exit_run
    ),
    port!(
        0x318b60,
        "classWP_CHANGE::main",
        c_wp_change::wp_change_main_run
    ),
    port!(
        0x319b90,
        "efc1a01_pckt_move",
        c_efc1a::efc1a01_pckt_move_run
    ),
    port!(
        0x31b390,
        "classMIMESEQ::get_eye_parts_no",
        c_mimeseq::mimeseq_get_eye_parts_no_run
    ),
    port!(
        0x31b460,
        "classMIMESEQ::init_length",
        c_mimeseq::mimeseq_init_length_run
    ),
    port!(0x31c7f0, "init", c_mimeseq::mimeseq_init_run),
    port!(
        0x31f0f0,
        "efc1b00_pckt_move",
        c_efc1b::efc1b00_pckt_move_run
    ),
    port!(0x323140, "ctrl08_move_die", ctrl08::ctrl08_move_die_run),
    port!(0x323980, "ctrl09_move_die", ctrl09::ctrl09_move_die_run),
    port!(
        0x3278a0,
        "classCHAIN::set_active",
        c_chain::chain_set_active_run
    ),
    port!(
        0x327920,
        "classCHAIN::set_state",
        c_chain::chain_set_state_run
    ),
    port!(
        0x328020,
        "classCHAIN::get_work_size",
        c_chain::chain_get_work_size_run
    ),
    port!(0x3282f0, "ctrl0a_move_die", ctrl0a::ctrl0a_move_die_run),
    port!(0x328420, "ctrl0a_move_init", ctrl0a::ctrl0a_move_init_run),
    port!(0x328460, "ctrl0a_init", ctrl0a::ctrl0a_init_run),
    port!(
        0x328ac0,
        "classAVOID_OBJ_MAN::entry",
        c_avoid_obj_man::avoid_obj_man_entry_run
    ),
    port!(
        0x328ba0,
        "classAVOID_OBJ_MAN::prepare",
        c_avoid_obj_man::avoid_obj_man_prepare_run
    ),
    port!(
        0x328bc0,
        "classAVOID_OBJ_MAN::init",
        c_avoid_obj_man::avoid_obj_man_init_run
    ),
    port!(
        0x328bd0,
        "classAVOID_OBJ::form_set",
        c_avoid_obj::avoid_obj_form_set_run
    ),
    port!(
        0x328bf0,
        "classAVOID_OBJ::init",
        c_avoid_obj::avoid_obj_init_run
    ),
    port!(0x328c10, "ctrl0c_move_die", ctrl0c::ctrl0c_move_die_run),
    port!(0x328e20, "ctrl0c_move_init", ctrl0c::ctrl0c_move_init_run),
    port!(0x328e60, "ctrl0c_init", ctrl0c::ctrl0c_init_run),
    port!(0x328ea0, "ctrl0b_move_die", ctrl0b::ctrl0b_move_die_run),
    port!(0x3290e0, "ctrl0b_move_init", ctrl0b::ctrl0b_move_init_run),
    port!(0x329120, "ctrl0b_init", ctrl0b::ctrl0b_init_run),
    port!(0x329160, "ctrl0d_move_die", ctrl0d::ctrl0d_move_die_run),
    port!(0x329b10, "ctrl0d_move_init", ctrl0d::ctrl0d_move_init_run),
    port!(0x329b50, "ctrl0d_init", ctrl0d::ctrl0d_init_run),
    port!(
        0x32c0e0,
        "PHYSICS_get_total_vertex_num",
        c_physics::physics_get_total_vertex_num_run
    ),
    port!(
        0x32c2a0,
        "classPHYSICS::get_hit_power",
        c_physics::physics_get_hit_power_run
    ),
    port!(
        0x32c2c0,
        "classPHYSICS::get_hit_pos",
        c_physics::physics_get_hit_pos_run
    ),
    port!(
        0x32c310,
        "classPHYSICS::physics_jnt_disable",
        c_physics::physics_jnt_disable_run
    ),
    port!(0x32c700, "classPHYSICS::draw", c_physics::physics_draw_run),
    port!(0x32d970, "solve", c_rigidbody::rigidbody_solve_run),
    port!(0x32db70, "lu", c_rigidbody::rigidbody_lu_run),
    port!(
        0x32ddb0,
        "calc_mass_matrix",
        c_rigidbody::rigidbody_calc_mass_matrix_run
    ),
    port!(
        0x32e740,
        "classRIGIDBODY::set_posture",
        c_rigidbody::rigidbody_set_posture_run
    ),
    port!(
        0x32e900,
        "RIGIDBODY_box_init",
        c_rigidbody::rigidbody_box_init_run
    ),
    port!(
        0x32f0a0,
        "classEM_SHARING::sight_search_check_num_get",
        c_recovered::em_sharing_sight_search_check_num_get_run
    ),
    port!(
        0x32f0e0,
        "classEM_SHARING::sight_search_check_bit_set",
        c_em_sharing::em_sharing_sight_search_check_bit_set_run
    ),
    port!(
        0x32f0f0,
        "classEM_SHARING::sight_search_end",
        c_em_sharing::em_sharing_sight_search_end_run
    ),
    port!(
        0x32f100,
        "classEM_SHARING::sight_search",
        c_em_sharing::em_sharing_sight_search_run
    ),
    port!(
        0x32f130,
        "classEM_SHARING::sight_search_entry",
        c_em_sharing::em_sharing_sight_search_entry_run
    ),
    port!(
        0x32f170,
        "classEM_SHARING::route_search",
        c_em_sharing::em_sharing_route_search_run
    ),
    port!(
        0x32f220,
        "classEM_SHARING::route_search_continue",
        c_em_sharing::em_sharing_route_search_continue_run
    ),
    port!(
        0x32f290,
        "classEM_SHARING::route_search_start",
        c_em_sharing::em_sharing_route_search_start_run
    ),
    port!(
        0x32f330,
        "classEM_SHARING::init",
        c_em_sharing::em_sharing_init_run
    ),
    port!(
        0x32fdc0,
        "classEM_SHARING_MAN::scene_init",
        c_em_sharing_man::em_sharing_man_scene_init_run
    ),
    port!(
        0x32fde0,
        "classEM_SHARING_MAN::init",
        c_em_sharing_man::em_sharing_man_init_run
    ),
    port!(
        0x32fdf0,
        "efc1c00_pckt_move",
        c_efc1c::efc1c00_pckt_move_run
    ),
    port!(
        0x330e90,
        "efc1d00_pckt_move",
        c_efc1d::efc1d00_pckt_move_run
    ),
    port!(0x332f60, "em36_damage", em36::em36_damage_run),
    port!(0x332f70, "em36_damage_set", em36::em36_damage_set_run),
    port!(0x333070, "Em36_move", em36::em36_move_run),
    port!(0x333090, "Em36_init", em36::em36_init_run),
    port!(0x3330f0, "ctrl0e_move_die", ctrl0e::ctrl0e_move_die_run),
    port!(0x3331d0, "ctrl0e_move_init", ctrl0e::ctrl0e_move_init_run),
    port!(0x333210, "ctrl0e_init", ctrl0e::ctrl0e_init_run),
    port!(0x333250, "ctrl0f_move_die", ctrl0f::ctrl0f_move_die_run),
    port!(0x333470, "ctrl0f_init", ctrl0f::ctrl0f_init_run),
    port!(
        0x3334b0,
        "em21_emc_preset_func",
        em21::em21_emc_preset_func_run
    ),
    port!(0x334760, "omfe_free", omfe::omfe_free_run),
    port!(0x334770, "omfe_move", omfe::omfe_move_run),
    port!(0x3347c0, "omfe_init", omfe::omfe_init_run),
    port!(0x3349f0, "ctrl10_init", ctrl10::ctrl10_init_run),
    port!(
        0x334a40,
        "classANM_SPR::get_spr_gp_size",
        c_anm_spr::anm_spr_get_spr_gp_size_run
    ),
    port!(
        0x335350,
        "classANM_SPR::set_work_rgba",
        c_anm_spr::anm_spr_set_work_rgba_run
    ),
    port!(
        0x335390,
        "classANM_SPR::get_work_seq_attr",
        c_anm_spr::anm_spr_get_work_seq_attr_run
    ),
    port!(
        0x3354f0,
        "classANM_SPR::work_kill",
        c_anm_spr::anm_spr_work_kill_run
    ),
    port!(
        0x335580,
        "classANM_SPR::work_move",
        c_anm_spr::anm_spr_work_move_run
    ),
    port!(
        0x335750,
        "classANM_SPR::work_set",
        c_anm_spr::anm_spr_work_set_run
    ),
    port!(
        0x335950,
        "classANM_SPR::tex_data_set",
        c_anm_spr::anm_spr_tex_data_set_run
    ),
    port!(
        0x335970,
        "classANM_SPR::anm_data_set",
        c_anm_spr::anm_spr_anm_data_set_run
    ),
    port!(0x335ac0, "classANM_SPR::init", c_anm_spr::anm_spr_init_run),
    port!(
        0x336b40,
        "em40_calc_trajectory",
        em40::em40_calc_trajectory_run
    ),
    port!(
        0x337f50,
        "em40_emc_preset_func",
        em40::em40_emc_preset_func_run
    ),
    port!(
        0x33d080,
        "classSAVELOAD::decision_system_data",
        c_saveload::saveload_decision_system_data_run
    ),
    port!(
        0x33d620,
        "classSAVELOAD::create_system_data",
        c_saveload::saveload_create_system_data_run
    ),
    port!(
        0x33f330,
        "classSAVELOAD::icon_adr_set",
        c_saveload::saveload_icon_adr_set_run
    ),
    port!(
        0x33f360,
        "classSAVELOAD::result_error_check",
        c_saveload::saveload_result_error_check_run
    ),
    port!(
        0x344dd0,
        "classSAVELOAD::boot_error_check",
        c_saveload::saveload_boot_error_check_run
    ),
    port!(
        0x349380,
        "classPAUSE_MENU::exit",
        c_pause_menu::pause_menu_exit_run
    ),
    port!(
        0x34a900,
        "classPAUSE_MENU::init",
        c_pause_menu::pause_menu_init_run
    ),
    port!(
        0x34ab10,
        "classPAUSE_MENU::data_init",
        c_pause_menu::pause_menu_data_init_run
    ),
    port!(
        0x34d060,
        "em03_emc_preset_func",
        em03::em03_emc_preset_func_run
    ),
    port!(0x34ef10, "em03_play_mot", em03::em03_play_mot_run),
    port!(0x34f840, "ctrl11_init", ctrl11::ctrl11_init_run),
    port!(0x34f880, "em27_move", em27::em27_move_run),
    port!(
        0x350b30,
        "classBRIEFING_MEMO::exit",
        c_briefing_memo::briefing_memo_exit_run
    ),
    port!(0x350e60, "classQUEUE::Queue_set", c_queue::queue_set_run),
    port!(0x350f50, "classQUEUE::init", c_queue::queue_init_run),
];
