//! Where each system is caught: the retail functions a native item is built
//! at, by address.
//!
//! The runtime (`sor-machine`) routes every guest call by retail address.
//! The integration adds one check there: if the address is in this table and
//! its system is not on [`Mode::Gs`](crate::Mode::Gs), the call is wrapped:
//!
//! 1. Before the original runs, the hook reads what it needs from guest
//!    memory (through `sor-types` layouts) and builds an [`Item`](crate::Item).
//! 2. The original still runs, so the simulation sees exactly the same
//!    memory and returns as today (the sim is never changed by rendering).
//! 3. The guest RAM range the call wrote packet data into is recorded as
//!    owned by the item (see [`crate::ownership`]), so the front end can drop
//!    those packets and put the native item in their place, in order.
//!
//! [`Role::Packet`] functions are the ones whose writes are owned; a
//! [`Role::Item`] function is where the item's inputs are read (often the
//! same function). Addresses and sizes are from the function index the
//! decomp2rs translation writes into `crates/sor-sim/src/gen` doc comments,
//! except where `hand` is noted (hand-ported or not translated; address from
//! `docs/vu1`).

use crate::System;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Reads the inputs of one native item (and usually builds its packet).
    Item,
    /// Writes packet data the item owns; no item of its own.
    Packet,
    /// Per-frame state other items read (camera, lights, fog, frame header).
    State,
    /// Frame structure: display list, ordering table, DMA kick.
    Frame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hook {
    pub system: System,
    pub addr: u32,
    pub symbol: &'static str,
    pub role: Role,
}

const fn h(system: System, addr: u32, symbol: &'static str, role: Role) -> Hook {
    Hook { system, addr, symbol, role }
}

use Role::*;
use System::*;

/// The hook table. Each phase of the plan starts by checking its rows against
/// a call trace of the scenes in the reference corpus (the
/// `sor-machine-call-recorder` patch), because a function in this table that
/// the game never calls in a scene means the item is built somewhere else.
pub const HOOKS: &[Hook] = &[
    // Frame structure (all systems): ordering table and display list.
    h(Model, 0x1e8b40, "classSYSTEM::display_list_tag_set", Frame),
    h(Model, 0x21ec20, "entry (display list)", Frame),
    h(Model, 0x21eba0, "classDISPLAY_LIST::entry_interrupt", Frame),
    h(Model, 0x1e80c0, "Dma_ot_entry", Frame),
    h(Model, 0x14d750, "classSCENE::init / per-frame VU1 header packet (ITOP 0x3ee, Wc, Ws, lights)", State),
    // Movies.
    h(Movie, 0x30ec50, "Cms_MovieSetImage (IPU frame -> GS image transfer)", Item),
    // HUD, menus, text, fades.
    h(Hud, 0x137850, "classPRIM_OT::draw", Item),
    h(Hud, 0x133960, "classPRIM_OT::draw_tag_make", Packet),
    h(Hud, 0x13ce50, "classPRINT::trans_main", Item),
    h(Hud, 0x13c9b0, "classPRINT::trans_mm", Packet),
    h(Hud, 0x13cc00, "classPRINT::trans_ss", Packet),
    h(Hud, 0x215880, "classMESSAGE::disp", Item),
    h(Hud, 0x334c00, "classANM_SPR::spr_gp_disp", Item),
    h(Hud, 0x335b90, "Spr_trans_sub", Packet),
    h(Hud, 0x2fdf00, "classSTATUS::trans", Item),
    h(Hud, 0x2b2100, "classCINESCO::trans (letterbox bars)", Item),
    // Display copy and frame clear (`Item::Frame`).
    h(Hud, 0x1e79d0, "classSYSTEM::draw_to_disp", Item),
    h(Hud, 0x21e150, "classFADE_TASK::fade_trans", Item),
    h(Hud, 0x1336c0, "CreatPacketGt4St", Packet),
    h(Hud, 0x1337b0, "CreatPacketGt3St", Packet),
    h(Hud, 0x133880, "CreatPacketLineF5", Packet),
    // Characters and objects (VU1 model[0..20]).
    h(Model, 0x1526f0, "classMODEL::draw_entry", Item),
    h(Model, 0x151f20, "classMODEL::draw_entry_main", Packet),
    h(Model, 0x151b10, "classMODEL::draw_entry_stencil_before", Packet),
    h(Model, 0x151740, "classMODEL::draw_entry_stencil_after (not translated)", Packet),
    h(Model, 0x1508c0, "classMODEL::tag_make", Packet),
    h(Model, 0x14ec60, "classMODEL::parts_tag_link (selects vu_type per part)", Packet),
    h(Model, 0x151130, "classMODEL::get_env_work (per-part alpha/ID, GS env)", State),
    h(Model, 0x2223a0, "classMODEL_BASE::update_matrix (joint matrices)", State),
    h(Model, 0x21eff0, "classMODEL_BASE::make_specular_parts_trans3", Packet),
    h(Model, 0x21fac0, "classMODEL_BASE::make_specular_parts_trans2", Packet),
    h(Model, 0x220440, "classMODEL_BASE::make_refract_parts_trans", Packet),
    h(Model, 0x2207f0, "classMODEL_BASE::make_scis_parts_trans", Packet),
    h(Model, 0x220a00, "classMODEL_BASE::make_semi_parts_trans", Packet),
    h(Model, 0x21edb0, "classMODEL_BASE::make_mask_parts_trans", Packet),
    h(Model, 0x225060, "classLIGHT::get_obj_light", State),
    h(Model, 0x149c60, "classMD_SYS::ot_semi_entry_prim", Packet),
    h(Model, 0x149d30, "classMD_SYS::ot_semi_entry", Packet),
    // Textures (shared by every 3D system).
    h(Model, 0x12f0a0, "classVRAM::get_tex_handle", State),
    h(Model, 0x12ea90, "classTEX_HANDLE::get_tex0", State),
    h(Model, 0x1499e0, "classMD_SYS::tex_trans_entry", Packet),
    h(Model, 0x1494b0, "classMD_SYS::tex_mover", State),
    h(Model, 0x1497d0, "classMD_SYS::clut_changer", State),
    h(Model, 0x12e3a0, "Injection_clut", Packet),
    h(Model, 0x2e8280, "classTEX_ANM::move", State),
    // Level geometry (VU1 stage[0..7, 11, 12, 21]).
    h(Stage, 0x223e30, "classSCR::entry (normal path, vu 0..7, 21)", Item),
    h(Stage, 0x223ac0, "classSCR::entry (mirror path, vu 11/12)", Item),
    h(Stage, 0x222dd0, "classMODEL_SCR::tag_make", Packet),
    h(Stage, 0x2234d0, "classMODEL_SCR::get_env_work", State),
    h(Stage, 0x223780, "classMODEL_SCR::set_local_matrix", State),
    h(Stage, 0x224bb0, "classSCR::box_check", State),
    h(Stage, 0x224d40, "classSCR::clipping (picks the clipping programs)", State),
    h(Stage, 0x223a60, "classSCR::set_scene_fog_wb", State),
    h(Stage, 0x223a90, "classSCR::set_scene_fog_c", State),
    h(Stage, 0x224e60, "classLIGHT::get_scr_light (4 point lights)", State),
    // Particles (VU1 0x40c500).
    h(Particles, 0x3ba060, "classPARTICLE::draw", Item),
    h(Particles, 0x3ba1b0, "classPARTICLE::tag_make", Packet),
    h(Particles, 0x3b9e50, "classPARTICLE::prim_entry", Packet),
    // Effects (PATH3 primitives) and blood decals (VU1 0x40c4e0/0x40c4f0).
    h(Effects, 0x1eb870, "classEFC_SYS_COMMON::move", Item),
    h(Effects, 0x1ed2e0, "classEFC_PCKT_SYS::move", Packet),
    h(Effects, 0x1f9240, "classEFFECT::entry00_normal .. entry17 (0x1ed3a0-0x1f9240)", Packet),
    h(Effects, 0x384880, "classSCR_BLOOD::draw", Item),
    h(Effects, 0x384f10, "classSCR_BLOOD::entry (a decal made after draw)", Item),
    h(Effects, 0x3841c0, "classSCR_BLOOD::make_chank_tag", Packet),
    h(Effects, 0x384310, "classSCR_BLOOD::make_parts_tag", Packet),
    // Water (VU1 0x40c4d0, 7 types).
    h(Water, 0x307b30, "classWATER::draw", Item),
    h(Water, 0x304740, "classWATER_SURFACE::draw (one item per path)", Item),
    h(Water, 0x306ae0, "make_draw_tag (hand)", Packet),
    h(Water, 0x305940, "classWATER_SURFACE::scr0_stencil_tag", Packet),
    h(Water, 0x3062d0, "classWATER_SURFACE::frame_to_stencil_tag", Packet),
    h(Water, 0x361340, "classWATER_CTRL::update_mesh", State),
    // Shadows (VU1 model[16], model[20], stage[22]).
    h(Shadows, 0x3c1a80, "classSHADOW::draw (hand)", Item),
    h(Shadows, 0x3c1be0, "classSHADOW::shadowmap_draw (hand)", Item),
    h(Shadows, 0x3bfd60, "classSHADOW::shadowplanner_draw", Item),
    h(Shadows, 0x3c5dd0, "classSHADOW::shadowpanel_draw (hand)", Item),
    h(Shadows, 0x3bf470, "classSHADOW::shadowreflect_draw", Item),
    h(Shadows, 0x3befa0, "classSHADOW::packet_obj_draw", Packet),
    h(Shadows, 0x3bedd0, "classSHADOW::packet_scr_draw", Packet),
    h(Shadows, 0x3bf1c0, "classSHADOW::packet_set_light", Packet),
    h(Shadows, 0x3c6af0, "make_light_view_mat", State),
    h(Shadows, 0x1e84c0, "Make_Clrstencil_Tag", Packet),
    // Post effects (classSCREFC). One item per module call.
    h(Post, 0x2e5310, "classSCREFC::begin_effect", Frame),
    h(Post, 0x2e4960, "classSCREFC::apply_effect (one effect, by SCREFC_ID)", Item),
    h(Post, 0x2e2ae0, "classSCREFC::call_module", Item),
    h(Post, 0x2e2cb0, "classSCREFC::end_module", Packet),
    h(Post, 0x2e4770, "classSCREFC::end_packet", Packet),
    h(Post, 0x2e5070, "classSCREFC::end_effect", Frame),
    h(Post, 0x2d0620, "classSCREFC::screfc_depth_of_field", Packet),
    h(Post, 0x2bb2d0, "classSCREFC::depth_of_field_blur", Packet),
    h(Post, 0x2c1870, "classSCREFC::screfc_focus", Packet),
    h(Post, 0x2b9f10, "classSCREFC::zbuffer24_to_cache", Packet),
    h(Post, 0x2ba790, "classSCREFC::zbuffer24_to_stencil", Packet),
    h(Post, 0x2de220, "classSCREFC::screfc_bloom_glow", Packet),
    h(Post, 0x2df810, "classSCREFC::screfc_bloom_glare", Packet),
    h(Post, 0x2e0d70, "classSCREFC::screfc_star_glare", Packet),
    h(Post, 0x2d41b0, "classSCREFC::screfc_light_glare", Packet),
    h(Post, 0x2d5c30, "classSCREFC::screfc_directional_glow", Packet),
    h(Post, 0x2d76b0, "classSCREFC::reduction", Packet),
    h(Post, 0x2bedf0, "classSCREFC::screfc_color_correction", Packet),
    h(Post, 0x2c04c0, "classSCREFC::screfc_gradation_fog", Packet),
    h(Post, 0x2c36f0, "classSCREFC::screfc_light_scattering", Packet),
    h(Post, 0x2cde50, "classSCREFC::screfc_heat_haze", Packet),
    h(Post, 0x2cef40, "classSCREFC::screfc_water", Packet),
    h(Post, 0x2d1fd0, "classSCREFC::screfc_lens_flare", Packet),
    h(Post, 0x2be0e0, "classSCREFC::screfc_cross_fade", Packet),
    h(Post, 0x2d1370, "classSCREFC::direct_copy", Packet),
    h(Post, 0x158d10, "classSCREEN_EFFECT::before", State),
];

/// The hook for a retail address, if any.
///
/// Asked for every guest call while the native renderer is on, so a bit
/// filter turns away calls to unhooked functions before the table search.
pub fn lookup(addr: u32) -> Option<&'static Hook> {
    // A bit per (addr / 4) mod 4096: almost every call misses here at once.
    const fn bit(addr: u32) -> (usize, u64) {
        let k = (addr >> 2) & 4095;
        ((k >> 6) as usize, 1u64 << (k & 63))
    }
    const FILTER: [u64; 64] = {
        let mut f = [0u64; 64];
        let mut i = 0;
        while i < HOOKS.len() {
            let (w, b) = bit(HOOKS[i].addr);
            f[w] |= b;
            i += 1;
        }
        f
    };
    let (w, b) = bit(addr);
    if FILTER[w] & b == 0 {
        return None;
    }
    HOOKS.iter().find(|h| h.addr == addr)
}

/// Hooks of one system.
pub fn of(system: System) -> impl Iterator<Item = &'static Hook> {
    HOOKS.iter().filter(move |h| h.system == system)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_finds_every_hook_and_nothing_else() {
        for h in HOOKS {
            // HOOKS is a const: compare by value (each use may be its own copy).
            let got = lookup(h.addr).unwrap();
            assert!(got.addr == h.addr && got.symbol == h.symbol, "{:#x}", h.addr);
            assert!(lookup(h.addr + 4).map_or(true, |x| x.addr == h.addr + 4));
        }
        assert!(lookup(0).is_none());
    }

    #[test]
    fn addresses_unique_and_in_text() {
        let mut seen = std::collections::BTreeSet::new();
        for h in HOOKS {
            assert!(seen.insert(h.addr), "duplicate hook {:#x}", h.addr);
            assert!((0x100000..0x400000).contains(&h.addr), "{:#x}", h.addr);
        }
    }

    #[test]
    fn every_system_has_an_item_hook() {
        for s in System::ALL {
            assert!(of(s).any(|h| h.role == Role::Item), "{s:?}");
        }
    }
}
