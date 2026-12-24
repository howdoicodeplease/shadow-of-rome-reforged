//! Volumetric light and cloud shadows on the native 3D (F1 > Display >
//! Light and colour), each opt-in:
//!
//! - **Volumetric light**: fog that thickens near the ground, lit by the
//!   sun with shadows falling through it, so light shafts come from behind
//!   pillars, walls and people. A half-size march along each view ray
//!   (jittered steps, depth-aware upsample). The sun's visibility in the
//!   air comes from ray tracing when it ran this frame
//!   (`Renderer::rt_volume_shadow`: shadow rays against the whole scene),
//!   else from a screen-space march through the depth buffer toward the
//!   sun.
//! - **Cloud shadows**: slow-moving patches of shade on the ground and
//!   walls outdoors, and the same clouds dimming the sun in the fog. With
//!   the physical sky on, these are the sky's own clouds
//!   (`clouds_common.wgsl`, `Renderer::cloud_params`); otherwise a cloud
//!   noise of this pass.
//!
//! Runs inside `world_fx_run` (`ground.rs`) after the ground effects,
//! reusing its view and scratch images. Off draws nothing.
//!
//! Environment: `SOR_VOLUME=off|light|medium|heavy`,
//! `SOR_CLOUD_SHADOWS=0|1`, `SOR_VOLUME_VIEW=fog|clouds` (debug),
//! `SOR_VOLUME_TUNE=k=v,..` (density, base, falloff, dist, sun, steps,
//! coverage, scale, wind, strength), `SOR_VOLUME_RT=0` (screen-space
//! shadows even with ray tracing).

use sor_native_rhi::fs::FsShader;

use crate::ground::{View, WorldFx, SKY_DIST};
use crate::photo::{self, Hook, Layouts};
use crate::Renderer;

/// Volumetric light levels, in ini order.
pub const VOLUME_LEVELS: [&str; 4] = ["off", "light", "medium", "heavy"];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct VolumeU {
    world_from_pixel: [[f32; 4]; 4],
    pixel_from_world: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    sun_col: [f32; 4],
    size: [f32; 4],
    fog: [f32; 4],
    march: [f32; 4],
    cloud: [f32; 4],
    cloud2: [f32; 4],
    clouds: [[f32; 4]; 3],
    /// x: cloud shadows from the quarter-size map (1) or per pixel (0).
    extra: [f32; 4],
}

/// Volume state between frames.
#[derive(Default)]
pub(crate) struct Volume {
    /// Half-size march result, ray-traced visibility (R32Float), 1x1 dummy.
    sized: Option<(u32, u32, gpu::Texture, gpu::Texture)>,
    dummy: Option<gpu::Texture>,
    layouts: Layouts,
    frame: u32,
    start: Option<std::time::Instant>,
    warned: bool,
    /// The fog's floor height (along up), held in the world: from the
    /// game's footsteps, else set once below the eye and kept until the
    /// camera cuts elsewhere, so moving the camera never moves the fog.
    floor: Option<f32>,
    /// Quarter-size cloud shadow map (sun light through the clouds, r).
    cloud_map: Option<(u32, u32, gpu::Texture)>,
    floor_eye: [f32; 3],
}

fn tune(name: &str) -> Option<f32> {
    let v = sor_fast::env::var("SOR_VOLUME_TUNE").ok()?;
    v.split(',').find_map(|kv| {
        let (k, x) = kv.split_once('=')?;
        (k.trim() == name).then(|| x.trim().parse().ok()).flatten()
    })
}

fn storage_image(device: &gpu::Device, label: &str, w: u32, h: u32) -> gpu::Texture {
    device.create_texture(&gpu::TextureDescriptor {
        label: Some(label),
        size: gpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: gpu::TextureFormat::R32Float,
        usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::STORAGE_BINDING | gpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Renderer {
    /// Volumetric light and cloud shadows into the frame buffer `v`.
    pub(crate) fn volume_run(&mut self, enc: &mut gpu::CommandEncoder, v: &View, fx: &WorldFx) {
        let device = self.device.clone();
        // March (and its ray-traced sun visibility) at a quarter of the
        // frame's width and height: fog and shafts are soft, and the
        // depth-aware upsample keeps edges. At 4K the half size cost about
        // 7 ms (Very High). `SOR_VOLUME_DIV=2`: half size (old).
        static DIV: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let div = *DIV.get_or_init(|| std::env::var("SOR_VOLUME_DIV").ok().and_then(|x| x.parse::<u32>().ok()).unwrap_or(4).clamp(1, 8));
        // Below 1080p keep the half size (a quarter of a small frame is coarse).
        let div = if v.h < 1400 { div.min(2) } else { div };
        let (hw, hh) = ((v.w / div).max(1), (v.h / div).max(1));
        if self.volume.sized.as_ref().is_none_or(|s| s.0 != hw || s.1 != hh) {
            self.volume.sized = Some((hw, hh, photo::image(&device, "volume march", hw, hh, photo::FORMAT), storage_image(&device, "volume rt shadow", hw, hh)));
        }
        if self.volume.dummy.is_none() {
            self.volume.dummy = Some(photo::image(&device, "volume dummy", 1, 1, photo::FORMAT));
        }
        let start = *self.volume.start.get_or_insert_with(std::time::Instant::now);
        let secs = start.elapsed().as_secs_f32() % 3600.0;
        self.volume.frame = self.volume.frame.wrapping_add(1);
        let level = fx.volume.min(3);
        let strength = [0.0, 0.5, 1.0, 1.6][level as usize];
        let steps = tune("steps").unwrap_or([0.0, 20.0, 28.0, 36.0][level as usize]).clamp(4.0, 96.0);

        // Ray-traced sun visibility along each view ray, when ray tracing ran.
        let mut rt = false;
        if level > 0 && v.sun.is_some() && sor_fast::env::var("SOR_VOLUME_RT").map_or(true, |x| x != "0") {
            let (_, _, _, vis) = self.volume.sized.as_ref().expect("made above");
            let vis = vis.clone();
            let vis_view = photo::view(&vis);
            rt = self.rt_volume_shadow(enc, &vis, &vis_view, (steps as u32).min(32), self.volume.frame);
        }

        let mut u = VolumeU {
            world_from_pixel: v.wfp,
            pixel_from_world: v.pfw,
            eye: [v.eye[0], v.eye[1], v.eye[2], v.up],
            size: [v.w as f32, v.h as f32, secs, self.volume.frame as f32],
            ..Default::default()
        };
        u.sun_col[3] = SKY_DIST;
        if let Some((d, c)) = v.sun {
            u.sun = [d[0], d[1], d[2], 1.0];
            u.sun_col = [c[0], c[1], c[2], SKY_DIST];
        }
        let density = tune("density").unwrap_or(1.0 / 14000.0) * strength;
        // Floor of the fog layer, fixed in the world (not the eye's height).
        let eye_h = v.eye[1] * v.up;
        let moved = {
            let d = [v.eye[0] - self.volume.floor_eye[0], v.eye[2] - self.volume.floor_eye[2]];
            (d[0] * d[0] + d[1] * d[1]).sqrt()
        };
        let floor = match (self.ground.tracker.floor(v.up), self.volume.floor) {
            // The game's steps: ease toward them (uneven ground).
            (Some(g), Some(f)) if moved < 2500.0 => f + (g - f) * 0.05,
            (Some(g), _) => g,
            // No steps: keep the floor unless the camera cut elsewhere.
            (None, Some(f)) if moved < 2500.0 => f,
            (None, _) => eye_h - 250.0,
        };
        if self.volume.floor.is_none() || moved >= 2500.0 {
            self.volume.floor_eye = v.eye;
        }
        self.volume.floor = Some(floor);
        let base = tune("base").unwrap_or(floor);
        let falloff = tune("falloff").unwrap_or(900.0);
        let dist = tune("dist").unwrap_or(7000.0);
        u.fog = [density, base, falloff, dist];
        let view = match sor_fast::env::var("SOR_VOLUME_VIEW").as_deref() {
            Ok("fog") => 1.0,
            Ok("clouds") => 2.0,
            Ok("outdoor") => 3.0,
            _ => 0.0,
        };
        u.march = [steps, tune("sun").unwrap_or(3.0), rt as u32 as f32, view];
        let wind = tune("wind").unwrap_or(120.0);
        u.cloud = [
            (fx.cloud_shadows) as u32 as f32,
            tune("coverage").unwrap_or(0.45),
            tune("altitude").unwrap_or(3000.0),
            tune("strength").unwrap_or(0.35),
        ];
        // The physical sky's clouds when it draws them (else own noise).
        let cp = self.cloud_params();
        if cp.on && tune("own").is_none() {
            u.clouds = cp.uniform();
        }
        u.cloud2 = [wind * 0.8, wind * 0.6, tune("scale").unwrap_or(1600.0), (level > 0) as u32 as f32];

        // Cloud shadows change slowly across the world: worked out at a
        // quarter size and filtered up (SOR_CLOUD_SHADOW_FULL=1: per pixel).
        let cloud_low = fx.cloud_shadows && !sor_fast::env::var("SOR_CLOUD_SHADOW_FULL").is_ok_and(|x| x == "1");
        let (qw, qh) = ((v.w / 4).max(1), (v.h / 4).max(1));
        if cloud_low && self.volume.cloud_map.as_ref().is_none_or(|c| c.0 != qw || c.1 != qh) {
            self.volume.cloud_map = Some((qw, qh, photo::image(&device, "cloud shadow map", qw, qh, photo::FORMAT)));
        }
        u.extra = [cloud_low as u32 as f32, 0.0, 0.0, 0.0];
        let ub_bytes = bytemuck::bytes_of(&u).to_vec();
        let Some(s) = self.ground.scratch.as_ref() else { return };
        let (cv, skv) = (photo::view(&s.colour), photo::view(&s.sky));
        let Some((dv, sh)) = self.wfx_depth(v, &s.depth, FsShader::Volume, FsShader::VolumeZ) else { return };
        let cmv = match (&self.volume.cloud_map, cloud_low) {
            (Some(c), true) => photo::view(&c.2),
            _ => photo::view(self.volume.dummy.as_ref().expect("made above")),
        };
        let (_, _, march, vis) = self.volume.sized.as_ref().expect("made above");
        let mv = photo::view(march);
        let visv = if rt { photo::view(vis) } else { photo::view(self.volume.dummy.as_ref().expect("made above")) };
        let Some(t) = self.targets.get(&v.key) else { return };
        let target_view = t.view.clone();
        let Some(mut f) = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) else { return };
        let hook: Hook = &mut f;
        let l = &mut self.volume.layouts;
        let ub = &ub_bytes[..];
        let ok = (|| {
            if cloud_low && !photo::pass(&device, l, enc, &mut *hook, sh, "fs_cloud", (&cmv, [qw, qh], None), ub, &[(1, &cv), (3, &dv), (4, &skv)], true) {
                return false;
            }
            if level > 0
                && !photo::pass(&device, l, enc, &mut *hook, sh, "fs_march", (&mv, [hw, hh], None), ub, &[(1, &cv), (3, &dv), (4, &skv), (5, &visv)], true)
            {
                return false;
            }
            let vp = Some([0.0, 0.0, v.w as f32, v.h as f32]);
            photo::pass(&device, l, enc, &mut *hook, sh, "fs_apply", (&target_view, [v.tw, v.th], vp), ub, &[(1, &cv), (3, &dv), (4, &skv), (5, &mv), (6, &cmv)], true)
        })();
        if !ok && !self.volume.warned {
            eprintln!("sor-render: volumetric light / cloud shadows: a pass could not be drawn natively; they stay off this frame");
            self.volume.warned = true;
        }
    }
}
