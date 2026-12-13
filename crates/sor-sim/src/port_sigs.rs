//! Declared signatures for `tools/port-check`, by original address.
//!
//! The decomp's `signatures.tsv` only says `ptr` for every pointer, so
//! functions that follow pointers trap on random data. Declare what the
//! pointers point at here (format in `port_check::sig::parse_decl`):
//!
//! ```text
//! (0x132b70, "float(f32[3]*, f32[3]*)"),
//! (0x12c530, "uint(zero[0x40]*)"),
//! ```
//!
//! Kinds: void int uint char uchar short ushort long ulong float ptr;
//! sized pointers f32[N]* data[N]* bytes[N]* zero[N]* (N bytes, N floats
//! for f32), `?` for sometimes-null, `noalias ` prefix to never alias
//! pointer arguments. This is test metadata only; the sim never reads it.

/// (address, declaration). Entries must parse; `cargo test -p port-check`
/// checks them.
pub static SIGNATURES: &[(u32, &str)] = &[
    // leaf1 (batch 1, 0x12c530..0x208b80). Mostly zeroed objects: these
    // functions chase pointers stored in the object, which trap on random
    // data; zeroed objects keep them null so every case runs. Counts and
    // indices are bounded where random values overrun a frame or loop past
    // the step limit.
    // get_left_space__9classHEAPFv
    (0x12c530, "uint(zero[0x800]*)"),
    // malloc__9classHEAPFUii
    (0x12c6c0, "uint(zero[0x800]*, uint, int)"),
    // Spline_init__FPiPiUi
    (0x130dc0, "void(data[0x800]*, data[0x800]*, int{0..62})"),
    // entry__12classPRIM_OTFPvUi
    (0x1378e0, "void(zero[0x800]*, bytes[0x800]*, uint)"),
    // entry__12classPRIM_OTFPv
    (0x137910, "void(zero[0x800]*, data[0x800]*)"),
    // mm__10classPRINTFssUsPCce (variadic; only the fixed arguments)
    (0x13c990, "int(ptr, short, short, ushort, ptr)"),
    // clear__12classPRIM_OTFv: OT table pointer (index byte 0x4ea14a is 0
    // in the boot image) points into the object, 1-64 entries
    (0x137930, "void(data[0x1000]*{0x0:u32=0x1000800..0x1000800, 0xc:u32=1..64})"),
    // Adj_scr_man_check_cnt_add__FP16classADJ_SCR_MANi
    (0x144760, "void(zero[0x800]*, int)"),
    // Adj_scr_man_check_cnt_get__FP16classADJ_SCR_MAN
    (0x1447a0, "int(zero[0x800]*)"),
    // classMD_SYS::tex_mover_entry / clut_change_entry: large manager
    // object (slot counter bounded), model whose part tables point to
    // small nested objects; part 0, texture id 0..3
    (0x149680, "void(zero[0x10800]*{0x10494:u8=0..15}, int{0..0}, int{0..3}, uint, data[0x10]*, data[0x100]*{0x78:ptr=data[0x80]*{0x34:u8=1..4}, 0x7c:ptr=data[0x40]*{0x14:ptr=data[0x40]*{0x0:ptr=data[0x10]*{0x2:u8=0..3}, 0x8:ptr=data[0x10]*{0x2:u8=0..3}, 0x10:ptr=data[0x10]*{0x2:u8=0..3}, 0x18:ptr=data[0x10]*{0x2:u8=0..3}}}, 0x8c:ptr=data[0x80]*{0xb:u8=0..12, 0xc:u8=0..12, 0x23:u8=0..12, 0x24:u8=0..12, 0x3b:u8=0..12, 0x3c:u8=0..12, 0x53:u8=0..12, 0x54:u8=0..12}})"),
    (0x1498f0, "void(zero[0x10800]*{0x10090:u8=0..15}, int{0..0}, int{0..3}, uint, uint, data[0x100]*{0x78:ptr=data[0x80]*{0x30:ptr=data[0x10]*{0x2:u8=0..3}}, 0x7c:ptr=data[0x40]*{0x1:u8=0..4, 0xc:ptr=data[0x20]*}, 0x8c:ptr=data[0x80]*})"),
    // parts_disp_change_set__10classMODELFv: part table (+0x78) and part
    // work (+0x7c) point back into the object, 1-4 parts
    (0x14dac0, "void(data[0x1000]*{0x68:u16=1..4, 0x78:u32=0x1000200..0x1000200, 0x7c:u32=0x1000600..0x1000600})"),
    // v_tag_chunk_trans_update__10classMODELFUi
    (0x14e290, "void(zero[0x800]*, uint)"),
    // parts_disp_set_alpha__10classMODELFfffi
    (0x14f580, "void(zero[0x800]*, float, float, float, int)"),
    // parts_disp_set_mid__10classMODELFffi
    (0x14fb10, "void(zero[0x800]*, float, float, int)"),
    // set_first_trans__10classMODELFP16MD_OBJ_FIRST_ENVUi
    (0x150fe0, "uchar(zero[0x800]*, zero[0x800]*, uint)"),
    // vertical_size_get__21classADJ_SCR_CYLINDERFPfPfi
    (0x1578c0, "void(zero[0x800]*, data[0x800]*, data[0x800]*, int)"),
    // vertical_size_set__21classADJ_SCR_CYLINDERFffi
    (0x1578f0, "void(zero[0x800]*, float, float, int)"),
    // gate_key_calc__12classADJ_SCRFv
    (0x157e80, "uint(zero[0x800]*)"),
    // rad_get__12classADJ_SCRFi: entry table (+0x1c) points into the object
    // (mixed data, denormal patterns included), entry 0..15 of 80 bytes
    (0x158380, "float(data[0x1000]*{0x1c:u32=0x1000100..0x1000100}, int{0..15})"),
    // rad_set__12classADJ_SCRFfi
    (0x1583b0, "void(zero[0x800]*, float, int)"),
    // prepare__12classADJ_SCRFv
    (0x158510, "void(zero[0x800]*)"),
    // search__12classMDR_MANFUcUcs
    (0x158660, "ptr(zero[0x800]*, uchar, uchar, short)"),
    // info_get_mot_event__12classMDR_MANFUc
    (0x1586d0, "void(zero[0x800]*, uchar)"),
    // info_get_mot__12classMDR_MANFUc
    (0x158760, "void(zero[0x800]*, uchar)"),
    // info_get_d__12classMDR_MANFP14classOBJ_MODELUcUcUc
    (0x1587e0, "int(zero[0x800]*, data[0x800]*, uchar, uchar, uchar)"),
    // info_get__12classMDR_MANFP14classOBJ_MODEL
    (0x158890, "int(zero[0x800]*, data[0x800]*)"),
    // list_search__13classWORK_MANFUcUcUcP13WORK_MAN_LIST
    (0x16e080, "ptr(zero[0x800]*, uchar, uchar, uchar, zero[0x800]*)"),
    // work_cond_check__13classWORK_MANFiUli
    (0x16e140, "int(zero[0x800]*, int, ulong, int)"),
    // work_num_get__13classWORK_MANFiUi
    (0x16e1d0, "int(zero[0x800]*, int, uint)"),
    // file_set_no_work_get__13classWORK_MANFiiUi
    (0x16e230, "ptr(zero[0x800]*, int, int, uint)"),
    // set_no_work_get__13classWORK_MANFiUi
    (0x16e2a0, "ptr(zero[0x800]*, int, uint)"),
    // rel_weapon_enable_check__12classHIT_MANFP8HIT_WORKP8HIT_WORK
    (0x1723c0, "int(zero[0x800]*, data[0x800]*, zero[0x800]*)"),
    // get_all_damage_attr__8classHITFv
    (0x1731c0, "ulong(zero[0x800]*)"),
    // efc_set_generator_pckt_polygon_init_common__27classEFC_SET_GENERATOR_MAINFP20EFC_PCKT_GEN_POLYGONUiUiUiUi
    (0x179770, "void(zero[0x800]*, data[0x800]*, uint, uint, uint, uint)"),
    // efc_set_stand_move_event__18classEFC_SET_STANDFv
    (0x180ba0, "void(zero[0x800]*)"),
    // efc_set_stand_move_area__18classEFC_SET_STANDFv
    (0x187e60, "void(zero[0x800]*)"),
    // efc_set_stand_move__18classEFC_SET_STANDFv
    (0x18f120, "void(zero[0x800]*)"),
    // efc0709_whip_light_core__16classEFC07_LIGHTFv
    (0x1a7970, "void(zero[0x800]*)"),
    // com_wep_motion_adrs_set__14classCHARACTERFv
    (0x1b7030, "void(zero[0x800]*)"),
    // efc0900_sand_smoke__10classEFC09Fv
    (0x1cf310, "void(zero[0x800]*)"),
    // door_check__12classACT_ATRFv
    (0x1d7b30, "ptr(zero[0x800]*)"),
    // mess_check__12classACT_ATRFv
    (0x1d7c80, "ptr(zero[0x800]*)"),
    // Dma_ot_init__FP5QWORDUi
    (0x1e8120, "void(zero[0x800]*, int{1..100})"),
    // entry_change__19classEFC_SYS_COMMONFUiiUc
    (0x1eb020, "void(zero[0x800]*, uint, int, uchar)"),
    // seq_pat_no_calc__11classEFFECTFUcUcUcUcUiUiP16EFC_PCKT_POLYGON
    (0x1f9410, "void(zero[0x800]*, uchar, uchar, uchar, uchar, uint, uint, data[0x800]*)"),
    // leaf4: classCOLOSSEUM team slots (team index is small).
    (0x36c6a0, "void(ptr, int{0..7}, ptr)"),
    (0x36c720, "void(ptr, int{0..7}, ptr)"),
    // decomp2rs: c_dispatch jump tables. The index byte is bounded to the
    // table length (consecutive function entries at the table address).
    (0x1a91b0, "void(data[0x40]*{0x16:u8=0..4})"),
    (0x2500e0, "void(data[0x40]*{0x16:u8=0..8})"),
    (0x2774e0, "void(data[0x40]*{0x16:u8=0..3})"),
    (0x29f7f0, "void(data[0x40]*{0x15:u8=0..3})"),
    (0x29f830, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x2a6990, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x2a69b0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x2a69f0, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x2efa60, "void(data[0x40]*{0x15:u8=0..7})"),
    (0x2efaa0, "void(data[0x40]*{0x14:u8=0..9})"),
    (0x2efb80, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x2efbc0, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x2f3ae0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x2f3b20, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x304590, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3045d0, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x30c990, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x30c9b0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x30c9f0, "void(data[0x40]*{0x14:u8=0..4})"),
    (0x323900, "void(data[0x40]*{0x15:u8=0..7})"),
    (0x323920, "void(data[0x40]*{0x15:u8=0..7})"),
    (0x323960, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x3241e0, "void(data[0x40]*{0x15:u8=0..3})"),
    (0x324200, "void(data[0x40]*{0x15:u8=0..3})"),
    (0x324240, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x328440, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x328480, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x328e40, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x328e80, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x329100, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x329140, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x329b30, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x329b70, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x3331f0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x333230, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x333420, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x333450, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x333490, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x3347e0, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x334a20, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x34f7e0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x34f820, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x34f860, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x3537a0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3537e0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x353800, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x353840, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x353d00, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x353e20, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x353e60, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x353e80, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x353ec0, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x3801f0, "void(data[0x740]*{0x739:u8=0..1})"),
    (0x3817e0, "void(data[0x740]*{0x739:u8=0..5})"),
    (0x382bd0, "void(data[0x740]*{0x739:u8=0..6})"),
    (0x383350, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383390, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3833b0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3833f0, "void(data[0x40]*{0x14:u8=0..9})"),
    (0x3834f0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383530, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383550, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383590, "void(data[0x40]*{0x14:u8=0..7})"),
    (0x383840, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383880, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3838a0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3838e0, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x383ce0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383d20, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383d40, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383d80, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x383f10, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383f50, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383f70, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x383fb0, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x386d30, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x386d70, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x386d90, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x386dd0, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x38a8f0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38a910, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38a950, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x38af90, "void(data[0x40]*{0x15:u8=0..3})"),
    (0x38afb0, "void(data[0x40]*{0x15:u8=0..3})"),
    (0x38afe0, "void(data[0x40]*{0x14:u8=0..8})"),
    (0x38b390, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38b3d0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38b3f0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38b430, "void(data[0x40]*{0x14:u8=0..6})"),
    (0x38c360, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38c410, "void(data[0x40]*{0x14:u8=0..4})"),
    (0x38c5e0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38c620, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38c640, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38c680, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x38c800, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38c840, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38c860, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38c8a0, "void(data[0x40]*{0x14:u8=0..6})"),
    (0x38c9c0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38ca00, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38ca20, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x38ca60, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x38f940, "void(data[0x740]*{0x739:u8=0..2})"),
    (0x391260, "void(data[0x740]*{0x739:u8=0..5})"),
    (0x391790, "void(data[0x740]*{0x739:u8=0..2})"),
    (0x395890, "void(data[0x740]*{0x739:u8=0..1})"),
    (0x396690, "void(data[0x740]*{0x739:u8=0..5})"),
    (0x3971e0, "void(data[0x740]*{0x739:u8=0..4})"),
    (0x399da0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x399de0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x399e00, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x399e40, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x39e220, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x39e260, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x39e280, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x39e2c0, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3a0290, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3a02d0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3a02f0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3a0330, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3a1f20, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3a1f60, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3a1f80, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3a1fc0, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x3a7190, "void(data[0x740]*{0x739:u8=0..8})"),
    (0x3a9c20, "void(data[0x740]*{0x739:u8=0..5})"),
    (0x3aa7b0, "void(data[0x740]*{0x739:u8=0..5})"),
    (0x3ab9f0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3abb00, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x3ae110, "void(data[0x740]*{0x739:u8=0..1})"),
    (0x3aeb20, "void(data[0x740]*{0x739:u8=0..0})"),
    (0x3af2d0, "void(data[0x740]*{0x739:u8=0..4})"),
    (0x3b9b00, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3b9b40, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3b9b60, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3b9ba0, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3bed70, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3c8e60, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3c8ea0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3c8ec0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3c8f00, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3c9130, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3c9170, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3c9190, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3c91d0, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x3d0e50, "void(data[0x740]*{0x738:u8=0..2})"),
    (0x3d1a30, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3d1a70, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3d1a90, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3d1ad0, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3d2060, "void(data[0x40]*{0x15:u8=0..3})"),
    (0x3d20a0, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x3d6990, "void(data[0x740]*{0x739:u8=0..8})"),
    (0x3d8130, "void(data[0x740]*{0x739:u8=0..10})"),
    (0x3d8850, "void(data[0x740]*{0x739:u8=0..3})"),
    (0x3dfdb0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3dfdf0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3dfe10, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3dfe50, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3e01a0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e01e0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e0200, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e0240, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3e05f0, "void(data[0x40]*{0x15:u8=0..1})"),
    (0x3e0630, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x3e4630, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e4670, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e4690, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e46d0, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3e4880, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e48a0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e48e0, "void(data[0x40]*{0x14:u8=0..2})"),
    (0x3e7390, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e73b0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e73f0, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x3e88c0, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e88f0, "void(data[0x40]*{0x14:u8=0..1})"),
    (0x3e9430, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3e9460, "void(data[0x40]*{0x14:u8=0..7})"),
    (0x3ea930, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3ea950, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3ea990, "void(data[0x40]*{0x14:u8=0..5})"),
    (0x3f08a0, "void(data[0x40]*{0x14:u8=0..6})"),
    (0x3f0a30, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3f0a50, "void(data[0x40]*{0x15:u8=0..2})"),
    (0x3f0a90, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x3f7670, "void(data[0x40]*{0x14:u8=0..3})"),
    (0x3fca10, "void(data[0x40]*{0x16:u8=0..1})"),
    (0x4001f0, "void(data[0x40]*{0x14:u8=0..10})"),
    (0x400310, "void(data[0x40]*{0x14:u8=0..8})"),
    // leaf2 begin
    (0x213ac0, "int(data[0x1000]*, data[0x1000]*)"),
    (0x219960, "ptr(zero[0x1000]*, zero[0x1000]*)"),
    (0x21edb0, "uchar(zero[0x1000]*, zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x220440, "uchar(zero[0x1000]*, zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x2207f0, "uchar(zero[0x1000]*, zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x220a00, "uchar(zero[0x1000]*, zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x221330, "void(zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x221630, "void(zero[0x1000]*, int{0..15}, int{0..15}, int{0..15})"),
    (0x2216c0, "void(zero[0x1000]*, int{0..15}, int{0..15}, int{0..15}, int{0..15})"),
    (0x2217f0, "void(zero[0x1000]*, int{0..15})"),
    (0x221830, "void(data[0x1000]*, int{0..15}, int{0..15})"),
    (0x221850, "void(zero[0x1000]*, int{0..15}, int{0..15}, int{0..15}, int{0..15}, int{0..15}, int{0..15}, int{0..15})"),
    (0x221960, "void(zero[0x1000]*, int{0..15}, ulong, int{0..15})"),
    (0x221a70, "int(zero[0x1000]*, int{0..15})"),
    (0x221b90, "void(zero[0x1000]*, zero[0x1000]*, zero[0x1000]*, int{0..15}, int{0..15})"),
    (0x221ee0, "void(zero[0x1000]*, uchar, zero[0x1000]*, char, float, float, float)"),
    (0x222230, "uchar(zero[0x1000]*, zero[0x1000]*)"),
    (0x222890, "void(zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x2228e0, "ptr(zero[0x1000]*, int{0..15})"),
    (0x222b40, "void(zero[0x1000]*, zero[0x1000]*, int{0..15}, float, int{0..15})"),
    (0x222d30, "void(zero[0x1000]*, int{0..15})"),
    (0x223a60, "void(zero[0x1000]*)"),
    (0x223a90, "void(zero[0x1000]*)"),
    (0x23c0f0, "void(zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x23ce70, "uint(zero[0x1000]*, int{0..15}, int{0..15})"),
    (0x23d620, "uint(zero[0x1000]*, int{0..15}, zero[0x1000]*)"),
    (0x23dde0, "uint(zero[0x1000]*, int{0..15}, int{0..15})"),
    (0x243100, "void(zero[0x1000]*, ulong, ulong)"),
    (0x25cff0, "int(data[0x1000]*, data[0x1000]*)"),
    (0x261db0, "int(data[0x1000]*, data[0x1000]*, short)"),
    (0x266f20, "int(zero[0x1000]*, zero[0x1000]*, short, short, float)"),
    (0x2671b0, "int(data[0x1000]*, data[0x1000]*, short, short, float)"),
    (0x268ad0, "void(zero[0x1000]*, int{0..15})"),
    (0x26b190, "ptr(zero[0x1000]*, int{0..15})"),
    (0x26b1f0, "ptr(zero[0x1000]*, int{0..15})"),
    (0x278110, "void(data[0x1000]*, data[0x1000]*, int{0..15})"),
    (0x27bf00, "void(zero[0x1000]*)"),
    (0x289970, "int(zero[0x1000]*, zero[0x1000]*, zero[0x1000]*, zero[0x1000]*)"),
    (0x28a120, "int(zero[0x1000]*, zero[0x1000]*, zero[0x1000]*, int{0..15})"),
    (0x226b20, "ptr(uint, data[16]*)"),
    (0x2896c0, "ptr(data[0x1000]*, int{-1..15}, int{0..15})"),
    (0x25b5e0, "void(ptr, ptr, int{0..4})"),
    // leaf2 end
    // decomp2rs: inputs no real caller produces are out of scope (project owner,
    // 2026-12-11: gameplay fidelity, not a byte match for its own sake).
    // classCHAIN::set_active: callers pass a C++ bool, 0 or 1.
    (0x3278a0, "void(ptr, uchar, bool)"),
    // em2e_bird_num_ck: type is 0..2; other values read uninitialised locals.
    (0x36f960, "char(data[0x40]*, int{0..2})"),
    // calc_mass_matrix: out, Ig and pos are always separate buffers.
    (0x32ddb0, "noalias void(f32[16]*, float, f32[3]*, f32[3]*)"),
    // leaf3 (batch 3): sharper inputs for functions the generic `ptr`
    // made inconclusive. Ranges come from the retail code (table lengths,
    // loop bounds, member offsets). A nested pointer the tester cannot aim
    // at valid data is held to 0 (`=0..0`): the original then reads and
    // writes low RAM, which covers fewer paths (weaker coverage, noted).
    // Jump-table tails `jr` through a table indexed by a2; the index is
    // bounded to the table's static length (consecutive handler entries).
    (0x2e9630, "void(ptr, ptr, int{0..0})"),
    (0x2e9730, "void(ptr, ptr, int{0..1})"),
    (0x3020a0, "void(ptr, ptr, int{0..3})"),
    (0x303ce0, "void(ptr, ptr, int{0..17})"),
    (0x30c590, "void(ptr, ptr, int{0..0})"),
    (0x30d050, "void(ptr, ptr, int{0..2})"),
    // hbCreateDecodeTables: limit/base/perm are Int32[258] (BZ_MAX_ALPHA_SIZE),
    // length is UChar[258]; code lengths 1..20, alphaSize <= 258.
    (0x2a3920, "noalias void(data[0x408]*, data[0x408]*, data[0x408]*, data[0x102]*, int{1..20}, int{1..20}, int{0..258})"),
    // manager_adr_get: list head held null (weak: empty-list path only).
    (0x2a75a0, "ptr(data[8]*{0:u32=0..0}, int, int, int)"),
    // ev_camera_sub: key table at base + data->offset (offset 0), up to 16
    // keys of 24 bytes (u16 frame, u16 type 0..3); frame at this+0x2a6.
    (0x2a7b80, "noalias void(data[0x2a8]*{0x2a6:u16=0..20}, data[0x10]*{8:u32=0..0, 0xc:u32=0..16}, data[0x180]*{0x0:u16=0..20, 0x2:u16=0..3, 0x18:u16=0..20, 0x1a:u16=0..3, 0x30:u16=0..20, 0x32:u16=0..3, 0x48:u16=0..20, 0x4a:u16=0..3, 0x60:u16=0..20, 0x62:u16=0..3, 0x78:u16=0..20, 0x7a:u16=0..3, 0x90:u16=0..20, 0x92:u16=0..3, 0xa8:u16=0..20, 0xaa:u16=0..3, 0xc0:u16=0..20, 0xc2:u16=0..3, 0xd8:u16=0..20, 0xda:u16=0..3, 0xf0:u16=0..20, 0xf2:u16=0..3, 0x108:u16=0..20, 0x10a:u16=0..3, 0x120:u16=0..20, 0x122:u16=0..3, 0x138:u16=0..20, 0x13a:u16=0..3, 0x150:u16=0..20, 0x152:u16=0..3, 0x168:u16=0..20, 0x16a:u16=0..3})"),
    // screfc_base: 16 headers at this+0x200*k (module pointer +0xc held
    // null; k >= 8 lie in the second arena, the base, whose +0xc is null
    // too); checksum over base->size (+6) words from +0x10.
    (0x2e2640, "noalias void(data[0x1000]*{0xc:u32=0..0, 0x20c:u32=0..0, 0x40c:u32=0..0, 0x60c:u32=0..0, 0x80c:u32=0..0, 0xa0c:u32=0..0, 0xc0c:u32=0..0, 0xe0c:u32=0..0}, data[0x44]*{6:u16=0..12, 0xc:u32=0..0})"),
    // remove: header module pointer (+0xc) held null (weak).
    (0x2e60e0, "noalias void(ptr, data[0x10]*{0xc:u32=0..0})"),
    // memory_release_check: one-node list (next held null), id 45 or not.
    (0x307db0, "noalias ptr(data[8]*, data[8]*{0:u8=44..46, 4:u32=0..0}?)"),
    // indicate_area_manage: count +8, table +0xc held null (weak).
    (0x316680, "void(data[0x10]*{8:i32=-1..8, 0xc:u32=0..0})"),
    // get_eye_parts_no: model pointer +0x10 held null (weak).
    (0x31b390, "uint(data[0x14]*{0x10:u32=0..0})"),
    // init_length: FCE pointer +0x14 held null; only the flag (+0x1d) == 0
    // path can run on it (the other reads header-relative offsets).
    (0x31b460, "void(data[0x30]*{0x14:u32=0..0, 0x1d:u8=0..0})"),
    // classCHAIN::set_state(CHAIN_STATE, int): bit flags at +0, shorts +4/+6.
    (0x327920, "void(data[8]*, uchar, int)"),
    // PHYSICS_get_total_vertex_num: parts (+0x78) and joints (+0x7c) held
    // null (weak); part count +0x68 bounded.
    (0x32c0e0, "uint(data[0x80]*{0x68:u16=0..64, 0x78:u32=0..0, 0x7c:u32=0..0}, uint)"),
    // classPHYSICS: rigid (+0x10) / joint (+0xc) arrays held null (weak).
    (0x32c2a0, "float(data[0x14]*{0x10:u32=0..0}, int{0..31})"),
    (0x32c2c0, "uchar(data[0x10]*{0xc:u32=0..0}, int{0..31}, data[16]*)"),
    (0x32c310, "void(data[0x10]*{0xc:u32=0..0}, int{0..31})"),
    // solve: 3x3 LU back-substitution, ip is a permutation of 0..2.
    (0x32d970, "noalias void(f32[9]*, f32[3]*, data[12]*{0:i32=0..2, 4:i32=0..2, 8:i32=0..2}, f32[3]*)"),
    // get_spr_gp_size: sprite header (+0) held null (weak: empty path).
    (0x334a40, "noalias int(data[0x500]*{0:u32=0..0}, data[16]*, uint, uint, int)"),
    // anm_data_set: header counts (+4 <= 310 clamp, +6 frames <= 32 group
    // slots); zero-filled so the per-sequence frame counts stay in RAM.
    (0x335970, "noalias int(data[0x5c0]*, zero[0x600]*{4:u16=0..310, 6:u16=16..32, 0xb:u8=0..0x30, 0x13:u8=0..0x30, 0x1b:u8=0..0x30, 0x23:u8=0..0x30, 0x2b:u8=0..0x30, 0x33:u8=0..0x30, 0x3b:u8=0..0x30, 0x43:u8=0..0x30, 0x4b:u8=0..0x30, 0x53:u8=0..0x30, 0x5b:u8=0..0x30, 0x63:u8=0..0x30, 0x6b:u8=0..0x30, 0x73:u8=0..0x30, 0x7b:u8=0..0x30, 0x83:u8=0..0x30}?)"),
    // Queue_set: count +0 (64 slots), head/tail links (+8, +0xc) held null.
    (0x350e60, "ptr(data[0x310]*{0:u32=0..70, 8:u32=0..0, 0xc:u32=0..0}, ptr)"),
    // handasm: shape_move_parts. One arena holds a whole model: two parts,
    // two meshes each, up to three keys and ten vertices per mesh (layout in
    // ports::handasm::model_base); vertex data and weights stay random.
    (
        0x221360,
        concat!(
            "void(data[0xc00]*{",
            "0x68:u16=0..2, ",
            "0x78:u32=0x1000100..0x1000100, ",
            "0x7c:u32=0x1000300..0x1000300, ",
            "0x130:u32=0x1000200..0x1000200, ",
            "0x134:u8=0..2, ",
            "0x180:u32=0x1000240..0x1000240, ",
            "0x184:u8=0..2, ",
            "0x204:u32=0x1000400..0x1000400, ",
            "0x218:u32=0x10002a8..0x10002a8, ",
            "0x220:u32=0x1000400..0x1000400, ",
            "0x244:u32=0x1000400..0x1000400, ",
            "0x258:u32=0x10002a8..0x10002a8, ",
            "0x260:u32=0x1000400..0x1000400, ",
            "0x2a0:u32=0..3, ",
            "0x2c0:u32=0x10005a0..0x10005a0, ",
            "0x2c4:u32=0x10005a0..0x10005a0, ",
            "0x2c8:u32=0x10005e0..0x10005e0, ",
            "0x2cc:u32=0x10005e0..0x10005e0, ",
            "0x314:u32=0x10002c0..0x10002c0, ",
            "0x38c:u32=0x1000600..0x1000600, ",
            "0x494:u32=0x10002c0..0x10002c0, ",
            "0x50c:u32=0x1000610..0x1000610, ",
            "0x5a0:u16=0..10, ",
            "0x5a4:u32=0x1000800..0x1000800, ",
            "0x5b8:u32=0x10005c0..0x10005c0, ",
            "0x5e0:u16=0..10, ",
            "0x5e4:u32=0x1000900..0x1000900, ",
            "0x5f8:u32=0x10005c0..0x10005c0, ",
            "0x5c0:u32=0x1000a00..0x1000a00, ",
            "0x5c4:u32=0x1000a80..0x1000a80, ",
            "0x5c8:u32=0x1000b00..0x1000b00, ",
            "0x5cc:u32=0x1000b80..0x1000b80",
            "}, int)"
        ),
    ),
    // handasm: classWATER_SURFACE::move. Eight grid buffers of 0x120 bytes in
    // the same arena; up to 3 rows of 3 quadwords (ports::handasm::water).
    (
        0x305530,
        concat!(
            "void(data[0xc00]*{",
            "0x2:u8=0..1, ",
            "0x234:u32=4..15, ",
            "0x238:u32=0..3, ",
            "0x23c:u32=4..12, ",
            "0x240:u32=0..5, ",
            "0x244:u32=0x1000300..0x1000300, ",
            "0x248:u32=0x1000420..0x1000420, ",
            "0x24c:u32=0x1000540..0x1000540, ",
            "0x250:u32=0x1000660..0x1000660, ",
            "0x254:u32=0x1000780..0x1000780, ",
            "0x258:u32=0x10008a0..0x10008a0, ",
            "0x25c:u32=0x10009c0..0x10009c0, ",
            "0x260:u32=0x1000ae0..0x1000ae0, ",
            "0x278:u32=0..1",
            "})"
        ),
    ),
    // handasm: newlib memcpy (called by classWATER_SURFACE::move). Aliased
    // cases copy within one arena, overlapping as the chunked loop allows.
    (0x125ba0, "ulong(data[0x100]*, data[0x100]*, int{0..0x100})"),
    // --- system batch (sor-platform thread) ---
    // func_100218: tail-jump thunk, passes its argument registers through
    (0x100218, "int(int, int, int, int, int, int, int, int)"),
    // main
    (0x133670, "void()"),
    // Rpc_package_Signal
    (0x147880, "void()"),
    // CpCreateEEComPublishThread(prio, stacksize)
    (0x147d10, "void(int, int)"),
    // CpCheckEE_IOPComEnd(com, mode): both commands at the range ends
    (0x148130, "int(int{0x100000..0x110000}, int)"),
    // CpSifDmaTransEEToIOP(src, dst, size, mod, mode)
    (0x1482b0, "int(uint, uint, uint, uint, uint)"),
    // CpCall_IOPSndDriver_3(command, data): command class in the switch range
    (0x1484c0, "uint(int{0..0x320000}, data[0x400]*)"),
    // CpCall_IOPSndDriver_2(command, data): command class in the switch range
    (0x148830, "uint(int{0..0x320000}, data[0x400]*)"),
    // CpCall_IOPSndDriver(command, data): command class in the switch range
    (0x148da0, "uint(int{0..0x320000}, data[0x400]*)"),
    // CpCreateEEComReceiveThread(prio, stacksize)
    (0x148e70, "void(int, int)"),
    // CpExchangeTransBuffer
    (0x148f40, "void()"),
    // CpMakeSnddrvInitStr(s, arg)
    (0x149290, "uchar(data[0x100]*, data[0x20]*)"),
    // Human_move_myself: pEm->mpCtrl set, task table index in range, hooks at function entries
    (0x256160, "void(data[0xc00]*{0xa00:ptr=data[0xc00]*{0x69c:ptr=data[0x10]*?, 0x62c:u32=0..4}, 0xa04:u32=0x255f30..0x255f30, 0xa14:u32=0..0, 0xa1c:u32=0x255f30..0x255f30})"),
    // main_loop__16classCREDIT_TASKFv: mode and step bytes in their switch ranges
    (0x3f85c0, "void(data[0x400]*{0x0:u8=0..2, 0x1:u8=0..3})"),
    // move__11classSCREFCFv: 16 works with priority < 18 and module links, bounded free counts
    (0x2e5460, "uint(data[0x7a00]*{0x1:u8=0..17, 0xc:ptr=data[0x10]*?, 0x201:u8=0..17, 0x20c:ptr=data[0x10]*?, 0x401:u8=0..17, 0x40c:ptr=data[0x10]*?, 0x601:u8=0..17, 0x60c:ptr=data[0x10]*?, 0x801:u8=0..17, 0x80c:ptr=data[0x10]*?, 0xa01:u8=0..17, 0xa0c:ptr=data[0x10]*?, 0xc01:u8=0..17, 0xc0c:ptr=data[0x10]*?, 0xe01:u8=0..17, 0xe0c:ptr=data[0x10]*?, 0x1001:u8=0..17, 0x100c:ptr=data[0x10]*?, 0x1201:u8=0..17, 0x120c:ptr=data[0x10]*?, 0x1401:u8=0..17, 0x140c:ptr=data[0x10]*?, 0x1601:u8=0..17, 0x160c:ptr=data[0x10]*?, 0x1801:u8=0..17, 0x180c:ptr=data[0x10]*?, 0x1a01:u8=0..17, 0x1a0c:ptr=data[0x10]*?, 0x1c01:u8=0..17, 0x1c0c:ptr=data[0x10]*?, 0x1e01:u8=0..17, 0x1e0c:ptr=data[0x10]*?, 0x7800:u32=0..16, 0x7804:u32=0..16})"),
    // CmsMpegNodata: stream flags end the wait loop after one pass
    (0x30ede0, "void(ptr, ptr, data[0x200]*{0xa:u16=8..31, 0x105:u8=0..7})"),
    // application_move__11classSCREFCFv: module links are objects or null, bounded free counts
    (0x2e6460, "uchar(data[0x7a00]*{0xc:ptr=data[0x10]*?, 0x20c:ptr=data[0x10]*?, 0x40c:ptr=data[0x10]*?, 0x60c:ptr=data[0x10]*?, 0x80c:ptr=data[0x10]*?, 0xa0c:ptr=data[0x10]*?, 0xc0c:ptr=data[0x10]*?, 0xe0c:ptr=data[0x10]*?, 0x100c:ptr=data[0x10]*?, 0x120c:ptr=data[0x10]*?, 0x140c:ptr=data[0x10]*?, 0x160c:ptr=data[0x10]*?, 0x180c:ptr=data[0x10]*?, 0x1a0c:ptr=data[0x10]*?, 0x1c0c:ptr=data[0x10]*?, 0x1e0c:ptr=data[0x10]*?, 0x7800:u32=0..16, 0x7804:u32=0..16, 0x7808:ptr=data[0x10]*?, 0x780c:ptr=data[0x10]*?, 0x7810:ptr=data[0x10]*?, 0x7814:ptr=data[0x10]*?, 0x7818:ptr=data[0x10]*?})"),
    // area0b7_main: pArea->work at 0x10 is an object
    (0x2d0620, "void(data[0x7a00]*{0x7820:u32=0..15, 0x7824:u32=0..0, 0x7828:u32=0..2, 0x782c:u32=0..3, 0x7830:ptr=data[0x100]*, 0x783c:ptr=data[0x4000]*, 0x7840:ptr=zero[0x400]*{0x8:ptr=data[0x1000]*, 0xe:u16=0..100}}, data[0x20]*{0x18:u32=0..16})"),
    (0x1a2fe0, "int(data[0x600]*{0xd0:ptr=data[0x100]*, 0xe0:ptr=data[0x400]*, 0x510:ptr=data[0x800]*}, int)"),
    (0x351550, "void(data[0x100]*{0x10:ptr=data[0x400]*}, int)"),
    // error_sub02__13classSAVELOADFv: state byte over its jump table
    (0x33fc10, "void(data[0x3400]*{0x4:u8=0..12})"),
    // save_sub02__13classSAVELOADFv: state byte over its switch
    (0x3420a0, "void(data[0x3400]*{0x2:u8=0..4})"),
    // boot_sub01__13classSAVELOADFv: state byte over its jump table
    (0x344f90, "void(data[0x3400]*{0x2:u8=0..9})"),
    // --- end system batch ---
    // --- system batch hand ports (sor-platform thread) ---
    // screfc_after_image: seeds the packet state, module pointer and scissor so
    // pkt_mark, pkt_open's close path and the final strip loop are reached.
    (
        0x2d8b40,
        "void(data[0x7a00]*{0x7820:u32=0..15, 0x7824:u32=0..0, 0x7828:u32=0..2, 0x782c:u32=0..3, 0x7830:ptr=data[0x100]*, 0x783c:ptr=data[0x4000]*, 0x7840:ptr=data[0x400]*{0xe:u16=0..100}?, 0x78c0:u32=0..500, 0x78c4:u32=0..500, 0x78c8:u32=0..300, 0x78d0:u32=0..0x3fff}, data[0x100]*)",
    ),
    // __ct__13classMATH_TBLFv: no entry in signatures.tsv; returns `this`
    (0x2affe0, "ptr(ptr)"),
    // em44_move_damage: mRno1 0..2; mpMotion is an object whose vtable is
    // classMOTION_SPLINE's (0x4b09f0), so the virtual calls reach game
    // functions
    (
        0x29f850,
        "uint(data[0x400]*{0x17:u8=0..2, 0x214:ptr=data[0x40]*{0x0:u32=0x4b09f0..0x4b09f0}})",
    ),
    // pl10_move_roll_taru: mRno0 over the jump table (and past it), mRno1
    // over its cases, m8/m9 inside the 3x6 joint table at 0x432c40,
    // mpJnt_mat, mpMotion_spline (classMOTION_SPLINE vtable), mpTarget with
    // its mpPhysics
    (
        0x282ad0,
        concat!(
            "uint(data[0x600]*{0x8:u8=0..2, 0x9:u8=0..5, 0x16:u8=0..6, 0x17:u8=0..3, ",
            "0xe0:ptr=data[0x4000]*, 0x21c:ptr=data[0x40]*{0x0:u32=0x4b09f0..0x4b09f0}, ",
            "0x514:ptr=data[0x300]*{0x234:ptr=data[0x40]*}})"
        ),
    ),
    // em23_special_berserk: m73b over both cases and past them; mpMotion
    // with the classMOTION_SPLINE vtable
    (
        0x3d55a0,
        "void(data[0x800]*{0x73b:u8=0..3, 0xe0:ptr=data[0x400]*, 0x21c:ptr=data[0x40]*{0x0:u32=0x4b09f0..0x4b09f0}})",
    ),
    // physics_jnt_enable (float form): pData->jnt_num 0..8, joints on both
    // sides of it
    (
        0x32c340,
        "void(data[0x40]*{0x0:ptr=data[0x80]*{0x6a:u16=0..8}}, int{0..9}, f32[4]*, float)",
    ),
    // physics_jnt_enable (vector form): as above, with the joint array
    // (0xa0 bytes each)
    (
        0x32c640,
        concat!(
            "void(data[0x40]*{0x0:ptr=data[0x80]*{0x6a:u16=0..8}, 0xc:ptr=data[0x600]*}, ",
            "int{0..9}, f32[4]*, f32[4]*)"
        ),
    ),
    // set_data__11classSCREFCFPUc: 16 works of 0x200 bytes (id at +0,
    // pModule at +0xc: two of them set, sometimes), the free-texture stack
    // counters, mModule[5] (the first set, sometimes); the buffer's version
    // byte around the 128..133 thresholds
    (
        0x2e5940,
        "void(data[0x7900]*{0x0:u8=0..20, 0xc:ptr=data[0x10]*?, 0x200:u8=0..20, 0x20c:u32=0..0, 0x400:u8=0..20, 0x40c:u32=0..0, 0x600:u8=0..20, 0x60c:ptr=data[0x10]*?, 0x800:u8=0..20, 0x80c:u32=0..0, 0xa00:u8=0..20, 0xa0c:u32=0..0, 0xc00:u8=0..20, 0xc0c:u32=0..0, 0xe00:u8=0..20, 0xe0c:u32=0..0, 0x1000:u8=0..20, 0x100c:u32=0..0, 0x1200:u8=0..20, 0x120c:u32=0..0, 0x1400:u8=0..20, 0x140c:u32=0..0, 0x1600:u8=0..20, 0x160c:u32=0..0, 0x1800:u8=0..20, 0x180c:u32=0..0, 0x1a00:u8=0..20, 0x1a0c:u32=0..0, 0x1c00:u8=0..20, 0x1c0c:u32=0..0, 0x1e00:u8=0..20, 0x1e0c:u32=0..0, 0x7800:u32=0..32, 0x7804:u32=0..32, 0x7808:ptr=data[0x10]*?, 0x780c:u32=0..0, 0x7810:u32=0..0, 0x7814:u32=0..0, 0x7818:u32=0..0}, data[0x100]*{0x0:u8=126..134})",
    ),
    // om80_child_door_set: the object's group/id/type bytes are the
    // arguments of the isolated classWORK_MAN::malloc, whose answer is
    // derived from them. Random bytes make it answer a non-pointer (the
    // original then faults on the first store), so they are held at one
    // triple for which it answers null: the whole body still runs (the
    // game does not return on a failed malloc) and is compared, with the
    // child's stores landing at address 0 on both sides. 0x2 also indexes
    // the tables at 0x459e70 / 0x45a370 (entry 1 is in range).
    (
        0x2992a0,
        "void(data[0x800]*{0x2:u8=1..1, 0x3:u8=0..0, 0x4:u8=2..2})",
    ),
    // --- system batch task loops (stop at classTASK::sleep) ---
    (0x1405c0, "void() stop{0x12e190}"),
    (0x144150, "void() stop{0x12e190}"),
    (0x21a7b0, "void() stop{0x12e190}"),
    (0x21e950, "void() stop{0x12e190}"),
    (0x2987c0, "void() stop{0x12e190}"),
    (0x2ed3c0, "void() stop{0x12e190}"),
    (0x2ee6e0, "void() stop{0x12e190}"),
    (0x2f72b0, "void() stop{0x12e190}"),
    (0x2f8060, "void() stop{0x12e190}"),
    (0x309850, "void() stop{0x12e190}"),
    (0x30e3b0, "void() stop{0x12e190}"),
    (0x3118d0, "void() stop{0x12e190}"),
    (0x32c080, "void() stop{0x12e190}"),
    (0x336a90, "void() stop{0x12e190}"),
    (0x348bd0, "void() stop{0x12e190}"),
    (0x3641e0, "void() stop{0x12e190}"),
    (0x3dda90, "void() stop{0x12e190}"),
    (0x3f7220, "void() stop{0x12e190}"),
    (0x3f87c0, "void() stop{0x12e190}"),
    (0x3fc430, "void() stop{0x12e190}"),
    // --- system batch pending (sor-platform thread) ---
    // _CpEEComPublishThread: one wake-up of the thread, ring indices (read
    // 0x4b1bc4, write 0x4b1bc0) inside the 32-entry ring. Ring empty: ends at
    // the SignalSema (0x10ed00). Ring not empty: sceSifCheckStatRpc is not a
    // game function, so the responder answers it with one constant (busy), and
    // the run ends at the DeleteSema (0x10ecf0) that closes one CpDelayThread
    // round; the command switch behind it is not reached.
    (0x1478b0, "void(ptr) global{0x4b1bc0:i8=0..31, 0x4b1bc4:i8=0..31} stop{0x10ed00, 0x10ecf0}"),
    // CpEEInit_RpcClient: three bind loops, each waiting for its client's
    // `serve` word (0x4c91f4, 0x4c9224, 0x4c9254). Seeded both ways: a served
    // client lets the loop fall through, an unserved one ends the run at the
    // DeleteSema (0x10ecf0) that closes the first CpDelayThread round.
    (
        0x148fc0,
        "void() global{0x4c91f4:u32=0..1, 0x4c9224:u32=0..1, 0x4c9254:u32=0..1} stop{0x10ecf0}",
    ),
    // movie_play_wait: early return on a negative movie number; each wait loop
    // ends the run at its classTASK::sleep.
    (0x141f10, "void(ptr) global{0x4be2de:i16=-1..1} stop{0x12e190}"),
    // task_exit: exit mode (0x4be2f8) and sub mode (0x4be2f9) over every case
    // and past them, scene number sign, player kind nibble, the two restart
    // area words; modes that wait for the BGM fade end at classTASK::sleep.
    (
        0x143020,
        "void(data[0x10]*) global{0x4be2f8:u8=0..15, 0x4be2f9:u8=0..11, 0x4be2e4:i16=-1..1, 0x4be338:u16=0..0xff, 0x554d2c:i16=-1..1, 0x5539cc:i16=-1..1} stop{0x12e190}",
    ),
    // Dvd_task_main: one round of the thread loop, ends at SleepThread
    // (0x10ec00); the DVD semaphore id (0x524658) is seeded both signs.
    (0x281e60, "void() global{0x524658:i32=-1..1} stop{0x10ec00}"),
    // Dvd_part_load_sub: the load handle (0x4be2d0) is an object whose busy
    // byte (+0xa) and stream state (+4 -> +2, or no stream) take every value
    // the code tests; the name table (0x524140) is real for the indexed path.
    // A busy handle ends the run at classTASK::sleep, an unfinished load at the
    // SignalSema (0x10ed00) that closes one round of the wait.
    (
        0x281c30,
        "void(int{-1..15}, ptr, uint, uint, ptr, uchar) global{0x4be2d0:ptr=data[0x40]*{0xa:u8=0..1, 0x4:ptr=data[0x10]*{0x2:i8=-1..4}?}, 0x524140:ptr=data[0x40]*, 0x524660:u8=2..4} stop{0x12e190, 0x10ed00}",
    ),
    // classSYSTEM::init: PARTIAL. Compared from entry to the first
    // sceCdDiskReady-style poll (0x1183c0, a Sony routine the responder answers
    // with one constant, so the poll never ends); the part behind it is not.
    (0x1e9430, "void(ptr) stop{0x1183c0}"),
    // classVRAM::tex_trans_set(FRAME_INFO*, _TEX_INFO_HEAD*): the head's +0x10
    // is a pointer (its +8 is read)
    (0x12ee10, "int(ptr, data[0x40]*, data[0x20]*{0x10:ptr=data[0x10]*})"),
    // classGAME_TASK::task_init: the object is 0x4500 bytes. The event-table
    // scan compares the save's event counter (0x552b30) with each entry; a
    // counter >= 0 walks on until Search_event_prc_tbl_d answers null, which
    // the responder never does (those cases trap when its arenas run out), a
    // negative one leaves the scan at the first entry.
    (
        0x143dd0,
        "void(zero[0x4600]*) global{0x552b30:i16=-3..1, 0x4be2ee:u16=0..0x40, 0x4be2e8:u16=0..0x40}",
    ),
    // classPLAYER::player_init: +0xc indexes a byte table at gp-0x7fc0. Stays
    // inconclusive: __nw (0x226b20) has no signatures.tsv entry, so the
    // responder answers it with a small constant and the original stores the
    // vtable through that. With a `ptr` entry for __nw every case matches.
    (0x14d2a0, "void(data[0x800]*{0xc:u32=0..15}, int, int, int, data[0x10]*)"),
    // Cms_SysReset: the free-buffer count (0x4b1ce4) indexes the buffer table at
    // 0x524920; a count of 0 is the retail `break` (those cases trap).
    (
        0x281730,
        "void(int, int, int, int) global{0x4b1ce4:i32=0..4, 0x524920:ptr=data[0x10]*, 0x524924:ptr=data[0x10]*, 0x524928:ptr=data[0x10]*, 0x52492c:ptr=data[0x10]*}",
    ),
    // classGAMEOVER_TASK::move_direct: step (+2) over its five cases and past
    // them. Stays inconclusive: packet_malloc (0x1e8f00) is `void` in
    // signatures.tsv, so the responder answers it with a non-pointer and the
    // original builds its packet through that. With `ptr` every case matches.
    (0x2f5f30, "void(data[0x40]*{0x2:u8=0..5})"),
    // classWATER::move: +4 heads the release list (node: +4 next, +8 heap),
    // zero, one or two nodes long
    (0x307b80, "void(data[0x10]*{0x4:ptr=data[0x10]*{0x4:ptr=data[0x10]*{0x4:u32=0..0}?}?})"),
    // classWATER_SURFACE::array_resize: grid size (+0x28, +0x2a) small enough
    // for the new arrays to fit an answer arena, layer count (+3) 0..4, every
    // old array (+0x244..+0x274) a block or null. Stays inconclusive:
    // classHEAP::malloc (0x12c6c0) is `uint` in signatures.tsv, so the
    // responder answers it with a non-pointer and only its null answers
    // compare. With `ptr` the cases that run all match.
    (
        0x307300,
        "uint(data[0x280]*{0x3:i8=0..4, 0x28:u16=0..40, 0x2a:u16=0..40, 0x244:ptr=data[0x40]*?, 0x248:ptr=data[0x40]*?, 0x24c:ptr=data[0x40]*?, 0x250:ptr=data[0x40]*?, 0x254:ptr=data[0x40]*?, 0x258:ptr=data[0x40]*?, 0x25c:ptr=data[0x40]*?, 0x260:ptr=data[0x40]*?, 0x264:ptr=data[0x40]*?, 0x268:ptr=data[0x40]*?, 0x26c:ptr=data[0x40]*?, 0x270:ptr=data[0x40]*?, 0x274:ptr=data[0x40]*?})",
    ),
    // classMISSION_DEMO_TASK::move_main: cut (+8) over every state, the image
    // list (+0x10; node: +0 status, +2 delete mark, +0x28 back, +0x2c next)
    // empty, one or two nodes (back links null: a field cannot point back),
    // pause bit 0x800000 of 0x4ea170 both ways. The states that create an
    // image trap: classHEAP::malloc is `uint` in signatures.tsv.
    (
        0x2ec630,
        "void(data[0x40]*{0x8:u8=0..0x9f, 0x10:ptr=data[0x30]*{0x0:u8=0..1, 0x2:u8=0xfe..0xff, 0x28:u32=0..0, 0x2c:ptr=data[0x30]*{0x0:u8=0..1, 0x28:u32=0..0, 0x2c:u32=0..0}?}?}) global{0x4ea170:u32=0x7fffff..0x800000}",
    ),
    // classSCREFC::rgb_to_alpha: the open GIF packet (regs +0x7820, nreg
    // +0x7828, flg +0x782c, pTag +0x7830, pCur +0x783c) in every state
    // pkt_open tests, real packet buffers, scissor (+0x78c8) and the frame
    // size bounded so the strip loops end; mode 1, 2 and others.
    (
        0x2bd0e0,
        "void(data[0x7a00]*{0x7820:u32=0..0xe, 0x7824:u32=0..0, 0x7828:u32=0..2, 0x782c:u32=0..2, 0x7830:ptr=data[0x4000]*, 0x783c:ptr=data[0x8000]*, 0x78c8:u32=0..0x280}, uint, uint, int{0..640}, int{0..448}, int{0..3})",
    ),
    // classSCREFC::apply_effect: work header (id past the 24 effects, attr
    // bits, data_size words of data at +0x10, hashcode, module or none); the
    // free lists (+0x7400/+0x7600, counts +0x7800/+0x7804) with room, frame
    // (+0x7848) 0..1, the pre-pass flags.
    (
        0x2e4960,
        "uint(data[0x7a00]*{0x7800:u32=0..0x7f, 0x7804:u32=0..0x7f, 0x7844:u8=0..1, 0x7846:u8=0..1, 0x7848:u32=0..1}, data[0x420]*{0x0:u8=0..24, 0x4:u16=0..0xffff, 0x6:u16=0..0x100, 0x8:u32=0..1, 0xc:ptr=data[0x400]*?})",
    ),
    // --- end system batch hand ports ---
    // --- pointer members inferred by `port-check --infer` (2026-12-11) and checked by it at 1000 cases:
    // each only declares which argument members hold pointers.
    // ---- Not verified before, verified at 1000 cases with this signature: 133 ports
    // trans_mm__10classPRINTFPUcssP8PRINT_WK: inferred by port-check --infer (arg1 member 0x4 is a pointer (0x100 bytes); arg1->0x4 member 0x4 is a pointer (0x100 bytes)); original traps 41/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x13c9b0, "char(ptr, data[0x100]*{0x4:ptr=data[0x100]*{0x4:ptr=ptr}}, short, short, ptr)"),
    // trans_ss__10classPRINTFPUcssP8PRINT_WK: inferred by port-check --infer (arg1 member 0x4 is a pointer (0x100 bytes); arg1->0x4 member 0x4 is a pointer (0x100 bytes)); original traps 37/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x13cc00, "char(ptr, data[0x100]*{0x4:ptr=data[0x100]*{0x4:ptr=ptr}}, short, short, ptr)"),
    // parts_color_change__10classMODELFUii: inferred by port-check --infer (arg0 member 0x78 is a pointer (0x100 bytes)); original traps 38/64 -> 24/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 598 passed, 0 failed, 402 trapped]
    (0x14d950, "void(data[0x100]*{0x78:ptr=ptr}, uint, int)"),
    // set_parts_disp_control__10classMODELFUcUcUc: inferred by port-check --infer (arg0 member 0x78 is a pointer (0x100 bytes); arg0->0x78 member 0x8 is a pointer (0x100 bytes)); original traps 44/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x14df60, "void(data[0x100]*{0x78:ptr=data[0x100]*{0x8:ptr=ptr}}, uchar, uchar)"),
    // offset_calc__12classADJ_SCRFPfPf: inferred by port-check --infer (arg0 member 0x4 is a pointer (0x100 bytes)); original traps 40/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x157da0, "void(data[0x100]*{0x4:ptr=ptr}, ptr, ptr)"),
    // info_create__12classMDR_MANFUcUcUcUc: inferred by port-check --infer (arg0 member 0x4 is a pointer (0x100 bytes)); original traps 28/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x158960, "ptr(data[0x100]*{0x4:ptr=ptr}, uchar, uchar, uchar, uchar)"),
    // hit_check_main__12classHIT_MANFP12HIT_WORK_QUEP12HIT_WORK_QUE: inferred by port-check --infer (arg1 member 0x4 is a pointer (0x100 bytes); arg2 member 0x4 is a pointer (0x100 bytes); arg0 member 0x4 is a pointer (0x100 bytes)); original traps 62/64 -> 2/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 983 passed, 0 failed, 17 trapped]
    (0x172550, "int(data[0x100]*{0x4:ptr=ptr}, data[0x100]*{0x4:ptr=ptr}, data[0x100]*{0x4:ptr=ptr})"),
    // calc_efc_set_path_ofs__FP18EFC_SET_PATH_PARAMPsPf: inferred by port-check --infer (arg0 member 0xc is a pointer (0x100 bytes)); original traps 49/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1771c0, "void(data[0x100]*{0xc:ptr=ptr}, ptr, ptr)"),
    // set_color_animation__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x177830, "void(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_generator_sub_init_common__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUiUiUiUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x178580, "int(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr}, uint, uint, uint, uint)"),
    // get_color_animation__21classEFC_SET_PARTICLEFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 44/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1788d0, "void(data[0x100]*{0x90:ptr=ptr})"),
    // set_color_animation__20classEFC_SET_POLYGONFUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x178aa0, "void(data[0x100]*{0x90:ptr=ptr}, uint)"),
    // get_color_animation__27classEFC_SET_GENERATOR_MAINFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 47/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x178b20, "void(data[0x100]*{0x90:ptr=ptr})"),
    // efc_set_generator_main_init__27classEFC_SET_GENERATOR_MAINFP22EFC_SET_DATA_GENERATOR: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x330 bytes)); original traps 46/64 -> 25/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 565 passed, 0 failed, 435 trapped]
    (0x179b70, "void(data[0x100]*{0x18:ptr=data[0x330]*}, ptr)"),
    // set_color_animation__18classEFC_SET_STANDFUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x179d70, "void(data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_path_gen_sub_init_event__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17a0d0, "void(ptr, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_kfrm_gen_sub_init_event__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes)); original traps 40/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17aa20, "void(ptr, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_generator_sub_calc_event__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 52/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17b2f0, "void(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_generator_sub_init_event__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAIN: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 36/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17b7c0, "void(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr})"),
    // efc_set_polygon_move_event__20classEFC_SET_POLYGONFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0xa4 is a pointer (0x310 bytes)); original traps 47/64 -> 7/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 866 passed, 0 failed, 134 trapped]
    (0x17cc90, "void(data[0x100]*{0x90:ptr=ptr, 0xa4:ptr=data[0x310]*})"),
    // efc_set_path_mass_polygon_init_event__27classEFC_SET_GENERATOR_MAINFP26EFC_PCKT_PATH_MASS_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 50/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17d4e0, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_kfrm_mass_polygon_init_event__27classEFC_SET_GENERATOR_MAINFP26EFC_PCKT_KFRM_MASS_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 45/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17de10, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_pckt_gen_polygon_calc_event__27classEFC_SET_GENERATOR_MAINFP20EFC_PCKT_GEN_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17e6b0, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_pckt_gen_polygon_init_event__27classEFC_SET_GENERATOR_MAINFP20EFC_PCKT_GEN_POLYGON: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 39/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x17ebc0, "void(data[0x100]*{0x90:ptr=ptr}, ptr)"),
    // efc_set_polyline_move_event__18classEFC_SET_STANDFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0x38 is a pointer (0x100 bytes); arg0 member 0x9c is a pointer (0x3c0 bytes); arg0->0x38 member 0x4 is a pointer (0x100 bytes)); original traps 50/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1800b0, "void(data[0x100]*{0x38:ptr=data[0x100]*{0x4:ptr=ptr}, 0x90:ptr=ptr, 0x9c:ptr=data[0x3c0]*})"),
    // efc_set_path_gen_sub_init_area__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes)); original traps 39/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x181390, "void(ptr, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_kfrm_gen_sub_init_area__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes)); original traps 37/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x181ce0, "void(ptr, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_generator_sub_calc_area__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 44/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1825b0, "void(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_generator_sub_init_area__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAIN: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 40/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x182a80, "void(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr})"),
    // efc_set_polygon_move_area__20classEFC_SET_POLYGONFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0xa4 is a pointer (0x3b0 bytes); arg0 member 0x40 is a pointer (0x100 bytes); arg0 member 0x38 is a pointer (0x100 bytes)); original traps 55/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x183f50, "void(data[0x100]*{0x38:ptr=ptr, 0x40:ptr=ptr, 0x90:ptr=ptr, 0xa4:ptr=data[0x3b0]*})"),
    // efc_set_path_mass_polygon_init_area__27classEFC_SET_GENERATOR_MAINFP26EFC_PCKT_PATH_MASS_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1847a0, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_kfrm_mass_polygon_init_area__27classEFC_SET_GENERATOR_MAINFP26EFC_PCKT_KFRM_MASS_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 43/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1850d0, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_pckt_gen_polygon_calc_area__27classEFC_SET_GENERATOR_MAINFP20EFC_PCKT_GEN_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x185970, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_pckt_gen_polygon_init_area__27classEFC_SET_GENERATOR_MAINFP20EFC_PCKT_GEN_POLYGON: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x185e80, "void(data[0x100]*{0x90:ptr=ptr}, ptr)"),
    // efc_set_polyline_move_area__18classEFC_SET_STANDFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0x38 is a pointer (0x100 bytes); arg0 member 0x9c is a pointer (0x410 bytes)); original traps 54/64 -> 22/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 661 passed, 0 failed, 339 trapped]
    (0x187370, "void(data[0x100]*{0x38:ptr=ptr, 0x90:ptr=ptr, 0x9c:ptr=data[0x410]*})"),
    // efc_set_path_gen_sub_init__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes)); original traps 41/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x188650, "void(ptr, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_kfrm_gen_sub_init__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes)); original traps 38/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x188fa0, "void(ptr, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_generator_sub_calc__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAINUi: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x189870, "void(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr}, uint)"),
    // efc_set_generator_sub_init__26classEFC_SET_GENERATOR_SUBFP27classEFC_SET_GENERATOR_MAIN: inferred by port-check --infer (arg1 member 0x90 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes)); original traps 36/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x189d40, "void(data[0x100]*{0x90:ptr=ptr}, data[0x100]*{0x90:ptr=ptr})"),
    // efc_set_polygon_move__20classEFC_SET_POLYGONFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0xa4 is a pointer (0x3b0 bytes)); original traps 47/64 -> 8/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 855 passed, 0 failed, 145 trapped]
    (0x18b210, "void(data[0x100]*{0x90:ptr=ptr, 0xa4:ptr=data[0x3b0]*})"),
    // efc_set_path_mass_polygon_init__27classEFC_SET_GENERATOR_MAINFP26EFC_PCKT_PATH_MASS_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x18ba60, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_kfrm_mass_polygon_init__27classEFC_SET_GENERATOR_MAINFP26EFC_PCKT_KFRM_MASS_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 43/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x18c390, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_pckt_gen_polygon_calc__27classEFC_SET_GENERATOR_MAINFP20EFC_PCKT_GEN_POLYGONUi: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 51/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x18cc30, "void(data[0x100]*{0x90:ptr=ptr}, ptr, uint)"),
    // efc_set_pckt_gen_polygon_init__27classEFC_SET_GENERATOR_MAINFP20EFC_PCKT_GEN_POLYGON: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes)); original traps 47/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x18d140, "void(data[0x100]*{0x90:ptr=ptr}, ptr)"),
    // efc_set_polyline_move__18classEFC_SET_STANDFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0x38 is a pointer (0x100 bytes); arg0 member 0x9c is a pointer (0x310 bytes)); original traps 55/64 -> 16/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 632 passed, 0 failed, 368 trapped]
    (0x18e630, "void(data[0x100]*{0x38:ptr=ptr, 0x90:ptr=ptr, 0x9c:ptr=data[0x310]*})"),
    // calc_efc_con_set_pos__FP11classEFFECTUcUcPf: inferred by port-check --infer (arg0 member 0x40 is a pointer (0x100 bytes); arg0->0x40 member 0xe0 is a pointer (0x190 bytes)); original traps 39/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x190e90, "int(data[0x100]*{0x40:ptr=data[0x100]*{0xe0:ptr=data[0x190]*}}, uchar, uchar, ptr)"),
    // efc0510_blood_mouth3__10classEFC05Fv: inferred by port-check --infer (arg0 member 0x38 is a pointer (0x100 bytes); arg0->0x38 member 0x4 is a pointer (0xea0 bytes)); original traps 49/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1960c0, "void(data[0x100]*{0x38:ptr=data[0x100]*{0x4:ptr=data[0xea0]*}})"),
    // efc050d_blood_whip_init__10classEFC05FP14classCHARACTERP11classWEAPONUi: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes)); original traps 47/64 -> 26/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 523 passed, 0 failed, 477 trapped]
    (0x196350, "void(data[0x100]*{0x18:ptr=ptr}, ptr, ptr, uint)"),
    // efc0502_blood_earth_init__10classEFC05FP10classEFC05: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes)); original traps 50/64 -> 30/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 557 passed, 0 failed, 443 trapped]
    (0x196750, "void(data[0x100]*{0x18:ptr=ptr}, ptr)"),
    // efc0501_blood_smoke_init__10classEFC05FP14classCHARACTERP11classWEAPONUi: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes)); original traps 46/64 -> 32/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 559 passed, 0 failed, 441 trapped]
    (0x196990, "void(data[0x100]*{0x18:ptr=ptr}, ptr, ptr, uint)"),
    // efc0708_whip_light_control__16classEFC07_LIGHTFv: inferred by port-check --infer (arg0 member 0x40 is a pointer (0x100 bytes); arg0 member 0x44 is a pointer (0x100 bytes); arg0->0x44 member 0xe0 is a pointer (0x100 bytes)); original traps 35/64 -> 6/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 923 passed, 0 failed, 77 trapped]
    (0x1a7a80, "void(data[0x100]*{0x40:ptr=ptr, 0x44:ptr=data[0x100]*{0xe0:ptr=ptr}})"),
    // efc0702_normal_obj_blur__15classEFC07_BLURFv: inferred by port-check --infer (arg0 member 0x40 is a pointer (0x340 bytes)); original traps 52/64 -> 10/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 756 passed, 0 failed, 244 trapped]
    (0x1a7ea0, "void(data[0x100]*{0x40:ptr=data[0x340]*})"),
    // efc0701_special_weapon_blur__15classEFC07_BLURFv: inferred by port-check --infer (arg0 member 0x40 is a pointer (0x100 bytes); arg0 member 0x44 is a pointer (0x100 bytes); arg0->0x44 member 0xe0 is a pointer (0x100 bytes)); original traps 56/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1a8250, "void(data[0x100]*{0x40:ptr=ptr, 0x44:ptr=data[0x100]*{0xe0:ptr=ptr}})"),
    // efc0700_normal_weapon_blur__15classEFC07_BLURFv: inferred by port-check --infer (arg0 member 0x44 is a pointer (0x100 bytes)); original traps 45/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1a86f0, "void(data[0x100]*{0x44:ptr=ptr})"),
    // om00_move__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x2a0 bytes)); original traps 45/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1cc8f0, "void(data[0x100]*{0xd0:ptr=data[0x2a0]*})"),
    // efc0901_halbert_init__10classEFC09FPf: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes); arg0 member 0x44 is a pointer (0x100 bytes)); original traps 60/64 -> 28/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 530 passed, 0 failed, 470 trapped]
    (0x1cf130, "void(data[0x100]*{0x18:ptr=ptr, 0x44:ptr=ptr}, ptr)"),
    // efc0d01_cloud_piece__10classEFC0DFv: inferred by port-check --infer (arg0 member 0x38 is a pointer (0x100 bytes); arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0x18 is a pointer (0x100 bytes); arg0 member 0x1c is a pointer (0x100 bytes)); original traps 37/64 -> 12/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 877 passed, 0 failed, 123 trapped]
    (0x1cfd20, "void(data[0x100]*{0x18:ptr=ptr, 0x1c:ptr=ptr, 0x38:ptr=ptr, 0x90:ptr=ptr})"),
    // hit_dir_check_sub__12classACT_ATRFP13ACT_ATR_PARAMPfsi: inferred by port-check --infer (arg1 member 0x10 is a pointer (0x100 bytes); arg0 member 0x10 is a pointer (0x100 bytes)); original traps 38/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1d72f0, "float(data[0x100]*{0x10:ptr=ptr}, data[0x100]*{0x10:ptr=ptr}, ptr, short, int)"),
    // close__19classEFC_SYS_COMMONFP13classEFC_WORK: inferred by port-check --infer (arg1 member 0x8 is a pointer (0x100 bytes); arg1 member 0xc is a pointer (0x100 bytes); arg0 member 0x6c is a pointer (0x100 bytes); arg0 member 0x8 is a pointer (0x100 bytes); arg0 member 0xc is a pointer (0x100 bytes)); original traps 61/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x1eaf40, "ptr(data[0x100]*{0x8:ptr=ptr, 0xc:ptr=ptr, 0x6c:ptr=ptr}, data[0x100]*{0x8:ptr=ptr, 0xc:ptr=ptr})"),
    // quit__19classEFC_SYS_COMMONFUii: inferred by port-check --infer (arg0 member 0x60 is a pointer (0x100 bytes)); original traps 34/64 -> 25/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 540 passed, 0 failed, 460 trapped]
    (0x1eb160, "void(data[0x100]*{0x60:ptr=ptr}, uint, int)"),
    // entry0d_extra_ring_strip__11classEFFECTFv: inferred by port-check --infer (arg0 member 0x38 is a pointer (0x100 bytes); arg0 member 0x18 is a pointer (0x100 bytes); arg0 member 0x1c is a pointer (0x100 bytes)); original traps 55/64 -> 27/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 563 passed, 0 failed, 437 trapped]
    (0x1f1ed0, "void(data[0x100]*{0x18:ptr=ptr, 0x1c:ptr=ptr, 0x38:ptr=ptr})"),
    // entry06_divide_polygon__11classEFFECTFv: inferred by port-check --infer (arg0 member 0x14 is a pointer (0x100 bytes); arg0 member 0x18 is a pointer (0x100 bytes); arg0 member 0x1c is a pointer (0x100 bytes)); original traps 33/64 -> 11/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 672 passed, 0 failed, 328 trapped]
    (0x1f4f40, "void(data[0x100]*{0x14:ptr=ptr, 0x18:ptr=ptr, 0x1c:ptr=ptr})"),
    // entry01_rotate__11classEFFECTFv: inferred by port-check --infer (arg0 member 0x1c is a pointer (0x100 bytes); arg0 member 0x18 is a pointer (0x100 bytes)); original traps 54/64 -> 18/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 682 passed, 0 failed, 318 trapped]
    (0x1f9070, "void(data[0x100]*{0x18:ptr=ptr, 0x1c:ptr=ptr})"),
    // entry00_normal__11classEFFECTFv: inferred by port-check --infer (arg0 member 0x1c is a pointer (0x100 bytes); arg0 member 0x18 is a pointer (0x100 bytes)); original traps 63/64 -> 19/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 695 passed, 0 failed, 305 trapped]
    (0x1f9240, "void(data[0x100]*{0x18:ptr=ptr, 0x1c:ptr=ptr})"),
    // vertex_move__11classEFFECTFUi: inferred by port-check --infer (arg0 member 0x38 is a pointer (0x100 bytes); arg0->0x38 member 0x4 is a pointer (0x100 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 989 passed, 0 failed, 11 trapped]
    (0x1fa130, "void(data[0x100]*{0x38:ptr=data[0x100]*{0x4:ptr=ptr}}, uint)"),
    // obstruct_entry__19classNOISE_SPOT_MANFPSc: inferred by port-check --infer (arg0 member 0xc is a pointer (0x100 bytes)); original traps 31/64 -> 17/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 743 passed, 0 failed, 257 trapped]
    (0x2129f0, "int(data[0x100]*{0xc:ptr=ptr}, ptr)"),
    // om08_move__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x100 bytes)); original traps 50/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x212bd0, "void(data[0x100]*{0xd0:ptr=ptr})"),
    // shape_move_parts_init__15classMODEL_BASEFUiPUc: inferred by port-check --infer (arg0 member 0x7c is a pointer (0x920 bytes); arg0->0x7c member 0x314 is a pointer (0x100 bytes)); original traps 52/64 -> 30/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 561 passed, 0 failed, 439 trapped]
    (0x221500, "char(data[0x100]*{0x7c:ptr=data[0x920]*{0x314:ptr=ptr}}, uint, ptr)"),
    // get_culling_shpere__15classMODEL_BASEFPfUi: inferred by port-check --infer (arg0 member 0x78 is a pointer (0xb30 bytes); arg0 member 0x7c is a pointer (0x6a0 bytes); arg0->0x7c member 0x380 is a pointer (0x100 bytes)); original traps 57/64 -> 28/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 540 passed, 0 failed, 460 trapped]
    (0x221730, "void(data[0x100]*{0x78:ptr=data[0xb30]*, 0x7c:ptr=data[0x6a0]*{0x380:ptr=ptr}}, ptr, uint)"),
    // jnt_parent_reset_all__15classMODEL_BASEFUc: inferred by port-check --infer (arg0 member 0x80 is a pointer (0x100 bytes); arg0 member 0x74 is a pointer (0x100 bytes)); original traps 58/64 -> 22/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 535 passed, 0 failed, 465 trapped]
    (0x221be0, "void(data[0x100]*{0x74:ptr=ptr, 0x80:ptr=ptr}, uchar)"),
    // jnt_parent_reset__15classMODEL_BASEFUcUc: inferred by port-check --infer (arg0 member 0x80 is a pointer (0xef0 bytes); arg0 member 0x74 is a pointer (0x1010 bytes)); original traps 54/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x221d10, "void(data[0x100]*{0x74:ptr=data[0x1010]*, 0x80:ptr=data[0xef0]*}, uchar, uchar)"),
    // jnt_parent_set_dir__15classMODEL_BASEFUcP15classMODEL_BASEScfffsss: inferred by port-check --infer (arg0 member 0x80 is a pointer (0x2b0 bytes)); original traps 52/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x221e10, "void(data[0x100]*{0x80:ptr=data[0x2b0]*}, uchar, ptr, char, float, float, float, short, short, short)"),
    // set_group_env_def__14classMODEL_SCRFP16MD_SCR_GROUP_ENVUiUi: inferred by port-check --infer (arg0 member 0x8c is a pointer (0xc20 bytes)); original traps 51/64 -> 24/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 676 passed, 0 failed, 324 trapped]
    (0x223280, "void(data[0x100]*{0x8c:ptr=data[0xc20]*}, ptr, uint, uint)"),
    // v_work_malloc__14classMODEL_SCRFPUc: inferred by port-check --infer (arg0 member 0x78 is a pointer (0x100 bytes)); original traps 33/64 -> 20/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 666 passed, 0 failed, 334 trapped]
    (0x2238d0, "char(data[0x100]*{0x78:ptr=ptr}, ptr)"),
    // null_dir_y_hosei__18classMOTION_SPLINEFs: inferred by port-check --infer (arg0 member 0x50 is a pointer (0x100 bytes)); original traps 41/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x23e670, "void(data[0x100]*{0x50:ptr=ptr}, short)"),
    // move_type1f__16classCAMERA_CTRLFP11classPLAYER: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 45/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x25d380, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // move_type1e__16classCAMERA_CTRLFP11classPLAYER: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 45/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x25e600, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // move_type1d__16classCAMERA_CTRLFP11classPLAYER: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x25f870, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // move_type1b__16classCAMERA_CTRLFP11classPLAYER: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 49/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x260750, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // move_type19__16classCAMERA_CTRLFPfPf: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 43/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2619e0, "int(data[0x100]*{0x8:ptr=ptr}, ptr, ptr)"),
    // move_type16__16classCAMERA_CTRLFP11classPLAYER: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 51/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x262020, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // move_type15__16classCAMERA_CTRLFPfff: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 50/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2626a0, "int(data[0x100]*{0x8:ptr=ptr}, ptr, float, float)"),
    // move_type14__16classCAMERA_CTRLFv: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 44/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x262d70, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // move_type0b__16classCAMERA_CTRLFP11classPLAYER: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x263110, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // move_type05__16classCAMERA_CTRLFP11classPLAYER: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x266cf0, "int(data[0x100]*{0x8:ptr=ptr}, ptr)"),
    // free_move__16classCAMERA_CTRLFv: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 47/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2677e0, "void(data[0x100]*{0x8:ptr=ptr})"),
    // reset__16classCAMERA_CTRLFv: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 52/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x26aac0, "void(data[0x100]*{0x8:ptr=ptr})"),
    // Wp12_after_prog__FP11classWEAPON: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x100 bytes); arg0 member 0xe0 is a pointer (0x100 bytes)); original traps 56/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x26ef20, "void(data[0x100]*{0xd0:ptr=ptr, 0xe0:ptr=ptr})"),
    // Wp0e_after_prog__FP11classWEAPON: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x100 bytes); arg0 member 0xe0 is a pointer (0x100 bytes)); original traps 52/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x270800, "void(data[0x100]*{0xd0:ptr=ptr, 0xe0:ptr=ptr})"),
    // Wp05_after_prog__FP11classWEAPON: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x100 bytes); arg0 member 0xe0 is a pointer (0x100 bytes)); original traps 56/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x273930, "void(data[0x100]*{0xd0:ptr=ptr, 0xe0:ptr=ptr})"),
    // om09_init__FP7classOM: inferred by port-check --infer (arg0 member 0xc8 is a pointer (0x100 bytes)); original traps 37/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x276570, "void(data[0x100]*{0xc8:ptr=ptr})"),
    // local_map_entry__14classWORLD_MAPFPSc: inferred by port-check --infer (arg0 member 0x14 is a pointer (0x100 bytes)); original traps 36/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x28b8d0, "ptr(data[0x100]*{0x14:ptr=ptr}, ptr)"),
    // Om0a_after_prog__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x294fb0, "void(data[0x100]*{0xd0:ptr=ptr})"),
    // unRLE_obuf_to_output_SMALL__FP6DState: inferred by port-check --infer (arg0 member 0x0 is a pointer (0x100 bytes); arg0->0x0 member 0xc is a pointer (0x100 bytes)); original traps 42/64 -> 16/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 613 passed, 0 failed, 387 trapped]
    (0x2a0930, "void(data[0x100]*{0x0:ptr=data[0x100]*{0xc:ptr=ptr}})"),
    // img_entry_09__23classMISSION_DEMO_IMAGEFUc: inferred by port-check --infer (arg0 member 0x24 is a pointer (0x100 bytes)); original traps 35/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2e9ad0, "void(data[0x100]*{0x24:ptr=ptr}, uchar)"),
    // img_entry_08__23classMISSION_DEMO_IMAGEFUc: inferred by port-check --infer (arg0 member 0x24 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2e9de0, "void(data[0x100]*{0x24:ptr=ptr}, uchar)"),
    // img_entry_03__23classMISSION_DEMO_IMAGEFUc: inferred by port-check --infer (arg0 member 0x24 is a pointer (0x100 bytes)); original traps 37/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2ea810, "void(data[0x100]*{0x24:ptr=ptr}, uchar)"),
    // img_entry_02__23classMISSION_DEMO_IMAGEFUc: inferred by port-check --infer (arg0 member 0x24 is a pointer (0x100 bytes)); original traps 43/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2eab60, "void(data[0x100]*{0x24:ptr=ptr}, uchar)"),
    // efc1806_blood_stick_init__10classEFC18FPfPfUs: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes)); original traps 43/64 -> 30/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 533 passed, 0 failed, 467 trapped]
    (0x2f3d40, "void(data[0x100]*{0x18:ptr=ptr}, ptr, ptr, ushort)"),
    // efc1804_blood_neck2_init__10classEFC18FPfUiUi: inferred by port-check --infer (arg0 member 0x40 is a pointer (0x100 bytes); arg0->0x40 member 0xe0 is a pointer (0x1010 bytes)); original traps 48/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2f44d0, "void(data[0x100]*{0x40:ptr=data[0x100]*{0xe0:ptr=data[0x1010]*}}, ptr, uint, uint)"),
    // efc1803_blood_neck_init__10classEFC18FPfUiUi: inferred by port-check --infer (arg0 member 0x40 is a pointer (0x100 bytes); arg0->0x40 member 0xe0 is a pointer (0x1010 bytes)); original traps 47/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x2f4bf0, "void(data[0x100]*{0x40:ptr=data[0x100]*{0xe0:ptr=data[0x1010]*}}, ptr, uint, uint)"),
    // efc1801_blood_earth_init__10classEFC18FP10classEFC18: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes)); original traps 47/64 -> 24/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 558 passed, 0 failed, 442 trapped]
    (0x2f58e0, "void(data[0x100]*{0x18:ptr=ptr}, ptr)"),
    // category_trans__11classCONFIGFv: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x5f0 bytes)); original traps 41/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 961 passed, 0 failed, 39 trapped]
    (0x2f88d0, "void(data[0x100]*{0x18:ptr=data[0x5f0]*})"),
    // get_sndatr_id__12classSND_ATRFPA4_UcPff: inferred by port-check --infer (arg0 member 0x0 is a pointer (0x100 bytes); arg0->0x0 member 0xe8 is a pointer (0x100 bytes); arg0->0x0->0xe8 member 0xe4 is a pointer (0x100 bytes); arg0->0x0->0xe8->0xe4 member 0xf0 is a pointer (0x100 bytes)); original traps 43/64 -> 14/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 838 passed, 0 failed, 162 trapped]
    (0x2ffaa0, "int(data[0x100]*{0x0:ptr=data[0x100]*{0xe8:ptr=data[0x100]*{0xe4:ptr=data[0x100]*{0xf0:ptr=ptr}}}}, ptr, ptr, float)"),
    // trans__18classJUMP_MAP_TASKFv: inferred by port-check --infer (arg0 member 0x10 is a pointer (0x100 bytes)); original traps 52/64 -> 9/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 842 passed, 0 failed, 158 trapped]
    (0x30d740, "void(data[0x100]*{0x10:ptr=ptr})"),
    // efc1a03_move__10classEFC1AFv: inferred by port-check --infer (arg0 member 0x40 is a pointer (0x100 bytes)); original traps 36/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x318fd0, "void(data[0x100]*{0x40:ptr=ptr})"),
    // efc1b02_init__10classEFC1BFUc: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes)); original traps 47/64 -> 25/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 546 passed, 0 failed, 454 trapped]
    (0x31fa70, "void(data[0x100]*{0x18:ptr=ptr}, uchar)"),
    // PHYSICS_get_need_work_size__FP10classMODELUiUi: inferred by port-check --infer (arg0 member 0x78 is a pointer (0x100 bytes)); original traps 35/64 -> 22/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 620 passed, 0 failed, 380 trapped]
    (0x32c160, "int(data[0x100]*{0x78:ptr=ptr}, uint, uint)"),
    // entry__19classEM_SHARING_MANFP15classEM_SHARING: inferred by port-check --infer (arg0 member 0x4 is a pointer (0x100 bytes)); original traps 38/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x32fa90, "ptr(data[0x100]*{0x4:ptr=ptr}, ptr)"),
    // image_entry__18classBRIEFING_TASKFv: inferred by port-check --infer (arg0 member 0x14 is a pointer (0x100 bytes)); original traps 49/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x336040, "void(data[0x100]*{0x14:ptr=ptr})"),
    // Colosseum_battle_ctrl_prog02__FP14classCOLOSSEUM: inferred by port-check --infer (arg0 member 0x2c is a pointer (0x100 bytes); arg0 member 0x34 is a pointer (0x3a0 bytes); arg0 member 0x30 is a pointer (0x100 bytes); arg0 member 0x38 is a pointer (0x3a0 bytes); arg0 member 0x50 is a pointer (0x100 bytes)); original traps 63/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x36c730, "int(data[0x100]*{0x2c:ptr=ptr, 0x30:ptr=ptr, 0x34:ptr=data[0x3a0]*, 0x38:ptr=data[0x3a0]*, 0x50:ptr=ptr})"),
    // weapon_supply_main04__18classWEAPON_SUPPLYFv: inferred by port-check --infer (arg0 member 0xc is a pointer (0x310 bytes)); original traps 47/64 -> 9/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 822 passed, 0 failed, 178 trapped]
    (0x37c010, "void(data[0x100]*{0xc:ptr=data[0x310]*})"),
    // weapon_supply_main03__18classWEAPON_SUPPLYFv: inferred by port-check --infer (arg0 member 0xc is a pointer (0x410 bytes); arg0->0xc member 0x330 is a pointer (0x100 bytes)); original traps 48/64 -> 15/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 794 passed, 0 failed, 206 trapped]
    (0x37c390, "void(data[0x100]*{0xc:ptr=data[0x410]*{0x330:ptr=ptr}})"),
    // weapon_supply_main00__18classWEAPON_SUPPLYFv: inferred by port-check --infer (arg0 member 0xc is a pointer (0x340 bytes); arg0->0xc member 0x24 is a pointer (0x100 bytes); arg0->0xc member 0x1e4 is a pointer (0x100 bytes); arg0->0xc member 0x2e4 is a pointer (0x100 bytes); arg0->0xc member 0x264 is a pointer (0x100 bytes)); original traps 51/64 -> 6/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 881 passed, 0 failed, 119 trapped]
    (0x37da60, "void(data[0x100]*{0xc:ptr=data[0x340]*{0x24:ptr=ptr, 0x1e4:ptr=ptr, 0x264:ptr=ptr, 0x2e4:ptr=ptr}})"),
    // make_parts_tag__14classSCR_BLOODFP10_SCRB_P_WKUc: inferred by port-check --infer (arg1 member 0x10 is a pointer (0x100 bytes); arg0 member 0x10 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x384310, "void(data[0x100]*{0x10:ptr=ptr}, data[0x100]*{0x10:ptr=ptr}, uchar)"),
    // check__12classIK_AREAFPfPf: inferred by port-check --infer (arg0 member 0x0 is a pointer (0x100 bytes)); original traps 44/64 -> 28/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 629 passed, 0 failed, 371 trapped]
    (0x39f250, "char(data[0x100]*{0x0:ptr=ptr}, ptr, ptr)"),
    // om3d_wep_rise__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x130 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3ac520, "int(data[0x100]*{0xd0:ptr=data[0x130]*})"),
    // om3d_wep_set__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x130 bytes)); original traps 51/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3ac690, "int(data[0x100]*{0xd0:ptr=data[0x130]*})"),
    // Salvo_check47__FP16classSALVO_CHECKP16SALVO_CHECK_WORK: inferred by port-check --infer (arg1 member 0x8 is a pointer (0x100 bytes); arg0 member 0x8 is a pointer (0x100 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3b4140, "int(data[0x100]*{0x8:ptr=ptr}, data[0x100]*{0x8:ptr=ptr})"),
    // salvo_check17_core__FP16SALVO_CHECK_WORK: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3b5710, "int(data[0x100]*{0x8:ptr=ptr})"),
    // play_research02_core__FP16SALVO_CHECK_WORK: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 51/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3b7840, "int(data[0x100]*{0x8:ptr=ptr})"),
    // om36_down__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x1c0 bytes)); original traps 37/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3c73b0, "void(data[0x100]*{0xd0:ptr=data[0x1c0]*})"),
    // om4d_down__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x1c0 bytes)); original traps 42/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3c87b0, "void(data[0x100]*{0xd0:ptr=data[0x1c0]*})"),
    // om53_dora_move__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x210 bytes)); original traps 49/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3caa70, "void(data[0x100]*{0xd0:ptr=data[0x210]*})"),
    // om52_pull__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x130 bytes)); original traps 47/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3cec30, "void(data[0x100]*{0xd0:ptr=data[0x130]*})"),
    // om55_fall__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x130 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3cf320, "void(data[0x100]*{0xd0:ptr=data[0x130]*})"),
    // area0c9_update_matrix__FP12AREA0C9_HEAP: inferred by port-check --infer (arg0 member 0x68 is a pointer (0x100 bytes); arg0 member 0x6c is a pointer (0x100 bytes); arg0 member 0xd8 is a pointer (0x100 bytes); arg0 member 0xdc is a pointer (0x100 bytes)); original traps 58/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3dde20, "void(data[0x100]*{0x68:ptr=ptr, 0x6c:ptr=ptr, 0xd8:ptr=ptr, 0xdc:ptr=ptr})"),
    // om5f_init__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x1c0 bytes)); original traps 47/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3e6ac0, "void(data[0x100]*{0xd0:ptr=data[0x1c0]*})"),
    // efc2200_hot_plate_init__10classEFC22FP9classCTRL: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x100 bytes)); original traps 55/64 -> 20/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 571 passed, 0 failed, 429 trapped]
    (0x3e9480, "void(data[0x100]*{0x18:ptr=ptr}, ptr)"),
    // efc2302_scr_splash_init: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x420 bytes)); original traps 45/64 -> 30/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 562 passed, 0 failed, 438 trapped]
    (0x3ef5e0, "void(data[0x100]*{0x18:ptr=data[0x420]*}, ptr, ptr, uint, ushort, uchar, uchar)"),
    // efc2301_splash_init__10classEFC23FPfPffUsUcUc: inferred by port-check --infer (arg0 member 0x18 is a pointer (0x420 bytes)); original traps 45/64 -> 32/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 542 passed, 0 failed, 458 trapped]
    (0x3efe40, "void(data[0x100]*{0x18:ptr=data[0x420]*}, ptr, ptr, float, ushort, uchar, uchar)"),
    // efc2300_cut_polyline__10classEFC23Fv: inferred by port-check --infer (arg0 member 0xa0 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3f0280, "void(data[0x100]*{0xa0:ptr=ptr})"),
    // omc5_pull__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x130 bytes)); original traps 38/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 1000 passed, 0 failed, 0 trapped]
    (0x3f3b60, "void(data[0x100]*{0xd0:ptr=data[0x130]*})"),
    // ---- Not mismatching before, MISMATCH at 1000 cases with this signature (deeper inputs reach a port bug; triage these): 12 ports
    // wall_adj__21classADJ_SCR_CYLINDERFi: inferred by port-check --infer (arg0 member 0x1c is a pointer (0x100 bytes); arg0 member 0x8 is a pointer (0x100 bytes)); original traps 37/64 -> 17/64, now MISMATCH. [decomp2rs port; was inconclusive; 1000 cases: 651 passed, 15 failed, 334 trapped]
    (0x156b50, "int(data[0x100]*{0x8:ptr=ptr, 0x1c:ptr=ptr}, int)"),
    // cylinder_2_cube_adjust_sub__FP12classADJ_OBJP12classADJ_OBJi: inferred by port-check --infer (arg0 member 0x4 is a pointer (0x100 bytes); arg0 member 0x8 is a pointer (0x100 bytes)); original traps 23/64 -> 15/64, now MISMATCH. [decomp2rs port; was verified; 1000 cases: 761 passed, 55 failed, 184 trapped]
    (0x16fcf0, "int(data[0x100]*{0x4:ptr=ptr, 0x8:ptr=ptr}, ptr, int)"),
    // cylinder_2_cylinder_adjust_sub__FP12classADJ_OBJP12classADJ_OBJ: inferred by port-check --infer (arg0 member 0x4 is a pointer (0x100 bytes); arg0 member 0x8 is a pointer (0x100 bytes)); original traps 24/64 -> 20/64, now verified. [decomp2rs port; was verified; 1000 cases: 695 passed, 2 failed, 303 trapped]
    (0x170680, "int(data[0x100]*{0x4:ptr=ptr, 0x8:ptr=ptr}, ptr)"),
    // lockon_entry__15classLOCKON_MANFP11classLOCKONUc: inferred by port-check --infer (arg1 member 0x4 is a pointer (0x100 bytes); arg1->0x4 member 0xc is a pointer (0x100 bytes)); original traps 13/64 -> 5/64, now MISMATCH. [decomp2rs port; was verified; 1000 cases: 742 passed, 110 failed, 148 trapped]
    (0x1767e0, "int(ptr, data[0x100]*{0x4:ptr=data[0x100]*{0xc:ptr=ptr}}, uchar)"),
    // efc_set_particle_move_area__21classEFC_SET_PARTICLEFv: inferred by port-check --infer (arg0 member 0x90 is a pointer (0x100 bytes); arg0 member 0x40 is a pointer (0x100 bytes)); original traps 46/64 -> 2/64, now MISMATCH. [decomp2rs port; was inconclusive; 1000 cases: 289 passed, 623 failed, 88 trapped]
    (0x182dc0, "void(data[0x100]*{0x40:ptr=ptr, 0x90:ptr=ptr})"),
    // om02_move01__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x1c0 bytes)); original traps 38/64 -> 0/64, now MISMATCH. [decomp2rs port; was inconclusive; 1000 cases: 508 passed, 492 failed, 0 trapped]
    (0x1b1400, "int(data[0x100]*{0xd0:ptr=data[0x1c0]*})"),
    // om04_open__FP7classOM: inferred by port-check --infer (arg0 member 0xd0 is a pointer (0x100 bytes)); original traps 46/64 -> 0/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 999 passed, 1 failed, 0 trapped]
    (0x1e5590, "void(data[0x100]*{0xd0:ptr=ptr})"),
    // se_call_obj_door__FUcUi: inferred by port-check --infer (argument 1 is a pointer (0x100 bytes)); original traps 9/64 -> 0/64, now MISMATCH. [decomp2rs port; was verified; 1000 cases: 878 passed, 122 failed, 0 trapped]
    (0x22ad10, "void(uchar, ptr)"),
    // floor_same_check__14classWORLD_MAPFPfPf: inferred by port-check --infer (arg0 member 0xc is a pointer (0x100 bytes); arg0->0xc member 0x88 is a pointer (0x100 bytes); arg0->0xc member 0x8 is a pointer (0x100 bytes); arg0->0xc member 0x48 is a pointer (0x100 bytes)); original traps 24/64 -> 4/64, now MISMATCH. [decomp2rs port; was verified; 1000 cases: 645 passed, 215 failed, 140 trapped]
    (0x288ab0, "int(data[0x100]*{0xc:ptr=data[0x100]*{0x8:ptr=ptr, 0x48:ptr=ptr, 0x88:ptr=ptr}}, ptr, ptr)"),
    // layer_link_area_in_check__14classWORLD_MAPFiPf: inferred by port-check --infer (arg0 member 0xc is a pointer (0x100 bytes); arg0->0xc member 0x48 is a pointer (0x100 bytes)); original traps 20/64 -> 10/64, now MISMATCH. [decomp2rs port; was verified; 1000 cases: 729 passed, 3 failed, 268 trapped]
    (0x288d20, "ptr(data[0x100]*{0xc:ptr=data[0x100]*{0x48:ptr=ptr}}, int, ptr)"),
    // update_boundary__10classCHAINFP15classMODEL_BASEP15classMODEL_BASEP14CHAIN_BOUNDARYP19CHAIN_BOUNDARY_WORK: inferred by port-check --infer (arg0 member 0x8 is a pointer (0x100 bytes)); original traps 27/64 -> 0/64, now MISMATCH. [decomp2rs port; was verified; 1000 cases: 523 passed, 477 failed, 0 trapped]
    (0x327050, "void(data[0x100]*{0x8:ptr=ptr}, ptr, ptr, ptr, ptr)"),
    // spr_gp_disp__12classANM_SPRFUiUiiiiiUiiiUs: inferred by port-check --infer (arg0 member 0x0 is a pointer (0x100 bytes); arg0 member 0xa4 is a pointer (0x100 bytes); arg0 member 0x24 is a pointer (0x100 bytes); argument 9 is a pointer (0x100 bytes); arg0->0xa4 member 0xf4 is a pointer (0x100 bytes)); original traps 34/64 -> 4/64, now verified. [decomp2rs port; was inconclusive; 1000 cases: 888 passed, 8 failed, 104 trapped]
    (0x334c00, "int(data[0x100]*{0x0:ptr=ptr, 0x24:ptr=ptr, 0xa4:ptr=data[0x100]*{0xf4:ptr=ptr}}, uint, uint, int, int, int, int, uint, int, ptr, ushort)"),
    // --- end inferred pointer members ---
    // --- Om*_prog step dispatchers: classOM::b (+0x15) indexes a table of
    // step functions; the original only ever holds an index inside the table
    // (sizes from tools/vcall's resolved targets). Out-of-range indices jump
    // into the middle of unrelated code, which no port can reproduce.
    (0x1cdaf0, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x1da0d0, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x3249a0, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x3eb560, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x3eb750, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x3f1010, "void(data[0x200]*{0x15:u8=0..5})"),
    (0x3f1500, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x3f4260, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x3f4910, "void(data[0x200]*{0x15:u8=0..2})"),
    (0x3f50c0, "void(data[0x200]*{0x15:u8=0..2})"),
    // em22_special / emf4_move index local function tables by `mRno2`
    // (+0x16) and `EMF4_FREE::m18` (+0x9b8); ranges are the table sizes.
    (0x356f70, "void(data[0x740]*{0x16:u8=34..40})"),
    (0x39ede0, "void(data[0xa00]*{0x16:u8=0..6,0x9b8:u8=0..2})"),
    (0x3f5760, "void(data[0x200]*{0x15:u8=0..1})"),
    // --- end Om*_prog dispatchers ---
    // bootpath batch: hit table of up to 8 EM_HIT_SIZE_TBL entries (0x18 each).
    (0x24ed10, "noalias int(data[0x400]*, data[0x8]*{0x0:i32=0..8, 0x4:ptr=data[0xc0]*}?)"),
    // Send-data stack count: 0 makes the original `break` (stack underflow).
    (0x27e670, "uint() global{0x4b1ce4:i32=1..32}"),
    // classSHADOW::shadowmap_draw: model with up to 4 parts, root joint 0..7.
    (0x3c1be0, "noalias void(data[0x40]*, data[0x30]*{0x0:i32=0..5, 0x4:ptr=data[0x170]*{0x68:u16=0..4, 0x78:ptr=data[0x200]*{0x2:u16=0..64, 0x8:ptr=data[0x20]*{0x18:i32=0..7}?}, 0x7c:ptr=data[0x600]*, 0x88:ptr=f32[4]*, 0x90:ptr=data[0x200]*}, 0x10:u8=0..3, 0x13:u8=0..1})"),
    // decompress (bzip2): DState with a 2 KiB input buffer, every resumable
    // state, mid-block locals in range and the Huffman row pointers set.
    (0x2a13c0, "noalias int(data[0x10000]*{0x0:ptr=data[0x28]*{0x0:ptr=bytes[0x800]*, 0x4:i32=0..0x800, 0x1c:one=0x2a3d00}, 0x4:i32=10..41, 0x10:i32=0..1, 0x14:i32=0..3, 0x1c:i32=0..24, 0x20:i32=1..1, 0x24:i32=0..1, 0x30:i32=0..63, 0xc48:ptr=zero[0x4000]*, 0xc4c:ptr=zero[0x2000]*, 0xc50:ptr=zero[0x1000]*, 0xc64:i32=1..254, 0x21a8:i32=1..4080, 0x21ac:i32=16..4080, 0x21b0:i32=32..4080, 0x21b4:i32=48..4080, 0x21b8:i32=64..4080, 0x21bc:i32=80..4080, 0x21c0:i32=96..4080, 0x21c4:i32=112..4080, 0x21c8:i32=128..4080, 0x21cc:i32=144..4080, 0x21d0:i32=160..4080, 0x21d4:i32=176..4080, 0x21d8:i32=192..4080, 0x21dc:i32=208..4080, 0x21e0:i32=224..4080, 0x21e4:i32=240..4080, 0xfd40:i32=0..16, 0xfd44:i32=0..5, 0xfd48:i32=0..6, 0xfd4c:i32=2..258, 0xfd50:i32=2..6, 0xfd54:i32=1..64, 0xfd58:i32=2..258, 0xfd5c:i32=0..40, 0xfd60:i32=0..50, 0xfd64:i32=0..258, 0xfd68:i32=100000..100000, 0xfd6c:i32=0..64, 0xfd70:i32=-1..16, 0xfd74:i32=1..16, 0xfd78:i32=1..20, 0xfd7c:i32=0..0, 0xfd80:i32=1..20, 0xfd84:i32=0..255, 0xfd88:i32=0..1, 0xfd8c:i32=0..5, 0xfd90:i32=1..20, 0xfd94:ptr=data[0x400]*, 0xfd98:ptr=zero[0x400]*, 0xfd9c:ptr=data[0x4000]*, 0x683a:u8=0..5, 0x683b:u8=0..5, 0x683c:u8=0..5, 0x683d:u8=0..5, 0x683e:u8=0..5, 0x683f:u8=0..5, 0x6840:u8=0..5, 0x6841:u8=0..5, 0x6842:u8=0..5, 0x6843:u8=0..5, 0x6844:u8=0..5, 0x6845:u8=0..5, 0x6846:u8=0..5, 0x6847:u8=0..5, 0x6848:u8=0..5, 0x6849:u8=0..5, 0x684a:u8=0..5, 0x684b:u8=0..5, 0x684c:u8=0..5, 0x684d:u8=0..5, 0x684e:u8=0..5, 0x684f:u8=0..5, 0x6850:u8=0..5, 0x6851:u8=0..5, 0x6852:u8=0..5, 0x6853:u8=0..5, 0x6854:u8=0..5, 0x6855:u8=0..5, 0x6856:u8=0..5, 0x6857:u8=0..5, 0x6858:u8=0..5, 0x6859:u8=0..5, 0x685a:u8=0..5, 0x685b:u8=0..5, 0x685c:u8=0..5, 0x685d:u8=0..5, 0x685e:u8=0..5, 0x685f:u8=0..5, 0x6860:u8=0..5, 0x6861:u8=0..5, 0x6862:u8=0..5, 0x6863:u8=0..5, 0x6864:u8=0..5, 0x6865:u8=0..5, 0x6866:u8=0..5, 0x6867:u8=0..5, 0x6868:u8=0..5, 0x6869:u8=0..5, 0x686a:u8=0..5, 0x686b:u8=0..5, 0x686c:u8=0..5, 0x686d:u8=0..5, 0x686e:u8=0..5, 0x686f:u8=0..5, 0x6870:u8=0..5, 0x6871:u8=0..5, 0x6872:u8=0..5, 0x6873:u8=0..5, 0x6874:u8=0..5, 0x6875:u8=0..5, 0x6876:u8=0..5, 0x6877:u8=0..5, 0x6878:u8=0..5, 0x6879:u8=0..5})"),
    // __muldi3: two 64-bit integers.
    (0x129ae0, "long(long, long)"),
    // __divdi3: two 64-bit integers.
    (0x129b58, "long(long, long)"),
    // Em_control_code_cmd_prog: the control-code object and its controller
    // (structgen), with the command among the 246 the switch handles.
    (0x2376d0, "int(data[0x100]*{0x0:ptr=data[0x5e0]*{0x5c4:ptr=ptr}}, int{0..245})"),
    // classMOTION_BASE::hokan_matrix: both axis numbers index 3-entry tables
    // (0x458d60, 0x458d90); the game passes only 0..2.
    (0x23be80, "void(ptr, f32[16]*, f32[16]*, f32[16]*, float, int{0..2}, int{0..2})"),
    // _d_utod(unsigned int): the double comes back in $v0 as 64 bits.
    (0x100230, "ulong(uint)"),
    // func_100290: a jump to library code at 0x1002d0 with every argument
    // register passed through.
    (0x100290, "int(int, int, int, int, int, int, int, int)"),
    // mwInit and CpInit_Gloval_EE take no arguments.
    (0x1002a0, "void()"),
    (0x1491a0, "void()"),
    // classCHAIN::init: a chain table already relocated (mReloc set), up
    // to four groups, each pointing at its group table.
    (0x3280f0, "void(data[0x40]*, data[0x40]*{0x4:u8=0..4, 0x5:u8=1..1, 0x10:ptr=data[0x40]*, 0x14:ptr=data[0x40]*, 0x18:ptr=data[0x40]*, 0x1c:ptr=data[0x40]*})"),
    // classCHAIN: `bool` arguments are 0 or 1 (the original tests the whole
    // register with sltu, so a junk upper half would read as true).
    (0x324a00, "void(ptr, f32[4]*, f32[4]*, f32[4]*, f32[4]*, int{0..1}, f32[4]*, f32[4]*)"),
    (0x3254c0, "void(ptr, f32[4]*, f32[4]*, f32[4]*, f32[4]*, f32[4]*, f32[4]*, int{0..1}, f32[4]*, f32[4]*)"),
    (0x3279e0, "void(data[0x40]*{0x4:u16=0..3, 0x8:ptr=data[0x40]*{0x4:u8=0..4, 0x10:ptr=data[0x10]*, 0x14:ptr=data[0x10]*, 0x18:ptr=data[0x10]*, 0x1c:ptr=data[0x10]*}}, ptr, int{0..1}, ptr)"),
    // classRIGIDBODY::reflection_wall: a body with a real mass (0.1 to 1000,
    // as float bits), restitution and friction in 0..1 and a modest depth.
    // A mass or restitution near the float limit saturates the impulse
    // differently on each side, and no body in the game has one.
    (0x32d4d0, "void(data[0x110]*{0x0:u32=0x3dcccccd..0x447a0000}, f32[4]*, f32[4]*, float{0..1}, float{0..1}, float{-100..100})"),
    // em22/em2e camera_ctrl: `cut_no` is a mask over the function's own
    // camera table (6 and 2 entries). Bits past the table would read
    // whatever sits beyond it on the PS2 stack.
    (0x357f90, "uchar(ptr, int{0..63}, float)"),
    (0x36fd00, "uchar(ptr, int{0..3}, float)"),
    // Set_weapon_blur: a weapon, one of the blur table's types and a few
    // blur trails (the game asks for at most a handful per swing).
    (0x1a7740, "uint(data[0x600]*, int{0..7}, int{0..4}, int{0..31})"),
    // Enemy action dispatchers: the mode byte picks an entry of the
    // function's own handler table. A mode past the table jumps through
    // whatever word follows it (zero on the PS2), which the game never does.
    // em22_attack: 18 handlers copied to the stack, modes 15..32.
    (0x35c420, "void(data[0xa30]*{0x16:u8=15..32})"),
    // emfa_move0_special: 2 handlers, modes 41..42.
    (0x408d60, "void(data[0xa30]*{0x738:u8=41..42})"),
    // Tail-call dispatchers over static tables (9, 16, 5 and 2 entries).
    (0x373090, "void(data[0xa30]*{0x16:u8=0x30..0x38})"),
    (0x374d80, "void(data[0xa30]*{0x16:u8=0x20..0x2f})"),
    (0x3bcdd0, "void(data[0xa30]*{0x16:u8=0x30..0x34})"),
    (0x3bd260, "void(data[0xa30]*{0x16:u8=0x20..0x21})"),
    // Moved from structgen-sigs.rs, the mode byte (+0x738) bounded:
    // em43_move_special has 2 handlers (modes 14..15), emfa_move0_attack
    // has 24 (modes 16..39).
    (0x368360, "void(data[0xa30]*{0x40:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0xbc:ptr=data[0x4]*, 0xc0:ptr=data[0x4]*, 0xc4:ptr=f32[4]*, 0xc8:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0xcc:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:u32=0..0, 0x4:u32=0..0}, 0x20:ptr=data[0x8]*{0x4:u32=0..0}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0xd0:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0xd8:ptr=f32[4]*, 0xdc:ptr=data[0x4]*, 0xe0:ptr=data[0x40]*, 0x170:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:u32=0..0, 0x30:u32=0..0, 0x40:u32=0..0}, 0x7c:ptr=data[0x180]*{0x14:u32=0..0, 0x20:u32=0..0, 0x24:u32=0..0, 0x28:u32=0..0, 0x30:u32=0..0, 0x34:u32=0..0, 0x38:u32=0..0, 0x3c:u32=0..0, 0x40:u32=0..0, 0x44:u32=0..0, 0x48:u32=0..0, 0x4c:u32=0..0, 0x50:u32=0..0, 0x54:u32=0..0, 0x58:u32=0..0, 0x5c:u32=0..0, 0x60:u32=0..0, 0x64:u32=0..0, 0x68:u32=0..0, 0x6c:u32=0..0, 0x80:u32=0..0, 0x8c:u32=0..0}, 0x80:ptr=data[0xe0]*{0xd0:u32=0..0}, 0x88:ptr=f32[4]*, 0x8c:ptr=data[0x4]*, 0x90:u32=0..0, 0x120:u32=0..0, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x174:u32=0..0, 0x180:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1a0:u32=0..0, 0x1ac:u32=0..0, 0x1b0:u32=0..0, 0x1b4:u32=0..0, 0x1b8:u32=0..0, 0x1bc:u32=0..0, 0x1c0:u32=0..0, 0x1c4:u32=0..0, 0x1d8:u32=0..0, 0x1dc:u32=0..0, 0x1e0:u32=0..0, 0x1e4:u32=0..0, 0x1e8:u32=0..0, 0x1ec:u32=0..0, 0x200:one=0x4b0950|0x4b0960, 0x210:u32=0..0, 0x214:u32=0..0, 0x218:u32=0..0, 0x21c:u32=0..0, 0x220:u32=0..0, 0x224:u32=0..0, 0x22c:u32=0..0, 0x230:u32=0..0, 0x234:u32=0..0, 0x284:u32=0..0, 0x288:u32=0..0, 0x324:u32=0..0, 0x360:u32=0..0, 0x364:u32=0..0, 0x368:u32=0..0, 0x38c:u32=0..0, 0x3a0:one=0x0|0x2991a0|0x29f830|0x2a69f0|0x2ef910|0x2efaa0|0x2efbc0|0x2f3b20|0x3045d0|0x30c9f0|0x323960|0x324240|0x328480|0x328e80|0x329140|0x329b70|0x333230|0x333490|0x334a20|0x34f860|0x353840|0x353d00|0x353ec0|0x3833f0|0x383590|0x3838e0|0x383d80|0x383fb0|0x386dd0|0x38a950|0x38afe0|0x38b430, 0x3b0:u32=0..0, 0x3b8:u32=0..0, 0x3bc:u32=0..0, 0x3cc:u32=0..0, 0x3d4:u32=0..0, 0x424:u32=0..0, 0x434:u32=0..0, 0x438:u32=0..0, 0x440:u32=0..0, 0x444:u32=0..0, 0x47c:u32=0..0, 0x480:u32=0..0, 0x484:u32=0..0, 0x4d4:u32=0..0, 0x4e8:u32=0..0, 0x514:u32=0..0, 0x518:u32=0..0, 0x51c:u32=0..0, 0x520:u32=0..0, 0x524:u32=0..0, 0x528:u32=0..0, 0x52c:u32=0..0, 0x530:u32=0..0, 0x534:u32=0..0, 0x538:u32=0..0, 0x53c:u32=0..0, 0x540:u32=0..0, 0x544:u32=0..0, 0x628:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x678:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x694:one=0x0|0x1a1880|0x219d50, 0x6b4:one=0x0|0x256390|0x3c8020, 0x6b8:one=0x0|0x24fcd0|0x336c20|0x37de60|0x38d670|0x392fe0|0x3a2900|0x3ace40|0x3d3430, 0x6bc:one=0x0|0x24a630|0x2e9280, 0x6c0:one=0x0|0x250f70, 0x6c4:one=0x0|0x24b590|0x2b2b60|0x38e680|0x393d80, 0x6c8:one=0x0|0x19af70|0x1aaac0|0x250ab0|0x2583a0|0x277920|0x2b2c30|0x2e91a0|0x3013b0|0x30ca50|0x314bf0|0x332f70|0x337890|0x34ce10|0x34fb00|0x355200|0x362140|0x364af0|0x36a1f0|0x370ef0|0x37e560|0x38e1f0|0x393840|0x39e310|0x39f980|0x3a3230|0x3acee0|0x3bc0d0|0x3c8210|0x3c9310|0x3c9cc0|0x3cb790, 0x6d0:one=0x0|0x1a8e30|0x277490|0x2fff80|0x336f60|0x354330|0x3642f0|0x36f900|0x38d950, 0x6d4:one=0x0|0x277400|0x2fff30, 0x6d8:one=0x0|0x1a8d30|0x2f31d0, 0x6dc:one=0x0|0x19a4d0|0x1aa4c0|0x257b50|0x321320|0x321a50|0x3222d0|0x3373f0|0x34bc00|0x3644d0, 0x738:u8=14..15, 0x768:one=0x0|0x1cc830, 0xa04:one=0x0|0x1a0b50|0x1af470|0x25b600|0x2798a0|0x2e9750|0x303d00|0x30d070|0x314d60|0x33ab20|0x34eed0|0x34f880|0x35fcb0|0x36a420|0x39fdc0|0x3c99e0|0x3cbdc0|0x3d0e70, 0xa0c:one=0x0|0x1a0b00|0x1af420|0x25b5e0|0x279770|0x2e9730|0x2f3120|0x2f3440|0x303ce0|0x30c590|0x30d050|0x314d40|0x33aad0|0x34ee80|0x35fd20|0x36a3d0|0x39fd70|0x3c9990|0x3cbd70|0x3d0890|0x3d2d30, 0xa10:one=0x0|0x19f9c0|0x1ad8c0|0x25a500|0x278110|0x2e9630|0x3020a0|0x30ccd0|0x314d20|0x3393c0|0x34e9a0|0x35fcd0|0x36a380|0x39fd20|0x3c94c0|0x3cb8f0|0x3d0840, 0xa14:one=0x0|0x33b820, 0xa18:one=0x0|0x1a0c60|0x1af4c0|0x219a10|0x25b650|0x279950|0x27a0b0|0x2e9760|0x303d40|0x30c5b0|0x30d0e0|0x314d70|0x33b920|0x34ef50|0x35fd70|0x36a430|0x39fdd0|0x3c9a10|0x3cbde0|0x3d0e80|0x3d2d80, 0xa1c:one=0x0|0x1a0bf0|0x1af4b0|0x25b640|0x33b870|0x34ef10|0x3cbdd0})"),
    (0x408db0, "void(data[0xa30]*{0x40:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0xbc:ptr=data[0x4]*, 0xc0:ptr=data[0x4]*, 0xc4:ptr=f32[4]*, 0xc8:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0xcc:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:u32=0..0, 0x4:u32=0..0}, 0x20:ptr=data[0x8]*{0x4:u32=0..0}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0xd0:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0xd8:ptr=f32[4]*, 0xdc:ptr=data[0x4]*, 0xe0:ptr=data[0x40]*, 0x170:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:u32=0..0, 0x30:u32=0..0, 0x40:u32=0..0}, 0x7c:ptr=data[0x180]*{0x14:u32=0..0, 0x20:u32=0..0, 0x24:u32=0..0, 0x28:u32=0..0, 0x30:u32=0..0, 0x34:u32=0..0, 0x38:u32=0..0, 0x3c:u32=0..0, 0x40:u32=0..0, 0x44:u32=0..0, 0x48:u32=0..0, 0x4c:u32=0..0, 0x50:u32=0..0, 0x54:u32=0..0, 0x58:u32=0..0, 0x5c:u32=0..0, 0x60:u32=0..0, 0x64:u32=0..0, 0x68:u32=0..0, 0x6c:u32=0..0, 0x80:u32=0..0, 0x8c:u32=0..0}, 0x80:ptr=data[0xe0]*{0xd0:u32=0..0}, 0x88:ptr=f32[4]*, 0x8c:ptr=data[0x4]*, 0x90:u32=0..0, 0x120:u32=0..0, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x174:u32=0..0, 0x180:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1a0:u32=0..0, 0x1ac:u32=0..0, 0x1b0:u32=0..0, 0x1b4:u32=0..0, 0x1b8:u32=0..0, 0x1bc:u32=0..0, 0x1c0:u32=0..0, 0x1c4:u32=0..0, 0x1d8:u32=0..0, 0x1dc:u32=0..0, 0x1e0:u32=0..0, 0x1e4:u32=0..0, 0x1e8:u32=0..0, 0x1ec:u32=0..0, 0x200:one=0x4b0950|0x4b0960, 0x210:u32=0..0, 0x214:u32=0..0, 0x218:u32=0..0, 0x21c:u32=0..0, 0x220:u32=0..0, 0x224:u32=0..0, 0x22c:u32=0..0, 0x230:u32=0..0, 0x234:u32=0..0, 0x284:u32=0..0, 0x288:u32=0..0, 0x324:u32=0..0, 0x360:u32=0..0, 0x364:u32=0..0, 0x368:u32=0..0, 0x38c:u32=0..0, 0x3a0:one=0x0|0x2991a0|0x29f830|0x2a69f0|0x2ef910|0x2efaa0|0x2efbc0|0x2f3b20|0x3045d0|0x30c9f0|0x323960|0x324240|0x328480|0x328e80|0x329140|0x329b70|0x333230|0x333490|0x334a20|0x34f860|0x353840|0x353d00|0x353ec0|0x3833f0|0x383590|0x3838e0|0x383d80|0x383fb0|0x386dd0|0x38a950|0x38afe0|0x38b430, 0x3b0:u32=0..0, 0x3b8:u32=0..0, 0x3bc:u32=0..0, 0x3cc:u32=0..0, 0x3d4:u32=0..0, 0x424:u32=0..0, 0x434:u32=0..0, 0x438:u32=0..0, 0x440:u32=0..0, 0x444:u32=0..0, 0x47c:u32=0..0, 0x480:u32=0..0, 0x484:u32=0..0, 0x4d4:u32=0..0, 0x4e8:u32=0..0, 0x514:u32=0..0, 0x518:u32=0..0, 0x51c:u32=0..0, 0x520:u32=0..0, 0x524:u32=0..0, 0x528:u32=0..0, 0x52c:u32=0..0, 0x530:u32=0..0, 0x534:u32=0..0, 0x538:u32=0..0, 0x53c:u32=0..0, 0x540:u32=0..0, 0x544:u32=0..0, 0x628:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x678:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x694:one=0x0|0x1a1880|0x219d50, 0x6b4:one=0x0|0x256390|0x3c8020, 0x6b8:one=0x0|0x24fcd0|0x336c20|0x37de60|0x38d670|0x392fe0|0x3a2900|0x3ace40|0x3d3430, 0x6bc:one=0x0|0x24a630|0x2e9280, 0x6c0:one=0x0|0x250f70, 0x6c4:one=0x0|0x24b590|0x2b2b60|0x38e680|0x393d80, 0x6c8:one=0x0|0x19af70|0x1aaac0|0x250ab0|0x2583a0|0x277920|0x2b2c30|0x2e91a0|0x3013b0|0x30ca50|0x314bf0|0x332f70|0x337890|0x34ce10|0x34fb00|0x355200|0x362140|0x364af0|0x36a1f0|0x370ef0|0x37e560|0x38e1f0|0x393840|0x39e310|0x39f980|0x3a3230|0x3acee0|0x3bc0d0|0x3c8210|0x3c9310|0x3c9cc0|0x3cb790, 0x6d0:one=0x0|0x1a8e30|0x277490|0x2fff80|0x336f60|0x354330|0x3642f0|0x36f900|0x38d950, 0x6d4:one=0x0|0x277400|0x2fff30, 0x6d8:one=0x0|0x1a8d30|0x2f31d0, 0x6dc:one=0x0|0x19a4d0|0x1aa4c0|0x257b50|0x321320|0x321a50|0x3222d0|0x3373f0|0x34bc00|0x3644d0, 0x738:u8=16..39, 0x768:one=0x0|0x1cc830, 0xa04:one=0x0|0x1a0b50|0x1af470|0x25b600|0x2798a0|0x2e9750|0x303d00|0x30d070|0x314d60|0x33ab20|0x34eed0|0x34f880|0x35fcb0|0x36a420|0x39fdc0|0x3c99e0|0x3cbdc0|0x3d0e70, 0xa0c:one=0x0|0x1a0b00|0x1af420|0x25b5e0|0x279770|0x2e9730|0x2f3120|0x2f3440|0x303ce0|0x30c590|0x30d050|0x314d40|0x33aad0|0x34ee80|0x35fd20|0x36a3d0|0x39fd70|0x3c9990|0x3cbd70|0x3d0890|0x3d2d30, 0xa10:one=0x0|0x19f9c0|0x1ad8c0|0x25a500|0x278110|0x2e9630|0x3020a0|0x30ccd0|0x314d20|0x3393c0|0x34e9a0|0x35fcd0|0x36a380|0x39fd20|0x3c94c0|0x3cb8f0|0x3d0840, 0xa14:one=0x0|0x33b820, 0xa18:one=0x0|0x1a0c60|0x1af4c0|0x219a10|0x25b650|0x279950|0x27a0b0|0x2e9760|0x303d40|0x30c5b0|0x30d0e0|0x314d70|0x33b920|0x34ef50|0x35fd70|0x36a430|0x39fdd0|0x3c9a10|0x3cbde0|0x3d0e80|0x3d2d80, 0xa1c:one=0x0|0x1a0bf0|0x1af4b0|0x25b640|0x33b870|0x34ef10|0x3cbdd0})"),
    // Enemy entrypoints (moved from structgen-sigs.rs where it had them): the
    // int picks an entry of the function's handler table. Those without a null
    // check call it directly, so only the leading run of real handlers is a valid
    // input; those with one take the whole table (a null entry sets +0x698).
    (0x279770, "void(data[0xa30]*{0x40:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xbc:ptr=data[0x4]*, 0xc0:ptr=data[0x4]*, 0xc4:ptr=f32[4]*, 0xc8:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xcc:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x4:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}}, 0x20:ptr=data[0x8]*{0x4:ptr=data[0x8]*{0x4:u32=0..0}}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0xd0:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0xd8:ptr=f32[4]*, 0xdc:ptr=data[0x4]*, 0xe0:ptr=data[0x40]*, 0x170:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0x7c:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:u32=0..0, 0x4:u32=0..0}, 0x20:ptr=data[0x8]*{0x4:u32=0..0}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0x80:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0x88:ptr=f32[4]*, 0x8c:ptr=data[0x4]*, 0x90:ptr=data[0x40]*, 0x120:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:u32=0..0, 0x30:u32=0..0, 0x40:u32=0..0}, 0x7c:ptr=data[0x180]*{0x14:u32=0..0, 0x20:u32=0..0, 0x24:u32=0..0, 0x28:u32=0..0, 0x30:u32=0..0, 0x34:u32=0..0, 0x38:u32=0..0, 0x3c:u32=0..0, 0x40:u32=0..0, 0x44:u32=0..0, 0x48:u32=0..0, 0x4c:u32=0..0, 0x50:u32=0..0, 0x54:u32=0..0, 0x58:u32=0..0, 0x5c:u32=0..0, 0x60:u32=0..0, 0x64:u32=0..0, 0x68:u32=0..0, 0x6c:u32=0..0, 0x80:u32=0..0, 0x8c:u32=0..0}, 0x80:ptr=data[0xe0]*{0xd0:u32=0..0}, 0x88:ptr=f32[4]*, 0x8c:u32=0..0, 0x90:u32=0..0, 0x120:u32=0..0, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x174:u32=0..0, 0x180:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1a0:u32=0..0, 0x1ac:u32=0..0, 0x1b0:u32=0..0, 0x1b4:u32=0..0, 0x1b8:u32=0..0, 0x1bc:u32=0..0, 0x1c0:u32=0..0, 0x1c4:u32=0..0, 0x1d8:u32=0..0, 0x1dc:u32=0..0, 0x1e0:u32=0..0, 0x1e4:u32=0..0, 0x1e8:u32=0..0, 0x1ec:u32=0..0, 0x200:one=0x4b0950|0x4b0960, 0x210:u32=0..0, 0x214:u32=0..0, 0x218:u32=0..0, 0x21c:u32=0..0, 0x220:u32=0..0, 0x224:u32=0..0, 0x22c:u32=0..0, 0x230:u32=0..0, 0x234:u32=0..0, 0x284:u32=0..0, 0x288:u32=0..0, 0x324:u32=0..0, 0x360:u32=0..0, 0x364:u32=0..0, 0x368:u32=0..0, 0x38c:u32=0..0, 0x3a0:one=0x0|0x2991a0|0x29f830|0x2a69f0|0x2ef910|0x2efaa0|0x2efbc0|0x2f3b20|0x3045d0|0x30c9f0|0x323960|0x324240|0x328480|0x328e80|0x329140|0x329b70|0x333230|0x333490|0x334a20|0x34f860|0x353840|0x353d00|0x353ec0|0x3833f0|0x383590|0x3838e0|0x383d80|0x383fb0|0x386dd0|0x38a950|0x38afe0|0x38b430, 0x3b0:u32=0..0, 0x3b8:u32=0..0, 0x3bc:u32=0..0, 0x3cc:u32=0..0, 0x3d4:u32=0..0, 0x424:u32=0..0, 0x434:u32=0..0, 0x438:u32=0..0, 0x440:u32=0..0, 0x444:u32=0..0, 0x47c:u32=0..0, 0x480:u32=0..0, 0x484:u32=0..0, 0x4d4:u32=0..0, 0x4e8:u32=0..0, 0x514:u32=0..0, 0x518:u32=0..0, 0x51c:u32=0..0, 0x520:u32=0..0, 0x524:u32=0..0, 0x528:u32=0..0, 0x52c:u32=0..0, 0x530:u32=0..0, 0x534:u32=0..0, 0x538:u32=0..0, 0x53c:u32=0..0, 0x540:u32=0..0, 0x544:u32=0..0, 0x628:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x678:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x694:one=0x0|0x1a1880|0x219d50, 0x6b4:one=0x0|0x256390|0x3c8020, 0x6b8:one=0x0|0x24fcd0|0x336c20|0x37de60|0x38d670|0x392fe0|0x3a2900|0x3ace40|0x3d3430, 0x6bc:one=0x0|0x24a630|0x2e9280, 0x6c0:one=0x0|0x250f70, 0x6c4:one=0x0|0x24b590|0x2b2b60|0x38e680|0x393d80, 0x6c8:one=0x0|0x19af70|0x1aaac0|0x250ab0|0x2583a0|0x277920|0x2b2c30|0x2e91a0|0x3013b0|0x30ca50|0x314bf0|0x332f70|0x337890|0x34ce10|0x34fb00|0x355200|0x362140|0x364af0|0x36a1f0|0x370ef0|0x37e560|0x38e1f0|0x393840|0x39e310|0x39f980|0x3a3230|0x3acee0|0x3bc0d0|0x3c8210|0x3c9310|0x3c9cc0|0x3cb790, 0x6d0:one=0x0|0x1a8e30|0x277490|0x2fff80|0x336f60|0x354330|0x3642f0|0x36f900|0x38d950, 0x6d4:one=0x0|0x277400|0x2fff30, 0x6d8:one=0x0|0x1a8d30|0x2f31d0, 0x6dc:one=0x0|0x19a4d0|0x1aa4c0|0x257b50|0x321320|0x321a50|0x3222d0|0x3373f0|0x34bc00|0x3644d0, 0x768:one=0x0|0x1cc830, 0xa04:one=0x0|0x1a0b50|0x1af470|0x25b600|0x2798a0|0x2e9750|0x303d00|0x30d070|0x314d60|0x33ab20|0x34eed0|0x34f880|0x35fcb0|0x36a420|0x39fdc0|0x3c99e0|0x3cbdc0|0x3d0e70, 0xa0c:one=0x0|0x1a0b00|0x1af420|0x25b5e0|0x279770|0x2e9730|0x2f3120|0x2f3440|0x303ce0|0x30c590|0x30d050|0x314d40|0x33aad0|0x34ee80|0x35fd20|0x36a3d0|0x39fd70|0x3c9990|0x3cbd70|0x3d0890|0x3d2d30, 0xa10:one=0x0|0x19f9c0|0x1ad8c0|0x25a500|0x278110|0x2e9630|0x3020a0|0x30ccd0|0x314d20|0x3393c0|0x34e9a0|0x35fcd0|0x36a380|0x39fd20|0x3c94c0|0x3cb8f0|0x3d0840, 0xa14:one=0x0|0x33b820, 0xa18:one=0x0|0x1a0c60|0x1af4c0|0x219a10|0x25b650|0x279950|0x27a0b0|0x2e9760|0x303d40|0x30c5b0|0x30d0e0|0x314d70|0x33b920|0x34ef50|0x35fd70|0x36a430|0x39fdd0|0x3c9a10|0x3cbde0|0x3d0e80|0x3d2d80, 0xa1c:one=0x0|0x1a0bf0|0x1af4b0|0x25b640|0x33b870|0x34ef10|0x3cbdd0}, data[0xbd0]*{0x4:one=0x0|0x2376d0, 0x8:one=0x0|0x235860, 0xc:one=0x0|0x2353f0, 0x10:one=0x0|0x19bdd0|0x1ab6a0|0x258cb0|0x277cb0|0x2e9470|0x2f2b20|0x2f3220|0x301790|0x30cbf0|0x314d10|0x3334b0|0x337f50|0x34d060|0x35fcc0|0x36a370|0x39fd10|0x3c94b0|0x3cb8e0|0x3d0830, 0x14:ptr=data[0x4]*, 0x18:ptr=data[0x4]*, 0x1c:ptr=data[0x4]*, 0x20:ptr=data[0x4]*, 0x2c:ptr=data[0x4]*, 0x30:ptr=data[0x4]*, 0x34:ptr=data[0x4]*, 0x38:ptr=data[0x4]*, 0x3c:ptr=data[0x4]*, 0x40:ptr=data[0x4]*, 0x44:ptr=data[0x4]*, 0x48:ptr=data[0x4]*, 0x4c:ptr=data[0x4]*, 0x50:ptr=data[0x4]*, 0x54:ptr=data[0x4]*, 0x58:ptr=data[0x4]*, 0x5c:ptr=data[0x4]*, 0x60:ptr=data[0x4]*, 0x64:ptr=data[0x4]*, 0x68:ptr=data[0x4]*, 0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0xe0:ptr=data[0x4]*, 0xe4:ptr=data[0x4]*, 0xe8:ptr=data[0x4]*, 0xec:ptr=data[0x4]*, 0xf0:ptr=data[0x4]*, 0xf4:ptr=data[0x4]*, 0xf8:ptr=data[0x4]*, 0xfc:ptr=data[0x4]*, 0x100:ptr=data[0x4]*, 0x104:ptr=data[0x4]*, 0x108:ptr=data[0x4]*, 0x10c:ptr=data[0x4]*, 0x110:ptr=data[0x4]*, 0x114:ptr=data[0x4]*, 0x118:ptr=data[0x4]*, 0x11c:ptr=data[0x4]*, 0x120:ptr=data[0x4]*, 0x124:ptr=data[0x4]*, 0x194:ptr=data[0x4]*, 0x198:ptr=data[0x4]*, 0x19c:ptr=data[0x4]*, 0x1a0:ptr=data[0x4]*, 0x1a4:ptr=data[0x4]*, 0x1a8:ptr=data[0x4]*, 0x1ac:ptr=data[0x4]*, 0x1b0:ptr=data[0x4]*, 0x1b4:ptr=data[0x4]*, 0x1b8:ptr=data[0x4]*, 0x1bc:ptr=data[0x4]*, 0x1c0:ptr=data[0x4]*, 0x1c4:ptr=data[0x4]*, 0x1c8:ptr=data[0x4]*, 0x1cc:ptr=data[0x4]*, 0x1d0:ptr=data[0x4]*, 0x1d4:ptr=data[0x4]*, 0x1d8:ptr=data[0x4]*, 0x248:ptr=data[0x4]*, 0x24c:ptr=data[0x4]*, 0x250:ptr=data[0x4]*, 0x254:ptr=data[0x4]*, 0x258:ptr=data[0x4]*, 0x25c:ptr=data[0x4]*, 0x260:ptr=data[0x4]*, 0x264:ptr=data[0x4]*, 0x268:ptr=data[0x4]*, 0x26c:ptr=data[0x4]*, 0x270:ptr=data[0x4]*, 0x274:ptr=data[0x4]*, 0x278:ptr=data[0x4]*, 0x27c:ptr=data[0x4]*, 0x280:ptr=data[0x4]*, 0x284:ptr=data[0x4]*, 0x288:ptr=data[0x4]*, 0x28c:ptr=data[0x4]*, 0x2fc:ptr=data[0x4]*, 0x300:ptr=data[0x4]*, 0x304:ptr=data[0x4]*, 0x308:ptr=data[0x4]*, 0x30c:ptr=data[0x4]*, 0x310:ptr=data[0x4]*, 0x314:ptr=data[0x4]*, 0x318:ptr=data[0x4]*, 0x31c:ptr=data[0x4]*, 0x320:ptr=data[0x4]*, 0x324:ptr=data[0x4]*, 0x328:ptr=data[0x4]*, 0x32c:ptr=data[0x4]*, 0x330:ptr=data[0x4]*, 0x334:ptr=data[0x4]*, 0x338:ptr=data[0x4]*}, int{0..4}) state{ram}"),
    (0x19f9c0, "void(data[0xa30]*{0x40:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xbc:ptr=data[0x4]*, 0xc0:ptr=data[0x4]*, 0xc4:ptr=f32[4]*, 0xc8:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xcc:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x4:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}}, 0x20:ptr=data[0x8]*{0x4:ptr=data[0x8]*{0x4:u32=0..0}}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0xd0:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0xd8:ptr=f32[4]*, 0xdc:ptr=data[0x4]*, 0xe0:ptr=data[0x40]*, 0x170:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0x7c:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:u32=0..0, 0x4:u32=0..0}, 0x20:ptr=data[0x8]*{0x4:u32=0..0}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0x80:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0x88:ptr=f32[4]*, 0x8c:ptr=data[0x4]*, 0x90:ptr=data[0x40]*, 0x120:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:u32=0..0, 0x30:u32=0..0, 0x40:u32=0..0}, 0x7c:ptr=data[0x180]*{0x14:u32=0..0, 0x20:u32=0..0, 0x24:u32=0..0, 0x28:u32=0..0, 0x30:u32=0..0, 0x34:u32=0..0, 0x38:u32=0..0, 0x3c:u32=0..0, 0x40:u32=0..0, 0x44:u32=0..0, 0x48:u32=0..0, 0x4c:u32=0..0, 0x50:u32=0..0, 0x54:u32=0..0, 0x58:u32=0..0, 0x5c:u32=0..0, 0x60:u32=0..0, 0x64:u32=0..0, 0x68:u32=0..0, 0x6c:u32=0..0, 0x80:u32=0..0, 0x8c:u32=0..0}, 0x80:ptr=data[0xe0]*{0xd0:u32=0..0}, 0x88:ptr=f32[4]*, 0x8c:u32=0..0, 0x90:u32=0..0, 0x120:u32=0..0, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x174:u32=0..0, 0x180:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1a0:u32=0..0, 0x1ac:u32=0..0, 0x1b0:u32=0..0, 0x1b4:u32=0..0, 0x1b8:u32=0..0, 0x1bc:u32=0..0, 0x1c0:u32=0..0, 0x1c4:u32=0..0, 0x1d8:u32=0..0, 0x1dc:u32=0..0, 0x1e0:u32=0..0, 0x1e4:u32=0..0, 0x1e8:u32=0..0, 0x1ec:u32=0..0, 0x200:one=0x4b0950|0x4b0960, 0x210:u32=0..0, 0x214:u32=0..0, 0x218:u32=0..0, 0x21c:u32=0..0, 0x220:u32=0..0, 0x224:u32=0..0, 0x22c:u32=0..0, 0x230:u32=0..0, 0x234:u32=0..0, 0x284:u32=0..0, 0x288:u32=0..0, 0x324:u32=0..0, 0x360:u32=0..0, 0x364:u32=0..0, 0x368:u32=0..0, 0x38c:u32=0..0, 0x3a0:one=0x0|0x2991a0|0x29f830|0x2a69f0|0x2ef910|0x2efaa0|0x2efbc0|0x2f3b20|0x3045d0|0x30c9f0|0x323960|0x324240|0x328480|0x328e80|0x329140|0x329b70|0x333230|0x333490|0x334a20|0x34f860|0x353840|0x353d00|0x353ec0|0x3833f0|0x383590|0x3838e0|0x383d80|0x383fb0|0x386dd0|0x38a950|0x38afe0|0x38b430, 0x3b0:u32=0..0, 0x3b8:u32=0..0, 0x3bc:u32=0..0, 0x3cc:u32=0..0, 0x3d4:u32=0..0, 0x424:u32=0..0, 0x434:u32=0..0, 0x438:u32=0..0, 0x440:u32=0..0, 0x444:u32=0..0, 0x47c:u32=0..0, 0x480:u32=0..0, 0x484:u32=0..0, 0x4d4:u32=0..0, 0x4e8:u32=0..0, 0x514:u32=0..0, 0x518:u32=0..0, 0x51c:u32=0..0, 0x520:u32=0..0, 0x524:u32=0..0, 0x528:u32=0..0, 0x52c:u32=0..0, 0x530:u32=0..0, 0x534:u32=0..0, 0x538:u32=0..0, 0x53c:u32=0..0, 0x540:u32=0..0, 0x544:u32=0..0, 0x628:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x678:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x694:one=0x0|0x1a1880|0x219d50, 0x6b4:one=0x0|0x256390|0x3c8020, 0x6b8:one=0x0|0x24fcd0|0x336c20|0x37de60|0x38d670|0x392fe0|0x3a2900|0x3ace40|0x3d3430, 0x6bc:one=0x0|0x24a630|0x2e9280, 0x6c0:one=0x0|0x250f70, 0x6c4:one=0x0|0x24b590|0x2b2b60|0x38e680|0x393d80, 0x6c8:one=0x0|0x19af70|0x1aaac0|0x250ab0|0x2583a0|0x277920|0x2b2c30|0x2e91a0|0x3013b0|0x30ca50|0x314bf0|0x332f70|0x337890|0x34ce10|0x34fb00|0x355200|0x362140|0x364af0|0x36a1f0|0x370ef0|0x37e560|0x38e1f0|0x393840|0x39e310|0x39f980|0x3a3230|0x3acee0|0x3bc0d0|0x3c8210|0x3c9310|0x3c9cc0|0x3cb790, 0x6d0:one=0x0|0x1a8e30|0x277490|0x2fff80|0x336f60|0x354330|0x3642f0|0x36f900|0x38d950, 0x6d4:one=0x0|0x277400|0x2fff30, 0x6d8:one=0x0|0x1a8d30|0x2f31d0, 0x6dc:one=0x0|0x19a4d0|0x1aa4c0|0x257b50|0x321320|0x321a50|0x3222d0|0x3373f0|0x34bc00|0x3644d0, 0x768:one=0x0|0x1cc830, 0xa04:one=0x0|0x1a0b50|0x1af470|0x25b600|0x2798a0|0x2e9750|0x303d00|0x30d070|0x314d60|0x33ab20|0x34eed0|0x34f880|0x35fcb0|0x36a420|0x39fdc0|0x3c99e0|0x3cbdc0|0x3d0e70, 0xa0c:one=0x0|0x1a0b00|0x1af420|0x25b5e0|0x279770|0x2e9730|0x2f3120|0x2f3440|0x303ce0|0x30c590|0x30d050|0x314d40|0x33aad0|0x34ee80|0x35fd20|0x36a3d0|0x39fd70|0x3c9990|0x3cbd70|0x3d0890|0x3d2d30, 0xa10:one=0x0|0x19f9c0|0x1ad8c0|0x25a500|0x278110|0x2e9630|0x3020a0|0x30ccd0|0x314d20|0x3393c0|0x34e9a0|0x35fcd0|0x36a380|0x39fd20|0x3c94c0|0x3cb8f0|0x3d0840, 0xa14:one=0x0|0x33b820, 0xa18:one=0x0|0x1a0c60|0x1af4c0|0x219a10|0x25b650|0x279950|0x27a0b0|0x2e9760|0x303d40|0x30c5b0|0x30d0e0|0x314d70|0x33b920|0x34ef50|0x35fd70|0x36a430|0x39fdd0|0x3c9a10|0x3cbde0|0x3d0e80|0x3d2d80, 0xa1c:one=0x0|0x1a0bf0|0x1af4b0|0x25b640|0x33b870|0x34ef10|0x3cbdd0}, data[0xbd0]*{0x4:one=0x0|0x2376d0, 0x8:one=0x0|0x235860, 0xc:one=0x0|0x2353f0, 0x10:one=0x0|0x19bdd0|0x1ab6a0|0x258cb0|0x277cb0|0x2e9470|0x2f2b20|0x2f3220|0x301790|0x30cbf0|0x314d10|0x3334b0|0x337f50|0x34d060|0x35fcc0|0x36a370|0x39fd10|0x3c94b0|0x3cb8e0|0x3d0830, 0x14:ptr=data[0x4]*, 0x18:ptr=data[0x4]*, 0x1c:ptr=data[0x4]*, 0x20:ptr=data[0x4]*, 0x2c:ptr=data[0x4]*, 0x30:ptr=data[0x4]*, 0x34:ptr=data[0x4]*, 0x38:ptr=data[0x4]*, 0x3c:ptr=data[0x4]*, 0x40:ptr=data[0x4]*, 0x44:ptr=data[0x4]*, 0x48:ptr=data[0x4]*, 0x4c:ptr=data[0x4]*, 0x50:ptr=data[0x4]*, 0x54:ptr=data[0x4]*, 0x58:ptr=data[0x4]*, 0x5c:ptr=data[0x4]*, 0x60:ptr=data[0x4]*, 0x64:ptr=data[0x4]*, 0x68:ptr=data[0x4]*, 0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0xe0:ptr=data[0x4]*, 0xe4:ptr=data[0x4]*, 0xe8:ptr=data[0x4]*, 0xec:ptr=data[0x4]*, 0xf0:ptr=data[0x4]*, 0xf4:ptr=data[0x4]*, 0xf8:ptr=data[0x4]*, 0xfc:ptr=data[0x4]*, 0x100:ptr=data[0x4]*, 0x104:ptr=data[0x4]*, 0x108:ptr=data[0x4]*, 0x10c:ptr=data[0x4]*, 0x110:ptr=data[0x4]*, 0x114:ptr=data[0x4]*, 0x118:ptr=data[0x4]*, 0x11c:ptr=data[0x4]*, 0x120:ptr=data[0x4]*, 0x124:ptr=data[0x4]*, 0x194:ptr=data[0x4]*, 0x198:ptr=data[0x4]*, 0x19c:ptr=data[0x4]*, 0x1a0:ptr=data[0x4]*, 0x1a4:ptr=data[0x4]*, 0x1a8:ptr=data[0x4]*, 0x1ac:ptr=data[0x4]*, 0x1b0:ptr=data[0x4]*, 0x1b4:ptr=data[0x4]*, 0x1b8:ptr=data[0x4]*, 0x1bc:ptr=data[0x4]*, 0x1c0:ptr=data[0x4]*, 0x1c4:ptr=data[0x4]*, 0x1c8:ptr=data[0x4]*, 0x1cc:ptr=data[0x4]*, 0x1d0:ptr=data[0x4]*, 0x1d4:ptr=data[0x4]*, 0x1d8:ptr=data[0x4]*, 0x248:ptr=data[0x4]*, 0x24c:ptr=data[0x4]*, 0x250:ptr=data[0x4]*, 0x254:ptr=data[0x4]*, 0x258:ptr=data[0x4]*, 0x25c:ptr=data[0x4]*, 0x260:ptr=data[0x4]*, 0x264:ptr=data[0x4]*, 0x268:ptr=data[0x4]*, 0x26c:ptr=data[0x4]*, 0x270:ptr=data[0x4]*, 0x274:ptr=data[0x4]*, 0x278:ptr=data[0x4]*, 0x27c:ptr=data[0x4]*, 0x280:ptr=data[0x4]*, 0x284:ptr=data[0x4]*, 0x288:ptr=data[0x4]*, 0x28c:ptr=data[0x4]*, 0x2fc:ptr=data[0x4]*, 0x300:ptr=data[0x4]*, 0x304:ptr=data[0x4]*, 0x308:ptr=data[0x4]*, 0x30c:ptr=data[0x4]*, 0x310:ptr=data[0x4]*, 0x314:ptr=data[0x4]*, 0x318:ptr=data[0x4]*, 0x31c:ptr=data[0x4]*, 0x320:ptr=data[0x4]*, 0x324:ptr=data[0x4]*, 0x328:ptr=data[0x4]*, 0x32c:ptr=data[0x4]*, 0x330:ptr=data[0x4]*, 0x334:ptr=data[0x4]*, 0x338:ptr=data[0x4]*}, int{0..4})"),
    (0x25a500, "void(ptr, ptr, int{0..7})"),
    (0x34e9a0, "void(data[0xa30]*{0x40:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xbc:ptr=data[0x4]*, 0xc0:ptr=data[0x4]*, 0xc4:ptr=f32[4]*, 0xc8:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xcc:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x4:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}}, 0x20:ptr=data[0x8]*{0x4:ptr=data[0x8]*{0x4:u32=0..0}}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0xd0:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0xd8:ptr=f32[4]*, 0xdc:ptr=data[0x4]*, 0xe0:ptr=data[0x40]*, 0x170:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0x7c:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:u32=0..0, 0x4:u32=0..0}, 0x20:ptr=data[0x8]*{0x4:u32=0..0}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0x80:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0x88:ptr=f32[4]*, 0x8c:ptr=data[0x4]*, 0x90:ptr=data[0x40]*, 0x120:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:u32=0..0, 0x30:u32=0..0, 0x40:u32=0..0}, 0x7c:ptr=data[0x180]*{0x14:u32=0..0, 0x20:u32=0..0, 0x24:u32=0..0, 0x28:u32=0..0, 0x30:u32=0..0, 0x34:u32=0..0, 0x38:u32=0..0, 0x3c:u32=0..0, 0x40:u32=0..0, 0x44:u32=0..0, 0x48:u32=0..0, 0x4c:u32=0..0, 0x50:u32=0..0, 0x54:u32=0..0, 0x58:u32=0..0, 0x5c:u32=0..0, 0x60:u32=0..0, 0x64:u32=0..0, 0x68:u32=0..0, 0x6c:u32=0..0, 0x80:u32=0..0, 0x8c:u32=0..0}, 0x80:ptr=data[0xe0]*{0xd0:u32=0..0}, 0x88:ptr=f32[4]*, 0x8c:u32=0..0, 0x90:u32=0..0, 0x120:u32=0..0, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x174:u32=0..0, 0x180:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1a0:u32=0..0, 0x1ac:u32=0..0, 0x1b0:u32=0..0, 0x1b4:u32=0..0, 0x1b8:u32=0..0, 0x1bc:u32=0..0, 0x1c0:u32=0..0, 0x1c4:u32=0..0, 0x1d8:u32=0..0, 0x1dc:u32=0..0, 0x1e0:u32=0..0, 0x1e4:u32=0..0, 0x1e8:u32=0..0, 0x1ec:u32=0..0, 0x200:one=0x4b0950|0x4b0960, 0x210:u32=0..0, 0x214:u32=0..0, 0x218:u32=0..0, 0x21c:u32=0..0, 0x220:u32=0..0, 0x224:u32=0..0, 0x22c:u32=0..0, 0x230:u32=0..0, 0x234:u32=0..0, 0x284:u32=0..0, 0x288:u32=0..0, 0x324:u32=0..0, 0x360:u32=0..0, 0x364:u32=0..0, 0x368:u32=0..0, 0x38c:u32=0..0, 0x3a0:one=0x0|0x2991a0|0x29f830|0x2a69f0|0x2ef910|0x2efaa0|0x2efbc0|0x2f3b20|0x3045d0|0x30c9f0|0x323960|0x324240|0x328480|0x328e80|0x329140|0x329b70|0x333230|0x333490|0x334a20|0x34f860|0x353840|0x353d00|0x353ec0|0x3833f0|0x383590|0x3838e0|0x383d80|0x383fb0|0x386dd0|0x38a950|0x38afe0|0x38b430, 0x3b0:u32=0..0, 0x3b8:u32=0..0, 0x3bc:u32=0..0, 0x3cc:u32=0..0, 0x3d4:u32=0..0, 0x424:u32=0..0, 0x434:u32=0..0, 0x438:u32=0..0, 0x440:u32=0..0, 0x444:u32=0..0, 0x47c:u32=0..0, 0x480:u32=0..0, 0x484:u32=0..0, 0x4d4:u32=0..0, 0x4e8:u32=0..0, 0x514:u32=0..0, 0x518:u32=0..0, 0x51c:u32=0..0, 0x520:u32=0..0, 0x524:u32=0..0, 0x528:u32=0..0, 0x52c:u32=0..0, 0x530:u32=0..0, 0x534:u32=0..0, 0x538:u32=0..0, 0x53c:u32=0..0, 0x540:u32=0..0, 0x544:u32=0..0, 0x628:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x678:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x694:one=0x0|0x1a1880|0x219d50, 0x6b4:one=0x0|0x256390|0x3c8020, 0x6b8:one=0x0|0x24fcd0|0x336c20|0x37de60|0x38d670|0x392fe0|0x3a2900|0x3ace40|0x3d3430, 0x6bc:one=0x0|0x24a630|0x2e9280, 0x6c0:one=0x0|0x250f70, 0x6c4:one=0x0|0x24b590|0x2b2b60|0x38e680|0x393d80, 0x6c8:one=0x0|0x19af70|0x1aaac0|0x250ab0|0x2583a0|0x277920|0x2b2c30|0x2e91a0|0x3013b0|0x30ca50|0x314bf0|0x332f70|0x337890|0x34ce10|0x34fb00|0x355200|0x362140|0x364af0|0x36a1f0|0x370ef0|0x37e560|0x38e1f0|0x393840|0x39e310|0x39f980|0x3a3230|0x3acee0|0x3bc0d0|0x3c8210|0x3c9310|0x3c9cc0|0x3cb790, 0x6d0:one=0x0|0x1a8e30|0x277490|0x2fff80|0x336f60|0x354330|0x3642f0|0x36f900|0x38d950, 0x6d4:one=0x0|0x277400|0x2fff30, 0x6d8:one=0x0|0x1a8d30|0x2f31d0, 0x6dc:one=0x0|0x19a4d0|0x1aa4c0|0x257b50|0x321320|0x321a50|0x3222d0|0x3373f0|0x34bc00|0x3644d0, 0x768:one=0x0|0x1cc830, 0xa04:one=0x0|0x1a0b50|0x1af470|0x25b600|0x2798a0|0x2e9750|0x303d00|0x30d070|0x314d60|0x33ab20|0x34eed0|0x34f880|0x35fcb0|0x36a420|0x39fdc0|0x3c99e0|0x3cbdc0|0x3d0e70, 0xa0c:one=0x0|0x1a0b00|0x1af420|0x25b5e0|0x279770|0x2e9730|0x2f3120|0x2f3440|0x303ce0|0x30c590|0x30d050|0x314d40|0x33aad0|0x34ee80|0x35fd20|0x36a3d0|0x39fd70|0x3c9990|0x3cbd70|0x3d0890|0x3d2d30, 0xa10:one=0x0|0x19f9c0|0x1ad8c0|0x25a500|0x278110|0x2e9630|0x3020a0|0x30ccd0|0x314d20|0x3393c0|0x34e9a0|0x35fcd0|0x36a380|0x39fd20|0x3c94c0|0x3cb8f0|0x3d0840, 0xa14:one=0x0|0x33b820, 0xa18:one=0x0|0x1a0c60|0x1af4c0|0x219a10|0x25b650|0x279950|0x27a0b0|0x2e9760|0x303d40|0x30c5b0|0x30d0e0|0x314d70|0x33b920|0x34ef50|0x35fd70|0x36a430|0x39fdd0|0x3c9a10|0x3cbde0|0x3d0e80|0x3d2d80, 0xa1c:one=0x0|0x1a0bf0|0x1af4b0|0x25b640|0x33b870|0x34ef10|0x3cbdd0}, data[0xbd0]*{0x4:one=0x0|0x2376d0, 0x8:one=0x0|0x235860, 0xc:one=0x0|0x2353f0, 0x10:one=0x0|0x19bdd0|0x1ab6a0|0x258cb0|0x277cb0|0x2e9470|0x2f2b20|0x2f3220|0x301790|0x30cbf0|0x314d10|0x3334b0|0x337f50|0x34d060|0x35fcc0|0x36a370|0x39fd10|0x3c94b0|0x3cb8e0|0x3d0830, 0x14:ptr=data[0x4]*, 0x18:ptr=data[0x4]*, 0x1c:ptr=data[0x4]*, 0x20:ptr=data[0x4]*, 0x2c:ptr=data[0x4]*, 0x30:ptr=data[0x4]*, 0x34:ptr=data[0x4]*, 0x38:ptr=data[0x4]*, 0x3c:ptr=data[0x4]*, 0x40:ptr=data[0x4]*, 0x44:ptr=data[0x4]*, 0x48:ptr=data[0x4]*, 0x4c:ptr=data[0x4]*, 0x50:ptr=data[0x4]*, 0x54:ptr=data[0x4]*, 0x58:ptr=data[0x4]*, 0x5c:ptr=data[0x4]*, 0x60:ptr=data[0x4]*, 0x64:ptr=data[0x4]*, 0x68:ptr=data[0x4]*, 0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0xe0:ptr=data[0x4]*, 0xe4:ptr=data[0x4]*, 0xe8:ptr=data[0x4]*, 0xec:ptr=data[0x4]*, 0xf0:ptr=data[0x4]*, 0xf4:ptr=data[0x4]*, 0xf8:ptr=data[0x4]*, 0xfc:ptr=data[0x4]*, 0x100:ptr=data[0x4]*, 0x104:ptr=data[0x4]*, 0x108:ptr=data[0x4]*, 0x10c:ptr=data[0x4]*, 0x110:ptr=data[0x4]*, 0x114:ptr=data[0x4]*, 0x118:ptr=data[0x4]*, 0x11c:ptr=data[0x4]*, 0x120:ptr=data[0x4]*, 0x124:ptr=data[0x4]*, 0x194:ptr=data[0x4]*, 0x198:ptr=data[0x4]*, 0x19c:ptr=data[0x4]*, 0x1a0:ptr=data[0x4]*, 0x1a4:ptr=data[0x4]*, 0x1a8:ptr=data[0x4]*, 0x1ac:ptr=data[0x4]*, 0x1b0:ptr=data[0x4]*, 0x1b4:ptr=data[0x4]*, 0x1b8:ptr=data[0x4]*, 0x1bc:ptr=data[0x4]*, 0x1c0:ptr=data[0x4]*, 0x1c4:ptr=data[0x4]*, 0x1c8:ptr=data[0x4]*, 0x1cc:ptr=data[0x4]*, 0x1d0:ptr=data[0x4]*, 0x1d4:ptr=data[0x4]*, 0x1d8:ptr=data[0x4]*, 0x248:ptr=data[0x4]*, 0x24c:ptr=data[0x4]*, 0x250:ptr=data[0x4]*, 0x254:ptr=data[0x4]*, 0x258:ptr=data[0x4]*, 0x25c:ptr=data[0x4]*, 0x260:ptr=data[0x4]*, 0x264:ptr=data[0x4]*, 0x268:ptr=data[0x4]*, 0x26c:ptr=data[0x4]*, 0x270:ptr=data[0x4]*, 0x274:ptr=data[0x4]*, 0x278:ptr=data[0x4]*, 0x27c:ptr=data[0x4]*, 0x280:ptr=data[0x4]*, 0x284:ptr=data[0x4]*, 0x288:ptr=data[0x4]*, 0x28c:ptr=data[0x4]*, 0x2fc:ptr=data[0x4]*, 0x300:ptr=data[0x4]*, 0x304:ptr=data[0x4]*, 0x308:ptr=data[0x4]*, 0x30c:ptr=data[0x4]*, 0x310:ptr=data[0x4]*, 0x314:ptr=data[0x4]*, 0x318:ptr=data[0x4]*, 0x31c:ptr=data[0x4]*, 0x320:ptr=data[0x4]*, 0x324:ptr=data[0x4]*, 0x328:ptr=data[0x4]*, 0x32c:ptr=data[0x4]*, 0x330:ptr=data[0x4]*, 0x334:ptr=data[0x4]*, 0x338:ptr=data[0x4]*, 0x6e0:ptr=data[0x220]*}, int{0..3})"),
    (0x3393c0, "void(ptr, ptr, int{0..15})"),
    (0x3c9990, "void(ptr, data[0x100]*{0x2c:ptr=ptr}, int{0..5})"),
    (0x3cbd70, "void(data[0xa30]*{0x40:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xbc:ptr=data[0x4]*, 0xc0:ptr=data[0x4]*, 0xc4:ptr=f32[4]*, 0xc8:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:ptr=data[0xc]*, 0x8:ptr=data[0xc]*, 0xc:ptr=data[0x4]*, 0x10:ptr=data[0x4]*, 0x14:ptr=data[0x4]*}, 0x40:ptr=data[0x8]*}, 0xcc:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x4:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}}, 0x20:ptr=data[0x8]*{0x4:ptr=data[0x8]*{0x4:u32=0..0}}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0xd0:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0xd8:ptr=f32[4]*, 0xdc:ptr=data[0x4]*, 0xe0:ptr=data[0x40]*, 0x170:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0x7c:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:u32=0..0, 0x4:u32=0..0}, 0x20:ptr=data[0x8]*{0x4:u32=0..0}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0x80:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0x88:ptr=f32[4]*, 0x8c:ptr=data[0x4]*, 0x90:ptr=data[0x40]*, 0x120:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:u32=0..0, 0x30:u32=0..0, 0x40:u32=0..0}, 0x7c:ptr=data[0x180]*{0x14:u32=0..0, 0x20:u32=0..0, 0x24:u32=0..0, 0x28:u32=0..0, 0x30:u32=0..0, 0x34:u32=0..0, 0x38:u32=0..0, 0x3c:u32=0..0, 0x40:u32=0..0, 0x44:u32=0..0, 0x48:u32=0..0, 0x4c:u32=0..0, 0x50:u32=0..0, 0x54:u32=0..0, 0x58:u32=0..0, 0x5c:u32=0..0, 0x60:u32=0..0, 0x64:u32=0..0, 0x68:u32=0..0, 0x6c:u32=0..0, 0x80:u32=0..0, 0x8c:u32=0..0, 0x150:ptr=ptr}, 0x80:ptr=data[0xe0]*{0xd0:u32=0..0}, 0x88:ptr=f32[4]*, 0x8c:u32=0..0, 0x90:u32=0..0, 0x120:u32=0..0, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x174:u32=0..0, 0x180:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1a0:u32=0..0, 0x1ac:u32=0..0, 0x1b0:u32=0..0, 0x1b4:u32=0..0, 0x1b8:u32=0..0, 0x1bc:u32=0..0, 0x1c0:u32=0..0, 0x1c4:u32=0..0, 0x1d8:u32=0..0, 0x1dc:u32=0..0, 0x1e0:u32=0..0, 0x1e4:u32=0..0, 0x1e8:u32=0..0, 0x1ec:u32=0..0, 0x200:one=0x4b0950|0x4b0960, 0x210:u32=0..0, 0x214:u32=0..0, 0x218:u32=0..0, 0x21c:u32=0..0, 0x220:u32=0..0, 0x224:u32=0..0, 0x22c:u32=0..0, 0x230:u32=0..0, 0x234:u32=0..0, 0x284:u32=0..0, 0x288:u32=0..0, 0x324:u32=0..0, 0x360:u32=0..0, 0x364:u32=0..0, 0x368:u32=0..0, 0x38c:u32=0..0, 0x3a0:one=0x0|0x2991a0|0x29f830|0x2a69f0|0x2ef910|0x2efaa0|0x2efbc0|0x2f3b20|0x3045d0|0x30c9f0|0x323960|0x324240|0x328480|0x328e80|0x329140|0x329b70|0x333230|0x333490|0x334a20|0x34f860|0x353840|0x353d00|0x353ec0|0x3833f0|0x383590|0x3838e0|0x383d80|0x383fb0|0x386dd0|0x38a950|0x38afe0|0x38b430, 0x3b0:u32=0..0, 0x3b8:u32=0..0, 0x3bc:u32=0..0, 0x3cc:u32=0..0, 0x3d4:u32=0..0, 0x424:u32=0..0, 0x434:u32=0..0, 0x438:u32=0..0, 0x440:u32=0..0, 0x444:u32=0..0, 0x47c:u32=0..0, 0x480:u32=0..0, 0x484:u32=0..0, 0x4d4:u32=0..0, 0x4e8:u32=0..0, 0x514:u32=0..0, 0x518:u32=0..0, 0x51c:u32=0..0, 0x520:u32=0..0, 0x524:u32=0..0, 0x528:u32=0..0, 0x52c:u32=0..0, 0x530:u32=0..0, 0x534:u32=0..0, 0x538:u32=0..0, 0x53c:u32=0..0, 0x540:u32=0..0, 0x544:u32=0..0, 0x628:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x678:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x694:one=0x0|0x1a1880|0x219d50, 0x6b4:one=0x0|0x256390|0x3c8020, 0x6b8:one=0x0|0x24fcd0|0x336c20|0x37de60|0x38d670|0x392fe0|0x3a2900|0x3ace40|0x3d3430, 0x6bc:one=0x0|0x24a630|0x2e9280, 0x6c0:one=0x0|0x250f70, 0x6c4:one=0x0|0x24b590|0x2b2b60|0x38e680|0x393d80, 0x6c8:one=0x0|0x19af70|0x1aaac0|0x250ab0|0x2583a0|0x277920|0x2b2c30|0x2e91a0|0x3013b0|0x30ca50|0x314bf0|0x332f70|0x337890|0x34ce10|0x34fb00|0x355200|0x362140|0x364af0|0x36a1f0|0x370ef0|0x37e560|0x38e1f0|0x393840|0x39e310|0x39f980|0x3a3230|0x3acee0|0x3bc0d0|0x3c8210|0x3c9310|0x3c9cc0|0x3cb790, 0x6d0:one=0x0|0x1a8e30|0x277490|0x2fff80|0x336f60|0x354330|0x3642f0|0x36f900|0x38d950, 0x6d4:one=0x0|0x277400|0x2fff30, 0x6d8:one=0x0|0x1a8d30|0x2f31d0, 0x6dc:one=0x0|0x19a4d0|0x1aa4c0|0x257b50|0x321320|0x321a50|0x3222d0|0x3373f0|0x34bc00|0x3644d0, 0x768:one=0x0|0x1cc830, 0xa04:one=0x0|0x1a0b50|0x1af470|0x25b600|0x2798a0|0x2e9750|0x303d00|0x30d070|0x314d60|0x33ab20|0x34eed0|0x34f880|0x35fcb0|0x36a420|0x39fdc0|0x3c99e0|0x3cbdc0|0x3d0e70, 0xa0c:one=0x0|0x1a0b00|0x1af420|0x25b5e0|0x279770|0x2e9730|0x2f3120|0x2f3440|0x303ce0|0x30c590|0x30d050|0x314d40|0x33aad0|0x34ee80|0x35fd20|0x36a3d0|0x39fd70|0x3c9990|0x3cbd70|0x3d0890|0x3d2d30, 0xa10:one=0x0|0x19f9c0|0x1ad8c0|0x25a500|0x278110|0x2e9630|0x3020a0|0x30ccd0|0x314d20|0x3393c0|0x34e9a0|0x35fcd0|0x36a380|0x39fd20|0x3c94c0|0x3cb8f0|0x3d0840, 0xa14:one=0x0|0x33b820, 0xa18:one=0x0|0x1a0c60|0x1af4c0|0x219a10|0x25b650|0x279950|0x27a0b0|0x2e9760|0x303d40|0x30c5b0|0x30d0e0|0x314d70|0x33b920|0x34ef50|0x35fd70|0x36a430|0x39fdd0|0x3c9a10|0x3cbde0|0x3d0e80|0x3d2d80, 0xa1c:one=0x0|0x1a0bf0|0x1af4b0|0x25b640|0x33b870|0x34ef10|0x3cbdd0}, data[0xbd0]*{0x4:one=0x0|0x2376d0, 0x8:one=0x0|0x235860, 0xc:one=0x0|0x2353f0, 0x10:one=0x0|0x19bdd0|0x1ab6a0|0x258cb0|0x277cb0|0x2e9470|0x2f2b20|0x2f3220|0x301790|0x30cbf0|0x314d10|0x3334b0|0x337f50|0x34d060|0x35fcc0|0x36a370|0x39fd10|0x3c94b0|0x3cb8e0|0x3d0830, 0x14:ptr=data[0x4]*, 0x18:ptr=data[0x4]*, 0x1c:ptr=data[0x4]*, 0x20:ptr=data[0x4]*, 0x2c:ptr=data[0x4]*, 0x30:ptr=data[0x4]*, 0x34:ptr=data[0x4]*, 0x38:ptr=data[0x4]*, 0x3c:ptr=data[0x4]*, 0x40:ptr=data[0x4]*, 0x44:ptr=data[0x4]*, 0x48:ptr=data[0x4]*, 0x4c:ptr=data[0x4]*, 0x50:ptr=data[0x4]*, 0x54:ptr=data[0x4]*, 0x58:ptr=data[0x4]*, 0x5c:ptr=data[0x4]*, 0x60:ptr=data[0x4]*, 0x64:ptr=data[0x4]*, 0x68:ptr=data[0x4]*, 0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0xe0:ptr=data[0x4]*, 0xe4:ptr=data[0x4]*, 0xe8:ptr=data[0x4]*, 0xec:ptr=data[0x4]*, 0xf0:ptr=data[0x4]*, 0xf4:ptr=data[0x4]*, 0xf8:ptr=data[0x4]*, 0xfc:ptr=data[0x4]*, 0x100:ptr=data[0x4]*, 0x104:ptr=data[0x4]*, 0x108:ptr=data[0x4]*, 0x10c:ptr=data[0x4]*, 0x110:ptr=data[0x4]*, 0x114:ptr=data[0x4]*, 0x118:ptr=data[0x4]*, 0x11c:ptr=data[0x4]*, 0x120:ptr=data[0x4]*, 0x124:ptr=data[0x4]*, 0x194:ptr=data[0x4]*, 0x198:ptr=data[0x4]*, 0x19c:ptr=data[0x4]*, 0x1a0:ptr=data[0x4]*, 0x1a4:ptr=data[0x4]*, 0x1a8:ptr=data[0x4]*, 0x1ac:ptr=data[0x4]*, 0x1b0:ptr=data[0x4]*, 0x1b4:ptr=data[0x4]*, 0x1b8:ptr=data[0x4]*, 0x1bc:ptr=data[0x4]*, 0x1c0:ptr=data[0x4]*, 0x1c4:ptr=data[0x4]*, 0x1c8:ptr=data[0x4]*, 0x1cc:ptr=data[0x4]*, 0x1d0:ptr=data[0x4]*, 0x1d4:ptr=data[0x4]*, 0x1d8:ptr=data[0x4]*, 0x248:ptr=data[0x4]*, 0x24c:ptr=data[0x4]*, 0x250:ptr=data[0x4]*, 0x254:ptr=data[0x4]*, 0x258:ptr=data[0x4]*, 0x25c:ptr=data[0x4]*, 0x260:ptr=data[0x4]*, 0x264:ptr=data[0x4]*, 0x268:ptr=data[0x4]*, 0x26c:ptr=data[0x4]*, 0x270:ptr=data[0x4]*, 0x274:ptr=data[0x4]*, 0x278:ptr=data[0x4]*, 0x27c:ptr=data[0x4]*, 0x280:ptr=data[0x4]*, 0x284:ptr=data[0x4]*, 0x288:ptr=data[0x4]*, 0x28c:ptr=data[0x4]*, 0x2fc:ptr=data[0x4]*, 0x300:ptr=data[0x4]*, 0x304:ptr=data[0x4]*, 0x308:ptr=data[0x4]*, 0x30c:ptr=data[0x4]*, 0x310:ptr=data[0x4]*, 0x314:ptr=data[0x4]*, 0x318:ptr=data[0x4]*, 0x31c:ptr=data[0x4]*, 0x320:ptr=data[0x4]*, 0x324:ptr=data[0x4]*, 0x328:ptr=data[0x4]*, 0x32c:ptr=data[0x4]*, 0x330:ptr=data[0x4]*, 0x334:ptr=data[0x4]*, 0x338:ptr=data[0x4]*, 0xad0:ptr=ptr}, int{0..3})"),
    // EFC_PCKT_SYS::move(callback): walks the packet list from +0x8 and
    // calls the callback on each packet. The mangled name's trailing uint
    // is never read.
    (0x1ed2e0, "uint(ptr, ptr)"),
    // EM_CONTROLLER::om_equip(core, a, b, c, slot): the core's +0x8 type
    // (3 tables) and +0x9 kind pick a byte table; `slot` indexes it (16
    // bytes). Kinds 0..6 are filled in every type's table.
    (0x233b50, "ptr(ptr, data[0x100]*{0x8:u8=0..2, 0x9:u8=0..6}, int, int, int, int{0..15})"),
    // emf0_chop_wep_set(core, .., from, to, ..): `from` and `to` index the
    // core's bone matrices at +0xe0 (64 bytes each; the model has a few
    // dozen bones).
    (0x320bd0, "ptr(data[0xa00]*{0xe0:ptr=f32[512]*}, int, int, int{0..31}, int{0..31}, int, int)"),
    // LOCKON_MAN::sight_obstruct_check(.., obj, slot): the same type/kind
    // byte tables as om_equip pick a bone of the target's matrices at +0xe0;
    // `slot` indexes a 6-entry map (negative means bone 0).
    (0x173bf0, "int(ptr, ptr, ptr, data[0x100]*{0x8:u8=0..2, 0x9:u8=0..6, 0xe0:ptr=f32[512]*}, int{-1..5})"),
    // SHADOW::packet_scr_draw / packet_obj_draw(this, packet, model, part,
    // tex, ..): `part` picks a 0x180-byte part of the model's array at +0x7c
    // (its texture word at +0x68, matrices at +0xe0); `tex` indexes the
    // texture-register list at +0x1a0.
    (0x3bedd0, "ptr(ptr, data[0x100]*, data[0x200]*{0x7c:ptr=data[0x300]*{0x68:ptr=data[8]*, 0xe0:ptr=data[0x40]*, 0x1e8:ptr=data[8]*, 0x260:ptr=data[0x40]*}, 0x1a0:ptr=data[0x10]*{0x0:ptr=data[8]*, 0x4:ptr=data[8]*, 0x8:ptr=data[8]*, 0xc:ptr=data[8]*}}, int{0..1}, int{0..3})"),
    (0x3befa0, "ptr(ptr, data[0x100]*, data[0x200]*{0x7c:ptr=data[0x300]*{0x68:ptr=data[8]*, 0xe0:ptr=data[0x40]*, 0x1e8:ptr=data[8]*, 0x260:ptr=data[0x40]*}, 0x1a0:ptr=data[0x10]*{0x0:ptr=data[8]*, 0x4:ptr=data[8]*, 0x8:ptr=data[8]*, 0xc:ptr=data[8]*}}, int{0..1}, int{0..3}, int)"),
    // TEX_ANM::init(this, model, init_tbl): the table is 8-byte entries up
    // to a parts_no of -1 (the game's are static). Two entries, one naming a
    // group and one taking every group of its part (group_no -1), over a
    // model whose first two parts have a few groups each.
    (0x2e83a0, "ptr(data[0x40]*, data[0x100]*{0x78:ptr=data[0xa0]*{0x30:ptr=data[0x70]*, 0x34:u8=0..3, 0x80:ptr=data[0x70]*, 0x84:u8=0..3}}, data[0x18]*{0x0:u8=0..1, 0x1:u8=0..3, 0x4:ptr=data[0x40]*, 0x8:u8=0..1, 0x9:u8=255..255, 0xc:ptr=data[0x40]*, 0x10:u8=255..255})"),
    // WORLD_MAP section loaders: a1 is the loaded file, its section offsets point inside the buffer.
    (0x28a720, "int(ptr, data[0x200]*{0x4c:u32=0x50..0x50, 0x50:u32=0..2, 0x68:u32=0..3, 0x6c:u32=0x80..0x80, 0x78:u32=0..3, 0x7c:u32=0x80..0x80}, data[0x80]*)"),
    (0x28a890, "int(ptr, data[0x200]*{0x48:u32=0x50..0x50, 0x50:u32=0..3}, data[0x80]*)"),
    (0x28b500, "int(ptr, data[0x400]*{0x40:u32=0x60..0x60, 0x66:u16=1..8, 0x68:u16=1..4, 0x6c:u32=0x100..0x100, 0x70:u32=0x200..0x200, 0x7a:u16=1..8, 0x7c:u16=1..4, 0x80:u32=0x100..0x100, 0x84:u32=0x200..0x200, 0x58:u32=0x300..0x300}, data[0x80]*{0x24:u32=0..2})"),
    // screfc_focus: the game's one classSCREFC (base RAM), blur passes (power, +0x24) bounded.
    (0x2c1870, "void(int{5534336..5534336}, data[0x80]*{0x24:u32=0..4}) state{ram}"),
    // Screen effects on the game's one classSCREFC (base RAM), with the
    // effect's loop counts bounded to values a level sets.
    // random_noise: +0x10 colour count, +0x1c blend, +0x24/+0x28 cell scale in percent.
    (0x2c5580, "void(int{5534336..5534336}, data[0x80]*{0x10:u32=0..8, 0x1c:u32=0..3, 0x24:u32=50..200, 0x28:u32=50..200}) state{ram}"),
    // procedural_mist: +0x98 octaves.
    (0x2c7060, "void(int{5534336..5534336}, data[0xf0]*{0x98:u32=0..3}) state{ram}"),
    // lens_flare: +0x38 flare count, +0x3c maps (shape index at +2), shapes from +0xbc (stride 0x18, detail at +0x14).
    (0x2d1fd0, "void(int{5534336..5534336}, data[0x1b0]*{0x38:u32=0..3, 0x3e:u8=0..3, 0x42:u8=0..3, 0x46:u8=0..3, 0xd0:u8=1..16, 0xe8:u8=1..16, 0x100:u8=1..16, 0x118:u8=1..16}) state{ram}"),
    // directional_glow: +0x24 feedback, +0x28 detail.
    (0x2d5c30, "void(int{5534336..5534336}, data[0x90]*{0x24:u32=0..3, 0x28:u32=0..3}) state{ram}"),
    // star_glare: +0x3c feedback, +0x48 direction count.
    (0x2e0d70, "void(int{5534336..5534336}, data[0x68]*{0x3c:u32=0..3, 0x48:u32=0..4}) state{ram}"),
    // EFC_PCKT_SYS packet movers: three packets of the mover's size (mSize
    // at +4) whose use list runs from mTop (+8) through acyclic mNext links
    // (packet k links only to a lower one), so every walk ends; the free list
    // and mPrev indices stay inside the three. Checked with close running.
    (0x1ec6c0, "uint(data[0x220]*{0x4:u16=0xb0..0xb0, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0x18:u8=0..2, 0xc0:i16=1..1, 0xc2:i16=-1..0, 0xc4:i16=-1..2, 0xc8:u8=0..2, 0x170:i16=2..2, 0x172:i16=-1..1, 0x174:i16=-1..2, 0x178:u8=0..2}, f32[4]*)"), // move_line8_alpha
    (0x1ec8c0, "uint(data[0x220]*{0x4:u16=0xb0..0xb0, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0xc0:i16=1..1, 0xc2:i16=-1..0, 0xc4:i16=-1..2, 0x170:i16=2..2, 0x172:i16=-1..1, 0x174:i16=-1..2}, f32[4]*)"), // move_line8
    (0x1eca00, "uint(data[0x160]*{0x4:u16=0x70..0x70, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0x18:u8=0..2, 0x80:i16=1..1, 0x82:i16=-1..0, 0x84:i16=-1..2, 0x88:u8=0..2, 0xf0:i16=2..2, 0xf2:i16=-1..1, 0xf4:i16=-1..2, 0xf8:u8=0..2}, f32[4]*)"), // move_line4_alpha
    (0x1ecbf0, "uint(data[0x160]*{0x4:u16=0x70..0x70, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0x80:i16=1..1, 0x82:i16=-1..0, 0x84:i16=-1..2, 0xf0:i16=2..2, 0xf2:i16=-1..1, 0xf4:i16=-1..2}, f32[4]*)"), // move_line4
    (0x1ecd20, "uint(data[0x100]*{0x4:u16=0x50..0x50, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0x18:u8=0..2, 0x60:i16=1..1, 0x62:i16=-1..0, 0x64:i16=-1..2, 0x68:u8=0..2, 0xb0:i16=2..2, 0xb2:i16=-1..1, 0xb4:i16=-1..2, 0xb8:u8=0..2}, f32[4]*)"), // move_line2_alpha
    (0x1ecf00, "uint(data[0x100]*{0x4:u16=0x50..0x50, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0x60:i16=1..1, 0x62:i16=-1..0, 0x64:i16=-1..2, 0xb0:i16=2..2, 0xb2:i16=-1..1, 0xb4:i16=-1..2}, f32[4]*)"), // move_line2
    (0x1ed020, "uint(data[0xd0]*{0x4:u16=0x40..0x40, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0x18:u8=0..2, 0x50:i16=1..1, 0x52:i16=-1..0, 0x54:i16=-1..2, 0x58:u8=0..2, 0x90:i16=2..2, 0x92:i16=-1..1, 0x94:i16=-1..2, 0x98:u8=0..2}, f32[4]*)"), // move_particle_alpha
    (0x1ed1e0, "uint(data[0xd0]*{0x4:u16=0x40..0x40, 0x8:i16=-1..2, 0xa:i16=-1..2, 0xc:i16=-1..2, 0xe:i16=0..2, 0x10:i16=0..0, 0x12:i16=-1..-1, 0x14:i16=-1..2, 0x50:i16=1..1, 0x52:i16=-1..0, 0x54:i16=-1..2, 0x90:i16=2..2, 0x92:i16=-1..1, 0x94:i16=-1..2}, f32[4]*)"), // move_particle
    // classEFFECT packet draw entries on base RAM: mpData (+0x38) is a packet
    // list of three packets with acyclic mNext links from mTop, as for the
    // packet movers above; the polygon entry also gets its EFD (+0x18) with
    // the pattern table at word 4 and each packet's pUv_no inside it.
    (0x1f06b0, "void(data[0x100]*{0x10:u16=0..0x7ff, 0x38:ptr=data[0x220]*{0x4:u16=0xb0..0xb0, 0x8:i16=-1..2, 0x12:i16=-1..-1, 0xc2:i16=-1..0, 0x172:i16=-1..1}}) state{ram}"),
    (0x1f3040, "void(data[0x100]*{0x10:u16=0..0x7ff, 0x38:ptr=data[0x160]*{0x4:u16=0x70..0x70, 0x8:i16=-1..2, 0x12:i16=-1..-1, 0x82:i16=-1..0, 0xf2:i16=-1..1}}) state{ram}"),
    (0x1f35c0, "void(data[0x100]*{0x10:u16=0..0x7ff, 0x38:ptr=data[0xd0]*{0x4:u16=0x40..0x40, 0x8:i16=-1..2, 0x12:i16=-1..-1, 0x52:i16=-1..0, 0x92:i16=-1..1}}) state{ram}"),
    (0x1ed3a0, "void(data[0x100]*{0x10:u16=0..0x7ff, 0x18:ptr=data[0x60]*{0x4:u32=4..4, 0x8:u32=0..4}, 0x38:ptr=data[0xc0]*{0x2:u16=3..3, 0x4:u16=0x30..0x30, 0x6:u8=0..0, 0x7:u8=0..3, 0x8:i16=-1..2, 0x12:i16=-1..-1, 0x24:ptr=data[4]*{0x0:u16=0..3}, 0x42:i16=-1..0, 0x54:ptr=data[4]*{0x0:u16=0..3}, 0x72:i16=-1..1, 0x84:ptr=data[4]*{0x0:u16=0..3}}}) state{ram}"),
    // Effect inits on base RAM: the sequence/packet table words they pick
    // (base + rand % num + 2) hold word offsets that stay inside the table,
    // and the counts they divide by are at least 1.
    (0x1cf520, "void(data[0xc0]*{0x18:ptr=data[0x100]*{0x8:u32=0..60, 0xc:u32=0..60, 0x10:u32=0..60, 0x14:u32=0..60, 0x18:u32=0..60, 0x1c:u32=0..60, 0x20:u32=0..60}, 0xb4:ptr=data[0x28]*{0x1:u8=1..255, 0x5:u8=0..3, 0x6:u8=1..4, 0x7:u8=0..15}}, f32[4]*) state{ram}"),
    (0x1d04f0, "void(data[0xa0]*{0x18:ptr=data[0x100]*{0x8:u32=0..60, 0xc:u32=0..60, 0x10:u32=0..60, 0x14:u32=0..60, 0x18:u32=0..60, 0x1c:u32=0..60, 0x20:u32=0..60}, 0x90:ptr=data[0x20]*{0x0:u8=0..3, 0x1:u8=1..4}}) state{ram}"),
    (0x30c300, "int(data[0xc0]*{0x18:ptr=data[0x100]*{0x8:u32=0..60, 0xc:u32=0..60, 0x10:u32=0..60, 0x14:u32=0..60, 0x18:u32=0..60, 0x1c:u32=0..60, 0x20:u32=0..60}, 0x40:ptr=data[0x100]*{0xe0:ptr=data[0xc0]*}, 0xac:ptr=data[0x20]*{0x5:u8=0..3, 0x6:u8=1..4}, 0xb0:u32=0..2}) state{ram}"),
    // ADJ_SCR grid lists over a three-polygon chain; ADJ_OBJ init with a work count a level uses.
    (0x145f90, "int(ptr, data[0x40]*{0x8:ptr=data[0x30]*{0x4:ptr=data[0x30]*{0x4:ptr=data[0x30]*{0x4:u32=0..0}}}}, int{0..1}, int{0..5})"),
    (0x1720d0, "ptr(data[0x80]*, data[0x40]*, int{0..16}, uint)"),
    // MESSAGE set_data: a message file whose data section starts at 0x20 and
    // ends inside the buffer (plain or rich, type 48), glyph sizes non-zero;
    // the classMESSAGE has no previous data to free.
    (0x218f60, "void(data[0x4f9c]*{0x0:u32=0..0, 0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0, 0x3fdc:u32=0..0, 0x3fe4:u32=0..0, 0x3fec:u32=0..0, 0x3ff4:u32=0..0, 0x3ffc:u32=0..0, 0x4004:u32=0..0, 0x400c:u32=0..0, 0x4014:u32=0..0, 0x401c:u32=0..0, 0x4024:u32=0..0, 0x402c:u32=0..0, 0x4034:u32=0..0, 0x403c:u32=0..0, 0x4044:u32=0..0, 0x404c:u32=0..0, 0x4054:u32=0..0, 0x4068:u32=0..0, 0x406c:u32=0..0, 0x4080:u32=0..0, 0x4084:u32=0..0, 0x4098:u32=0..0, 0x409c:u32=0..0, 0x40b0:u32=0..0, 0x40b4:u32=0..0, 0x40c8:u32=0..0, 0x40cc:u32=0..0, 0x40e0:u32=0..0, 0x40e4:u32=0..0, 0x40f8:u32=0..0, 0x40fc:u32=0..0, 0x4110:u32=0..0, 0x4114:u32=0..0, 0x4128:u32=0..0, 0x412c:u32=0..0, 0x4140:u32=0..0, 0x4144:u32=0..0, 0x4158:u32=0..0, 0x415c:u32=0..0, 0x4170:u32=0..0, 0x4174:u32=0..0, 0x4188:u32=0..0, 0x418c:u32=0..0, 0x41a0:u32=0..0, 0x41a4:u32=0..0, 0x41b8:u32=0..0, 0x41bc:u32=0..0, 0x41d0:u32=0..0, 0x41d4:u32=0..0, 0x4c5c:u32=0..0, 0x4c60:u32=0..0, 0x4c64:u32=0..0, 0x4c74:u32=0..0, 0x4c78:u32=0..0, 0x4c7c:u32=0..0, 0x4c80:u32=0..0, 0x4c98:u32=0..0, 0x4ca8:u32=0..0, 0x4cac:u32=0..0, 0x4cb0:u32=0..0, 0x4cb4:u32=0..0, 0x4ccc:u32=0..0, 0x4cdc:u32=0..0, 0x4ce0:u32=0..0, 0x4ce4:u32=0..0, 0x4ce8:u32=0..0, 0x4d00:u32=0..0, 0x4d10:u32=0..0, 0x4d14:u32=0..0, 0x4d18:u32=0..0, 0x4d1c:u32=0..0, 0x4d34:u32=0..0, 0x4d44:u32=0..0, 0x4d48:u32=0..0, 0x4d4c:u32=0..0, 0x4d50:u32=0..0, 0x4d68:u32=0..0, 0x4d78:u32=0..0, 0x4d7c:u32=0..0, 0x4d80:u32=0..0, 0x4d84:u32=0..0, 0x4d9c:u32=0..0, 0x4dac:u32=0..0, 0x4db0:u32=0..0, 0x4db4:u32=0..0, 0x4db8:u32=0..0, 0x4dd0:u32=0..0, 0x4de0:u32=0..0, 0x4de4:u32=0..0, 0x4de8:u32=0..0, 0x4dec:u32=0..0}, data[0x200]*{0x3:u8=47..48, 0x4:u32=0x20..0x20, 0x8:u32=0x20..0x80, 0x10:u16=0..512, 0x12:u16=0..512, 0x14:u16=8..32, 0x16:u16=8..32}, int{32..128}, int{0..9})"),
    // ik_init: joint kinds 3..18 at the base joints, base >= 1 (it reads the parent of base-1).
    (0x242900, "void(ptr, data[0x100]*{0x6c:ptr=data[0x10]*, 0x70:ptr=data[0x10]*{0x1:u8=3..18, 0x2:u8=3..18, 0x3:u8=3..18, 0x4:u8=3..18}, 0x74:ptr=f32[40]*, 0x80:ptr=data[0x780]*}, data[0x70]*, int{1..4}, uint)"),
    // em42 rock throw: structgen's shape with the motion object (+0x21c,
    // classMOTION vtable) present and the stage's rock-throw work global set.
    (0x38f960, "void(data[0xa00]*{0x21c:ptr=data[0x200]*{0x0:one=0x4b09f0}, 0x40:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0xbc:ptr=data[0x4]*, 0xc0:ptr=data[0x4]*, 0xc4:ptr=f32[4]*, 0xc8:ptr=data[0x60]*{0x8:ptr=data[0x128]*, 0x30:ptr=data[0x1c]*{0x4:u32=0..0, 0x8:u32=0..0, 0xc:u32=0..0, 0x10:u32=0..0, 0x14:u32=0..0}, 0x40:ptr=data[0x8]*}, 0xcc:ptr=data[0x180]*{0x14:ptr=data[0x8]*{0x0:u32=0..0, 0x4:u32=0..0}, 0x20:ptr=data[0x8]*{0x4:u32=0..0}, 0x24:ptr=data[0x4]*, 0x28:ptr=data[0x4]*, 0x30:ptr=data[0x8]*, 0x34:ptr=data[0x8]*, 0x38:ptr=data[0x10]*, 0x3c:ptr=data[0x10]*, 0x40:ptr=data[0x10]*, 0x44:ptr=data[0x10]*, 0x48:ptr=data[0x10]*, 0x4c:ptr=data[0x10]*, 0x50:ptr=data[0x10]*, 0x54:ptr=data[0x10]*, 0x58:ptr=data[0x10]*, 0x5c:ptr=data[0x10]*, 0x60:ptr=data[0x10]*, 0x64:ptr=data[0x10]*, 0x68:ptr=data[0x10]*, 0x6c:ptr=data[0x10]*, 0x80:ptr=data[0x10]*, 0x8c:ptr=f32[1]*}, 0xd0:ptr=data[0xe0]*{0xd0:ptr=data[0x40]*}, 0xd8:ptr=f32[4]*, 0xdc:ptr=data[0x4]*, 0xe0:ptr=data[0x40]*, 0x170:ptr=data[0x1c0]*{0x6c:ptr=data[0x4]*, 0x70:ptr=data[0x4]*, 0x74:ptr=f32[4]*, 0x78:ptr=data[0x60]*{0x8:u32=0..0, 0x30:u32=0..0, 0x40:u32=0..0}, 0x7c:ptr=data[0x180]*{0x14:u32=0..0, 0x20:u32=0..0, 0x24:u32=0..0, 0x28:u32=0..0, 0x30:u32=0..0, 0x34:u32=0..0, 0x38:u32=0..0, 0x3c:u32=0..0, 0x40:u32=0..0, 0x44:u32=0..0, 0x48:u32=0..0, 0x4c:u32=0..0, 0x50:u32=0..0, 0x54:u32=0..0, 0x58:u32=0..0, 0x5c:u32=0..0, 0x60:u32=0..0, 0x64:u32=0..0, 0x68:u32=0..0, 0x6c:u32=0..0, 0x80:u32=0..0, 0x8c:u32=0..0}, 0x80:ptr=data[0xe0]*{0xd0:u32=0..0}, 0x88:ptr=f32[4]*, 0x8c:ptr=data[0x4]*, 0x90:u32=0..0, 0x120:u32=0..0, 0x124:u32=0..0, 0x130:u32=0..0, 0x148:u32=0..0, 0x14c:u32=0..0, 0x150:u32=0..0, 0x15c:u32=0..0, 0x160:u32=0..0, 0x164:u32=0..0, 0x168:u32=0..0, 0x16c:u32=0..0, 0x170:u32=0..0, 0x174:u32=0..0, 0x188:u32=0..0, 0x18c:u32=0..0, 0x190:u32=0..0, 0x194:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1b0:one=0x4b0950|0x4b0960}, 0x174:u32=0..0, 0x180:u32=0..0, 0x198:u32=0..0, 0x19c:u32=0..0, 0x1a0:u32=0..0, 0x1ac:u32=0..0, 0x1b0:u32=0..0, 0x1b4:u32=0..0, 0x1b8:u32=0..0, 0x1bc:u32=0..0, 0x1c0:u32=0..0, 0x1c4:u32=0..0, 0x1d8:u32=0..0, 0x1dc:u32=0..0, 0x1e0:u32=0..0, 0x1e4:u32=0..0, 0x1e8:u32=0..0, 0x1ec:u32=0..0, 0x200:one=0x4b0950|0x4b0960, 0x210:u32=0..0, 0x214:u32=0..0, 0x218:u32=0..0, 0x220:u32=0..0, 0x224:u32=0..0, 0x22c:u32=0..0, 0x230:u32=0..0, 0x234:u32=0..0, 0x284:u32=0..0, 0x288:u32=0..0, 0x324:u32=0..0, 0x360:u32=0..0, 0x364:u32=0..0, 0x368:u32=0..0, 0x38c:u32=0..0, 0x3a0:one=0x0|0x2991a0|0x29f830|0x2a69f0|0x2ef910|0x2efaa0|0x2efbc0|0x2f3b20|0x3045d0|0x30c9f0|0x323960|0x324240|0x328480|0x328e80|0x329140|0x329b70|0x333230|0x333490|0x334a20|0x34f860|0x353840|0x353d00|0x353ec0|0x3833f0|0x383590|0x3838e0|0x383d80|0x383fb0|0x386dd0|0x38a950|0x38afe0|0x38b430, 0x3b0:u32=0..0, 0x3b8:u32=0..0, 0x3bc:u32=0..0, 0x3cc:u32=0..0, 0x3d4:u32=0..0, 0x424:u32=0..0, 0x434:u32=0..0, 0x438:u32=0..0, 0x440:u32=0..0, 0x444:u32=0..0, 0x47c:u32=0..0, 0x480:u32=0..0, 0x484:u32=0..0, 0x4d4:u32=0..0, 0x4e8:u32=0..0, 0x514:u32=0..0, 0x518:u32=0..0, 0x51c:u32=0..0, 0x520:u32=0..0, 0x524:u32=0..0, 0x528:u32=0..0, 0x52c:u32=0..0, 0x530:u32=0..0, 0x534:u32=0..0, 0x538:u32=0..0, 0x53c:u32=0..0, 0x540:u32=0..0, 0x544:u32=0..0, 0x548:u32=0..0, 0x54c:u32=0..0, 0x550:u32=0..0, 0x554:u32=0..0, 0x584:u32=0..0, 0x588:u32=0..0, 0x628:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x678:one=0x0|0x1bc060|0x1bc650|0x1bc700|0x1bcae0|0x1bcc00|0x1bcd00|0x1bd120|0x1bd2c0|0x1bd4d0|0x1bda90|0x1bdf50|0x1be120|0x1be610|0x1be730|0x1be740|0x1be830|0x1be950|0x1beae0|0x1bf3d0|0x1bf5a0|0x1bf640|0x1bf780|0x1bfbc0|0x1bfd30|0x1c0200|0x1c1040|0x1c1210|0x1c12b0|0x1c1460|0x1c15d0|0x1c19b0, 0x694:one=0x0|0x1a1880|0x219d50, 0x6b4:one=0x0|0x256390|0x3c8020, 0x6b8:one=0x0|0x24fcd0|0x336c20|0x37de60|0x38d670|0x392fe0|0x3a2900|0x3ace40|0x3d3430, 0x6bc:one=0x0|0x24a630|0x2e9280, 0x6c0:one=0x0|0x250f70, 0x6c4:one=0x0|0x24b590|0x2b2b60|0x38e680|0x393d80, 0x6c8:one=0x0|0x19af70|0x1aaac0|0x250ab0|0x2583a0|0x277920|0x2b2c30|0x2e91a0|0x3013b0|0x30ca50|0x314bf0|0x332f70|0x337890|0x34ce10|0x34fb00|0x355200|0x362140|0x364af0|0x36a1f0|0x370ef0|0x37e560|0x38e1f0|0x393840|0x39e310|0x39f980|0x3a3230|0x3acee0|0x3bc0d0|0x3c8210|0x3c9310|0x3c9cc0|0x3cb790, 0x6d0:one=0x0|0x1a8e30|0x277490|0x2fff80|0x336f60|0x354330|0x3642f0|0x36f900|0x38d950, 0x6d4:one=0x0|0x277400|0x2fff30, 0x6d8:one=0x0|0x1a8d30|0x2f31d0, 0x6dc:one=0x0|0x19a4d0|0x1aa4c0|0x257b50|0x321320|0x321a50|0x3222d0|0x3373f0|0x34bc00|0x3644d0, 0x768:one=0x0|0x1cc830}) global{0x4b1f0c:ptr=data[0x40]*}"),
    // emf8_move: tail call through the work's motion-control object (+0x218, its vtable per the vcall hints).
    (0x3c9cd0, "void(data[0x300]*{0x218:ptr=data[0x40]*{0x0:one=0x4b09b0}})"),
    // classSCR::entry is called only on the stage's one classSCR (0x4c45c0,
    // from 0x30609c); base RAM has a stage loaded (80 parts).
    (0x223ac0, "void(int{0x4c45c0..0x4c45c0}, data[0x100]*) state{ram}"),
    // screfc_water on the game's classSCREFC: tile sizes (1 << detail, +0x54/+0x58) of 16..64 pixels, reduction 0..3.
    (0x2cef40, "void(int{5534336..5534336}, data[0x80]*{0x54:u32=4..6, 0x58:u32=4..6, 0x5c:u32=0..3}) state{ram}"),
    // Function-table dispatchers (ports::enemyfix): the state byte stays inside the table.
    (0x375fb0, "void(data[0x40]*{0x16:u8=0..11})"),
    (0x3683b0, "void(data[0xa00]*{0x738:u8=5..9})"),
    (0x408e30, "void(data[0xa00]*{0x738:u8=0..4})"),
    // em30 riding / em31 terrace jump: their stage work globals set, so the riding and terrace paths run (terrace index inside the 5-row table).
    (0x392fe0, "void(data[0xa00]*) global{0x4b1f14:ptr=data[0x40]*{0xa:u8=0..1, 0x18:ptr=data[0x100]*{0xe0:ptr=data[0x300]*}}}"),
    (0x3a6cb0, "void(data[0xa00]*) global{0x4b1f4c:ptr=data[0x60]*{0x20:ptr=data[0x10]*{0x2:u8=0..4}}}"),
    // reg_value_size_test: register ids inside the 32 free registers (int 0..15, float 16..31), so read_reg answers int or float for every pair.
    (0x22dfd0, "int(data[0x640]*, int{0..31}, int{0..31}, int{0..5})"),
];
