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
/// Motion blur (`sor-render` `photo.rs`).
pub const BLUR_WGSL: &str = include_str!("../../sor-render/src/blur.wgsl");
/// Lens glare, chromatic aberration, vignette (`sor-render` `photo.rs`).
pub const LENS_WGSL: &str = include_str!("../../sor-render/src/lens.wgsl");
/// Depth of field and focus blur, drifting mist (`sor-render`
/// `depth_fx.rs`).
pub const DOF_WGSL: &str = include_str!("../../sor-render/src/dof.wgsl");
pub const MIST_WGSL: &str = include_str!("../../sor-render/src/mist.wgsl");
/// Footprints, dust and wet surfaces (`sor-render` `ground.rs`).
pub const GROUND_WGSL: &str = concat!(include_str!("../../sor-render/src/depth_copy.wgsl"), include_str!("../../sor-render/src/ground.wgsl"));
/// The same reading the depth buffer itself (no copy; Vulkan).
pub const GROUND_Z_WGSL: &str = concat!(include_str!("../../sor-render/src/depth_direct.wgsl"), include_str!("../../sor-render/src/ground.wgsl"));
/// Volumetric light and cloud shadows (`sor-render` `volume.rs`).
pub const VOLUME_WGSL: &str = concat!(
    include_str!("../../sor-render/src/clouds_common.wgsl"),
    include_str!("../../sor-render/src/depth_copy.wgsl"),
    include_str!("../../sor-render/src/volume.wgsl")
);
/// The same reading the depth buffer itself (no copy; Vulkan).
pub const VOLUME_Z_WGSL: &str = concat!(
    include_str!("../../sor-render/src/clouds_common.wgsl"),
    include_str!("../../sor-render/src/depth_direct.wgsl"),
    include_str!("../../sor-render/src/volume.wgsl")
);
/// Physical sky and clouds (`sor-render` `sky.rs`), after the shared
/// cloud layer.
/// Falling rain and snow (`sor-render` `precip.rs`).
pub const PRECIP_WGSL: &str = concat!(include_str!("../../sor-render/src/depth_copy.wgsl"), include_str!("../../sor-render/src/precip.wgsl"));
/// Rain and snow reading the frame's depth buffer itself (Vulkan).
pub const PRECIP_Z_WGSL: &str = concat!(include_str!("../../sor-render/src/depth_direct.wgsl"), include_str!("../../sor-render/src/precip.wgsl"));
pub const SKY_WGSL: &str = concat!(include_str!("../../sor-render/src/clouds_common.wgsl"), include_str!("../../sor-render/src/sky.wgsl"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FsShader {
    Post,
    Present,
    Tonemap,
    Atmos,
    Blur,
    Lens,
    Ground,
    Volume,
    GroundZ,
    VolumeZ,
    Sky,
    Precip,
    PrecipZ,
    Dof,
    Mist,
}

impl FsShader {
    pub const ALL: [FsShader; 15] = [
        FsShader::Post,
        FsShader::Present,
        FsShader::Tonemap,
        FsShader::Atmos,
        FsShader::Blur,
        FsShader::Lens,
        FsShader::Ground,
        FsShader::Volume,
        FsShader::GroundZ,
        FsShader::VolumeZ,
        FsShader::Sky,
        FsShader::Precip,
        FsShader::PrecipZ,
        FsShader::Dof,
        FsShader::Mist,
    ];

    pub fn wgsl(self) -> &'static str {
        match self {
            FsShader::Post => POST_WGSL,
            FsShader::Present => PRESENT_WGSL,
            FsShader::Tonemap => TONEMAP_WGSL,
            FsShader::Atmos => ATMOS_WGSL,
            FsShader::Blur => BLUR_WGSL,
            FsShader::Lens => LENS_WGSL,
            FsShader::Ground => GROUND_WGSL,
            FsShader::Volume => VOLUME_WGSL,
            FsShader::GroundZ => GROUND_Z_WGSL,
            FsShader::VolumeZ => VOLUME_Z_WGSL,
            FsShader::Sky => SKY_WGSL,
            FsShader::Precip => PRECIP_WGSL,
            FsShader::PrecipZ => PRECIP_Z_WGSL,
            FsShader::Dof => DOF_WGSL,
            FsShader::Mist => MIST_WGSL,
        }
    }
}

/// One binding of group 0 after the uniform block.
#[derive(Clone, Copy)]
pub enum FsBinding<'a> {
    Texture(&'a gpu::TextureView),
    /// Linear filtering, clamped, no mips (wgpu's defaults otherwise).
    LinearClamp,
}

/// One full-screen pass (three vertices from `vs`).
pub struct FsPass<'a> {
    pub shader: FsShader,
    pub entry: &'static str,
    /// Colour blend (alpha replaced); `None` writes.
    pub blend: Option<(gpu::BlendFactor, gpu::BlendFactor, gpu::BlendOperation)>,
    pub format: gpu::TextureFormat,
    pub dst: &'a gpu::TextureView,
    pub size: [u32; 2],
    /// x, y, width, height; `None` = the whole target.
    pub viewport: Option<[f32; 4]>,
    pub uniforms: &'a [u8],
    pub bindings: Vec<(u32, FsBinding<'a>)>,
}
