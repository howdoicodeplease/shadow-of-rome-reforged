//! The HUD, menus and text, drawn by their own 2D renderer.
//!
//! The game builds every 2D thing it shows (HUD, menus, message and
//! subtitle text, button prompts, fades over them) as lists of textured,
//! coloured rectangles and triangles. Before this crate they were drawn
//! by the renderer's GS draw path, the same pipeline that reproduces the
//! console's graphics chip for post effects and frame-buffer tricks. Here
//! they are plain 2D primitives with one small shader (`shaders/ui.wgsl`)
//! and fixed-function blending, on `sor-gpu` (our Vulkan, and D3D12 when
//! `sor-gpu` has it). No GS state machine, no frame-buffer or depth
//! emulation, no texture-from-frame-buffer reads.
//!
//! **Output: the UI layer.** The renderer already keeps the HUD in a layer
//! of its own over the scene (so upscalers and frame generation never see
//! it). A layer pixel holds an affine function of the scene below it:
//! colour `c` (rgb) and factor `k` (alpha), shown as `scene * k + c`. A
//! draw blends `Cd' = Cs_part + k_d * Cd`; applied to the layer that is
//! `c' = Cs_part + k_d * c` and `k' = k_d * k`, which is ordinary
//! blending with source factor one and destination factor `k_d` on all
//! four channels. Every blend the HUD uses has `k_d` in {0, 1, C, 1 - C}
//! with C the draw's alpha or a constant ([`blend`]); anything else stays
//! with the caller.
//!
//! **Colour units.** The game's: 0..255, with 128 meaning 1.0 for vertex
//! colour and alpha. The shader reproduces the integer colour combine and
//! alpha test so text and icons keep their exact edges; the layer stores
//! rgb / 255 and the blend reads alpha / 128.
//!
//! Draws are queued with [`UiRenderer::push`] and recorded in order by
//! [`UiRenderer::flush`], which the caller runs before anything reads a
//! layer (present, a copy of the layer, folding it into the scene).

#![forbid(unsafe_code)]

use sor_fast::HashMap;
use std::sync::Arc;

/// The layer's format (same as the renderer's targets).
pub const LAYER_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Rgba16Float;

const SHADER: &str = include_str!("../shaders/ui.wgsl");

/// One vertex, as the renderer's GS path lays them out: position in game
/// pixels (z unused), colour (0..255, 128 = 1.0), texture coordinates (s,
/// t in texels for texel-coordinate draws, else s, t, q), fog (0..1).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiVertex {
    pub pos: [f32; 3],
    pub color: [u8; 4],
    pub stq: [f32; 3],
    pub fog: f32,
}

/// Per-draw parameters (`U` in `ui.wgsl`; field meanings there).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiParams {
    pub rt: [f32; 4],
    pub tex: [f32; 4],
    pub f0: [u32; 4],
    pub f1: [u32; 4],
    pub f2: [u32; 4],
    pub clampv: [u32; 4],
    pub f3: [u32; 4],
    pub fog: [f32; 4],
    pub opt: [u32; 4],
    pub sc: [f32; 4],
}

/// Uniform blocks are placed at this alignment (dynamic offsets).
const UNIFORM_ALIGN: u64 = 256;

/// The layer factor `k_d` a draw multiplies the layer by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Keep {
    /// Opaque: the draw replaces what was there.
    Zero,
    /// Additive.
    One,
    /// `C = As`.
    Alpha,
    /// `1 - As`: ordinary transparency.
    OneMinusAlpha,
    /// `C = FIX`.
    Fix,
    /// `1 - FIX`.
    OneMinusFix,
}

impl Keep {
    fn factor(self) -> gpu::BlendFactor {
        use gpu::BlendFactor as F;
        match self {
            Keep::Zero => F::Zero,
            Keep::One => F::One,
            Keep::Alpha => F::SrcAlpha,
            Keep::OneMinusAlpha => F::OneMinusSrcAlpha,
            Keep::Fix => F::Constant,
            Keep::OneMinusFix => F::OneMinusConstant,
        }
    }

}

/// How a draw blends into the layer: the destination factor and the
/// shader's source coefficient (`f3.yzw` in `ui.wgsl`: `a + 1`, `d`, C
/// select).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blend {
    pub keep: Keep,
    pub src: [u32; 3],
    /// The draw's share is subtracted (`(0 - Cs) * C + Cd`: the dark
    /// halo under outlined text). The layer then holds `c < 0`; the game
    /// clamps each result at 0 where the layer clamps once, when it is laid
    /// over the scene. Same picture unless a later draw blends over the
    /// part that went below zero (only its anti-aliased edge).
    pub neg: bool,
}

/// The layer blend for the game's `(A - B) * C + D` (`ALPHA` selectors:
/// 0 = Cs, 1 = Cd, 2 = 0; C: 0 = As, 1 = Ad, 2 = FIX), or `abe = false`
/// for an opaque draw. `None` when the layer cannot hold it: C = Ad (the
/// layer has no destination alpha), results that can go below zero
/// (`B = Cs` without `A = Cs`, where the hardware clamps against the
/// scene), and `k_d` outside {0, 1, C, 1 - C}.
pub fn blend(abe: bool, a: u32, b: u32, c: u32, d: u32) -> Option<Blend> {
    if !abe {
        return Some(Blend { keep: Keep::Zero, src: [1, 0, 3], neg: false });
    }
    if c == 1 {
        return None;
    }
    let coef = |sel: u32| -> (i32, i32) { ((a == sel) as i32 - (b == sel) as i32, (d == sel) as i32) };
    let (sa, sd) = coef(0);
    let (da, dd) = coef(1);
    let c = c.min(2);
    let keep = match (da, dd, c) {
        (0, 0, _) => Keep::Zero,
        (0, 1, _) => Keep::One,
        (1, 0, 0) => Keep::Alpha,
        (1, 0, _) => Keep::Fix,
        (-1, 1, 0) => Keep::OneMinusAlpha,
        (-1, 1, _) => Keep::OneMinusFix,
        _ => return None,
    };
    // Negative share: `-C * Cs` (A = 0 or Cd, B = Cs, D not Cs).
    let neg = sa == -1 && sd == 0;
    Some(Blend { keep, src: [(sa + 1) as u32, sd as u32, c], neg })
}

/// A layer's companions: its depth buffer (the game orders HUD pieces with
/// depth), its floor and its ceiling.
///
/// **Floor and ceiling** keep the layer exact where the game clamps. The
/// GS clamps every blend result to 0..255, and later draws blend over the
/// clamped value; the layer (`scene * k + c`, half floats) does not. So
/// each layer pixel also carries a floor `m` and a ceiling `M` (16-bit
/// unorm, cleared to 0 and 1) that every draw blends exactly like `c`
/// (`m * k_d + share`). Unorm blending clamps to 0..1 after every draw,
/// which is the GS rule: since `k_d >= 0`, `clamp(v, m, M) * k + s` is
/// `clamp(v * k + s, m * k + s, M * k + s)`, so the present pass lays the
/// layer over the scene as `clamp(scene * k + c, m, M)`.
/// (A FIX or alpha above 1.0 is clamped to 1.0 for `m` and `M`: rare.)
///
/// Only draws that subtract or add light can leave 0..1. Those are rare (the
/// dark rim of headings, glows), and at 4K the two pictures are 75 MB a
/// layer that every HUD draw would blend into as well. So they are made at
/// the first such draw, from what the layer holds by then (up to there
/// `m = c` and `M = k + c`), and freed once none came for [`BOUNDS_KEEP`]
/// frames.
struct Aux {
    depth: gpu::Texture,
    depth_view: gpu::TextureView,
    bounds: Option<Bounds>,
    /// Drawn into since the layer started.
    drawn: bool,
    /// Layer starts since a draw needed the bounds.
    quiet: u32,
    /// A draw since the layer started may have left `c` outside 0..1
    /// (subtracted or added light), so the floor and ceiling matter.
    clamps: bool,
    last: u64,
}

struct Bounds {
    /// (Read back by the tests.)
    _floor: gpu::Texture,
    floor_view: gpu::TextureView,
    _ceiling: gpu::Texture,
    ceiling_view: gpu::TextureView,
}

/// Layer starts (one a frame) the floor and ceiling stay without use.
const BOUNDS_KEEP: u32 = 1800;

/// `SOR_HUD_BOUNDS=1`: every layer has its floor and ceiling all the time.
fn bounds_always() -> bool {
    std::env::var("SOR_HUD_BOUNDS").is_ok_and(|v| v.trim() == "1")
}

/// The floor and ceiling of a layer that only held draws inside 0..1.
const BOUNDS_WGSL: &str = r#"
@group(0) @binding(0) var ui: texture_2d<f32>;
struct Out {
    @location(0) floor: vec4<f32>,
    @location(1) ceiling: vec4<f32>,
};
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
@fragment
fn fs(@builtin(position) p: vec4<f32>) -> Out {
    let l = textureLoad(ui, vec2<i32>(p.xy), 0);
    var o: Out;
    o.floor = vec4<f32>(l.rgb, 0.0);
    o.ceiling = vec4<f32>(l.rgb + l.a, 1.0);
    return o;
}
"#;

/// Format of the floor and ceiling.
pub const BOUND_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Rgba16Unorm;

/// A 1x1 bound that changes nothing: a floor (`v` = 0) or a ceiling
/// (`v` = 1), for presenting a layer this renderer did not draw.
pub fn no_bound(device: &gpu::Device, queue: &gpu::Queue, v: u16) -> (gpu::Texture, gpu::TextureView) {
    let t = device.create_texture(&gpu::TextureDescriptor {
        label: Some("ui no bound"),
        size: gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: BOUND_FORMAT,
        usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let px: [u16; 4] = [v, v, v, v];
    let bytes: Vec<u8> = px.iter().flat_map(|v| v.to_le_bytes()).collect();
    queue.write_texture(
        t.as_image_copy(),
        &bytes,
        gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8), rows_per_image: None },
        gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
    );
    let v = t.create_view(&Default::default());
    (t, v)
}

/// [`no_bound`] floor (0).
pub fn no_floor(device: &gpu::Device, queue: &gpu::Queue) -> (gpu::Texture, gpu::TextureView) {
    no_bound(device, queue, 0)
}

/// [`no_bound`] ceiling (1).
pub fn no_ceiling(device: &gpu::Device, queue: &gpu::Queue) -> (gpu::Texture, gpu::TextureView) {
    no_bound(device, queue, 0xffff)
}

/// The game's depth test with the buffer stored upside down: the shader
/// writes `1 - z` (see `ui.wgsl`). The HUD's depths sit a few steps
/// under the maximum (text halos 0xfffffb, letters 0xfffffc of 2^24):
/// near 1.0 those are neighbouring floats, and a GPU's depth
/// interpolation may round them together, so the letters lost to their
/// own dark halos (seen on the PC, not on a software rasteriser). Near
/// 0 they are far apart in float terms.
fn flipped(c: gpu::CompareFunction) -> gpu::CompareFunction {
    use gpu::CompareFunction as C;
    match c {
        C::Less => C::Greater,
        C::LessEqual => C::GreaterEqual,
        C::Greater => C::Less,
        C::GreaterEqual => C::LessEqual,
        o => o,
    }
}

/// The depth format of the layer's depth buffers.
const DEPTH_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Depth32Float;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PipeKey {
    keep: Keep,
    neg: bool,
    depth: Option<(gpu::CompareFunction, bool)>,
    color: bool,
    /// Into the floor and ceiling too.
    bounds: bool,
}

/// One primitive list to draw into a layer.
pub struct UiDraw<'a> {
    pub params: UiParams,
    /// Three per triangle.
    pub vertices: &'a [UiVertex],
    /// The texture (or its larger copy) when `params.f0.x == 1`.
    pub texture: Option<&'a gpu::Texture>,
    pub keep: Keep,
    /// Subtract the draw's share (see [`Blend::neg`]).
    pub neg: bool,
    /// `FIX / 128` for [`Keep::Fix`] / [`Keep::OneMinusFix`].
    pub fix: f32,
    /// Scissor in layer pixels: x, y, width, height.
    pub scissor: [u32; 4],
    /// Depth test and write (z is `pos.z * params.rt.z`, 0..1), against a
    /// depth buffer of the layer's own that starts at 0 with the layer
    /// (stored as `1 - z`: see `flipped`).
    pub depth: Option<(gpu::CompareFunction, bool)>,
    /// Colour written (false: depth only).
    pub color: bool,
}

struct Pending {
    layer: gpu::TextureView,
    layer_size: [u32; 2],
    params: UiParams,
    first: u32,
    count: u32,
    /// Key into `UiRenderer::textures`.
    texture: Option<usize>,
    keep: Keep,
    neg: bool,
    fix: f32,
    scissor: [u32; 4],
    depth: Option<(gpu::CompareFunction, bool)>,
    color: bool,
}

/// Counters for the stats line and tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub draws: u64,
    pub passes: u64,
    pub flushes: u64,
}

pub struct UiRenderer {
    uniform_layout: gpu::BindGroupLayout,
    tex_layout: gpu::BindGroupLayout,
    layout: gpu::PipelineLayout,
    shader: gpu::ShaderModule,
    pipelines: HashMap<PipeKey, gpu::RenderPipeline>,
    /// Depth buffers by layer (the game orders HUD pieces with depth),
    /// with the flush they were last used in.
    aux: HashMap<usize, Aux>,
    /// Makes a layer's floor and ceiling from the layer ([`BOUNDS_WGSL`]).
    fill_bounds: Option<(gpu::BindGroupLayout, gpu::RenderPipeline)>,
    always_bounds: bool,
    smp_repeat: gpu::Sampler,
    smp_clamp: gpu::Sampler,
    /// 1x1 for untextured draws.
    blank: gpu::BindGroup,
    _blank_tex: gpu::Texture,
    /// 1x1 floor that changes nothing (for a layer this renderer never
    /// drew).
    no_floor: gpu::TextureView,
    _no_floor_tex: gpu::Texture,
    no_ceiling: gpu::TextureView,
    _no_ceiling_tex: gpu::Texture,
    /// Bind groups of the textures drawn lately, by texture identity, with
    /// the flush they were last used in.
    textures: HashMap<usize, (gpu::BindGroup, u64)>,
    vertices: Vec<UiVertex>,
    pending: Vec<Pending>,
    /// Reused while big enough (a buffer still in flight is kept alive by
    /// the command buffers that use it).
    vbuf: Option<gpu::Buffer>,
    ubuf: Option<gpu::Buffer>,
    pub stats: Stats,
}

/// Clears a new or restarted layer's floor to 0 and ceiling to 1.
fn clear_bounds(b: &Bounds) -> [Option<gpu::RenderPassColorAttachment<'_>>; 2] {
    let clear = |view, color| {
        Some(gpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Clear(color), store: gpu::StoreOp::Store },
        })
    };
    [clear(&b.floor_view, gpu::Color::TRANSPARENT), clear(&b.ceiling_view, gpu::Color::WHITE)]
}

fn fill_bounds_pipeline(device: &gpu::Device) -> (gpu::BindGroupLayout, gpu::RenderPipeline) {
    let layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
        label: Some("ui bounds"),
        entries: &[gpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: gpu::ShaderStages::FRAGMENT,
            ty: gpu::BindingType::Texture {
                sample_type: gpu::TextureSampleType::Float { filterable: true },
                view_dimension: gpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
        label: Some("ui bounds"),
        source: gpu::ShaderSource::Wgsl(BOUNDS_WGSL.into()),
    });
    let pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
        label: Some("ui bounds"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let target = Some(gpu::ColorTargetState { format: BOUND_FORMAT, blend: None, write_mask: gpu::ColorWrites::ALL });
    let pipeline = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
        label: Some("ui bounds"),
        layout: Some(&pl),
        vertex: gpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(gpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[target.clone(), target],
        }),
        multiview_mask: None,
        cache: None,
    });
    (layout, pipeline)
}

fn key(v: &gpu::TextureView) -> usize {
    Arc::as_ptr(&v.keep_alive()) as *const () as usize
}

fn tex_key(t: &gpu::Texture) -> usize {
    Arc::as_ptr(&t.keep_alive()) as *const () as usize
}

/// Flushes a texture's bind group is kept without use.
const TEXTURE_KEEP: u64 = 240;

impl UiRenderer {
    pub fn new(device: &gpu::Device, queue: &gpu::Queue) -> Self {
        let uniform_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("ui uniforms"),
            entries: &[gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::VERTEX_FRAGMENT,
                ty: gpu::BindingType::Buffer {
                    ty: gpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: gpu::BufferSize::new(std::mem::size_of::<UiParams>() as u64),
                },
                count: None,
            }],
        });
        let tex_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("ui texture"),
            entries: &[
                gpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Float { filterable: true },
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering),
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: gpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let sampler = |mode: gpu::AddressMode| {
            device.create_sampler(&gpu::SamplerDescriptor {
                label: Some("ui"),
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: gpu::FilterMode::Linear,
                min_filter: gpu::FilterMode::Linear,
                mipmap_filter: gpu::MipmapFilterMode::Nearest,
                lod_min_clamp: 0.0,
                lod_max_clamp: 32.0,
                compare: None,
                anisotropy_clamp: 1,
                border_color: None,
            })
        };
        let blank_tex = device.create_texture(&gpu::TextureDescriptor {
            label: Some("ui blank"),
            size: gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format: gpu::TextureFormat::Rgba8Unorm,
            usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            blank_tex.as_image_copy(),
            &[255, 255, 255, 255],
            gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: None },
            gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        let (no_floor_tex, no_floor_view) = no_floor(device, queue);
        let (no_ceiling_tex, no_ceiling_view) = no_ceiling(device, queue);
        let smp_repeat = sampler(gpu::AddressMode::Repeat);
        let smp_clamp = sampler(gpu::AddressMode::ClampToEdge);
        let blank = Self::bind(device, &tex_layout, &blank_tex, &smp_repeat, &smp_clamp);
        UiRenderer {
            uniform_layout,
            tex_layout,
            layout,
            shader,
            pipelines: HashMap::new(),
            aux: HashMap::new(),
            fill_bounds: None,
            always_bounds: bounds_always(),
            no_floor: no_floor_view,
            _no_floor_tex: no_floor_tex,
            no_ceiling: no_ceiling_view,
            _no_ceiling_tex: no_ceiling_tex,
            smp_repeat,
            smp_clamp,
            blank,
            _blank_tex: blank_tex,
            textures: HashMap::new(),
            vertices: Vec::new(),
            pending: Vec::new(),
            vbuf: None,
            ubuf: None,
            stats: Stats::default(),
        }
    }

    fn bind(
        device: &gpu::Device,
        layout: &gpu::BindGroupLayout,
        tex: &gpu::Texture,
        rep: &gpu::Sampler,
        clamp: &gpu::Sampler,
    ) -> gpu::BindGroup {
        let view = tex.create_view(&Default::default());
        device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("ui texture"),
            layout,
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(&view) },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::Sampler(rep) },
                gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(clamp) },
            ],
        })
    }

    fn pipeline(&mut self, device: &gpu::Device, k: PipeKey) {
        if self.pipelines.contains_key(&k) {
            return;
        }
        let attrs = gpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x3, 3 => Float32];
        let f = k.keep.factor();
        let op = if k.neg { gpu::BlendOperation::ReverseSubtract } else { gpu::BlendOperation::Add };
        // Floor and ceiling: blended like c (unorm clamps them to 0..1).
        let bound = Some(gpu::ColorTargetState {
            format: BOUND_FORMAT,
            blend: Some(gpu::BlendState {
                color: gpu::BlendComponent { src_factor: gpu::BlendFactor::One, dst_factor: f, operation: op },
                alpha: gpu::BlendComponent::REPLACE,
            }),
            write_mask: if k.color { gpu::ColorWrites::COLOR } else { gpu::ColorWrites::empty() },
        });
        let p = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&self.layout),
            vertex: gpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(gpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<UiVertex>() as u64,
                    step_mode: gpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
            },
            primitive: gpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(gpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(k.depth.is_some_and(|d| d.1)),
                depth_compare: Some(k.depth.map(|d| flipped(d.0)).unwrap_or(gpu::CompareFunction::Always)),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: gpu::MultisampleState::default(),
            fragment: Some(gpu::FragmentState {
                module: &self.shader,
                entry_point: Some(if k.bounds { "fs" } else { "fs_layer" }),
                compilation_options: Default::default(),
                targets: &[
                    Some(gpu::ColorTargetState {
                        format: LAYER_FORMAT,
                        blend: Some(gpu::BlendState {
                            color: gpu::BlendComponent { src_factor: gpu::BlendFactor::One, dst_factor: f, operation: op },
                            alpha: gpu::BlendComponent {
                                src_factor: gpu::BlendFactor::Zero,
                                dst_factor: f,
                                operation: gpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: if k.color { gpu::ColorWrites::ALL } else { gpu::ColorWrites::empty() },
                    }),
                    bound.clone(),
                    bound,
                ][..if k.bounds { 3 } else { 1 }],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.insert(k, p);
    }

    fn aux(&mut self, device: &gpu::Device, lk: usize, w: u32, h: u32) -> bool {
        let now = self.stats.flushes;
        if let Some(a) = self.aux.get_mut(&lk) {
            if a.depth.width() == w && a.depth.height() == h {
                a.last = now;
                return false;
            }
        }
        let make = |label, format, usage| {
            device.create_texture(&gpu::TextureDescriptor {
                label: Some(label),
                size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let depth = make("ui depth", DEPTH_FORMAT, gpu::TextureUsages::RENDER_ATTACHMENT);
        let depth_view = depth.create_view(&Default::default());
        let bounds = self.always_bounds.then(|| Self::make_bounds(device, w, h));
        self.aux.insert(lk, Aux { depth, depth_view, bounds, drawn: false, quiet: 0, clamps: false, last: now });
        true
    }

    fn make_bounds(device: &gpu::Device, w: u32, h: u32) -> Bounds {
        let make = |label| {
            let t = device.create_texture(&gpu::TextureDescriptor {
                label: Some(label),
                size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: BOUND_FORMAT,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let v = t.create_view(&Default::default());
            (t, v)
        };
        let (floor, floor_view) = make("ui floor");
        let (ceiling, ceiling_view) = make("ui ceiling");
        Bounds { _floor: floor, floor_view, _ceiling: ceiling, ceiling_view }
    }

    /// Gives `lk`'s layer its floor and ceiling, with the values they would
    /// have had they been drawn into since the layer started.
    fn start_bounds(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, lk: usize, layer: &gpu::TextureView) {
        let (layout, pipeline) = self.fill_bounds.get_or_insert_with(|| fill_bounds_pipeline(device));
        let Some(a) = self.aux.get_mut(&lk) else { return };
        let b = Self::make_bounds(device, a.depth.width(), a.depth.height());
        let group = a.drawn.then(|| {
            device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("ui bounds"),
                layout,
                entries: &[gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(layer) }],
            })
        });
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("ui bounds"),
            color_attachments: &clear_bounds(&b),
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(g) = &group {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, g, &[]);
            pass.draw(0..3, 0..1);
        }
        drop(pass);
        a.bounds = Some(b);
    }

    /// Frees the floor, ceiling and depth of every layer but `live` (a
    /// layer's go with it; they would stay for [`TEXTURE_KEEP`] flushes, at
    /// 4K 230 MB a layer, just when an area loads).
    pub fn keep_layers<'a>(&mut self, live: impl Iterator<Item = &'a gpu::TextureView>) {
        if self.aux.is_empty() || !self.pending.is_empty() {
            return;
        }
        let live: Vec<usize> = live.map(key).collect();
        self.aux.retain(|k, _| live.contains(k));
    }

    fn clear_aux(&mut self, enc: &mut gpu::CommandEncoder, lk: usize) {
        let Some(a) = self.aux.get_mut(&lk) else { return };
        a.quiet = if a.clamps { 0 } else { a.quiet.saturating_add(1) };
        a.clamps = false;
        a.drawn = false;
        if a.quiet > BOUNDS_KEEP && !self.always_bounds {
            a.bounds = None;
        }
        let bounds = a.bounds.as_ref().map(clear_bounds);
        let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("ui start"),
            color_attachments: bounds.as_ref().map_or(&[], |b| &b[..]),
            depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                view: &a.depth_view,
                // 1.0 is depth 0 (see `flipped`).
                depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Clear(1.0), store: gpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    /// `layer` (`size` pixels) was just started (cleared) by the caller:
    /// its floor and depth start again. Call after [`UiRenderer::flush`].
    pub fn start_layer(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, layer: &gpu::TextureView, size: [u32; 2]) {
        let lk = key(layer);
        self.aux(device, lk, size[0], size[1]);
        self.clear_aux(enc, lk);
    }

    /// The floor to lay `layer` over the scene with (`clamp(scene * k + c,
    /// m, M)`), or one that changes nothing.
    pub fn floor(&self, layer: &gpu::TextureView) -> &gpu::TextureView {
        self.aux.get(&key(layer)).and_then(|a| a.bounds.as_ref()).map(|b| &b.floor_view).unwrap_or(&self.no_floor)
    }

    /// The ceiling `M` that goes with [`UiRenderer::floor`].
    pub fn ceiling(&self, layer: &gpu::TextureView) -> &gpu::TextureView {
        self.aux.get(&key(layer)).and_then(|a| a.bounds.as_ref()).map(|b| &b.ceiling_view).unwrap_or(&self.no_ceiling)
    }

    /// The floor and ceiling of `layer` when its draws need them: some draw
    /// subtracted or added light (the dark rim of outlined text, glows). A
    /// layer of plain transparency stays inside them by itself.
    pub fn bounds(&self, layer: &gpu::TextureView) -> Option<(&gpu::TextureView, &gpu::TextureView)> {
        self.aux.get(&key(layer)).filter(|a| a.clamps).and_then(|a| a.bounds.as_ref()).map(|b| (&b.floor_view, &b.ceiling_view))
    }

    /// Queues `d` for `layer` (`layer_size` in pixels). Nothing is recorded
    /// until [`UiRenderer::flush`].
    pub fn push(&mut self, device: &gpu::Device, layer: &gpu::TextureView, layer_size: [u32; 2], d: &UiDraw) {
        if d.vertices.is_empty() || d.scissor[2] == 0 || d.scissor[3] == 0 {
            return;
        }
        let texture = d.texture.map(|t| {
            let k = tex_key(t);
            let now = self.stats.flushes;
            let (layout, rep, clamp) = (&self.tex_layout, &self.smp_repeat, &self.smp_clamp);
            self.textures
                .entry(k)
                .and_modify(|e| e.1 = now)
                .or_insert_with(|| (Self::bind(device, layout, t, rep, clamp), now));
            k
        });
        let mut params = d.params;
        params.f2[1] = 0;
        let first = self.vertices.len() as u32;
        self.vertices.extend_from_slice(d.vertices);
        self.pending.push(Pending {
            layer: layer.clone(),
            layer_size,
            params,
            first,
            count: d.vertices.len() as u32,
            texture,
            keep: d.keep,
            neg: d.neg,
            fix: d.fix,
            scissor: d.scissor,
            depth: d.depth,
            color: d.color,
        });
        self.stats.draws += 1;
    }

    /// Whether draws wait to be recorded.
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Whether draws for `layer` wait to be recorded.
    pub fn pending_for(&self, layer: &gpu::TextureView) -> bool {
        let k = key(layer);
        self.pending.iter().any(|p| key(&p.layer) == k)
    }

    /// Drops queued draws without drawing them (the layers they were for
    /// were dropped).
    pub fn discard(&mut self) {
        self.pending.clear();
        self.vertices.clear();
    }

    /// Records every queued draw, in order, into `enc`. One render pass per
    /// run of draws into the same layer.
    pub fn flush(&mut self, device: &gpu::Device, queue: &gpu::Queue, enc: &mut gpu::CommandEncoder) {
        if self.pending.is_empty() {
            return;
        }
        self.stats.flushes += 1;
        let vbytes: &[u8] = bytemuck::cast_slice(&self.vertices);
        let usize_ = std::mem::size_of::<UiParams>() as u64;
        let n = self.pending.len();
        let ulen = n as u64 * UNIFORM_ALIGN;
        let mut ubytes = vec![0u8; ulen as usize];
        for (i, p) in self.pending.iter().enumerate() {
            let o = i * UNIFORM_ALIGN as usize;
            ubytes[o..o + usize_ as usize].copy_from_slice(bytemuck::bytes_of(&p.params));
        }
        // Fresh buffers each flush: the previous ones may still be read by
        // work queued before (a write would land first in the next submit).
        let vbuf = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("ui vertices"),
            size: (vbytes.len() as u64).max(16).next_multiple_of(16),
            usage: gpu::BufferUsages::VERTEX | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ubuf = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("ui uniforms"),
            size: ulen,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vbuf, 0, vbytes);
        queue.write_buffer(&ubuf, 0, &ubytes);
        let ubind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("ui uniforms"),
            layout: &self.uniform_layout,
            entries: &[gpu::BindGroupEntry {
                binding: 0,
                resource: gpu::BindingResource::Buffer(gpu::BufferBinding {
                    buffer: &ubuf,
                    offset: 0,
                    size: gpu::BufferSize::new(usize_),
                }),
            }],
        });
        for n in 0..self.pending.len() {
            let p = &self.pending[n];
            let k = PipeKey { keep: p.keep, neg: p.neg, depth: p.depth, color: p.color, bounds: false };
            // Both kinds at once: a heading must not wait for shaders.
            self.pipeline(device, k);
            self.pipeline(device, PipeKey { bounds: true, ..k });
        }
        let mut i = 0;
        while i < self.pending.len() {
            let lk = key(&self.pending[i].layer);
            let mut j = i;
            while j < self.pending.len() && key(&self.pending[j].layer) == lk {
                j += 1;
            }
            let [lw, lh] = self.pending[i].layer_size;
            if self.aux(device, lk, lw, lh) {
                self.clear_aux(enc, lk);
            }
            let clamps = self.pending[i..j].iter().any(|p| p.neg || matches!(p.keep, Keep::One | Keep::Alpha | Keep::Fix));
            if clamps && self.aux[&lk].bounds.is_none() {
                let layer = self.pending[i].layer.clone();
                self.start_bounds(device, enc, lk, &layer);
            }
            if let Some(a) = self.aux.get_mut(&lk) {
                a.clamps |= clamps;
                a.drawn = true;
            }
            let (dv, bv) = {
                let a = &self.aux[&lk];
                (a.depth_view.clone(), a.bounds.as_ref().map(|b| [b.floor_view.clone(), b.ceiling_view.clone()]))
            };
            let views: Vec<&gpu::TextureView> = std::iter::once(&self.pending[i].layer).chain(bv.iter().flatten()).collect();
            let load = |view| {
                Some(gpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                })
            };
            let colors: Vec<_> = views.into_iter().map(load).collect();
            {
                let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                    label: Some("ui"),
                    color_attachments: &colors,
                    depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                        view: &dv,
                        depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_vertex_buffer(0, vbuf.slice(..));
                pass.set_viewport(0.0, 0.0, lw as f32, lh as f32, 0.0, 1.0);
                let mut cur: Option<PipeKey> = None;
                for (n, p) in self.pending[i..j].iter().enumerate() {
                    let [x, y, w, h] = p.scissor;
                    let x0 = x.min(lw);
                    let y0 = y.min(lh);
                    let x1 = x.saturating_add(w).min(lw);
                    let y1 = y.saturating_add(h).min(lh);
                    if x1 <= x0 || y1 <= y0 {
                        continue;
                    }
                    let pk = PipeKey { keep: p.keep, neg: p.neg, depth: p.depth, color: p.color, bounds: bv.is_some() };
                    if cur != Some(pk) {
                        pass.set_pipeline(&self.pipelines[&pk]);
                        cur = Some(pk);
                    }
                    if matches!(p.keep, Keep::Fix | Keep::OneMinusFix) {
                        let f = p.fix as f64;
                        pass.set_blend_constant(gpu::Color { r: f, g: f, b: f, a: f });
                    }
                    pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
                    let off = ((i + n) as u64 * UNIFORM_ALIGN) as u32;
                    pass.set_bind_group(0, &ubind, &[off]);
                    let tb = p.texture.and_then(|k| self.textures.get(&k)).map(|e| &e.0).unwrap_or(&self.blank);
                    pass.set_bind_group(1, tb, &[]);
                    pass.draw(p.first..p.first + p.count, 0..1);
                }
            }
            self.stats.passes += 1;
            i = j;
        }
        self.pending.clear();
        self.vertices.clear();
        let now = self.stats.flushes;
        self.textures.retain(|_, e| now.saturating_sub(e.1) <= TEXTURE_KEEP);
        self.aux.retain(|_, e| now.saturating_sub(e.last) <= TEXTURE_KEEP);
        self.vbuf = Some(vbuf);
        self.ubuf = Some(ubuf);
    }
}

#[cfg(test)]
mod tests;
