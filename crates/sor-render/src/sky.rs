//! Physically based sky, opt-in (F1 > Display > Light and colour > Sky):
//! the game's sky texels (depth cleared, or further than the sky distance,
//! as the atmosphere pass sees them) are redrawn from a single-scattering
//! Rayleigh + Mie + ozone atmosphere with a sun disk and a moving 2D cloud
//! layer. The result is matched in brightness (and partly in colour) to
//! the game's own sky, so dusk and night stages keep their mood.
//!
//! Modes ([`SKY_MODES`]): `off` (the game's sky, nothing drawn), `physical`
//! (atmosphere + clouds), `blend` (atmosphere, keeping the game's painted
//! clouds as detail). Drawn right after the frame's 3D, before the fog
//! (`photo.rs`), so fog lies over it. Native full-screen passes only
//! (Vulkan, Direct3D 12).
//!
//! The cloud layer is shared: [`CloudParams`] (this frame's) and
//! `clouds_common.wgsl` (the noise), so cloud shadows drawn elsewhere
//! match the clouds in the sky. [`SkyLight`] is the sun and sky light for
//! the ray/path tracer.
//!
//! `modern` is another way altogether (`modern_sky.rs`): nothing here is
//! drawn then. F1 offers only that one; the two above are left for
//! comparing (`SOR_SKY`).
//!
//! Environment: `SOR_SKY=off|physical|blend|modern` overrides the setting,
//! `SOR_SKY_TUNE=k=v,..` (coverage, base, thickness, wind, match,
//! brightness, disk, sky, view=1 for the sky mask).

use sor_native_rhi::fs::FsShader;

use crate::photo::{depth_scale, eye_of, image, m4, pass, screen_matrix, view, AtmosFrame, Hook, Layouts, DEPTH_COPY, FORMAT};
use crate::Renderer;

/// Sky modes, in ini order.
pub const SKY_MODES: [&str; 4] = ["off", "physical", "blend", "modern"];

/// [`SKY_MODES`]' `modern`.
pub const SKY_MODERN: u8 = 3;

/// This frame's cloud layer (see `clouds_common.wgsl`), for passes that
/// draw cloud shadows. `on` is false when the sky is off or has no clouds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CloudParams {
    pub on: bool,
    /// 0..1 of the sky covered.
    pub coverage: f32,
    /// The layer's base: world height along up (world y times `up`).
    pub base: f32,
    /// Thickness in world units (optical depth scales with it).
    pub thickness: f32,
    /// World units per second along x and z.
    pub wind: [f32; 2],
    /// Seconds (frames / 60).
    pub time: f32,
    pub seed: u32,
    /// Direction to the sun (world, unit).
    pub sun_dir: [f32; 3],
    /// Up along world y: +1 or -1.
    pub up: f32,
}

impl CloudParams {
    /// The `Clouds` struct of `clouds_common.wgsl` (3 x vec4).
    pub fn uniform(&self) -> [[f32; 4]; 3] {
        [
            [self.coverage, self.base, self.thickness, self.time],
            [self.wind[0], self.wind[1], self.seed as f32, if self.on { 1.0 } else { 0.0 }],
            [self.sun_dir[0], self.sun_dir[1], self.sun_dir[2], self.up],
        ]
    }
}

/// Sun and sky light from the physical sky (linear, relative units: a
/// white sun overhead is ~1), for the ray and path tracer.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SkyLight {
    /// Direction to the sun (world, unit).
    pub sun_dir: [f32; 3],
    /// Sun colour after the atmosphere.
    pub sun: [f32; 3],
    /// Sky light from straight up and from the horizon.
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct SkyU {
    world_from_pixel: [[f32; 4]; 4],
    eye: [f32; 4],
    size: [f32; 4],
    sun_col: [f32; 4],
    tune: [f32; 4],
    clouds: [[f32; 4]; 3],
}

const LUT: [u32; 2] = [192, 108];

/// Sky state between frames.
pub(crate) struct Sky {
    /// Into [`SKY_MODES`].
    pub(crate) mode: u8,
    clouds: CloudParams,
    light: Option<SkyLight>,
    lut: Option<gpu::Texture>,
    mean: Vec<gpu::Texture>,
    sized: Option<(u32, u32, gpu::Texture, gpu::Texture, gpu::Buffer)>,
    layouts: Layouts,
    warned: bool,
    up: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Sky {
            mode: 0,
            clouds: CloudParams::default(),
            light: None,
            lut: None,
            mean: Vec::new(),
            sized: None,
            layouts: Layouts::default(),
            warned: false,
            up: -1.0,
        }
    }
}

fn tune(name: &str) -> Option<f32> {
    let v = sor_fast::env::var("SOR_SKY_TUNE").ok()?;
    v.split(',').find_map(|kv| {
        let (k, x) = kv.split_once('=')?;
        (k.trim() == name).then(|| x.trim().parse().ok()).flatten()
    })
}

impl Sky {
    pub(crate) fn mode(&self) -> u8 {
        match sor_fast::env::var("SOR_SKY").ok().as_deref().map(str::trim) {
            Some(v) => SKY_MODES.iter().position(|&n| n == v).map(|i| i as u8).unwrap_or(self.mode),
            None => self.mode,
        }
    }
}

// ---------------------------------------------------------- CPU sky model

/// The same atmosphere as `sky.wgsl`, on the CPU, for the sun's colour and
/// the tracer's sky light (a few dozen samples per frame).
pub mod model {
    const R_GROUND: f32 = 6360.0;
    const R_TOP: f32 = 6460.0;
    const VIEW_H: f32 = 0.3;
    const RAY_S: [f32; 3] = [5.802e-3, 13.558e-3, 33.1e-3];
    const MIE_S: f32 = 3.996e-3;
    const MIE_E: f32 = 4.40e-3;
    const OZONE_A: [f32; 3] = [0.650e-3, 1.881e-3, 0.085e-3];

    type V = [f32; 3];
    fn dot(a: V, b: V) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn add(a: V, b: V, k: f32) -> V {
        [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
    }
    fn far(o: V, d: V, r: f32) -> f32 {
        let b = dot(o, d);
        let h = b * b - (dot(o, o) - r * r);
        if h < 0.0 { -1.0 } else { -b + h.sqrt() }
    }
    fn near(o: V, d: V, r: f32) -> f32 {
        let b = dot(o, d);
        let h = b * b - (dot(o, o) - r * r);
        if h < 0.0 { -1.0 } else { -b - h.sqrt() }
    }
    fn ext(h: f32) -> V {
        let (r, m, o) = ((-h / 8.0).exp(), (-h / 1.2).exp(), (1.0 - (h - 25.0).abs() / 15.0).max(0.0));
        std::array::from_fn(|i| RAY_S[i] * r + MIE_E * m + OZONE_A[i] * o)
    }

    /// Sun light reaching a point `h` km up, for local sun direction `s`
    /// (y up, unit): RGB transmittance.
    pub fn sun_transmittance(h: f32, s: V) -> V {
        let p = [0.0, R_GROUND + h, 0.0];
        if near(p, s, R_GROUND) > 0.0 {
            return [0.0; 3];
        }
        let t = far(p, s, R_TOP);
        let n = 16;
        let dt = t / n as f32;
        let mut od = [0.0f32; 3];
        for k in 0..n {
            let q = add(p, s, (k as f32 + 0.5) * dt);
            let e = ext(dot(q, q).sqrt() - R_GROUND);
            for i in 0..3 {
                od[i] += e[i] * dt;
            }
        }
        od.map(|x| (-x).exp())
    }

    /// Sky radiance along local `d` for local sun `s` (as `sky_radiance` in
    /// the shader, scaled the same).
    pub fn radiance(d: V, s: V) -> V {
        let o = [0.0, R_GROUND + VIEW_H, 0.0];
        let g = near(o, d, R_GROUND);
        let t = if g > 0.0 { g } else { far(o, d, R_TOP) };
        let n = 24;
        let dt = t / n as f32;
        let c = dot(d, s);
        let pr = 3.0 / (16.0 * std::f32::consts::PI) * (1.0 + c * c);
        let (gg, g2) = (0.8f32, 0.64f32);
        let pm = (1.0 - g2) / (4.0 * std::f32::consts::PI * (1.0 + g2 - 2.0 * gg * c).max(1e-4).powf(1.5));
        let mut tr = [1.0f32; 3];
        let mut l = [0.0f32; 3];
        for k in 0..n {
            let q = add(o, d, (k as f32 + 0.5) * dt);
            let h = dot(q, q).sqrt() - R_GROUND;
            let (dr, dm) = ((-h / 8.0).exp(), (-h / 1.2).exp());
            let e = ext(h);
            let ts = sun_transmittance(h, s);
            for i in 0..3 {
                let scat = RAY_S[i] * dr * pr + MIE_S * dm * pm;
                let ms = (RAY_S[i] * dr + MIE_S * dm) * 0.08 * (ts[i] * 0.5 + 0.02);
                let st = (-e[i] * dt).exp();
                l[i] += tr[i] * (scat * ts[i] + ms) * (1.0 - st) / e[i].max(1e-7);
                tr[i] *= st;
            }
        }
        l.map(|x| x * 20.0)
    }
}

impl Renderer {
    /// Physical sky: 0 off (the game's), 1 physical with clouds, 2 physical
    /// keeping the game's clouds, 3 the modern sky (`modern_sky.rs`).
    pub fn set_sky(&mut self, mode: u8) {
        self.sky.mode = mode.min(SKY_MODERN);
        if let Some(rt) = self.scene.rt.as_mut().filter(|_| self.sky.mode != SKY_MODERN) {
            rt.forget_skies();
        }
        if matches!(self.sky.mode, 0 | SKY_MODERN) {
            self.sky.clouds = CloudParams::default();
            self.sky.light = None;
        }
    }

    pub(crate) fn sky_on(&self) -> bool {
        matches!(self.sky.mode(), 1 | 2)
    }

    /// This frame's cloud layer (see [`CloudParams`]); `on` false when off.
    pub fn cloud_params(&self) -> CloudParams {
        self.sky.clouds
    }

    /// Sun and sky light of the physical sky, when it is on.
    pub fn sky_light(&self) -> Option<SkyLight> {
        self.sky.light
    }

    /// Draws the sky into this frame's main 3D buffer. Reads the frame's
    /// notes (`photo_note`) without taking them; the fog runs after.
    pub(crate) fn sky_run(&mut self, enc: &mut gpu::CommandEncoder, b: &mut crate::Batch) {
        let _prof = crate::prof::time(crate::prof::Part::Sky);
        let mode = self.sky.mode();
        if !self.sky_on() {
            return;
        }
        let frame: &AtmosFrame = &self.atmos.frame;
        let Some(&((key, zkey), _)) = frame.counts.iter().max_by_key(|c| c.1) else { return };
        let Some((camera, _)) = frame.camera else { return };
        let lights = frame.lights;
        if !self.targets.contains_key(&key) || !self.depths.contains_key(&zkey) {
            return;
        }
        self.flush(enc, b);
        self.rhi_flush(enc);
        let t = &self.targets[&key];
        let d = &self.depths[&zkey];
        let (tw, th) = (t.tex.width(), t.tex.height());
        if d._tex.width() != tw || d._tex.height() != th || t.tex.format() != FORMAT {
            return;
        }
        let k = [tw as f32 / t.width.max(1) as f32, th as f32 / t.height.max(1) as f32];
        let rows = ((t.height.min(512) as f32) * k[1]).round().clamp(1.0, th as f32) as u32;
        let (w, h) = (tw, rows);
        let screen = screen_matrix(&camera);
        let mut sc = [[0.0f32; 4]; 4];
        sc[0][0] = k[0];
        sc[1][1] = k[1];
        sc[2][2] = depth_scale(d.psm);
        sc[3][3] = 1.0;
        let pfw = m4::mul(&sc, &screen);
        let Some(wfp) = m4::invert(&pfw) else { return };
        let Some(eye) = eye_of(&screen) else { return };
        let at = |x: f32, y: f32, z: f32| {
            let v = m4::transform(&wfp, [x, y, z, 1.0]);
            (v[3].abs() > 1e-20).then(|| [v[0] / v[3], v[1] / v[3], v[2] / v[3]])
        };
        let norm = |a: [f32; 3]| {
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-12);
            [a[0] / l, a[1] / l, a[2] / l]
        };
        let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
        if let (Some(a), Some(b2)) = (at(cx, cy, 0.5), at(cx, cy - h as f32 * 0.1, 0.5)) {
            let du = norm([b2[0] - a[0], b2[1] - a[1], b2[2] - a[2]]);
            if du[1].abs() > 0.3 {
                self.sky.up = du[1].signum();
            }
        }
        let up = self.sky.up;

        // The sun: the characters' brightest light, kept 8+ degrees up
        // (a light from below would put the sun under the ground).
        let mut sun = None;
        if let Some(l) = lights {
            let mut best = 0.0f32;
            for i in 0..3 {
                let v = [l.lv[0][i], l.lv[1][i], l.lv[2][i]];
                let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                let s = (l.lc[i][0] + l.lc[i][1] + l.lc[i][2]) * len;
                if len > 1e-6 && s > best {
                    best = s;
                    sun = Some(norm(v));
                }
            }
        }
        let mut sd = sun.unwrap_or(norm([0.45, 0.6 * up, 0.66]));
        let min_el = (tune("sunmin").unwrap_or(8.0)).to_radians().sin();
        let el = sd[1] * up;
        if el < min_el {
            let hl = (1.0 - min_el * min_el).sqrt();
            let hz = (sd[0] * sd[0] + sd[2] * sd[2]).sqrt().max(1e-6);
            sd = [sd[0] / hz * hl, min_el * up, sd[2] / hz * hl];
        }
        let local = [sd[0], sd[1] * up, sd[2]];
        let ts = model::sun_transmittance(0.3, local);

        let time = self.frame as f32 / 60.0;
        let wind = tune("wind").unwrap_or(900.0);
        self.sky.clouds = CloudParams {
            on: mode == 1 && tune("coverage").unwrap_or(0.45) > 0.0,
            coverage: tune("coverage").unwrap_or(0.45),
            base: eye[1] * up + tune("base").unwrap_or(120_000.0),
            thickness: tune("thickness").unwrap_or(60_000.0),
            wind: [wind * 0.8, wind * 0.6],
            time,
            seed: 7,
            sun_dir: sd,
            up,
        };
        // The tracer's light: refreshed now and then (the model costs ~0.1 ms).
        if self.frame % 30 == 0 || self.sky.light.is_none() {
            self.sky.light = Some(SkyLight {
                sun_dir: sd,
                sun: ts,
                zenith: model::radiance([0.0, 1.0, 0.0], local),
                horizon: model::radiance(norm([local[0], 0.05, local[2]]), local),
            });
        }
        let view_dbg = tune("view").unwrap_or(0.0);
        let uni = SkyU {
            world_from_pixel: wfp,
            eye: [eye[0], eye[1], eye[2], up],
            size: [w as f32, h as f32, tune("sky").unwrap_or(9000.0), mode as f32],
            sun_col: [ts[0], ts[1], ts[2], tune("disk").unwrap_or(40.0)],
            tune: [tune("match").unwrap_or(0.35), tune("brightness").unwrap_or(1.0), view_dbg, 1.0],
            clouds: self.sky.clouds.uniform(),
        };

        let device = self.device.clone();
        if self.sky.sized.as_ref().is_none_or(|s| s.0 != w || s.1 != h) {
            let row = (w * 4).div_ceil(256) * 256;
            let buf = device.create_buffer(&gpu::BufferDescriptor {
                label: Some("sky depth"),
                size: row as u64 * h as u64,
                usage: gpu::BufferUsages::COPY_SRC | gpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.sky.sized = Some((w, h, image(&device, "sky colour", w, h, FORMAT), image(&device, "sky depth", w, h, DEPTH_COPY), buf));
        }
        if self.sky.lut.is_none() {
            self.sky.lut = Some(image(&device, "sky lut", LUT[0], LUT[1], FORMAT));
        }
        if self.sky.mean.is_empty() {
            let (mut sw, mut sh) = (32u32, 16u32);
            loop {
                self.sky.mean.push(image(&device, "sky mean", sw, sh, FORMAT));
                if sw == 1 && sh == 1 {
                    break;
                }
                sw = (sw / 2).max(1);
                sh = (sh / 2).max(1);
            }
        }
        let (_, _, colour, depth, buf) = self.sky.sized.as_ref().expect("made above");
        let ext = gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(t.tex.as_image_copy(), colour.as_image_copy(), ext);
        let row = (w * 4).div_ceil(256) * 256;
        let layout = gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) };
        enc.copy_texture_to_buffer(
            gpu::TexelCopyTextureInfo { texture: &d._tex, mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::DepthOnly },
            gpu::TexelCopyBufferInfo { buffer: buf, layout },
            ext,
        );
        enc.copy_buffer_to_texture(gpu::TexelCopyBufferInfo { buffer: buf, layout }, depth.as_image_copy(), ext);

        let ub = bytemuck::bytes_of(&uni);
        let (cv, dv) = (view(colour), view(depth));
        let lutv = view(self.sky.lut.as_ref().expect("made above"));
        let meanv: Vec<gpu::TextureView> = self.sky.mean.iter().map(view).collect();
        let mean_sizes: Vec<[u32; 2]> = self.sky.mean.iter().map(|t| [t.width(), t.height()]).collect();
        let target_view = t.view.clone();
        let Some(mut f) = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) else {
            if !self.sky.warned {
                eprintln!("sor-render: the physical sky needs the native full-screen passes (Vulkan or Direct3D 12); it stays off");
                self.sky.warned = true;
            }
            return;
        };
        let hook: Hook = &mut f;
        let l = &mut self.sky.layouts;
        let ok = (|| {
            if !pass(&device, l, enc, &mut *hook, FsShader::Sky, "fs_lut", (&lutv, LUT, None), ub, &[], false) {
                return false;
            }
            if !pass(&device, l, enc, &mut *hook, FsShader::Sky, "fs_mean", (&meanv[0], mean_sizes[0], None), ub, &[(1, &cv), (3, &dv)], true) {
                return false;
            }
            for i in 1..meanv.len() {
                if !pass(&device, l, enc, &mut *hook, FsShader::Sky, "fs_down", (&meanv[i], mean_sizes[i], None), ub, &[(1, &meanv[i - 1])], false) {
                    return false;
                }
            }
            let m1 = meanv.last().expect("chain");
            let vp = Some([0.0, 0.0, w as f32, h as f32]);
            pass(&device, l, enc, &mut *hook, FsShader::Sky, "fs_apply", (&target_view, [tw, th], vp), ub, &[(1, &cv), (3, &dv), (4, m1), (5, &lutv)], true)
        })();
        if !ok && !self.sky.warned {
            eprintln!("sor-render: physical sky: a pass could not be drawn natively; it stays off this frame");
            self.sky.warned = true;
        }
        if ok {
            self.fb_copy = None;
            self.work[0] += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::model;

    #[test]
    fn sky_model_is_blue_overhead_and_the_low_sun_is_red() {
        let s_high = [0.0, 0.9f32.sin(), 0.9f32.cos()];
        let z = model::radiance([0.0, 1.0, 0.0], s_high);
        assert!(z[2] > z[1] && z[1] > z[0], "zenith not blue: {z:?}");
        let low = [0.0, 0.03f32.sin(), 0.03f32.cos()];
        let t_low = model::sun_transmittance(0.3, low);
        let t_high = model::sun_transmittance(0.3, s_high);
        assert!(t_low[0] > t_low[2] * 3.0, "low sun not red: {t_low:?}");
        assert!(t_high[2] > 0.6 && t_high[0] > 0.85, "high sun dim: {t_high:?}");
        assert_eq!(model::sun_transmittance(0.3, [0.0, -0.5, 0.866]), [0.0; 3], "below the ground");
    }

    #[test]
    fn sky_shader_validates() {
        let src = sor_native_rhi::fs::SKY_WGSL;
        let m = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{}", e.emit_to_string(src)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&m)
            .unwrap_or_else(|e| panic!("{e:?}"));
        for entry in ["vs", "fs_lut", "fs_mean", "fs_down", "fs_apply"] {
            assert!(m.entry_points.iter().any(|e| e.name == entry), "{entry}");
        }
        // The uniform block is laid out as the Rust struct.
        assert_eq!(std::mem::size_of::<super::SkyU>(), 64 + 16 * 4 + 48);
    }

    #[test]
    fn cloud_uniform_layout() {
        let c = super::CloudParams { on: true, coverage: 0.4, base: 1.0, thickness: 2.0, wind: [3.0, 4.0], time: 5.0, seed: 6, sun_dir: [0.0, 1.0, 0.0], up: -1.0 };
        assert_eq!(c.uniform(), [[0.4, 1.0, 2.0, 5.0], [3.0, 4.0, 6.0, 1.0], [0.0, 1.0, 0.0, -1.0]]);
    }
}
