//! Water surfaces (`System::Water`): one [`WaterSet`] per path of each
//! `classWATER_SURFACE::draw` call (0x304740), read from the surface after
//! the call ran.
//!
//! Everything comes from the structures `draw` and `make_draw_tag` read,
//! never from the packets (offsets from `sor_types::classWATER_SURFACE`):
//!
//! - the grid (`mWidth` x `mHeight` points): `mpVertex` (column, row,
//!   edge), the current buffer's heights and slopes (`mpHeight_buf[wb]`,
//!   `mpDiff_x_buf[wb]`, `mpDiff_z_buf[wb]`, rows of `mSize_x` floats with
//!   a border of one row and four columns), the path's colours
//!   (`mpColor[path]`);
//! - the VU parameters `draw` uploads: `vertex_mat` from the define's
//!   bounds, `tex_scale` / `tex_offset` with the per-type scaling, the
//!   path's `WATER_PARAM` (type, alpha slope, texture matrix, `ALPHA`);
//! - the camera from the scene matrices the program reads (VU 0x3f0 and
//!   0x3f4), as for models and levels.
//!
//! Each path's item claims that path's mesh chain (`mpTag_draw[wb][path]`,
//! built once by `make_draw_tag`, walked to its `ret` tag): only the
//! water's own triangles leave the GS path. The frame copy and the
//! mirrored stage that types 1, 2 and 4 draw first stay on the GS path,
//! and the native item samples what they drew. Type 7 (wireframe) is not
//! taken.

use std::cell::RefCell;
use std::ops::Range;

use sor_native::items::*;
use sor_native::water::{WaterDraw, WaterSet, WaterVertex};
use sor_sim::guest::Guest;

use super::model::{mat4, SCENE_WC, SCENE_WS, WB_ID};
use super::{Built, Seen};

thread_local! {
    /// Items one call made beyond the first (one per path), collected by
    /// `Capture::end_built`.
    static MORE: RefCell<Vec<Built>> = const { RefCell::new(Vec::new()) };
}

/// Items a surface draw made beyond the one it returned.
pub(super) fn take_more() -> Vec<Built> {
    MORE.with(|m| std::mem::take(&mut *m.borrow_mut()))
}

// `classWATER_SURFACE` members.
const ACTIVE: u32 = 0x2;
const PATH_NUM: u32 = 0x3;
const MIN_X: u32 = 0x4;
const MIN_Z: u32 = 0x8;
const MAX_X: u32 = 0xc;
const MAX_Z: u32 = 0x10;
const HEIGHT: u32 = 0x14;
const MIN_HEIGHT: u32 = 0x1c;
const MAX_HEIGHT: u32 = 0x20;
const PARAM: u32 = 0x30;
const PARAM_SIZE: u32 = 0x80;
const WIDTH: u32 = 0x234;
const ROWS: u32 = 0x238;
const SIZE_X: u32 = 0x23c;
const HEIGHT_BUF: u32 = 0x24c;
const DIFF_X_BUF: u32 = 0x254;
const DIFF_Z_BUF: u32 = 0x25c;
const VERTEX: u32 = 0x264;
const COLOR: u32 = 0x268;
/// `draw` returns at once when this is 0.
const TAG_CHECK: u32 = 0x27c;
const TAG_DRAW: u32 = 0x288;

// `WATER_PARAM` members.
const P_DISTORTION: u32 = 0x4;
const P_LIGHT: u32 = 0x8;
const P_KZ: u32 = 0xc;
const P_ALPHA: u32 = 0x10;
const P_MATRIX: u32 = 0x40;

/// Grids larger than this are not taken (a corrupt surface).
const MAX_POINTS: u32 = 1 << 16;

fn f(g: &mut dyn Guest, at: u32) -> f32 {
    f32::from_bits(g.read_u32(at))
}

/// The DMA chain at `at` up to and including its `ret` (or `end`) tag, as
/// a byte range. `None` if it does not end within `limit` bytes or uses a
/// tag a mesh chain does not have.
pub(super) fn chain_extent(g: &mut dyn Guest, at: u32, limit: u32) -> Option<Range<u32>> {
    let mut p = at;
    while p.wrapping_sub(at) < limit {
        let tag = g.read_u32(p);
        let qwc = tag & 0xffff;
        match (tag >> 28) & 7 {
            // cnt: data follows the tag.
            1 => p = p.wrapping_add(16 + qwc * 16),
            // ref / refs: data elsewhere.
            3 | 4 => p = p.wrapping_add(16),
            // ret / end: data follows, then the chain is over.
            6 | 7 => return Some(at..p.wrapping_add(16 + qwc * 16)),
            _ => return None,
        }
    }
    None
}

/// `classWATER_SURFACE::draw(this)` (0x304740), after it ran.
pub(super) fn surface_draw(g: &mut dyn Guest, int: &[u64], _seen: &Seen) -> Option<Built> {
    let this = *int.first()? as u32;
    if g.read_u8(this + ACTIVE) == 0 || g.read_u32(this + TAG_CHECK) == 0 || g.read_u32(this + HEIGHT_BUF) == 0 {
        return None;
    }
    let wb = u32::from(g.read_u8(WB_ID) & 1);
    let (w, rows, stride) = (g.read_u32(this + WIDTH), g.read_u32(this + ROWS), g.read_u32(this + SIZE_X));
    if w < 2 || rows < 2 || w.saturating_mul(rows) > MAX_POINTS {
        return None;
    }
    let paths = (g.read_u8(this + PATH_NUM) as i8).clamp(0, 4) as u32;
    let camera = Camera { wc: mat4(g, SCENE_WC), ws: mat4(g, SCENE_WS), offset: [0.0; 2], fog_scale: 0.0 };
    let (min_x, min_z) = (f(g, this + MIN_X), f(g, this + MIN_Z));
    let cell_x = (f(g, this + MAX_X) - min_x) / (w - 1) as f32;
    let cell_z = (f(g, this + MAX_Z) - min_z) / (rows - 1) as f32;
    let vertex_mat: Mat4 = [
        [cell_x, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, cell_z, 0.0],
        [min_x, f(g, this + HEIGHT), min_z, 1.0],
    ];
    let (min_h, max_h) = (f(g, this + MIN_HEIGHT), f(g, this + MAX_HEIGHT));
    let (heights, dx, dz) = (
        g.read_u32(this + HEIGHT_BUF + wb * 4),
        g.read_u32(this + DIFF_X_BUF + wb * 4),
        g.read_u32(this + DIFF_Z_BUF + wb * 4),
    );
    let vertex = g.read_u32(this + VERTEX);
    // Height, slopes and grid position are the same for every path.
    let mut base = Vec::with_capacity((w * rows) as usize);
    for y in 0..rows {
        for x in 0..w {
            let i = x + y * w;
            let b = ((x + (y + 1) * stride) + 4) * 4;
            let vx = vertex + i * 8;
            base.push(WaterVertex {
                grid: [g.read_u16(vx), g.read_u16(vx + 4)],
                edge: g.read_u16(vx + 6),
                h: f(g, heights + b),
                d: [f(g, dx + b), f(g, dz + b)],
                rgba: [0; 4],
            });
        }
    }
    let mut built = Vec::new();
    for path in 0..paths {
        let param = this + PARAM + path * PARAM_SIZE;
        let kind = g.read_u8(param);
        if kind == 0 {
            continue;
        }
        // The program takes the low 16 bits of the word; anything but
        // 1..=7 runs the type 1 code, which is also `draw`'s default.
        let kind = match g.read_u32(param) & 0xffff {
            k @ 1..=7 => k as u8,
            _ => 1,
        };
        if kind == 7 {
            continue;
        }
        // SOR_NATIVE_WATER_PATHS=0,2: only those paths native (the rest
        // stay on the GS path), to check one layer at a time.
        if let Some(v) = std::env::var_os("SOR_NATIVE_WATER_PATHS") {
            if !v.to_string_lossy().split(',').any(|p| p.trim().parse() == Ok(path)) {
                continue;
            }
        }
        let chain = g.read_u32(this + TAG_DRAW + wb * 16 + path * 4);
        let Some(claim) = chain_extent(g, chain, 1 << 22) else {
            continue;
        };
        let colors = g.read_u32(this + COLOR + path * 4);
        let mut verts = base.clone();
        for (i, v) in verts.iter_mut().enumerate() {
            v.rgba = g.read_u32(colors + i as u32 * 4).to_le_bytes();
        }
        let (ds, ls) = WaterDraw::scaling(kind);
        if std::env::var_os("SOR_WATER_DEBUG").is_some() {
            let v0 = verts[0];
            let vl = verts[verts.len() - 1];
            eprintln!(
                "water {this:#x} path {path} kind {kind} grid {w}x{rows} x {min_x}..{} z {min_z}..{} y {} h[{min_h},{max_h}] v0 {v0:?} vl {vl:?} cam ws3 {:?} alpha {:#x}",
                f(g, this + MAX_X), f(g, this + MAX_Z), f(g, this + HEIGHT), camera.ws[3], g.read_u64(param + P_ALPHA)
            );
        }
        let draw = WaterDraw {
            kind,
            camera,
            vertex_mat,
            tex_scale: [1.0 / 512.0, 1.0 / 512.0, min_h, f(g, param + P_DISTORTION) * ds],
            tex_offset: [-1791.5 / 512.0, -1935.5 / 512.0, max_h, f(g, param + P_LIGHT) * ls],
            kz: f(g, param + P_KZ),
            tex_mat: mat4(g, param + P_MATRIX),
            gs_alpha: g.read_u64(param + P_ALPHA),
            width: w,
            rows,
            verts,
        };
        built.push(Built {
            item: Item::Water(WaterSet {
                instance: this,
                path: path as u8,
                draw,
                target: TargetKey { fbp: 0, fbw: 10, psm: 0, zbuf: None },
            }),
            claims: vec![claim],
            meshes: Vec::new(),
        });
    }
    let mut it = built.into_iter();
    let first = it.next();
    MORE.with(|m| m.borrow_mut().extend(it));
    first
}
