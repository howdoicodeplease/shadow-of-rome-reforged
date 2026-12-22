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
//! 0x40) are taken, and moving parts (attr 0x8000) with the matrices of
//! their own `MD_MOVE_SCR_PARTS_TRANS` packet (`SOR_NATIVE_STAGE_MOVING=0`
//! leaves them on the GS path). Semi parts (attr 1) and whole-model
//! constant colour (stage[21]) stay on the GS path; only the chains of the parts taken are claimed. Models also
//! drawn by the water reflection go native with it when water is native
//! (`mirror_entry`, the mirrored camera and program stage[11]/[12]);
//! `SOR_NATIVE_MIRROR=0` leaves both passes of those on the GS path. A clipped part's per-frame scissor packet
//! (`make_scis_parts_trans`: VU constants, the part's chain called again
//! through the clipping program) is claimed with the part (`note_scis`):
//! it left 18 VU1 program calls a frame running for nothing in the street
//! (Dec 22; `SOR_NATIVE_STAGE_SCIS=0` leaves it to run as before).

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

/// Moving stage parts (attr 0x8000) go native unless `SOR_NATIVE_STAGE_MOVING=0`.
fn native_stage_moving() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_STAGE_MOVING").map_or(true, |v| v != "0"))
}

/// A moving part's own matrices, as `classSCR::entry` 0x223e30 sent them:
/// its `MD_EX_MOVE_SCR` (ex parts work id 3, list at part work +0x20)
/// holds `mWs` (+0x10) and `mWc` (+0x50), copied into the part's
/// `MD_MOVE_SCR_PARTS_TRANS` packet (VU 0x3f0 Wc, 0x3f4 Ws) in front of
/// its chain. `None` when entry did not link the part this frame (no ex
/// work, or neither a unit matrix nor a `SCR_PARTS_MOVE` row for it).
fn moving_matrices(g: &mut dyn Guest, model: u32, part: u32, p: u32) -> Option<([[f32; 4]; 4], [[f32; 4]; 4])> {
    let mut q = g.read_u32(part + 0x20);
    let mut n = 0;
    while q != 0 && g.read_u32(q) != 3 {
        q = g.read_u32(q + 4);
        n += 1;
        if n > 64 {
            return None;
        }
    }
    if q == 0 {
        return None;
    }
    // MOD_HEAD +0x10: parts table, 0x50 a row; MOD_PARTS_TBL +0x18 mUnit.
    let tbl = g.read_u32(model + 0x78) + 0x10 + p * 0x50;
    let unit = g.read_u8(tbl + 0x18) as u32;
    if unit & g.read_u32(model + 0x1c0) == 0 {
        // classMODEL_SCR::mpParts_move (+0x1d0), mParts_move_num (+0x1d4):
        // SCR_PARTS_MOVE rows of 0x50, part number at +0x40.
        let (rows, num) = (g.read_u32(model + 0x1d0), g.read_u32(model + 0x1d4));
        if rows == 0 || !(0..num.min(4096)).any(|i| g.read_u32(rows + i * 0x50 + 0x40) == p) {
            return None;
        }
    }
    Some((mat4(g, q + 0x50), mat4(g, q + 0x10)))
}

/// A solid part the game left out of the picture this frame, for areas lit
/// by real lights: what is out of view still blocks and bounces light (see
/// [`STAGE_UNSEEN`]). Not the parts the level itself has switched off
/// (`classMODEL_SCR::mParts_disp_off`, +0xf0): those are not there.
fn unseen_part(g: &mut dyn Guest, model: u32, p: u32, wb: u32, fog: [u8; 4], camera: Camera) -> Option<(StageDraw, MeshSource)> {
    if g.read_u32(model + 0xf0 + (p >> 5) * 4) >> (p & 31) & 1 != 0 {
        return None;
    }
    let part = g.read_u32(model + 0x7c) + p * PART_STRIDE;
    let program = match g.read_u8(part + 2) {
        0 | 4 => StageProgram::Prelit,
        1 | 5 => StageProgram::PrelitBackFace,
        2 | 6 => StageProgram::Lit,
        3 | 7 => StageProgram::LitBackFace,
        _ => return None,
    };
    let groups = g.read_u8(part + 1) as u32;
    let ct = g.read_u32(part + 0x14);
    let (mats, _) = materials(g, part, wb, fog).ok()?;
    let key = mesh_key(g, ct, groups, wb)?;
    let draw = StageDraw {
        part: PartKey { instance: model, part: p | STAGE_UNSEEN },
        mesh: key,
        program,
        camera,
        lights: StageLights::default(),
        alpha: 0,
        groups: mats,
        target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        clip: false,
    };
    Some((draw, MeshSource { key, group: ct, kind: MeshKind::Stage { groups, wb } }))
}

/// Semi-transparent stage parts go native unless `SOR_NATIVE_STAGE_SEMI=0`.
fn native_stage_semi() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_STAGE_SEMI").map_or(true, |v| v != "0"))
}

thread_local! {
    /// The parts `entry` took per model (frame, part numbers): their chains
    /// are claimed, so the water reflection must draw them too.
    static TAKEN: std::cell::RefCell<std::collections::HashMap<u32, (u64, Vec<u32>)>> = Default::default();
    static DUMPED: std::cell::RefCell<std::collections::HashSet<u32>> = Default::default();
    /// `make_scis_parts_trans(this, pBuf, pParts, wb)` calls seen inside
    /// the running `classSCR::entry`: (part, packet).
    static SCIS: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Size of `MD_SCIS_PARTS_TRANS` (its last tag, `Head`, is at 0xa0).
const SCIS_SIZE: u32 = 0xb0;

/// `classMODEL_BASE::make_scis_parts_trans` (0x2207f0).
pub(super) const MAKE_SCIS: u32 = 0x2207f0;

fn native_stage_scis() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_STAGE_SCIS").map_or(true, |v| v != "0"))
}

/// A clipped part's scissor packet built inside `classSCR::entry`.
pub(super) fn note_scis(int: &[u64]) {
    if let (Some(&buf), Some(&part)) = (int.get(1), int.get(2)) {
        if std::env::var_os("SOR_SCIS_LOG").is_some() {
            eprintln!("scis: part {part:#x} buf {buf:#x}");
        }
        SCIS.with(|s| s.borrow_mut().push((part as u32, buf as u32)));
    }
}

/// `classSCR::entry(this, no)` at 0x223e30, after it ran.
pub(super) fn entry(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    let scis = SCIS.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if std::env::var_os("SOR_SCIS_LOG").is_some() {
        eprintln!("scis: stage entry {:#x} with {} noted", int.first().copied().unwrap_or(0), scis.len());
    }
    let this = *int.first()? as u32;
    if (seen.mirrored.contains(&this) && !(mirror_native() && seen.water_native)) || g.read_u32(SYSTEM_FLAG) & 0x8000_0000 != 0 {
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
    let mut taken: Vec<u32> = Vec::new();
    let mut unseen: Vec<StageDraw> = Vec::new();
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
        // Moving parts (attr 0x8000): own matrices, each linked into the
        // ordering table on its own; opaque ones, outside water reflections.
        let moving = pa & 0x8000 != 0 && pa & 1 == 0 && native_stage_moving() && !seen.mirrored.contains(&this);
        let moved = if moving {
            match moving_matrices(g, model, part, p) {
                Some(m) => Some(m),
                None => continue,
            }
        } else {
            None
        };
        if pa & (0x800_0000 | 0x8000 | 0x1) & !(semi as u32) & !(if moving { 0x8000 } else { 0 }) != 0 || seen.shadowed.contains(&(model, p)) {
            if pa & 0x800_0000 == 0 && !seen.shadowed.contains(&(model, p)) {
                stage_why(g, part, wb, &format!("stage attr {:#x} vu {vu}", pa & 0x8001));
            }
            if pa & (0x800_0000 | 0x8001) == 0x800_0000 && sor_native::rt::relight::active() {
                if let Some((draw, mesh)) = unseen_part(g, model, p, wb, fog, camera) {
                    meshes.push(mesh);
                    unseen.push(draw);
                }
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
        let groups = g.read_u8(part + 1) as u32;
        let ct = g.read_u32(part + 0x14);
        let (mats, mut fails) = match materials(g, part, wb, fog) {
            Ok(m) => m,
            Err(Some(r)) => {
                stage_why(g, part, wb, &r);
                continue;
            }
            Err(None) => continue,
        };
        let Some(key) = mesh_key(g, ct, groups, wb) else { continue };
        let Some(range) = chain(g, part, ct, groups, wb) else {
            stage_why(g, part, wb, "stage chain");
            continue;
        };
        stage_why(g, part, wb, "STAGE NATIVE");
        // Its scissor packet goes with it (see the module notes).
        if std::env::var_os("SOR_SCIS_LOG").is_some() && !scis.is_empty() {
            eprintln!("scis: entry part {part:#x} vu {vu} of {:x?}", scis.iter().map(|x| x.0).collect::<Vec<_>>());
        }
        let scis_range = scis.iter().find(|&&(p, _)| p == part).filter(|_| native_stage_scis()).map(|&(_, b)| b..b + SCIS_SIZE);
        meshes.push(MeshSource { key, group: ct, kind: MeshKind::Stage { groups, wb } });
        let lit = matches!(program, StageProgram::Lit | StageProgram::LitBackFace);
        let draw = StageDraw {
            part: PartKey { instance: model, part: p },
            mesh: key,
            program,
            camera: match moved {
                Some((wc, ws)) => Camera { wc, ws, ..camera },
                None => camera,
            },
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
        if moved.is_some() {
            // Its own item: marked where the GS draws it, and its camera
            // kept by `late_camera` (instance bit 30).
            let draws = std::iter::once(draw).chain(fail).collect();
            semis.push(Built { item: Item::Stage(StageSet { instance: model | 0x4000_0000, draws }), claims: std::iter::once(range).chain(scis_range).collect(), meshes: Vec::new() });
            continue;
        }
        taken.push(p);
        if semi {
            let draws = std::iter::once(draw).chain(fail).collect();
            semis.push(Built { item: Item::Stage(StageSet { instance: model, draws }), claims: std::iter::once(range).chain(scis_range).collect(), meshes: Vec::new() });
            continue;
        }
        claims.push(range);
        claims.extend(scis_range);
        draws.push(draw);
        draws.extend(fail);
    }
    claims.sort_by_key(|r| r.start);
    TAKEN.with(|t| {
        let mut t = t.borrow_mut();
        t.retain(|_, (f, _)| *f + 2 >= seen.frame);
        t.insert(model, (seen.frame, taken));
    });
    let mut items = semis;
    if !draws.is_empty() {
        draws.append(&mut unseen);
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

/// A part's materials, one per group, and the AFAIL second pass's (empty
/// or one per group). `Err(Some(why))` / `Err(None)`: not taken.
fn materials(g: &mut dyn Guest, part: u32, wb: u32, fog: [u8; 4]) -> Result<(Vec<Material>, Vec<Material>), Option<String>> {
    let _ = wb;
    let env = part_env(g, part);
    let fogged = (env.prim >> 5) & 1 != 0;
    let groups = g.read_u8(part + 1) as u32;
    let env_tbl = g.read_u32(part + 0xc);
    let ct = g.read_u32(part + 0x14);
    if groups == 0 || env_tbl == 0 || ct == 0 {
        return Err(None);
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
        return Err(None);
    }
    if mats.len() != groups as usize {
        return Err(Some(format!("stage state test {:#x} alpha {:#x} prim {:#x}", env.test, env.alpha, env.prim)));
    }
    Ok((mats, fails))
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

thread_local! {
    /// `classSCR::entry(this, pOt)` calls seen (`Capture::observe`) since
    /// the last [`take_mirrors`]: they run inside the water surface's draw,
    /// whose builder is the one capturing then.
    static MIRRORS: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes a water reflection stage call (`this`, `pOt`).
pub(super) fn note_mirror(int: &[u64]) {
    if let (Some(&this), Some(&ot)) = (int.first(), int.get(1)) {
        MIRRORS.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() >= 16 {
                m.clear();
            }
            m.push((this as u32, ot as u32));
        });
    }
}

/// The reflection stages drawn since the last call, as items (built after
/// the water surface's draw, see [`mirror_entry`]).
pub(super) fn take_mirrors(g: &mut dyn Guest, seen: &Seen) -> Vec<Built> {
    let calls = MIRRORS.with(|m| std::mem::take(&mut *m.borrow_mut()));
    let mut out = Vec::new();
    for (this, ot) in calls {
        let Some(b) = mirror_entry(g, &[this as u64, ot as u64], seen) else { continue };
        // The buffer's clear goes with it (both or neither on the GS).
        if mirror_clear_native() {
            out.extend(mirror_clear(g, ot));
        }
        out.push(b);
    }
    out
}

/// `SOR_NATIVE_MIRROR_CLEAR=0`: the reflection buffer's clear sprites stay
/// on the GS path.
fn mirror_clear_native() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_MIRROR_CLEAR").map_or(true, |v| v != "0"))
}

/// The reflection buffer's clear in `classWATER_SURFACE::scr0_stencil_tag`
/// (0x305940), a little before `pOt`: one `cnt` DMA chunk whose VIF code
/// sends A+D lists (`DIRECT`) that set FRAME_1 to the CT16S buffer,
/// ZBUF_1, TEST_1 (Z always), XYOFFSET_1, then per strip SCISSOR_1 and a
/// flat black sprite at depth 0 over the whole window (eight 32-pixel
/// strips, 112 lines), and leave SCISSOR_1 / TEST_1 for the reflection.
/// Made one native clear of the strips' union, with every register write
/// kept for what is drawn after it.
fn mirror_clear(g: &mut dyn Guest, ot: u32) -> Option<Built> {
    // The chunk: the nearest `cnt` tag before pOt that is all clears.
    for k in 2..160u32 {
        let at = ot.wrapping_sub(k * 16);
        let lo = g.read_u64(at);
        if (lo >> 28) & 7 != 1 || lo >> 32 != 0 || at + 16 + (lo & 0xffff) as u32 * 16 > ot {
            continue;
        }
        if let Some(b) = clear_chunk(g, at) {
            return Some(b);
        }
    }
    None
}

fn clear_chunk(g: &mut dyn Guest, at: u32) -> Option<Built> {
    let c = super::frame::ad_chunk(g, at)?;
    let s0 = *c.sprites.first()?;
    let z = (s0.xyz[1] >> 32) as u32;
    for s in &c.sprites {
        // Flat, untextured, no blend / fog / AA, one colour and depth, Z
        // test ALWAYS (or off), alpha test off, into the same buffers.
        let flat = s.prim & 0x2f0 == 0 && s.rgbaq as u32 == s0.rgbaq as u32;
        let same = s.frame == s0.frame && s.zbuf == s0.zbuf && (s.xyz[0] >> 32) as u32 == z && (s.xyz[1] >> 32) as u32 == z;
        let test = s.test & 1 == 0 && (s.test >> 16 & 1 == 0 || s.test >> 17 & 3 == 1);
        if !(flat && same && test) {
            return None;
        }
    }
    let rect = super::frame::strips_union(c.sprites.iter().filter_map(|s| s.rect()))?;
    let item = Item::Frame(FrameOp {
        kind: FrameOpKind::Clear { rgba: (s0.rgbaq as u32).to_le_bytes(), z },
        rect,
        fbmsk: (s0.frame >> 32) as u32,
        regs_before: c.regs_before as u32,
        regs: c.regs,
        inner: true,
    });
    if std::env::var_os("SOR_MIRROR_TRACE").is_some() {
        eprintln!("mirror clear {:#x}..{:#x}: {item:?}", c.range.start, c.range.end);
    }
    Some(Built { item, claims: vec![c.range], meshes: Vec::new() })
}

/// The water reflection's stage goes native with the stage (unless
/// `SOR_NATIVE_MIRROR=0`: then models drawn by the reflection stay on the
/// GS path, both passes).
pub(super) fn mirror_native() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_MIRROR").map_or(true, |v| v != "0"))
}

/// VU1 unpack addresses of the clip and screen matrices (`UNPACK V4-32`
/// codes with the address in the low bits).
const UNPACK_WC: u32 = 0x6c04_03f0;
const UNPACK_WS: u32 = 0x6c04_03f4;

/// The water reflection's stage: `classSCR::entry(this, pOt)` (0x223ac0),
/// called by `classWATER_SURFACE::scr0_stencil_tag` (0x305940) with the
/// GS set to the 256-wide CT16S reflection buffer (page 0x78, Z16S at
/// 0x80) and its own clip / screen matrices (the scene mirrored about the
/// water plane, half size) sent to VU 0x3f0 / 0x3f4 just before `pOt`.
///
/// Each part gets a 64-byte block (`MD_SCR_PARTS_TRANS`: env `ref`, micro
/// tag for program 11 / 12, `call` into the part's own chain, `end`) and
/// the model a first-trans block (fog env, lights), all linked into `pOt`.
/// The parts' chains are the ones `entry(no)` claimed: the item draws the
/// parts that one took (see [`TAKEN`]) and claims those blocks, so its mark
/// lands in the reflection pass.
fn mirror_entry(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    if !mirror_native() || !seen.water_native {
        return None;
    }
    let (this, ot) = (*int.first()? as u32, *int.get(1)? as u32 & 0x0fff_ffff);
    if g.read_u32(SYSTEM_FLAG) & 0x8000_0000 != 0 || ot == 0 {
        return None;
    }
    let model = g.read_u32(this);
    if model == 0 {
        return None;
    }
    let taken = TAKEN.with(|t| t.borrow().get(&model).filter(|(f, _)| *f + 1 >= seen.frame).map(|(_, p)| p.clone()));
    if std::env::var_os("SOR_MIRROR_TRACE").is_some() {
        eprintln!("mirror f{}: this {this:#x} model {model:#x} ot {ot:#x} taken {:?}", seen.frame, taken.as_ref().map(|t| t.len()));
    }
    let taken = taken?;
    if taken.is_empty() {
        return None;
    }
    // The matrices: the nearest `ref` + UNPACK to 0x3f0 / 0x3f4 before pOt.
    let (mut wc, mut ws) = (None, None);
    for k in 1..32u32 {
        let q = ot.wrapping_sub(k * 16);
        let (lo, hi) = (g.read_u64(q), g.read_u64(q + 8));
        let addr = (lo >> 32) as u32 & 0x0fff_ffff;
        if (lo >> 28) & 7 != 3 || lo & 0xffff != 4 {
            continue;
        }
        match (hi >> 32) as u32 {
            UNPACK_WC if wc.is_none() => wc = Some(addr),
            UNPACK_WS if ws.is_none() => ws = Some(addr),
            _ => {}
        }
        if wc.is_some() && ws.is_some() {
            break;
        }
    }
    let (wc, ws) = (wc?, ws?);
    let fog_scale = f32::from_bits(g.read_u32(FOG_SCALE));
    let camera = Camera { wc: mat4(g, wc), ws: mat4(g, ws), offset: [0.0; 2], fog_scale };
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let parts = g.read_u32(model + 0x7c);
    let fenv = g.read_u32(model + 0x180 + wb * 4);
    let fog = (g.read_u64(fenv + 0x10) as u32).to_le_bytes();

    // The blocks linked into pOt: first-trans first (linked last), then
    // the parts' blocks, back to pOt's own next entry.
    let mut claims: Vec<Range<u32>> = Vec::new();
    let mut by_call: std::collections::HashMap<u32, u32> = Default::default();
    let mut at = ot;
    let mut first = true;
    for _ in 0..4096 {
        let tag = g.read_u64(at);
        if (tag >> 28) & 7 != 2 {
            return None;
        }
        let next = (tag >> 32) as u32 & 0x0fff_ffff;
        if next == ot + 0x10 {
            break;
        }
        let size = if first { 0xb0 } else { 0x40 };
        if first {
            claims.push(next..next + size);
        } else {
            let call = g.read_u64(next + 0x20);
            by_call.insert((call >> 32) as u32 & 0x0fff_ffff, next);
        }
        first = false;
        at = next + size - 0x10;
    }
    let mut draws = Vec::new();
    // Linked at the head: the GS sees the last part first.
    for &p in taken.iter() {
        let part = parts + p * PART_STRIDE;
        // The block's `call` is a copy of the part's own call tag.
        let call_at = g.read_u32(part + 0x68 + wb * 4) & 0x0fff_ffff;
        let call = (g.read_u64(call_at) >> 32) as u32 & 0x0fff_ffff;
        let Some(&block) = by_call.get(&call) else { continue };
        let vu = g.read_u8(part + 2);
        // stage[11] and [12] are one program (VU1 0x40c3f0).
        let program = match vu {
            11 | 12 => StageProgram::PrelitMirror,
            _ => {
                stage_why(g, part, wb, &format!("mirror vu {vu}"));
                return None;
            }
        };
        let groups = g.read_u8(part + 1) as u32;
        let ct = g.read_u32(part + 0x14);
        let Ok((mats, mut fails)) = materials(g, part, wb, fog) else { return None };
        let Some(key) = mesh_key(g, ct, groups, wb) else { return None };
        claims.push(block..block + 0x40);
        let draw = StageDraw {
            part: PartKey { instance: model, part: p | 0x2_0000 },
            mesh: key,
            program,
            camera,
            lights: StageLights::default(),
            alpha: g.read_u32(part + 0xe0) as u8,
            groups: mats,
            target: TargetKey { fbp: 0x78, fbw: 4, psm: 0x0a, zbuf: Some((0x80, 0x3a)) },
            clip: true,
        };
        let fail = (!fails.is_empty()).then(|| StageDraw {
            part: PartKey { instance: model, part: p | 0x3_0000 },
            groups: std::mem::take(&mut fails),
            ..draw.clone()
        });
        draws.push(draw);
        draws.extend(fail);
    }
    if std::env::var_os("SOR_MIRROR_TRACE").is_some() {
        eprintln!("mirror f{}: model {model:#x} taken {} blocks {} draws {} claims {:x?} wc {wc:#x} ws {ws:#x}", seen.frame, taken.len(), by_call.len(), draws.len(), claims);
    }
    if draws.is_empty() {
        return None;
    }
    // `taken` runs from the last part to the first, as the chains link.
    claims.sort_by_key(|r| r.start);
    Some(Built { item: Item::Stage(StageSet { instance: model | 0x8000_0000, draws }), claims, meshes: Vec::new() })
}
