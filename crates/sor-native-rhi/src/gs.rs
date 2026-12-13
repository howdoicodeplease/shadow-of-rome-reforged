//! The GS draw path (`sor-render`'s batches of translated GS draws, drawn
//! with `gs.wgsl`) in API-neutral form, for the native backends: one
//! [`GsBatch`] per `sor-render` flush, a [`GsPass`] per run of draws into
//! one target, and per draw the pipeline state, its uniform block, its
//! texture views and its scissor. Everything stays a wgpu resource: the
//! backends take the raw handles under them.

/// The shader, shared with `sor-render`'s wgpu path.
pub const GS_WGSL: &str = include_str!("../../sor-render/src/gs.wgsl");

/// `GpuVertex` as `gs.wgsl` reads it: (location, byte offset); formats:
/// 0 three f32, 1 four unorm8, 2 three f32, 3 one f32.
pub const GS_ATTRS: [(u32, u32); 4] = [(0, 0), (1, 12), (2, 16), (3, 28)];
pub const GS_STRIDE: u32 = 32;

/// One GS pipeline, as `sor-render`'s `PipeKey`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GsPipe {
    /// Colour blend (alpha is replaced, or for UI layers kept as the
    /// product of the destination factors).
    pub blend: Option<(wgpu::BlendFactor, wgpu::BlendFactor, wgpu::BlendOperation)>,
    pub write_mask: u32,
    pub depth: Option<(wgpu::CompareFunction, bool)>,
    pub ui: bool,
}

/// One draw.
pub struct GsDraw<'a> {
    pub pipe: GsPipe,
    /// Byte offset of its block in [`GsBatch::uniforms`].
    pub uniform_offset: u32,
    /// `gs.wgsl` group 1: colour, palette, depth source, destination copy.
    pub views: &'a [wgpu::TextureView; 4],
    pub first: u32,
    pub count: u32,
    /// x, y, width, height in target pixels (non-empty).
    pub scissor: [u32; 4],
    pub blend_constant: f32,
}

/// A run of draws into one colour target (and depth buffer).
pub struct GsPass<'a> {
    pub color: &'a wgpu::TextureView,
    pub size: [u32; 2],
    pub depth: Option<&'a wgpu::TextureView>,
    pub draws: Vec<GsDraw<'a>>,
}

/// One flush.
pub struct GsBatch<'a> {
    /// Same id = same flush (its runs can come in several calls): the
    /// uniforms and vertices are uploaded once.
    pub id: u64,
    pub uniforms: &'a [u8],
    /// Size of one uniform block (`Uniforms`).
    pub uniform_size: u64,
    pub vertices: &'a [u8],
    pub passes: Vec<GsPass<'a>>,
}
