//! Ray tracing for the native renderer: shadows, ambient occlusion,
//! reflections and bounce light, with their own denoiser.
//!
//! Hybrid, not a replacement for the forward pass. The scene is still drawn
//! by the forward+ pipelines (which keep the PS2 blend modes exact); this
//! module answers three questions per pixel with rays and hands the answers
//! over as textures the forward pass samples:
//!
//! | texture | holds | replaces |
//! |---|---|---|
//! | visibility | per-light shadow terms, ambient occlusion | shadow maps, GTAO |
//! | irradiance | bounce light | the game's flat ambient |
//! | reflection | radiance along the mirror direction | SSR, probes |
//!
//! Pieces:
//! - [`RtScene`] keeps the acceleration structures: one BLAS per static mesh
//!   (built once), one per skinned mesh (rebuilt each frame from its skinned
//!   vertices), and the TLAS over this frame's instances.
//! - [`RtView`] is one view's passes and history (a flat screen has one, VR
//!   has one per eye): trace, temporal accumulation, a-trous filter,
//!   resolve.
//! - [`RtSettings`] and [`RtQuality`] choose how many rays and at what
//!   resolution.
//! - [`PtView`] ([`pt`]) is the opt-in path-traced alternative to the
//!   hybrid passes: ReSTIR DI and GI, GGX specular, outputs ready for DLSS
//!   Ray Reconstruction and a fallback denoiser
//!   ([`game::GameRt::set_path_tracing`], `SOR_RT_PT=1`).
//!
//! Everything runs on inline ray queries through the backend-neutral
//! [`gpu::RtGpu`] trait (`sor-native-rhi` implements it on Vulkan with
//! `VK_KHR_ray_query` and on Direct3D 12 with DXR 1.1; no wgpu), so it needs
//! no vendor SDK and works on any GPU with hardware ray tracing. `docs/native/RT_PBR.md` has
//! the design, the contract with the forward pass and the measurements.
//!
//! Render-only: nothing here reads or writes game state. With ray tracing
//! off (the default, and always in the Original preset) none of it runs.

mod bounds;
mod layers;
pub mod game;
pub mod gpu;
pub mod light_grid;
pub mod lod;
pub mod pt;
pub mod omm;
pub mod reference;
pub mod people;
pub mod relight;
mod join;
mod person;
pub mod rr_up;
mod scene;
pub mod skin;
mod view;

pub use game::take_slow_frame;
pub use lod::ClusterLod;
pub use pt::{PtFrameInput, PtSettings, PtView, PtViewOutputs};
pub use scene::{AlbedoImage, RtInstance, RtMesh, RtScene, RtVertex, SceneStats, ALBEDO_SIZE, MASK_ALL, MASK_SHADOW};
pub use view::{RtFrameInput, RtOutputs, RtView, ScreenTrace, PREPASS_NORMAL_FORMAT};

use crate::items::Mat4;

/// A light the tracer shadows and bounces. The game's own lights map onto
/// these: the three directional model lights (`Lv`/`Lc`), and the stage's
/// point lights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtLight {
    pub kind: RtLightKind,
    /// Linear RGB radiance scale.
    pub color: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RtLightKind {
    /// `to_light` is the unit direction from a surface to the light.
    /// `angular_radius` (radians) is the size of the light's disc: 0 gives
    /// hard shadows, the sun is about 0.0047, a larger value softens them.
    Directional { to_light: [f32; 3], angular_radius: f32 },
    /// The game's point-light falloff, `max(0, 1 - d^2 / range^2)`.
    /// `radius` (world units): a glowing ball of that size, for soft
    /// shadows (the path tracer; 0 = a point, hard shadows).
    Point { position: [f32; 3], range: f32, radius: f32 },
    /// Daylight through an opening ([`relight`]): a glowing disc that
    /// faces `facing` (horizontal); the colour is the sky's radiance.
    Window { position: [f32; 3], facing: [f32; 3], radius: f32 },
}

/// Named presets, in the order a settings menu would list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RtQuality {
    /// No rays. The Original preset, and any GPU without ray tracing.
    #[default]
    Off,
    /// Ray-traced shadows for the key light only, full resolution.
    Shadows,
    /// Shadows for all three lights plus ambient occlusion, traced at half
    /// resolution.
    Medium,
    /// Medium plus bounce light and reflections, half resolution.
    High,
    /// Everything at full resolution.
    Ultra,
}

/// What the tracer does each frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtSettings {
    pub shadows: bool,
    /// How many of the lights (in order) get shadow rays, at most 3.
    pub shadow_lights: u32,
    pub ao: bool,
    pub gi: bool,
    pub reflections: bool,
    /// Feed last frame's bounce light back in at ray hits (further bounces
    /// for free).
    pub multi_bounce: bool,
    /// Trace at half resolution in each direction (a quarter of the rays)
    /// and upsample.
    pub half_res: bool,
    /// Temporal accumulation and spatial filtering. Off gives the raw
    /// one-sample result (tests, and when DLSS Ray Reconstruction takes
    /// over).
    pub denoise: bool,
    /// Ambient occlusion reach, world units.
    pub ao_radius: f32,
    /// Longest ray, world units.
    pub max_distance: f32,
    /// Surfaces rougher than this get no reflection ray.
    pub reflection_max_roughness: f32,
    /// Constant part of the ray-origin offset, world units (a distance-
    /// proportional part is added on top).
    pub bias: f32,
    /// Brightest single sample kept (stops fireflies).
    pub firefly_clamp: f32,
    /// Scale applied to baked vertex light when a ray hits prelit level
    /// geometry.
    pub prelit_gain: f32,
    /// Longest history, frames.
    pub history: f32,
}

impl Default for RtSettings {
    fn default() -> Self {
        RtSettings::preset(RtQuality::High)
    }
}

impl RtSettings {
    pub fn preset(q: RtQuality) -> Self {
        let base = RtSettings {
            shadows: false,
            shadow_lights: 1,
            ao: false,
            gi: false,
            reflections: false,
            multi_bounce: true,
            half_res: false,
            denoise: true,
            ao_radius: 60.0,
            max_distance: 20_000.0,
            reflection_max_roughness: 0.45,
            bias: 0.02,
            firefly_clamp: 8.0,
            prelit_gain: 1.0,
            history: 32.0,
        };
        match q {
            RtQuality::Off => base,
            RtQuality::Shadows => RtSettings { shadows: true, ..base },
            RtQuality::Medium => RtSettings { shadows: true, shadow_lights: 3, ao: true, half_res: true, ..base },
            RtQuality::High => RtSettings { shadows: true, shadow_lights: 3, ao: true, gi: true, reflections: true, half_res: true, ..base },
            RtQuality::Ultra => RtSettings { shadows: true, shadow_lights: 3, ao: true, gi: true, reflections: true, ..base },
        }
    }

    pub fn any(&self) -> bool {
        self.shadows || self.ao || self.gi || self.reflections
    }

    /// Rays cast per full-resolution pixel, at most (for the settings
    /// screen and the performance table): shadow rays, the diffuse ray and
    /// its hit's shadow ray, the reflection ray and its hit's shadow ray.
    pub fn rays_per_pixel(&self, lights: u32) -> f32 {
        let mut n = 0.0;
        if self.shadows {
            n += self.shadow_lights.min(lights).min(3) as f32;
        }
        if self.gi {
            n += 2.0;
        } else if self.ao {
            n += 1.0;
        }
        if self.reflections {
            n += 2.0;
        }
        if self.half_res {
            n / 4.0
        } else {
            n
        }
    }
}

/// Column-major 4x4 inverse (`m[column][row]`, as [`Mat4`] is everywhere in
/// this crate). `None` when the matrix is singular.
pub fn invert(m: &Mat4) -> Option<Mat4> {
    // Work in f64: the game's screen matrix mixes pixel-scale and
    // depth-scale terms.
    let a: [f64; 16] = std::array::from_fn(|i| m[i / 4][i % 4] as f64);
    let mut inv = [0.0f64; 16];
    inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15] + a[9] * a[7] * a[14] + a[13] * a[6] * a[11] - a[13] * a[7] * a[10];
    inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15] - a[8] * a[7] * a[14] - a[12] * a[6] * a[11] + a[12] * a[7] * a[10];
    inv[8] = a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15] + a[8] * a[7] * a[13] + a[12] * a[5] * a[11] - a[12] * a[7] * a[9];
    inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14] - a[8] * a[6] * a[13] - a[12] * a[5] * a[10] + a[12] * a[6] * a[9];
    inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15] - a[9] * a[3] * a[14] - a[13] * a[2] * a[11] + a[13] * a[3] * a[10];
    inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15] + a[8] * a[3] * a[14] + a[12] * a[2] * a[11] - a[12] * a[3] * a[10];
    inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15] - a[8] * a[3] * a[13] - a[12] * a[1] * a[11] + a[12] * a[3] * a[9];
    inv[13] = a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14] + a[8] * a[2] * a[13] + a[12] * a[1] * a[10] - a[12] * a[2] * a[9];
    inv[2] = a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15] + a[5] * a[3] * a[14] + a[13] * a[2] * a[7] - a[13] * a[3] * a[6];
    inv[6] = -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15] - a[4] * a[3] * a[14] - a[12] * a[2] * a[7] + a[12] * a[3] * a[6];
    inv[10] = a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15] + a[4] * a[3] * a[13] + a[12] * a[1] * a[7] - a[12] * a[3] * a[5];
    inv[14] = -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14] - a[4] * a[2] * a[13] - a[12] * a[1] * a[6] + a[12] * a[2] * a[5];
    inv[3] = -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11] - a[5] * a[3] * a[10] - a[9] * a[2] * a[7] + a[9] * a[3] * a[6];
    inv[7] = a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11] + a[4] * a[3] * a[10] + a[8] * a[2] * a[7] - a[8] * a[3] * a[6];
    inv[11] = -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11] - a[4] * a[3] * a[9] - a[8] * a[1] * a[7] + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10] + a[4] * a[2] * a[9] + a[8] * a[1] * a[6] - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..16 {
        out[i / 4][i % 4] = (inv[i] / det) as f32;
    }
    Some(out)
}

/// `a * b` for column-major matrices (apply `b` first).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    out
}

/// `m * v`.
pub fn transform(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|r| (0..4).map(|c| m[c][r] * v[c]).sum())
}

/// The matrix that takes a full-resolution texel `(x, y, depth, 1)` to
/// homogeneous world space, from the matrix the scene was drawn with
/// (`screen_from_world`: world to `(x, y, depth, w)` before the divide, in
/// whatever pixel and depth units that matrix uses) and the scale from
/// those units to texels and depth-buffer values.
///
/// For the game's own camera, `screen_from_world` is `Camera::ws` with the
/// `XYOFFSET` taken off, `texels_per_pixel` is the internal resolution scale
/// and `depth_scale` is [`crate::reference::depth_scale`] for the Z format.
pub fn world_from_pixel(screen_from_world: &Mat4, texels_per_pixel: [f32; 2], depth_scale: f32) -> Option<Mat4> {
    let mut scale = [[0.0f32; 4]; 4];
    scale[0][0] = texels_per_pixel[0];
    scale[1][1] = texels_per_pixel[1];
    scale[2][2] = depth_scale;
    scale[3][3] = 1.0;
    invert(&mul(&scale, screen_from_world))
}

/// The same forward matrix (world to texel and depth), for last frame's
/// camera: `RtFrameInput::prev_pixel_from_world`.
pub fn pixel_from_world(screen_from_world: &Mat4, texels_per_pixel: [f32; 2], depth_scale: f32) -> Mat4 {
    let mut scale = [[0.0f32; 4]; 4];
    scale[0][0] = texels_per_pixel[0];
    scale[1][1] = texels_per_pixel[1];
    scale[2][2] = depth_scale;
    scale[3][3] = 1.0;
    mul(&scale, screen_from_world)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_round_trips() {
        let m: Mat4 = [[320.0, 0.0, 0.0, 0.0], [0.0, -224.0, 0.0, 0.0], [2048.0, 2048.0, 1.0e6, 1.0], [10.0, 20.0, -3.0e7, 5.0]];
        let inv = invert(&m).unwrap();
        let id = mul(&m, &inv);
        for (c, column) in id.iter().enumerate() {
            for (r, &v) in column.iter().enumerate() {
                let want = if c == r { 1.0 } else { 0.0 };
                assert!((v - want).abs() < 1e-3, "[{c}][{r}] = {v}");
            }
        }
        assert!(invert(&[[0.0; 4]; 4]).is_none());
    }

    #[test]
    fn pixel_matrices_are_inverse() {
        let ws: Mat4 = [[300.0, 0.0, 0.0, 0.0], [0.0, 200.0, 0.0, 0.0], [320.0, 224.0, 5.0, 1.0], [0.0, 0.0, 100.0, 0.0]];
        let world = [12.0, -7.0, 40.0, 1.0];
        let fwd = pixel_from_world(&ws, [2.0, 2.0], 0.5);
        let back = world_from_pixel(&ws, [2.0, 2.0], 0.5).unwrap();
        let s = transform(&fwd, world);
        let px = [s[0] / s[3], s[1] / s[3], s[2] / s[3], 1.0];
        let w = transform(&back, px);
        for i in 0..3 {
            assert!((w[i] / w[3] - world[i]).abs() < 1e-2, "{i}: {}", w[i] / w[3]);
        }
    }

    #[test]
    fn presets_scale_ray_counts() {
        assert!(!RtSettings::preset(RtQuality::Off).any());
        assert_eq!(RtSettings::preset(RtQuality::Shadows).rays_per_pixel(3), 1.0);
        assert_eq!(RtSettings::preset(RtQuality::Medium).rays_per_pixel(3), 1.0);
        assert_eq!(RtSettings::preset(RtQuality::High).rays_per_pixel(3), 1.75);
        assert_eq!(RtSettings::preset(RtQuality::Ultra).rays_per_pixel(3), 7.0);
    }
}
