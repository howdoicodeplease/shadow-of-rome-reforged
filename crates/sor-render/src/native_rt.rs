//! Ray tracing and PBR in the frame (`sor_native::rt::game`).
//!
//! The native characters and level parts drawn this frame are collected as
//! they are drawn (with the view changes and `XYOFFSET` the renderer gave
//! them). Right after the frame's last one, before the game's screen
//! effects and HUD, [`Renderer::rt_run`] traces them and composites
//! shadows, ambient occlusion, bounce light, reflections and PBR
//! highlights into that frame buffer. The GS path and the native backends
//! (Vulkan, D3D12) have finished their draws into it by then
//! (`rhi_flush`). The tracer records Vulkan commands through
//! `sor_native_rhi::rt_vk::RtVk` into the renderer's encoder
//! (`record_vk`); Direct3D 12 (`rt_dx12`) joins when sor-gpu has its D3D12
//! backend.
//!
//! With path tracing on, the frame is `render_pt`, then DLSS Ray
//! Reconstruction (`sor_native_rhi::rt_rr`, when F1 > Display > Ray
//! Reconstruction is on, the build has `dlss` and RR starts on this GPU),
//! else the path tracer's own denoiser, then `composite_pt`.
//!
//! Setting: `Settings::ray_tracing` (0 off .. 4 ultra; F1 > Display), or
//! `SOR_RT=off|shadows|medium|high|ultra` over it. Needs a Vulkan device
//! with ray queries (rhi-vk turns them on when the GPU has them);
//! `SOR_RT_DEVICE=0` keeps it off.

#![cfg_attr(not(windows), allow(irrefutable_let_patterns))]

use sor_native::items::{ModelSet, StageSet};
use sor_native::rt::game::RtTarget;
use sor_native::rt::gpu::Format;
use sor_native_rhi::rt_rr::PtDenoiser;
use sor_native_rhi::rt_vk::RtVk;
#[cfg(windows)]
use sor_native_rhi::rt_dx12::RtDx12;
use sor_native::rt::gpu::RtGpu;
use sor_native::rt::RtQuality;

use crate::{Batch, Command, Renderer};

/// The frame buffers' format (`crate::TARGET_FORMAT`) as the tracer names it.
const TARGET_FORMAT_RT: Format = Format::Rgba16Float;

/// Ray tracing styles (`set_ray_tracing_style`): faithful keeps the game's
/// look (only characters cast shadows, a brightness floor, subtle bounce
/// light); full lets everything cast shadows, drops the floor and doubles
/// the bounce light. `SOR_RT_STYLE` overrides.
pub const RT_STYLES: [&str; 2] = ["faithful", "full"];

/// Dynamic lights (`Renderer::set_dynamic_lights`): off, on, strong. The
/// game's fires, torches and moon become traced lights with soft shadows,
/// and fires flicker (`sor_native::rt::game::dynlights`). Needs ray tracing
/// on; `SOR_DYNAMIC_LIGHTS=off|on|strong` (or 0/1/2) overrides.
pub const DYN_LIGHTS: [&str; 3] = ["off", "on", "strong"];

/// The dynamic lights setting (0 off, 1 on, 2 strong; 255 = unset).
static DYN_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(255);

/// The game's lights for the tracer: as `read`, or only the area.
fn scene_lights(lights: &sor_native::lights::SceneLights, area: u16, read: bool) -> sor_native::lights::SceneLights {
    let mut l = if read { lights.clone() } else { Default::default() };
    l.area = area;
    l
}

/// The dynamic lights mode: `SOR_DYNAMIC_LIGHTS`, else the setting.
pub fn dynamic_lights_mode() -> u8 {
    match sor_fast::env::var("SOR_DYNAMIC_LIGHTS").ok().as_deref().map(str::trim) {
        Some("0" | "off") => 0,
        Some("1" | "on") => 1,
        Some("2" | "strong") => 2,
        _ => match DYN_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            255 => 0,
            m => m,
        },
    }
}

/// Seconds for the fires' flicker (`SOR_DYN_TIME` pins it, for tests).
fn dyn_time() -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    if let Some(t) = sor_fast::env::var("SOR_DYN_TIME").ok().and_then(|v| v.trim().parse::<f32>().ok()) {
        return t;
    }
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() % 3600.0
}

/// Reflections and ambient occlusion on their own
/// (`Renderer::set_rt_effects`), in `sor_native::rt::game::EFFECT_*` order:
/// auto follows the Ray tracing preset (reflections on High and Ultra,
/// ambient occlusion from Medium), off, screen (stepped through the depth
/// buffer, any GPU), rays (traced; screen-space where the GPU can't trace).
/// `SOR_REFLECTIONS` and `SOR_AO` override.
pub const RT_EFFECT_MODES: [&str; 4] = ["auto", "off", "screen", "rays"];

/// `SOR_REFLECTIONS` / `SOR_AO` (a name of [`RT_EFFECT_MODES`] or 0-3).
fn env_effect(name: &'static str) -> Option<u8> {
    let v = sor_fast::env::var(name).ok()?;
    let v = v.trim().to_ascii_lowercase();
    let v = match v.as_str() {
        "on" | "ray-traced" | "rt" => "rays",
        "ssr" | "ssao" | "screen-space" => "screen",
        v => v,
    };
    RT_EFFECT_MODES.iter().position(|&n| n == v).map(|i| i as u8).or_else(|| v.parse::<u8>().ok().map(|n| n.min(3)))
}

/// Preset names, in `Settings::ray_tracing` order.
pub const RT_LEVELS: [&str; 5] = ["off", "shadows", "medium", "high", "ultra"];

pub(crate) fn quality(level: u8) -> RtQuality {
    match level {
        0 => RtQuality::Off,
        1 => RtQuality::Shadows,
        2 => RtQuality::Medium,
        3 => RtQuality::High,
        _ => RtQuality::Ultra,
    }
}

/// `SOR_RT` over the setting, when set.
fn env_level() -> Option<u8> {
    let v = sor_fast::env::var("SOR_RT").ok()?;
    let v = v.trim().to_ascii_lowercase();
    RT_LEVELS
        .iter()
        .position(|&n| n == v)
        .map(|i| i as u8)
        .or_else(|| v.parse::<u8>().ok().map(|n| n.min(4)))
}

/// The tracer and the backend it records with. RT records its own
/// Vulkan commands (`sor_native_rhi::rt_vk`, through the
/// `sor_native::rt::gpu::RtGpu` interface) inside the renderer's encoder,
/// on the renderer's device.
/// The tracer's GPU backend: the device's API.
pub(crate) enum RtBe {
    Vk(RtVk),
    #[cfg(windows)]
    Dx(RtDx12),
}

impl RtBe {
    fn dyn_gpu(&mut self) -> &mut dyn RtGpu {
        match self {
            RtBe::Vk(g) => g,
            #[cfg(windows)]
            RtBe::Dx(g) => g,
        }
    }
}

/// The device's API context the tracer runs on.
enum RtCtx {
    Vk(std::sync::Arc<rhi_vk::Context>),
    #[cfg(windows)]
    Dx(std::sync::Arc<rhi_dx12::Context>),
}

pub(crate) struct GameRt {
    gpu: RtBe,
    rt: sor_native::rt::game::GameRt,
    /// The path tracer's denoiser choice: DLSS Ray Reconstruction (made on
    /// the first path-traced frame that wants it; once it fails it stays
    /// off, with the reason logged once) or the path tracer's own.
    pt: PtDenoiser,
    /// The renderer frame the tracer last ran on (`rt_volume_shadow` only
    /// traces against a scene built this frame).
    ran_frame: Option<u64>,
}

impl std::ops::Deref for GameRt {
    type Target = sor_native::rt::game::GameRt;
    fn deref(&self) -> &Self::Target {
        &self.rt
    }
}

impl std::ops::DerefMut for GameRt {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.rt
    }
}

impl Drop for GameRt {
    fn drop(&mut self) {
        match &mut self.gpu {
            RtBe::Vk(g) => self.pt.destroy(g),
            #[cfg(windows)]
            RtBe::Dx(g) => self.pt.destroy(g),
        }
        self.rt.destroy(self.gpu.dyn_gpu());
    }
}

/// The Vulkan context ray tracing runs on, when the device can trace.
fn rt_context(device: &gpu::Device) -> Option<RtCtx> {
    if no_rays() {
        return None;
    }
    match any_context(device)? {
        RtCtx::Vk(c) => c.info.ray_query.then_some(RtCtx::Vk(c)),
        // DXR 1.1 inline ray queries (tier 1.1).
        #[cfg(windows)]
        RtCtx::Dx(c) => c.info.ray_query.then_some(RtCtx::Dx(c)),
    }
}

/// `SOR_RT_DEVICE=0`: act as a GPU without ray tracing.
fn no_rays() -> bool {
    sor_fast::env::var("SOR_RT_DEVICE").is_ok_and(|v| v == "0")
}

/// The Vulkan context, traced or not: the screen-space reflections and
/// ambient occlusion run on any.
fn any_context(device: &gpu::Device) -> Option<RtCtx> {
    if let Some(c) = device.raw_vk() {
        return Some(RtCtx::Vk(c.clone()));
    }
    #[cfg(windows)]
    if let Some(c) = device.raw_dx12() {
        return Some(RtCtx::Dx(c.clone()));
    }
    None
}

/// This frame's collected items and where they were drawn.
#[derive(Default)]
pub(crate) struct RtFrame {
    /// (frame buffer key, depth key, item) in draw order.
    items: Vec<(u32, u32, Collected)>,
    /// The frame buffer being traced, its last waiting draws still to come
    /// (`rt_run` holds the items by then).
    tracing: Option<u32>,
    /// Path-traced lighting is on (`set_path_tracing`).
    path_tracing: bool,
    /// DLSS Ray Reconstruction is wanted as the path tracer's denoiser.
    ray_reconstruction: bool,
    /// Reflections and ambient occlusion modes (`set_rt_effects`).
    effects: (u8, u8),
}

enum Collected {
    Models(ModelSet),
    Stage(StageSet),
    Water(sor_native::water::WaterSet),
}

impl Renderer {
    /// Whether this device can ray trace.
    pub fn ray_tracing_supported(&self) -> bool {
        rt_context(&self.device).is_some()
    }

    /// Ray tracing preset: 0 off, 1 shadows, 2 medium, 3 high, 4 ultra.
    pub fn set_ray_tracing(&mut self, level: u8) {
        self.settings.ray_tracing = level.min(4);
        self.rt_apply();
    }

    /// Dynamic lights: 0 off, 1 on, 2 strong ([`DYN_LIGHTS`]). The game
    /// side (`sor_machine::native::lights`) must be on too, or there are no
    /// lights to trace.
    pub fn set_dynamic_lights(&mut self, mode: u8) {
        DYN_MODE.store(mode.min(2), std::sync::atomic::Ordering::Relaxed);
    }

    /// Reflections and ambient occlusion on their own ([`RT_EFFECT_MODES`]
    /// indices: 0 auto, 1 off, 2 screen-space, 3 ray-traced), over the Ray
    /// tracing preset. Screen-space runs on any Vulkan GPU; ray-traced
    /// falls back to it on one that can't trace.
    pub fn set_rt_effects(&mut self, reflections: u8, ao: u8) {
        self.scene.rt_frame.effects = (reflections.min(3), ao.min(3));
        self.rt_apply();
    }

    /// Ray tracing style: false faithful, true full ([`RT_STYLES`]).
    pub fn set_ray_tracing_style(&mut self, full: bool) {
        self.scene.rt_full = full;
        self.rt_apply();
    }

    /// Path-traced lighting on or off (F1 > Display > Path tracing), and
    /// whether DLSS Ray Reconstruction may denoise it. `SOR_RT_PT=1|0`
    /// overrides the first, `SOR_RT_RR=1|0` the second. Off (the default)
    /// keeps the hybrid ray tracing or, with Ray tracing off, the original
    /// lighting.
    pub fn set_path_tracing(&mut self, on: bool, ray_reconstruction: bool) {
        let ray_reconstruction = match sor_fast::env::var("SOR_RT_RR").as_deref() {
            Ok("1") | Ok("on") => true,
            Ok("0") | Ok("off") => false,
            _ => ray_reconstruction,
        };
        self.scene.rt_frame.path_tracing = on;
        self.scene.rt_frame.ray_reconstruction = ray_reconstruction;
        self.rt_apply();
    }

    /// Makes the tracer (when the device can) and gives it the preset.
    pub(crate) fn rt_apply(&mut self) {
        let level = env_level().unwrap_or(self.settings.ray_tracing);
        let pt = match sor_fast::env::var("SOR_RT_PT").as_deref() {
            Ok("1") | Ok("on") => true,
            Ok("0") | Ok("off") => false,
            _ => self.scene.rt_frame.path_tracing,
        };
        let (refl, ao) = self.scene.rt_frame.effects;
        let effects = (env_effect("SOR_REFLECTIONS").unwrap_or(refl), env_effect("SOR_AO").unwrap_or(ao));
        let effects_on = effects.0 >= 2 || effects.1 >= 2;
        if self.scene.rt.is_none() && level == 0 && !pt && !effects_on {
            // Nothing asked for: no device work at all (original look).
            return;
        }
        if self.scene.rt.is_none() {
            let ctx = match rt_context(&self.device) {
                Some(c) => Some(c),
                // No rays: screen-space reflections / occlusion still run.
                None if effects_on => any_context(&self.device),
                None => None,
            };
            let Some(ctx) = ctx else {
                if level > 0 || pt || effects_on {
                    eprintln!(
                        "sor-render: ray tracing is set to {} (path tracing {}) but this device can't trace (needs Vulkan with ray queries; Direct3D 12 tracing comes with its sor-gpu backend); it stays off",
                        RT_LEVELS[level.min(4) as usize],
                        if pt { "on" } else { "off" }
                    );
                }
                return;
            };
            let timers = sor_fast::env::var("SOR_RT_GPU_TIMES").is_ok_and(|v| v == "1");
            let made = match ctx {
                RtCtx::Vk(ctx) => RtVk::new(ctx).map(|mut g| {
                    g.set_timers(timers);
                    RtBe::Vk(g)
                }).map_err(|e| e.to_string()),
                #[cfg(windows)]
                RtCtx::Dx(ctx) => RtDx12::new(ctx).map(|mut g| {
                    g.set_timers(timers);
                    RtBe::Dx(g)
                }).map_err(|e| e.to_string()),
            };
            let mut gpu = match made {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("sor-render: ray tracing could not start: {e}");
                    return;
                }
            };
            let rt = sor_native::rt::game::GameRt::new(gpu.dyn_gpu(), TARGET_FORMAT_RT);
            self.scene.rt = Some(Box::new(GameRt { gpu, rt, pt: PtDenoiser::new(), ran_frame: None }));
        }
        let full = match sor_fast::env::var("SOR_RT_STYLE").as_deref() {
            Ok("full") => true,
            Ok("faithful") => false,
            _ => self.scene.rt_full,
        };
        let rt = self.scene.rt.as_mut().expect("made above");
        rt.set_full(full);
        rt.set_quality(quality(level));
        rt.set_path_tracing(pt);
        if pt {
            // Its shaders on a worker thread now, not on the first traced frame.
            sor_native::rt::pt::warm(rt.gpu.dyn_gpu());
        }
        if no_rays() {
            rt.disable_rays();
        }
        rt.set_effects(effects.0, effects.1);
        {
            // The same for the hybrid tracer's.
            let GameRt { gpu, rt, .. } = &mut **rt;
            rt.warm(gpu.dyn_gpu());
        }
        if !rt.can_trace() && (level > 0 || pt) {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| eprintln!("sor-render: this device can't trace rays: shadows, bounce light and path tracing stay off; reflections and ambient occlusion run screen-space"));
        }
        if !rt.enabled() {
            self.scene.rt_frame.items.clear();
        }
    }

    pub(crate) fn rt_enabled(&self) -> bool {
        self.scene.rt.as_ref().is_some_and(|r| r.enabled())
    }

    /// The indices of `cmds` after which a frame's ray tracing runs: each
    /// frame's last native model or level item.
    pub(crate) fn rt_points(&self, cmds: &[Command], fades: &crate::near_fade::Fades) -> Vec<usize> {
        // Planar character shadows stand down while ray tracing is on (the
        // traced lights cast them). Set from the setting once per list, not
        // per traced frame: a list with a second, empty trace point used to
        // turn them back on for the next frame, so they flickered.
        // Only real tracing counts: screen-space reflections / ambient
        // occlusion also run through the tracer with ray tracing off.
        let traces_shadows = self.scene.rt.as_ref().is_some_and(|r| r.can_trace() && (r.quality() != RtQuality::Off || r.path_tracing()));
        sor_native::items::RT_SHADOWS_ACTIVE.store(traces_shadows, std::sync::atomic::Ordering::Relaxed);
        if !self.rt_enabled() && !self.atmos_on() && !self.world_fx_on() && !self.sky_on()
            && !crate::embers::embers_on()
            && !self.smoke_on()
            && !crate::fixtures::fixtures_on()
        {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut last = None;
        for (i, c) in cmds.iter().enumerate() {
            match c {
                Command::VSync { .. } => {
                    out.extend(last.take());
                }
                Command::Native { .. } if matches!(fades.get(&i), Some(crate::near_fade::Fade::Late(_))) => {}
                Command::Native { frame, anchor, .. } => {
                    let item = self
                        .native
                        .get(frame)
                        .and_then(|f| f.entries.get(*anchor as usize))
                        .map(|e| &e.item);
                    // Water too: it is drawn after the level, and its
                    // surface takes reflections.
                    if matches!(
                        item,
                        Some(sor_native::Item::Models(_) | sor_native::Item::Stage(_) | sor_native::Item::Water(_))
                    ) {
                        last = Some(i);
                    }
                }
                _ => {}
            }
        }
        out.extend(last);
        out
    }

    pub(crate) fn rt_collect_models(&mut self, key: u32, zkey: u32, set: &ModelSet) {
        // A floor reflection's mirrored models (instance bit 31, see
        // sor-machine `shadow::reflect`) are no geometry: the tracer has
        // the real ones.
        if self.rt_enabled() && set.instance & 0x8000_0000 == 0 {
            self.scene
                .rt_frame
                .items
                .push((key, zkey, Collected::Models(set.clone())));
        }
    }

    pub(crate) fn rt_collect_stage(&mut self, key: u32, zkey: u32, set: &StageSet) {
        if self.rt_enabled() {
            self.scene
                .rt_frame
                .items
                .push((key, zkey, Collected::Stage(set.clone())));
        }
    }

    /// A water surface path as drawn (its camera after the view changes):
    /// the tracer's prepass takes it, for reflections on water.
    pub(crate) fn rt_collect_water(&mut self, key: u32, zkey: u32, set: &sor_native::water::WaterSet) {
        if self.rt_enabled() {
            self.scene.rt_frame.items.push((key, zkey, Collected::Water(set.clone())));
        }
    }

    /// A texture a native draw used (once per texture while tracing).
    /// Hands ray tracing a texture's pack maps (`_normal`, `_roughness`,
    /// `_metal`, `_ao`), looked up once per texture while it is on.
    pub(crate) fn rt_pack_maps(&mut self, tex0: u64, ctx: &sor_gs::draw::NativeCtx, mem: &sor_gs::LocalMemory) {
        if self.scene.rt.is_none() {
            return;
        }
        let Some(t) = self.scene.game_texture(tex0, None, ctx, mem) else { return };
        let t = &*t;
        let Some(rt) = self.scene.rt.as_ref() else { return };
        if !rt.wants_maps(t.id) {
            return;
        }
        let id = t.id;
        let t0 = std::time::Instant::now();
        let r = self.texture_replacer.as_mut().and_then(|r| r.replace(t));
        if r.is_none() && self.texture_replacer.as_mut().is_some_and(|tr| tr.pending(id)) {
            // Still being read in the background: asked again next frame.
            return;
        }
        // Resampling the maps costs time: only in a frame with budget left
        // (nothing kept, `wants_maps` stays true: asked again next frame).
        let heavy = r.as_ref().is_some_and(|r| !r.maps.is_empty());
        let frame = self.frame;
        if heavy && !crate::tex_prep::sync() {
            // Resampled on the texture prep threads; colour only until then.
            use crate::tex_prep::{Done, Job, Kind, Source};
            let src = Source::new(r.as_ref());
            if !self.scene.tex_prep.is_ready(Kind::RtMaps, id, &src) {
                if !self.scene.tex_prep.ask(Kind::RtMaps, id, &src, Job::RtMaps, frame) {
                    let d = crate::tex_prep::run(Kind::RtMaps, &src, Job::RtMaps);
                    self.scene.tex_prep.put_back(Kind::RtMaps, id, &src, d, frame);
                }
                return;
            }
            if !self.scene.loads.open(frame) {
                return;
            }
            if let Some(Done::RtMaps(p)) = self.scene.tex_prep.take(Kind::RtMaps, id, &src) {
                if let Some(rt) = self.scene.rt.as_mut() {
                    if let Err(back) = rt.add_prepared_maps(id, p) {
                        // Every slot drawn this frame: kept for a later one.
                        self.scene.tex_prep.put_back(Kind::RtMaps, id, &src, Done::RtMaps(Some(back)), frame);
                    }
                }
            }
            self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
            return;
        }
        if heavy && !self.scene.loads.open(frame) {
            return;
        }
        let full: Vec<_> = r.as_ref().map(|r| r.maps.iter().map(|m| (m, m.rgba())).collect()).unwrap_or_default();
        let maps: Vec<_> = full.iter().map(|(m, t)| sor_native::rt::game::PackMap { kind: m.kind, width: m.width, height: m.height, texels: t }).collect();
        if let Some(rt) = self.scene.rt.as_mut() {
            rt.add_texture_maps(id, &maps);
        }
        if heavy {
            self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
        }
    }

    pub(crate) fn rt_texture(
        scene: &mut crate::native_scene::NativeScene,
        id: u64,
        w: u32,
        h: u32,
        texels: &[u8],
    ) {
        if let Some(rt) = scene.rt.as_mut() {
            if rt.enabled() && !rt.has_texture(id) {
                rt.add_texture(id, w, h, texels);
            }
        }
    }

    /// Sun visibility along each view ray, for volumetric fog and light
    /// shafts: writes into `out` (`R32Float`, storage binding, any size;
    /// texels map onto the traced frame buffer by scaling) the fraction of
    /// `steps` (1..64) jittered points between the eye and the frame's depth
    /// (or the max ray distance where nothing was drawn) that see the key
    /// light, tested against every level and character. `jitter` changes
    /// the step offsets (pass the frame number). Record it after `rt_run`
    /// in the same frame. Returns false and writes nothing when ray or path
    /// tracing didn't run this frame or the key light isn't directional.
    #[allow(dead_code)]
    pub(crate) fn rt_volume_shadow(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        out: &gpu::Texture,
        out_view: &gpu::TextureView,
        steps: u32,
        jitter: u32,
    ) -> bool {
        let frame = self.frame;
        let Some(host) = self.scene.rt.as_deref_mut() else { return false };
        if host.ran_frame != Some(frame) {
            return false;
        }
        let size = [out.width(), out.height()];
        let mut ran = false;
        #[cfg(windows)]
        if let RtBe::Dx(gpu) = &mut host.gpu {
            let Some(res) = out.raw_dx12() else { return false };
            // Used by raw resource (the tracer's own descriptors): kept
            // alive until the commands finish, as on Vulkan.
            enc.keep_alive(out.keep_alive());
            let rt = &mut host.rt;
            let fence = gpu.fence().clone();
            let mut value = None;
            enc.record_dx12(|ctx, cmd| {
                value = dx_record(ctx, cmd, gpu, &[&res], |gpu, imp| {
                    let o = gpu.import_image(imp[0], Format::R32Float, size, rhi_dx12::windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COMMON);
                    ran = rt.volume_shadow(gpu, o, steps, jitter);
                    gpu.release_image(o);
                });
            });
            if let Some(v) = value {
                enc.signal_dx12(fence, v);
            }
            return ran;
        }
        let _ = out_view;
        let RtBe::Vk(gpu) = &mut host.gpu else { return false };
        let (image, view) = (out.raw_vk(), out_view.raw_vk());
        // The tracer reads these by raw handle: alive until the commands
        // finish, even if the renderer drops them first.
        enc.keep_alive(out.keep_alive());
        enc.keep_alive(out_view.keep_alive());
        let rt = &mut host.rt;
        let mut signal = None;
        enc.record_vk(|_, cb| {
            gpu.begin(cb);
            let o = gpu.import_image(image, view, Format::R32Float, size, rhi_vk::ash::vk::ImageLayout::GENERAL);
            ran = rt.volume_shadow(gpu, o, steps, jitter);
            gpu.release_image(o);
            signal = Some(gpu.end());
        });
        if let Some((sem, value)) = signal {
            enc.signal_vk(sem, value);
        }
        ran
    }

    /// The draws the path tracer will draw over when drawn into `key` now:
    /// those of its last picture, while this one's has yet to come.
    /// `SOR_RHI_COVERED=0`: none (the old way).
    pub(crate) fn rt_will_cover(&self, key: u32) -> Option<sor_native::rt::game::Covered> {
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *OFF.get_or_init(|| std::env::var("SOR_RHI_COVERED").is_ok_and(|v| v.trim() == "0")) {
            return None;
        }
        let rt = self.scene.rt.as_ref().filter(|r| r.rt.path_tracing() && r.ran_frame.is_some_and(|f| f + 1 >= self.frame))?;
        ((crate::pc_frame::PC_KEY..crate::pc_frame::PC_KEY + 3).contains(&key) && (self.scene.rt_frame.tracing == Some(key) || self.scene.rt_frame.items.iter().any(|i| i.0 == key))).then(|| rt.rt.covered.clone())
    }

    /// Whether the picture traced now is left to Ray Reconstruction at its
    /// display copy (`SOR_RR_UP`, `sor_native::rt::rr_up`): only while the
    /// last display copies were upscaled from pictures like it, or the noise
    /// would stay in the picture.
    fn rr_up_now(&self, want_rr: bool, key: u32, size: [u32; 2]) -> bool {
        let Some(host) = self.scene.rt.as_deref() else { return false };
        if !want_rr || !host.pt.up_possible() || !host.rt.path_tracing() || self.size_is_transient() {
            return false;
        }
        let vendor = self.taa.mode == crate::AntiAliasing::Dlss && self.taa.vendor();
        if !(vendor || sor_native_rhi::rt_rr::rr_fake()) || !self.taa.upscaling() {
            return false;
        }
        (crate::pc_frame::PC_KEY..crate::pc_frame::PC_KEY + 3).contains(&key)
            && self.taa.up.last.is_some_and(|(s, p, frame)| s == (size[0], size[1]) && p.base == [0, 0] && frame + 2 >= self.frame)
    }

    /// The display copy of a picture [`Self::rr_up_now`] left noisy: Ray
    /// Reconstruction cleans it and upscales it by `plan`. `now`: the
    /// picture's time in ticks. `linear`: its linear light as it is, for a
    /// pass that turns it into the shown picture. `None`: not such a picture, or RR failed.
    pub(crate) fn rr_up_resolve(&mut self, enc: &mut gpu::CommandEncoder, src: u32, between: bool, plan: &crate::upscale::Plan, k: [f32; 2], now: f64, linear: bool) -> Option<gpu::TextureView> {
        if !self.scene.rt.as_deref()?.pt.up_waits(between, plan.render) {
            return None;
        }
        let (motion, motion_view) = self.taa_motion_texture(src)?;
        // Super Resolution took the last picture: RR's history is older.
        self.taa.reset |= !std::mem::replace(&mut self.taa.by_rr, true);
        let f = self.upscaler_step(now);
        let out = plan.out;
        if self.taa.rr_out.as_ref().is_none_or(|(t, _)| [t.width(), t.height()] != out) {
            let tex = self.device.create_texture(&gpu::TextureDescriptor {
                label: Some("ray reconstruction output"),
                size: gpu::Extent3d { width: out[0], height: out[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: crate::TARGET_FORMAT,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::STORAGE_BINDING | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            self.taa.rr_out = Some((tex, view));
        }
        let (shown, shown_view) = self.taa.rr_out.clone()?;
        let r = sor_native_rhi::rt_rr::UpResolve { between, linear, render: plan.render, output: out, quality: rr_quality(self.taa.quality), mv_scale: [k[0] * f, k[1] * f], reset: self.taa.reset };
        let t = self.targets.get(&src)?;
        // Used by raw handle: alive until the commands finish.
        for i in [&t.tex, &motion, &shown] {
            enc.keep_alive(i.keep_alive());
        }
        for v in [&t.view, &motion_view, &shown_view] {
            enc.keep_alive(v.keep_alive());
        }
        let size = |t: &gpu::Texture| [t.width(), t.height()];
        let (ts, ms) = (size(&t.tex), size(&motion));
        let host = self.scene.rt.as_deref_mut()?;
        let pt = &mut host.pt;
        let mut done = Err("no backend".to_string());
        match &mut host.gpu {
            #[cfg(windows)]
            RtBe::Dx(gpu) => {
                let (Some(c), Some(m), Some(o)) = (t.tex.raw_dx12(), motion.raw_dx12(), shown.raw_dx12()) else { return None };
                let fence = gpu.fence().clone();
                let mut value = None;
                enc.record_dx12(|ctx, cmd| {
                    value = dx_record(ctx, cmd, gpu, &[&c, &m, &o], |gpu, imp| {
                        let common = rhi_dx12::windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COMMON;
                        let i = [
                            gpu.import_image(imp[0], TARGET_FORMAT_RT, ts, common),
                            gpu.import_image(imp[1], Format::Rg16Float, ms, common),
                            gpu.import_image(imp[2], TARGET_FORMAT_RT, out, common),
                        ];
                        done = pt.up_resolve(gpu, i[0], i[1], i[2], &r);
                        for i in i {
                            gpu.release_image(i);
                        }
                    });
                });
                if let Some(v) = value {
                    enc.signal_dx12(fence, v);
                }
            }
            RtBe::Vk(gpu) => {
                let raw = [(&t.tex, &t.view), (&motion, &motion_view), (&shown, &shown_view)].map(|(t, v)| (t.raw_vk(), v.raw_vk()));
                let mut signal = None;
                enc.record_vk(|_, cb| {
                    gpu.begin(cb);
                    let general = rhi_vk::ash::vk::ImageLayout::GENERAL;
                    let i = [
                        gpu.import_image(raw[0].0, raw[0].1, TARGET_FORMAT_RT, ts, general),
                        gpu.import_image(raw[1].0, raw[1].1, Format::Rg16Float, ms, general),
                        gpu.import_image(raw[2].0, raw[2].1, TARGET_FORMAT_RT, out, general),
                    ];
                    done = pt.up_resolve(gpu, i[0], i[1], i[2], &r);
                    for i in i {
                        gpu.release_image(i);
                    }
                    signal = Some(gpu.end());
                });
                if let Some((sem, value)) = signal {
                    enc.signal_vk(sem, value);
                }
            }
        }
        if let Err(e) = done {
            eprintln!("ray reconstruction as the upscaler: off ({e})");
            self.taa.reset = true;
            return None;
        }
        self.taa.reset = false;
        self.taa.dlss_frames += 1;
        self.work[0] += 1;
        Some(shown_view)
    }

    /// A load is starting (a loading screen, a snapshot load): NGX for
    /// DLSS and for Ray Reconstruction start now, while nothing moves, not
    /// on the first frame of play. Driver work only: no picture or game
    /// state changes. `SOR_RT_PREWARM=0`: off.
    pub fn prewarm(&mut self) {
        self.prewarm_when("during the load");
    }

    /// At boot, as the render thread's first job (before the first title
    /// frame): the same as [`Self::prewarm`] when DLSS or Ray Reconstruction
    /// is set, so the first load no longer waits for NGX; the load-time
    /// prewarm then finds it started and does nothing. `SOR_RT_PREWARM=0`: off.
    pub fn prewarm_boot(&mut self) {
        self.prewarm_when("at boot");
    }

    fn prewarm_when(&mut self, when: &str) {
        if sor_fast::env::var("SOR_RT_PREWARM").is_ok_and(|v| v.trim() == "0") {
            return;
        }
        let t0 = std::time::Instant::now();
        let mut did: Vec<&str> = Vec::new();
        if self.dlss_prewarm() {
            did.push("DLSS");
        }
        let rr = self.scene.rt_frame.path_tracing && self.scene.rt_frame.ray_reconstruction;
        if let (true, Some(host)) = (rr, self.scene.rt.as_mut()) {
            let host = &mut **host;
            let started = match &mut host.gpu {
                RtBe::Vk(g) => host.pt.start(g),
                #[cfg(windows)]
                RtBe::Dx(g) => sor_fast::env::var("SOR_RR_DX12").map_or(true, |v| v != "0") && host.pt.start(g),
            };
            if started {
                did.push("ray reconstruction");
            }
        }
        if !did.is_empty() {
            eprintln!("prewarm: {} started {when} in {:.1} ms", did.join(" and "), t0.elapsed().as_secs_f64() * 1000.0);
        }
    }

    /// Traces this frame's collected items and composites the result into
    /// the frame buffer most of them were drawn to.
    /// An unseen game frame (`Renderer::unseen_light`): its ray tracing
    /// items are dropped untraced, the settings stay.
    pub(crate) fn rt_skip(&mut self) {
        let frame = std::mem::take(&mut self.scene.rt_frame);
        self.scene.rt_frame.path_tracing = frame.path_tracing;
        self.scene.rt_frame.ray_reconstruction = frame.ray_reconstruction;
        self.scene.rt_frame.effects = frame.effects;
        self.replay.rt_skipped = true;
        self.replay.rt_fresh = true;
        // What only game frames renew, done as `candles_run`,
        // `world_fx_run` and `atmos_run` would on a game frame (unseen-light-v2):
        // - the lit candles (their wicks were noted for this frame; left
        //   queued, the next picture drew them twice, a step apart);
        self.candles_skip();
        // - the arena's drifting sand moves on by a step;
        self.sand_step();
        // - the characters' dry boxes for wet ground (this frame's poses);
        self.ground.char_boxes.clear();
        // - depth of field, focus blur and mist fade with real frames only.
        let cut = self.atmos.cut_at == Some(self.frame);
        self.atmos.depth_fx.begin(true, cut);
        // The crowd's poses come once: with fewer pictures than steps this
        // frame may get none.
        if let Some(rt) = self.scene.rt.as_mut() {
            for f in self.native.values() {
                rt.note_crowd_poses(&f.crowd_rt);
            }
        }
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if n.is_power_of_two() && sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
            eprintln!("unseen light: {n} hidden game frames not traced");
        }
    }

    pub(crate) fn rt_run(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch) {
        let _prof = crate::prof::time(crate::prof::Part::RtRun);
        let frame = std::mem::take(&mut self.scene.rt_frame);
        // The settings stay; only the items are per frame.
        self.scene.rt_frame.path_tracing = frame.path_tracing;
        self.scene.rt_frame.ray_reconstruction = frame.ray_reconstruction;
        self.scene.rt_frame.effects = frame.effects;
        let want_rr = frame.ray_reconstruction;
        let tracing = !frame.items.is_empty() && self.rt_enabled();
        if !tracing {
            if !self.rt_enabled() {
                sor_native::rt::relight::set_active(false);
            }
            return;
        }
        // The main buffer: the one with the most items.
        let mut counts: Vec<((u32, u32), usize)> = Vec::new();
        for (k, z, _) in &frame.items {
            match counts.iter_mut().find(|(c, _)| *c == (*k, *z)) {
                Some(c) => c.1 += 1,
                None => counts.push(((*k, *z), 1)),
            }
        }
        let Some(&((key, zkey), _)) = counts.iter().max_by_key(|c| c.1) else {
            return;
        };
        if !self.targets.contains_key(&key) || !self.depths.contains_key(&zkey) {
            return;
        }
        // Everything drawn so far reaches the buffer first.
        self.flush(enc, b);
        self.scene.rt_frame.tracing = Some(key);
        self.rhi_flush(enc);
        self.scene.rt_frame.tracing = None;
        self.scene.start_recording();
        // Wet ground (F1 world effects, SOR_WET) reaches the prepass too.
        // Indoors (the ground pass's outdoor memory) the ground stays dry.
        let wet = if self.outdoor_now() < 0.5 { 0 } else { self.world_fx().effective().wet };
        // Dynamic lights: the newest native frame's game lights.
        let dyn_mode = dynamic_lights_mode();
        let flicker = crate::embers::fire_flicker_on();
        // Stable lighting lights the level from the game's own sun lights.
        // With all of those off the tracer still has to know the area: its
        // real lights (`relight`) go by it. Without them the path tracer lit
        // the level with the characters' own lights (a purple forest path).
        let read = dyn_mode > 0 || flicker || crate::embers::stable_lights_on();
        let mut dyn_lights = self.native.values().next_back().map(|f| scene_lights(&f.lights, f.area, read));
        // Glowing fixtures with no game light (torches, braziers).
        if let Some(l) = dyn_lights.as_mut() {
            self.with_fixtures(l);
        }
        // The scene's sub-pixel jitter (TAA/DLSS/FSR/XeSS; texels of the
        // frame buffers): the prepass and the path tracer follow it.
        let jitter = if self.taa.active() { self.taa.jitter() } else { [0.0; 2] };
        let rt = self.scene.rt.as_mut().expect("enabled");
        rt.set_jitter(jitter);
        rt.set_between(self.replay.alpha);
        // A game frame has fresh light of its own.
        rt.set_light_due(std::mem::take(&mut self.replay.rt_fresh) && fresh_light_on());
        rt.set_placed(self.replay.alpha.is_some() && self.replay.heading.is_some());
        if self.replay.alpha.is_none() && std::mem::take(&mut self.replay.rt_skipped) {
            rt.forget_game_skins();
        }
        rt.set_area(Some(self.level_seen.changes()).filter(|n| *n > 0));
        rt.set_wetness(wet);
        rt.set_strand_hair(self.scene.hair);
        rt.set_dynamic_lights(dyn_mode);
        rt.set_fire_flicker(flicker);
        rt.set_stable_lights(crate::embers::stable_lights_on());
        if let Some(l) = dyn_lights {
            rt.set_scene_lights(&l, dyn_time());
        }
        // The detailed crowd's ray-tracing stand-ins (bank poses come once,
        // in whichever frame first used them).
        for f in self.native.values() {
            rt.note_crowd_poses(&f.crowd_rt);
        }
        if let Some(f) = self.native.values().next_back() {
            rt.set_crowd_people(&f.crowd_rt);
        }
        for (k, z, c) in frame.items {
            if (k, z) != (key, zkey) {
                continue;
            }
            match c {
                Collected::Models(s) => rt.add_models(&s),
                Collected::Stage(s) => rt.add_stage(&s),
                Collected::Water(s) => rt.add_water(&s),
            }
        }
        let t = &self.targets[&key];
        let d = &self.depths[&zkey];
        // Texel sizes (the targets are drawn at the display scale; `width`
        // and `height` are GS pixels, kept in `gs_size`).
        let (size, dsize) = ([t.tex.width(), t.tex.height()], [d._tex.width(), d._tex.height()]);
        let gs_size = [t.width as f32, t.height as f32];
        // Texel rows on screen (the path tracer traces only those): the
        // pictures are taller than the screen (512 GS lines at least).
        let gs_rows = match self.pc.layout {
            Some(l) if (crate::pc_frame::PC_KEY..crate::pc_frame::PC_KEY + 3).contains(&key) => l.size[1] as f32,
            Some(l) if key == l.scene => l.shift[1].max(0.0) + l.size[1] as f32 * l.stretch[1],
            _ => 0.0,
        };
        let rows = if gs_rows > 0.0 && gs_rows + 1.0 < t.height as f32 {
            // Rounded up to 64 rows: the traced size picks the path
            // tracer's buffers and Ray Reconstruction's feature, and a few
            // rows' change (screen shake, layout) remade them, a hitch of
            // hundreds of ms (SOR_PT_ROWS_EXACT=1: old exact rows).
            let exact = ((gs_rows + 1.0) * size[1] as f32 / t.height as f32).ceil() as u32;
            let step = if pt_rows_exact() { 1 } else { 64 };
            (exact.div_ceil(step) * step).min(size[1])
        } else {
            0
        };
        let zpsm = d.psm;
        let tick = self.taa.ticks;
        let transient = self.size_is_transient();
        let host = &mut **self.scene.rt.as_mut().expect("enabled");
        // Real frames, for holding RR back on one-frame sizes.
        host.pt.note_tick(tick);
        host.pt.hold_new_sizes(transient);
        let up = self.rr_up_now(want_rr, key, size);
        let host = &mut **self.scene.rt.as_mut().expect("enabled");
        let (t, d) = (&self.targets[&key], &self.depths[&zkey]);
        let mut ran = false;
        let mut signal = None;
        #[cfg(windows)]
        if let RtBe::Dx(gpu) = &mut host.gpu {
            // Direct3D 12: recorded into sor-gpu's list (the tracer's own
            // legacy barriers between moves to and from COMMON); Ray
            // Reconstruction as on Vulkan (SOR_RR_DX12=0: the path
            // tracer's own denoiser).
            let (Some(cres), Some(zres)) = (t.tex.raw_dx12(), d._tex.raw_dx12()) else { return };
            // Used by raw resource: alive until the commands finish, even if
            // the renderer replaces the targets later in the frame.
            for k in [t.tex.keep_alive(), d._tex.keep_alive()] {
                enc.keep_alive(k);
            }
            let want_rr = want_rr && sor_fast::env::var("SOR_RR_DX12").map_or(true, |v| v != "0");
            let (rt, pt) = (&mut host.rt, &mut host.pt);
            let fence = gpu.fence().clone();
            let mut value = None;
            enc.record_dx12(|ctx, cmd| {
                value = dx_record(ctx, cmd, gpu, &[&cres, &zres], |gpu, imp| {
                    let common = rhi_dx12::windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COMMON;
                    let c = gpu.import_image(imp[0], TARGET_FORMAT_RT, size, common);
                    let z = gpu.import_image(imp[1], Format::Depth32Float, dsize, common);
                    let target = RtTarget { color: c, depth: z, gs_size, zpsm, rows };
                    ran = match rt.path_tracing() {
                        true if up => pt.up_render(gpu, rt, &target),
                        true => pt.render(gpu, rt, &target, want_rr),
                        false => rt.render(gpu, &target),
                    };
                    gpu.release_image(c);
                    gpu.release_image(z);
                });
            });
            if let Some(v) = value {
                enc.signal_dx12(fence, v);
            }
        }
        if let RtBe::Vk(gpu) = &mut host.gpu {
        let (color, color_view) = (t.tex.raw_vk(), t.view.raw_vk());
        let (depth, depth_view) = (d._tex.raw_vk(), d.view.raw_vk());
        // Used by raw handle (the tracer's own descriptor sets): kept alive
        // until this encoder's commands finish. A target replaced later in
        // the frame (render scale change, F1 Setup) was destroyed while the
        // command buffer still used it (validation: "bound VkImageView was
        // destroyed", then device lost).
        for k in [t.tex.keep_alive(), t.view.keep_alive(), d._tex.keep_alive(), d.view.keep_alive()] {
            enc.keep_alive(k);
        }
        enc.record_vk(|_, cb| {
            gpu.begin(cb);
            // sor-gpu keeps every image in GENERAL.
            let c = gpu.import_image(color, color_view, TARGET_FORMAT_RT, size, rhi_vk::ash::vk::ImageLayout::GENERAL);
            let z = gpu.import_image(depth, depth_view, Format::Depth32Float, dsize, rhi_vk::ash::vk::ImageLayout::GENERAL);
            let target = RtTarget { color: c, depth: z, gs_size, zpsm, rows };
            ran = match host.rt.path_tracing() {
                true if up => host.pt.up_render(gpu, &mut host.rt, &target),
                true => host.pt.render(gpu, &mut host.rt, &target, want_rr),
                false => host.rt.render(gpu, &target),
            };
            gpu.release_image(c);
            gpu.release_image(z);
            signal = Some(gpu.end());
        });
        }
        if let Some((sem, value)) = signal {
            enc.signal_vk(sem, value);
        }
        if ran {
            self.work[0] += 1;
        }
        if sor_fast::env::var_os("SOR_RT_DEBUG").is_some() {
            eprintln!("rt_run frame {} replay {:?} key {key:#x} zkey {zkey:#x} size {size:?} rows {rows} ran {ran} pc_slot {:?}", self.frame, self.replay.alpha, self.pc.layout.map(|_| self.pc.slot));
        }
        let rt = self.scene.rt.as_mut().expect("enabled");
        rt.ran_frame = ran.then_some(self.frame);
        self.scene.start_due = ran;
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() && self.frame % 60 == 0 {
            let s = rt.stats;
            eprintln!(
                "ray tracing {:?}: {} model draws ({} left out), {} level draws, {} triangles, {} instances ({} joined), {} BLAS builds ({} updates), {} lights, {} materials, cpu {:.2} ms, {} people whole, {} path tracing ways on",
                rt.quality(),
                s.model_draws,
                s.unseen,
                s.stage_draws,
                s.triangles,
                s.instances,
                s.joined,
                s.blas_builds,
                s.blas_updates,
                s.lights,
                s.materials,
                s.cpu_ms,
                s.whole,
                s.ways
            );
            if rt.path_tracing() {
                eprintln!("path tracing denoiser: {}", if rt.pt.active() { "DLSS Ray Reconstruction" } else { "own" });
            }
            if let Some(t) = { let GameRt { gpu, rt, .. } = &mut **rt; rt.gpu_times(gpu.dyn_gpu()) } {
                let parts: Vec<String> = sor_native::rt::game::PHASES
                    .iter()
                    .zip(t)
                    .map(|(n, ms)| format!("{n} {ms:.2}"))
                    .collect();
                eprintln!(
                    "ray tracing gpu ms: {} (total {:.2}; layers follow the jitter: {})",
                    parts.join(", "),
                    t.iter().sum::<f32>(),
                    sor_native::rt::game::layers_rejitter()
                );
            }
        }
    }
}

/// `SOR_FRESH_LIGHT`, on by default: the first picture of a step whose own
/// frame went untraced (`Renderer::unseen_light`) traces new bounced light.
/// `=0`: none does, and the bounced light is never renewed (game-step-test-v3).
fn fresh_light_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_FRESH_LIGHT").map_or(true, |v| v.trim() != "0"))
}

/// Records the tracer into sor-gpu's Direct3D 12 list: `targets` (resting
/// in DIRECT_QUEUE_COMMON) move to COMMON, which the tracer's legacy
/// barriers start from and `end` returns them to, then back to rest;
/// sor-gpu's heaps are set again after (the tracer sets its own). `f` gets
/// the targets in order. Returns the fence value the host's submit must
/// signal on the tracer's fence.
#[cfg(windows)]
fn dx_record(
    ctx: &rhi_dx12::Context,
    cmd: &rhi_dx12::gpu::Cmd,
    gpu: &mut RtDx12,
    targets: &[&rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Resource],
    f: impl FnOnce(&mut RtDx12, &[&rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Resource]),
) -> Option<u64> {
    use rhi_dx12::gpu::Layout;
    use rhi_dx12::windows::core::Interface;
    let list = cmd.list.cast::<rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList>().ok()?;
    let to: Vec<_> = targets.iter().map(|r| (*r, None, Layout::Rest, Layout::Common)).collect();
    rhi_dx12::gpu::layouts_on(&cmd.list, &to);
    gpu.begin(&list);
    f(gpu, targets);
    let value = gpu.end();
    gpu.host_signals();
    let back: Vec<_> = targets.iter().map(|r| (*r, None, Layout::Common, Layout::Rest)).collect();
    rhi_dx12::gpu::layouts_on(&cmd.list, &back);
    rhi_dx12::gpu::Rec { ctx, list: &cmd.list }.heaps();
    Some(value)
}

fn rr_quality(q: crate::UpscaleQuality) -> sor_upscale::RrQuality {
    use crate::UpscaleQuality as U;
    use sor_upscale::RrQuality as R;
    match q {
        U::Native => R::Dlaa,
        U::Quality => R::Quality,
        U::Balanced => R::Balanced,
        U::Performance => R::Performance,
        U::UltraPerformance => R::UltraPerformance,
    }
}

/// SOR_PT_ROWS_EXACT=1: path trace exactly the rows on screen (old; the
/// traced size then changed with small layout moves).
fn pt_rows_exact() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| std::env::var("SOR_PT_ROWS_EXACT").as_deref() == Ok("1"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_tracer_knows_the_area_with_the_games_lights_off() {
        let mut game = sor_native::lights::SceneLights { area: 0x52, ..Default::default() };
        game.players.push([1.0, 2.0, 3.0]);
        assert_eq!(super::scene_lights(&game, 0x52, true).players.len(), 1);
        // Nothing read: the lights of an older frame must not come through.
        let l = super::scene_lights(&game, 0x50, false);
        assert_eq!((l.area, l.players.len()), (0x50, 0));
    }
}
