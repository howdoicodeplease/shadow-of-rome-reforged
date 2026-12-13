//! Upscaling and frame generation, designed in from the start.
//!
//! The industry-standard arrangement (DLSS Super Resolution and Frame
//! Generation, FSR 3/4, XeSS), which the plan follows:
//!
//! 1. The 3D scene is drawn at render resolution with a sub-pixel
//!    [`jitter`] that changes every frame, and writes colour, depth and
//!    motion vectors. Effects whose motion the renderer cannot know
//!    (particles, sprites drawn into the scene) go into a reactive mask.
//! 2. The upscaler turns that into output resolution, using history.
//! 3. Post effects run at output resolution (once `System::Post` is
//!    native; until then the game's post passes run before the upscaler).
//! 4. Frame generation takes the post-processed scene *without* UI, plus
//!    depth and motion, and makes the in-between frames.
//! 5. The UI layer (HUD, menus, text, movie frames) is drawn at output
//!    resolution on its own target and composited onto every presented
//!    frame, real and generated. It is never jittered, upscaled or
//!    interpolated, so text stays crisp and menus do not smear.
//!
//! Vendor SDKs (DLSS via Streamline, FSR via the FidelityFX SDK, XeSS) are
//! closed or C++ libraries: they are reached through FFI behind Cargo
//! features, in a crate of their own that may use `unsafe` (wgpu's
//! `as_hal` gives the D3D12/Vulkan resources they need), as the README
//! allows for vendor SDKs. The default build has two pure-Rust options in
//! WGSL: a spatial upscaler (works today, on the GS path too) and a
//! temporal one (needs native scene systems for motion vectors).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Upscaler {
    /// Render at output resolution (today's behaviour).
    #[default]
    Off,
    /// Edge-adaptive spatial upscale and sharpen in WGSL. No history, no
    /// motion vectors; usable before any system is native.
    Spatial,
    /// Built-in temporal upscaler in WGSL (jitter + motion + depth).
    Temporal,
    /// NVIDIA DLSS Super Resolution (feature `dlss`).
    Dlss,
    /// AMD FSR 3.1/4 upscaling (feature `fsr`).
    Fsr,
    /// Intel XeSS (feature `xess`).
    Xess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FrameGen {
    #[default]
    Off,
    /// NVIDIA DLSS Frame Generation (feature `dlss`).
    Dlss,
    /// AMD FSR 3 frame generation (feature `fsr`).
    Fsr,
}

/// What a configuration needs the scene pass to produce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Needs {
    pub jitter: bool,
    pub motion: bool,
    pub depth: bool,
    pub reactive: bool,
    /// The scene without UI, kept separately from the presented picture.
    pub hudless: bool,
}

pub fn needs(up: Upscaler, fg: FrameGen) -> Needs {
    let temporal = matches!(up, Upscaler::Temporal | Upscaler::Dlss | Upscaler::Fsr | Upscaler::Xess);
    let gen = fg != FrameGen::Off;
    Needs {
        jitter: temporal,
        motion: temporal || gen,
        depth: temporal || gen,
        reactive: temporal,
        hudless: gen,
    }
}

/// Element `i` (from 1) of the Halton sequence in base `b`, in [0, 1).
fn halton(mut i: u32, b: u32) -> f32 {
    let (mut f, mut r) = (1.0f32, 0.0f32);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}

/// Jitter phases for a render/output ratio: `8 * ratio²`, the count
/// DLSS and FSR recommend.
pub fn phase_count(render_width: u32, output_width: u32) -> u32 {
    let r = output_width as f32 / render_width.max(1) as f32;
    ((8.0 * r * r).ceil() as u32).max(8)
}

/// This frame's jitter in render pixels, in [-0.5, 0.5), Halton(2, 3).
pub fn jitter(frame: u64, phases: u32) -> [f32; 2] {
    let i = (frame % phases.max(1) as u64) as u32 + 1;
    [halton(i, 2) - 0.5, halton(i, 3) - 0.5]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halton_known_values() {
        assert_eq!(halton(1, 2), 0.5);
        assert_eq!(halton(2, 2), 0.25);
        assert_eq!(halton(3, 2), 0.75);
        assert!((halton(1, 3) - 1.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn jitter_is_sub_pixel_and_cycles() {
        let p = phase_count(1920, 3840);
        assert_eq!(p, 32);
        for f in 0..100 {
            let j = jitter(f, p);
            assert!(j.iter().all(|x| (-0.5..0.5).contains(x)));
            assert_eq!(j, jitter(f + p as u64, p));
        }
        let mean: f32 = (0..p as u64).map(|f| jitter(f, p)[0]).sum::<f32>() / p as f32;
        assert!(mean.abs() < 0.05);
    }

    #[test]
    fn ui_never_needs_history() {
        let n = needs(Upscaler::Spatial, FrameGen::Off);
        assert!(!n.jitter && !n.motion);
        let n = needs(Upscaler::Dlss, FrameGen::Dlss);
        assert!(n.jitter && n.motion && n.depth && n.hudless);
    }
}
