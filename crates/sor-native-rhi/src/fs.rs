//! Full-screen passes in API-neutral form: `sor-render`'s modern post
//! chain (`post.wgsl`) and the present pass (`present.wgsl`), recorded by
//! the native backends with the same WGSL. Group 0 holds a uniform block
//! at binding 0 and the listed textures and samplers.

/// The shaders, shared with `sor-render`'s wgpu path.
pub const POST_WGSL: &str = include_str!("../../sor-render/src/post.wgsl");
pub const PRESENT_WGSL: &str = include_str!("../../sor-render/src/present.wgsl");
/// Filmic tone mapping + auto exposure (`sor-render` `photo.rs`).
pub const TONEMAP_WGSL: &str = include_str!("../../sor-render/src/tonemap.wgsl");
/// Height fog, scattering and light shafts (`sor-render` `photo.rs`).
pub const ATMOS_WGSL: &str = include_str!("../../sor-render/src/atmos.wgsl");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FsShader {
    Post,
    Present,
    Tonemap,
    Atmos,
}

impl FsShader {
    pub fn wgsl(self) -> &'static str {
        match self {
            FsShader::Post => POST_WGSL,
            FsShader::Present => PRESENT_WGSL,
            FsShader::Tonemap => TONEMAP_WGSL,
            FsShader::Atmos => ATMOS_WGSL,
        }
    }
}

/// One binding of group 0 after the uniform block.
#[derive(Clone, Copy)]
pub enum FsBinding<'a> {
    Texture(&'a wgpu::TextureView),
    /// Linear filtering, clamped, no mips (wgpu's defaults otherwise).
    LinearClamp,
}

/// One full-screen pass (three vertices from `vs`).
pub struct FsPass<'a> {
    pub shader: FsShader,
    pub entry: &'static str,
    /// Colour blend (alpha replaced); `None` writes.
    pub blend: Option<(wgpu::BlendFactor, wgpu::BlendFactor, wgpu::BlendOperation)>,
    pub format: wgpu::TextureFormat,
    pub dst: &'a wgpu::TextureView,
    pub size: [u32; 2],
    /// x, y, width, height; `None` = the whole target.
    pub viewport: Option<[f32; 4]>,
    pub uniforms: &'a [u8],
    pub bindings: Vec<(u32, FsBinding<'a>)>,
}
