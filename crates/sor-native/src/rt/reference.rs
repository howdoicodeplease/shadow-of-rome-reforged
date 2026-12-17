//! CPU specification of what the tracer computes, for tests and tools: a
//! brute-force ray caster over the same triangles, and a pinhole camera that
//! writes the prepass (depth, normal, roughness) the GPU passes read.
//!
//! Slow on purpose (every ray tests every triangle); the point is that it is
//! obviously right. `tests/rt.rs` compares the GPU's shadow, occlusion and
//! bounce results against it.

use super::{mul, RtVertex};
use crate::items::Mat4;
use crate::pbr::{cross, dot, normalize, oct_encode, V3};

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[derive(Debug, Clone, Copy)]
pub struct CpuTriangle {
    pub p: [V3; 3],
    pub n: [V3; 3],
    pub uv: [[f32; 2]; 3],
    pub material: u32,
    pub casts_shadow: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct CpuHit {
    pub t: f32,
    pub triangle: usize,
    pub position: V3,
    /// Interpolated normal, turned to face the ray.
    pub normal: V3,
    pub uv: [f32; 2],
    pub material: u32,
}

#[derive(Debug, Clone, Default)]
pub struct CpuScene {
    pub triangles: Vec<CpuTriangle>,
}

impl CpuScene {
    /// Adds a mesh placed by a row-major 3x4 transform.
    pub fn add(&mut self, vertices: &[RtVertex], indices: &[u32], transform: &[f32; 12], material: u32, casts_shadow: bool) {
        let point = |p: V3| -> V3 { std::array::from_fn(|r| transform[r * 4] * p[0] + transform[r * 4 + 1] * p[1] + transform[r * 4 + 2] * p[2] + transform[r * 4 + 3]) };
        let dir = |d: V3| -> V3 { normalize(std::array::from_fn(|r| transform[r * 4] * d[0] + transform[r * 4 + 1] * d[1] + transform[r * 4 + 2] * d[2])) };
        for t in indices.chunks_exact(3) {
            let v = [vertices[t[0] as usize], vertices[t[1] as usize], vertices[t[2] as usize]];
            self.triangles.push(CpuTriangle { p: [point(v[0].pos), point(v[1].pos), point(v[2].pos)], n: [dir(v[0].normal), dir(v[1].normal), dir(v[2].normal)], uv: [v[0].uv, v[1].uv, v[2].uv], material, casts_shadow });
        }
    }

    /// Closest hit (Moller-Trumbore, both faces).
    pub fn intersect(&self, origin: V3, dir: V3, t_max: f32, shadow_only: bool) -> Option<CpuHit> {
        let mut best: Option<(f32, usize, f32, f32)> = None;
        for (i, tri) in self.triangles.iter().enumerate() {
            if shadow_only && !tri.casts_shadow {
                continue;
            }
            let e1 = sub(tri.p[1], tri.p[0]);
            let e2 = sub(tri.p[2], tri.p[0]);
            let pv = cross(dir, e2);
            let det = dot(e1, pv);
            if det.abs() < 1e-12 {
                continue;
            }
            let inv = 1.0 / det;
            let tv = sub(origin, tri.p[0]);
            let u = dot(tv, pv) * inv;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let qv = cross(tv, e1);
            let v = dot(dir, qv) * inv;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = dot(e2, qv) * inv;
            if t > 0.0 && t < best.map_or(t_max, |b| b.0) {
                best = Some((t, i, u, v));
            }
        }
        best.map(|(t, i, u, v)| {
            let tri = &self.triangles[i];
            let mut n = normalize(add(add(scale(tri.n[0], 1.0 - u - v), scale(tri.n[1], u)), scale(tri.n[2], v)));
            if dot(n, dir) > 0.0 {
                n = scale(n, -1.0);
            }
            let w = 1.0 - u - v;
            let uv = [tri.uv[0][0] * w + tri.uv[1][0] * u + tri.uv[2][0] * v, tri.uv[0][1] * w + tri.uv[1][1] * u + tri.uv[2][1] * v];
            CpuHit { t, triangle: i, position: add(origin, scale(dir, t)), normal: n, uv, material: tri.material }
        })
    }

    pub fn occluded(&self, origin: V3, dir: V3, t_max: f32) -> bool {
        self.intersect(origin, dir, t_max, true).is_some()
    }
}

/// A pinhole camera: right-handed, looking along `forward`, pixel y down,
/// depth 0 at the near plane and 1 at the far plane (so 1.0 is "nothing
/// drawn").
#[derive(Debug, Clone, Copy)]
pub struct PinholeCamera {
    pub position: V3,
    pub forward: V3,
    pub up: V3,
    /// Vertical field of view, radians.
    pub fov_y: f32,
    pub size: [u32; 2],
    pub near: f32,
    pub far: f32,
}

/// The prepass as the GPU passes read it, plus what a test wants to know
/// about each pixel.
pub struct Prepass {
    pub size: [u32; 2],
    /// `Depth32Float` texels.
    pub depth: Vec<f32>,
    /// `Rgba16Float` texels: octahedral normal, roughness, metallic.
    pub normal_rough: Vec<[f32; 4]>,
    /// The primary hit of each pixel.
    pub hits: Vec<Option<CpuHit>>,
}

impl PinholeCamera {
    pub fn look_at(position: V3, target: V3, fov_y_degrees: f32, size: [u32; 2]) -> Self {
        PinholeCamera { position, forward: normalize(sub(target, position)), up: [0.0, 1.0, 0.0], fov_y: fov_y_degrees.to_radians(), size, near: 0.1, far: 1000.0 }
    }

    fn basis(&self) -> (V3, V3, V3) {
        let f = normalize(self.forward);
        let r = normalize(cross(f, self.up));
        let u = cross(r, f);
        (r, u, f)
    }

    /// World to `(texel x, texel y, depth, w)` before the divide.
    pub fn pixel_from_world(&self) -> Mat4 {
        let (r, u, f) = self.basis();
        let e = self.position;
        // View: x right, y up, z = distance along forward.
        let view: Mat4 = [[r[0], u[0], f[0], 0.0], [r[1], u[1], f[1], 0.0], [r[2], u[2], f[2], 0.0], [-dot(r, e), -dot(u, e), -dot(f, e), 1.0]];
        let (w, h) = (self.size[0] as f32, self.size[1] as f32);
        let ty = 1.0 / (self.fov_y * 0.5).tan();
        let tx = ty * h / w;
        let (n, fa) = (self.near, self.far);
        // Clip: x, y in -w..w, depth 0..w, w = view z.
        let proj: Mat4 = [[tx, 0.0, 0.0, 0.0], [0.0, ty, 0.0, 0.0], [0.0, 0.0, fa / (fa - n), 1.0], [0.0, 0.0, -fa * n / (fa - n), 0.0]];
        // To texels, y down.
        let viewport: Mat4 = [[w * 0.5, 0.0, 0.0, 0.0], [0.0, -h * 0.5, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [w * 0.5, h * 0.5, 0.0, 1.0]];
        mul(&viewport, &mul(&proj, &view))
    }

    pub fn world_from_pixel(&self) -> Mat4 {
        super::invert(&self.pixel_from_world()).expect("camera matrix")
    }

    /// The ray through a texel centre.
    pub fn ray(&self, x: u32, y: u32) -> (V3, V3) {
        let (r, u, f) = self.basis();
        let (w, h) = (self.size[0] as f32, self.size[1] as f32);
        let ty = (self.fov_y * 0.5).tan();
        let tx = ty * w / h;
        let sx = ((x as f32 + 0.5) / w * 2.0 - 1.0) * tx;
        let sy = (1.0 - (y as f32 + 0.5) / h * 2.0) * ty;
        (self.position, normalize(add(add(scale(r, sx), scale(u, sy)), f)))
    }

    /// Depth-buffer value of a world point.
    pub fn depth_of(&self, p: V3) -> f32 {
        let s = super::transform(&self.pixel_from_world(), [p[0], p[1], p[2], 1.0]);
        s[2] / s[3]
    }

    /// Casts the primary rays and writes the prepass. `surface` gives each
    /// material's roughness and metallic.
    pub fn prepass(&self, scene: &CpuScene, surface: &dyn Fn(u32) -> (f32, f32)) -> Prepass {
        let n = (self.size[0] * self.size[1]) as usize;
        let mut out = Prepass { size: self.size, depth: vec![1.0; n], normal_rough: vec![[0.0; 4]; n], hits: vec![None; n] };
        for y in 0..self.size[1] {
            for x in 0..self.size[0] {
                let (o, d) = self.ray(x, y);
                if let Some(hit) = scene.intersect(o, d, self.far, false) {
                    let i = (y * self.size[0] + x) as usize;
                    let e = oct_encode(hit.normal);
                    let (rough, metal) = surface(hit.material);
                    out.depth[i] = self.depth_of(hit.position);
                    out.normal_rough[i] = [e[0], e[1], rough, metal];
                    out.hits[i] = Some(hit);
                }
            }
        }
        out
    }
}

/// Mesh builders for tests and the demo.
pub mod shapes {
    use super::super::RtVertex;

    /// A quad from four corners (counter-clockwise seen from the side the
    /// normal points to), with uvs 0..`tile`.
    pub fn quad(corners: [[f32; 3]; 4], normal: [f32; 3], tile: f32, color: [u8; 4]) -> (Vec<RtVertex>, Vec<u32>) {
        let uv = [[0.0, 0.0], [tile, 0.0], [tile, tile], [0.0, tile]];
        ((0..4).map(|i| RtVertex::new(corners[i], normal, uv[i], color)).collect(), vec![0, 1, 2, 0, 2, 3])
    }

    /// An axis-aligned box.
    pub fn cuboid(min: [f32; 3], max: [f32; 3], color: [u8; 4]) -> (Vec<RtVertex>, Vec<u32>) {
        let mut v = Vec::new();
        let mut idx = Vec::new();
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            ([1.0, 0.0, 0.0], [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]]),
            ([-1.0, 0.0, 0.0], [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]]),
            ([0.0, 1.0, 0.0], [[0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]),
            ([0.0, -1.0, 0.0], [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]),
            ([0.0, 0.0, 1.0], [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]]),
            ([0.0, 0.0, -1.0], [[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]]),
        ];
        for (n, corners) in faces {
            let base = v.len() as u32;
            for (i, c) in corners.iter().enumerate() {
                let p = [min[0] + (max[0] - min[0]) * c[0], min[1] + (max[1] - min[1]) * c[1], min[2] + (max[2] - min[2]) * c[2]];
                let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]][i];
                v.push(RtVertex::new(p, n, uv, color));
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        (v, idx)
    }

    /// An upright cylinder (a column), `segments` sides, smooth normals,
    /// with a flat top.
    pub fn column(center: [f32; 3], radius: f32, height: f32, segments: u32, color: [u8; 4]) -> (Vec<RtVertex>, Vec<u32>) {
        let mut v = Vec::new();
        let mut idx = Vec::new();
        for i in 0..=segments {
            let a = i as f32 / segments as f32 * std::f32::consts::TAU;
            let n = [a.cos(), 0.0, a.sin()];
            let u = i as f32 / segments as f32 * 2.0;
            v.push(RtVertex::new([center[0] + n[0] * radius, center[1], center[2] + n[2] * radius], n, [u, 0.0], color));
            v.push(RtVertex::new([center[0] + n[0] * radius, center[1] + height, center[2] + n[2] * radius], n, [u, height / (radius * 3.0)], color));
        }
        for i in 0..segments {
            let b = i * 2;
            idx.extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
        }
        let top = v.len() as u32;
        v.push(RtVertex::new([center[0], center[1] + height, center[2]], [0.0, 1.0, 0.0], [0.5, 0.5], color));
        for i in 0..=segments {
            let a = i as f32 / segments as f32 * std::f32::consts::TAU;
            v.push(RtVertex::new([center[0] + a.cos() * radius, center[1] + height, center[2] + a.sin() * radius], [0.0, 1.0, 0.0], [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()], color));
        }
        for i in 0..segments {
            idx.extend_from_slice(&[top, top + 2 + i, top + 1 + i]);
        }
        (v, idx)
    }
}

/// Uploads a [`Prepass`] as the two images the tracer reads: depth
/// (`Depth32Float`) and normal + roughness ([`super::PREPASS_NORMAL_FORMAT`]).
/// Both are written directly ([`RtGpu::write_image`] copies into depth
/// images too).
pub fn upload_prepass(gpu: &mut dyn super::gpu::RtGpu, pre: &Prepass) -> (super::gpu::Image, super::gpu::Image) {
    use super::gpu::{Format, ImageDesc, ImageUsage};
    let desc = |format| ImageDesc {
        label: "rt reference prepass",
        width: pre.size[0],
        height: pre.size[1],
        layers: 1,
        format,
        usage: ImageUsage { sampled: true, storage: false, target: false },
    };
    let halves: Vec<u16> = pre.normal_rough.iter().flatten().map(|&f| f32_to_f16(f)).collect();
    let normal = gpu.create_image(&desc(super::PREPASS_NORMAL_FORMAT));
    gpu.write_image(normal, 0, bytemuck::cast_slice(&halves));
    let depth = gpu.create_image(&desc(Format::Depth32Float));
    gpu.write_image(depth, 0, bytemuck::cast_slice(&pre.depth));
    (depth, normal)
}

/// IEEE half-float conversion, for filling and reading `Rgba16Float`.
pub fn f32_to_f16(f: f32) -> u16 {
    let b = f.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = b & 0x7f_ffff;
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = (man | 0x80_0000) >> (1 - exp);
        return sign | ((m + 0x1000) >> 13) as u16;
    }
    if exp >= 31 {
        return sign | 0x7c00;
    }
    let half = sign as u32 | ((exp as u32) << 10) | (man >> 13);
    (half + ((man >> 12) & 1)) as u16
}

pub fn f16_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = ((h >> 10) & 0x1f) as i32;
    let man = (h & 0x3ff) as f32;
    match exp {
        0 => sign * man * 2f32.powi(-24),
        31 => sign * if man == 0.0 { f32::INFINITY } else { f32::NAN },
        _ => sign * (1.0 + man / 1024.0) * 2f32.powi(exp - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_matrices_agree_with_rays() {
        let cam = PinholeCamera::look_at([3.0, 4.0, 9.0], [0.0, 1.0, 0.0], 55.0, [64, 48]);
        let inv = cam.world_from_pixel();
        for (x, y) in [(0u32, 0u32), (63, 47), (20, 31)] {
            let (o, d) = cam.ray(x, y);
            let p = add(o, scale(d, 7.5));
            let depth = cam.depth_of(p);
            let w = super::super::transform(&inv, [x as f32 + 0.5, y as f32 + 0.5, depth, 1.0]);
            for i in 0..3 {
                assert!((w[i] / w[3] - p[i]).abs() < 2e-2, "pixel ({x},{y}) axis {i}: {} vs {}", w[i] / w[3], p[i]);
            }
        }
    }

    #[test]
    fn caster_hits_a_floor() {
        let mut scene = CpuScene::default();
        let (v, i) = shapes::quad([[-5.0, 0.0, 5.0], [5.0, 0.0, 5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, -5.0]], [0.0, 1.0, 0.0], 1.0, [255; 4]);
        scene.add(&v, &i, &super::super::RtInstance::IDENTITY, 0, true);
        let hit = scene.intersect([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], 100.0, false).unwrap();
        assert!((hit.t - 2.0).abs() < 1e-5);
        assert_eq!(hit.normal, [0.0, 1.0, 0.0]);
        assert!(scene.intersect([0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 100.0, false).is_none());
        assert!(scene.intersect([9.0, 2.0, 0.0], [0.0, -1.0, 0.0], 100.0, false).is_none());
    }
}
