//! Library routines linked into the retail executable that the game's own
//! functions call directly: newlib (`memset`, `str*`), the libvifpk packet
//! builders, the libvu0 matrix helpers, and so on.
//!
//! They sit outside the game's function map, and port-check isolates
//! callees, so they were never part of the 5,450. The boot runtime needs
//! them. Each one is written here as plain Rust on values, from the retail
//! instructions (address noted), and is compared with the original on
//! ee-oracle by `tools/sdk-check`.

use crate::gen::GenPort;

pub mod libc;
pub mod softdouble;
pub mod libm;
pub mod sif;
pub mod vif;
pub mod vu0;

macro_rules! port {
    ($addr:literal, $name:literal, $f:path) => {
        GenPort {
            addr: $addr,
            name: $name,
            run: $f,
        }
    };
}

/// Every library routine ported so far, by retail address.
pub const LIBRARY: &[GenPort] = &[
    port!(0x100230, "_d_utod", softdouble::d_utod),
    port!(0x1014e0, "sceGsSetDefLoadImage", vif::gs_set_def_load_image),
    port!(0x101f08, "sceDmaGetChan", vif::dma_get_chan),
    port!(0x1025f8, "sceVif1PkInit", vif::pk_init),
    port!(0x102608, "sceVif1PkReset", vif::pk_reset),
    port!(0x102618, "sceVif1PkTerminate", vif::pk_terminate),
    port!(0x102670, "sceVif1PkSize", vif::pk_size),
    port!(0x102688, "sceVif1PkAddCode64", vif::pk_add_u64),
    port!(0x1026b0, "sceVif0PkInit", vif::pk_init),
    port!(0x1026c0, "sceVif0PkReset", vif::pk_reset),
    port!(0x1026d0, "sceVif0PkTerminate", vif::pk_terminate),
    port!(0x102728, "sceVif1PkCnt", vif::pk_cnt),
    port!(0x102780, "sceVif1PkNext", vif::pk_next),
    port!(0x1027f0, "sceVif1PkRef", vif::pk_ref),
    port!(0x102888, "sceVif1PkCall", vif::pk_call),
    port!(0x1028f8, "sceVif1PkRet", vif::pk_ret),
    port!(0x102950, "sceVif1PkEnd", vif::pk_end),
    port!(0x1029a8, "sceVif1PkOpenUnpack", vif::pk_open_unpack),
    port!(0x102a38, "sceVif1PkCloseUnpack", vif::pk_close_unpack),
    port!(0x102a88, "sceVif1PkOpenDirectCode", vif::pk_open_direct),
    port!(0x102ae0, "sceVif1PkCloseDirectCode", vif::pk_close_direct),
    port!(0x102b10, "sceVif1PkOpenGifTag", vif::pk_open_gif_tag),
    port!(0x102b28, "sceVif1PkCloseGifTag", vif::pk_close_gif_tag),
    port!(0x102bd0, "sceVif1PkReserve", vif::pk_reserve),
    port!(0x102be8, "sceVif1PkAlign", vif::pk_align),
    port!(0x102c68, "sceVif1PkAddCode", vif::pk_add_u32),
    port!(0x102c80, "sceVif1PkAddData", vif::pk_add_u32),
    port!(0x102c98, "sceVif1PkAddDataQ", vif::pk_add_u128),
    port!(0x102ce8, "sceVif1PkAddGsAD", vif::pk_add_gs_ad),
    port!(0x102d18, "movie_load_image", vif::movie_load_image),
    port!(0x102f00, "sceVif1PkOpenDirectHLCode", vif::pk_open_direct_hl),
    port!(0x102f58, "sceVif1PkCloseDirectHLCode", vif::pk_close_direct),
    port!(0x102f88, "sceVif1PkAddDataN", vif::pk_add_data_n),
    port!(0x103000, "sceVu0ApplyMatrix", vu0::apply_matrix),
    port!(0x103030, "sceVu0MulMatrix", vu0::mul_matrix),
    port!(0x103078, "sceVu0OuterProduct", vu0::outer_product),
    port!(0x103098, "sceVu0InnerProduct", vu0::inner_product),
    port!(0x1030c0, "sceVu0Normalize", vu0::normalize),
    port!(0x103100, "sceVu0TransposeMatrix", vu0::transpose_matrix),
    port!(0x103148, "sceVu0InversMatrix", vu0::invers_matrix),
    port!(0x1031b8, "sceVu0DivVector", vu0::div_vector),
    port!(0x1031f8, "sceVu0InterVector", vu0::inter_vector),
    port!(0x103220, "sceVu0AddVector", vu0::add_vector),
    port!(0x103238, "sceVu0SubVector", vu0::sub_vector),
    port!(0x103250, "sceVu0MulVector", vu0::mul_vector),
    port!(0x103268, "sceVu0ScaleVector", vu0::scale_vector),
    port!(0x103280, "sceVu0TransMatrix", vu0::trans_matrix),
    port!(0x1032f8, "sceVu0FTOI0Vector", vu0::ftoi0_vector),
    port!(0x103328, "sceVu0UnitMatrix", vu0::unit_matrix),
    port!(0x1033c8, "sceVu0RotMatrixZ", vu0::rot_matrix_z),
    port!(0x103470, "sceVu0RotMatrixX", vu0::rot_matrix_x),
    port!(0x103518, "sceVu0RotMatrixY", vu0::rot_matrix_y),
    port!(0x103610, "sceVu0ClampVector", vu0::clamp_vector),
    port!(0x103638, "sceVu0CameraMatrix", vu0::camera_matrix),
    port!(0x103810, "sceVu0ViewScreenMatrix", vu0::view_screen_matrix),
    port!(0x103b00, "sceVu0RotTransPers", vu0::rot_trans_pers),
    port!(0x103b48, "sceVu0CopyVectorXYZ", vu0::copy_vector_xyz),
    port!(0x103b68, "sceVu0InterVectorXYZ", vu0::inter_vector_xyz),
    port!(0x103b98, "sceVu0ScaleVectorXYZ", vu0::scale_vector_xyz),
    port!(0x112e28, "sceSifCheckStatRpc", sif::check_stat_rpc),
    port!(0x112e68, "sceSifSetRpcQueue", sif::set_rpc_queue),
    port!(0x112f00, "sceSifRegisterRpc", sif::register_rpc),
    port!(0x113e00, "lib_reset_113e00", sif::reset_113e00),
    port!(0x117670, "lib_reset_117670", sif::reset_117670),
    port!(0x11eb58, "cos", libm::cos),
    port!(0x11ecb8, "floor", libm::floor),
    port!(0x11ef58, "scalbn", libm::scalbn),
    port!(0x11f140, "atanf", libm::atanf),
    port!(0x11f410, "cosf", libm::cosf),
    port!(0x11f4e8, "fabsf", libm::fabsf),
    port!(0x11f6b0, "sinf", libm::sinf),
    port!(0x11f798, "tanf", libm::tanf),
    port!(0x11f810, "sqrt", libm::sqrt),
    port!(0x11f828, "acosf", libm::acosf),
    port!(0x11f840, "atan2f", libm::atan2f),
    port!(0x11f858, "expf", libm::expf),
    port!(0x11f870, "powf", libm::powf),
    port!(0x125d58, "memset", libc::memset),
    port!(0x126fe8, "rand", libc::rand),
    port!(0x127390, "strcasecmp", libc::strcasecmp),
    port!(0x127468, "strcat", libc::strcat),
    port!(0x127598, "strchr", libc::strchr),
    port!(0x127870, "strcpy", libc::strcpy),
    port!(0x129ae0, "__muldi3", softdouble::muldi3),
    port!(0x129b58, "__divdi3", softdouble::divdi3),
    port!(0x12b368, "__floatdidf", softdouble::floatdidf),
    port!(0x12b410, "__floatdisf", softdouble::floatdisf),
    port!(0x12b880, "fptodp", softdouble::fptodp),
    port!(0x12bcb8, "dpadd", softdouble::dpadd),
    port!(0x12bd10, "dpsub", softdouble::dpsub),
    port!(0x12bd78, "dpmul", softdouble::dpmul),
    port!(0x12c000, "dpdiv", softdouble::dpdiv),
    port!(0x12c260, "dpcmp", softdouble::dpcmp),
    port!(0x12c2b0, "litodp", softdouble::litodp),
    port!(0x12c368, "dptoli", softdouble::dptoli),
    port!(0x12c438, "dptofp", softdouble::dptofp),
];
