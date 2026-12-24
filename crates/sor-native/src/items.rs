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

/// Which picture an item belongs to. Upscalers and frame generation work on
/// the 3D scene only; HUD, menus and text are drawn on their own layer at
/// output resolution and composited after both, so they are never upscaled,
/// jittered or interpolated (see the plan, "Upscaling and frame generation").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Layer {
    #[default]
    Scene,
    Ui,
}

/// Identity of one model part across frames (instance address and part
/// number), so the backend can keep last frame's matrices for motion
/// vectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct PartKey {
    pub instance: u32,
    pub part: u32,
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
    /// `Cs * FIX + Cd` (`ALPHA` 0x68, FIX 0x80 = 1.0): the specular
    /// light-map pass of model[12].
    AddFix(u8),
    /// `Cs * Ad + Cd` (`ALPHA` 0x58): the same pass, weighted by the alpha
    /// already in the target.
    AddDst,
    /// `(Cs - Cd) * FIX + Cd` (`ALPHA` 0x64): model parts fading in or out
    /// (FIX 0x80 = 1.0). The shader scales Cs by FIX (as for `AddFix`);
    /// the blend adds `Cd * (1 - FIX)` through the blend constant.
    AlphaFix(u8),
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
    /// `CLAMP` is REPEAT in both directions (texture coordinates wrap);
    /// otherwise they clamp to the edge.
    #[serde(default)]
    pub repeat: bool,
    /// The second pass of `TEST.AFAIL = RGB_ONLY`: draws only the pixels
    /// that FAIL the alpha test (alpha below `alpha_ref`), colour only (the
    /// target's alpha and depth are kept). Models and stage parts.
    #[serde(default)]
    pub alpha_fail: bool,
}

impl Material {
    /// The shader's alpha-test parameter (`misc.z` of `model.wgsl` and
    /// `stage.wgsl`): -1 = off, `r` >= 0 = keep alpha >= r, `-2 - r` = keep
    /// alpha < r (the [`Material::alpha_fail`] pass).
    pub fn alpha_param(&self) -> f32 {
        match (self.alpha_ref, self.alpha_fail) {
            (None, _) => -1.0,
            (Some(r), false) => r as f32,
            (Some(r), true) => -2.0 - r as f32,
        }
    }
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
    /// model[12]'s second pass (docs/vu1/model-effects.md, spec3): the
    /// specular light map. Positions and the triangle reject as Base;
    /// ST = 0.5 + Rate * (nV x H).xy with nV = R * nW; colour constant.
    /// The draw's `lights` carry its inputs: `lv` columns 0-2 = R (VU
    /// 0x3e8-0x3ea), column 3 = H (0x3eb); `lc` column 3 = the constant
    /// RGB (0x3e7), `lc[0][0]` = Rate (0x3ec.w). The lit first pass is an
    /// ordinary Base draw.
    LightMap,
    /// model[13]'s second pass: LightMap with model[3]'s clipping (the
    /// lit first pass is a `Clipped { back_face: false }` draw).
    LightMapClipped,
    /// model[15] (`lit`, see-through parts with attr 0x400) and model[10]
    /// (refraction, constant colour `lights.lc[3]`): ST from the screen
    /// position and the world normal, `(S.xy - c) / 1024 + k * nW.xy`
    /// (docs/vu1/model-effects.md; sor-vu1 effects.rs `screen_uv`). `c`
    /// and `k` are f32 bits. Reject as Base.
    ScreenUv { lit: bool, c: [u32; 2], k: u32 },
    /// model[14] (mask, part attr 0x200): Base plus a per-vertex plane
    /// test: the triangle a vertex completes is dropped when
    /// `row . (pW, 1)` (VU 0x284 column z, f32 bits) is negative.
    Mask { row: [u32; 4] },
    /// model[11] (spec2, part attr 0x100): the light-map pass alone
    /// (LightMap's ST and constant colour) with the screen-space
    /// back-face test and the reject.
    LightMapCull,
    /// Effect passes (model[7], [9]-[12], [14]-[16]): not drawn natively
    /// yet; an item with one of these is counted and left to the GS path.
    Effect(u8),
}

/// One model part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelDraw {
    /// For motion vectors: last frame's draw of the same part is found by
    /// this key.
    pub part: PartKey,
    pub mesh: MeshKey,
    pub program: ModelProgram,
    /// Joint matrices from VU1 address 0, 4 qwords each, columns first (the
    /// VU multiplies `M[0]*x + M[1]*y + M[2]*z + M[3]`).
    pub joints: Joints,
    pub camera: Camera,
    pub lights: ModelLights,
    /// Per-part alpha (0x3ee.z): object ID or fade, written to the target's
    /// alpha. Post effects read it, so it must match the GS path exactly.
    pub alpha: u8,
    pub material: Material,
    pub target: TargetKey,
}

/// A pose, shared by every draw of its model: one is up to 4 KB, a model
/// has a draw per part and pass, and draws are copied several times on
/// their way to the screen. Reads like the `Vec` it holds; writing to one
/// that is shared copies it first.
#[derive(Clone, Default, PartialEq)]
pub struct Joints(std::sync::Arc<Vec<Mat4>>);

impl Joints {
    /// No joints (shared, so it costs nothing).
    pub fn none() -> Joints {
        static NONE: std::sync::OnceLock<Joints> = std::sync::OnceLock::new();
        NONE.get_or_init(Joints::default).clone()
    }
}

impl Joints {
    /// The same for two that are one shared pose, and for no other pose
    /// while either is held.
    pub fn id(&self) -> usize {
        std::sync::Arc::as_ptr(&self.0) as usize
    }
}

impl std::ops::Deref for Joints {
    type Target = Vec<Mat4>;
    fn deref(&self) -> &Vec<Mat4> {
        &self.0
    }
}

impl std::ops::DerefMut for Joints {
    fn deref_mut(&mut self) -> &mut Vec<Mat4> {
        std::sync::Arc::make_mut(&mut self.0)
    }
}

impl std::fmt::Debug for Joints {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<Vec<Mat4>> for Joints {
    fn from(v: Vec<Mat4>) -> Joints {
        Joints(std::sync::Arc::new(v))
    }
}

impl FromIterator<Mat4> for Joints {
    fn from_iter<I: IntoIterator<Item = Mat4>>(it: I) -> Joints {
        it.into_iter().collect::<Vec<_>>().into()
    }
}

impl<'a> IntoIterator for &'a Joints {
    type Item = &'a Mat4;
    type IntoIter = std::slice::Iter<'a, Mat4>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl Serialize for Joints {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_slice().serialize(s)
    }
}

impl<'de> Deserialize<'de> for Joints {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Joints, D::Error> {
        Vec::<Mat4>::deserialize(d).map(Joints::from)
    }
}

impl ModelProgram {
    /// The shader's effect constants (`Params.fx`): ScreenUv `c.x, c.y, k`,
    /// Mask the plane row; zero otherwise.
    pub fn fx(&self) -> [f32; 4] {
        match *self {
            ModelProgram::ScreenUv { c, k, .. } => [f32::from_bits(c[0]), f32::from_bits(c[1]), f32::from_bits(k), 0.0],
            ModelProgram::Mask { row } => row.map(f32::from_bits),
            _ => [0.0; 4],
        }
    }
}

/// One model instance (`classMODEL::draw_entry`): every part and texture
/// group the native path draws, in the order the game linked them. Parts
/// the native path does not draw yet (semi-transparent, effect passes,
/// clipped) are left to the GS path and are not in `draws`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelSet {
    /// Guest address of the `classMODEL`.
    pub instance: u32,
    pub draws: Vec<ModelDraw>,
}

/// One vertex of a VU1 stage (level geometry) batch, as the unpacks lay it
/// out (`docs/vu1/stage.md` §2.4): object-space position, 16-bit UV
/// (/4096) and the prelit colour bytes with the flag byte f (bit 1: no
/// triangle closes here, a strip restart; bit 0: winding parity for the
/// back-face programs). Normals are uploaded by the game but no stage
/// program reads them.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct StageVertex {
    pub pos: [f32; 3],
    pub uv: [u16; 2],
    pub rgbf: [u8; 4],
}

/// The vertices of one stage part, all its texture groups in order. Unlike
/// a model part, the strip runs on across the 20-vertex batches and from
/// one group into the next (the GS vertex queue is only reset by the
/// part's `PRIM`), so the triangle closed by vertex `i` is `(i-2, i-1, i)`
/// for every `i >= 2` whose f bit 1 is clear, drawn with the texture of
/// `i`'s group.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StageMesh {
    pub vertices: Vec<StageVertex>,
    /// Vertex counts of the groups, in order.
    pub groups: Vec<u32>,
}

/// Which VU1 stage program the part was set to (`vu_type`,
/// `docs/vu1/stage.md` §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum StageProgram {
    /// stage[0]: prelit, guard-band triangle reject.
    #[default]
    Prelit,
    /// stage[1]: as Prelit plus the screen-space back-face test.
    PrelitBackFace,
    /// stage[2]: prelit plus up to four point lights.
    Lit,
    /// stage[3]: as Lit plus the back-face test.
    LitBackFace,
    /// stage[11]/[12]: prelit, the back-face test in the mirrored sense
    /// (the water's planar reflection, VU1 0x40c3f0).
    PrelitMirror,
}

/// Point lights as stage[2]/[3] read them (VU1 0x3f8 / 0x3fc): `lc` rows
/// are the light colours (rgb, 0..1 scale before the program's x128) and
/// `lv` rows 0..2 the x, y, z of lights 0..3, row 3 the falloff `k^2`.
/// Unused lights have zero colour; the builder zeroes their positions too
/// (the game leaves stack garbage there, harmless on the VU, not on a GPU).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct StageLights {
    pub lc: Mat4,
    pub lv: Mat4,
}

/// One stage part (`MD_PARTS_WORK` of a `classMODEL_SCR`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageDraw {
    pub part: PartKey,
    pub mesh: MeshKey,
    pub program: StageProgram,
    /// `fog_scale` is 0x3ee.w (fs): fog `F = min(fs * Z, 255)`.
    pub camera: Camera,
    pub lights: StageLights,
    /// The part's alpha tag (0x3ee.z), written to the target's alpha.
    pub alpha: u8,
    /// One material per texture group, in mesh order; `fog` is `FOGCOL`
    /// when the part's `PRIM.FGE` is set.
    pub groups: Vec<Material>,
    pub target: TargetKey,
    /// The full-clipping version of `program` (stage[4..7],
    /// `docs/vu1/clipping.md` §7): a triangle with a vertex outside Wc is
    /// clipped instead of dropped, and its piece is drawn without fog
    /// (Prim1 clears `FGE`).
    #[serde(default)]
    pub clip: bool,
}

/// [`PartKey::part`] bit of a level part the game left out of the picture
/// (behind the camera, too far): not drawn, only there for ray tracing, so
/// that it casts its shadow wherever the camera looks.
pub const STAGE_UNSEEN: u32 = 0x4_0000;

/// [`PartKey::part`] bit of a character's or prop's part the game left out
/// of the picture because the camera looks elsewhere: not drawn, only there
/// for ray tracing, so that shadows, reflections and bounced light do not
/// come and go as the camera turns. The rest of the key is the part's own,
/// so what follows a part from frame to frame leaves the bit out
/// ([`PartKey::seen`]).
pub const MODEL_UNSEEN: u32 = 0x100_0000;

impl PartKey {
    /// The same part's key whether or not it is in the picture.
    pub fn seen(self) -> PartKey {
        PartKey { part: self.part & !MODEL_UNSEEN, ..self }
    }
}

/// One `classSCR::entry` call: the parts of a level model the native path
/// draws, in link order. Parts left to the GS path (semi, moving) are not
/// in `draws`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageSet {
    /// Guest address of the `classMODEL_SCR`.
    pub instance: u32,
    pub draws: Vec<StageDraw>,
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
    pub layer: Layer,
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
    /// RGBA8 rows read back from the game's macroblocks (the PS2 way;
    /// empty when the decoder handed its picture over directly, `yuv`).
    pub rgba: Vec<u8>,
    pub rect: [f32; 4],
    pub target: TargetKey,
    /// The decoder's own picture for this field, straight from
    /// `sor-platform::mpeg` (no macroblocks, no GS upload): the renderer
    /// converts it on the GPU.
    #[serde(default)]
    pub yuv: Option<MovieYuv>,
    /// Which movie and where in it (for the HD pack).
    #[serde(default)]
    pub source: Option<MovieSource>,
}

/// One field of a decoded picture as YCbCr 4:2:0 planes (BT.601 studio
/// range, as the IPU took them).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovieYuv {
    pub width: u32,
    pub height: u32,
    /// `width * height` luma bytes.
    pub y: Vec<u8>,
    pub chroma: [u32; 2],
    /// `chroma[0] * chroma[1]` bytes each.
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
}

/// A movie by its file (`IMAGEn/NNNN.pss`) and the field shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovieSource {
    pub bank: u8,
    pub index: u16,
    /// The game's picture count (1 = the first picture).
    pub picture: u32,
    /// 0 top field, 1 bottom field.
    pub half: u8,
}

impl MovieSource {
    /// The HD pack's frame (one per field: `2 x picture + half`).
    pub fn hd_frame(&self) -> u32 {
        self.picture.saturating_sub(1) * 2 + u32::from(self.half)
    }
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
    /// An effect by its `SCREFC_ID_*` number, as `classSCREFC::apply_effect`
    /// runs it (the whole effect: its work passes and its final pass).
    Id(u8),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PostDraw {
    pub effect: PostEffect,
    pub target: TargetKey,
    /// Draw the effect natively (`sor_native::post::drawn`); otherwise it
    /// was taken over to be left out.
    #[serde(default)]
    pub draw: bool,
    /// The effect's work slot (`SCREFC_WORK`, 0x200 bytes: the 16-byte
    /// header, `data_size` words of parameters, then values the effect
    /// keeps) as the game left it after `apply_effect`, so after the
    /// effect's per-frame update.
    #[serde(default)]
    pub wk: Vec<u8>,
    #[serde(default)]
    pub env: PostEnv,
    /// Whatever else the effect's native pass needs that only the guest
    /// side can work out (tables computed with the PS2's float rules,
    /// values read from its module), filled per effect by the capture
    /// (`sor-machine` `native/post_*.rs` `extra`).
    #[serde(default)]
    pub extra: Vec<u32>,
}

/// Game state a native post effect may need besides its work.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PostEnv {
    /// The `classSCREFC` (`this` of `apply_effect`).
    pub this: u32,
    /// `classSCREFC` bytes `0x7800..0x7900` (`pkt` 0x7820, `mpModule`
    /// 0x7840, `mFrame` 0x7848, `mEnv` 0x78b4, `mClut_adr` 0x78d0), at
    /// [`PostEnv::SCREFC_AT`] onwards.
    pub screfc: Vec<u8>,
    /// The scene matrices at 0x4d38b0..0x4d3a30 (six 4x4 float matrices,
    /// column-major as the VU0 reads them; world-to-screen `mWs` is the
    /// first, the one effects project lights with 0x4d39b0 the fifth).
    pub cam: Vec<u8>,
}

impl PostEnv {
    /// Offset in `classSCREFC` where [`PostEnv::screfc`] starts.
    pub const SCREFC_AT: u32 = 0x7800;
    /// Guest address [`PostEnv::cam`] starts at.
    pub const CAM_AT: u32 = 0x4d38b0;
    pub const CAM_LEN: u32 = 0x180;

    /// A `u32` of `classSCREFC` at offset `off` (0 outside the copy).
    pub fn screfc_u32(&self, off: u32) -> u32 {
        let i = off.wrapping_sub(Self::SCREFC_AT) as usize;
        self.screfc.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// The effects' scissor lines (`mEnv`, top and bottom) opened to
    /// `0..bottom`: the game narrows them to the picture between its
    /// cutscene bars, and a renderer that leaves the bars out needs the
    /// effects on the whole picture.
    pub fn open_scissor(&mut self, bottom: u32) {
        for (off, v) in [(0x78c0, 0), (0x78c4, bottom)] {
            let i = (off - Self::SCREFC_AT) as usize;
            if let Some(b) = self.screfc.get_mut(i..i + 4) {
                b.copy_from_slice(&u32::to_le_bytes(v));
            }
        }
    }

    /// The 4x4 float matrix at guest address `addr` (inside the camera
    /// copy), as 16 floats in memory order.
    pub fn matrix(&self, addr: u32) -> Option<[f32; 16]> {
        let i = addr.checked_sub(Self::CAM_AT)? as usize;
        let b = self.cam.get(i..i + 64)?;
        let mut m = [0f32; 16];
        for (k, v) in m.iter_mut().enumerate() {
            *v = f32::from_le_bytes([b[k * 4], b[k * 4 + 1], b[k * 4 + 2], b[k * 4 + 3]]);
        }
        Some(m)
    }
}

impl PostDraw {
    /// A byte of the effect's work at offset `off` (0 past its end).
    pub fn u8(&self, off: usize) -> u8 {
        self.wk.get(off).copied().unwrap_or(0)
    }
    pub fn u32(&self, off: usize) -> u32 {
        self.wk.get(off..off + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn i32(&self, off: usize) -> i32 {
        self.u32(off) as i32
    }
    pub fn f32(&self, off: usize) -> f32 {
        f32::from_bits(self.u32(off))
    }
    /// The effect's `SCREFC_ID_*`.
    pub fn id(&self) -> u8 {
        match self.effect {
            PostEffect::Id(id) => id,
            _ => self.u8(0),
        }
    }
}

/// One GS register write of a 2D primitive list, as the game's primitive
/// builder (`classPRIM_OT::draw_tag_make`) wrote it: a PACKED-mode
/// descriptor with its 128-bit data (`packed`), or a register write
/// (A+D or REGLIST) with `hi` unused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiOp {
    pub packed: bool,
    pub reg: u8,
    pub lo: u64,
    pub hi: u64,
}

/// One primitive list (`classPRIM_OT`) of the HUD, menus, text, fades and
/// screen-space effects: the register writes its primitives make, in
/// order. The renderer assembles them from the GS state at the item's
/// mark, so the list draws exactly what its packets would have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiList {
    /// Guest address of the `classPRIM_OT`.
    pub ot: u32,
    pub ops: Vec<UiOp>,
}

/// The gameplay HUD the PC way (display.ini `hud_renderer = pc`): the
/// records the game's HUD code entered into its 2D list (`classPRIM_OT`
/// 0x4f0800: life gauge, item box, crowd meter, numbers, icons), read
/// straight from the list, each tagged with the HUD element (the game
/// routine) that entered it. No packet is read: the renderer draws the
/// records itself and places each element for the screen's shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HudList {
    /// Guest address of the `classPRIM_OT`.
    pub ot: u32,
    pub recs: Vec<HudRec>,
}

/// One record of a [`HudList`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HudRec {
    /// The game routine that entered the record (the caller of
    /// `classPRIM_OT::entry`, or of `classANM_SPR::spr_gp_disp` for its
    /// sprites); 0 when not known. See [`hud_elem`].
    pub elem: u32,
    /// Which part of the element: the sprite number + 1 for records
    /// `spr_gp_disp` made (its `id` argument), 0 for ones the element
    /// entered itself (gauge fills, strips).
    pub part: u32,
    pub kind: HudKind,
}

/// What a [`HudRec`] does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HudKind {
    /// Sets a GS register for the records after it: the game's `REG`
    /// records (alpha test, filtering, clipping), and the blend factor or
    /// fog colour a blended or fogged record sets first.
    Reg { reg: u8, value: u64 },
    /// A shape: its attributes (GS `PRIM`: type, blending, texturing,
    /// context), texture (`TEX0`, as `classTEX_HANDLE::get_tex0` gives it),
    /// colour, and corners in the game's screen units (`XYZF2`: 1/16 px
    /// plus the screen offset; `UV` in 1/16 texels).
    Prim { prim: u16, tex0: Option<u64>, rgba: u32, verts: Vec<HudVert> },
}

/// A corner of a [`HudKind::Prim`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HudVert {
    pub xyz: u64,
    pub uv: u32,
    /// This corner's own colour (Gouraud records, and shapes the PC draws
    /// with a gradient); `None`: the record's.
    pub rgba: Option<u32>,
    /// Perspective texture coordinates (`ST`, two floats' bits) and `Q`
    /// (float bits), for records that give them instead of `UV`.
    pub st: Option<u64>,
    pub q: Option<u32>,
}

impl HudVert {
    pub fn at(xyz: u64) -> HudVert {
        HudVert { xyz, uv: 0, rgba: None, st: None, q: None }
    }
}

/// Where a HUD element sits, by the game routine that draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudPlace {
    /// Kept at the left edge of the HUD area.
    Left,
    /// Kept at the right edge of the HUD area.
    Right,
    /// Over something in the 3D world (cursors, talk icons, NPC bars):
    /// moves with the 3D.
    World,
    /// Not known: placed by its position on the screen.
    Auto,
}

/// The place of the element drawn by game routine `elem`.
pub fn hud_elem(elem: u32) -> HudPlace {
    match elem {
        // classGAUGE::entry00_life_gauge, classITEM_DISP::item_entry.
        0x20f400 | 0x205210 => HudPlace::Left,
        // classCOCKPIT::level_disp_trans (crowd meter, salvos, chains).
        0x207490 => HudPlace::Right,
        // classITEM_DISP::entry_arrow_icon, lock-on / throw cursors, NPC
        // life gauge. (`select_cursor_disp` 0x201be0 is not one of them:
        // it draws the action menu's panel and arrow, a screen box whose
        // words come from the message text, so it is placed with them.)
        0x204dc0 | 0x1fdab0 | 0x2013d0 | 0x20eed0 => HudPlace::World,
        _ => HudPlace::Auto,
    }
}

impl HudList {
    /// The GS register writes the records stand for, in order (as the
    /// game's `draw_tag_make` would send them), and the element of each.
    /// The GS model takes the state they leave at the item's mark.
    pub fn ops(&self) -> (Vec<UiOp>, Vec<u32>) {
        const PRIM: u8 = 0x00;
        const RGBAQ: u8 = 0x01;
        const ST: u8 = 0x02;
        const UV: u8 = 0x03;
        const XYZF2: u8 = 0x04;
        const TEX0_1: u8 = 0x06;
        let mut ops = Vec::new();
        let mut elems = Vec::new();
        let mut put = |reg: u8, lo: u64, e: u32| {
            ops.push(UiOp { packed: false, reg, lo, hi: 0 });
            elems.push(e);
        };
        for r in &self.recs {
            match &r.kind {
                HudKind::Reg { reg, value } => put(*reg, *value, r.elem),
                HudKind::Prim { prim, tex0, rgba, verts } => {
                    put(PRIM, *prim as u64, r.elem);
                    if let Some(t) = tex0 {
                        put(TEX0_1 + ((*prim >> 9) & 1) as u8, *t, r.elem);
                    }
                    put(RGBAQ, (0x3f80_0000u64 << 32) | *rgba as u64, r.elem);
                    for v in verts {
                        if v.rgba.is_some() || v.q.is_some() {
                            let q = v.q.unwrap_or(0x3f80_0000) as u64;
                            put(RGBAQ, (q << 32) | v.rgba.unwrap_or(*rgba) as u64, r.elem);
                        }
                        if let Some(st) = v.st {
                            put(ST, st, r.elem);
                        } else if tex0.is_some() {
                            put(UV, v.uv as u64, r.elem);
                        }
                        put(XYZF2, v.xyz, r.elem);
                    }
                }
            }
        }
        (ops, elems)
    }

    /// As a register list (`UiList`).
    pub fn ui(&self) -> UiList {
        UiList { ot: self.ot, ops: self.ops().0 }
    }
}

/// A whole-frame operation the game does with one GS sprite each frame:
/// the clear of the frame and depth buffer before the scene, and the copy
/// of the finished picture into the display buffer (`classSYSTEM::
/// draw_to_disp`). The target is the frame (and depth) buffer at the
/// item's mark (`NativeCtx`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameOp {
    pub kind: FrameOpKind,
    /// Destination rectangle in GS pixels: x0, y0, x1, y1 (exclusive).
    pub rect: [u32; 4],
    /// `FRAME.FBMSK`: bits of the target pixel kept.
    pub fbmsk: u32,
    /// The packet's register writes other than vertices (register, value),
    /// in order: the GS context keeps what the packet leaves for what is
    /// drawn after it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regs: Vec<(u8, u64)>,
    /// How many of `regs` come before the sprite: the target is the
    /// context then (the copy packet sets the display buffer, draws, and
    /// sets the draw buffer back).
    #[serde(default)]
    pub regs_before: u32,
    /// An operation inside the frame (the water's reflection buffer clear
    /// and picture copy), not the display copy or the frame clear: no
    /// anti-aliasing resolve, no HUD-layer move, no PC-picture swap.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inner: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FrameOpKind {
    /// Fills the rectangle with `rgba` (GS 8-bit values) and depth `z`
    /// (GS units), when the depth buffer at the mark is written.
    Clear { rgba: [u8; 4], z: u32 },
    /// Copies the frame buffer at page `fbp` (pixel `src` at the rectangle's
    /// top-left) 1:1 into the rectangle, or scaled by `stretch`.
    Copy {
        fbp: u32,
        fbw: u32,
        psm: u8,
        src: [u32; 2],
        /// A scaled copy (menus and movies stretch 224 lines to 256):
        /// point sampled as the GS does it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stretch: Option<CopyStretch>,
    },
}

/// A scaled display copy: the sprite's corners and texture coordinates as
/// the GS takes them, all in 1/16 units (positions with `XYOFFSET` taken
/// off). The GS samples pixel `p` (1/16 position `16 p`) at
/// `u0 + (16 p - x0) (u1 - u0) / (x1 - x0)`, texel `floor(u / 16)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyStretch {
    pub x: [i32; 2],
    pub y: [i32; 2],
    pub u: [i32; 2],
    pub v: [i32; 2],
}

impl CopyStretch {
    /// Texel offset at GS pixel 0 and texels per pixel, per axis:
    /// texel(p) = floor(a + p * b).
    pub fn affine(&self) -> [[f64; 2]; 2] {
        let ax = |p: [i32; 2], t: [i32; 2]| {
            let k = f64::from(t[1] - t[0]) / f64::from((p[1] - p[0]).max(1));
            [(f64::from(t[0]) - f64::from(p[0]) * k) / 16.0, k]
        };
        [ax(self.x, self.u), ax(self.y, self.v)]
    }
}

/// One model part drawn into the planar shadow mask
/// (`classSHADOW::shadowplanner_draw`): the part's mesh skinned as usual,
/// then flattened onto the shadow plane along the light.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShadowCaster {
    /// The part as the VU1 model[0] program draws it in the shadow pass:
    /// `camera` is the scene camera times [`ShadowCaster::flatten`],
    /// `material` holds only the depth test and, for cut-out parts, the
    /// texture and alpha test.
    pub draw: ModelDraw,
    /// `Vu0_make_matrix_shadow(plane, -light_dir)`: world to its shadow on
    /// the plane.
    pub flatten: Mat4,
    /// `SHADOW_MODEL_WORK::id`: which of the four mask bits the caster
    /// sets.
    pub group: u8,
    /// `SHADOW_MODEL_WORK::attr` bit 1 clear: the shadow falls on
    /// everything it covers, not only on the receiving ground (frame
    /// alpha tag `0xf8 + group`).
    pub everywhere: bool,
    /// The scene camera without the flattening (the backends' shadow map
    /// finds each screen pixel's world point with it); `None` from older
    /// recordings: drawn the planar way.
    #[serde(default)]
    pub scene: Option<Camera>,
}

/// PC option for planar shadows (F1 > Display): 0 = original (the PS2's
/// soft edge, one GS pixel wide, half a GS pixel down and right), 1 = sharp
/// (edges filtered at the output resolution), 2 = sharp and cast by the
/// models' detailed parts. Read by every backend when it draws
/// `Item::Shadows`, and by sor-machine when it picks the casters.
pub static SHADOW_QUALITY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// [`SHADOW_QUALITY`], or `SOR_SHADOW_QUALITY` (0-2) when set (tests).
pub fn shadow_quality() -> u8 {
    use std::sync::OnceLock;
    static ENV: OnceLock<Option<u8>> = OnceLock::new();
    let env = *ENV.get_or_init(|| std::env::var("SOR_SHADOW_QUALITY").ok().and_then(|v| v.trim().parse().ok()));
    env.unwrap_or_else(|| SHADOW_QUALITY.load(std::sync::atomic::Ordering::Relaxed)).min(2)
}

/// PC option: a character's planar shadow does not darken ground the
/// level's own (baked) shading already has in shade. The stage pass hands
/// each shadow-receiving pixel's vertex light to the shadow pass in the
/// spare fraction of its alpha tag; the shadow then only darkens down to
/// `scale` times the neutral light (128). Off = the PS2's plain multiply.
pub static SHADOW_MERGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// [`SHADOW_MERGE`], or `SOR_SHADOW_MERGE` (0/1) when set (tests).
pub fn shadow_merge() -> bool {
    use std::sync::OnceLock;
    static ENV: OnceLock<Option<bool>> = OnceLock::new();
    let env = *ENV.get_or_init(|| std::env::var("SOR_SHADOW_MERGE").ok().map(|v| v.trim() != "0"));
    env.unwrap_or_else(|| SHADOW_MERGE.load(std::sync::atomic::Ordering::Relaxed))
}

/// PC option: soft shadow edges, the radius in quarter GS pixels (0 = the
/// edge [`shadow_quality`] gives: the PS2's or sharp). The same width on
/// screen at any resolution; a spread over the receiving ground only.
pub static SHADOW_SOFT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Soft edge radius of the Soft shadows level, in quarter GS pixels.
pub const SHADOW_SOFT_MODERN: u8 = 6;
/// Soft edge radius of the (non-exact) Original shadows level: about the
/// PS2's own softness, drawn smooth at the screen's resolution.
pub const SHADOW_SOFT_ORIGINAL: u8 = 4;

/// [`SHADOW_SOFT`], or `SOR_SHADOW_SOFT` (quarter GS pixels) when set.
pub fn shadow_soft() -> u8 {
    use std::sync::OnceLock;
    static ENV: OnceLock<Option<u8>> = OnceLock::new();
    let env = *ENV.get_or_init(|| std::env::var("SOR_SHADOW_SOFT").ok().and_then(|v| v.trim().parse().ok()));
    env.unwrap_or_else(|| SHADOW_SOFT.load(std::sync::atomic::Ordering::Relaxed)).min(63)
}

/// Set by the renderer each frame it ray traces (or path traces) the 3D:
/// the characters' shadows then come from the traced lights, and the
/// planar shadow items are not drawn (one shadow per character, as in
/// other PC games). `SOR_PLANAR_WITH_RT=1` keeps both (old behaviour).
pub static RT_SHADOWS_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether planar shadow items are left out this frame (see
/// [`RT_SHADOWS_ACTIVE`]).
pub fn planar_shadows_off() -> bool {
    use std::sync::OnceLock;
    static KEEP: OnceLock<bool> = OnceLock::new();
    let keep = *KEEP.get_or_init(|| std::env::var_os("SOR_PLANAR_WITH_RT").is_some_and(|v| v != "0"));
    !keep && RT_SHADOWS_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

/// `shadow.wgsl`'s `Params.scale.w` bits: 1 = sharp edges
/// ([`shadow_quality`]), 2 = merge with baked shade ([`shadow_merge`]),
/// 4..252 = soft edge radius ([`shadow_soft`]); see also
/// [`shadow_edge_mode_for`].
pub fn shadow_edge_mode() -> f32 {
    let sharp = (shadow_quality() >= 1) as u32;
    let merge = shadow_merge() as u32;
    (sharp | merge << 1 | (shadow_soft() as u32) << 2) as f32
}

/// [`shadow_edge_mode`] with the groups (bits 8-11) whose casters fall on
/// everything: with soft edges their shadow spreads past its hard shape
/// (their receivers mask is that shape only).
pub fn shadow_edge_mode_for(s: &PlanarShadows) -> f32 {
    let mut ev = 0u32;
    for c in &s.casters {
        if c.everywhere {
            ev |= 1 << (c.group & 3);
        }
    }
    shadow_edge_mode() + (ev << 8) as f32
}

/// Stage `Params.flags.x` bit 3: put the vertex light into receiver tags.
pub fn stage_light_tag_bit() -> u32 {
    (shadow_merge() as u32) << 3
}

/// The planar shadows of one frame (`classSHADOW::shadowplanner_draw`).
///
/// The PS2 draws the casters into one bit per group of a scratch buffer's
/// green channel, marks the receiving ground from the frame's alpha tags,
/// moves the bits into alpha with 16-bit copies and multiplies the frame
/// by a CLUT of that alpha. Natively: a full-resolution mask, then one
/// multiply. A pixel is shadowed when some group both casts on it and
/// receives there; shadowed colour is scaled by `(128 - darkness) / 128`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanarShadows {
    pub casters: Vec<ShadowCaster>,
    /// `SHADOW_MODEL_WORK::alpha` of the last planar work (the game builds
    /// one CLUT for all).
    pub darkness: u8,
    pub target: TargetKey,
}

/// Everything a system can hand the backend. Variants for particles, water,
/// stage geometry and shadows are added by their phases (the plan lists the
/// inputs each needs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
pub enum Item {
    Model(ModelDraw),
    /// A whole model instance (characters, objects).
    Models(ModelSet),
    /// Level geometry of one `classSCR::entry` call.
    Stage(StageSet),
    Sprites(SpriteBatch),
    Movie(MovieFrame),
    Post(PostDraw),
    /// One water surface path (`crate::water`).
    Water(crate::water::WaterSet),
    /// A 2D primitive list (`System::Hud`).
    Ui(UiList),
    /// Particles, blood decals, water (`crate::fx`).
    Fx(crate::fx::FxSet),
    /// Planar shadows (`System::Shadows`).
    Shadows(PlanarShadows),
    /// Frame clear / display copy (`FrameOp`).
    Frame(FrameOp),
    /// The gameplay HUD the PC way (`HudList`).
    Hud(HudList),
}

impl Item {
    pub fn layer(&self) -> Layer {
        match self {
            Item::Sprites(d) => d.layer,
            Item::Movie(_) | Item::Ui(_) | Item::Hud(_) | Item::Frame(_) => Layer::Ui,
            Item::Model(_) | Item::Models(_) | Item::Stage(_) | Item::Post(_) | Item::Fx(_) | Item::Shadows(_) | Item::Water(_) => Layer::Scene,
        }
    }

    pub fn target(&self) -> TargetKey {
        match self {
            Item::Model(d) => d.target,
            Item::Models(m) => m.draws.first().map_or(
                TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
                |d| d.target,
            ),
            Item::Stage(m) => m.draws.first().map_or(
                TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
                |d| d.target,
            ),
            Item::Sprites(d) => d.target,
            Item::Movie(d) => d.target,
            Item::Post(d) => d.target,
            Item::Fx(d) => d.target,
            Item::Shadows(d) => d.target,
            Item::Water(d) => d.target,
            // The list sets its own target (from the state at its mark).
            Item::Ui(_) | Item::Hud(_) | Item::Frame(_) => TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        }
    }
}

/// Meshlet culling of level geometry (display.ini `meshlets`, F1 >
/// Display > "Meshlets"): level meshes are cut into clusters of
/// [`MESHLET_TRIS`] triangles, and a compute pass drops the clusters
/// wholly off the picture before drawing (one indirect draw per cluster,
/// in order, so the picture is the same). Vulkan with `multiDrawIndirect`
/// only; elsewhere, or off, levels draw as before.
pub static MESHLETS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Triangles per meshlet cluster.
pub const MESHLET_TRIS: u32 = 64;

/// [`MESHLETS`], or `SOR_MESHLETS` (0/1) when set (tests).
pub fn meshlets() -> bool {
    use std::sync::OnceLock;
    static ENV: OnceLock<Option<bool>> = OnceLock::new();
    let env = *ENV.get_or_init(|| std::env::var("SOR_MESHLETS").ok().map(|v| v.trim() != "0"));
    env.unwrap_or_else(|| MESHLETS.load(std::sync::atomic::Ordering::Relaxed))
}

#[cfg(test)]
mod hud_place_tests {
    use super::*;

    /// The action menu's panel and arrow (`select_cursor_disp`) are placed
    /// with its words, not over the 3D: tagged as a world marker, the words
    /// went to the screen's edges while the panel stayed in the middle.
    #[test]
    fn action_menu_panel_moves_with_its_words() {
        assert_eq!(hud_elem(0x201be0), HudPlace::Auto);
        assert_eq!(hud_elem(0x215120), HudPlace::Auto);
        assert_eq!(hud_elem(0x1fdab0), HudPlace::World);
    }
}
