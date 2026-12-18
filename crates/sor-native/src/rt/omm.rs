//! Opacity micromaps baked from texture alpha, for cut-out models (hair,
//! crowd cards, banners, grates).
//!
//! Without them every ray that meets a cut-out triangle stops as a
//! candidate and the shader samples the texture to accept or skip it
//! (`trace` in rt_trace.wgsl). A micromap splits each triangle into
//! 4^[`LEVEL`] micro-triangles and marks each one opaque, transparent or
//! unknown from the texels it covers; the GPU then commits or skips the
//! known ones itself and only unknown ones reach the shader. The marks are
//! conservative (a micro-triangle is only "known" when every texel the
//! bilinear sample can read agrees), so the picture is the same as
//! without them. Vulkan only (`VK_EXT_opacity_micromap`); F1 "Opacity
//! micromaps", `SOR_RT_OMM`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// Subdivision level: 64 micro-triangles per triangle (16 bytes).
pub const LEVEL: u32 = 3;

/// 4-state values.
const TRANSPARENT: u8 = 0;
const OPAQUE: u8 = 1;
const UNKNOWN: u8 = 3;

static OMM: AtomicBool = AtomicBool::new(true);

/// Turns opacity micromaps on or off (cut-out models only; the picture
/// does not change).
pub fn set_opacity_micromaps(on: bool) {
    OMM.store(on, Ordering::Relaxed);
}

/// The setting, with `SOR_RT_OMM=0|1` overriding it.
pub fn opacity_micromaps_on() -> bool {
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    ENV.get_or_init(|| match std::env::var("SOR_RT_OMM").as_deref() {
        Ok("0") | Ok("off") => Some(false),
        Ok("1") | Ok("on") => Some(true),
        _ => None,
    })
    .unwrap_or_else(|| OMM.load(Ordering::Relaxed))
}

fn even_bits(mut x: u32) -> u32 {
    x &= 0x5555_5555;
    x = (x | (x >> 1)) & 0x3333_3333;
    x = (x | (x >> 2)) & 0x0f0f_0f0f;
    x = (x | (x >> 4)) & 0x00ff_00ff;
    (x | (x >> 8)) & 0x0000_ffff
}

fn prefix_eor(mut x: u32) -> u32 {
    x ^= x >> 1;
    x ^= x >> 2;
    x ^= x >> 4;
    x ^= x >> 8;
    x
}

/// The corners of micro-triangle `index` at `level`, as barycentrics
/// (weight of vertex 1, weight of vertex 2), in the order the micromap
/// formats use (the hierarchical "bird" curve).
pub fn micro_triangle(index: u32, level: u32) -> [[f32; 2]; 3] {
    if level == 0 {
        return [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    }
    let b0 = even_bits(index);
    let b1 = even_bits(index >> 1);
    let fx = prefix_eor(b0);
    let fy = prefix_eor(b0 & !b1);
    let t = fy ^ b1;
    let mask = (1u32 << level) - 1;
    let mut iu = ((fx & !t) | (b0 & !t) | (!b0 & !fx & t)) & mask;
    let mut iv = (fy ^ b0) & mask;
    let iw = ((!fx & !t) | (b0 & !t) | (!b0 & fx & t)) & mask;
    let upright = ((iu & 1) ^ (iv & 1) ^ (iw & 1)) != 0;
    if !upright {
        iu += 1;
        iv += 1;
    }
    let s = 1.0 / (1u32 << level) as f32;
    let (u, v) = (iu as f32 * s, iv as f32 * s);
    let d = if upright { s } else { -s };
    [[u, v], [u + d, v], [u, v + d]]
}

/// A baked micromap: see [`super::gpu::MicromapData`].
#[derive(Debug, Clone, PartialEq)]
pub struct Baked {
    pub level: u32,
    pub data: Vec<u8>,
    pub triangles: Vec<u32>,
    pub index: Vec<i32>,
}

impl Baked {
    pub fn as_data(&self) -> super::gpu::MicromapData<'_> {
        super::gpu::MicromapData {
            level: self.level,
            data: &self.data,
            triangles: &self.triangles,
            index: &self.index,
        }
    }
}

/// Alpha of an RGBA texture (`size` x `size`, repeat addressing, as the
/// tracer's albedo layer is sampled).
struct Alpha<'a> {
    size: usize,
    rgba: &'a [u8],
    lo: u8,
    hi: u8,
}

impl Alpha<'_> {
    /// Lowest and highest alpha any bilinear sample inside the UV
    /// triangle can read.
    fn range(&self, uv: [[f32; 2]; 3]) -> (u8, u8) {
        let s = self.size as f32;
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for p in uv {
            for k in 0..2 {
                // Texel space with texel centres at integers.
                let x = p[k] * s - 0.5;
                lo[k] = lo[k].min(x);
                hi[k] = hi[k].max(x);
            }
        }
        if !(lo[0].is_finite() && lo[1].is_finite() && hi[0].is_finite() && hi[1].is_finite()) {
            return (self.lo, self.hi);
        }
        let (x0, x1) = (lo[0].floor() as i64, hi[0].floor() as i64 + 1);
        let (y0, y1) = (lo[1].floor() as i64, hi[1].floor() as i64 + 1);
        if x1 - x0 >= self.size as i64 || y1 - y0 >= self.size as i64 {
            return (self.lo, self.hi);
        }
        let n = self.size as i64;
        let (mut a, mut b) = (255u8, 0u8);
        for y in y0..=y1 {
            let row = y.rem_euclid(n) as usize * self.size;
            for x in x0..=x1 {
                let t = self.rgba[(row + x.rem_euclid(n) as usize) * 4 + 3];
                a = a.min(t);
                b = b.max(t);
            }
        }
        (a, b)
    }
}

/// Bakes the micromap of a cut-out mesh: `layer` is the tracer's albedo
/// layer (`size` x `size` RGBA8, alpha 255 = 1), `uvs` per vertex, three
/// indices per triangle. Texels pass the shader's test at alpha >= 0.5.
/// `None` when no triangle has a known part (nothing to gain).
pub fn bake(layer: &[u8], size: usize, uvs: &[[f32; 2]], indices: &[u32], swap_uv: bool) -> Option<Baked> {
    if size == 0 || layer.len() < size * size * 4 || indices.len() < 3 {
        return None;
    }
    let lo = layer.chunks_exact(4).map(|p| p[3]).min().unwrap_or(0);
    let hi = layer.chunks_exact(4).map(|p| p[3]).max().unwrap_or(255);
    let alpha = Alpha { size, rgba: layer, lo, hi };
    let micro: Vec<[[f32; 2]; 3]> = (0..1u32 << (2 * LEVEL)).map(|i| micro_triangle(i, LEVEL)).collect();
    let bytes = (micro.len() * 2).div_ceil(8);
    let mut out = Baked { level: LEVEL, data: Vec::new(), triangles: Vec::new(), index: Vec::with_capacity(indices.len() / 3) };
    let mut seen: HashMap<Vec<u8>, i32> = HashMap::new();
    let mut any_known = false;
    let mut states = vec![0u8; micro.len()];
    for tri in indices.chunks_exact(3) {
        let uv = |i: u32| uvs.get(i as usize).copied().unwrap_or([f32::NAN; 2]);
        let (t0, t1, t2) = (uv(tri[0]), uv(tri[1]), uv(tri[2]));
        for (m, st) in micro.iter().zip(states.iter_mut()) {
            let corner = |b: [f32; 2]| {
                let (b1, b2) = if swap_uv { (b[1], b[0]) } else { (b[0], b[1]) };
                let b0 = 1.0 - b1 - b2;
                [t0[0] * b0 + t1[0] * b1 + t2[0] * b2, t0[1] * b0 + t1[1] * b1 + t2[1] * b2]
            };
            let (a, b) = alpha.range([corner(m[0]), corner(m[1]), corner(m[2])]);
            // 0.5 sits between bytes 127 and 128; keep a byte of margin for
            // the filter's rounding.
            *st = if a >= 129 {
                OPAQUE
            } else if b <= 126 {
                TRANSPARENT
            } else {
                UNKNOWN
            };
        }
        let idx = if states.iter().all(|&s| s == OPAQUE) {
            -2
        } else if states.iter().all(|&s| s == TRANSPARENT) {
            -1
        } else if states.iter().all(|&s| s == UNKNOWN) {
            -4
        } else {
            let mut packed = vec![0u8; bytes];
            for (i, &s) in states.iter().enumerate() {
                packed[i / 4] |= s << ((i % 4) * 2);
            }
            *seen.entry(packed).or_insert_with_key(|p| {
                out.triangles.push(out.data.len() as u32);
                out.data.extend_from_slice(p);
                out.triangles.len() as i32 - 1
            })
        };
        any_known |= idx != -4;
        out.index.push(idx);
    }
    any_known.then_some(out)
}

/// [`bake`] for a texture as the scene receives it (resampled to the
/// tracer's albedo layer first, like [`super::RtScene::set_material`]).
pub fn bake_texture(albedo: &super::AlbedoImage, verts: &[super::RtVertex], indices: &[u32], swap_uv: bool) -> Option<Baked> {
    let layer = super::scene::to_layer(albedo);
    let uvs: Vec<[f32; 2]> = verts.iter().map(|v| v.uv).collect();
    bake(&layer, super::ALBEDO_SIZE as usize, &uvs, indices, swap_uv)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(t: [[f32; 2]; 3]) -> f32 {
        ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() * 0.5
    }

    #[test]
    fn micro_triangles_tile_the_triangle_once() {
        for level in 0..=4 {
            let n = 1u32 << (2 * level);
            let tris: Vec<_> = (0..n).map(|i| micro_triangle(i, level)).collect();
            let total: f32 = tris.iter().map(|&t| area(t)).sum();
            assert!((total - 0.5).abs() < 1e-5, "level {level}: area {total}");
            // Every corner inside the base triangle; centroids all distinct.
            let mut cents = Vec::new();
            for t in &tris {
                for p in t {
                    assert!(p[0] >= -1e-6 && p[1] >= -1e-6 && p[0] + p[1] <= 1.0 + 1e-6, "level {level}: {p:?}");
                }
                let c = [(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0];
                assert!(!cents.iter().any(|d: &[f32; 2]| (d[0] - c[0]).abs() < 1e-5 && (d[1] - c[1]).abs() < 1e-5));
                cents.push(c);
            }
        }
    }

    #[test]
    fn bird_curve_steps_to_neighbours() {
        // Consecutive micro-triangles along the curve touch (share an edge
        // or a corner): the curve never jumps.
        let level = 3;
        let key = |p: [f32; 2]| ((p[0] * 64.0).round() as i32, (p[1] * 64.0).round() as i32);
        for i in 0..(1u32 << (2 * level)) - 1 {
            let a = micro_triangle(i, level).map(key);
            let b = micro_triangle(i + 1, level).map(key);
            let shared = a.iter().filter(|p| b.contains(p)).count();
            assert!(shared >= 1, "micro-triangles {i} and {}: {a:?} {b:?}", i + 1);
        }
    }

    #[test]
    fn level_one_order_matches_the_spec() {
        // Level 1: corner at vertex 0, middle (upside down), corner at
        // vertex 1, corner at vertex 2 (bird curve, VK_EXT_opacity_micromap).
        let c = |i| {
            let t = micro_triangle(i, 1);
            [(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0]
        };
        let near = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).abs() < 1e-4 && (p[1] - q[1]).abs() < 1e-4;
        assert!(near(c(0), [1.0 / 6.0, 1.0 / 6.0]), "{:?}", c(0));
        assert!(near(c(1), [1.0 / 3.0, 1.0 / 3.0]), "{:?}", c(1));
        assert!(near(c(2), [2.0 / 3.0, 1.0 / 6.0]), "{:?}", c(2));
        assert!(near(c(3), [1.0 / 6.0, 2.0 / 3.0]), "{:?}", c(3));
    }

    fn layer(f: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let mut v = vec![0u8; 16 * 16 * 4];
        for y in 0..16 {
            for x in 0..16 {
                v[(y * 16 + x) * 4 + 3] = f(x, y);
            }
        }
        v
    }

    #[test]
    fn bake_marks_solid_holes_and_edges() {
        // Left half opaque, right half a hole.
        let tex = layer(|x, _| if x < 8 { 255 } else { 0 });
        // (Away from u = 0 and 1: repeat addressing blends in the far edge.)
        let uvs = [[0.1, 0.1], [0.3, 0.1], [0.1, 0.3], [0.65, 0.1], [0.85, 0.1], [0.65, 0.3], [0.0, 0.5], [1.0, 0.5], [0.0, 1.0]];
        let b = bake(&tex, 16, &uvs, &[0, 1, 2, 3, 4, 5, 6, 7, 8], false).expect("known parts");
        assert_eq!(b.index[0], -2, "inside the solid half");
        assert_eq!(b.index[1], -1, "inside the hole");
        assert!(b.index[2] >= 0, "spans the edge: a real micromap");
        let i = b.index[2] as usize;
        let data = &b.data[b.triangles[i] as usize..][..16];
        let state = |m: usize| (data[m / 4] >> ((m % 4) * 2)) & 3;
        for m in 0..64u32 {
            let t = micro_triangle(m, LEVEL);
            // UV of the micro-triangle's corners (triangle 2 maps b1 to
            // u=1 along the bottom edge).
            let us = t.map(|p| p[0]);
            let s = state(m as usize);
            if us.iter().all(|&u| u * 16.0 > 1.0 && u * 16.0 < 7.0) {
                assert_eq!(s, OPAQUE, "micro {m} fully left");
            }
            if us.iter().all(|&u| u * 16.0 > 9.0 && u * 16.0 < 15.0) {
                assert_eq!(s, TRANSPARENT, "micro {m} fully right");
            }
        }
    }

    #[test]
    fn bake_skips_meshes_with_nothing_known() {
        let tex = layer(|x, y| if (x + y) % 2 == 0 { 255 } else { 0 });
        let uvs = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        assert!(bake(&tex, 16, &uvs, &[0, 1, 2], false).is_none());
    }
}
