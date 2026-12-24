//! The GS draw path on the native backend (Vulkan or D3D12): each flush's runs of
//! draws are recorded by `sor_native_rhi` instead of wgpu render passes.
//!
//! The hand-over is per run: an empty wgpu pass on the run's target (and
//! depth buffer, cleared there when fresh) with every texture bind group
//! of the run set, so wgpu puts the attachments in their attachment
//! layouts and the textures in their shader-read layouts, and its tracking
//! stays right; then the backend's command buffer, with all the runs,
//! follows wgpu's in the same submission. `SOR_NATIVE_RHI_GS=0` keeps the
//! GS path on wgpu.

use sor_native_rhi::gs::{GsBatch, GsDraw, GsPass, GsPipe};

use crate::native_scene::{NativeScene, Rhi};
use crate::{Batch, Bind, PipeKey, Recorded, Renderer, TexBind, Uniforms};

fn bind_of<'a>(r: &'a Recorded, dummy: &'a Bind, textures: &'a std::collections::HashMap<u64, crate::CachedTex>) -> &'a Bind {
    match &r.tex_bind {
        TexBind::None => dummy,
        TexBind::Cached(id) => textures.get(id).map_or(dummy, |t| &t.bind),
        TexBind::TargetCopy(bg) => bg,
    }
}

fn gs_wanted() -> bool {
    std::env::var("SOR_NATIVE_RHI_GS").map_or(true, |v| v != "0")
}

impl Renderer {
    /// Whether GS draws go to the native backend.
    pub(crate) fn gs_on_rhi(&mut self) -> bool {
        if self.scene.gs_rhi_off {
            return false;
        }
        let ok = match self.scene.rhi.as_mut() {
            Some(Rhi::Vk(r)) => gs_wanted() && r.gs_ready(),
            #[cfg(windows)]
            Some(Rhi::Dx12(r)) => gs_wanted() && r.gs_ready(),
            None => false,
        };
        if !ok {
            self.scene.gs_rhi_off = true;
        }
        ok
    }

    /// Draws a flush's runs (see `Renderer::flush`) through the backend.
    /// Runs go in groups: a group ends before a run that renders into a
    /// texture an earlier run of the group samples, or samples one it
    /// renders into (the hand-overs of a group all come before its
    /// commands, so each texture must want one layout through the group).
    pub(crate) fn flush_rhi(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        draws: Vec<Recorded>,
        runs: Vec<(usize, usize, Option<u32>)>,
        pipe_for: impl Fn(&Recorded, Option<u32>) -> PipeKey,
    ) {
        let dummy: &Bind = self.dummy_bind.as_ref().expect("made in flush");
        let textures = &self.textures;
        // Groups of runs.
        let mut groups: Vec<Vec<usize>> = Vec::new();
        {
            let mut cur: Vec<usize> = Vec::new();
            let mut sampled: Vec<&gpu::Texture> = Vec::new();
            let mut attached: Vec<&gpu::Texture> = Vec::new();
            for (ri, &(i, j, zbp)) in runs.iter().enumerate() {
                let fbp = draws[i].fbp;
                let color = if draws[i].ui {
                    match self.ui.layers.get(&fbp) {
                        Some(l) => &l.tex,
                        None => continue,
                    }
                } else {
                    &self.targets[&fbp].tex
                };
                let depth = zbp.and_then(|z| self.depths.get(&z)).map(|d| &d._tex);
                let reads: Vec<&gpu::Texture> =
                    draws[i..j].iter().flat_map(|r| bind_of(r, dummy, textures).texs.iter()).collect();
                let conflict = sampled.contains(&color)
                    || depth.is_some_and(|z| sampled.contains(&z))
                    || reads.iter().any(|t| attached.contains(t));
                if conflict && !cur.is_empty() {
                    groups.push(std::mem::take(&mut cur));
                    sampled.clear();
                    attached.clear();
                }
                cur.push(ri);
                sampled.extend(reads);
                attached.push(color);
                attached.extend(depth);
            }
            if !cur.is_empty() {
                groups.push(cur);
            }
        }
        self.scene.start_recording();
        let [sx, sy] = self.settings.scale;
        let mut cleared = Vec::new();
        self.scene.gs_flushes += 1;
        let id = self.scene.gs_flushes;
        // D3D12: every group's hand-over first, in one submission, then
        // the groups in one list that moves textures between groups itself
        // (`encode_gs_many`); each submission there costs CPU time.
        #[cfg(windows)]
        let one_list = matches!(self.scene.rhi.as_ref(), Some(Rhi::Dx12(_))) && std::env::var("SOR_DX12_GS_SPLIT").map_or(true, |v| v != "1");
        #[cfg(windows)]
        let mut pending: Vec<GsBatch> = Vec::new();
        for group in &groups {
            let mut passes = Vec::with_capacity(group.len());
            for &ri in group {
                let (i, j, zbp) = runs[ri];
                let fbp = draws[i].fbp;
                let target = &self.targets[&fbp];
                let color_view = if draws[i].ui {
                    match self.ui.layers.get(&fbp) {
                        Some(l) => &l.view,
                        None => continue,
                    }
                } else {
                    &target.view
                };
                let depth_view = zbp.and_then(|z| self.depths.get(&z)).map(|d| &d.view);
                let clear_depth = zbp.is_some_and(|z| self.fresh_depth.contains(&z) && !cleared.contains(&z));
                let (tw, th) = (target.tex.width(), target.tex.height());
                let fx = |v: u32| ((v as f32 * sx).round() as u32).min(tw);
                let fy = |v: u32| ((v as f32 * sy).round() as u32).min(th);
                let mut out = Vec::with_capacity(j - i);
                for r in &draws[i..j] {
                    let (x0, y0) = (fx(r.scissor[0]), fy(r.scissor[1]));
                    let (x1, y1) = (fx(r.scissor[2]), fy(r.scissor[3]));
                    if x1 <= x0 || y1 <= y0 || r.count == 0 {
                        continue;
                    }
                    let k = pipe_for(r, zbp);
                    out.push(GsDraw {
                        pipe: GsPipe { blend: k.blend.map(|b| (b.src, b.dst, b.op)), write_mask: k.write_mask, depth: k.depth, ui: k.ui },
                        uniform_offset: r.uniform_offset,
                        views: &bind_of(r, dummy, textures).views,
                        first: r.first,
                        count: r.count,
                        scissor: [x0, y0, x1 - x0, y1 - y0],
                        blend_constant: r.blend_constant as f32,
                    });
                }
                // The hand-over (also clears a fresh depth buffer, as the
                // wgpu path's pass does).
                {
                    let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                        label: Some("gs hand-over"),
                        color_attachments: &[Some(gpu::RenderPassColorAttachment {
                            view: color_view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: depth_view.map(|v| gpu::RenderPassDepthStencilAttachment {
                            view: v,
                            depth_ops: Some(gpu::Operations {
                                load: if clear_depth { gpu::LoadOp::Clear(0.0) } else { gpu::LoadOp::Load },
                                store: gpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    // Each bind group once: setting it again adds nothing to
                    // what wgpu tracks.
                    let mut set: Vec<*const Bind> = Vec::new();
                    for r in &draws[i..j] {
                        let bind = bind_of(r, dummy, textures);
                        if !set.contains(&std::ptr::from_ref(bind)) {
                            set.push(bind);
                            pass.set_bind_group(1, &bind.group, &[]);
                        }
                    }
                }
                if let Some(z) = zbp {
                    cleared.push(z);
                }
                self.work[0] += 1;
                passes.push(GsPass { color: color_view, size: [tw, th], depth: depth_view, draws: out });
            }
            let batch = GsBatch {
                id,
                uniforms: &b.uniforms,
                uniform_size: std::mem::size_of::<Uniforms>() as u64,
                vertices: bytemuck::cast_slice(&b.vertices),
                passes,
            };
            #[cfg(windows)]
            if one_list {
                pending.push(batch);
                continue;
            }
            let done = std::mem::replace(enc, self.device.create_command_encoder(&Default::default()));
            match self.scene.rhi.as_mut() {
                Some(Rhi::Vk(r)) => {
                    self.scene.queued.push(done.finish());
                    if let Some(cb) = r.encode_gs(&batch) {
                        self.scene.queued.push(cb);
                    }
                }
                // D3D12: wgpu's work so far (hand-overs included) goes to
                // the queue first, then ours, on the same queue.
                #[cfg(windows)]
                Some(Rhi::Dx12(r)) => {
                    let mut cbs = self.scene.queued.take();
                    cbs.push(done.finish());
                    self.queue.submit(cbs);
                    if !r.encode_gs(&batch) {
                        // A texture format or handle it cannot take: later
                        // flushes stay on wgpu.
                        eprintln!("sor-render: GS draws on D3D12 off (a target or texture it cannot use); drawing them with wgpu");
                        self.scene.gs_rhi_off = true;
                    }
                }
                None => self.scene.queued.push(done.finish()),
            }
        }
        #[cfg(windows)]
        if !pending.is_empty() {
            let done = std::mem::replace(enc, self.device.create_command_encoder(&Default::default()));
            let mut cbs = self.scene.queued.take();
            cbs.push(done.finish());
            self.queue.submit(cbs);
            if let Some(Rhi::Dx12(r)) = self.scene.rhi.as_mut() {
                if !r.encode_gs_many(&pending) {
                    eprintln!("sor-render: GS draws on D3D12 off (a target or texture it cannot use); drawing them with wgpu");
                    self.scene.gs_rhi_off = true;
                }
            }
        }
        self.fresh_depth.retain(|d| !cleared.contains(d));
        b.uniforms.clear();
        b.vertices.clear();
    }
}

/// Whether [`fs_hook`] would give a hook (a native backend records
/// full-screen passes).
pub(crate) fn fs_hook_available(scene: &NativeScene) -> bool {
    !(std::env::var("SOR_NATIVE_RHI_POST").is_ok_and(|v| v == "0") || scene.gs_rhi_off) && scene.rhi.is_some()
}

/// The post chain's and present pass's hook (`post::Hook`): each pass
/// recorded on the native backend after its hand-over. `None` when there
/// is no backend for them (`SOR_NATIVE_RHI_POST=0` keeps them on wgpu).
pub(crate) fn fs_hook<'a>(
    scene: &'a mut NativeScene,
    device: &'a gpu::Device,
    queue: &'a gpu::Queue,
) -> Option<impl FnMut(&mut gpu::CommandEncoder, &sor_native_rhi::fs::FsPass) -> bool + 'a> {
    if std::env::var("SOR_NATIVE_RHI_POST").is_ok_and(|v| v == "0") || scene.gs_rhi_off {
        return None;
    }
    scene.rhi.as_ref()?;
    #[cfg(not(windows))]
    let _ = queue;
    Some(move |enc: &mut gpu::CommandEncoder, fp: &sor_native_rhi::fs::FsPass| -> bool {
        scene.start_recording();
        match scene.rhi.as_mut() {
            Some(Rhi::Vk(r)) => {
                if !r.fs_supported(fp.format) {
                    return false;
                }
                let done = std::mem::replace(enc, device.create_command_encoder(&Default::default()));
                scene.queued.push(done.finish());
                match r.encode_fs(fp) {
                    Some(cb) => {
                        scene.queued.push(cb);
                        true
                    }
                    None => false,
                }
            }
            // D3D12: wgpu's work so far (the hand-over included) goes to
            // the queue first, then the pass, on the same queue.
            #[cfg(windows)]
            Some(Rhi::Dx12(r)) => {
                if !r.fs_supported(fp.format) {
                    return false;
                }
                let done = std::mem::replace(enc, device.create_command_encoder(&Default::default()));
                let mut cbs = scene.queued.take();
                cbs.push(done.finish());
                queue.submit(cbs);
                r.encode_fs(fp)
            }
            None => false,
        }
    })
}

impl Renderer {
    /// Submits the native backend's queued command buffers, then `enc`.
    pub(crate) fn submit_with_native(&mut self, enc: gpu::CommandEncoder) {
        self.scene.start_recording();
        let mut cbs = self.scene.queued.take();
        cbs.push(enc.finish());
        let index = self.queue.submit(cbs);
        if let (Some(r), Some(i)) = (self.scene.rhi.as_mut(), Some(&index)) {
            r.submitted(i);
        }
    }
}
