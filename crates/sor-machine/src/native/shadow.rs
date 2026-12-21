//! Shadows (`System::Shadows`): planar shadows (below) and blob shadows
//! ([`panel`]).
//!
//! Planar shadows: `classSHADOW::shadowplanner_draw` (0x3bfd60) draws every
//! planar shadow work (`SHADOW_MODEL_WORK::type` 2) of the frame into one
//! packet. On the PS2 it
//!
//! 1. fills a scratch buffer (FBP 0x78) from the frame's alpha tags through
//!    a CLUT: green bit `4 + k` is cleared where the tag is `0xf8 + k` (the
//!    ground that receives group `k`'s shadow);
//! 2. draws each caster model's shadow parts (`MOD_PARTS_TBL::flag` bit 1,
//!    drawn this frame) with the VU1 model[0] program and the scene camera
//!    times `Vu0_make_matrix_shadow(plane, -light_dir)`, writing 0 into
//!    green bit `k` only (`FBMSK`), or bits `k` and `4 + k` when the work's
//!    attr bit 1 is clear (falls on everything); attr bit 0 turns on the
//!    depth test, cut-out parts (`MOD_PARTS_TBL::attr` bit 1) the alpha test
//!    at 0x20;
//! 3. moves green into alpha with 16-bit copies, then multiplies the frame's
//!    colour by a CLUT of that byte: `(128 - alpha) / 128` where some `k` has
//!    both bits clear, 1 elsewhere.
//!
//! The native item carries the casters (meshes, joints, flattening matrix,
//! group) and the darkness; the backend builds the same mask at full
//! resolution and does the one multiply. The whole packet (from its first
//! tag to the end tag the function leaves the packet pointer after) is
//! claimed: its scratch passes and the casters' `call`s into the model
//! parts' chains go with it.

use std::ops::Range;

use sor_native::items::*;
use sor_sim::guest::Guest;

use super::model::{self, mat4, mesh_key, part_env, PART_STRIDE, SCENE_WC, SCENE_WS, WB_ID};
use super::{Built, MeshKind, MeshSource, Seen};

pub(super) const PLANNER_DRAW: u32 = 0x3bfd60;
/// Next free quadword of the packet buffer.
const PACKET_BUFFER_PTR: u32 = 0x4ecd3c;

// classSHADOW
const MODEL_NUM: u32 = 0x2000;
const WORK_SIZE: u32 = 0x40;
// SHADOW_MODEL_WORK
const W_TYPE: u32 = 0x0;
const W_MOD: u32 = 0x4;
const W_MOD2: u32 = 0x8;
const W_DIR: u32 = 0x10;
const W_POS: u32 = 0x20;
const W_ATTR: u32 = 0x30;
const W_ID: u32 = 0x32;
const W_ALPHA: u32 = 0x33;
// classMODEL
const MODEL_PARTS_HEAD: u32 = 0x78;
const MODEL_PARTS_WORK: u32 = 0x7c;
const MODEL_WNMAT: u32 = 0x164;
// MOD_PARTS_HEAD / MOD_PARTS_TBL
const HEAD_TBL: u32 = 0x10;
const TBL_SIZE: u32 = 0x50;
const TBL_FLAG: u32 = 0x18;
const TBL_ATTR: u32 = 0x1c;

/// Where the packet will start: the aligned packet pointer before the call.
pub(super) fn packet_start(g: &mut dyn Guest) -> u64 {
    ((g.read_u32(PACKET_BUFFER_PTR).wrapping_add(15)) & !15) as u64
}

/// `Vu0_make_matrix_shadow(m, plane, light_dir)` (0x132ec0): projects a
/// point onto `plane` (a, b, c, d) along `light_dir`. Columns first, as the
/// VU multiplies.
pub fn flatten_matrix(plane: [f32; 4], light_dir: [f32; 3]) -> Mat4 {
    let dot = plane[0] * light_dir[0] + plane[1] * light_dir[1] + plane[2] * light_dir[2];
    let k = 1.0 / dot;
    let l = [light_dir[0] * k, light_dir[1] * k, light_dir[2] * k];
    let mut m = [[0.0f32; 4]; 4];
    for (c, col) in m.iter_mut().enumerate() {
        for r in 0..3 {
            col[r] = if c == r { 1.0 } else { 0.0 } - l[r] * plane[c];
        }
    }
    m[3][3] = 1.0;
    m
}

/// `a * b` for column-first matrices (`sceVu0MulMatrix(out, a, b)`).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut o = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            o[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    o
}

fn vec4(g: &mut dyn Guest, at: u32) -> [f32; 4] {
    [0, 4, 8, 12].map(|o| f32::from_bits(g.read_u32(at + o)))
}

/// `classSHADOW::shadowplanner_draw(this)` at 0x3bfd60, after it ran.
/// `int` ends with [`packet_start`].
pub(super) fn planner(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    let this = *int.first()? as u32;
    let top = (*int.last()? as u32) & 0x0fff_ffff;
    let end = g.read_u32(PACKET_BUFFER_PTR) & 0x0fff_ffff;
    if top == 0 || end <= top || end - top > 0x10_0000 {
        return None;
    }
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let scene_wc = mat4(g, SCENE_WC);
    let scene_ws = mat4(g, SCENE_WS);
    let mut casters = Vec::new();
    let mut meshes = Vec::new();
    let mut claims: Vec<Range<u32>> = vec![top..end];
    let mut darkness = 64u8;
    let n = g.read_u32(this + MODEL_NUM).min(128);
    let detailed = sor_native::items::shadow_quality() >= 2;
    if std::env::var_os("SOR_SHADOW_DEBUG").is_some() {
        let types: Vec<u32> = (0..n).map(|i| g.read_u32(this + i * WORK_SIZE + W_TYPE)).collect();
        eprintln!("shadow planner: {n} works, types {types:?}");
    }
    for i in 0..n {
        let work = this + i * WORK_SIZE;
        if g.read_u32(work + W_TYPE) != 2 {
            continue;
        }
        darkness = g.read_u8(work + W_ALPHA);
        let m = g_model(g, work);
        let extra = attached(g, seen, m, detailed);
        work_casters(g, work, wb, &scene_wc, &scene_ws, detailed, None, None, &extra, &mut Out { casters: &mut casters, meshes: &mut meshes, claims: &mut claims });
    }
    let claims = merged(claims);
    Some(Built {
        item: Item::Shadows(PlanarShadows {
            casters,
            darkness,
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        }),
        claims,
        meshes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatten_puts_points_on_the_plane_along_the_light() {
        // Ground y = 0 (plane 0,1,0,0), light straight down and slanted.
        for dir in [[0.0, -1.0, 0.0], [0.5, -1.0, 0.25]] {
            let m = flatten_matrix([0.0, 1.0, 0.0, 0.0], dir);
            let p = [3.0f32, 5.0, -2.0, 1.0];
            let o: Vec<f32> = (0..4).map(|r| (0..4).map(|c| m[c][r] * p[c]).sum()).collect();
            assert!(o[1].abs() < 1e-5, "on the plane: {o:?}");
            // Moved along the light: o = p - t * dir.
            let t = (p[0] - o[0]) / dir[0].max(1e-9);
            if dir[0] != 0.0 {
                assert!((p[2] - t * dir[2] - o[2]).abs() < 1e-4);
            } else {
                assert_eq!((o[0], o[2]), (p[0], p[2]));
            }
            assert_eq!(o[3], 1.0);
        }
    }

    #[test]
    fn mul_is_column_first() {
        let t: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [5.0, 6.0, 7.0, 1.0]];
        let s: Mat4 = [[2.0, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 2.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        // Scale then translate.
        let m = mul(&t, &s);
        assert_eq!(m[0][0], 2.0);
        assert_eq!(m[3], [5.0, 6.0, 7.0, 1.0]);
    }
}

/// `classSHADOW::shadowpanel_draw(this)` (0x3c5dd0, a hand port in
/// sor-sim): blob shadows.
pub(super) const PANEL_DRAW: u32 = 0x3c5dd0;

/// Blob shadows: `shadowpanel_draw` builds one GIF packet on the EE (a
/// textured, Gouraud-alpha quad along each bone, flattened onto the ground
/// and projected by the scene camera) and queues it with `DRAW_ENTRY`. The
/// item is that packet's triangles as they are, so they land where the GS
/// would put them; the packet is claimed whole (first tag to the end tag).
pub(super) fn panel(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    let top = (*int.last()? as u32) & 0x0fff_ffff;
    let end = g.read_u32(PACKET_BUFFER_PTR) & 0x0fff_ffff;
    if top == 0 || end <= top + 0x20 || end - top > 0x10_0000 {
        return None;
    }
    if sor_native::items::shadow_quality() >= 2 {
        if let Some(b) = panel_as_planar(g, seen, *int.first()? as u32, top..end) {
            return Some(b);
        }
    }
    // The DMA tag (cnt) with the VIF DIRECT in its upper half; the end tag
    // is the last quadword.
    let tag = g.read_u32(top);
    if tag >> 28 != 1 || g.read_u32(top + 12) >> 24 != 0x50 {
        return None;
    }
    let gif = decode_gif(g, top + 16, end - 16)?;
    if gif.tris.is_empty() {
        return None;
    }
    // The state the port sets: alpha blend (Cs - Cd) * As + Cd, Z test
    // GEQUAL with the alpha test always failing into FB_ONLY (colour, no
    // depth), frame 0 with its alpha masked.
    let frame = gif.frame?;
    if gif.test != Some(0x51001) || frame & 0x3fff_ffff != 0x0008_0000 || frame >> 32 != 0xff00_0000 {
        return None;
    }
    let tex0 = gif.tex0?;
    let (tw, th) = (1u32 << ((tex0 >> 26) & 0xf), 1u32 << ((tex0 >> 30) & 0xf));
    let verts = gif
        .tris
        .iter()
        .map(|v| sor_native::fx::FxVertex {
            xy: [v.xy[0] as f32 / 16.0, v.xy[1] as f32 / 16.0],
            z: v.z as f32,
            q: v.q,
            st: if v.fst {
                [v.st[0], v.st[1]]
            } else {
                [v.st[0] / v.q * tw as f32, v.st[1] / v.q * th as f32]
            },
            rgba: v.rgba,
            fog: 255.0,
        })
        .collect();
    let material = Material {
        texture: Some(TexRef::Gs { tex0, texa: 0 }),
        filter: Filter::Linear,
        tfx: match (tex0 >> 35) & 3 {
            0 => TexFunc::Modulate,
            1 => TexFunc::Decal,
            2 => TexFunc::Highlight,
            _ => TexFunc::Highlight2,
        },
        tcc: (tex0 >> 34) & 1 != 0,
        blend: Blend::Alpha,
        depth_test: DepthTest::GreaterEqual,
        depth_write: false,
        alpha_ref: None,
        fog: None,
        repeat: false,
        alpha_fail: false,
    };
    let draw = sor_native::fx::FxDraw::Screen(sor_native::fx::ScreenDraw {
        camera: Camera { wc: mat4(g, SCENE_WC), ws: mat4(g, SCENE_WS), offset: [0.0; 2], fog_scale: 0.0 },
        material,
        gs_alpha: gif.alpha,
        color_only: true,
        alpha_rgb_only: None,
        depth_on_pass: None,
        verts,
    });
    Some(Built {
        item: Item::Fx(sor_native::fx::FxSet {
            instance: *int.first()? as u32,
            draws: vec![draw],
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        }),
        claims: vec![top..end],
        meshes: Vec::new(),
    })
}

#[derive(Debug, Clone, Copy, Default)]
struct GifVertex {
    xy: [u16; 2],
    z: u32,
    q: f32,
    /// S, T (times Q), or U, V in texels when `fst`.
    st: [f32; 2],
    fst: bool,
    rgba: [u8; 4],
}

/// Context 1 state as the triangles of a GIF stream were drawn, and the
/// triangles.
#[derive(Debug, Default)]
struct Gif {
    tex0: Option<u64>,
    alpha: Option<u64>,
    test: Option<u64>,
    frame: Option<u64>,
    tris: Vec<GifVertex>,
}

/// TEX0, ALPHA, TEST, FRAME.
type GsState = [Option<u64>; 4];

/// Decodes the GIF tags in `[at, end)`: A+D register writes and REGLIST
/// vertices, triangles, strips and fans only. `None` for anything else
/// (images, other primitives, context 2), so the packet stays on the GS.
fn decode_gif(g: &mut dyn Guest, mut at: u32, end: u32) -> Option<Gif> {
    let mut out = Gif::default();
    let mut now: GsState = [None; 4];
    let mut drawn: Option<GsState> = None;
    let mut prim = 0u64;
    let mut cur = GifVertex::default();
    let mut q = 1.0f32;
    let mut queue: Vec<GifVertex> = Vec::with_capacity(3);
    let mut fan_first: Option<GifVertex> = None;
    let mut guard = 0u32;
    let write = |out: &mut Gif, now: &mut GsState, drawn: &mut Option<GsState>, prim: &mut u64, reg: u64, data: u64, cur: &mut GifVertex, q: &mut f32, queue: &mut Vec<GifVertex>, fan_first: &mut Option<GifVertex>| -> Option<()> {
        match reg {
            0x00 => {
                *prim = data;
                queue.clear();
                *fan_first = None;
                if data & 0x200 != 0 || !matches!(data & 7, 3..=5) {
                    return None;
                }
            }
            0x01 => {
                cur.rgba = (data as u32).to_le_bytes();
                *q = f32::from_bits((data >> 32) as u32);
            }
            0x02 => cur.st = [f32::from_bits(data as u32), f32::from_bits((data >> 32) as u32)],
            0x03 => cur.st = [(data & 0x3fff) as f32 / 16.0, ((data >> 16) & 0x3fff) as f32 / 16.0],
            0x04 | 0x05 | 0x0c | 0x0d => {
                cur.xy = [data as u16, (data >> 16) as u16];
                cur.z = if matches!(reg, 0x04 | 0x0c) { (data >> 32) as u32 & 0xff_ffff } else { (data >> 32) as u32 };
                cur.q = *q;
                cur.fst = *prim & 0x100 != 0;
                let kick = matches!(reg, 0x04 | 0x05);
                // One state for every triangle, or the packet stays on the GS.
                if kick {
                    match drawn {
                        None => *drawn = Some(*now),
                        Some(d) if *d != *now => return None,
                        _ => {}
                    }
                }
                let v = *cur;
                match *prim & 7 {
                    5 => {
                        if fan_first.is_none() {
                            *fan_first = Some(v);
                        } else {
                            queue.push(v);
                            if queue.len() > 2 {
                                queue.remove(0);
                            }
                            if kick && queue.len() == 2 {
                                out.tris.extend([fan_first.unwrap(), queue[0], queue[1]]);
                            }
                        }
                    }
                    p => {
                        queue.push(v);
                        if queue.len() > 3 {
                            queue.remove(0);
                        }
                        if kick && queue.len() == 3 {
                            out.tris.extend_from_slice(queue);
                            if p == 3 {
                                queue.clear();
                            }
                        }
                    }
                }
            }
            0x06 => now[0] = Some(data),
            0x42 => now[1] = Some(data),
            0x47 => now[2] = Some(data),
            0x4c => now[3] = Some(data),
            // Context 2, and registers that would change what is drawn in
            // ways the item does not carry.
            0x07 | 0x0f | 0x43 | 0x48 | 0x4d | 0x4e | 0x50..=0x54 => return None,
            _ => {}
        }
        Some(())
    };
    while at < end {
        guard += 1;
        if guard > 0x1_0000 {
            return None;
        }
        let lo = g.read_u64(at);
        let regs = g.read_u64(at + 8);
        at += 16;
        let nloop = (lo & 0x7fff) as u32;
        let nreg = match (lo >> 60) as u32 {
            0 => 16,
            n => n,
        };
        if lo >> 46 & 1 != 0 {
            write(&mut out, &mut now, &mut drawn, &mut prim, 0, (lo >> 47) & 0x7ff, &mut cur, &mut q, &mut queue, &mut fan_first)?;
        }
        match (lo >> 58) & 3 {
            0 => {
                // Packed A+D only.
                if regs & 0xf != 0xe || nreg != 1 {
                    return None;
                }
                for _ in 0..nloop {
                    if at >= end {
                        return None;
                    }
                    let (d, hi) = (g.read_u64(at), g.read_u64(at + 8));
                    at += 16;
                    write(&mut out, &mut now, &mut drawn, &mut prim, hi & 0xff, d, &mut cur, &mut q, &mut queue, &mut fan_first)?;
                }
            }
            1 => {
                let n = nloop * nreg;
                for i in 0..n {
                    let r = (regs >> (4 * (i % nreg))) & 0xf;
                    let d = g.read_u64(at + i * 8);
                    if r == 0xe {
                        return None;
                    }
                    if r != 0xf {
                        write(&mut out, &mut now, &mut drawn, &mut prim, r, d, &mut cur, &mut q, &mut queue, &mut fan_first)?;
                    }
                }
                at += (n * 8 + 15) & !15;
            }
            _ => return None,
        }
    }
    let [tex0, alpha, test, frame] = drawn.unwrap_or([None; 4]);
    Some(Gif { tex0, alpha, test, frame, ..out })
}

/// Where [`work_casters`] puts what it finds.
struct Out<'a> {
    casters: &'a mut Vec<ShadowCaster>,
    meshes: &'a mut Vec<MeshSource>,
    claims: &'a mut Vec<Range<u32>>,
}

/// The casters of one shadow work (`SHADOW_MODEL_WORK` at `work`): its
/// model's shadow parts (or, `detailed`, the parts it shows), flattened
/// onto the work's plane along its light. `force`: (attr, plane lift) for
/// a panel work drawn as a planar one (Detailed shadows).
/// `SOR_SHADOW_UNSEEN=0`: unseen models' shadow chains stay on the GS
/// path (as before).
fn unseen_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("SOR_SHADOW_UNSEEN").is_some_and(|v| v == "0"))
}

fn work_casters(
    g: &mut dyn Guest,
    work: u32,
    wb: u32,
    scene_wc: &Mat4,
    scene_ws: &Mat4,
    detailed: bool,
    force: Option<(u16, f32)>,
    geo: Option<([f32; 4], [f32; 4])>,
    extra: &[u32],
    out: &mut Out<'_>,
) {
    let (casters, meshes, claims) = (&mut *out.casters, &mut *out.meshes, &mut *out.claims);

    let model = g.read_u32(work + W_MOD);
    let model2 = g.read_u32(work + W_MOD2);
    let darkness = g.read_u8(work + W_ALPHA);
    if model == 0 {
        return;
    }
    let attr = force.map_or_else(|| g.read_u16(work + W_ATTR), |f| f.0);
    let group = if force.is_some() { 0 } else { g.read_u8(work + W_ID) };
    if group > 3 {
        return;
    }
    let mut plane = geo.map_or_else(|| vec4(g, work + W_POS), |x| x.0);
    if let Some((_, lift)) = force {
        // Lift the plane a little toward its normal so the flattened model
        // lies just in front of the ground it falls on (the depth test).
        plane[3] -= lift;
    }
    let dir = geo.map_or_else(|| vec4(g, work + W_DIR), |x| x.1);
    let flatten = flatten_matrix(plane, [-dir[0], -dir[1], -dir[2]]);
    let camera = Camera {
        wc: mul(scene_wc, &flatten),
        ws: mul(scene_ws, &flatten),
        offset: [0.0; 2],
        fog_scale: 0.0,
    };
    // The joints the packet sends: the second model's when there is one.
    let jm = if model2 != 0 { model2 } else { model };
    let jhead = g.read_u32(jm + MODEL_PARTS_HEAD);
    let wnmat = g.read_u32(jm + MODEL_WNMAT);
    if jhead == 0 || wnmat == 0 {
        return;
    }
    let jnt = g.read_u16(jhead + 2) as u32;
    let joints: Vec<Mat4> = (0..jnt.min(64)).map(|j| mat4(g, wnmat + j * 64)).collect();
    // The model, then (detailed) the models attached to it this frame.
    for (mi, &model) in std::iter::once(&model).chain(extra.iter()).enumerate() {
    let head = g.read_u32(model + MODEL_PARTS_HEAD);
    let parts = g.read_u32(model + MODEL_PARTS_WORK);
    if head == 0 || parts == 0 {
        continue;
    }
    let num = g.read_u16(head) as u32;
    let parts_num = g.read_u16(model + 0x68) as u32;
    let tag_end = g.read_u32(model + 0x14c) & 0x0fff_ffff;
    if mi == 0 {
    if std::env::var_os("SOR_SHADOW_DEBUG").is_some() {
        eprintln!(
            "shadow work {work:#x}: model {model:#x} model2 {model2:#x} attr {attr:#x} id {group} alpha {darkness} parts {num} jnt {jnt} plane {plane:?} dir {dir:?}"
        );
        for k in 0..num.min(64) {
            let tbl = head + HEAD_TBL + k * TBL_SIZE;
            let part = parts + k * PART_STRIDE;
            eprintln!(
                "  part {k}: chain {:#x}/{:#x} tflag {:#x} tattr {:#x} pattr {:#x} vu {} groups {}",
                g.read_u32(part + 0x40),
                g.read_u32(part + 0x44),
                g.read_u8(tbl + TBL_FLAG),
                g.read_u32(tbl + TBL_ATTR),
                g.read_u32(part + 4),
                g.read_u8(part + 2),
                g.read_u8(part + 1)
            );
        }
    }
    }
    // A model the picture doesn't show (hidden, culled: `draw_entry`
    // builds no item for it) still casts: the pass calls its shadow
    // parts' chains too, which no model item claims.
    let unseen = g.read_u32(model) & (1 | 0x40_0000 | 0x100_0000) != 0 && !unseen_off();
    for k in 0..num.min(256) {
        let tbl = head + HEAD_TBL + k * TBL_SIZE;
        let part = parts + k * PART_STRIDE;
        let tflag = g.read_u8(tbl + TBL_FLAG);
        let pattr = g.read_u32(part + 4);
        let shadow_part = tflag & 2 != 0 && pattr & 0x300_0000 != 0;
        // Detailed shadows (PC option): the casters are the parts the
        // model shows this frame (`MOD_PARTS_TBL::flag` bit 0, not
        // hidden by its level of detail, not semi-transparent) instead
        // of the model file's simple shadow-only parts.
        let caster = if detailed {
            tflag & 1 != 0 && pattr & 0x800_0000 == 0 && pattr & 0x300_0000 != 0 && pattr & 1 == 0
        } else {
            shadow_part
        };
        if !shadow_part && !caster {
            continue;
        }
        // Shadow-only parts (not drawn this frame): the pass `call`s
        // their chains, which nothing else draws, so they are claimed
        // with it (and their textures reach the renderer).
        if shadow_part && (pattr & 0x800_0000 != 0 || unseen) {
            let start = g.read_u32(part + 0x40 + wb * 4) & 0x0fff_ffff;
            let stop = if k + 1 < parts_num {
                g.read_u32(part + PART_STRIDE + 0x40 + wb * 4) & 0x0fff_ffff
            } else {
                tag_end
            };
            if start != 0 && stop > start && stop - start < 0x10_0000 {
                claims.push(start..stop);
            }
        }
        if !caster {
            continue;
        }
        let nuki = g.read_u32(tbl + TBL_ATTR) & 2 != 0;
        let env = part_env(g, part);
        let env_tbl = g.read_u32(part + 0xc);
        let groups = g.read_u8(part + 1) as u32;
        let group_tbl = g.read_u32(part + 0x14);
        let me0 = g.read_u32(part + 0xe0);
        for gi in 0..groups {
            let gtbl = g.read_u32(group_tbl + gi * 8 + wb * 4);
            if gtbl == 0 || g.read_u16(gtbl) == 0 {
                continue;
            }
            let genv = if env_tbl != 0 { g.read_u32(env_tbl + gi * 4) } else { 0 };
            let tex0 = if genv != 0 { g.read_u64(genv + 0x10) } else { 0 };
            let tme = (env.prim >> 4) & 1 != 0;
            // Detailed casts solid: the shown parts' cut-out test (on the
            // texture, unlit here) threw whole parts away (the player's
            // tunic and limbs), leaving the shadow in pieces. The game's
            // own shadow-only parts keep its cut-out.
            let cut = nuki && !detailed;
            let material = Material {
                texture: (cut && tme && genv != 0).then_some(TexRef::Gs { tex0, texa: 0 }),
                filter: Filter::Nearest,
                tfx: match (tex0 >> 35) & 3 {
                    0 => TexFunc::Modulate,
                    1 => TexFunc::Decal,
                    2 => TexFunc::Highlight,
                    _ => TexFunc::Highlight2,
                },
                tcc: (tex0 >> 34) & 1 != 0,
                blend: Blend::Opaque,
                depth_test: if attr & 1 != 0 { DepthTest::GreaterEqual } else { DepthTest::Always },
                depth_write: false,
                alpha_ref: cut.then_some(0x20),
                fog: None,
                repeat: true,
                alpha_fail: false,
            };
            let mesh = mesh_key(g, gtbl);
            meshes.push(MeshSource { key: mesh, group: gtbl, kind: MeshKind::Model });
            casters.push(ShadowCaster {
                draw: ModelDraw {
                    // Its own history slot: not the part's normal draw.
                    part: PartKey { instance: model ^ 0x8000_0000, part: k << 8 | gi },
                    mesh,
                    program: ModelProgram::Base,
                    joints: joints.clone(),
                    camera,
                    lights: ModelLights::default(),
                    alpha: me0 as u8,
                    material,
                    target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
                },
                flatten,
                group,
                everywhere: attr & 2 == 0,
                scene: Some(Camera { wc: *scene_wc, ws: *scene_ws, offset: [0.0; 2], fog_scale: 0.0 }),
            });
        }
    }
    }
}

/// `SHADOW_MODEL_WORK::alpha` as `shadowpanel_draw` reads it (the quads'
/// darkness, 0..128).
const W_PANEL_ALPHA: u32 = 0x34;
/// How far the flattened model is lifted off the ground plane (world
/// units), so the depth test keeps it in front of the ground.
const PANEL_LIFT: f32 = 1.0;

/// Detailed shadows: the panel works (`SHADOW_MODEL_WORK::type` 1, a soft
/// quad along every bone, which reads as a blocky outline) drawn instead
/// as a planar shadow of the model's shown parts on the same plane along
/// the same light, falling on everything in front of the ground (depth
/// test). The panel packet is claimed and not drawn. `None` when no work
/// gives a caster (the quads are drawn as before).
fn panel_as_planar(g: &mut dyn Guest, seen: &Seen, this: u32, packet: Range<u32>) -> Option<Built> {
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let scene_wc = mat4(g, SCENE_WC);
    let scene_ws = mat4(g, SCENE_WS);
    let mut casters = Vec::new();
    let mut meshes = Vec::new();
    let mut unused = Vec::new();
    let mut darkness = 0u8;
    let n = g.read_u32(this + MODEL_NUM).min(128);
    if std::env::var_os("SOR_SHADOW_DEBUG").is_some() {
        let types: Vec<u32> = (0..n).map(|i| g.read_u32(this + i * WORK_SIZE + W_TYPE)).collect();
        eprintln!("shadow panel: {n} works, types {types:?}");
    }
    for i in 0..n {
        let work = this + i * WORK_SIZE;
        if g.read_u32(work + W_TYPE) != 1 || g.read_u32(work + W_MOD) == 0 {
            continue;
        }
        let before = casters.len();
        // attr bit 0: depth test; bit 1 clear: falls on everything.
        let m = g_model(g, work);
        // The shown parts of the model and its attached models; the
        // shadow-only parts when that gives nothing.
        let extra = attached(g, seen, m, true);
        work_casters(g, work, wb, &scene_wc, &scene_ws, true, Some((1, PANEL_LIFT)), None, &extra, &mut Out { casters: &mut casters, meshes: &mut meshes, claims: &mut unused });
        if casters.len() == before {
            work_casters(g, work, wb, &scene_wc, &scene_ws, false, Some((1, PANEL_LIFT)), None, &[], &mut Out { casters: &mut casters, meshes: &mut meshes, claims: &mut unused });
        }
        if casters.len() > before {
            darkness = darkness.max(g.read_u8(work + W_PANEL_ALPHA).min(128));
        }
    }
    if casters.is_empty() {
        return None;
    }
    Some(Built {
        item: Item::Shadows(PlanarShadows {
            casters,
            darkness: if darkness == 0 { 64 } else { darkness },
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        }),
        claims: vec![packet],
        meshes,
    })
}

/// `classSHADOW::shadowreflect_draw(this)` (0x3bf470): characters
/// mirrored in shiny floors (`SHADOW_MODEL_WORK::type` 6). Each work's
/// model is drawn again with the camera times a mirror across the floor
/// height (`work + 0x10`), through `packet_obj_draw`'s calls into the
/// parts' chains. Native: the same models as model items with the mirrored
/// camera ([`model::reflected`]). The pass's packet is claimed; the chains
/// it calls stay with the model items (`Seen::shadowed` is not filled
/// while this runs), or with this item when the picture doesn't show the
/// model. `SOR_NATIVE_REFLECT=0` leaves the pass and those parts on the GS
/// path.
pub(super) const REFLECT_DRAW: u32 = 0x3bf470;

pub(crate) fn reflect_native() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_NATIVE_REFLECT").is_none_or(|v| v != "0"))
}

pub(super) fn reflect(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    if !reflect_native() {
        return None;
    }
    let this = *int.first()? as u32;
    let top = (*int.last()? as u32) & 0x0fff_ffff;
    let end = g.read_u32(PACKET_BUFFER_PTR) & 0x0fff_ffff;
    if top == 0 || end <= top || end - top > 0x10_0000 {
        return None;
    }
    let scene_wc = mat4(g, SCENE_WC);
    let scene_ws = mat4(g, SCENE_WS);
    let mut draws = Vec::new();
    let mut meshes = Vec::new();
    let mut claims: Vec<Range<u32>> = vec![top..end];
    let n = g.read_u32(this + MODEL_NUM).min(128);
    for i in 0..n {
        let work = this + i * WORK_SIZE;
        if g.read_u32(work + W_TYPE) != 6 {
            continue;
        }
        let model = g.read_u32(work + W_MOD);
        if model == 0 {
            continue;
        }
        // y' = 2h - y.
        let h = f32::from_bits(g.read_u32(work + 0x10));
        let mut mirror: Mat4 = [[0.0; 4]; 4];
        for (k, col) in mirror.iter_mut().enumerate() {
            col[k] = 1.0;
        }
        mirror[1][1] = -1.0;
        mirror[3][1] = 2.0 * h;
        let camera = Camera { wc: mul(&scene_wc, &mirror), ws: mul(&scene_ws, &mirror), offset: [0.0; 2], fog_scale: 0.0 };
        let Some(b) = model::reflected(g, model, camera, seen) else { continue };
        if let Item::Models(set) = b.item {
            draws.extend(set.draws);
        }
        meshes.extend(b.meshes);
        // A model the picture doesn't show: no model item claims the
        // chains the pass calls.
        if g.read_u32(model) & (1 | 0x40_0000 | 0x100_0000) != 0 {
            claims.extend(b.claims);
        }
    }
    Some(Built { item: Item::Models(ModelSet { instance: this | 0x8000_0000, draws }), claims: merged(claims), meshes })
}

/// `classSHADOW::shadowmap_draw(this, work)` (0x3c1be0, a hand port in
/// sor-sim): the player's shadow in towns and fortresses
/// (`SHADOW_MODEL_WORK::type` 3, 4 for whole-model maps). The game draws
/// the model into a 128-texel map, blurs it with 16-bit buffer tricks and
/// projects it onto the level parts around. Those tricks only hold at PS2
/// resolution: upscaled, the map comes out in streaks and blocks.
pub(super) const SHADOWMAP_DRAW: u32 = 0x3c1be0;

/// `SHADOW_MODEL_WORK` for types 3/4: darkness (0..128) and light
/// direction.
const W_MAP_ALPHA: u32 = 0x12;
const W_MAP_DIR: u32 = 0x20;
/// The ground under a shadow-map work, below its lowest joint (the work
/// has no plane: the map falls on the level parts themselves). The ankle
/// joints sit ~10 units over the floor; the plane stays a little above it
/// so the depth test never hides the shadow under the floor.
const MAP_GROUND_BELOW_JOINT: f32 = 3.0;

/// Sharp/Detailed shadows (PC option): a shadow-map work drawn instead as
/// a full-resolution planar shadow of the model on the ground under it, along the
/// work's light, falling on everything in front of the ground (depth
/// test). The map packet (map, blur and receivers) is claimed and not
/// drawn. `None` with Original shadows, or when nothing casts.
pub(super) fn shadowmap(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    let quality = sor_native::items::shadow_quality();
    if quality == 0 {
        return None;
    }
    let work = *int.get(1)? as u32;
    let top = (*int.last()? as u32) & 0x0fff_ffff;
    let end = g.read_u32(PACKET_BUFFER_PTR) & 0x0fff_ffff;
    if top == 0 || end <= top || end - top > 0x10_0000 {
        return None;
    }
    let ty = g.read_u32(work + W_TYPE);
    let model = g.read_u32(work + W_MOD);
    if !(ty == 3 || ty == 4) || model == 0 {
        return None;
    }
    let mut d = vec4(g, work + W_MAP_DIR);
    // `SHADOW_MODEL_WORK::mode` 0: `dir` is the light's position (the map
    // looks from there at the model); otherwise the light's direction.
    if g.read_u8(work + 0x13) == 0 {
        let wm = g.read_u32(model + 0x90);
        if wm == 0 {
            return None;
        }
        let c = [0x30, 0x34, 0x38].map(|o| f32::from_bits(g.read_u32(wm + o)));
        d = [c[0] - d[0], c[1] - d[1], c[2] - d[2], 0.0];
    }
    // A light from below (some areas, e.g. 093, set one): flattening along
    // -dir puts every point at the same place on the plane, so take the
    // light as from above.
    if d[1] > 0.0 {
        d = [-d[0], -d[1], -d[2], 0.0];
    }
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if !len.is_finite() || len < 1e-6 || d[1] / len > -0.1 {
        // Not from above: nothing sensible to flatten onto the ground.
        return None;
    }
    let dir = [d[0] / len, d[1] / len, d[2] / len, 0.0];
    // Lowest joint (classMODEL::mpWmat, world matrices).
    let head = g.read_u32(model + MODEL_PARTS_HEAD);
    let wmat = g.read_u32(model + 0x90);
    if head == 0 || wmat == 0 {
        return None;
    }
    let jnt = (g.read_u16(head + 2) as u32).clamp(1, 64);
    let mut low = f32::MAX;
    for j in 0..jnt {
        let y = f32::from_bits(g.read_u32(wmat + j * 64 + 0x34));
        if y.is_finite() {
            low = low.min(y);
        }
    }
    if !low.is_finite() || low == f32::MAX {
        return None;
    }
    let plane = [0.0, 1.0, 0.0, -(low - MAP_GROUND_BELOW_JOINT)];
    let wb = g.read_u8(WB_ID) as u32 & 1;
    let scene_wc = mat4(g, SCENE_WC);
    let scene_ws = mat4(g, SCENE_WS);
    let mut casters = Vec::new();
    let mut meshes = Vec::new();
    // The map packet, the static packets it calls (`shadowmap_init`'s map
    // clear and blur, 0x4b1f90 / 0x566990) and the shadow-only parts'
    // chains.
    let mut claims: Vec<Range<u32>> = vec![top..end];
    // Sharp: the shadow-only parts, as the game's own type 3 casts.
    // Detailed (and type 4): the parts the model shows.
    let detailed = quality >= 2 || ty == 4;
    let extra = attached(g, seen, model, detailed);
    work_casters(
        g,
        work,
        wb,
        &scene_wc,
        &scene_ws,
        detailed,
        Some((1, PANEL_LIFT)),
        Some((plane, dir)),
        &extra,
        &mut Out { casters: &mut casters, meshes: &mut meshes, claims: &mut claims },
    );
    if map_statics_on() {
        let skip = chains_of(g, std::iter::once(model).chain(extra.iter().copied()), wb);
        claims.extend(static_calls(g, top..end, &skip));
    }
    if std::env::var_os("SOR_SHADOW_DEBUG").is_some() {
        eprintln!("shadow map: work {work:#x} type {ty} ground {} dir {dir:?} casters {}", low - MAP_GROUND_BELOW_JOINT, casters.len());
    }
    if casters.is_empty() {
        return None;
    }
    let a = g.read_u8(work + W_MAP_ALPHA).min(128);
    Some(Built {
        item: Item::Shadows(PlanarShadows {
            casters,
            darkness: if a == 0 { 64 } else { a },
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        }),
        claims: merged(claims),
        meshes,
    })
}

/// Sorted, overlaps joined: one item may reach a chain twice (two works
/// on one model), and its own claims must not overlap.
fn merged(mut v: Vec<Range<u32>>) -> Vec<Range<u32>> {
    v.sort_by_key(|r| r.start);
    let mut out: Vec<Range<u32>> = Vec::with_capacity(v.len());
    for r in v {
        match out.last_mut() {
            Some(l) if r.start < l.end => l.end = l.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// `SOR_SHADOW_MAP_STATICS=0`: the map clear/blur packets stay on the GS
/// path.
fn map_statics_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_SHADOW_MAP_STATICS").is_none_or(|v| v != "0"))
}

/// The part chains (this frame's buffer) of `models`, which other items
/// or the casters' claims own.
fn chains_of(g: &mut dyn Guest, models: impl Iterator<Item = u32>, wb: u32) -> Vec<Range<u32>> {
    let mut out = Vec::new();
    for model in models {
        let parts = g.read_u32(model + MODEL_PARTS_WORK);
        let n = g.read_u16(model + 0x68) as u32;
        if parts == 0 {
            continue;
        }
        let tag_end = g.read_u32(model + 0x14c) & 0x0fff_ffff;
        for k in 0..n.min(256) {
            let start = g.read_u32(parts + k * PART_STRIDE + 0x40 + wb * 4) & 0x0fff_ffff;
            let stop = if k + 1 < n { g.read_u32(parts + (k + 1) * PART_STRIDE + 0x40 + wb * 4) & 0x0fff_ffff } else { tag_end };
            if start != 0 && stop > start && stop - start < 0x10_0000 {
                out.push(start..stop);
            }
        }
    }
    out
}

/// The DMA `call` targets in `packet` outside it and outside `skip` (the
/// models' chains), each as the run of tags up to its `ret`.
fn static_calls(g: &mut dyn Guest, packet: Range<u32>, skip: &[Range<u32>]) -> Vec<Range<u32>> {
    let mut out: Vec<Range<u32>> = Vec::new();
    let mut q = packet.start;
    while q < packet.end {
        let tag = g.read_u64(q);
        q += 16;
        if (tag >> 28) & 7 != 5 {
            continue;
        }
        let at = (tag >> 32) as u32 & 0x0fff_fff0;
        if at == 0 || packet.contains(&at) || skip.iter().any(|r| r.contains(&at)) || out.iter().any(|r| r.contains(&at)) {
            continue;
        }
        // cnt/ref tags up to the ret.
        let mut t = at;
        for _ in 0..1024 {
            let tg = g.read_u64(t);
            let qwc = (tg & 0xffff) as u32;
            match (tg >> 28) & 7 {
                1 => t += 16 + qwc * 16,
                3 | 4 => t += 16,
                6 => {
                    out.push(at..t + 16 + qwc * 16);
                    break;
                }
                _ => break,
            }
        }
    }
    out
}

fn g_model(g: &mut dyn Guest, work: u32) -> u32 {
    g.read_u32(work + W_MOD)
}

/// Detailed shadows: the models attached to `model` (`classMODEL::attr`
/// 0x2000, `mpOya_model` +0x120 == model) drawn this frame or the last,
/// not hidden. Empty when not detailed.
fn attached(g: &mut dyn Guest, seen: &Seen, model: u32, detailed: bool) -> Vec<u32> {
    if !detailed || model == 0 {
        return Vec::new();
    }
    let mut out: Vec<u32> = seen
        .models
        .iter()
        .filter(|&(&m, &f)| m != model && f + 1 >= seen.frame)
        .map(|(&m, _)| m)
        .filter(|&m| {
            let attr = g.read_u32(m);
            attr & 0x2000 != 0 && attr & (1 | 0x40_0000 | 0x100_0000) == 0 && g.read_u32(m + 0x120) == model
        })
        .collect();
    out.sort_unstable();
    out.truncate(16);
    out
}
