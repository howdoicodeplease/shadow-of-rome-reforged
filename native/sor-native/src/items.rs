//! What a game system hands the native backend: draw items in the game's
//! own terms (meshes, joint matrices, lights, sprites, effect parameters),
//! not GS packets.
//!
//! Formats follow the VU1 programs' inputs as documented in `docs/vu1`, so a
//! hook can fill them straight from the memory the original packet code
//! reads, and the same data can be checked against the VU1 ports in
//! `sor-vu1` (see the plan's verification section).

use serde::{Deserialize, Serialize};

pub type Mat4 = [[f32; 4]; 4];

/// A GS render target, keyed exactly as `sor-render` keys its GPU targets,
/// so a native item draws into the same texture the GS path would have
/// drawn into, and later GS passes (post effects) see its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TargetKey {
    /// `FRAME.FBP` (2 KB pages) and `FRAME.FBW` (64-pixel units).
    pub fbp: u32,
    pub fbw: u32,
    /// `FRAME.PSM`.
    pub psm: u8,
    /// `ZBUF.ZBP` and `ZBUF.PSM`, when the item tests or writes depth.
    pub zbuf: Option<(u32, u8)>,
}

/// Where a texture comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TexRef {
    /// Decoded from GS local memory by `sor-gs` (`TEX0` as the game set it).
    /// The transition form: textures are still uploaded by the game's own
    /// transfers, so they are exactly what the GS path samples.
    Gs { tex0: u64, texa: u64 },
    /// A texture the backend already holds, by a key the hook chose (for
    /// example the guest address of the texture data in a loaded file, plus a
    /// CLUT address). The end state: no GS memory involved.
    Native(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Filter {
    #[default]
    Nearest,
    Linear,
}

/// The GS blend `((A - B) * C >> 7) + D` in the forms the game uses. Other
/// forms are added when a system needs them; `sor-render::blend_for` is the
/// complete mapping to reuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Blend {
    #[default]
    Opaque,
    /// `(Cs - Cd) * As + Cd`.
    Alpha,
    /// `Cs * As + Cd`.
    Add,
    /// `Cd - Cs * As`.
    Subtract,
}

/// `TEST.ZTST`: the GS keeps the larger Z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum DepthTest {
    #[default]
    Always,
    GreaterEqual,
    Greater,
    Never,
}

/// `TEX0.TFX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TexFunc {
    #[default]
    Modulate,
    Decal,
    Highlight,
    Highlight2,
}

/// Render state for one item. Mirrors the GS state the original packet set,
/// so a shadow-mode item is drawn the way the GS path draws the same data.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Material {
    pub texture: Option<TexRef>,
    pub filter: Filter,
    pub tfx: TexFunc,
    /// `TEX0.TCC`: texture alpha used.
    pub tcc: bool,
    pub blend: Blend,
    pub depth_test: DepthTest,
    pub depth_write: bool,
    /// Alpha test `ATST = GEQUAL` reference, if on (the common form).
    pub alpha_ref: Option<u8>,
    /// Fog colour (`FOGCOL`) when the part is fogged.
    pub fog: Option<[u8; 3]>,
}

/// The per-frame VU1 header the EE builds at 0x14d750 (`docs/vu1/README.md`).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Camera {
    /// Clip matrix Wc (VU1 0x3f0): the guard-band volume used for rejects.
    pub wc: Mat4,
    /// Screen matrix Ws (VU1 0x3f4): to GS pixel coordinates, offset
    /// included.
    pub ws: Mat4,
    /// `XYOFFSET` in pixels, to go from GS primitive space to the frame
    /// buffer.
    pub offset: [f32; 2],
    /// Fog scale (0x3ee.w) and the XYZF2 fog word (0x3ef).
    pub fog_scale: f32,
}

/// Model lights (VU1 0x3f8 colours, 0x3fc directions), as the program reads
/// them: three directional lights in x/y/z and ambient in w.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelLights {
    /// Lv: rows multiply the world normal; Lv[3] carries the ambient 1.
    pub lv: Mat4,
    /// Lc' (colours already multiplied by the part's base colour / 128).
    pub lc: Mat4,
}

/// One vertex of a VU1 model batch, as the unpacks lay it out: position with
/// matrix address A, normal with matrix address B, 16-bit UV (/4096), and
/// the flag word h (bits 0-4 weight A, 5-9 weight B, 10 back-face sense, 11
/// no-kick).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct ModelVertex {
    pub pos: [f32; 3],
    /// VU1 qword address of matrix A (joint = addr / 4).
    pub mat_a: u32,
    pub normal: [f32; 3],
    /// VU1 qword address of matrix B; 0 = rigid on A, unweighted.
    pub mat_b: u32,
    pub uv: [u16; 2],
    pub h: u32,
}

/// A mesh as uploaded once and drawn many times: the vertex batches of one
/// part in VU order. Each batch is one XGKICK on the PS2, so strips restart
/// at every batch.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelMesh {
    pub vertices: Vec<ModelVertex>,
    /// Vertex counts of the batches, in order.
    pub batches: Vec<u32>,
}

/// Mesh identity: guest address of the part's vertex data and a generation
/// the hook bumps when that memory is reloaded (area change).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MeshKey {
    pub addr: u32,
    pub generation: u32,
}

/// Which VU1 model program the part was set to (`vu_type`); the native
/// shader variant follows it. See `docs/vu1/model-base.md` §4.9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ModelProgram {
    /// model[0]: two-matrix skinned, lit, guard-band triangle reject.
    #[default]
    Base,
    /// model[1]: as Base without the reject.
    NoReject,
    /// model[2]: Base plus the screen-space back-face test.
    BackFace,
    /// model[3]/[4]/[13]: full polygon clipping (the GPU clips; drawn as
    /// Base/BackFace without the reject).
    Clipped { back_face: bool },
    /// model[17]: skinned, unlit constant colour.
    Unlit,
    /// model[18]: no joint matrices (vertices already in world space).
    World,
    /// Effect passes (model[7], [9]-[12], [14]-[16]): not drawn natively
    /// yet; an item with one of these is counted and left to the GS path.
    Effect(u8),
}

/// One model part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelDraw {
    pub mesh: MeshKey,
    pub program: ModelProgram,
    /// Joint matrices from VU1 address 0, 4 qwords each, columns first (the
    /// VU multiplies `M[0]*x + M[1]*y + M[2]*z + M[3]`).
    pub joints: Vec<Mat4>,
    pub camera: Camera,
    pub lights: ModelLights,
    /// Per-part alpha (0x3ee.z): object ID or fade, written to the target's
    /// alpha. Post effects read it, so it must match the GS path exactly.
    pub alpha: u8,
    pub material: Material,
    pub target: TargetKey,
}

/// A screen-space quad, in frame-buffer pixels (GS coordinates minus
/// `XYOFFSET`), with texel coordinates and GS colour (0x80 = 1.0).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Sprite {
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    pub rgba: [u8; 4],
    /// Raw GS Z.
    pub z: u32,
}

/// HUD, text, fades, letterbox, movie frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpriteBatch {
    pub sprites: Vec<Sprite>,
    /// Texture size in texels, for `uv` (unused without a texture).
    pub tex_size: [u32; 2],
    pub material: Material,
    pub target: TargetKey,
}

/// A decoded movie frame, drawn as one sprite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovieFrame {
    pub width: u32,
    pub height: u32,
    /// RGBA8 rows from the IPU decode in `sor-platform::mpeg`.
    pub rgba: Vec<u8>,
    pub rect: [f32; 4],
    pub target: TargetKey,
}

/// A `classSCREFC` module call. Parameters are filled per effect when its
/// phase starts; until then the effect is listed so traces show which ones a
/// scene uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PostEffect {
    DepthOfField { focus: f32, range: f32, strength: f32 },
    BloomGlow { threshold: u8, intensity: u8 },
    BloomGlare,
    StarGlare,
    LightGlare,
    DirectionalGlow,
    ColorCorrection,
    GradationFog,
    LightScattering,
    HeatHaze,
    Water,
    LensFlare,
    CrossFade { alpha: u8 },
    /// Any module not listed, by the address `call_module` dispatched to.
    Other(u32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PostDraw {
    pub effect: PostEffect,
    pub target: TargetKey,
}

/// Everything a system can hand the backend. Variants for particles, water,
/// stage geometry and shadows are added by their phases (the plan lists the
/// inputs each needs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
pub enum Item {
    Model(ModelDraw),
    Sprites(SpriteBatch),
    Movie(MovieFrame),
    Post(PostDraw),
}

impl Item {
    pub fn target(&self) -> TargetKey {
        match self {
            Item::Model(d) => d.target,
            Item::Sprites(d) => d.target,
            Item::Movie(d) => d.target,
            Item::Post(d) => d.target,
        }
    }
}
