//! Level geometry (`System::Stage`): one [`StageSet`] per
//! `classSCR::entry(no)` call (0x223e30), read from the game's own level
//! data after the call has run (the call picks each part's VU1 program,
//! culls and links the parts, so its results are what the item needs).
//! See `docs/vu1/stage.md`.
//!
//! As for characters, everything comes from what the packet code reads,
//! never from the packets:
//!
//! - meshes from each part's group tables (`MOD_SCR_GROUP_TBL`: position,
//!   UV and prelit colour/flag arrays the `ref` tags point at, 20 vertices
//!   per VU1 batch), one mesh per part since the strip runs on across
//!   batches and groups;
//! - point lights from the model's `mpLc_wb` / `mpLv_wb` (what the
//!   first-trans block sends to VU 0x3f8), fog scale from 0x4e4818 (VU
//!   0x3ee.w), the alpha tag from the part's env VIF data (VU 0x3ee.z);
//! - camera from the scene's `mWs` / `mWv` (VU 0x3f0 / 0x3f4);
//! - GS state from the part's env (`TEST`, `ALPHA`, `PRIM`) and each
//!   group's `TEX0` / `TEX1`.
//!
//! Parts on the normal programs (stage[0..3]) and their full-clipping
//! versions (stage[4..7], parts whose sphere straddles the view, attr
//! 0x40) are taken. Semi parts (attr 1), moving parts (attr 0x8000, their
//! own matrices), whole-model constant colour (stage[21]) and models also
//! drawn by the water reflection stay on the GS path; only the chains of
//! the parts taken are claimed. A clipped part's per-frame scissor packet
//! (`make_scis_parts_trans`, VU constants only, no draws) is left to run.

use std::ops::Range;

use sor_native::items::*;
use sor_sim::guest::Guest;

use super::model::{mat4, material_passes, part_env, PART_STRIDE, SCENE_WC, SCENE_WS, WB_ID};
use super::{Built, MeshKind, MeshSource, Seen};

/// `classSYSTEM::mFlag` (bit 31: no stage drawing this frame).
const SYSTEM_FLAG: u32 = 0x4ea16c;
/// The fog scale the per-frame VU1 header copies to 0x3ee.w.
const FOG_SCALE: u32 = 0x4e4818;
/// Vertices per VU1 batch and the per-batch strides of the arrays.
const BATCH: u32 = 20;
const VERT_STRIDE: u32 = 0xf0;
const UV_STRIDE: u32 = 0x50;
const RGBF_STRIDE: u32 = 0x50;
/// Size of one batch's micro packet in the group chain (`tag_make`).
const BATCH_TAGS: u32 = 0x80;

fn group_table(g: &mut dyn Guest, ct: u32, gi: u32, wb: u32) -> u32 {
    g.read_u32(ct + gi * 8 + wb * 4)
}

/// A part mesh's identity: its first position array, plus a check of
/// every group's table so a level loaded again at the same address is a
/// new mesh. Colours animated by `vert_color_ofs_chg_parts` (a table per
/// packet buffer, rewritten in place) are hashed too, so a change is a
/// new mesh.
fn mesh_key(g: &mut dyn Guest, ct: u32, groups: u32, wb: u32) -> Option<MeshKey> {
    let mut h: u32 = 0x811c_9dc5;
    let mut mix = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193);
    let mut first = 0;
    for gi in 0..groups {
        let t = group_table(g, ct, gi, wb);
        if t == 0 {
            return None;
        }
        let n = g.read_u16(t) as u32;
        let (vert, tex, rgbf) = (g.read_u32(t + 4), g.read_u32(t + 0xc), g.read_u32(t + 0x10));
        if gi == 0 {
            first = vert;
        }
        for v in [t, n, vert, tex, rgbf] {
            mix(v);
        }
        for k in 0..3 {
            mix(g.read_u32(vert + k * 4));
        }
        let other = group_table(g, ct, gi, wb ^ 1);
        if other != 0 && other != t && g.read_u32(other + 0x10) != rgbf {
            for i in 0..n {
                mix(g.read_u32(rgbf + i / BATCH * RGBF_STRIDE + i % BATCH * 4));
            }
        }
    }
    (first != 0).then_some(MeshKey { addr: first, generation: h })
}

/// Reads a part's vertex arrays, group after group (see the module notes).
pub(super) fn load_mesh(g: &mut dyn Guest, ct: u32, groups: u32, wb: u32) -> StageMesh {
    let mut mesh = StageMesh::default();
    for gi in 0..groups {
        let t = group_table(g, ct, gi, wb);
        let n = g.read_u16(t) as u32;
        let (mut vert, mut tex, mut rgbf) = (g.read_u32(t + 4), g.read_u32(t + 0xc), g.read_u32(t + 0x10));
        let mut left = n;
        while left > 0 {
            let k = left.min(BATCH);
            for i in 0..k {
                let f = |g: &mut dyn Guest, at: u32| f32::from_bits(g.read_u32(at));
                let pos = [f(g, vert + i * 12), f(g, vert + i * 12 + 4), f(g, vert + i * 12 + 8)];
                let uv = [g.read_u16(tex + i * 4), g.read_u16(tex + i * 4 + 2)];
                let rgbf = g.read_u32(rgbf + i * 4).to_le_bytes();
                mesh.vertices.push(StageVertex { pos, uv, rgbf });
            }
            left -= k;
            vert += VERT_STRIDE;
            tex += UV_STRIDE;
            rgbf += RGBF_STRIDE;
        }
        mesh.groups.push(n);
    }
    mesh
}

/// The guest range of a part's chain (`tag_make`): its env `ref` tag, the
/// micro tag, the call / next / end tags, then the group list (an env tag
/// per group, a micro packet per batch, `ret`). `None` when the layout is
/// not that one.
fn chain(g: &mut dyn Guest, part: u32, ct: u32, groups: u32, wb: u32) -> Option<Range<u32>> {
    let head = g.read_u32(part + 0x58 + wb * 4) & 0x0fff_ffff;
    let call = g.read_u32(part + 0x68 + wb * 4) & 0x0fff_ffff;
    if head == 0 || call != head + 0x20 {
        return None;
    }
    let mut end = call + 0x30;
    for gi in 0..groups {
        let t = group_table(g, ct, gi, wb);
        let n = g.read_u16(t) as u32;
        end += 0x10 + n.div_ceil(BATCH) * BATCH_TAGS;
    }
    end += 0x10;
    (end - head < 0x10_0000).then_some(head..end)
}

/// Clipped parts (stage[4..7]) go native unless `SOR_NATIVE_STAGE_CLIP=0`
/// (to compare with the GS path drawing them).
fn native_stage_clip() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_STAGE_CLIP").map_or(true, |v| v != "0"))
}

/// Semi-transparent stage parts go native unless `SOR_NATIVE_STAGE_SEMI=0`.
fn native_stage_semi() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_STAGE_SEMI").map_or(true, |v| v != "0"))
}

thread_local! {
    static DUMPED: std::cell::RefCell<std::collections::HashSet<u32>> = Default::default();
}

/// `classSCR::entry(this, no)` at 0x223e30, after it ran.
pub(super) fn entry(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    let this = *int.first()? as u32;
    if seen.mirrored.contains(&this) || g.read_u32(SYSTEM_FLAG) & 0x8000_0000 != 0 {
        return None;
    }
    let model = g.read_u32(this);
    if model == 0 || g.read_u32(model) & 0x8000_0000 != 0 {
        return None;
    }
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let parts_num = g.read_u16(model + 0x68) as u32;
    let parts = g.read_u32(model + 0x7c);
    if parts_num == 0 || parts == 0 {
        return None;
    }
    let fenv = g.read_u32(model + 0x180 + wb * 4);
    let fog = (g.read_u64(fenv + 0x10) as u32).to_le_bytes();
    let (lc_at, lv_at) = (g.read_u32(model + 0x188 + wb * 4), g.read_u32(model + 0x190 + wb * 4));
    let mut lc = mat4(g, lc_at);
    let mut lv = mat4(g, lv_at);
    for j in 0..4 {
        lc[j][3] = 0.0;
        // Unused lights: zero colour, positions left as stack data.
        if lc[j][..3].iter().all(|&c| c == 0.0) || lv.iter().any(|r| !r[j].is_finite()) {
            lc[j] = [0.0; 4];
            for row in lv.iter_mut() {
                row[j] = 0.0;
            }
        }
    }
    let fog_scale = f32::from_bits(g.read_u32(FOG_SCALE));
    let camera = Camera { wc: mat4(g, SCENE_WC), ws: mat4(g, SCENE_WS), offset: [0.0; 2], fog_scale };

    if std::env::var_os("SOR_NATIVE_DUMP_PARTS").is_some() && DUMPED.with(|d| d.borrow_mut().insert(model)) {
        eprintln!("scr {this:#x} model {model:#x}: {parts_num} parts");
        for p in 0..parts_num {
            let part = parts + p * PART_STRIDE;
            let (groups, vu, attr) = (g.read_u8(part + 1) as u32, g.read_u8(part + 2), g.read_u32(part + 4));
            let ct = g.read_u32(part + 0x14);
            let verts: u32 = (0..groups).map(|gi| { let t = group_table(g, ct, gi, wb); if t == 0 { 0 } else { g.read_u16(t) as u32 } }).sum();
            let env = part_env(g, part);
            eprintln!("  part {p}: vu {vu} attr {attr:#x} groups {groups} verts {verts} test {:#x} alpha {:#x} prim {:#x}", env.test, env.alpha, env.prim);
        }
    }
    let mut draws = Vec::new();
    let mut claims: Vec<Range<u32>> = Vec::new();
    let mut meshes = Vec::new();
    let mut semis: Vec<Built> = Vec::new();
    // The parts' chains are linked at the head of the model's list, so the
    // GS sees the last linked part first.
    for p in (0..parts_num).rev() {
        let part = parts + p * PART_STRIDE;
        let pa = g.read_u32(part + 4);
        let vu = g.read_u8(part + 2);
        // Semi-transparent parts (attr 1): linked into the ordering table
        // each on its own, so each becomes its own item, placed where the
        // GS draws it (as model semi parts).
        let semi = pa & 1 != 0 && native_stage_semi();
        if pa & (0x800_0000 | 0x8000 | 0x1) & !(semi as u32) != 0 || seen.shadowed.contains(&(model, p)) {
            if pa & 0x800_0000 == 0 && !seen.shadowed.contains(&(model, p)) {
                stage_why(g, part, wb, &format!("stage attr {:#x} vu {vu}", pa & 0x8001));
            }
            continue;
        }
        let program = match vu & !4 {
            _ if vu > 7 => {
                stage_why(g, part, wb, &format!("stage vu {vu}"));
                continue;
            }
            0 => StageProgram::Prelit,
            1 => StageProgram::PrelitBackFace,
            2 => StageProgram::Lit,
            _ => StageProgram::LitBackFace,
        };
        let clip = vu >= 4;
        if !native_stage_clip() && clip {
            continue;
        }
        let env = part_env(g, part);
        let fogged = (env.prim >> 5) & 1 != 0;
        let groups = g.read_u8(part + 1) as u32;
        let env_tbl = g.read_u32(part + 0xc);
        let ct = g.read_u32(part + 0x14);
        if groups == 0 || env_tbl == 0 || ct == 0 {
            continue;
        }
        let mut mats = Vec::with_capacity(groups as usize);
        // AFAIL = RGB_ONLY (the part env is the same for every group): a
        // second draw of the part takes the pixels that fail.
        let mut fails = Vec::new();
        for gi in 0..groups {
            let genv = g.read_u32(env_tbl + gi * 4);
            if genv == 0 {
                break;
            }
            let Some((mut m, fail)) = material_passes(&env, g.read_u64(genv + 0x10), g.read_u64(genv + 0x20)) else { break };
            m.fog = fogged.then_some([fog[0], fog[1], fog[2]]);
            if let Some(mut f) = fail {
                f.fog = m.fog;
                fails.push(f);
            }
            mats.push(m);
        }
        if !fails.is_empty() && fails.len() != mats.len() {
            continue;
        }
        if mats.len() != groups as usize {
            let r = format!("stage state test {:#x} alpha {:#x} prim {:#x}", env.test, env.alpha, env.prim);
            stage_why(g, part, wb, &r);
            continue;
        }
        let Some(key) = mesh_key(g, ct, groups, wb) else { continue };
        let Some(range) = chain(g, part, ct, groups, wb) else {
            stage_why(g, part, wb, "stage chain");
            continue;
        };
        stage_why(g, part, wb, "STAGE NATIVE");
        meshes.push(MeshSource { key, group: ct, kind: MeshKind::Stage { groups, wb } });
        let lit = matches!(program, StageProgram::Lit | StageProgram::LitBackFace);
        let draw = StageDraw {
            part: PartKey { instance: model, part: p },
            mesh: key,
            program,
            camera,
            lights: if lit { StageLights { lc, lv } } else { StageLights::default() },
            alpha: g.read_u32(part + 0xe0) as u8,
            groups: mats,
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
            clip,
        };
        let fail = (!fails.is_empty()).then(|| StageDraw {
            part: PartKey { instance: model, part: p | 0x1_0000 },
            groups: std::mem::take(&mut fails),
            ..draw.clone()
        });
        if semi {
            let draws = std::iter::once(draw).chain(fail).collect();
            semis.push(Built { item: Item::Stage(StageSet { instance: model, draws }), claims: vec![range], meshes: Vec::new() });
            continue;
        }
        claims.push(range);
        draws.push(draw);
        draws.extend(fail);
    }
    claims.sort_by_key(|r| r.start);
    let mut items = semis;
    if !draws.is_empty() {
        items.insert(0, Built { item: Item::Stage(StageSet { instance: model, draws }), claims, meshes: Vec::new() });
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

/// `SOR_NATIVE_WHY` for stage parts (see `model::why_add`).
fn stage_why(g: &mut dyn Guest, part: u32, wb: u32, reason: &str) {
    if std::env::var_os("SOR_NATIVE_WHY").is_none() {
        return;
    }
    let groups = g.read_u8(part + 1) as u32;
    let ct = g.read_u32(part + 0x14);
    let verts: u64 = (0..groups)
        .map(|gi| {
            let t = group_table(g, ct, gi, wb);
            if t == 0 { 0 } else { g.read_u16(t) as u64 }
        })
        .sum();
    super::model::why_add(reason, verts);
}
