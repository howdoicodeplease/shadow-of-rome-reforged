//! Full-screen passes on D3D12 ([`crate::fs`]): the post chain and the
//! present pass, each recorded into the caller's encoder (or, the old way,
//! executed on the shared queue right after the integration submits its
//! work), its hand-over included (an
//! empty wgpu pass on the destination with the pass's bind group set, so
//! the destination is in its render-target state and the textures read
//! in wgpu's shader-read state). Nothing here changes a wgpu texture's
//! state.

use sor_fast::HashMap;
use std::sync::Arc;

use rhi_dx12::cmd::{Targets, Use};
use rhi_dx12::pipeline::{self as p, Binding, DescriptorSet, Kind as BindKind, Pipeline, SetLayout};
use rhi_dx12::resource::{Extent, Sampler};
use rhi_dx12::shader::{Shader, Stage};
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::core::Interface;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;
use rhi_dx12::Context;

use super::gs::{dxgi, factor, op};
use super::{alloc_in, Dx12Native, COLOR_FORMAT};
use crate::fs::{FsBinding, FsPass, FsShader};

/// Group 0 after the uniform block: (binding, texture?) in pass order.
type Sig = Vec<(u32, bool)>;

#[derive(Clone, PartialEq, Eq, Hash)]
struct FsKey {
    shader: FsShader,
    entry: &'static str,
    format: i32,
    blend: Option<(gpu::BlendFactor, gpu::BlendFactor, gpu::BlendOperation)>,
    sig: Sig,
}

pub(super) struct FsState {
    shaders: HashMap<(FsShader, &'static str), Shader>,
    layouts: HashMap<(FsShader, Sig), SetLayout>,
    pipes: HashMap<FsKey, Pipeline>,
    /// `LinearClamp`: linear, no mip filtering, clamped (wgpu's defaults
    /// otherwise: LOD 0..32, no anisotropy).
    linear_clamp: Sampler,
}

impl FsState {
    fn new(ctx: &Arc<Context>) -> rhi_dx12::Result<Self> {
        let linear_clamp = Sampler::from_desc(
            ctx,
            &D3D12_SAMPLER_DESC {
                Filter: D3D12_FILTER_MIN_MAG_LINEAR_MIP_POINT,
                AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
                AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
                AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
                MipLODBias: 0.0,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
                BorderColor: [0.0; 4],
                MinLOD: 0.0,
                MaxLOD: 32.0,
            },
        )?;
        Ok(FsState { shaders: HashMap::new(), layouts: HashMap::new(), pipes: HashMap::new(), linear_clamp })
    }

    fn shader(&mut self, ctx: &Arc<Context>, s: FsShader, entry: &'static str, stage: Stage) -> bool {
        if self.shaders.contains_key(&(s, entry)) {
            return true;
        }
        match Shader::from_wgsl(ctx, s.wgsl(), stage, entry) {
            Ok(sh) => {
                self.shaders.insert((s, entry), sh);
                true
            }
            Err(e) => {
                eprintln!("native dx12: {s:?} {entry}: {e}");
                false
            }
        }
    }

    fn pipeline(&mut self, ctx: &Arc<Context>, key: &FsKey) -> bool {
        if self.pipes.contains_key(key) {
            return true;
        }
        if !self.shader(ctx, key.shader, "vs", Stage::Vertex) || !self.shader(ctx, key.shader, key.entry, Stage::Fragment) {
            return false;
        }
        let lk = (key.shader, key.sig.clone());
        if !self.layouts.contains_key(&lk) {
            let mut b = vec![Binding { binding: 0, kind: BindKind::Uniform, count: 1 }];
            for &(binding, tex) in &key.sig {
                b.push(Binding { binding, kind: if tex { BindKind::Texture } else { BindKind::Sampler }, count: 1 });
            }
            match SetLayout::new(ctx, &b) {
                Ok(l) => {
                    self.layouts.insert(lk.clone(), l);
                }
                Err(e) => {
                    eprintln!("native dx12: fs layout: {e}");
                    return false;
                }
            }
        }
        let blend = key.blend.map(|(s, d, o)| p::Blend {
            src: factor(s),
            dst: factor(d),
            op: op(o),
            src_alpha: D3D12_BLEND_ONE,
            dst_alpha: D3D12_BLEND_ZERO,
            op_alpha: D3D12_BLEND_OP_ADD,
        });
        let color = [p::ColorTarget { format: DXGI_FORMAT(key.format), blend, write: p::WRITE_ALL }];
        let pipe = Pipeline::graphics(
            ctx,
            &p::GraphicsDesc {
                vertex: &self.shaders[&(key.shader, "vs")],
                fragment: Some(&self.shaders[&(key.shader, key.entry)]),
                buffers: &[],
                topology: p::Topology::TriangleList,
                cull: p::Cull::None,
                front_ccw: true,
                color: &color,
                depth: None,
                sets: &[&self.layouts[&lk]],
                push: 0,
            },
        );
        match pipe {
            Ok(pp) => {
                self.pipes.insert(key.clone(), pp);
                true
            }
            Err(e) => {
                eprintln!("native dx12: fs pipeline {:?} {}: {e}", key.shader, key.entry);
                false
            }
        }
    }
}

impl Dx12Native {
    /// Whether a pass into `f` can be recorded here (check before the
    /// hand-over).
    pub fn fs_supported(&self, f: gpu::TextureFormat) -> bool {
        dxgi(f).is_some_and(|d| d != super::DEPTH_FORMAT)
    }

    /// Records one full-screen pass: into `enc`, after its hand-over, so
    /// it goes to the queue with the rest of the frame; without one on a
    /// list of our own, executed now (call right after submitting the work
    /// before it). False: nothing was drawn (wgpu draws it).
    pub fn encode_fs(&mut self, pass: &FsPass, enc: Option<&mut gpu::CommandEncoder>) -> bool {
        let ctx = self.ctx.clone();
        let Some(format) = dxgi(pass.format) else { return false };
        if self.fs.is_none() {
            match FsState::new(&ctx) {
                Ok(s) => self.fs = Some(Box::new(s)),
                Err(e) => {
                    eprintln!("native dx12: fs sampler: {e}");
                    return false;
                }
            }
        }
        // Shader views of the textures read: the GS path's cache (whole
        // textures, as `sor-render` makes its views).
        if !self.gs_ready() {
            return false;
        }
        let sig: Sig = pass.bindings.iter().map(|&(b, k)| (b, matches!(k, FsBinding::Texture(_)))).collect();
        let key = FsKey { shader: pass.shader, entry: pass.entry, format: format.0, blend: pass.blend, sig: sig.clone() };
        if !self.fs.as_deref_mut().expect("made above").pipeline(&ctx, &key) {
            return false;
        }
        let frame = self.frame;
        let mut views = Vec::with_capacity(pass.bindings.len());
        for &(b, k) in &pass.bindings {
            views.push((
                b,
                match k {
                    FsBinding::Texture(v) => match self.gs.as_deref_mut().expect("made above").view(&ctx, v, frame) {
                        Some(x) => Some(x),
                        None => return false,
                    },
                    FsBinding::LinearClamp => None,
                },
            ));
        }
        let dtex = pass.dst.texture();
        let rtv = if format == COLOR_FORMAT { self.wrap(dtex, false) } else { self.wrap_as(dtex, format) };
        let Some(rtv) = rtv else { return false };
        // The set: uniforms from the frame arena, then the bindings.
        let set: DescriptorSet = {
            let fs = self.fs.as_deref().expect("made above");
            alloc_in(&ctx, &mut self.slots[self.cur], &fs.layouts[&(pass.shader, sig)])
        };
        {
            let slot = &mut self.slots[self.cur];
            let u = slot.arena.alloc(&ctx, pass.uniforms);
            let pool = &slot.pools[slot.pool_at];
            pool.write_buffer(&set, 0, BindKind::Uniform, &slot.arena.chunks[u.0], u.1, pass.uniforms.len() as u64);
            let gs = self.gs.as_deref().expect("made above");
            let fs = self.fs.as_deref().expect("made above");
            for &(b, v) in &views {
                match v {
                    Some(k) => pool.write_image(&set, b, 0, BindKind::Texture, gs.image(k)),
                    None => pool.write_sampler(&set, b, &fs.linear_clamp),
                }
            }
        }
        self.flush_uploads();
        if let Some(enc) = enc {
            // Used by raw handle: alive until the commands finish.
            enc.keep_alive(pass.dst.keep_alive());
            for &(_, k) in &pass.bindings {
                if let FsBinding::Texture(v) = k {
                    enc.keep_alive(v.keep_alive());
                }
            }
            let mut ok = true;
            enc.record_dx12(|_, cmd| match cmd.list.cast::<ID3D12GraphicsCommandList>() {
                Ok(cl) => self.record_fs(&cl, pass, rtv, &key, &set),
                Err(e) => {
                    eprintln!("native dx12: list: {e}");
                    ok = false;
                }
            });
            if ok {
                let v = self.ext_next;
                self.ext_next += 1;
                enc.signal_dx12(self.ext_fence.clone(), v);
                self.slots[self.cur].ext_wait = v;
                self.prep.stats.fs_passes += 1;
            }
            return ok;
        }
        let cl = match self.frames.begin() {
            Ok(cl) => cl.clone(),
            Err(e) => {
                eprintln!("native dx12: {e}");
                return false;
            }
        };
        self.record_fs(&cl, pass, rtv, &key, &set);
        if let Err(e) = self.frames.submit() {
            eprintln!("native dx12: submit: {e}");
        }
        self.slots[self.cur].wait = self.frames.last_value();
        self.prep.stats.fs_passes += 1;
        true
    }

    /// The pass's commands, into `cl`.
    fn record_fs(&self, cl: &ID3D12GraphicsCommandList, pass: &FsPass, rtv: D3D12_CPU_DESCRIPTOR_HANDLE, key: &FsKey, set: &DescriptorSet) {
        let ctx = &self.ctx;
        let dtex = pass.dst.texture();
        let [w, h] = pass.size;
        let colors = [(rtv, None)];
        // sor-gpu's textures rest in DIRECT_QUEUE_COMMON: move the target in
        // and back (wgpu left it as a render target).
        let moved = rhi_dx12::cmd::layouts_on().then(|| dtex.raw_dx12()).flatten();
        if let Some(r) = &moved {
            rhi_dx12::cmd::transition_raw(cl, r, Use::SAMPLED, Use::COLOR_TARGET);
        }
        rhi_dx12::cmd::begin_rendering(ctx, cl, &Targets { color: &colors, depth: None, extent: Extent { width: w, height: h } });
        let pipe = &self.fs.as_deref().expect("made above").pipes[key];
        pipe.bind(cl);
        pipe.bind_set(cl, 0, set);
        // SAFETY: recording with pipeline, table and target set. D3D12's
        // viewport is wgpu's (no flip).
        unsafe {
            if let Some([x, y, vw, vh]) = pass.viewport {
                cl.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: x, TopLeftY: y, Width: vw, Height: vh, MinDepth: 0.0, MaxDepth: 1.0 }]);
            }
            cl.DrawInstanced(3, 1, 0, 0);
        }
        rhi_dx12::cmd::end_rendering(ctx, &cl);
        if let Some(r) = &moved {
            rhi_dx12::cmd::transition_raw(cl, r, Use::COLOR_TARGET, Use::SAMPLED);
        }
    }
}
