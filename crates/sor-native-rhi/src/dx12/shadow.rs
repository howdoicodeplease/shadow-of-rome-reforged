//! Planar shadows on D3D12: the four passes of
//! `sor_native::backend::shadow`, recorded inside a hand-over. The
//! hand-over's target is left as it was found (render target state, bound
//! again afterwards).

use sor_fast::HashMap;
use std::sync::Arc;

use rhi_dx12::cmd::{transition_raw, Targets, Use};
use rhi_dx12::pipeline::{
    self as p, Binding, DescriptorSet, Kind as BindKind, Pipeline, SetLayout,
};
use rhi_dx12::resource::{Extent, Image, ImageUsage, Sampler};
use rhi_dx12::shader::{Shader, Stage};
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;
use rhi_dx12::Context;
use sor_native::items::PlanarShadows;

use super::{Draw, Dx12Native, COLOR_FORMAT, DEPTH_FORMAT};
use crate::prep_shadows::{CasterKey, SHADOW_WGSL};
use crate::Target;

const MASK_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
/// The casters: coverage (planar) or the light's depth (shadow map).
const CAST_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;

pub(super) struct ShadowState {
    /// Full-screen vertex stage, receivers, factor, multiply; the model's
    /// `fs_mask`.
    vs_full: Shader,
    fs_mask: Shader,
    /// a, b, params, the target's depth.
    set: SetLayout,
    /// params, factor, sampler.
    set_multiply: SetLayout,
    sampler: Sampler,
    recv: Pipeline,
    factor: Pipeline,
    multiply: Pipeline,
    casters: HashMap<CasterKey, Pipeline>,
    masks: Option<Masks>,
}

struct Masks {
    size: [u32; 2],
    cast: Image,
    recv: Image,
    factor: Image,
    /// Each mask's state after the last recorded list (all three move
    /// together).
    state: Use,
}

fn full(
    ctx: &Arc<Context>,
    vs: &Shader,
    fs: &Shader,
    format: DXGI_FORMAT,
    blend: Option<p::Blend>,
    set: &SetLayout,
) -> rhi_dx12::Result<Pipeline> {
    let color = [p::ColorTarget {
        format,
        blend,
        write: p::WRITE_ALL,
    }];
    Pipeline::graphics(
        ctx,
        &p::GraphicsDesc {
            vertex: vs,
            fragment: Some(fs),
            buffers: &[],
            topology: p::Topology::TriangleList,
            cull: p::Cull::None,
            front_ccw: true,
            color: &color,
            depth: None,
            sets: &[set],
            push: 0,
        },
    )
}

impl ShadowState {
    fn new(ctx: &Arc<Context>) -> rhi_dx12::Result<Self> {
        let vs_full = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Vertex, "vs_full")?;
        let fs_recv = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Fragment, "fs_recv")?;
        let fs_factor = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Fragment, "fs_factor")?;
        let fs_multiply = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Fragment, "fs_multiply")?;
        let fs_mask = Shader::from_wgsl(ctx, &super::model_src(crate::vk::persist_on()), Stage::Fragment, "fs_mask")?;
        let tex = |binding| Binding {
            binding,
            kind: BindKind::Texture,
            count: 1,
        };
        let uniform = Binding {
            binding: 2,
            kind: BindKind::Uniform,
            count: 1,
        };
        let set = SetLayout::new(ctx, &[tex(0), tex(1), uniform, tex(5)])?;
        let set_multiply = SetLayout::new(
            ctx,
            &[
                uniform,
                tex(3),
                Binding {
                    binding: 4,
                    kind: BindKind::Sampler,
                    count: 1,
                },
            ],
        )?;
        let sampler = Sampler::new(ctx, true, false)?;
        let recv = full(ctx, &vs_full, &fs_recv, MASK_FORMAT, None, &set)?;
        let factor = full(ctx, &vs_full, &fs_factor, MASK_FORMAT, None, &set)?;
        let mul = p::Blend {
            src: D3D12_BLEND_ZERO,
            dst: D3D12_BLEND_SRC_ALPHA,
            op: D3D12_BLEND_OP_ADD,
            src_alpha: D3D12_BLEND_ZERO,
            dst_alpha: D3D12_BLEND_ONE,
            op_alpha: D3D12_BLEND_OP_ADD,
        };
        let multiply = full(
            ctx,
            &vs_full,
            &fs_multiply,
            COLOR_FORMAT,
            Some(mul),
            &set_multiply,
        )?;
        Ok(ShadowState {
            vs_full,
            fs_mask,
            set,
            set_multiply,
            sampler,
            recv,
            factor,
            multiply,
            casters: HashMap::new(),
            masks: None,
        })
    }
}

impl ShadowState {
    pub(super) fn set(&self) -> &SetLayout {
        &self.set
    }

    pub(super) fn set_multiply(&self) -> &SetLayout {
        &self.set_multiply
    }
}

/// One shadow item, ready to record.
pub(super) struct ShadowDraw {
    recv_set: DescriptorSet,
    factor_set: DescriptorSet,
    multiply_set: DescriptorSet,
    /// Shadow map (else planar): the target's depth, read by the factor.
    map: Option<ID3D12Resource>,
    /// Caster pipeline, model sets, vertex count.
    casters: Vec<(CasterKey, [DescriptorSet; 2], u32, super::Roots)>,
}

impl Dx12Native {
    fn shadow_state(&mut self) -> Option<&mut ShadowState> {
        if self.shadow.is_none() {
            match ShadowState::new(&self.ctx) {
                Ok(s) => self.shadow = Some(Box::new(s)),
                Err(e) => {
                    eprintln!("native dx12: shadow shaders: {e}");
                    return None;
                }
            }
        }
        self.shadow.as_deref_mut()
    }

    fn caster_pipe(&mut self, key: CasterKey) -> bool {
        let ctx = self.ctx.clone();
        let (vs, model_set, tex_set) = (&self.parts.shaders[0], &self.parts.model_set, &self.parts.tex_set);
        let Some(st) = self.shadow.as_deref_mut() else {
            return false;
        };
        if st.casters.contains_key(&key) {
            return true;
        }
        let bit = match key.group {
            0 => D3D12_COLOR_WRITE_ENABLE_RED.0,
            1 => D3D12_COLOR_WRITE_ENABLE_GREEN.0,
            2 => D3D12_COLOR_WRITE_ENABLE_BLUE.0,
            _ => D3D12_COLOR_WRITE_ENABLE_ALPHA.0,
        } as u8;
        // Shadow map: the nearest depth to the light stays.
        let min = p::Blend {
            src: D3D12_BLEND_ONE,
            dst: D3D12_BLEND_ONE,
            op: D3D12_BLEND_OP_MIN,
            src_alpha: D3D12_BLEND_ONE,
            dst_alpha: D3D12_BLEND_ONE,
            op_alpha: D3D12_BLEND_OP_MIN,
        };
        let color = [
            p::ColorTarget {
                format: CAST_FORMAT,
                blend: key.map.then_some(min),
                write: bit,
            },
            p::ColorTarget {
                format: MASK_FORMAT,
                blend: None,
                write: if key.everywhere { bit } else { 0 },
            },
        ];
        let depth = p::Depth {
            format: DEPTH_FORMAT,
            test: true,
            write: false,
            compare: if key.depth_test {
                D3D12_COMPARISON_FUNC_GREATER_EQUAL
            } else {
                D3D12_COMPARISON_FUNC_ALWAYS
            },
        };
        let pipe = Pipeline::graphics(
            &ctx,
            &p::GraphicsDesc {
                vertex: vs,
                fragment: Some(&st.fs_mask),
                buffers: &[],
                topology: p::Topology::TriangleList,
                cull: p::Cull::None,
                front_ccw: true,
                color: &color,
                depth: Some(depth),
                sets: &[model_set, tex_set],
                push: 0,
            },
        );
        match pipe {
            Ok(pp) => {
                st.casters.insert(key, pp);
                true
            }
            Err(e) => {
                eprintln!("native dx12: shadow caster pipeline {key:?}: {e}");
                false
            }
        }
    }

    /// The masks at the target's pixel size (made again when it changes;
    /// the old ones wait for the slot's fence).
    fn shadow_masks(&mut self, size: [u32; 2]) -> bool {
        let ctx = self.ctx.clone();
        let Some(st) = self.shadow.as_deref_mut() else {
            return false;
        };
        if st.masks.as_ref().is_some_and(|m| m.size == size) {
            return true;
        }
        let make = |name, format| {
            Image::new(
                &ctx,
                size[0],
                size[1],
                format,
                ImageUsage::COLOR_TARGET | ImageUsage::SAMPLED,
                1,
                name,
            )
        };
        let (cast, recv, factor) = match (
            make("native shadow casters", CAST_FORMAT),
            make("native shadow receivers", MASK_FORMAT),
            make("native shadow factor", MASK_FORMAT),
        ) {
            (Ok(a), Ok(b), Ok(c)) => (a, b, c),
            _ => {
                eprintln!("native dx12: shadow masks: out of video memory");
                return false;
            }
        };
        if let Some(old) = st.masks.replace(Masks {
            size,
            cast,
            recv,
            factor,
            state: Use::UNDEFINED,
        }) {
            let g = &mut self.slots[self.cur].garbage;
            g.images.extend([old.cast, old.recv, old.factor]);
        }
        true
    }

    /// Prepares one shadow item (descriptor sets, caster records).
    pub(super) fn shadow_draws(
        &mut self,
        t: &Target,
        color_key: usize,
        depth_key: Option<usize>,
        s: &PlanarShadows,
        out: &mut Vec<Draw>,
    ) {
        let Some(prepared) = self.prep.prepare_shadows(t, s) else {
            return;
        };
        // The shadow map reads the target's depth: without a sampleable
        // one there is no shadow (its casters were drawn from the light).
        let map = prepared.params.map[0] > 0.5;
        let depth = depth_key.and_then(|k| self.depths.get(&k)).filter(|w| w.color.usage.contains(ImageUsage::SAMPLED)).map(|w| w.color.raw.clone());
        if map && depth.is_none() {
            return;
        }
        if self.shadow_state().is_none() || !self.shadow_masks(t.size) {
            return;
        }
        let ctx = self.ctx.clone();
        let mut casters = Vec::with_capacity(prepared.casters.len());
        let mut poses = HashMap::new();
        for (rec, key) in &prepared.casters {
            if !self.caster_pipe(*key) {
                continue;
            }
            if let Some(Draw::Scene { sets, count, roots, .. }) = self.scene_draw(&ctx, std::slice::from_ref(rec), &[0], &mut poses) {
                casters.push((*key, sets, count, roots));
            }
        }
        let u = {
            let slot = &mut self.slots[self.cur];
            slot.arena.alloc(&ctx, bytemuck::bytes_of(&prepared.params))
        };
        let usize_ = std::mem::size_of_val(&prepared.params) as u64;
        let recv_set = self.alloc_set(4);
        let factor_set = self.alloc_set(4);
        let multiply_set = self.alloc_set(5);
        let st = self.shadow.as_deref().expect("made above");
        let m = st.masks.as_ref().expect("made above");
        let Some(color) = self.colors.get(&color_key).map(|w| &w.color) else {
            return;
        };
        let slot = &self.slots[self.cur];
        let pool = &slot.pools[slot.pool_at];
        let ub = &slot.arena.chunks[u.0];
        pool.write_image(&recv_set, 0, 0, BindKind::Texture, color);
        pool.write_image(&recv_set, 1, 0, BindKind::Texture, color);
        // Binding 5 needs a view in both sets; the depth when there is one.
        let depth_img = depth_key.and_then(|k| self.depths.get(&k)).map(|w| &w.color).filter(|i| i.usage.contains(ImageUsage::SAMPLED));
        pool.write_image(&recv_set, 5, 0, BindKind::Texture, depth_img.unwrap_or(color));
        pool.write_image(&factor_set, 5, 0, BindKind::Texture, depth_img.unwrap_or(&m.recv));
        pool.write_buffer(&recv_set, 2, BindKind::Uniform, ub, u.1, usize_);
        pool.write_image(&factor_set, 0, 0, BindKind::Texture, &m.cast);
        pool.write_image(&factor_set, 1, 0, BindKind::Texture, &m.recv);
        pool.write_buffer(&factor_set, 2, BindKind::Uniform, ub, u.1, usize_);
        pool.write_buffer(&multiply_set, 2, BindKind::Uniform, ub, u.1, usize_);
        pool.write_image(&multiply_set, 3, 0, BindKind::Texture, &m.factor);
        pool.write_sampler(&multiply_set, 4, &st.sampler);
        out.push(Draw::Shadow(Box::new(ShadowDraw {
            recv_set,
            factor_set,
            multiply_set,
            map: if map { depth } else { None },
            casters,
        })));
    }

    /// Records one shadow item. On entry and exit the hand-over's colour
    /// target (`color`, `rtv`) is a bound render target and `dsv` its
    /// depth.
    pub(super) fn record_shadow(
        &mut self,
        cl: &ID3D12GraphicsCommandList,
        d: &ShadowDraw,
        color_key: usize,
        rtv: D3D12_CPU_DESCRIPTOR_HANDLE,
        dsv: Option<D3D12_CPU_DESCRIPTOR_HANDLE>,
        extent: Extent,
    ) {
        let ctx = self.ctx.clone();
        let Some(color) = self.colors.get(&color_key).map(|w| w.color.raw.clone()) else {
            return;
        };
        let color = &color;
        let Some(st) = self.shadow.as_deref_mut() else {
            return;
        };
        let Some(m) = st.masks.as_mut() else { return };
        let to_target = |cl: &ID3D12GraphicsCommandList, m: &mut Masks| {
            for img in [&m.cast, &m.recv, &m.factor] {
                transition_raw(cl, &img.raw, m.state, Use::COLOR_TARGET);
            }
            m.state = Use::COLOR_TARGET;
        };
        let to_sampled = |cl: &ID3D12GraphicsCommandList, img: &Image| {
            transition_raw(cl, &img.raw, Use::COLOR_TARGET, Use::SAMPLED)
        };
        let draw_full = |cl: &ID3D12GraphicsCommandList, pipe: &Pipeline, set: &DescriptorSet| {
            pipe.bind(cl);
            pipe.bind_set(cl, 0, set);
            // SAFETY: recording with pipeline, table and target set.
            unsafe { cl.DrawInstanced(3, 1, 0, 0) };
        };
        to_target(cl, m);
        let map = d.map.is_some();
        // 1. Receivers from the target's alpha tags (planar only: the
        // shadow map finds them by depth).
        if !map {
            transition_raw(cl, color, Use::COLOR_TARGET, Use::SAMPLED);
        }
        let clear = Some([0.0; 4]);
        rhi_dx12::cmd::begin_rendering(
            &ctx,
            cl,
            &Targets {
                color: &[(m.recv.rtv(), clear)],
                depth: None,
                extent,
            },
        );
        if !map {
            draw_full(cl, &st.recv, &d.recv_set);
            transition_raw(cl, color, Use::SAMPLED, Use::COLOR_TARGET);
        }
        // 2. Casters: into `cast` (cleared: no coverage, or the far end of
        // the light's view) and, for falls-on-everything ones, `recv`;
        // planar ones depth tested, never written.
        let cast_clear = Some(if map { [1.0; 4] } else { [0.0; 4] });
        rhi_dx12::cmd::begin_rendering(
            &ctx,
            cl,
            &Targets {
                color: &[(m.cast.rtv(), cast_clear), (m.recv.rtv(), None)],
                depth: dsv.map(|h| (h, None)),
                extent,
            },
        );
        for (key, sets, count, roots) in &d.casters {
            let Some(pp) = st.casters.get(key) else {
                continue;
            };
            pp.bind(cl);
            pp.bind_set(cl, 0, &sets[0]);
            pp.bind_set(cl, 1, &sets[1]);
            super::bind_roots(pp, cl, roots);
            // SAFETY: as above.
            unsafe { cl.DrawInstanced(*count, 1, 0, 0) };
        }
        // 3. The factor (the shadow map's reads the target's depth).
        if let Some(z) = &d.map {
            transition_raw(cl, z, Use::DEPTH_TARGET, Use::SAMPLED);
        }
        to_sampled(cl, &m.cast);
        to_sampled(cl, &m.recv);
        rhi_dx12::cmd::begin_rendering(
            &ctx,
            cl,
            &Targets {
                color: &[(m.factor.rtv(), Some([1.0; 4]))],
                depth: None,
                extent,
            },
        );
        draw_full(cl, &st.factor, &d.factor_set);
        if let Some(z) = &d.map {
            transition_raw(cl, z, Use::SAMPLED, Use::DEPTH_TARGET);
        }
        // 4. The multiply, over the target; then the hand-over's targets
        // are bound again for what follows.
        to_sampled(cl, &m.factor);
        rhi_dx12::cmd::begin_rendering(
            &ctx,
            cl,
            &Targets {
                color: &[(rtv, None)],
                depth: None,
                extent,
            },
        );
        draw_full(cl, &st.multiply, &d.multiply_set);
        rhi_dx12::cmd::begin_rendering(
            &ctx,
            cl,
            &Targets {
                color: &[(rtv, None)],
                depth: dsv.map(|h| (h, None)),
                extent,
            },
        );
        // Back to render targets on the next item (cast, recv, factor are
        // all sampled now).
        m.state = Use::SAMPLED;
        let _ = &st.vs_full;
    }
}
