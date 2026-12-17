//! Ray tracing and PBR in the frame (`sor_native::rt::game`).
//!
//! The native characters and level parts drawn this frame are collected as
//! they are drawn (with the view changes and `XYOFFSET` the renderer gave
//! them). Right after the frame's last one, before the game's screen
//! effects and HUD, [`Renderer::rt_run`] traces them and composites
//! shadows, ambient occlusion, bounce light, reflections and PBR
//! highlights into that frame buffer. The GS path and the native backends
//! (Vulkan, D3D12) have finished their draws into it by then
//! (`rhi_flush`), and everything here is ordinary wgpu work on the same
//! device, so it runs the same on all of them.
//!
//! Setting: `Settings::ray_tracing` (0 off .. 4 ultra; F1 > Display), or
//! `SOR_RT=off|shadows|medium|high|ultra` over it. Needs a device made
//! with `sor_rt_token::FEATURES` (see [`request_features`]).

use sor_native::items::{ModelSet, StageSet};
use sor_native::rt::game::{GameRt, RtTarget};
use sor_native::rt::RtQuality;

use crate::{Batch, Command, Renderer};

/// Ray tracing styles (`set_ray_tracing_style`): faithful keeps the game's
/// look (only characters cast shadows, a brightness floor, subtle bounce
/// light); full lets everything cast shadows, drops the floor and doubles
/// the bounce light. `SOR_RT_STYLE` overrides.
pub const RT_STYLES: [&str; 2] = ["faithful", "full"];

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
    let v = std::env::var("SOR_RT").ok()?;
    let v = v.trim().to_ascii_lowercase();
    RT_LEVELS
        .iter()
        .position(|&n| n == v)
        .map(|i| i as u8)
        .or_else(|| v.parse::<u8>().ok().map(|n| n.min(4)))
}

/// Lets wgpu's Direct3D 12 backend compile with DXC (shader model 6.5+,
/// which ray queries need) by handing it the DXC that rhi-dx12 finds in the
/// Windows SDK; wgpu alone only looks on the DLL path and otherwise falls
/// back to FXC (shader model 5.1, no ray tracing). Call on the instance
/// descriptor before creating the instance. `WGPU_DX12_COMPILER` (wgpu's
/// own switch) or `SOR_DX12_WGPU_FXC=1` leave wgpu's choice.
pub fn instance_options(desc: &mut wgpu::InstanceDescriptor) {
    #[cfg(windows)]
    {
        if desc.backends.contains(wgpu::Backends::DX12) && std::env::var_os("WGPU_DX12_COMPILER").is_none() {
            if let Some(path) = rhi_dx12::shader::dxc_for_wgpu() {
                eprintln!("sor-render: Direct3D 12 shaders compile with DXC at {}", path.display());
                desc.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::DynamicDxc { dxc_path: path.display().to_string() };
            }
        }
    }
    #[cfg(not(windows))]
    let _ = desc;
}

/// Adds what ray tracing needs to a device descriptor when the adapter
/// can trace (`SOR_RT_DEVICE=0` leaves the device as before). Call before
/// creating the renderer's device; without it the setting does nothing.
pub fn request_features(adapter: &wgpu::Adapter, desc: &mut wgpu::DeviceDescriptor) {
    if std::env::var("SOR_RT_DEVICE").is_ok_and(|v| v == "0") || !sor_rt_token::supported(adapter) {
        return;
    }
    desc.required_features |= sor_rt_token::FEATURES;
    desc.required_limits = sor_rt_token::limits(adapter, desc.required_limits.clone());
    desc.experimental_features = sor_rt_token::experimental();
    // GPU time per ray tracing phase in the stats line.
    let times = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if std::env::var("SOR_RT_GPU_TIMES").is_ok_and(|v| v == "1")
        && adapter.features().contains(times)
    {
        desc.required_features |= times;
    }
}

/// This frame's collected items and where they were drawn.
#[derive(Default)]
pub(crate) struct RtFrame {
    /// (frame buffer key, depth key, item) in draw order.
    items: Vec<(u32, u32, Collected)>,
}

enum Collected {
    Models(ModelSet),
    Stage(StageSet),
}

impl Renderer {
    /// Whether this device can ray trace.
    pub fn ray_tracing_supported(&self) -> bool {
        GameRt::supported(&self.device)
    }

    /// Ray tracing preset: 0 off, 1 shadows, 2 medium, 3 high, 4 ultra.
    pub fn set_ray_tracing(&mut self, level: u8) {
        self.settings.ray_tracing = level.min(4);
        self.rt_apply();
    }

    /// Ray tracing style: false faithful, true full ([`RT_STYLES`]).
    pub fn set_ray_tracing_style(&mut self, full: bool) {
        self.scene.rt_full = full;
        self.rt_apply();
    }

    /// Makes the tracer (when the device can) and gives it the preset.
    pub(crate) fn rt_apply(&mut self) {
        let level = env_level().unwrap_or(self.settings.ray_tracing);
        if self.scene.rt.is_none() {
            if !GameRt::supported(&self.device) {
                if level > 0 {
                    eprintln!(
                        "sor-render: ray tracing is set to {} but this device was made without ray queries (GPU, driver or, on Direct3D 12, no DXC); it stays off",
                        RT_LEVELS[level.min(4) as usize]
                    );
                }
                return;
            }
            self.scene.rt = Some(Box::new(GameRt::new(
                &self.device,
                &self.queue,
                crate::TARGET_FORMAT,
            )));
        }
        let full = match std::env::var("SOR_RT_STYLE").as_deref() {
            Ok("full") => true,
            Ok("faithful") => false,
            _ => self.scene.rt_full,
        };
        let rt = self.scene.rt.as_mut().expect("made above");
        rt.set_full(full);
        rt.set_quality(quality(level));
        if !rt.enabled() {
            self.scene.rt_frame = RtFrame::default();
        }
    }

    pub(crate) fn rt_enabled(&self) -> bool {
        self.scene.rt.as_ref().is_some_and(|r| r.enabled())
    }

    /// The indices of `cmds` after which a frame's ray tracing runs: each
    /// frame's last native model or level item.
    pub(crate) fn rt_points(&self, cmds: &[Command]) -> Vec<usize> {
        if !self.rt_enabled() && !self.atmos_on() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut last = None;
        for (i, c) in cmds.iter().enumerate() {
            match c {
                Command::VSync { .. } => {
                    out.extend(last.take());
                }
                Command::Native { frame, anchor, .. } => {
                    let item = self
                        .native
                        .get(frame)
                        .and_then(|f| f.entries.get(*anchor as usize))
                        .map(|e| &e.item);
                    if matches!(
                        item,
                        Some(sor_native::Item::Models(_) | sor_native::Item::Stage(_))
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
        if self.rt_enabled() {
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

    /// A texture a native draw used (once per texture while tracing).
    /// Hands ray tracing a texture's pack maps (`_normal`, `_roughness`,
    /// `_metal`, `_ao`), looked up once per texture while it is on.
    pub(crate) fn rt_pack_maps(&mut self, tex0: u64, ctx: &sor_gs::draw::NativeCtx, mem: &sor_gs::LocalMemory) {
        let Some(rt) = self.scene.rt.as_ref() else { return };
        let Some(nt) = ctx.texture(tex0) else { return };
        let t = nt.texture.get(mem);
        if !rt.wants_maps(t.id) {
            return;
        }
        let id = t.id;
        let r = self.texture_replacer.as_mut().and_then(|r| r.replace(t));
        let maps: Vec<sor_native::rt::game::PackMap> = r
            .as_ref()
            .map(|r| {
                r.maps
                    .iter()
                    .map(|m| sor_native::rt::game::PackMap { kind: m.kind, width: m.width, height: m.height, texels: &m.texels })
                    .collect()
            })
            .unwrap_or_default();
        if let Some(rt) = self.scene.rt.as_mut() {
            rt.add_texture_maps(id, &maps);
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

    /// Traces this frame's collected items and composites the result into
    /// the frame buffer most of them were drawn to.
    pub(crate) fn rt_run(&mut self, enc: &mut wgpu::CommandEncoder, b: &mut Batch) {
        let frame = std::mem::take(&mut self.scene.rt_frame);
        if frame.items.is_empty() || !self.rt_enabled() {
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
        self.rhi_flush(enc);
        let rt = self.scene.rt.as_mut().expect("enabled");
        for (k, z, c) in frame.items {
            if (k, z) != (key, zkey) {
                continue;
            }
            match c {
                Collected::Models(s) => rt.add_models(&s),
                Collected::Stage(s) => rt.add_stage(&s),
            }
        }
        let t = &self.targets[&key];
        let d = &self.depths[&zkey];
        let target = RtTarget {
            color: &t.tex,
            depth: &d._tex,
            gs_size: [t.width as f32, t.height as f32],
            zpsm: d.psm,
        };
        if rt.render(enc, &target) {
            self.work[0] += 1;
            // Submit here so the GPU timestamps can be read back.
            if std::env::var("SOR_RT_GPU_TIMES").is_ok_and(|v| v == "1") {
                let done =
                    std::mem::replace(enc, self.device.create_command_encoder(&Default::default()));
                let mut cbs = std::mem::take(&mut self.scene.queued);
                cbs.push(done.finish());
                let index = self.queue.submit(cbs);
                if let (Some(r), Some(i)) = (self.scene.rhi.as_mut(), index.as_ref()) {
                    r.submitted(i);
                }
                if let Some(rt) = self.scene.rt.as_mut() {
                    rt.submitted();
                }
            }
        }
        let rt = self.scene.rt.as_mut().expect("enabled");
        if std::env::var_os("SOR_RENDER_STATS").is_some() && self.frame % 60 == 0 {
            let s = rt.stats;
            eprintln!(
                "ray tracing {:?}: {} model draws, {} level draws, {} triangles, {} instances, {} BLAS builds, {} lights, {} materials, cpu {:.2} ms",
                rt.quality(),
                s.model_draws,
                s.stage_draws,
                s.triangles,
                s.instances,
                s.blas_builds,
                s.lights,
                s.materials,
                s.cpu_ms
            );
            if let Some(t) = rt.gpu_times() {
                let parts: Vec<String> = sor_native::rt::game::PHASES
                    .iter()
                    .zip(t)
                    .map(|(n, ms)| format!("{n} {ms:.2}"))
                    .collect();
                eprintln!(
                    "ray tracing gpu ms: {} (total {:.2})",
                    parts.join(", "),
                    t.iter().sum::<f32>()
                );
            }
        }
    }
}
