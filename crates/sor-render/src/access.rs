//! Comfort, accessibility and photo-mode switches the host sets at any
//! time (`reforged` F1 > Extras), read where the picture is presented and
//! where in-between frames are redrawn. All off by default; off leaves
//! every picture exactly as before.
//!
//! - Colour filter: a daltonize step (Machado 2009 simulation, error moved
//!   into the channels the viewer still tells apart) on the presented
//!   picture, HUD included.
//! - Hide HUD: the HUD layer is left out at present (photo mode). Works
//!   when the HUD has its own layer (native HUD, tone mapping, upscaling).
//! - Crosshair: a small mark drawn over the middle of the picture.
//! - Photo camera: a world-space camera move applied to every native 3D
//!   item when a frame is redrawn (`Renderer::photo_frame`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;

/// Colour filters, in ini order.
pub const COLOUR_FILTERS: [&str; 5] = [
    "off",
    "protanopia",
    "deuteranopia",
    "tritanopia",
    "greyscale",
];

static FILTER: AtomicU8 = AtomicU8::new(0);
static STRENGTH: AtomicU32 = AtomicU32::new(0x3f80_0000);
static HIDE_HUD: AtomicBool = AtomicBool::new(false);
/// HUD size (f32 bits), 1 = as drawn; see `wide::Layout::hud_scale`.
static HUD_SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);
/// Crosshair: style + 8 * colour + 64 * size (0 = none), see `present.wgsl`.
static CROSSHAIR: AtomicU32 = AtomicU32::new(0);
/// Photo look: saturation, contrast, brightness, vignette (1, 1, 0, 0 = as is).
static LOOK: Mutex<[f32; 4]> = Mutex::new([1.0, 1.0, 0.0, 0.0]);
static PHOTO_CAM: Mutex<Option<Mat4>> = Mutex::new(None);

pub type Mat4 = [[f32; 4]; 4];

const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Screen effects that need the game's own camera or last picture.
pub(crate) fn ghosting_effect(e: &sor_native::items::PostEffect) -> bool {
    ghosting(e)
}

fn ghosting(e: &sor_native::items::PostEffect) -> bool {
    use sor_native::items::PostEffect as P;
    let id = std::env::var("SOR_PHOTO_SKIP").ok();
    if let (Some(list), P::Id(n)) = (id.as_deref(), e) {
        return list
            .split(',')
            .any(|x| x.trim().parse::<u8>().ok() == Some(*n));
    }
    matches!(e, P::Id(6) | P::Id(14) | P::CrossFade { .. } | P::LensFlare)
}

/// Sets the colour filter (index into [`COLOUR_FILTERS`]) and its
/// strength (0..1).
pub fn set_colour_filter(mode: u8, strength: f32) {
    FILTER.store(mode.min(COLOUR_FILTERS.len() as u8 - 1), Ordering::Relaxed);
    STRENGTH.store(strength.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// Leaves the HUD layer out of the presented picture.
pub fn set_hide_hud(on: bool) {
    HIDE_HUD.store(on, Ordering::Relaxed);
}

/// Whether the HUD is hidden (hudless option, photo mode).
pub fn hud_hidden() -> bool {
    HIDE_HUD.load(Ordering::Relaxed)
}

/// HUD size: the pieces at the screen's corners (health, crowd meter,
/// weapon) drawn this much bigger or smaller about their corner, 1 = as the
/// game drew them. Works on a widescreen picture (the HUD's 2D reshaping).
pub fn set_hud_scale(s: f32) {
    HUD_SCALE.store(s.clamp(0.5, 2.0).to_bits(), Ordering::Relaxed);
}

pub(crate) fn hud_scale() -> f32 {
    f32::from_bits(HUD_SCALE.load(Ordering::Relaxed))
}

/// Draws a crosshair in the middle of the presented picture: `style`
/// 0 none, 1 dot, 2 cross, 3 circle; `colour` 0 white, 1 green, 2 red,
/// 3 yellow, 4 cyan; `size` 0 small, 1 medium, 2 large.
pub fn set_crosshair(style: u8, colour: u8, size: u8) {
    let v = if style == 0 { 0 } else { u32::from(style.min(3)) + 8 * u32::from(colour.min(4)) + 64 * u32::from(size.min(2)) };
    CROSSHAIR.store(v, Ordering::Relaxed);
}

/// Photo mode's look: saturation (0..2), contrast (0.5..1.5), brightness
/// (-0.5..0.5), vignette (0..1).
pub fn set_photo_look(look: [f32; 4]) {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = look;
}

/// Photo mode's camera move: world-space matrix G (column-major) the
/// camera is moved by; every native 3D item is drawn with `W * G^-1`.
/// `None`: the game's camera.
pub fn set_photo_camera(inv_move: Option<Mat4>) {
    *PHOTO_CAM.lock().unwrap_or_else(|e| e.into_inner()) = inv_move;
}

pub(crate) fn photo_camera() -> Option<Mat4> {
    *PHOTO_CAM.lock().unwrap_or_else(|e| e.into_inner())
}

/// The present pass's `filt` and `look` fields: (mode, strength, hide HUD, crosshair)
/// and the photo look.
pub(crate) fn present_fields() -> ([f32; 4], [f32; 4]) {
    let m = FILTER.load(Ordering::Relaxed) as f32;
    let s = f32::from_bits(STRENGTH.load(Ordering::Relaxed));
    let h = HIDE_HUD.load(Ordering::Relaxed) as u32 as f32;
    let x = CROSSHAIR.load(Ordering::Relaxed) as f32;
    let look = *LOOK.lock().unwrap_or_else(|e| e.into_inner());
    ([m, s, h, x], look)
}

/// `a * b`, column-major (`m[column][row]`).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = (0..4).map(|k| a[k][r] as f64 * b[c][k] as f64).sum::<f64>() as f32;
        }
    }
    out
}

/// The eye, forward and right of a world -> screen matrix (screen y down),
/// for steering a free camera from the game's.
pub fn camera_axes(ws: &Mat4) -> Option<([f32; 3], [f32; 3], [f32; 3])> {
    let eye = crate::photo::eye_of(ws)?;
    // Forward: the w row (depth grows along it); right: the x row minus
    // its share along forward.
    let w = [ws[0][3], ws[1][3], ws[2][3]];
    let x = [ws[0][0], ws[1][0], ws[2][0]];
    let n = |a: [f32; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        (l > 1e-20).then(|| [a[0] / l, a[1] / l, a[2] / l])
    };
    let f = n(w)?;
    let d = x[0] * f[0] + x[1] * f[1] + x[2] * f[2];
    let r = n([x[0] - d * f[0], x[1] - d * f[1], x[2] - d * f[2]])?;
    Some((eye, f, r))
}

/// The scene camera (Ws, Wc) of the frame photo mode froze on, from the
/// first character or level part redrawn after [`clear_camera`].
static FROZEN: Mutex<Option<(Mat4, Mat4)>> = Mutex::new(None);

/// The game's world -> screen matrix of the frozen frame, for the host to
/// steer its free camera from.
pub fn frozen_camera() -> Option<Mat4> {
    FROZEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(|c| c.0)
}

/// Forgets the frozen camera (photo mode left, or a new freeze).
pub fn clear_camera() {
    *FROZEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// `a^-1`.
pub fn invert(m: &Mat4) -> Option<Mat4> {
    crate::photo::m4::invert(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_of_a_simple_camera() {
        // Screen = perspective looking down +z from (0, 0, -10).
        let ws: Mat4 = [
            [100.0, 0.0, 0.0, 0.0],
            [0.0, 100.0, 0.0, 0.0],
            [320.0, 240.0, 1.0, 1.0],
            [3200.0, 2400.0, 10.0, 10.0],
        ];
        let (eye, f, r) = camera_axes(&ws).unwrap();
        assert!((eye[2] + 10.0).abs() < 1e-3 && eye[0].abs() < 1e-3);
        assert!((f[2] - 1.0).abs() < 1e-5);
        assert!((r[0] - 1.0).abs() < 1e-5);
    }
}

/// Moves every native 3D item's camera by the photo camera (none set:
/// the item as it is). A draw's matrix is the scene camera W times its own
/// (W M: flattening for shadow casters, none for most), so the free
/// camera's W G^-1 M is (W G^-1 W^-1) times the draw's. Screen-space
/// effects stay where the game put them.
pub(crate) fn photo_move(item: sor_native::Item) -> sor_native::Item {
    use sor_native::Item;
    let Some(g) = photo_camera() else { return item };
    let moved = g != IDENTITY;
    {
        let mut f = FROZEN.lock().unwrap_or_else(|e| e.into_inner());
        if f.is_none() {
            let cam = match &item {
                Item::Models(s) => s.draws.first().map(|d| d.camera),
                Item::Model(d) => Some(d.camera),
                Item::Stage(s) => s.draws.first().map(|d| d.camera),
                _ => None,
            };
            *f = cam.map(|c| (c.ws, c.wc));
        }
    }
    let Some((ws, wc)) = *FROZEN.lock().unwrap_or_else(|e| e.into_inner()) else {
        return item;
    };
    let (Some(is), Some(ic)) = (invert(&ws), invert(&wc)) else {
        return item;
    };
    let ls = mul(&mul(&ws, &g), &is);
    let lc = mul(&mul(&wc, &g), &ic);
    let mv = |c: &mut sor_native::items::Camera| {
        c.ws = mul(&ls, &c.ws);
        c.wc = mul(&lc, &c.wc);
    };
    match item {
        Item::Models(mut s) => {
            for d in &mut s.draws {
                mv(&mut d.camera);
            }
            Item::Models(s)
        }
        Item::Model(mut d) => {
            mv(&mut d.camera);
            Item::Model(d)
        }
        Item::Stage(mut s) => {
            for d in &mut s.draws {
                mv(&mut d.camera);
            }
            Item::Stage(s)
        }
        Item::Fx(mut s) => {
            for d in &mut s.draws {
                if !matches!(d, sor_native::fx::FxDraw::Screen(_)) {
                    mv(d.camera_mut());
                }
            }
            Item::Fx(s)
        }
        Item::Shadows(mut s) => {
            for c in &mut s.casters {
                mv(&mut c.draw.camera);
                if let Some(cam) = c.scene.as_mut() {
                    mv(cam);
                }
            }
            Item::Shadows(s)
        }
        // Effects that blend in the last picture (anti-flicker, cross
        // fades) or place things where the game's camera saw them (lens
        // flare) would leave a ghost of the old view: left out while the
        // camera is moved.
        Item::Post(mut p) if moved && ghosting(&p.effect) => {
            p.draw = false;
            Item::Post(p)
        }
        other => other,
    }
}

/// A free camera steered from the game's (photo mode).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeCamera {
    /// The game's eye, forward, right (level) and the world's up.
    pub eye: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Rotation by `angle` around unit `axis` (3x3, columns).
fn rot3(axis: [f32; 3], angle: f32) -> [[f32; 3]; 3] {
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    let [x, y, z] = axis;
    [
        [t * x * x + c, t * x * y + s * z, t * x * z - s * y],
        [t * x * y - s * z, t * y * y + c, t * y * z + s * x],
        [t * x * z + s * y, t * y * z - s * x, t * z * z + c],
    ]
}
fn mul33(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    std::array::from_fn(|c| std::array::from_fn(|r| (0..3).map(|k| a[k][r] * b[c][k]).sum()))
}
fn apply33(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| (0..3).map(|c| m[c][r] * v[c]).sum())
}

impl FreeCamera {
    /// From the game's world -> screen matrix (screen y down).
    pub fn from_screen(ws: &Mat4) -> Option<FreeCamera> {
        let (eye, f, r) = camera_axes(ws)?;
        let yv = [ws[0][1], ws[1][1], ws[2][1]];
        let down = add3(yv, scale3(f, -dot3(yv, f)));
        let up = if down[1] > 0.0 {
            [0.0, -1.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let flat = add3(r, scale3(up, -dot3(r, up)));
        let l = dot3(flat, flat).sqrt();
        let right = if l > 1e-4 { scale3(flat, 1.0 / l) } else { r };
        Some(FreeCamera {
            eye,
            forward: f,
            right,
            up,
        })
    }

    /// The rotation for `yaw` (around up) and `pitch` (around right).
    pub fn rotation(&self, yaw: f32, pitch: f32) -> [[f32; 3]; 3] {
        mul33(&rot3(self.up, yaw), &rot3(self.right, pitch))
    }

    /// Forward and right after turning.
    pub fn axes(&self, yaw: f32, pitch: f32) -> ([f32; 3], [f32; 3]) {
        let r = self.rotation(yaw, pitch);
        (apply33(&r, self.forward), apply33(&r, self.right))
    }

    /// G^-1 for [`set_photo_camera`]: the camera moved by `pos` and turned
    /// by `yaw` / `pitch`, G = T(eye + pos) R T(-eye), so
    /// G^-1 x = eye + R^T (x - eye - pos).
    pub fn inverse_move(&self, pos: [f32; 3], yaw: f32, pitch: f32) -> Mat4 {
        let r = self.rotation(yaw, pitch);
        let rt: [[f32; 3]; 3] = std::array::from_fn(|c| std::array::from_fn(|k| r[k][c]));
        let p = add3(self.eye, pos);
        let t = add3(self.eye, scale3(apply33(&rt, p), -1.0));
        [
            [rt[0][0], rt[0][1], rt[0][2], 0.0],
            [rt[1][0], rt[1][1], rt[1][2], 0.0],
            [rt[2][0], rt[2][1], rt[2][2], 0.0],
            [t[0], t[1], t[2], 1.0],
        ]
    }
}

/// `SOR_PHOTO_CAM=yaw,pitch,forward,right,up` (degrees, game units) for
/// headless tests: the free camera's pose relative to the game's.
pub fn photo_env() -> Option<[f32; 5]> {
    let v = std::env::var("SOR_PHOTO_CAM").ok()?;
    let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (n.len() == 5).then(|| [n[0], n[1], n[2], n[3], n[4]])
}
