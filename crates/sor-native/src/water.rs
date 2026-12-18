//! Water surfaces (plan phase 6, `System::Water`): one item per surface
//! path, in the game's own terms (the height grid, its slopes and colours,
//! the surface parameters), and its expansion to screen-space triangles.
//!
//! The hook (`sor-machine` `native/water.rs`) reads `classWATER_SURFACE`
//! after `draw` ran; nothing here reads packets. [`triangles`] does what the
//! VU1 water program (0x40c4d0, `docs/vu1/special.md` section 2) does with
//! the batches `make_draw_tag` builds, in ordinary `f32`: one triangle
//! strip per path through every row pair and column, a triangle dropped
//! when one of its corners leaves the guard band or when it closes on
//! column 0 (the row-to-row wrap). It runs on the render thread after the
//! view changes are applied to the camera, like `crate::fx`.
//!
//! Types 1, 2 and 4 sample a copy of the frame (refraction) or a planar
//! reflection the game draws into a buffer of its own just before; the
//! renderer binds that buffer. Types 3, 5 and 6 sample ordinary textures.
//! Type 7 (a debug wireframe) is left to the GS path.

use serde::{Deserialize, Serialize};

use crate::fx::FxVertex;
use crate::items::{Camera, Mat4, TargetKey};

/// One grid point, as `make_draw_tag`'s batches hand it to the VU.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct WaterVertex {
    /// Grid column and row (`WATER_VERTEX` x, z).
    pub grid: [u16; 2],
    /// 1 on column 0: no triangle closes on this vertex.
    pub edge: u16,
    /// Height (`mpHeight_buf`), before the clamp.
    pub h: f32,
    /// Slopes (`mpDiff_x_buf`, `mpDiff_z_buf`).
    pub d: [f32; 2],
    /// The path's colour (`mpColor[path]`), 0..255 each.
    pub rgba: [u8; 4],
}

/// One path of one surface: a grid drawn with one VU1 call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterDraw {
    /// `WATER_PARAM::type`, 1..=6.
    pub kind: u8,
    pub camera: Camera,
    /// `vertex_mat` (VU 964): grid to world. Columns as the VU reads them.
    pub vertex_mat: Mat4,
    /// VU 968 `(1/512, 1/512, min_height, distortion * ds)`.
    pub tex_scale: [f32; 4],
    /// VU 969 `(-1791.5/512, -1935.5/512, max_height, light_power * ls)`.
    pub tex_offset: [f32; 4],
    /// `WATER_PARAM` +0x0c: the alpha slope of types 2, 4 and 6.
    pub kz: f32,
    /// `WATER_PARAM::tex_matrix` (types 5 and 6).
    pub tex_mat: Mat4,
    /// `WATER_PARAM::alpha`: the GS `ALPHA` register (`PRIM` has ABE on).
    pub gs_alpha: u64,
    /// Grid size: columns per row, rows.
    pub width: u32,
    pub rows: u32,
    /// `width * rows` points, row by row.
    pub verts: Vec<WaterVertex>,
}

/// The item: one surface path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterSet {
    /// The `classWATER_SURFACE` (for traces).
    pub instance: u32,
    pub path: u8,
    pub draw: WaterDraw,
    pub target: TargetKey,
}

type V4 = [f32; 4];

const W_FIRST: [usize; 4] = [3, 0, 1, 2];
const X_FIRST: [usize; 4] = [0, 1, 2, 3];

/// `ACC = m[o0]*s[o0]; ACC += m[o1]*s[o1] ...` as the VU chains it.
fn chain(m: &Mat4, s: V4, order: [usize; 4]) -> V4 {
    let mut acc = [0.0f32; 4];
    for l in 0..4 {
        acc[l] = m[order[0]][l] * s[order[0]];
    }
    for &c in &order[1..] {
        for l in 0..4 {
            acc[l] = m[c][l].mul_add(s[c], acc[l]);
        }
    }
    acc
}

fn compose(w: &Mat4, mv: &Mat4) -> Mat4 {
    mv.map(|col| chain(w, col, X_FIRST))
}

/// `CLIPw.xyz`: any flag set means outside the guard band.
fn outside(k: V4) -> bool {
    let w = k[3].abs();
    k[..3].iter().any(|&x| x > w || x < -w)
}

/// `FTOI4` then back: positions in 1/16 pixel steps.
fn fix4(x: f32) -> f32 {
    (x * 16.0).trunc() / 16.0
}

impl WaterDraw {
    /// Whether the path samples a buffer the game drew this frame (the
    /// frame copy of types 1 and 2, the reflection of type 4) rather than
    /// a texture.
    pub fn samples_frame(&self) -> bool {
        matches!(self.kind, 1 | 2 | 4)
    }

    /// The `(ds, ls)` scaling `draw` applied, for tests.
    pub fn scaling(kind: u8) -> (f32, f32) {
        match kind {
            3 | 5 | 6 => (0.02, 1.0),
            4 => (1024.0, 0.01),
            _ => (1024.0, 4.0),
        }
    }

    /// Grid point `(x, y)`.
    fn at(&self, x: u32, y: u32) -> Option<&WaterVertex> {
        self.verts.get((y * self.width + x) as usize)
    }

    /// The points in the order the program sees them: per row pair, per
    /// chunk of up to 20 columns, rows `y` and `y + 1` interleaved.
    pub fn strip_order(&self) -> impl Iterator<Item = &WaterVertex> + '_ {
        let (w, h) = (self.width, self.rows);
        (0..h.saturating_sub(1)).flat_map(move |y| {
            (0..w).flat_map(move |x| [self.at(x, y), self.at(x, y + 1)]).flatten()
        })
    }

    /// The same triangles as [`Self::triangles`] (the same ones dropped),
    /// as positions in the space `vertex_mat` takes the grid to (the space
    /// `camera.ws` projects), three per triangle: the surface for the ray
    /// tracer's prepass (reflections on water).
    pub fn surface_triangles(&self, out: &mut Vec<[f32; 3]>) {
        let d = compose(&self.camera.wc, &self.vertex_mat);
        let (scale, offset) = (self.tex_scale, self.tex_offset);
        let mut win = [[0.0f32; 3]; 3];
        let mut out_of = [false; 3];
        for (k, v) in self.strip_order().enumerate() {
            let h = v.h.max(scale[2]).min(offset[2]);
            let g = [v.grid[0] as f32, h, v.grid[1] as f32, 1.0];
            let w = chain(&self.vertex_mat, g, W_FIRST);
            let q = if w[3].abs() > 1e-12 { 1.0 / w[3] } else { 1.0 };
            win = [win[1], win[2], [w[0] * q, w[1] * q, w[2] * q]];
            out_of = [out_of[1], out_of[2], outside(chain(&d, g, W_FIRST))];
            if k < 2 || v.edge != 0 || out_of.iter().any(|&o| o) {
                continue;
            }
            out.extend_from_slice(&win);
        }
    }

    /// Screen-space triangles, three vertices each. `tex_size` is the
    /// sampled texture's size in texels (`TW`, `TH`): S and T come out in
    /// texels, as the fx pipeline takes them.
    pub fn triangles(&self, tex_size: [f32; 2], out: &mut Vec<FxVertex>) {
        let c = compose(&self.camera.ws, &self.vertex_mat);
        let d = compose(&self.camera.wc, &self.vertex_mat);
        let (scale, offset) = (self.tex_scale, self.tex_offset);
        let (ds, ls, kz) = (scale[3], offset[3], self.kz);
        let kind = self.kind;
        let mut win = [FxVertex::default(); 3];
        let mut out_of = [false; 3];
        for (k, v) in self.strip_order().enumerate() {
            let gx = v.grid[0] as f32;
            let gz = v.grid[1] as f32;
            let h = v.h.max(scale[2]).min(offset[2]);
            let g = [gx, h, gz, 1.0];
            let s = chain(&c, g, W_FIRST);
            let kc = chain(&d, g, W_FIRST);
            let q = 1.0 / s[3];
            let dd = v.d;
            let col = v.rgba.map(|x| x as f32);
            let lit = |a: f32| {
                let l = [dd[0] * ls, dd[1] * ls];
                [(col[0] + l[0]) + l[1], (col[1] + l[0]) + l[1], (col[2] + l[0]) + l[1], a]
            };
            let rgba = match kind {
                3 => v.rgba,
                _ => {
                    let kd = [dd[0] * kz, dd[1] * kz];
                    let a = match kind {
                        2 | 6 => (1.0 - kd[0]) + kd[1],
                        4 => (col[3] + kd[0]) + kd[1],
                        _ => col[3],
                    };
                    let (lo, hi) = match kind {
                        1 => (0.0, 128.0),
                        5 => (1.0, 255.0),
                        _ => (0.0, 255.0),
                    };
                    lit(a).map(|x| x.max(lo).min(hi).trunc() as u8)
                }
            };
            // S T in normalized units, then Q.
            let (st, sq) = match kind {
                1 | 2 | 4 => {
                    let p = [s[0] + dd[0] * ds, s[1] + dd[1] * ds];
                    ([offset[0] + p[0] * q * scale[0], offset[1] + p[1] * q * scale[1]], 1.0)
                }
                3 => ([dd[0] * ds + 0.5, dd[1] * ds + 0.5], 1.0),
                _ => {
                    let hh = if kind == 6 { v.h } else { h };
                    let u = chain(&self.tex_mat, [gx, hh, gz, 1.0], W_FIRST);
                    // STQ = (U + Ds*d, 1) * Q: the GS divides S, T by Q.
                    ([u[0] + dd[0] * ds, u[1] + dd[1] * ds], q)
                }
            };
            let vert = FxVertex {
                xy: [fix4(s[0] * q), fix4(s[1] * q)],
                z: (s[2] * q).trunc().clamp(0.0, 16_777_215.0),
                q: sq,
                st: [st[0] * tex_size[0], st[1] * tex_size[1]],
                rgba,
                fog: -1.0,
            };
            win = [win[1], win[2], vert];
            out_of = [out_of[1], out_of[2], outside(kc)];
            if k < 2 || v.edge != 0 || out_of.iter().any(|&o| o) {
                continue;
            }
            out.extend_from_slice(&win);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

    fn grid(kind: u8, w: u32, rows: u32) -> WaterDraw {
        // Screen: x*10 + 2048, z*10 + 2048, depth 100.
        let ws: Mat4 = [[10.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0], [0.0, 10.0, 0.0, 0.0], [2048.0, 2048.0, 100.0, 1.0]];
        let wc: Mat4 = [[0.01, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0], [0.0, 0.01, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let mut verts = Vec::new();
        for y in 0..rows {
            for x in 0..w {
                verts.push(WaterVertex {
                    grid: [x as u16, y as u16],
                    edge: (x == 0) as u16,
                    h: 0.0,
                    d: [0.0, 0.0],
                    rgba: [100, 100, 100, 64],
                });
            }
        }
        WaterDraw {
            kind,
            camera: Camera { wc, ws, offset: [0.0; 2], fog_scale: 0.0 },
            vertex_mat: ID,
            tex_scale: [1.0 / 512.0, 1.0 / 512.0, -10.0, 0.0],
            tex_offset: [-1791.5 / 512.0, -1935.5 / 512.0, 10.0, 0.0],
            kz: 0.0,
            tex_mat: ID,
            gs_alpha: 0,
            width: w,
            rows,
            verts,
        }
    }

    #[test]
    fn surface_triangles_match_the_drawn_ones() {
        let mut d = grid(1, 8, 3);
        d.verts[9].h = 3.0;
        let (mut v, mut w) = (Vec::new(), Vec::new());
        d.triangles([512.0, 512.0], &mut v);
        d.surface_triangles(&mut w);
        assert_eq!(v.len(), w.len());
        // Identity vertex_mat: grid x, clamped height, grid z.
        assert!(w.iter().any(|p| *p == [1.0, 3.0, 1.0]));
        assert!(w.iter().all(|p| p[1] == 0.0 || p[1] == 3.0));
    }

    #[test]
    fn a_grid_gives_two_triangles_per_cell_and_no_wrap() {
        let d = grid(1, 8, 3);
        let mut v = Vec::new();
        d.triangles([512.0, 512.0], &mut v);
        // 7 cells per row, 2 row pairs, 2 triangles each.
        assert_eq!(v.len(), 7 * 2 * 2 * 3);
        // No triangle spans more than one cell.
        for t in v.chunks(3) {
            let xs: Vec<f32> = t.iter().map(|p| p.xy[0]).collect();
            let span = xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
            assert!(span <= 10.0, "{t:?}");
        }
    }

    #[test]
    fn frame_copy_st_is_the_screen_position() {
        let d = grid(1, 4, 2);
        let mut v = Vec::new();
        d.triangles([512.0, 512.0], &mut v);
        for p in &v {
            assert!((p.st[0] - (p.xy[0] - 1791.5)).abs() < 1e-3, "{p:?}");
            assert!((p.st[1] - (p.xy[1] - 1935.5)).abs() < 1e-3, "{p:?}");
            // Type 1 clamps colour to 128.
            assert_eq!(p.rgba, [100, 100, 100, 64]);
        }
    }

    #[test]
    fn type_2_replaces_alpha_and_type_4_adds_the_slope() {
        let mut d = grid(2, 4, 2);
        d.kz = 10.0;
        for v in d.verts.iter_mut() {
            v.d = [1.0, 3.0];
        }
        let mut v = Vec::new();
        d.triangles([512.0, 512.0], &mut v);
        assert_eq!(v[0].rgba[3], 21); // (1 - 10) + 30
        d.kind = 4;
        v.clear();
        d.triangles([256.0, 256.0], &mut v);
        assert_eq!(v[0].rgba[3], 64 + 10 + 30);
    }

    #[test]
    fn points_outside_the_guard_band_drop_their_triangles() {
        let mut d = grid(3, 4, 2);
        // Column 3 far outside (x = 300 world, clip x = 3 > w).
        d.verts[3].grid[0] = 300;
        d.verts[7].grid[0] = 300;
        let mut v = Vec::new();
        d.triangles([64.0, 64.0], &mut v);
        // Cells 0-1 and 1-2 stay (4 triangles); the 2 closing on column 3
        // go, and so does the one after it only if it exists (none).
        assert_eq!(v.len(), 4 * 3);
        // Type 3: centred UVs, raw colour.
        assert_eq!(v[0].st, [32.0, 32.0]);
        assert_eq!(v[0].rgba, [100, 100, 100, 64]);
    }
}
