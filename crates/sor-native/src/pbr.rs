//! PBR materials: the data record, where its maps come from, and the CPU
//! specification of the shading maths in `backend/pbr.wgsl`.
//!
//! A material is data, not shader code. The Original preset never reads one:
//! it draws with [`crate::items::Material`] (the GS blend and test state) and
//! stays exact. The Remastered path looks the texture up here and shades with
//! the maps it finds:
//!
//! - **Texture packs** supply maps by file name: `<name>_normal.png`,
//!   `_roughness`, `_metal`, `_ao`, `_height`, `_emissive` next to the albedo
//!   replacement ([`MapKind::split`]). The pack loader hands them over as a
//!   [`MapSet`].
//! - **The enhance step** ([`derive_maps`]) makes a height, normal, roughness
//!   and AO map from the original PS2 albedo when a pack has none, so POM and
//!   ray tracing have something to work with on stock textures.
//!
//! Materials are keyed by the decoded texture's content hash (the same key
//! texture packs use), so a material follows its texture wherever the game
//! draws it.
//!
//! The functions at the bottom ([`brdf`], [`pom`], ...) are the reference
//! the WGSL is tested against (`tests/pbr_gpu.rs`), in the same way
//! [`crate::reference`] specifies the VU1 maths.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// The WGSL shading library (types and functions, no bindings). Prepend it
/// to any shader that shades with these materials.
pub const WGSL: &str = include_str!("backend/pbr.wgsl");

/// One texture map of a material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MapKind {
    Albedo,
    Normal,
    Roughness,
    Metal,
    Ao,
    Height,
    Emissive,
}

impl MapKind {
    pub const ALL: [MapKind; 7] =
        [MapKind::Albedo, MapKind::Normal, MapKind::Roughness, MapKind::Metal, MapKind::Ao, MapKind::Height, MapKind::Emissive];

    /// The file-name suffix a pack uses for this map (none for albedo).
    pub fn suffix(self) -> &'static str {
        match self {
            MapKind::Albedo => "",
            MapKind::Normal => "_normal",
            MapKind::Roughness => "_roughness",
            MapKind::Metal => "_metal",
            MapKind::Ao => "_ao",
            MapKind::Height => "_height",
            MapKind::Emissive => "_emissive",
        }
    }

    /// Splits a file stem into the texture's name and the map it holds:
    /// `"a1b2c3_normal"` is `("a1b2c3", Normal)`, `"a1b2c3"` is
    /// `("a1b2c3", Albedo)`. Case-insensitive; `_metallic`, `_rough`,
    /// `_nrm`, `_disp` and `_emit` are accepted as well.
    pub fn split(stem: &str) -> (&str, MapKind) {
        const NAMES: [(&str, MapKind); 11] = [
            ("_normal", MapKind::Normal),
            ("_nrm", MapKind::Normal),
            ("_roughness", MapKind::Roughness),
            ("_rough", MapKind::Roughness),
            ("_metallic", MapKind::Metal),
            ("_metal", MapKind::Metal),
            ("_ao", MapKind::Ao),
            ("_height", MapKind::Height),
            ("_disp", MapKind::Height),
            ("_emissive", MapKind::Emissive),
            ("_emit", MapKind::Emissive),
        ];
        let lower = stem.to_ascii_lowercase();
        for (suffix, kind) in NAMES {
            if lower.ends_with(suffix) && lower.len() > suffix.len() {
                return (&stem[..stem.len() - suffix.len()], kind);
            }
        }
        (stem, MapKind::Albedo)
    }
}

/// The maps a material has, as texture slots the backend assigned (indices
/// into its material texture table). `None` uses the constant in
/// [`PbrMaterial`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MapSet {
    pub albedo: Option<u32>,
    pub normal: Option<u32>,
    pub roughness: Option<u32>,
    pub metal: Option<u32>,
    pub ao: Option<u32>,
    pub height: Option<u32>,
    pub emissive: Option<u32>,
}

impl MapSet {
    pub fn get(&self, kind: MapKind) -> Option<u32> {
        match kind {
            MapKind::Albedo => self.albedo,
            MapKind::Normal => self.normal,
            MapKind::Roughness => self.roughness,
            MapKind::Metal => self.metal,
            MapKind::Ao => self.ao,
            MapKind::Height => self.height,
            MapKind::Emissive => self.emissive,
        }
    }

    pub fn set(&mut self, kind: MapKind, slot: Option<u32>) {
        *match kind {
            MapKind::Albedo => &mut self.albedo,
            MapKind::Normal => &mut self.normal,
            MapKind::Roughness => &mut self.roughness,
            MapKind::Metal => &mut self.metal,
            MapKind::Ao => &mut self.ao,
            MapKind::Height => &mut self.height,
            MapKind::Emissive => &mut self.emissive,
        } = slot;
    }
}

/// Material flags (`PbrMaterial::flags`, and `flags` in the WGSL record).
pub mod flags {
    /// Alpha-tested (cut-out): rays treat texels under the reference as
    /// holes.
    pub const ALPHA_TEST: u32 = 1 << 0;
    /// Drawn with a PS2 blend mode (glass, fades, effects): skipped by
    /// shadow and AO rays, kept exact by the forward pass.
    pub const BLENDED: u32 = 1 << 1;
    pub const TWO_SIDED: u32 = 1 << 2;
    /// Parallax occlusion mapping on (needs a height map).
    pub const POM: u32 = 1 << 3;
    /// POM also shadows itself along the key light.
    pub const POM_SHADOW: u32 = 1 << 4;
    /// The maps came from the enhance step, not a pack.
    pub const DERIVED: u32 = 1 << 5;
    /// Prelit by the game (stage geometry carries baked vertex light): the
    /// Remastered path divides the baked light out before relighting.
    pub const PRELIT: u32 = 1 << 6;
    /// Emits light (torches, braziers, sky): ray-traced bounce light picks
    /// it up as a source.
    pub const EMISSIVE: u32 = 1 << 7;
}

/// A material record. Scalars multiply the matching map, or stand in for it
/// when there is none.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PbrMaterial {
    /// Linear RGB tint and opacity.
    pub base_color: [f32; 4],
    /// Linear emitted radiance (scene units).
    pub emissive: [f32; 3],
    /// Perceptual roughness, 0 (mirror) to 1.
    pub roughness: f32,
    pub metallic: f32,
    /// Strength of the normal map.
    pub normal_scale: f32,
    /// POM depth as a fraction of one texture tile (0.02 to 0.06 is
    /// typical for stone and sand).
    pub height_scale: f32,
    pub ao_strength: f32,
    pub flags: u32,
    pub maps: MapSet,
}

impl Default for PbrMaterial {
    /// A plain dielectric: what a PS2 surface becomes when nothing is known
    /// about it (rough, non-metal, no maps).
    fn default() -> Self {
        PbrMaterial {
            base_color: [1.0; 4],
            emissive: [0.0; 3],
            roughness: 0.8,
            metallic: 0.0,
            normal_scale: 1.0,
            height_scale: 0.03,
            ao_strength: 1.0,
            flags: 0,
            maps: MapSet::default(),
        }
    }
}

/// Index of a material in the [`MaterialTable`] (and in the GPU table).
/// `MaterialId(0)` is always the default material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct PbrId(pub u32);

/// The record as the shaders read it (`PbrMaterial` in `pbr.wgsl`), 80
/// bytes. Map slots are -1 when absent.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuPbrMaterial {
    pub base_color: [f32; 4],
    pub emissive: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub normal_scale: f32,
    pub height_scale: f32,
    pub ao_strength: f32,
    pub flags: u32,
    pub albedo: i32,
    pub normal: i32,
    pub orm: i32,
    pub height: i32,
    pub emissive_map: i32,
    pub _pad: [u32; 2],
}

impl From<&PbrMaterial> for GpuPbrMaterial {
    fn from(m: &PbrMaterial) -> Self {
        let slot = |s: Option<u32>| s.map_or(-1, |v| v as i32);
        GpuPbrMaterial {
            base_color: m.base_color,
            emissive: m.emissive,
            roughness: m.roughness,
            metallic: m.metallic,
            normal_scale: m.normal_scale,
            height_scale: m.height_scale,
            ao_strength: m.ao_strength,
            flags: m.flags,
            albedo: slot(m.maps.albedo),
            normal: slot(m.maps.normal),
            // Roughness, metal and AO are packed into one texture by the
            // loader (R = AO, G = roughness, B = metal); the slot is the
            // roughness map's.
            orm: slot(m.maps.roughness.or(m.maps.metal).or(m.maps.ao)),
            height: slot(m.maps.height),
            emissive_map: slot(m.maps.emissive),
            _pad: [0; 2],
        }
    }
}

/// All materials of the running game, keyed by texture content hash.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialTable {
    list: Vec<PbrMaterial>,
    by_key: HashMap<u64, PbrId>,
    /// Bumped on every change, so the backend re-uploads only then.
    revision: u64,
}

impl Default for MaterialTable {
    fn default() -> Self {
        MaterialTable { list: vec![PbrMaterial::default()], by_key: HashMap::new(), revision: 1 }
    }
}

impl MaterialTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// The material for a texture, if one was registered.
    pub fn lookup(&self, texture_hash: u64) -> PbrId {
        self.by_key.get(&texture_hash).copied().unwrap_or_default()
    }

    /// Registers or replaces the material for a texture.
    pub fn insert(&mut self, texture_hash: u64, material: PbrMaterial) -> PbrId {
        self.revision += 1;
        if let Some(&id) = self.by_key.get(&texture_hash) {
            self.list[id.0 as usize] = material;
            return id;
        }
        let id = PbrId(self.list.len() as u32);
        self.list.push(material);
        self.by_key.insert(texture_hash, id);
        id
    }

    pub fn get(&self, id: PbrId) -> &PbrMaterial {
        self.list.get(id.0 as usize).unwrap_or(&self.list[0])
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn gpu(&self) -> Vec<GpuPbrMaterial> {
        self.list.iter().map(GpuPbrMaterial::from).collect()
    }
}

// ---------------------------------------------------------------------
// The enhance step: maps from a plain albedo texture.

/// Maps derived from an albedo image. All are `width * height`, row-major,
/// and tile (the filter wraps), because PS2 surface textures tile.
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedMaps {
    pub width: u32,
    pub height: u32,
    /// 0 (deepest) to 1 (highest).
    pub height_map: Vec<f32>,
    /// Tangent-space normals, unit length, +Z out of the surface.
    pub normal: Vec<[f32; 3]>,
    pub roughness: Vec<f32>,
    pub ao: Vec<f32>,
}

/// How strongly [`derive_maps`] reads relief into a texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeriveOptions {
    /// Slope of the normal map (2 is gentle, 8 is strong).
    pub normal_strength: f32,
    /// Roughness of the brightest, flattest areas.
    pub base_roughness: f32,
    /// Extra roughness in dark crevices.
    pub crevice_roughness: f32,
}

impl Default for DeriveOptions {
    fn default() -> Self {
        DeriveOptions { normal_strength: 4.0, base_roughness: 0.62, crevice_roughness: 0.3 }
    }
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Wrapping box blur, separable, `radius` texels.
fn blur(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 {
        return src.to_vec();
    }
    let n = (2 * radius + 1) as f32;
    let mut tmp = vec![0.0; src.len()];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for d in 0..=2 * radius {
                s += src[y * w + (x + w * radius + d - radius) % w];
            }
            tmp[y * w + x] = s / n;
        }
    }
    let mut out = vec![0.0; src.len()];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0.0;
            for d in 0..=2 * radius {
                s += tmp[((y + h * radius + d - radius) % h) * w + x];
            }
            out[y * w + x] = s / n;
        }
    }
    out
}

/// Derives height, normal, roughness and AO from an RGBA8 sRGB albedo.
///
/// The usual photo-to-material heuristic, kept deliberately mild because a
/// PS2 texture has its lighting painted in: luminance is read as height at
/// two scales (fine grain plus broad shape), the normal is the height's
/// Sobel slope, crevices (below their surroundings) are rougher and
/// occluded. Deterministic, so derived maps can be cached by texture hash.
pub fn derive_maps(width: u32, height: u32, rgba: &[u8], opt: DeriveOptions) -> DerivedMaps {
    let (w, h) = (width as usize, height as usize);
    assert_eq!(rgba.len(), w * h * 4, "rgba size");
    let lum: Vec<f32> = rgba
        .chunks_exact(4)
        .map(|p| 0.2126 * srgb_to_linear(p[0]) + 0.7152 * srgb_to_linear(p[1]) + 0.0722 * srgb_to_linear(p[2]))
        .map(f32::sqrt)
        .collect();
    let fine = blur(&lum, w, h, 1);
    let broad = blur(&lum, w, h, (w.min(h) / 16).max(2));
    let wide = blur(&lum, w, h, (w.min(h) / 6).max(3));
    // Height: fine detail around the broad shape, normalised to 0..1.
    let mut hm: Vec<f32> = (0..w * h).map(|i| 0.5 + (fine[i] - broad[i]) * 1.5 + (broad[i] - wide[i]) * 1.0).collect();
    let (lo, hi) = hm.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let span = (hi - lo).max(1e-6);
    // A flat texture stays flat (mid height) instead of amplifying noise.
    let gain = (span / 0.08).min(1.0);
    for v in &mut hm {
        *v = 0.5 + ((*v - lo) / span - 0.5) * gain;
    }
    let at = |x: isize, y: isize| hm[((y.rem_euclid(h as isize)) as usize) * w + (x.rem_euclid(w as isize)) as usize];
    let mut normal = Vec::with_capacity(w * h);
    for y in 0..h as isize {
        for x in 0..w as isize {
            let gx = (at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x - 1, y) + at(x - 1, y + 1));
            let gy = (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x, y - 1) + at(x + 1, y - 1));
            let n = [-gx * opt.normal_strength * 0.25, -gy * opt.normal_strength * 0.25, 1.0];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            normal.push([n[0] / len, n[1] / len, n[2] / len]);
        }
    }
    let hm_broad = blur(&hm, w, h, (w.min(h) / 16).max(2));
    let mut roughness = Vec::with_capacity(w * h);
    let mut ao = Vec::with_capacity(w * h);
    for i in 0..w * h {
        let crevice = ((hm_broad[i] - hm[i]) * 4.0).clamp(0.0, 1.0);
        roughness.push((opt.base_roughness + opt.crevice_roughness * crevice).clamp(0.05, 1.0));
        ao.push(1.0 - 0.6 * crevice);
    }
    DerivedMaps { width, height, height_map: hm, normal, roughness, ao }
}

// ---------------------------------------------------------------------
// Shading reference (pbr.wgsl mirrors these line for line).

pub type V3 = [f32; 3];

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn normalize(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-20);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// The lowest roughness the specular lobe is evaluated at (keeps the GGX
/// peak finite for analytic lights).
pub const MIN_ROUGHNESS: f32 = 0.045;

/// GGX / Trowbridge-Reitz normal distribution, `a` = roughness squared.
pub fn d_ggx(n_dot_h: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    a2 / (std::f32::consts::PI * d * d)
}

/// Height-correlated Smith visibility (Heitz 2014), already divided by
/// `4 NdotL NdotV`.
pub fn v_smith(n_dot_l: f32, n_dot_v: f32, a: f32) -> f32 {
    let a2 = a * a;
    let gv = n_dot_l * (n_dot_v * n_dot_v * (1.0 - a2) + a2).sqrt();
    let gl = n_dot_v * (n_dot_l * n_dot_l * (1.0 - a2) + a2).sqrt();
    0.5 / (gv + gl).max(1e-5)
}

/// Schlick Fresnel.
pub fn f_schlick(f0: V3, v_dot_h: f32) -> V3 {
    let f = (1.0 - v_dot_h).clamp(0.0, 1.0).powi(5);
    [f0[0] + (1.0 - f0[0]) * f, f0[1] + (1.0 - f0[1]) * f, f0[2] + (1.0 - f0[2]) * f]
}

/// Specular colour at normal incidence: 4% for dielectrics, the albedo for
/// metals.
pub fn f0(albedo: V3, metallic: f32) -> V3 {
    [0.04 + (albedo[0] - 0.04) * metallic, 0.04 + (albedo[1] - 0.04) * metallic, 0.04 + (albedo[2] - 0.04) * metallic]
}

/// Reflected radiance per unit light radiance for one light: the
/// Cook-Torrance specular lobe plus Lambert diffuse, times `NdotL`.
/// `n`, `v` (to the eye) and `l` (to the light) are unit vectors.
pub fn brdf(n: V3, v: V3, l: V3, albedo: V3, roughness: f32, metallic: f32) -> V3 {
    let n_dot_l = dot(n, l);
    if n_dot_l <= 0.0 {
        return [0.0; 3];
    }
    let n_dot_v = dot(n, v).abs().max(1e-4);
    let h = normalize(add(v, l));
    let n_dot_h = dot(n, h).clamp(0.0, 1.0);
    let v_dot_h = dot(v, h).clamp(0.0, 1.0);
    let r = roughness.clamp(MIN_ROUGHNESS, 1.0);
    let a = r * r;
    let f0 = f0(albedo, metallic);
    let f = f_schlick(f0, v_dot_h);
    let spec = d_ggx(n_dot_h, a) * v_smith(n_dot_l, n_dot_v, a);
    // Diffuse gets what the specular lobe leaves over for this view angle
    // (its directional albedo), so the two never add up to more than the
    // light that arrived, even at grazing angles.
    let left = env_brdf(f0, r, n_dot_v);
    let kd = (1.0 - metallic) / std::f32::consts::PI;
    let mut out = [0.0; 3];
    for i in 0..3 {
        out[i] = (albedo[i] * kd * (1.0 - left[i]).max(0.0) + f[i] * spec) * n_dot_l;
    }
    out
}

/// Split-sum environment BRDF (Karis' mobile fit): the scale and bias applied
/// to F0 when shading with a prefiltered reflection (ray-traced or probe).
pub fn env_brdf(f0: V3, roughness: f32, n_dot_v: f32) -> V3 {
    let c0 = [-1.0, -0.0275, -0.572, 0.022];
    let c1 = [1.0, 0.0425, 1.04, -0.04];
    let r = [roughness * c0[0] + c1[0], roughness * c0[1] + c1[1], roughness * c0[2] + c1[2], roughness * c0[3] + c1[3]];
    let a004 = (r[0] * r[0]).min((-9.28 * n_dot_v).exp2()) * r[0] + r[1];
    let ab = [-1.04 * a004 + r[2], 1.04 * a004 + r[3]];
    [f0[0] * ab[0] + ab[1], f0[1] * ab[0] + ab[1], f0[2] * ab[0] + ab[1]]
}

/// The world-space normal for a tangent-space normal-map sample `t` (unit,
/// +Z out), given the interpolated normal, tangent and handedness
/// (MikkTSpace convention: bitangent = sign * cross(n, t)).
pub fn perturb_normal(n: V3, tangent: V3, sign: f32, t: V3, strength: f32) -> V3 {
    let b = scale(cross(n, tangent), sign);
    let ts = normalize([t[0] * strength, t[1] * strength, t[2]]);
    normalize(add(add(scale(tangent, ts[0]), scale(b, ts[1])), scale(n, ts[2])))
}

/// Result of a parallax march.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parallax {
    /// Where the view ray meets the height field.
    pub uv: [f32; 2],
    /// How far below the surface, 0 (top) to 1 (deepest), for the pixel
    /// depth offset.
    pub depth: f32,
}

/// How many steps a parallax march takes: more at grazing angles, fewer
/// head-on and far away (`distance_fade` 1 near, 0 where POM fades out).
pub fn pom_steps(view_z: f32, distance_fade: f32) -> u32 {
    let grazing = 1.0 - view_z.clamp(0.0, 1.0);
    let n = 8.0 + 24.0 * grazing;
    (n * distance_fade.clamp(0.25, 1.0)).round().max(4.0) as u32
}

/// Parallax occlusion mapping: marches the view ray through the height
/// field in `steps` layers, then interpolates between the last two.
/// `view_ts` is the unit vector from the surface to the eye in tangent
/// space; `height(u, v)` returns 0..1 with 1 at the surface.
pub fn pom(height: &dyn Fn(f32, f32) -> f32, uv: [f32; 2], view_ts: V3, height_scale: f32, steps: u32) -> Parallax {
    let vz = view_ts[2].max(0.05);
    // Total UV shift from the top of the relief to the bottom.
    let shift = [-view_ts[0] / vz * height_scale, -view_ts[1] / vz * height_scale];
    let layer = 1.0 / steps as f32;
    let mut depth = 0.0;
    let mut cur = uv;
    let mut surface = 1.0 - height(cur[0], cur[1]);
    let mut prev_depth = 0.0;
    let mut prev_surface = surface;
    let mut i = 0;
    while i < steps && depth < surface {
        prev_depth = depth;
        prev_surface = surface;
        depth += layer;
        cur = [uv[0] + shift[0] * depth, uv[1] + shift[1] * depth];
        surface = 1.0 - height(cur[0], cur[1]);
        i += 1;
    }
    // Linear interpolation between the last point above and the first below.
    let after = surface - depth;
    let before = prev_surface - prev_depth;
    let denom = before - after;
    let t = if denom.abs() > 1e-6 { (before / denom).clamp(0.0, 1.0) } else { 1.0 };
    let d = prev_depth + (depth - prev_depth) * t;
    Parallax { uv: [uv[0] + shift[0] * d, uv[1] + shift[1] * d], depth: d }
}

/// Soft self-shadow for POM: marches from the displaced point toward the
/// light (`light_ts`, unit, tangent space) and returns visibility 0..1.
pub fn pom_shadow(height: &dyn Fn(f32, f32) -> f32, hit: Parallax, light_ts: V3, height_scale: f32, steps: u32) -> f32 {
    if light_ts[2] <= 0.0 {
        return 0.0;
    }
    let lz = light_ts[2].max(0.05);
    let shift = [light_ts[0] / lz * height_scale, light_ts[1] / lz * height_scale];
    let start = hit.depth;
    let mut vis: f32 = 1.0;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let d = start * (1.0 - t);
        let uv = [hit.uv[0] + shift[0] * (start - d), hit.uv[1] + shift[1] * (start - d)];
        let surface = 1.0 - height(uv[0], uv[1]);
        // How far the relief rises above the ray here, softened by distance.
        let block = (d - surface) * (1.0 - t) * 12.0;
        vis = vis.min(1.0 - block.clamp(0.0, 1.0));
    }
    vis
}

/// Octahedral encoding of a unit vector into 0..1 (the prepass's normal
/// format).
pub fn oct_encode(n: V3) -> [f32; 2] {
    let s = n[0].abs() + n[1].abs() + n[2].abs();
    let (mut x, mut y) = (n[0] / s, n[1] / s);
    if n[2] < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    [x * 0.5 + 0.5, y * 0.5 + 0.5]
}

pub fn oct_decode(e: [f32; 2]) -> V3 {
    let (x, y) = (e[0] * 2.0 - 1.0, e[1] * 2.0 - 1.0);
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    normalize([x + if x >= 0.0 { -t } else { t }, y + if y >= 0.0 { -t } else { t }, z])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffixes() {
        assert_eq!(MapKind::split("00a1b2c3"), ("00a1b2c3", MapKind::Albedo));
        assert_eq!(MapKind::split("00a1b2c3_normal"), ("00a1b2c3", MapKind::Normal));
        assert_eq!(MapKind::split("Sand_Height"), ("Sand", MapKind::Height));
        assert_eq!(MapKind::split("wall_metallic"), ("wall", MapKind::Metal));
        assert_eq!(MapKind::split("_ao"), ("_ao", MapKind::Albedo));
        for k in MapKind::ALL {
            assert_eq!(MapKind::split(&format!("x{}", k.suffix())), ("x", k));
        }
    }

    #[test]
    fn table_keys_by_hash() {
        let mut t = MaterialTable::new();
        assert_eq!(t.lookup(7), PbrId(0));
        let id = t.insert(7, PbrMaterial { roughness: 0.2, ..Default::default() });
        assert_eq!(id, PbrId(1));
        assert_eq!(t.lookup(7), id);
        let again = t.insert(7, PbrMaterial { roughness: 0.3, ..Default::default() });
        assert_eq!(again, id);
        assert_eq!(t.get(id).roughness, 0.3);
        assert_eq!(t.gpu().len(), 2);
        assert_eq!(std::mem::size_of::<GpuPbrMaterial>(), 80);
    }

    /// Fibonacci sphere directions on the upper hemisphere, with weights.
    fn hemisphere(n: usize) -> Vec<V3> {
        (0..n)
            .map(|i| {
                let z = (i as f32 + 0.5) / n as f32;
                let r = (1.0 - z * z).sqrt();
                let phi = i as f32 * 2.399_963_1;
                [r * phi.cos(), r * phi.sin(), z]
            })
            .collect()
    }

    /// White furnace: a white surface must not reflect more light than it
    /// receives, at any roughness or view angle, and a rough dielectric
    /// must reflect most of it.
    #[test]
    fn energy_is_conserved() {
        let dirs = hemisphere(200_000);
        let dw = 2.0 * std::f32::consts::PI / dirs.len() as f32;
        let n = [0.0, 0.0, 1.0];
        for &rough in &[0.3, 0.5, 0.8, 1.0] {
            for &vz in &[0.2f32, 0.5, 0.8, 1.0] {
                let v = [(1.0 - vz * vz).sqrt(), 0.0, vz];
                for &metal in &[0.0, 1.0] {
                    let sum: f32 = dirs.iter().map(|&l| brdf(n, v, l, [1.0; 3], rough, metal)[0] * dw).sum();
                    assert!(sum <= 1.03, "roughness {rough} vz {vz} metal {metal}: reflects {sum}");
                    if metal == 0.0 {
                        assert!(sum > 0.75, "roughness {rough} vz {vz}: dielectric lost too much ({sum})");
                    }
                }
            }
        }
    }

    #[test]
    fn brdf_is_reciprocal_in_the_lobe() {
        let n = [0.0, 0.0, 1.0];
        let a = normalize([0.3, 0.1, 0.8]);
        let b = normalize([-0.5, 0.2, 0.6]);
        // f(v, l) = f(l, v) once the NdotL factor is removed (metals only:
        // the diffuse Fresnel term is the usual non-reciprocal shortcut).
        let fab = brdf(n, a, b, [0.9, 0.6, 0.2], 0.4, 1.0)[0] / b[2];
        let fba = brdf(n, b, a, [0.9, 0.6, 0.2], 0.4, 1.0)[0] / a[2];
        assert!((fab - fba).abs() < 1e-4 * fab.max(1.0), "{fab} vs {fba}");
    }

    #[test]
    fn octahedral_round_trips() {
        for d in hemisphere(500).into_iter().flat_map(|d| [d, [d[0], d[1], -d[2]]]) {
            let back = oct_decode(oct_encode(d));
            assert!(dot(d, back) > 0.9999, "{d:?} -> {back:?}");
        }
    }

    #[test]
    fn normal_map_follows_tangent_frame() {
        let n = [0.0, 1.0, 0.0];
        let t = [1.0, 0.0, 0.0];
        // A flat sample leaves the normal alone.
        assert_eq!(perturb_normal(n, t, 1.0, [0.0, 0.0, 1.0], 1.0), n);
        // Leaning along +T leans the normal along the tangent.
        let leaned = perturb_normal(n, t, 1.0, normalize([0.5, 0.0, 1.0]), 1.0);
        assert!(leaned[0] > 0.3 && leaned[1] > 0.8 && leaned[2].abs() < 1e-6);
        // Handedness flips the bitangent.
        let up = perturb_normal(n, t, 1.0, normalize([0.0, 0.5, 1.0]), 1.0);
        let down = perturb_normal(n, t, -1.0, normalize([0.0, 0.5, 1.0]), 1.0);
        assert!((up[2] + down[2]).abs() < 1e-6 && up[2].abs() > 0.3);
    }

    #[test]
    fn pom_finds_the_step() {
        // A groove along v: low for 0.4 < u < 0.6, high elsewhere.
        let groove = |u: f32, _v: f32| if (0.4..0.6).contains(&u.rem_euclid(1.0)) { 0.0 } else { 1.0 };
        // Looking straight down nothing moves.
        let flat = pom(&groove, [0.2, 0.5], [0.0, 0.0, 1.0], 0.1, 16);
        assert_eq!(flat.uv, [0.2, 0.5]);
        assert_eq!(flat.depth, 0.0);
        // Inside the groove, straight down: full depth, same uv.
        let bottom = pom(&groove, [0.5, 0.5], [0.0, 0.0, 1.0], 0.1, 16);
        assert!((bottom.depth - 1.0).abs() < 1e-5);
        // Looking from +u into the groove near its far wall: the ray enters
        // at u = 0.41, travels toward -u and hits the wall at 0.4 before the
        // floor.
        let v = normalize([1.0, 0.0, 1.0]);
        let wall = pom(&groove, [0.41, 0.5], v, 0.1, 64);
        assert!(wall.depth < 0.35, "hit the wall early, depth {}", wall.depth);
        assert!(wall.uv[0] <= 0.41 && wall.uv[0] > 0.38);
        // And from the middle it reaches the floor.
        let floor = pom(&groove, [0.55, 0.5], v, 0.1, 64);
        assert!((floor.depth - 1.0).abs() < 0.02);
        assert!((floor.uv[0] - 0.45).abs() < 0.01);
    }

    #[test]
    fn pom_shadow_darkens_behind_a_ridge() {
        let groove = |u: f32, _v: f32| if (0.4..0.6).contains(&u.rem_euclid(1.0)) { 0.0 } else { 1.0 };
        let hit = Parallax { uv: [0.42, 0.5], depth: 1.0 };
        // Light from -u, low: the wall at 0.4 shadows the floor next to it.
        let lit = pom_shadow(&groove, hit, normalize([1.0, 0.0, 1.0]), 0.1, 16);
        let shadowed = pom_shadow(&groove, hit, normalize([-1.0, 0.0, 0.3]), 0.1, 16);
        assert!(lit > 0.9, "{lit}");
        assert!(shadowed < 0.3, "{shadowed}");
        assert_eq!(pom_shadow(&groove, hit, [0.0, 0.0, -1.0], 0.1, 16), 0.0);
    }

    #[test]
    fn derived_maps_read_relief() {
        // Bright tiles with dark mortar lines every 8 texels.
        let (w, h) = (32u32, 32u32);
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let mortar = x % 8 == 0 || y % 8 == 0;
                let c = if mortar { 40 } else { 190 };
                rgba.extend_from_slice(&[c, c, c, 255]);
            }
        }
        let m = derive_maps(w, h, &rgba, DeriveOptions::default());
        let i = |x: u32, y: u32| (y * w + x) as usize;
        // Mortar is lower, rougher and more occluded than the tile centre.
        assert!(m.height_map[i(8, 12)] < m.height_map[i(12, 12)] - 0.2);
        assert!(m.roughness[i(8, 12)] > m.roughness[i(12, 12)]);
        assert!(m.ao[i(8, 12)] < m.ao[i(12, 12)]);
        // The normal at the tile's left edge leans toward the mortar (-x),
        // at its right edge toward +x, and the centre is flat.
        assert!(m.normal[i(9, 12)][0] < -0.1, "{:?}", m.normal[i(9, 12)]);
        assert!(m.normal[i(15, 12)][0] > 0.1, "{:?}", m.normal[i(15, 12)]);
        assert!(m.normal[i(12, 12)][2] > 0.99);
        for n in &m.normal {
            assert!((dot(*n, *n) - 1.0).abs() < 1e-4);
        }
        // A flat texture gives flat maps.
        let flat = derive_maps(8, 8, &[128u8; 8 * 8 * 4], DeriveOptions::default());
        assert!(flat.normal.iter().all(|n| n[2] > 0.999));
        assert!(flat.height_map.iter().all(|&v| (v - 0.5).abs() < 1e-3));
    }
}
