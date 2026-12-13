//! Native Vulkan render targets and textures: the `sor-render` objects a
//! frame needs, without wgpu.
//!
//! The GS path treats frame buffers as memory addresses and draws into them
//! by `FBP`/`FBW`. [`Targets`] keeps one `Rgba16Float` image per frame
//! buffer and one `D32Float` image per depth buffer, plus the decoded GS
//! textures keyed by their content hash. It owns uploads and the format
//! conversion the old wgpu path did through `wgpu::Texture`.
//!
//! This module is the first half of the native frame: `sor-native-rhi`'s
//! `GsBatchVk` consumes the views made here. It compiles with the wgpu path
//! still present; the app does not use it yet.

use std::collections::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::cmd::{self, Use};
use rhi_vk::resource::{Buffer, Image, MemoryLocation};
use sor_gs::regs::psm;

/// The colour format the GS passes write (`Rgba16Float` in wgpu).
pub const COLOR_FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
/// The depth format the GS passes use (`Depth32Float` in wgpu).
pub const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

/// A depth buffer read as a texture (`gs.wgsl`'s `dtex`).
const DEPTH_READ: Use = Use {
    layout: vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
    stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
};
/// The format decoded GS textures are uploaded as.
pub const TEXTURE_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

/// How `sor-render` names a frame buffer: base page and width in 64-pixel
/// units, the same key the wgpu renderer uses.
pub fn tkey(fbp: u32, fbw: u32) -> u32 {
    fbp | (fbw.max(1) << 16)
}

/// A colour target.
pub struct Target {
    pub image: Image,
    /// GS pixels.
    pub width: u32,
    pub height: u32,
    /// The last draw wrote a 16-bit format (see `convert_draw`).
    pub wrote16: bool,
    /// The image has never been used, so its layout is still undefined.
    fresh: bool,
}

/// A depth buffer.
pub struct Depth {
    pub image: Image,
    /// `ZBUF.PSM`.
    pub psm: u8,
    pub width: u32,
    pub height: u32,
    fresh: bool,
}

/// A decoded GS texture, ready to sample.
pub struct Texture {
    pub image: Image,
    pub width: u32,
    pub height: u32,
}

/// Frame buffers, depth buffers and textures for one renderer.
pub struct Targets {
    ctx: Arc<rhi_vk::Context>,
    /// How many rendered pixels per GS pixel.
    pub scale: [f32; 2],
    targets: HashMap<u32, Target>,
    depths: HashMap<u32, Depth>,
    textures: HashMap<u64, Texture>,
    /// 1x1 grey, for a texture slot the first native frame does not fill
    /// (palette, frame-buffer source, destination copy).
    dummy: Image,
    /// 1x1 depth, for the depth-source slot when a draw samples none.
    dummy_depth: Image,
}

impl Targets {
    pub fn new(ctx: Arc<rhi_vk::Context>, scale: [f32; 2]) -> Self {
        let dummy = Image::new(
            &ctx,
            1,
            1,
            TEXTURE_FORMAT,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            1,
            "native dummy",
        )
        .expect("native vk: dummy texture");
        let src = Buffer::with_data(&ctx, &[0x80, 0x80, 0x80, 0x80], vk::BufferUsageFlags::TRANSFER_SRC, "dummy upload")
            .expect("native vk: dummy staging");
        ctx.submit_now(|cb| {
            cmd::transition(&ctx, cb, &dummy, Use::UNDEFINED, Use::COPY_DST);
            cmd::copy_buffer_to_image(&ctx, cb, &src, &dummy);
            cmd::transition(&ctx, cb, &dummy, Use::COPY_DST, Use::SAMPLED);
        })
        .expect("native vk: dummy upload");
        let dummy_depth = Image::new(
            &ctx,
            1,
            1,
            DEPTH_FORMAT,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            1,
            "native depth dummy",
        )
        .expect("native vk: depth dummy");
        ctx.submit_now(|cb| {
            cmd::transition(&ctx, cb, &dummy_depth, Use::UNDEFINED, DEPTH_READ);
        })
        .expect("native vk: depth dummy layout");
        Targets {
            ctx,
            scale: [scale[0].clamp(1.0, 16.0), scale[1].clamp(1.0, 16.0)],
            targets: HashMap::new(),
            depths: HashMap::new(),
            textures: HashMap::new(),
            dummy,
            dummy_depth,
        }
    }

    pub fn dummy_depth_view(&self) -> vk::ImageView {
        self.dummy_depth.view
    }

    /// The depth buffer for a sampled Z texture, by block page and width.
    pub fn depth_key(&self, page: u32, width: u32) -> Option<u32> {
        let want = page | (width << 16);
        self.depths.keys().copied().find(|&k| k & 0x1fff_ffff == want)
    }

    /// Any depth buffer based at `page` (the game reuses a page at a
    /// different width for a texture window).
    pub fn depth_key_page(&self, page: u32) -> Option<u32> {
        self.depths.keys().copied().find(|&k| k & 0xffff == page)
    }

    pub fn ctx(&self) -> &Arc<rhi_vk::Context> {
        &self.ctx
    }

    /// Rendered size of a GS rectangle.
    pub fn px(&self, w: u32, h: u32) -> (u32, u32) {
        let max = self.ctx.info.max_texture_2d;
        (
            ((w as f32 * self.scale[0]).round() as u32).clamp(1, max),
            ((h as f32 * self.scale[1]).round() as u32).clamp(1, max),
        )
    }

    /// A frame buffer's target, made (or grown) as the game needs it. The
    /// height must cover `lines` GS lines; like the wgpu renderer it keeps
    /// at least 512 lines and powers of two, so a depth buffer and its
    /// colour buffer stay the same size as the game grows them.
    pub fn ensure_target(&mut self, fbp: u32, fbw: u32, psm: u8, lines: u32) -> u32 {
        let fbw = fbw.max(1);
        let key = tkey(fbp, fbw);
        let width = fbw * 64;
        let height = lines.clamp(1, 2048).next_power_of_two().max(512).min(2048);
        if let Some(t) = self.targets.get(&key) {
            if t.height >= height {
                return key;
            }
        }
        let (pw, ph) = self.px(width, height);
        let image = Image::new(
            &self.ctx,
            pw,
            ph,
            COLOR_FORMAT,
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            1,
            "gs target",
        )
        .expect("native vk: colour target");
        let wrote16 = matches!(psm, psm::CT16 | psm::CT16S);
        self.targets.insert(key, Target { image, width, height, wrote16, fresh: true });
        key
    }

    pub fn target(&self, key: u32) -> &Target {
        &self.targets[&key]
    }

    pub fn has(&self, key: u32) -> bool {
        self.targets.contains_key(&key)
    }

    pub fn keys(&self) -> Vec<u32> {
        self.targets.keys().copied().collect()
    }

    pub fn target_mut(&mut self, key: u32) -> &mut Target {
        self.targets.get_mut(&key).expect("native vk: target")
    }

    /// A depth buffer for `zbp`, at the colour target's size.
    pub fn ensure_depth(&mut self, zbp: u32, zpsm: u8, width: u32, height: u32) -> u32 {
        let key = zbp | (width << 16) | ((height.next_power_of_two().trailing_zeros() & 7) << 29);
        let ok = self.depths.get(&key).is_some_and(|d| d.width == width && d.height == height);
        if !ok {
            let (pw, ph) = self.px(width, height);
            let image = Image::new(
                &self.ctx,
                pw,
                ph,
                DEPTH_FORMAT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
                1,
                "gs depth",
            )
            .expect("native vk: depth target");
            self.depths.insert(key, Depth { image, psm: zpsm, width, height, fresh: true });
        } else if let Some(d) = self.depths.get_mut(&key) {
            d.psm = zpsm;
        }
        key
    }

    pub fn depth(&self, key: u32) -> &Depth {
        &self.depths[&key]
    }

    pub fn depth_mut(&mut self, key: u32) -> &mut Depth {
        self.depths.get_mut(&key).expect("native vk: depth")
    }

    /// A decoded GS texture (RGBA8), uploaded once by content hash.
    pub fn texture(&mut self, id: u64, width: u32, height: u32, texels: &[u32]) -> bool {        if self.textures.contains_key(&id) {
            return false;
        }
        let mut bytes = Vec::with_capacity(texels.len() * 4);
        for t in texels {
            bytes.extend_from_slice(&t.to_le_bytes());
        }
        let image = Image::new(
            &self.ctx,
            width.max(1),
            height.max(1),
            TEXTURE_FORMAT,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            1,
            "gs texture",
        )
        .expect("native vk: texture");
        let src = Buffer::with_data(&self.ctx, &bytes, vk::BufferUsageFlags::TRANSFER_SRC, "gs texture upload")
            .expect("native vk: texture staging");
        let ctx = self.ctx.clone();
        ctx.submit_now(|cb| {
            cmd::transition(&ctx, cb, &image, Use::UNDEFINED, Use::COPY_DST);
            cmd::copy_buffer_to_image(&ctx, cb, &src, &image);
            cmd::transition(&ctx, cb, &image, Use::COPY_DST, Use::SAMPLED);
        })
        .expect("native vk: texture upload");
        self.textures.insert(id, Texture { image, width: width.max(1), height: height.max(1) });
        true
    }

    pub fn sampled(&self, id: u64) -> Option<&Texture> {
        self.textures.get(&id)
    }

    /// A 256x1 palette for a palettized read (T8H/T4HL/T4HH), uploaded by
    /// content. The image holds RGBA8; `gs.wgsl` reads it as texels.
    pub fn palette(&mut self, pal: &[u32; 256]) -> vk::ImageView {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for v in pal {
            h ^= *v as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let id = h | 0x8000_0000_0000_0000;
        self.texture(id, 256, 1, pal);
        self.sampled(id).expect("just uploaded").image.view
    }

    /// The 1x1 grey image used for slots the first native pass leaves empty.
    pub fn dummy_view(&self) -> vk::ImageView {
        self.dummy.view
    }

    /// Drops every target and texture; they are rebuilt from the game.
    pub fn clear(&mut self) {
        self.targets.clear();
        self.depths.clear();
        self.textures.clear();
    }
}

/// One draw's parameter block: `gs.wgsl`'s `Uniforms`, field for field.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct Uniforms {
    rt: [f32; 4],
    tex: [f32; 4],
    f0: [u32; 4],
    f1: [u32; 4],
    f2: [u32; 4],
    clampv: [u32; 4],
    f3: [u32; 4],
    fog: [f32; 4],
    texa: [f32; 4],
    zmap: [u32; 4],
    opt: [u32; 4],
    msk: [u32; 4],
    sc: [f32; 4],
}

/// `GpuVertex`: (location, byte offset) as `sor_native_rhi::gs::GS_ATTRS`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    color: [u8; 4],
    stq: [f32; 3],
    fog: f32,
}

const UNIFORM_STRIDE: usize = 256;

/// A draw waiting for its batch, and the target it samples (if any) so
/// `encode` can copy that target before the batch records.
struct Pending {
    draw: sor_native_rhi::vk::gs::GsDrawVk,
    source: Option<u32>,
    depth_source: Option<u32>,
}

/// A frame's GS draws, recorded into native Vulkan batches.
pub struct GsFrame {
    pub targets: Targets,
    native: sor_native_rhi::vk::VkNative,
    uniforms: Vec<u8>,
    vertices: Vec<u8>,
    passes: Vec<(u32, Option<u32>, Vec<Pending>)>,
    /// Sampled copies of frame buffers read by a later draw.
    scratch: HashMap<u32, Image>,
    /// Sampled copies of depth buffers read as Z textures.
    depth_scratch: HashMap<u32, Image>,
    batch_id: u64,
    /// Draws accepted since creation (for `SOR_NATIVE_VK_TRACE`).
    pub draws: u64,
    /// PC option: average every texel of a shrinking glow/blur source.
    pub smooth_glow: bool,
    /// PC option: filtered sampling of unscaled textures.
    pub smooth_textures: bool,
}

impl GsFrame {
    pub fn new(ctx: Arc<rhi_vk::Context>, scale: [f32; 2]) -> Result<Self, String> {
        let native = sor_native_rhi::vk::VkNative::new_native(ctx.clone()).map_err(|e| e.to_string())?;
        Ok(GsFrame {
            targets: Targets::new(ctx, scale),
            native,
            uniforms: Vec::new(),
            vertices: Vec::new(),
            passes: Vec::new(),
            scratch: HashMap::new(),
            depth_scratch: HashMap::new(),
            batch_id: 1,
            draws: 0,
            smooth_glow: true,
            smooth_textures: true,
        })
    }

    pub fn scale(&self) -> [f32; 2] {
        self.targets.scale
    }

    pub fn set_scale(&mut self, scale: [f32; 2]) {
        let s = [scale[0].clamp(1.0, 16.0), scale[1].clamp(1.0, 16.0)];
        if (s[0] - self.targets.scale[0]).abs() > 1e-4 || (s[1] - self.targets.scale[1]).abs() > 1e-4 {
            self.targets.scale = s;
            self.targets.clear();
        }
    }

    /// Turns one GS draw into a native batch entry: decoded or sampled
    /// textures, frame-buffer sources in any PSM view, depth buffers read
    /// as Z textures, palettes, FBMSK and the GS blend/depth state.
    pub fn draw(&mut self, d: &sor_gs::draw::Draw, mem: &sor_gs::LocalMemory) -> bool {
        let st = &d.state;
        let fbp = st.frame.fbp();
        let lowest = d.vertices.iter().fold(0.0f32, |m, v| m.max(v.y));
        let lines = (st.scissor.y1() + 1).min(lowest.ceil().max(0.0) as u32 + 2);
        let key = self.targets.ensure_target(fbp, st.frame.fbw(), st.frame.psm(), lines);
        let (tw, th) = {
            let t = self.targets.target(key);
            (t.width, t.height)
        };
        let fb16 = matches!(st.frame.psm(), psm::CT16 | psm::CT16S);
        let zmsk = st.zbuf.zmsk();
        let ztst = if st.test.zte() { st.test.ztst() } else { 1 };
        let cmp = match ztst {
            0 => wgpu::CompareFunction::Never,
            1 => wgpu::CompareFunction::Always,
            2 => wgpu::CompareFunction::GreaterEqual,
            _ => wgpu::CompareFunction::Greater,
        };
        let use_depth = !zmsk || ztst >= 2 || ztst == 0;
        let depth = use_depth.then(|| self.targets.ensure_depth(st.zbuf.zbp(), st.zbuf.psm(), tw, th));
        // Texture: decoded, a frame buffer sampled as a texture (the game's
        // display copy and lighting chains read frame buffers this way), or
        // a depth buffer sampled as a Z texture.
        let dummy = self.targets.dummy_view();
        let mut source = None;
        let mut depth_source = None;
        let mut tex_mode = 0u32;
        let mut tex_bits = 0.0f32;
        let mut tex_map = [0u32; 4];
        let mut tex_view = dummy;
        if st.tme {
            let t0 = st.tex0;
            let page = t0.tbp0().checked_div(32).unwrap_or(u32::MAX);
            let p = t0.psm();
            if matches!(p, psm::Z32 | psm::Z24 | psm::Z16 | psm::Z16S) {
                let dkey = self
                    .targets
                    .depth_key(page, t0.tbw().max(1) * 64)
                    .or_else(|| self.targets.depth_key_page(page));
                if let Some(k) = dkey.filter(|&k| Some(k) != depth) {
                    let (dw, dz) = {
                        let z = self.targets.depth(k);
                        (z.width, z.psm)
                    };
                    depth_source = Some(k);
                    let wide = matches!(dz, psm::Z32 | psm::Z24);
                    tex_mode = match p {
                        psm::Z32 => 6,
                        psm::Z24 => 7,
                        _ if wide => 9,
                        _ => 8,
                    };
                    tex_bits = match dz {
                        psm::Z32 => 32.0,
                        psm::Z24 => 24.0,
                        _ => 16.0,
                    };
                    tex_map = [t0.tbw().max(1), (dw / 64).max(1), (p == psm::Z16S) as u32, 0];
                }
            }
            if depth_source.is_none() {
                let want = tkey(page, t0.tbw());
                let target = if self.targets.has(want) {
                    Some(want)
                } else {
                    self.targets.keys().into_iter().find(|&k| k & 0xffff == page)
                };
                if let Some(src) = target {
                    // The draw target itself is allowed (feedback): the
                    // scratch copy is made before the pass reads it.
                    source = Some(src);
                    tex_mode = match p {
                        psm::CT24 => 2,
                        psm::T8H => 3,
                        psm::T4HL => 4,
                        psm::T4HH => 5,
                        _ => 1,
                    };
                    let w = self.targets.target(src).width;
                    tex_map = [t0.tbw().max(1), (w / 64).max(1), 0, 0];
                } else if let Some(t) = d.texture.as_ref().map(|t| t.get(mem)) {
                    self.targets.texture(t.id, t.width, t.height, &t.texels);
                    tex_view = self.targets.sampled(t.id).expect("just uploaded").image.view;
                }
            }
        }
        let mut u = Uniforms { sc: [1.0, 1.0, 0.0, 0.0], ..Default::default() };
        let mut pal_view = dummy;
        if st.tme && tex_mode >= 3 {
            let zero = [0u32; 256];
            pal_view = self.targets.palette(d.palette.as_deref().unwrap_or(&zero));
        }
        if st.tme {
            // `gs.wgsl` wraps with the texture window, not the sampled
            // buffer: keep TEX0's size (as the wgpu path does).
            u.tex = [st.tex0.width() as f32, st.tex0.height() as f32, 1.0, tex_mode as f32];
            let ta = st.texa;
            u.texa = [ta.ta0() as f32, ta.ta1() as f32, ta.aem() as u32 as f32, tex_bits];
            if source.is_some() || depth_source.is_some() {
                let [sx, sy] = self.targets.scale;
                u.sc[0] = sx;
                u.sc[1] = sy;
                u.zmap = tex_map;
            }
            if source.is_some() {
                // The game's glow and blur chains shrink a frame buffer in
                // sprites; average every source texel (as the wgpu path
                // does) so the result is smooth instead of blocky.
                if self.smooth_glow
                    && st.fst
                    && st.tex1.mmag()
                    && d.kind == sor_gs::draw::DrawKind::Sprites
                {
                    let (mut x0, mut x1, mut s0, mut s1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                    for v in &d.vertices {
                        x0 = x0.min(v.x);
                        x1 = x1.max(v.x);
                        s0 = s0.min(v.s);
                        s1 = s1.max(v.s);
                    }
                    if x1 > x0 && (s1 - s0) >= 1.5 * (x1 - x0) {
                        u.opt[3] = 1;
                    }
                }
            } else if st.tme && tex_mode == 0 && self.smooth_textures && !st.fst {
                let c = st.clamp;
                if c.wms() == c.wmt() && c.wms() <= 1 {
                    u.opt[0] = 1 + c.wms();
                }
            }
        }
        let [sx, sy] = self.targets.scale;
        u.rt = [tw as f32, th as f32, depth_scale(st), 1.0];
        u.sc[2] = 0.5 / sx;
        u.sc[3] = 0.5 / sy;
        u.f0 = [st.tme as u32, st.fst as u32, st.tex0.tfx(), st.tex0.tcc() as u32];
        let test = st.test;
        let atst_active = test.ate() && test.atst() != 1;
        u.f1 = [st.fge as u32, atst_active as u32, test.atst(), test.aref()];
        let c = st.clamp;
        u.f2 = [0, (st.fba && st.frame.psm() == psm::CT32) as u32, c.wms(), c.wmt()];
        u.zmap[3] = fb16 as u32;
        u.clampv = [c.minu(), c.maxu(), c.minv(), c.maxv()];
        let bilinear = st.tme && st.tex1.mmag();
        let ([b0, b1, b2], blend) = if st.abe {
            let (sh, key) = crate::blend_for(st.alpha);
            (sh, Some((key.src, key.dst, key.op)))
        } else {
            ([1, 0, 3], None)
        };
        u.f3 = [bilinear as u32, b0, b1, b2];
        let fc = st.fogcol;
        u.fog = [
            (fc & 0xff) as f32,
            ((fc >> 8) & 0xff) as f32,
            ((fc >> 16) & 0xff) as f32,
            st.alpha.fix() as f32,
        ];
        let uniform_offset = self.uniforms.len() as u32;
        self.uniforms.extend_from_slice(bytemuck::bytes_of(&u));
        self.uniforms.resize(self.uniforms.len().next_multiple_of(UNIFORM_STRIDE), 0);
        let first = (self.vertices.len() / std::mem::size_of::<GpuVertex>()) as u32;
        for v in &d.vertices {
            let g = GpuVertex {
                pos: [v.x, v.y, v.z as f32],
                color: v.rgba,
                stq: [v.s, v.t, v.q],
                fog: v.fog as f32 / 255.0,
            };
            self.vertices.extend_from_slice(bytemuck::bytes_of(&g));
        }
        let count = d.vertices.len() as u32;
        // Scissor: GS pixels to target pixels.
        let sc = st.scissor;
        let image = &self.targets.target(key).image;
        let fx = |v: u32| ((v as f32 * sx).round() as u32).min(image.extent.width);
        let fy = |v: u32| ((v as f32 * sy).round() as u32).min(image.extent.height);
        let x0 = fx(sc.x0());
        let y0 = fy(sc.y0());
        let x1 = fx(sc.x1() + 1);
        let y1 = fy(sc.y1() + 1);
        if x1 <= x0 || y1 <= y0 || count == 0 {
            return false;
        }
        let depth_state = depth.map(|_| (cmp, !zmsk));
        // FBMSK: a masked channel is not written. The game writes alpha
        // masks and single colour channels over the picture this way.
        let m = st.frame.fbmsk();
        let mut write_mask = 0u32;
        for ch in 0..4 {
            if (m >> (ch * 8)) & 0xff != 0xff {
                write_mask |= 1 << ch;
            }
        }
        if matches!(st.frame.psm(), psm::CT24) {
            write_mask &= 0x7;
        }
        let pipe = sor_native_rhi::gs::GsPipe { blend, write_mask, depth: depth_state, ui: false };
        let draw = sor_native_rhi::vk::gs::GsDrawVk {
            pipe,
            uniform_offset,
            views: [tex_view, pal_view, self.targets.dummy_depth_view(), dummy],
            first,
            count,
            scissor: [x0, y0, x1 - x0, y1 - y0],
            blend_constant: st.alpha.fix() as f32 / 128.0,
        };
        let pending = Pending { draw, source, depth_source };
        // Merge only with the pass just before: passes must keep the GS
        // stream's order (a clear or copy after the 3D cannot be moved
        // before it).
        if let Some(p) = self.passes.last_mut().filter(|(k, d, _)| *k == key && *d == depth) {
            p.2.push(pending);
        } else {
            self.passes.push((key, depth, vec![pending]));
        }
        self.draws += 1;
        true
    }

    /// Records everything drawn since the last call into `cb` and presents
    /// it later. Returns false when the GS pipeline could not be made.
    pub fn encode(&mut self, cb: vk::CommandBuffer) -> bool {
        if self.passes.is_empty() {
            return true;
        }
        let ctx = self.targets.ctx.clone();
        let mut passes_in = std::mem::take(&mut self.passes);
        let mut copied: std::collections::HashSet<u32> = std::collections::HashSet::new();
        let mut copied_depth: std::collections::HashSet<u32> = std::collections::HashSet::new();
        let mut ok = true;
        for (key, depth, draws) in passes_in.drain(..) {
            let t = self.targets.target_mut(key);
            let clear_color = t.fresh;
            let from = if t.fresh { Use::UNDEFINED } else { Use::COLOR_TARGET };
            cmd::transition(&ctx, cb, &t.image, from, Use::COLOR_TARGET);
            t.fresh = false;
            let clear_depth = depth.is_some_and(|z| self.targets.depth(z).fresh);
            if let Some(z) = depth {
                let d = self.targets.depth_mut(z);
                let from = if d.fresh { Use::UNDEFINED } else { Use::DEPTH_TARGET };
                cmd::transition(&ctx, cb, &d.image, from, Use::DEPTH_TARGET);
                d.fresh = false;
            }
            let mut out = Vec::with_capacity(draws.len());
            for mut p in draws {
                if let Some(src_key) = p.source {
                    let src = self.targets.target(src_key);
                    let (w, h) = (src.image.extent.width, src.image.extent.height);
                    let need_new = self
                        .scratch
                        .get(&src_key)
                        .map_or(true, |s| s.extent.width != w || s.extent.height != h);
                    if need_new {
                        let img = Image::new(
                            &ctx,
                            w.max(1),
                            h.max(1),
                            COLOR_FORMAT,
                            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
                            1,
                            "gs sampled target",
                        )
                        .expect("native vk: sampled target");
                        self.scratch.insert(src_key, img);
                    }
                    if copied.insert(src_key) {
                        let scratch = &self.scratch[&src_key];
                        cmd::transition(&ctx, cb, &src.image, Use::COLOR_TARGET, Use::COPY_SRC);
                        cmd::transition(&ctx, cb, scratch, Use::UNDEFINED, Use::COPY_DST);
                        cmd::copy_image(&ctx, cb, &src.image, scratch);
                        cmd::transition(&ctx, cb, scratch, Use::COPY_DST, Use::SAMPLED);
                        cmd::transition(&ctx, cb, &src.image, Use::COPY_SRC, Use::COLOR_TARGET);
                    }
                    p.draw.views[0] = self.scratch[&src_key].view;
                }
                if let Some(zkey) = p.depth_source {
                    if Some(zkey) != depth {
                        let need_new = match self.depth_scratch.get(&zkey) {
                            Some(s) => {
                                let z = self.targets.depth(zkey);
                                s.extent.width != z.image.extent.width || s.extent.height != z.image.extent.height
                            }
                            None => true,
                        };
                        if need_new {
                            let (w, h) = {
                                let z = self.targets.depth(zkey);
                                (z.image.extent.width, z.image.extent.height)
                            };
                            let img = Image::new(
                                &ctx,
                                w.max(1),
                                h.max(1),
                                DEPTH_FORMAT,
                                vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
                                1,
                                "gs sampled depth",
                            )
                            .expect("native vk: sampled depth");
                            self.depth_scratch.insert(zkey, img);
                        }
                        if copied_depth.insert(zkey) {
                            let z = self.targets.depth(zkey);
                            let from = if z.fresh { Use::UNDEFINED } else { Use::DEPTH_TARGET };
                            let scratch = &self.depth_scratch[&zkey];
                            cmd::transition(&ctx, cb, &z.image, from, Use::COPY_SRC);
                            cmd::transition(&ctx, cb, scratch, Use::UNDEFINED, Use::COPY_DST);
                            cmd::copy_image(&ctx, cb, &z.image, scratch);
                            cmd::transition(&ctx, cb, scratch, Use::COPY_DST, DEPTH_READ);
                            cmd::transition(&ctx, cb, &z.image, Use::COPY_SRC, Use::DEPTH_TARGET);
                        }
                        p.draw.views[2] = self.depth_scratch[&zkey].view;
                    }
                }
                p.draw.views[3] = self.targets.dummy_view();
                out.push(p.draw);
            }
            let t = self.targets.target(key);
            let color = t.image.view;
            let size = [t.image.extent.width, t.image.extent.height];
            let depth = depth.map(|z| self.targets.depth(z).image.view);
            let pass = sor_native_rhi::vk::gs::GsPassVk { color, size, depth, clear_depth, clear_color, draws: out };
            let batch = sor_native_rhi::vk::gs::GsBatchVk {
                id: self.batch_id,
                uniforms: &self.uniforms,
                uniform_size: UNIFORM_STRIDE as u64,
                vertices: &self.vertices,
                passes: vec![pass],
            };
            ok &= self.native.encode_gs_native(&batch, cb);
            // A later draw reading this buffer must see what this pass wrote.
            copied.remove(&key);
        }
        self.batch_id += 1;
        self.uniforms.clear();
        self.vertices.clear();
        ok
    }
}

fn depth_scale(st: &sor_gs::draw::DrawState) -> f32 {
    match st.zbuf.psm() {
        psm::Z32 => 1.0 / 4_294_967_296.0,
        psm::Z24 => 1.0 / 16_777_216.0,
        _ => 1.0 / 65_536.0,
    }
}

/// A native Vulkan renderer for a GS command list: batches draws per
/// target, submits at every VSync, and reads the displayed target back.
pub struct NativeRenderer {
    ctx: Arc<rhi_vk::Context>,
    frames: rhi_vk::cmd::Frames,
    gs: GsFrame,
    /// Swapchain images that have been used at least once (first transition
    /// comes from UNDEFINED, later ones from PRESENT).
    presented: Vec<bool>,
    present_frame: usize,
}

impl NativeRenderer {
    pub fn new(ctx: Arc<rhi_vk::Context>, scale: [f32; 2]) -> Result<Self, String> {
        let frames = rhi_vk::cmd::Frames::new(&ctx, 2).map_err(|e| e.to_string())?;
        let gs = GsFrame::new(ctx.clone(), scale)?;
        Ok(NativeRenderer { ctx, frames, gs, presented: Vec::new(), present_frame: 0 })
    }

    pub fn settings_scale(&self) -> [f32; 2] {
        self.gs.scale()
    }

    pub fn target_keys(&self) -> Vec<u32> {
        self.gs.targets.keys()
    }

    pub fn set_scale(&mut self, scale: [f32; 2]) {
        self.gs.set_scale(scale);
    }

    /// Runs one frame's GS commands; submits at VSyncs (and at the end when
    /// the list has none).
    pub fn execute(&mut self, cmds: &[sor_gs::draw::Command], mem: &sor_gs::LocalMemory) {
        let mut cb = self.frames.begin().expect("native vk: begin frame");
        let mut open = true;
        for c in cmds {
            match c {
                sor_gs::draw::Command::Draw(d) => {
                    self.gs.draw(d, mem);
                }
                sor_gs::draw::Command::VSync { .. } => {
                    self.gs.encode(cb);
                    self.frames.submit(&[], &[]).expect("native vk: submit");
                    cb = self.frames.begin().expect("native vk: begin frame");
                    open = true;
                }
                sor_gs::draw::Command::Native { .. }
                | sor_gs::draw::Command::MemRead(_)
                | sor_gs::draw::Command::MemWrite { .. } => {}
            }
        }
        if open {
            self.gs.encode(cb);
            self.frames.submit(&[], &[]).expect("native vk: submit");
        }
        let _ = self.frames.wait_all();
    }

    /// Presents the displayed target to the swapchain with an image blit.
    /// The caller recreates the swapchain when this returns `false`.
    pub fn present(&mut self, swapchain: &mut rhi_vk::swapchain::Swapchain, regs: &sor_gs::regs::PrivRegs) -> bool {
        self.present_rect(swapchain, regs, None)
    }

    /// [`present`] with an explicit destination rectangle in swapchain
    /// pixels (the picture's place on the window; `None` = the whole window).
    pub fn present_rect(
        &mut self,
        swapchain: &mut rhi_vk::swapchain::Swapchain,
        regs: &sor_gs::regs::PrivRegs,
        dst_rect: Option<[i32; 4]>,
    ) -> bool {
        let main = if regs.en(0) { 0 } else if regs.en(1) { 1 } else { return false };
        let c = regs.circuit(main);
        let key = tkey(c.fbp, c.fbw);
        if !self.gs.targets.has(key) {
            return false;
        }
        let [sx, sy] = self.gs.targets.scale;
        let src_extent = self.gs.targets.target(key).image.extent;
        let src_rect = [
            ((c.dbx as f32 * sx).floor() as i32).clamp(0, src_extent.width as i32),
            ((c.dby as f32 * sy).floor() as i32).clamp(0, src_extent.height as i32),
            (((c.dbx + c.width) as f32 * sx).ceil() as i32).clamp(0, src_extent.width as i32),
            (((c.dby + c.height) as f32 * sy).ceil() as i32).clamp(0, src_extent.height as i32),
        ];
        let bg = regs.bg_rgb();
        self.present_image(swapchain, key, src_rect, bg, dst_rect)
    }

    /// Presents a target directly, with its whole image as the source.
    pub fn present_key(
        &mut self,
        swapchain: &mut rhi_vk::swapchain::Swapchain,
        key: u32,
        dst_rect: Option<[i32; 4]>,
    ) -> bool {
        if !self.gs.targets.has(key) {
            return false;
        }
        let e = self.gs.targets.target(key).image.extent;
        self.present_image(swapchain, key, [0, 0, e.width as i32, e.height as i32], [0, 0, 0], dst_rect)
    }

    fn present_image(
        &mut self,
        swapchain: &mut rhi_vk::swapchain::Swapchain,
        key: u32,
        src_rect: [i32; 4],
        bg: [u8; 3],
        dst_rect: Option<[i32; 4]>,
    ) -> bool {
        let src = self.gs.targets.target(key).image.raw;
        let n = swapchain.images.len();
        if self.presented.len() < n {
            self.presented.resize(n, false);
        }
        let frame = self.present_frame;
        self.present_frame += 1;
        let a = match swapchain.acquire(frame) {
            Ok(a) => a,
            Err(_) => return false,
        };
        let cb = match self.frames.begin() {
            Ok(cb) => cb,
            Err(_) => return false,
        };
        let from = if self.presented.get(a.image as usize).copied().unwrap_or(false) {
            Use::PRESENT
        } else {
            Use::UNDEFINED
        };
        let dst = swapchain.image(a.image);
        let dst_extent = swapchain.extent;
        let dst_rect = dst_rect.unwrap_or([0, 0, dst_extent.width as i32, dst_extent.height as i32]);
        cmd::transition(&self.ctx, cb, &self.gs.targets.target(key).image, Use::COLOR_TARGET, Use::COPY_SRC);
        cmd::transition_raw(&self.ctx, cb, dst, vk::ImageAspectFlags::COLOR, 1, from, Use::COPY_DST);
        cmd::clear_color(
            &self.ctx,
            cb,
            dst,
            [bg[0] as f32 / 255.0, bg[1] as f32 / 255.0, bg[2] as f32 / 255.0, 1.0],
        );
        cmd::blit_rect_raw(
            &self.ctx,
            cb,
            src,
            vk::ImageAspectFlags::COLOR,
            src_rect,
            dst,
            vk::ImageAspectFlags::COLOR,
            dst_rect,
        );
        cmd::transition_raw(&self.ctx, cb, dst, vk::ImageAspectFlags::COLOR, 1, Use::COPY_DST, Use::PRESENT);
        cmd::transition(&self.ctx, cb, &self.gs.targets.target(key).image, Use::COPY_SRC, Use::COLOR_TARGET);
        let waits = [(a.acquired, vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
        let signals = [a.render_done];
        if self.frames.submit(&waits, &signals).is_err() {
            return false;
        }
        if self.presented.len() <= a.image as usize {
            self.presented.resize(a.image as usize + 1, false);
        }
        self.presented[a.image as usize] = true;
        matches!(swapchain.present(&a), Ok(rhi_vk::swapchain::Presented::Ok | rhi_vk::swapchain::Presented::Suboptimal))
    }

    /// Reads the displayed frame as RGBA8, top-left first.
    pub fn read_display(&mut self, regs: &sor_gs::regs::PrivRegs) -> Option<(u32, u32, Vec<u8>)> {
        let main = if regs.en(0) { 0 } else if regs.en(1) { 1 } else { return None };
        let c = regs.circuit(main);
        self.read_target(tkey(c.fbp, c.fbw))
    }

    /// Reads just the display circuit's rectangle (the picture, not the
    /// whole frame-buffer target), which is what a screenshot should hold.
    pub fn read_display_rect(&mut self, regs: &sor_gs::regs::PrivRegs) -> Option<(u32, u32, Vec<u8>)> {
        let main = if regs.en(0) { 0 } else if regs.en(1) { 1 } else { return None };
        let c = regs.circuit(main);
        let key = tkey(c.fbp, c.fbw);
        if !self.gs.targets.has(key) {
            return None;
        }
        let [sx, sy] = self.gs.targets.scale;
        let (fw, fh, px) = self.read_target(key)?;
        let x0 = ((c.dbx as f32 * sx).floor() as u32).min(fw);
        let y0 = ((c.dby as f32 * sy).floor() as u32).min(fh);
        let x1 = (((c.dbx + c.width) as f32 * sx).ceil() as u32).min(fw);
        let y1 = (((c.dby + c.height) as f32 * sy).ceil() as u32).min(fh);
        let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
        if w == 0 || h == 0 {
            return None;
        }
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in y0..y1 {
            let at = ((y * fw + x0) * 4) as usize;
            out.extend_from_slice(&px[at..at + (w * 4) as usize]);
        }
        Some((w, h, out))
    }

    /// Reads one target as RGBA8.
    pub fn read_target(&mut self, key: u32) -> Option<(u32, u32, Vec<u8>)> {
        if !self.gs.targets.has(key) {
            return None;
        }
        let _ = self.frames.wait_all();
        let t = self.gs.targets.target(key);
        let (w, h) = (t.image.extent.width, t.image.extent.height);
        let n = (w as u64) * (h as u64) * 8;
        let out = Buffer::new(&self.ctx, n, vk::BufferUsageFlags::TRANSFER_DST, MemoryLocation::GpuToCpu, "native readback").ok()?;
        self.ctx
            .submit_now(|cb| {
                cmd::transition(&self.ctx, cb, &t.image, Use::COLOR_TARGET, Use::COPY_SRC);
                cmd::copy_image_to_buffer(&self.ctx, cb, &t.image, &out);
                cmd::transition(&self.ctx, cb, &t.image, Use::COPY_SRC, Use::COLOR_TARGET);
            })
            .ok()?;
        let data = out.read()?;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for i in (0..data.len()).step_by(8) {
            for c in 0..4 {
                let h = u16::from_le_bytes([data[i + c * 2], data[i + c * 2 + 1]]);
                rgba.push((half_to_f32(h).clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        Some((w, h, rgba))
    }
}

/// IEEE half to f32 (the target format is `Rgba16Float`).
fn half_to_f32(h: u16) -> f32 {
    let sign = (h >> 15) as u32;
    let exp = ((h >> 10) & 0x1f) as u32;
    let frac = (h & 0x3ff) as u32;
    let bits = if exp == 0 {
        if frac == 0 {
            sign << 31
        } else {
            let mut e = 127 - 15 + 1;
            let mut f = frac;
            while f & 0x400 == 0 {
                f <<= 1;
                e -= 1;
            }
            (sign << 31) | ((e as u32) << 23) | ((f & 0x3ff) << 13)
        }
    } else if exp == 0x1f {
        (sign << 31) | 0x7f80_0000 | (frac << 13)
    } else {
        (sign << 31) | ((exp + 127 - 15) << 23) | (frac << 13)
    };
    f32::from_bits(bits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_keep_fbp_and_width() {
        assert_eq!(tkey(0x1234, 10), 0x1234 | (10 << 16));
        assert_eq!(tkey(0x1234, 0), 0x1234 | (1 << 16));
    }

    /// Draws one opaque triangle through the native GS path and reads it
    /// back. Skips when the machine has no Vulkan 1.3 device.
    #[test]
    fn draws_a_triangle_without_wgpu() {
        use sor_gs::draw::{Command, Draw, DrawKind, DrawState, Vertex};
        use sor_gs::regs::Scissor;
        let ctx = match rhi_vk::Context::new(&rhi_vk::Options::default()) {
            Ok(c) => Arc::new(c),
            Err(e) => {
                eprintln!("skipping native-vk test: {e}");
                return;
            }
        };
        let mut r = match NativeRenderer::new(ctx, [1.0, 1.0]) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipping native-vk test: {e}");
                return;
            }
        };
        let mut st = DrawState::default();
        st.scissor = Scissor(0 | (63 << 16) | (0 << 32) | (63 << 48));
        st.abe = false;
        let v = |x: f32, y: f32| Vertex { x, y, z: 0, rgba: [255, 0, 0, 128], s: 0.0, t: 0.0, q: 1.0, fog: 255 };
        let d = Draw {
            state: st,
            vertices: vec![v(4.0, 4.0), v(60.0, 4.0), v(4.0, 60.0)],
            kind: DrawKind::Triangles,
            texture: None,
            palette: None,
            path: 1,
        };
        let mem = sor_gs::LocalMemory::default();
        r.execute(&[Command::Draw(d), Command::VSync { field: 0 }], &mem);
        let (w, h, px) = r.read_target(tkey(0, 1)).expect("read native target");
        assert!(w >= 64 && h >= 64);
        let at = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };
        // Inside the triangle is red; the untouched corner is still black.
        let inside = at(8, 8);
        assert!(inside[0] > 200 && inside[1] < 40, "inside {inside:?}");
        let outside = at(56, 56);
        assert!(outside[0] < 40, "outside {outside:?}");
    }
}
