//! Characters and objects (`System::Model`): one [`ModelSet`] per
//! `classMODEL::draw_entry` call, read from the game's own model data after
//! the call has run (the call itself picks each part's VU1 program, applies
//! the lights and links the parts, so its results are what the item needs).
//!
//! Everything comes from the structures the packet code reads, never from
//! the packets:
//!
//! - meshes from the model file's group tables (`MOD_OBJ_GROUP_TBL`: the
//!   position, normal, UV, joint-index and weight arrays the `ref` tags
//!   point at, 24 vertices per VU1 batch);
//! - joints from `mpWnmat` (world matrix times joint offset, what
//!   `set_first_trans` uploads to VU address 0);
//! - lights from `mpLc` / `mpLv`, the part base colour from the part work;
//! - camera from the scene's matrices that `classSCENE::gm_update` sends
//!   to VU 0x3f0 (`mWs`, the clip matrix) and 0x3f4 (`mWv`, the screen
//!   matrix);
//! - GS state from the part's env (`TEST`, `ALPHA`, `PRIM`) and each
//!   group's `TEX0` / `TEX1`.
//!
//! Only the parts the native path draws exactly are taken: plain opaque
//! parts on model[0], [2] and [18] (`parts_tag_link`'s last branch), and
//! their full-clipping versions model[3]/[4] (attr 0x40 parts whose sphere
//! straddles the view; the scissor packet they add only sets VU
//! constants), semi-transparent parts (each its own item, see
//! `draw_entry`), specular model[12] parts (`spec`) and attached models
//! (0x2000) on their parent's joints, and the effect passes the retail game
//! never turns on but has code for (refraction model[10], one-pass light map
//! model[11], mask model[14], screen-UV see-through model[15]; each linked
//! alone like the semi parts) and the near-camera fade's model (its 2D
//! clear and blend-back sprites stay on the GS path). Test them with
//! `crate::fxforce`. Only the chains of the parts taken are claimed.

use std::ops::Range;

use sor_native::items::*;
use sor_sim::guest::Guest;

use super::{Built, MeshKind, MeshSource, Seen};

/// `DAT_004ea140.mWb_id`: which of the two packet buffers this frame uses.
pub(super) const WB_ID: u32 = 0x4ea14a;
/// `classSCENE` at 0x4d3610: `mWs` (+0x2a0, VU 0x3f0) and `mWv` (+0x320,
/// VU 0x3f4).
pub(super) const SCENE_WC: u32 = 0x4d38b0;
pub(super) const SCENE_WS: u32 = 0x4d3930;

pub(super) const PART_STRIDE: u32 = 0x180;

pub(super) fn mat4(g: &mut dyn Guest, at: u32) -> Mat4 {
    g.read_qw4(at).map(|q| [0, 32, 64, 96].map(|s| f32::from_bits((q >> s) as u32)))
}

/// The GS state the part's env packet sets, by register address.
pub(super) struct PartEnv {
    pub(super) test: u64,
    pub(super) alpha: u64,
    pub(super) prim: u64,
}

pub(super) fn part_env(g: &mut dyn Guest, part: u32) -> PartEnv {
    // MD_PARTS_ENV at +0x90: GIF tag, then three A+D pairs.
    let mut e = PartEnv { test: 0x5020a, alpha: 0x44, prim: 0x3c };
    for i in 1..4 {
        let at = part + 0x90 + i * 16;
        let (data, addr) = (g.read_u64(at), g.read_u64(at + 8) & 0xff);
        match addr {
            0x47 => e.test = data,
            0x42 => e.alpha = data,
            0x00 => e.prim = data,
            _ => {}
        }
    }
    e
}

/// The native material for a part env and a group's `TEX0`/`TEX1`, or
/// `None` when the state is one the native model pipeline does not draw
/// exactly (that part then stays on the GS path).
/// An env switch that is on unless set to 0.
pub(super) fn env_on(name: &str) -> bool {
    std::env::var_os(name).is_none_or(|v| v != "0")
}

pub(super) fn material(env: &PartEnv, tex0: u64, tex1: u64) -> Option<Material> {
    material_passes(env, tex0, tex1).filter(|m| m.1.is_none()).map(|m| m.0)
}

/// As [`material`], also taking `TEST.AFAIL = RGB_ONLY` (fur, hair and
/// fringe textures): then a second material draws the pixels that fail
/// the alpha test, colour only (the GS path's renderer splits it the same
/// way: passing pixels first, then the failing ones).
pub(super) fn material_passes(env: &PartEnv, tex0: u64, tex1: u64) -> Option<(Material, Option<Material>)> {
    let t = env.test;
    let ate = t & 1 != 0;
    let atst = (t >> 1) & 7;
    let aref = ((t >> 4) & 0xff) as u8;
    let afail = (t >> 12) & 3;
    let date = (t >> 14) & 1 != 0;
    let zte = (t >> 16) & 1 != 0;
    let ztst = (t >> 17) & 3;
    if date {
        return None;
    }
    let alpha_ref = match (ate, atst) {
        (false, _) | (true, 1) => None,
        (true, 5) if afail == 0 || afail == 3 => Some(aref),
        (true, 6) if afail == 0 || afail == 3 => Some(aref.saturating_add(1)),
        _ => return None,
    };
    let depth_test = match (zte, ztst) {
        (false, _) | (true, 1) => DepthTest::Always,
        (true, 0) => DepthTest::Never,
        (true, 2) => DepthTest::GreaterEqual,
        _ => DepthTest::Greater,
    };
    let abe = (env.prim >> 6) & 1 != 0;
    let blend = if !abe {
        Blend::Opaque
    } else {
        let a = env.alpha;
        match (a & 3, (a >> 2) & 3, (a >> 4) & 3, (a >> 6) & 3) {
            (0, 1, 0, 1) => Blend::Alpha,
            (0, 2, 0, 1) => Blend::Add,
            (1, 0, 0, 1) => Blend::Subtract,
            // `SOR_NATIVE_ALPHA_FIX=0`: fading parts stay on the GS path.
            (0, 1, 2, 1) if env_on("SOR_NATIVE_ALPHA_FIX") => Blend::AlphaFix((a >> 32) as u8),
            _ => return None,
        }
    };
    let tme = (env.prim >> 4) & 1 != 0;
    let m = Material {
        texture: tme.then_some(TexRef::Gs { tex0, texa: 0 }),
        filter: if (tex1 >> 5) & 1 != 0 { Filter::Linear } else { Filter::Nearest },
        tfx: match (tex0 >> 35) & 3 {
            0 => TexFunc::Modulate,
            1 => TexFunc::Decal,
            2 => TexFunc::Highlight,
            _ => TexFunc::Highlight2,
        },
        tcc: (tex0 >> 34) & 1 != 0,
        blend,
        depth_test,
        // ZBUF.ZMSK is the frame's: the renderer takes it from the GS
        // context at the item's place.
        depth_write: true,
        alpha_ref,
        fog: None,
        // CLAMP is the frame's too (the renderer takes it from the GS).
        repeat: true,
        alpha_fail: false,
    };
    // RGB_ONLY with the test on: failing pixels keep their colour only.
    let fail = (ate && afail == 3 && alpha_ref.is_some())
        .then(|| Material { alpha_fail: true, depth_write: false, ..m.clone() });
    Some((m, fail))
}

/// A mesh's identity: its position array, plus a cheap content check so a
/// model file loaded again at the same address (an area change) is a new
/// mesh.
pub(super) fn mesh_key(g: &mut dyn Guest, group: u32) -> MeshKey {
    let n = g.read_u16(group) as u32;
    let vert = g.read_u32(group + 4);
    let mut h: u32 = 0x811c_9dc5;
    let mut mix = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193);
    mix(n);
    for k in 1..6 {
        mix(g.read_u32(group + k * 4));
    }
    for k in 0..6 {
        mix(g.read_u32(vert + k * 4));
    }
    MeshKey { addr: vert, generation: h }
}

/// Reads a group's vertex arrays (see the module notes).
pub(super) fn load_mesh(g: &mut dyn Guest, src: &MeshSource) -> ModelMesh {
    let gt = src.group;
    let n = g.read_u16(gt) as u32;
    let (mut vert, mut norm, mut tex, mut mat, mut matw) =
        (g.read_u32(gt + 4), g.read_u32(gt + 8), g.read_u32(gt + 0xc), g.read_u32(gt + 0x10), g.read_u32(gt + 0x14));
    let mut mesh = ModelMesh::default();
    let mut left = n;
    while left > 0 {
        let k = left.min(24);
        for i in 0..k {
            let f = |g: &mut dyn Guest, at: u32| f32::from_bits(g.read_u32(at));
            let pos = [f(g, vert + i * 12), f(g, vert + i * 12 + 4), f(g, vert + i * 12 + 8)];
            let normal = [f(g, norm + i * 12), f(g, norm + i * 12 + 4), f(g, norm + i * 12 + 8)];
            let uv = [g.read_u16(tex + i * 4), g.read_u16(tex + i * 4 + 2)];
            let mat_a = g.read_u8(mat + i * 2) as u32;
            let mat_b = g.read_u8(mat + i * 2 + 1) as u32;
            let h = g.read_u16(matw + i * 2) as u32;
            mesh.vertices.push(ModelVertex { pos, mat_a, normal, mat_b, uv, h });
        }
        mesh.batches.push(k);
        left -= k;
        vert += 0x120;
        norm += 0x120;
        tex += 0x60;
        mat += 0x30;
        matw += 0x30;
    }
    mesh
}

/// How far (world units, about a centimetre each) a model out of the
/// picture still counts for ray tracing.
const UNSEEN_RANGE: f32 = 3000.0;

/// `SOR_RT_MODEL_UNSEEN=0`: models out of the picture leave ray tracing
/// too, as before (shadows and reflections change with the camera).
fn unseen_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| env_on("SOR_RT_MODEL_UNSEEN"))
}

/// A model `draw_entry_main` left out because its bounding sphere is
/// outside the view (attr 0x1000000; the game stops there, before it lights
/// or links anything): its parts for the rays alone. The joints are this
/// frame's (they come from the model's move). The capture keeps them
/// (`Capture::unseen`) until [`host_unseen`] adds them to an item: a call
/// that made no packets has no place of its own in the draw order.
fn unseen(g: &mut dyn Guest, this: u32, attr: u32) -> Option<Built> {
    let (mut draws, mut meshes) = (Vec::new(), Vec::new());
    let skel = if attr & 0x2000 != 0 { g.read_u32(this + 0x120) } else { this };
    let (parts_num, parts, module) = (g.read_u16(this + 0x68) as u32, g.read_u32(this + 0x7c), g.read_u32(this + 0x78));
    if skel == 0 || parts_num == 0 || parts == 0 || module == 0 || g.read_u32(skel) & 1 != 0 {
        return None;
    }
    let (skel_module, wnmat) = (g.read_u32(skel + 0x78), g.read_u32(skel + 0x164));
    if skel_module == 0 || wnmat == 0 {
        return None;
    }
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let camera = Camera { wc: mat4(g, SCENE_WC), ws: mat4(g, SCENE_WS), offset: [0.0; 2], fog_scale: 0.0 };
    // The bounding sphere's centre (`mpCenter`).
    let centre = g.read_u32(skel + 0x88);
    if centre == 0 {
        return None;
    }
    let at = [0, 4, 8].map(|o| f32::from_bits(g.read_u32(centre + o)));
    let far = sor_native::rt::game::eye_of(&camera.ws).is_none_or(|e| {
        let d = [at[0] - e[0], at[1] - e[1], at[2] - e[2]];
        !(d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < UNSEEN_RANGE * UNSEEN_RANGE)
    });
    if far {
        return None;
    }
    let jnt_num = g.read_u16(skel_module + 2) as u32;
    let joints: Joints = (0..jnt_num.min(64)).map(|j| mat4(g, wnmat + j * 64)).collect();
    // A model with levels of detail that was never in view has not picked
    // one yet (`mDisp_status` 0): the detailed one.
    let unpicked = g.read_u8(module + 6) == 1 && g.read_u8(this + 0x131) == 0;
    for p in 0..parts_num {
        let part = parts + p * PART_STRIDE;
        let pattr = g.read_u32(part + 4);
        let hidden = if unpicked {
            pattr & 0x100_0000 == 0 || g.read_u8(module + 0x10 + p * 0x50 + 0x18) & 1 == 0
        } else {
            pattr & 0x800_0000 != 0
        };
        // Effect passes (masks, refraction) are no surface of their own.
        if g.read_u8(part) == 0 || hidden || pattr & (0x400 | 0x200 | 0x100 | 0x80) != 0 {
            continue;
        }
        let program = if pattr & 0x4000 != 0 { ModelProgram::World } else { ModelProgram::Base };
        let env = part_env(g, part);
        let groups = g.read_u8(part + 1) as u32;
        let (env_tbl, group_tbl) = (g.read_u32(part + 0xc), g.read_u32(part + 0x14));
        for gi in 0..groups {
            let genv = g.read_u32(env_tbl + gi * 4);
            let gtbl = g.read_u32(group_tbl + gi * 8 + wb * 4);
            if genv == 0 || gtbl == 0 || g.read_u16(gtbl) == 0 {
                continue;
            }
            let (tex0, tex1) = (g.read_u64(genv + 0x10), g.read_u64(genv + 0x20));
            let Some((material, _)) = material_passes(&env, tex0, tex1) else { continue };
            let mesh = mesh_key(g, gtbl);
            meshes.push(MeshSource { key: mesh, group: gtbl, kind: MeshKind::Model });
            let draw = ModelDraw {
                part: PartKey { instance: this, part: p << 8 | gi | MODEL_UNSEEN },
                mesh,
                program,
                joints: if program == ModelProgram::World { Joints::none() } else { joints.clone() },
                camera,
                lights: ModelLights { lv: [[0.0; 4]; 4], lc: [[0.0; 4]; 4] },
                alpha: 0x80,
                material,
                target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
            };
            draws.push(draw);
        }
    }
    // No packets, so nothing to claim.
    (!draws.is_empty()).then(|| Built { item: Item::Models(ModelSet { instance: this, draws }), claims: Vec::new(), meshes })
}

/// Adds the frame's parts out of the picture to its first opaque character
/// or prop, where the tracer finds them with the ones drawn. None drawn:
/// nothing to add them to, they are left out of this frame.
pub(super) fn host_unseen(frame: &mut sor_native::NativeFrame, draws: Vec<ModelDraw>, ram: &crate::mem::Ram) {
    if draws.is_empty() {
        return;
    }
    if super::env_set!("SOR_RT_UNSEEN_LOG") {
        let models: std::collections::BTreeSet<u32> = draws.iter().map(|d| d.part.instance).collect();
        eprintln!("unseen: {} models, {} parts for the rays alone", models.len(), draws.len());
    }
    // The near-camera fade draws its model into a side buffer.
    let fading = |this: u32| super::bodies::rd32(ram, this) & 0x8000_0000 != 0;
    let host = frame.entries.iter_mut().find_map(|e| match &mut e.item {
        // Not a floor reflection either.
        Item::Models(m) if m.instance & 0x8000_0000 == 0 && !m.draws.is_empty() && !fading(m.instance) && m.draws.iter().all(|d| d.material.blend == Blend::Opaque) => Some(m),
        _ => None,
    });
    if let Some(m) = host {
        m.draws.extend(draws);
    }
}

/// `classMODEL::draw_entry(this, pTag_addr)` at 0x1526f0, after it ran.
pub(super) fn draw_entry(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    let this = *int.first()? as u32;
    let attr = g.read_u32(this);
    // Not drawn this frame (hidden, culled, hidden with its parent). The
    // near-camera fade (0x80000000) draws the model into a side buffer that
    // the GS path's sprites blend back; the model itself is native (its
    // packets go to that buffer as on the GS path) unless switched off.
    let refl = REFLECT.with(|r| r.get());
    if refl.is_none() && (attr & (1 | 0x40_0000 | 0x100_0000) != 0 || (attr & 0x8000_0000 != 0 && skip("fade"))) {
        if attr & (1 | 0x40_0000 | 0x100_0000) == 0 {
            why_model(g, this, &format!("model attr {:#x}", attr & 0x8000_0000));
        }
        if attr & (1 | 0x40_0000 | 0x100_0000 | 0x8000_0000) == 0x100_0000 && sor_native::rt::relight::active() && unseen_on() {
            return unseen(g, this, attr);
        }
        return None;
    }
    // Attached models (0x2000: robes, armour pieces, held props) upload no
    // joints of their own: their packets run on the joints the parent
    // (`mpOya_model`) left in VU memory, so the vertices index the
    // parent's joints.
    let skel = if attr & 0x2000 != 0 {
        let oya = g.read_u32(this + 0x120);
        if oya == 0 || skip("child") {
            why_model(g, this, "child without parent");
            return None;
        }
        oya
    } else {
        this
    };
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let parts_num = g.read_u16(this + 0x68) as u32;
    let parts = g.read_u32(this + 0x7c);
    let module = g.read_u32(this + 0x78);
    if parts_num == 0 || parts == 0 || module == 0 {
        return None;
    }
    let tag_end = g.read_u32(this + 0x14c);
    let skel_module = g.read_u32(skel + 0x78);
    if skel_module == 0 {
        return None;
    }
    let jnt_num = g.read_u16(skel_module + 2) as u32;
    let wnmat = g.read_u32(skel + 0x164);
    let joints: Joints = (0..jnt_num.min(64)).map(|j| mat4(g, wnmat + j * 64)).collect();
    let (lc_at, lv_at) = (g.read_u32(this + 0x15c), g.read_u32(this + 0x160));
    let lc = mat4(g, lc_at);
    let lv = mat4(g, lv_at);
    let camera = match refl {
        Some(c) => c,
        None => Camera { wc: mat4(g, SCENE_WC), ws: mat4(g, SCENE_WS), offset: [0.0; 2], fog_scale: 0.0 },
    };

    dump_parts(g, this, parts, parts_num, jnt_num, wb);
    let mut spec = if refl.is_some() { (0..parts_num).map(|_| None).collect() } else { super::spec::packets(g, attr, parts, parts_num, wb) };
    let mut draws = Vec::new();
    let mut claims: Vec<Range<u32>> = Vec::new();
    let mut meshes = Vec::new();
    let mut semis: Vec<Built> = Vec::new();
    // This call's `ot_semi_entry` packets (see `note_entry`).
    let entries = if refl.is_some() { Vec::new() } else { ENTRIES.with(|e| std::mem::take(&mut *e.borrow_mut())) };
    // This call's clipped parts' scissor packets (see `note_scis`).
    let scis = if refl.is_some() || !native_model_scis() { Vec::new() } else { SCIS.with(|e| std::mem::take(&mut *e.borrow_mut())) };
    let scis_of = |part: u32| scis.iter().find(|&&(p, _)| p == part).map(|&(_, b)| b..b + super::stage::SCIS_SIZE);
    // Last part first: tag_make links each part in front of the last (the
    // OT link prepends), so the GS draws them in reverse, and layered
    // parts (armbands over arms) tie in depth the same way only in that
    // order.
    // The near-camera fade (model 0x80000000) links the parts the other
    // way round (`parts_tag_link` walks them backwards), so the GS draws
    // them first to last.
    let fade = attr & 0x8000_0000 != 0;
    for i in 0..parts_num {
        let p = if fade { i } else { parts_num - 1 - i };
        let part = parts + p * PART_STRIDE;
        let mut pattr = g.read_u32(part + 4);
        if refl.is_some() {
            // `shadowreflect_draw`'s own choice of parts.
            let tbl = module + 0x10 + p * 0x50;
            if g.read_u8(tbl + 0x18) & 1 == 0 || g.read_u32(tbl + 0x40) & 2 == 0 || pattr & 0x300_0000 == 0 {
                continue;
            }
        } else if g.read_u8(part) == 0 || pattr & 0x800_0000 != 0 || seen.shadowed.contains(&(this, p)) {
            continue;
        }
        if attr & 0x20_0000 != 0 {
            pattr = (pattr & 0xfffd_dfff) | 4;
        }
        // Flash (model 0x80, which `draw_entry_main` turns into 0x800000
        // and may clear before this runs): every part goes through the
        // one-pass light map, and `parts_tag_link` left vu_type 11.
        if attr & 0x80 != 0 || g.read_u8(part + 2) == 11 {
            pattr = (pattr & 0xfffd_dfff) | 0x100;
        }
        // model[12] (specular, `spec`) and model[13] (the same, clipped):
        // their own two-pass draw below.
        let vu = g.read_u8(part + 2);
        let sp = spec[p as usize].take().filter(|_| vu == 12 || (vu == 13 && native_model_clip()));
        // Effect passes `parts_tag_link` picks before the specular one
        // (its order: 0x400, 0x200, 0x100, then 0x20000, 0x80). Each has
        // its own per-frame packet linked into the ordering table alone.
        let effect = if refl.is_some() {
            None
        } else if pattr & 0x400 != 0 {
            (!skip("semi15")).then(|| (ModelProgram::ScreenUv { lit: true, c: [237f32.to_bits(), 127f32.to_bits()], k: 1f32.to_bits() }, None))
        } else if pattr & 0x200 != 0 {
            if skip("mask") {
                None
            } else {
                // MD_MASK_PARTS_TRANS: the mask matrix (VU 0x284, columns)
                // at +0x20, the part's env ref tag at +0x70.
                effect_packet(g, &entries, part, 0x70).map(|pkt| {
                    let row = [0, 1, 2, 3].map(|c| g.read_u32(pkt + 0x20 + c * 16 + 8));
                    (ModelProgram::Mask { row }, Some(pkt))
                })
            }
        } else if pattr & 0x100 != 0 {
            if skip("spec2") {
                None
            } else {
                spec2_packet(g, &entries, part, wb).map(|pkt| (ModelProgram::LightMapCull, Some(pkt)))
            }
        } else if sp.is_none() && pattr & 0x2_0000 == 0 && pattr & 0x80 != 0 {
            if skip("refract") {
                None
            } else {
                // MD_REFRACT_PARTS_TRANS (`make_refract_parts_trans`
                // 0x220440): VU 0x3e8 = (cx, cy, rate, 0) at +0xb0, the
                // part's env ref at +0xd0.
                effect_packet(g, &entries, part, 0xd0).map(|pkt| {
                    let c = [g.read_u32(pkt + 0xb0), g.read_u32(pkt + 0xb4)];
                    (ModelProgram::ScreenUv { lit: false, c, k: g.read_u32(pkt + 0xb8) }, Some(pkt))
                })
            }
        } else {
            None
        };
        if refl.is_none() && effect.is_none() && sp.is_none() && pattr & (0x400 | 0x200 | 0x100 | 0x2_0000 | 0x80) != 0 {
            why(g, part, wb, &format!("part attr {:#x} vu {vu}", pattr & (0x400 | 0x200 | 0x100 | 0x2_0000 | 0x80)));
            continue;
        }
        // Semi-transparent parts: the plain programs, but `parts_tag_link`
        // links each into the ordering table on its own (`ot_semi_entry`),
        // so each becomes its own item, placed where the GS draws it.
        // Effect parts are linked the same way.
        let semi = refl.is_none() && sp.is_none() && (pattr & 1 != 0 || effect.is_some());
        if semi && effect.is_none() && skip("semi") {
            continue;
        }
        // Cloth (`pCloth_wk`): no code in the game ever sets or reads this
        // field (it is only cleared), so no part takes this; kept as a
        // guard, since a moving mesh could not use the uploaded one.
        if g.read_u32(part + 0x10) != 0 {
            why(g, part, wb, "cloth");
            continue;
        }
        let program = match effect {
            Some((prog, _)) => prog,
            None => match g.read_u8(part + 2) {
                0 | 12 => ModelProgram::Base,
                1 => ModelProgram::NoReject,
                2 => ModelProgram::BackFace,
                3 | 13 if native_model_clip() => ModelProgram::Clipped { back_face: false },
                4 if native_model_clip() => ModelProgram::Clipped { back_face: true },
                18 => ModelProgram::World,
                v => {
                    why(g, part, wb, &format!("program {v}"));
                    continue;
                }
            },
        };
        // The reflection is seen from below the floor: winding flips, so
        // nothing is culled (the depth test sorts the model's faces).
        let program = match (refl.is_some(), program) {
            (true, ModelProgram::BackFace) => ModelProgram::Base,
            (true, ModelProgram::Clipped { .. }) => ModelProgram::Clipped { back_face: false },
            (_, p) => p,
        };
        // The pass's TEST: depth GEQUAL, cut-out parts alpha GEQUAL 0x20.
        let refl_nuki = refl.is_some() && g.read_u32(module + 0x10 + p * 0x50 + 0x1c) & 2 != 0;
        let env = part_env(g, part);
        let groups = g.read_u8(part + 1) as u32;
        let env_tbl = g.read_u32(part + 0xc);
        let group_tbl = g.read_u32(part + 0x14);
        // `ppGroup_env_p_tbl[wb]` points at the first env-plus entry.
        let env_plus_tbl = g.read_u32(part + 0x24 + wb * 4);
        let env_plus = g.read_u32(env_plus_tbl);
        let me0 = g.read_u32(part + 0xe0);
        let base = [0xf0, 0xf4, 0xf8].map(|o| f32::from_bits(g.read_u32(part + o)));
        // model[11]: the light map alone, its state and constants from the
        // part's ot packet (`make_specular_parts_trans2`, see `spec2_packet`).
        let spec2 = match effect {
            Some((ModelProgram::LightMapCull, Some(pkt))) => Some(super::spec::spec2(g, pkt)),
            _ => None,
        };
        let mut lcp = lc;
        for col in lcp.iter_mut() {
            for c in 0..3 {
                col[c] *= base[c];
            }
            col[3] *= 128.0;
        }
        let mut part_draws = Vec::new();
        let mut ok = true;
        for gi in 0..groups {
            let genv = g.read_u32(env_tbl + gi * 4);
            let gtbl = g.read_u32(group_tbl + gi * 8 + wb * 4);
            if genv == 0 || gtbl == 0 || g.read_u16(gtbl) == 0 {
                continue;
            }
            let tex1 = g.read_u64(genv + 0x20);
            let (material, fail_pass, light_map) = match &sp {
                None if spec2.is_some() => match spec2.as_ref().and_then(|s| s.material(tex1)) {
                    Some(m) => (m, None, None),
                    None => {
                        ok = false;
                        break;
                    }
                },
                None => match material_passes(&env, g.read_u64(genv + 0x10), tex1) {
                    Some((m, fail)) => (m, fail, None),
                    None => {
                        ok = false;
                        break;
                    }
                },
                Some(_) => match super::spec::materials(g, env_plus + gi * 0xe0, tex1) {
                    Some((a, fail, b)) => (a, fail, Some(b)),
                    None => {
                        ok = false;
                        break;
                    }
                },
            };
            let (material, fail_pass, light_map) = if refl.is_some() {
                let mut m = material;
                m.depth_test = DepthTest::GreaterEqual;
                m.alpha_ref = refl_nuki.then_some(0x20);
                m.alpha_fail = false;
                (m, None, None)
            } else {
                (material, fail_pass, light_map)
            };
            let mesh = mesh_key(g, gtbl);
            meshes.push(MeshSource { key: mesh, group: gtbl, kind: MeshKind::Model });
            let lights = match &spec2 {
                Some(s) => s.lights(),
                // model[10]: the part's base colour, unlit.
                None if matches!(program, ModelProgram::ScreenUv { lit: false, .. }) => {
                    let mut lc = [[0.0f32; 4]; 4];
                    lc[3] = [base[0], base[1], base[2], 0.0];
                    ModelLights { lv, lc }
                }
                None => ModelLights { lv, lc: lcp },
            };
            part_draws.push(ModelDraw {
                part: PartKey { instance: if refl.is_some() { this | 0x8000_0000 } else { this }, part: p << 8 | gi },
                mesh,
                program,
                joints: if program == ModelProgram::World { Joints::none() } else { joints.clone() },
                camera,
                lights: lights.clone(),
                // The reflection's `fix_alpha` 0 replaces the part's alpha.
                alpha: if refl.is_some() { 0 } else { spec2.as_ref().map_or(me0 as u8, |s| s.rgba[3]) },
                material,
                target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
            });
            // model[12]'s light-map pass right after the lit pass, as the
            // kick has it (same positions, Z GEQUAL, additive).
            // AFAIL = RGB_ONLY: the failing pixels after the passing ones.
            if let Some(fail) = &fail_pass {
                part_draws.push(ModelDraw {
                    part: PartKey { instance: this, part: p << 8 | gi | 0x40 },
                    mesh,
                    program,
                    joints: if program == ModelProgram::World { Joints::none() } else { joints.clone() },
                    camera,
                    lights,
                    alpha: me0 as u8,
                    material: fail.clone(),
                    target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
                });
            }
            if let (Some(sp), Some(lm)) = (&sp, light_map) {
                let mut lc = [[0.0f32; 4]; 4];
                lc[0][0] = sp.rate;
                lc[3] = [sp.rgba[0] as f32, sp.rgba[1] as f32, sp.rgba[2] as f32, 0.0];
                part_draws.push(ModelDraw {
                    part: PartKey { instance: this, part: p << 8 | gi | 0x80 },
                    mesh,
                    program: if vu == 13 { ModelProgram::LightMapClipped } else { ModelProgram::LightMap },
                    joints: joints.clone(),
                    camera,
                    lights: ModelLights { lv: sp.rh, lc },
                    alpha: sp.rgba[3],
                    material: lm,
                    target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
                });
            }
        }
        if sp.is_some() && super::env_set!("SOR_NATIVE_SPEC_TRACE") && !ok {
            eprintln!("spec: model {this:#x} part {p}: a group's state is not native");
        }
        if !ok {
            let genv = g.read_u32(env_tbl);
            let tfx = if genv != 0 { (g.read_u64(genv + 0x10) >> 35) & 3 } else { 9 };
            let r = format!("state test {:#x} alpha {:#x} prim {:#x} tex0-tfx {} spec {}", env.test, env.alpha, env.prim, tfx, sp.is_some());
            why(g, part, wb, &r);
        }
        if !ok || part_draws.is_empty() {
            continue;
        }
        // The part's chain: from its first tag to the next part's (or the
        // model's end tag).
        let start = g.read_u32(part + 0x40 + wb * 4) & 0x0fff_ffff;
        let end = if p + 1 < parts_num {
            g.read_u32(part + PART_STRIDE + 0x40 + wb * 4) & 0x0fff_ffff
        } else {
            tag_end & 0x0fff_ffff
        };
        if start == 0 || end <= start || end - start > 0x10_0000 {
            why(g, part, wb, "chain");
            continue;
        }
        why(g, part, wb, "NATIVE");
        if semi {
            let mut claims = vec![start..end];
            claims.extend(scis_of(part));
            if let Some((prog, Some(pkt))) = effect {
                if let Some(e) = entries.iter().find(|e| e.0 == pkt) {
                    claims.insert(0, e.0..e.1);
                }
                // model[11]'s packet calls a 2-qword stub that jumps into
                // the part's group chain.
                if prog == ModelProgram::LightMapCull {
                    let stub = g.read_u32(pkt + 0x144) & 0x0fff_ffff;
                    claims.push(stub..stub + 0x20);
                }
            }
            semis.push(Built {
                item: Item::Models(ModelSet { instance: this, draws: part_draws }),
                claims,
                meshes: Vec::new(),
            });
            continue;
        }
        claims.push(start..end);
        claims.extend(scis_of(part));
        if let Some(sp) = &sp {
            claims.push(sp.packet..sp.packet + super::spec::PACKET_SIZE);
        }
        draws.extend(part_draws);
    }
    claims.sort_by_key(|r| r.start);
    // `SOR_MODEL_TRACE=all|ADDR`: a model's claims and parts, per frame.
    if super::env_set!("SOR_MODEL_TRACE") && std::env::var("SOR_MODEL_TRACE").ok().is_some_and(|v| v == "all" || u32::from_str_radix(v.trim_start_matches("0x"), 16).ok() == Some(this)) {
        let sc: Vec<_> = semis.iter().map(|b| b.claims.clone()).collect();
        eprintln!("model trace f{} {this:#x} wb {wb}: claims {claims:x?} semis {sc:x?}", seen.frame);
        for p in 0..parts_num {
            let part = parts + p * PART_STRIDE;
            eprintln!("  part {p}: on {} pattr {:#x} vu {} chain {:#x}/{:#x}", g.read_u8(part), g.read_u32(part + 4), g.read_u8(part + 2), g.read_u32(part + 0x40), g.read_u32(part + 0x44));
        }
    }
    let mut items = semis;
    if !draws.is_empty() {
        let instance = if refl.is_some() { this | 0x8000_0000 } else { this };
        items.insert(0, Built { item: Item::Models(ModelSet { instance, draws }), claims, meshes: Vec::new() });
    }
    if items.is_empty() {
        return None;
    }
    // Every mesh rides on the first item (the caller loads its meshes).
    let mut first = items.remove(0);
    first.meshes = meshes;
    super::fx::push_more(items);
    Some(first)
}

thread_local! {
    /// The packets `parts_tag_link` linked into the ordering table on their
    /// own (`ot_semi_entry` 0x149d30 / `ot_semi_entry_prim` 0x149c60:
    /// start, end) during the `draw_entry` call being captured.
    static ENTRIES: std::cell::RefCell<Vec<(u32, u32)>> = Default::default();
}

thread_local! {
    /// `make_scis_parts_trans(this, pBuf, pParts, wb)` calls made inside
    /// the `draw_entry` call being captured: (part, packet).
    static SCIS: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A clipped part's scissor packet (VU constants, then the part's chain
/// called again through the clipping program) built inside a captured
/// `draw_entry`: claimed with the part when the part is native, so the
/// capture leaves it out (`SOR_NATIVE_MODEL_SCIS=0`: kept as before).
pub(super) fn note_scis(int: &[u64]) {
    if let (Some(&buf), Some(&part)) = (int.get(1), int.get(2)) {
        SCIS.with(|s| s.borrow_mut().push((part as u32, buf as u32 & 0x0fff_ffff)));
    }
}

/// A new `draw_entry` call: scissor packets of an earlier one are stale.
pub(super) fn clear_scis() {
    SCIS.with(|s| s.borrow_mut().clear());
}

fn native_model_scis() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_MODEL_SCIS").map_or(true, |v| v != "0"))
}

/// Notes an `ot_semi_entry`/`ot_semi_entry_prim` call made inside a
/// captured `draw_entry` (from `Capture::observe`).
pub(super) fn note_entry(start: u32, end: u32) {
    ENTRIES.with(|e| e.borrow_mut().push((start & 0x0fff_ffff, end & 0x0fff_ffff)));
}

/// model[11]'s ot packet of `part` (0x190 bytes): its call at +0x140 goes
/// to a stub whose first tag is `next` to the part's group chain
/// (`pTag_group_wb[wb]`).
fn spec2_packet(g: &mut dyn Guest, entries: &[(u32, u32)], part: u32, wb: u32) -> Option<u32> {
    let group = g.read_u32(part + 0x48 + wb * 4) & 0x0fff_ffff;
    entries.iter().map(|e| e.0).find(|&s| {
        let call = g.read_u64(s + 0x140);
        let stub = (call >> 32) as u32 & 0x0fff_ffff;
        call as u32 & 0x7000_0000 == 0x5000_0000 && stub != 0 && g.read_u32(stub + 4) & 0x0fff_ffff == group
    })
}

/// The ot entry packet of `part` among `entries`: the one holding the ref
/// tag to the part's env (`part + 0x90`, 7 qwords) at `at`.
fn effect_packet(g: &mut dyn Guest, entries: &[(u32, u32)], part: u32, at: u32) -> Option<u32> {
    let want = (((part + 0x90) & 0x0fff_ffff) as u64) << 32 | 0x3000_0007;
    entries.iter().map(|e| e.0).find(|&s| s != 0 && g.read_u64(s + at) == want)
}

thread_local! {
    /// Set while [`reflected`] builds a model's floor reflection.
    static REFLECT: std::cell::Cell<Option<Camera>> = const { std::cell::Cell::new(None) };
}

/// A model as `classSHADOW::shadowreflect_draw` draws it on a shiny floor
/// (`packet_obj_draw` of its parts with the mirrored camera): the parts
/// that pass chooses, drawn with no culling, depth GEQUAL, alpha 0. The
/// claims are the parts' chains.
pub(super) fn reflected(g: &mut dyn Guest, this: u32, camera: Camera, seen: &Seen) -> Option<Built> {
    REFLECT.with(|r| r.set(Some(camera)));
    let built = draw_entry(g, &[this as u64], seen);
    REFLECT.with(|r| r.set(None));
    built
}

/// `SOR_NATIVE_SKIP=semi,child`: leaves those part kinds on the GS path
/// (to bisect a native difference).
fn skip(what: &str) -> bool {
    static SKIP: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SKIP.get_or_init(|| {
        std::env::var("SOR_NATIVE_SKIP").map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default()
    })
    .iter()
    .any(|w| w == what)
}

/// Clipped parts (model[3]/[4]) go native unless `SOR_NATIVE_MODEL_CLIP=0`
/// (to compare with the GS path drawing them).
fn native_model_clip() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_MODEL_CLIP").map_or(true, |v| v != "0"))
}

thread_local! {
    static DUMPED: std::cell::RefCell<std::collections::HashSet<u32>> = Default::default();
}

/// `SOR_NATIVE_DUMP_PARTS`: once per model instance, a line per part (its
/// attributes, program, groups, vertex count, the joints its vertices use
/// and each group's TEX0), to see how a model is split.
fn dump_parts(g: &mut dyn Guest, this: u32, parts: u32, parts_num: u32, jnt_num: u32, wb: u32) {
    if !super::env_set!("SOR_NATIVE_DUMP_PARTS") || !DUMPED.with(|d| d.borrow_mut().insert(this)) {
        return;
    }
    let module = g.read_u32(this + 0x78);
    let (wn, wn0, wn1) = (g.read_u32(this + 0x164), g.read_u32(this + 0x198), g.read_u32(this + 0x19c));
    let t = |g: &mut dyn Guest, at: u32| [0x30, 0x34, 0x38].map(|o| f32::from_bits(g.read_u32(at + o)));
    let (j, j0, j1) = (t(g, wn), t(g, wn0), t(g, wn1));
    eprintln!(
        "model {this:#x} module {module:#x} attr {:#x}: {parts_num} parts, {jnt_num} joints, wb {wb}, wnmat {wn:#x} {j:?} wb0 {wn0:#x} {j0:?} wb1 {wn1:#x} {j1:?}",
        g.read_u32(this)
    );
    for p in 0..parts_num {
        let part = parts + p * PART_STRIDE;
        let (disp, groups, vu, attr) = (g.read_u8(part), g.read_u8(part + 1) as u32, g.read_u8(part + 2), g.read_u32(part + 4));
        let (env_tbl, group_tbl) = (g.read_u32(part + 0xc), g.read_u32(part + 0x14));
        let mut verts = 0;
        let mut joints = std::collections::BTreeSet::new();
        let mut texs = Vec::new();
        for gi in 0..groups {
            let gt = g.read_u32(group_tbl + gi * 8 + wb * 4);
            if gt == 0 {
                continue;
            }
            let n = g.read_u16(gt) as u32;
            verts += n;
            let mat = g.read_u32(gt + 0x10);
            for i in 0..n {
                let at = mat + i / 24 * 0x30 + i % 24 * 2;
                joints.insert(g.read_u8(at) / 4);
                let b = g.read_u8(at + 1);
                if b != 0 {
                    joints.insert(b / 4);
                }
            }
            let genv = g.read_u32(env_tbl + gi * 4);
            if genv != 0 {
                texs.push(format!("{:#x}", g.read_u64(genv + 0x10) & 0x3fff));
            }
        }
        eprintln!(
            "  part {p}: disp {disp} vu {vu} attr {attr:#x} groups {groups} verts {verts} joints {joints:?} tbp {}",
            texs.join(",")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_part_state_is_native_and_effects_are_not() {
        let env = PartEnv { test: 0x5020a, alpha: 0x44, prim: 0x3c };
        let m = material(&env, 0x4_0000_0000, 0xc8_0000_0360).unwrap();
        assert_eq!(m.blend, Blend::Opaque);
        assert_eq!(m.depth_test, DepthTest::GreaterEqual);
        assert_eq!(m.filter, Filter::Linear);
        assert!(m.tcc);
        assert_eq!(m.alpha_ref, None);
        // A FIX alpha blend is not one the pipeline has.
        let fix = PartEnv { test: 0x5020a, alpha: 0x80_0000_0028, prim: 0x7c };
        assert!(material(&fix, 0, 0).is_none());
        // Destination alpha test.
        let date = PartEnv { test: 0x5420a, alpha: 0x44, prim: 0x3c };
        assert!(material(&date, 0, 0).is_none());
    }
}

thread_local! {
    static WHY: std::cell::RefCell<(u64, std::collections::BTreeMap<String, (u64, u64)>)> = Default::default();
}

fn why_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_NATIVE_WHY").is_some())
}

/// `SOR_NATIVE_WHY`: counts parts (and their vertices) by why they are or
/// are not native, printed every 2000 records.
fn why(g: &mut dyn Guest, part: u32, wb: u32, reason: &str) {
    if !why_on() {
        return;
    }
    let groups = g.read_u8(part + 1) as u32;
    let group_tbl = g.read_u32(part + 0x14);
    let mut verts = 0u64;
    for gi in 0..groups {
        let gt = g.read_u32(group_tbl + gi * 8 + wb * 4);
        if gt != 0 {
            verts += g.read_u16(gt) as u64;
        }
    }
    why_add(reason, verts);
}

fn why_model(g: &mut dyn Guest, this: u32, reason: &str) {
    if !why_on() {
        return;
    }
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let n = g.read_u16(this + 0x68) as u32;
    let parts = g.read_u32(this + 0x7c);
    for p in 0..n {
        let part = parts + p * PART_STRIDE;
        if g.read_u8(part) != 0 {
            why(g, part, wb, reason);
        }
    }
}

pub(super) fn why_add(reason: &str, verts: u64) {
    WHY.with(|w| {
        let mut w = w.borrow_mut();
        let e = w.1.entry(reason.to_owned()).or_default();
        e.0 += 1;
        e.1 += verts;
        w.0 += 1;
        if w.0 % 2000 == 0 {
            let mut s = String::from("native why (parts, verts):");
            for (k, (n, v)) in &w.1 {
                s += &format!("\n  {k}: {n} {v}");
            }
            eprintln!("{s}");
        }
    });
}
