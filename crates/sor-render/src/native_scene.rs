//! Native scene items (`sor-native`): characters, objects and level
//! geometry, drawn by `sor_native::backend` on this renderer's device
//! into the same targets the GS path draws into, at the place in the frame
//! where the packets they replace were (`Command::Native`).
//!
//! What an item does not carry comes from the GS context at its mark
//! ([`NativeCtx`]): the target and depth buffer, `XYOFFSET`, `ZBUF.ZMSK`,
//! `CLAMP`, and the textures, which the GS model captured from the
//! replaced packets as it fed them with drawing off, so an item samples
//! exactly what the GS path would have.
//!
//! With a native backend on the device (`SOR_VK=1` / `SOR_DX12=1`), the
//! items are drawn through it instead of wgpu (`sor_native_rhi`), into the
//! same targets, at the same place in the frame: see [`Rhi`]. Off with
//! `SOR_NATIVE_RHI=0`.

use sor_fast::HashMap;

use sor_gs::draw::NativeCtx;
use sor_gs::LocalMemory;
use sor_native::backend::{Backend, TargetViews};
use sor_native::items::{Blend, Camera, Item, Mat4, Material, MeshKey, ModelMesh, ModelSet, PlanarShadows, StageMesh, StageSet, TexRef};

use crate::{Batch, Renderer};

/// The native backend scene items are drawn through, when there is one.
pub(crate) enum Rhi {
    Vk(sor_native_rhi::vk::VkNative),
    #[cfg(windows)]
    Dx12(sor_native_rhi::dx12::Dx12Native),
}

impl Rhi {
    pub(crate) fn prep(&mut self) -> &mut sor_native_rhi::Prep {
        match self {
            Rhi::Vk(r) => &mut r.prep,
            #[cfg(windows)]
            Rhi::Dx12(r) => &mut r.prep,
        }
    }

    fn upload_mesh(&mut self, k: MeshKey, m: &ModelMesh) {
        match self {
            Rhi::Vk(r) => r.upload_mesh(k, m),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_mesh(k, m),
        }
    }

    fn upload_made_mesh(&mut self, k: MeshKey, m: &sor_native_rhi::MadeMesh) {
        match self {
            Rhi::Vk(r) => r.upload_made_mesh(k, m),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_made_mesh(k, m),
        }
    }

    fn mesh_count(&self) -> usize {
        match self {
            Rhi::Vk(r) => r.mesh_count(),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.mesh_count(),
        }
    }

    fn forget_meshes(&mut self, keys: &[MeshKey]) {
        match self {
            Rhi::Vk(r) => r.forget_meshes(keys),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.forget_meshes(keys),
        }
    }

    fn upload_stage_mesh(&mut self, k: MeshKey, m: &StageMesh) {
        match self {
            Rhi::Vk(r) => r.upload_stage_mesh(k, m),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_stage_mesh(k, m),
        }
    }

    pub(crate) fn has_texture(&self, k: u64) -> bool {
        match self {
            Rhi::Vk(r) => r.has_texture(k),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.has_texture(k),
        }
    }

    fn upload_texture(&mut self, k: u64, w: u32, h: u32, rgba: &[u8]) {
        match self {
            Rhi::Vk(r) => r.upload_texture(k, w, h, rgba),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_texture(k, w, h, rgba),
        }
    }

    fn upload_pack_texture(&mut self, k: u64, w: u32, h: u32, rgba: &[u8]) {
        match self {
            Rhi::Vk(r) => r.upload_pack_texture(k, w, h, rgba),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_pack_texture(k, w, h, rgba),
        }
    }

    /// Material maps (`sor_native_rhi::material_layers`) under a texture
    /// key, for material shading (`SOR_MATERIALS`).
    fn has_material(&self, k: u64) -> bool {
        match self {
            Rhi::Vk(r) => r.has_material(k),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.has_material(k),
        }
    }

    fn upload_material(&mut self, k: u64, w: u32, h: u32, normal: &[u8], rmas: &[u8]) {
        match self {
            Rhi::Vk(r) => r.upload_material(k, w, h, normal, rmas),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_material(k, w, h, normal, rmas),
        }
    }

    pub(crate) fn upload_texture_levels(&mut self, k: u64, levels: &[(u32, u32, Vec<u8>)]) {
        match self {
            Rhi::Vk(r) => r.upload_texture_levels(k, levels),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_texture_levels(k, levels),
        }
    }

    /// Prepared on a worker (`crate::tex_prep`). False: made for another
    /// mip setting (nothing done).
    fn upload_pack_texture_prepared(&mut self, k: u64, p: &sor_native_rhi::PreparedRgba) -> bool {
        match self {
            Rhi::Vk(r) => r.upload_pack_texture_prepared(k, p),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_pack_texture_prepared(k, p),
        }
    }

    fn upload_material_prepared(&mut self, k: u64, normal: &sor_native_rhi::PreparedRgba, rmas: &sor_native_rhi::PreparedRgba) {
        match self {
            Rhi::Vk(r) => r.upload_material_prepared(k, normal, rmas),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.upload_material_prepared(k, normal, rmas),
        }
    }

    /// Whether pack textures get mip levels (smooth textures).
    fn smooth_textures(&mut self) -> bool {
        self.prep().smooth_textures
    }

    fn drop_texture(&mut self, k: u64) {
        match self {
            Rhi::Vk(r) => r.drop_texture(k),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.drop_texture(k),
        }
    }

    fn end_frame(&mut self) {
        match self {
            Rhi::Vk(r) => r.end_frame(),
            #[cfg(windows)]
            Rhi::Dx12(r) => r.end_frame(),
        }
    }

    /// After each `queue.submit` of the renderer's work.
    pub(crate) fn submitted(&mut self, index: &gpu::SubmissionIndex) {
        match self {
            Rhi::Vk(r) => r.submitted(index),
            #[cfg(windows)]
            Rhi::Dx12(_) => {}
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match self {
            Rhi::Vk(_) => "Vulkan (rhi-vk)",
            #[cfg(windows)]
            Rhi::Dx12(_) => "D3D12 (rhi-dx12)",
        }
    }
}

/// Whether scene items go through a native backend when one is on the
/// device (`SOR_NATIVE_RHI=0` keeps them on wgpu, for comparisons).
pub(crate) fn rhi_wanted() -> bool {
    sor_fast::env::var("SOR_NATIVE_RHI").map_or(true, |v| v != "0")
}

#[path = "native_fx.rs"]
mod fx;
#[path = "native_efx.rs"]
pub(crate) mod efx;
#[path = "native_smoke.rs"]
pub(crate) mod smoke;
#[path = "native_water.rs"]
mod water;
#[path = "native_candles.rs"]
pub(crate) mod candles;
#[path = "native_foliage.rs"]
pub(crate) mod foliage;
#[path = "native_relief.rs"]
pub(crate) mod relief;
#[path = "native_seams.rs"]
pub(crate) mod seams;

/// The native host's state inside the renderer.
#[derive(Default)]
pub(crate) struct NativeScene {
    pub(crate) backend: Option<Backend>,
    /// Scene items' native backend (Vulkan or D3D12), when on.
    pub(crate) rhi: crate::beside::Lent<Rhi>,
    /// Command buffers recorded so far for the next `queue.submit`, in
    /// order (wgpu's, then a native hand-over, and so on).
    pub(crate) queued: crate::beside::Queued<Rhi>,
    /// Ray tracing was recorded and is not submitted yet (`gpu_start`).
    pub(crate) start_due: bool,
    /// Set once the GS path cannot go to the backend (`native_gs`).
    pub(crate) gs_rhi_off: bool,
    /// GS flushes drawn on the backend (each one's batch id).
    pub(crate) gs_flushes: u64,
    /// Native items waiting to be drawn through `rhi` in one hand-over:
    /// consecutive model/level items on the same target with no wgpu work
    /// between them (see `rhi_flush`).
    pub(crate) waiting: Option<Pending>,
    /// Meshes received before the backend existed.
    pending: Vec<(MeshKey, std::sync::Arc<ModelMesh>)>,
    /// The game's own mesh of each key the last [`Renderer::hd_swap`] put
    /// another mesh in place of (footprints and dust read the game's).
    hd_given: std::collections::HashMap<MeshKey, std::sync::Arc<ModelMesh>>,
    pending_stage: Vec<(MeshKey, StageMesh)>,
    /// Native textures held by the backend, by content id, with the frame
    /// they were last drawn in.
    pub(crate) textures: HashMap<u64, u64>,
    /// Model draws dropped because their texture was not among the
    /// replaced packets' (should stay 0).
    pub missing_textures: u64,
    stats_next: u64,
    /// Ray tracing (`native_rt`), when the device can.
    pub(crate) rt: Option<Box<crate::native_rt::GameRt>>,
    pub(crate) rt_frame: crate::native_rt::RtFrame,
    /// Ray tracing style: false faithful (the game's look kept), true full.
    pub(crate) rt_full: bool,
    /// Parallax variants of level textures (`sor_native::parallax`), by
    /// the original's content id: the variant's id, size and texels, or
    /// None when the texture can't have one (not opaque).
    parallax: HashMap<u64, Option<std::sync::Arc<ParallaxTex>>>,
    /// The area on screen (`crate::mem_trim`), and the one each variant was
    /// last drawn in.
    pub(crate) mem_area: u64,
    parallax_area: HashMap<u64, u64>,
    /// Material shading settings (`SOR_MATERIALS`), read on first use.
    materials: Option<sor_native_rhi::Materials>,
    /// Detailed models (`sor_native::hdmesh`) drawn in place of the game's
    /// meshes (F1 > Display > Detailed models).
    hd_on: bool,
    /// Eye and teeth gloss, skin sweat (`set_skin_detail`).
    skin: (bool, f32),
    /// Blood on skin, 0..1 (`set_skin_blood`).
    blood: f32,
    /// Realistic blood on the ground (`set_blood_decals`).
    blood_decals: bool,
    /// Strand hair shading (`set_strand_hair`).
    pub(crate) hair: bool,
    /// Meshes a mod has a detailed version or a look of, so the switches
    /// can swap them back and forth.
    hd: HashMap<MeshKey, HdEntry>,
    /// Character looks turned on (bits, `set_looks`).
    looks: u32,
    /// Textures a native frame sent itself (`NativeFrame::textures`: the
    /// detailed crowd's), by id: uploaded when a draw uses them.
    pub(crate) held: HashMap<u64, std::sync::Arc<sor_native::crowd::Texture>>,
    /// Foliage wind and grass (`foliage`).
    foliage: foliage::Foliage,
    /// Wall candles with a real shape (`native_candles.rs`).
    pub(crate) candles: candles::Candles,
    /// Real 3D walls and ground (`relief`).
    pub(crate) relief: relief::ReliefMeshes,
    /// Natural ground without hard joins (`texture_edges`).
    pub(crate) seams: seams::Seams,
    /// The texture table of the native frame being drawn
    /// (`sor_native::textab`: the game's textures loaded once from its
    /// files); `None` with it off.
    pub(crate) tex_table: Option<std::sync::Arc<sor_native::textab::Table>>,
    /// Table textures in the GS path's type, for code that takes one
    /// (texture packs), by content id. Dropped when it grows large.
    table_tex: HashMap<u64, std::sync::Arc<sor_gs::tex::Texture>>,
    /// Render-thread time for pack results and detailed meshes per frame
    /// (`crate::hd_load`).
    pub(crate) loads: crate::hd_load::LoadBudget,
    /// Detailed and look meshes read on worker threads (`hd_swap`).
    hd_loader: crate::hd_load::HdLoader,
    /// Detailed/look meshes already decoded, by (game mesh hash, looks):
    /// a mesh sent again swaps at once.
    hd_ready: HashMap<(u64, u32), HdReady>,
    /// Of the meshes about to go to `upload_meshes`: the detailed ones a
    /// worker made ready (`hd_load::HdMade`).
    hd_made: HashMap<MeshKey, std::sync::Arc<crate::hd_load::HdMade>>,
    /// Pack textures' CPU work on worker threads (`crate::tex_prep`).
    pub(crate) tex_prep: crate::tex_prep::TexPrep,
    /// The area's textures, made ready before they are drawn.
    tex_ahead: crate::tex_ahead::TexAhead,
}

/// A game texture a native draw uses: from the texture table (loaded once
/// from the game's files) when the frame's table has it, else as the GS
/// path decoded it. Same texels and id either way.
pub(crate) enum GameTex<'a> {
    Gs(&'a sor_gs::tex::Texture),
    Table(std::sync::Arc<sor_gs::tex::Texture>),
}

impl std::ops::Deref for GameTex<'_> {
    type Target = sor_gs::tex::Texture;
    fn deref(&self) -> &sor_gs::tex::Texture {
        match self {
            GameTex::Gs(t) => t,
            GameTex::Table(t) => t,
        }
    }
}

/// A level texture with its height in alpha (`sor_native::parallax`).
pub(crate) struct ParallaxTex {
    id: u64,
    w: u32,
    h: u32,
    texels: Vec<u32>,
    /// From a texture pack's `_height` map (else derived from the colour).
    from_pack: bool,
}

impl ParallaxTex {
    pub(crate) fn w(&self) -> u32 {
        self.w
    }
    pub(crate) fn h(&self) -> u32 {
        self.h
    }
    pub(crate) fn texels(&self) -> &[u32] {
        &self.texels
    }
    pub(crate) fn from_pack(&self) -> bool {
        self.from_pack
    }
}

/// A game texture's parallax variant: colour + height (from the pack's
/// `_height` map when `rep` has one, else derived from the colour). None:
/// the texture is not opaque (no variant). Any thread (`crate::tex_prep`).
pub(crate) fn make_parallax(t: &sor_gs::tex::Texture, rep: Option<&sor_gs::tex::Replacement>) -> Option<ParallaxTex> {
    use sor_native::parallax as px;
    if !px::opaque(&t.texels) {
        return None;
    }
    let pack = rep.and_then(|r| {
        let hm = r.maps.iter().find(|mm| mm.kind == "height")?;
        let opaque_colour: Vec<u32> = r.texels.iter().map(|&c| (c & 0x00ff_ffff) | 0x8000_0000).collect();
        let h = px::soften(r.width, r.height, &px::pack_height(hm.width, hm.height, &hm.rgba(), r.width, r.height));
        Some(ParallaxTex { id: px::variant_id(r.id), w: r.width, h: r.height, texels: px::pack(&opaque_colour, &h), from_pack: true })
    });
    Some(pack.unwrap_or_else(|| {
        let h = px::soften(t.width, t.height, &px::derive_height(t.width, t.height, &t.texels));
        ParallaxTex { id: px::variant_id(t.id), w: t.width, h: t.height, texels: px::pack(&t.texels, &h), from_pack: false }
    }))
}

/// Frames a native texture may go undrawn before it is dropped: a minute.
/// Characters walk out of view and back, and a texture that comes back has
/// its pack picture, material maps and ray tracing copy uploaded again in
/// the frame that draws it (the cell: four of them at once, a 24 ms picture).
const TEXTURE_FRAMES: u64 = 3600;

/// With more textures than this held (the largest areas draw about 135),
/// ones undrawn for [`TEXTURE_FRAMES_FULL`] frames go too: a few area
/// changes in a minute don't pile up.
const TEXTURES_HELD: usize = 256;
const TEXTURE_FRAMES_FULL: u64 = 120;

/// The textures to drop at `frame`, from the frame each was last drawn in.
fn idle_textures(textures: &sor_fast::HashMap<u64, u64>, frame: u64) -> Vec<u64> {
    let keep = if textures.len() > TEXTURES_HELD { TEXTURE_FRAMES_FULL } else { TEXTURE_FRAMES };
    textures.iter().filter(|(_, &f)| f + keep < frame).map(|(&k, _)| k).collect()
}

impl Renderer {
    /// The view change `scene_prep` applies to every native camera
    /// (`widen`): x and y scales for the aspect and the FOV setting.
    pub(crate) fn view_scale(&self) -> (f32, f32) {
        let st = self.settings;
        let squeeze = if st.widescreen {
            let a = st.aspect;
            if a.is_finite() && a > 0.0 { ((4.0 / 3.0) / a).clamp(0.375, 1.0) } else { 0.75 }
        } else {
            1.0
        };
        let fov = st.fov.max(0.1);
        (squeeze / fov, 1.0 / fov)
    }
}

/// The view changes the GS path's VU1 stage makes to the game's matrices
/// (`sor_vu1::vif::widen`): the widescreen squeeze about the screen centre
/// and the field of view, so native 3D lands exactly where the GS path's
/// does.
pub(crate) fn widen(wc: &mut Mat4, ws: &mut Mat4, kx: f32, ky: f32) {
    const C: f32 = 2048.0;
    for c in 0..4 {
        wc[c][0] *= kx;
        wc[c][1] *= ky;
        ws[c][0] = ws[c][0] * kx + ws[c][3] * ((1.0 - kx) * C);
        if ky != 1.0 {
            ws[c][1] = ws[c][1] * ky + ws[c][3] * ((1.0 - ky) * C);
        }
    }
}

impl Renderer {
    /// Meshes a native frame sends with it (each once).
    pub(crate) fn native_uploads(&mut self, uploads: &mut Vec<(MeshKey, ModelMesh)>) {
        self.hd_swap(uploads);
        // One copy of each mesh for everyone who keeps it.
        let mut sent = self.upload_meshes(uploads);
        for (k, m) in &mut sent {
            if let Some(game) = self.scene.hd_given.remove(k) {
                *m = game;
            }
        }
        self.scene.hd_given.clear();
        self.ground_meshes(sent);
    }

    /// Hands meshes to every native path (the native backend, ray tracing,
    /// the fallback backend); a mesh under a key already sent replaces it.
    /// Gives the meshes back to share, `uploads` left empty.
    pub(crate) fn upload_meshes(&mut self, uploads: &mut Vec<(MeshKey, ModelMesh)>) -> Vec<(MeshKey, std::sync::Arc<ModelMesh>)> {
        // With a native backend, wgpu keeps a copy too: items it cannot
        // draw yet fall back to wgpu (`sor_native_rhi::supports`).
        if let Some(r) = self.scene.rhi.as_mut() {
            for (k, m) in uploads.iter() {
                match self.scene.hd_made.get(k) {
                    Some(made) => r.upload_made_mesh(*k, &made.rhi),
                    None => r.upload_mesh(*k, m),
                }
            }
        }
        if let Some(rt) = self.scene.rt.as_mut() {
            for (k, m) in uploads.iter() {
                let made = self.scene.hd_made.get(k).and_then(|d| d.rt.clone()).or_else(|| {
                    // A detailed mesh no worker made ready (read here, or
                    // switched on again): its corners are shared too.
                    let e = self.scene.hd.get(k)?;
                    let detailed = e.look.is_some() || (e.hd.is_some() && self.scene.hd_on);
                    (detailed && sor_native::weld::on()).then(|| sor_native::rt::game::prepare_model_mesh(m))
                });
                if !made.is_some_and(|p| rt.add_prepared_model(*k, p)) {
                    rt.add_model_mesh(*k, m);
                }
            }
        }
        self.scene.hd_made.clear();
        let sent: Vec<_> = uploads.drain(..).map(|(k, m)| (k, std::sync::Arc::new(m))).collect();
        match self.scene.backend.as_mut() {
            Some(be) => {
                for (k, m) in &sent {
                    be.upload_mesh(*k, m);
                }
            }
            None => self.scene.pending.extend(sent.iter().cloned()),
        }
        sent
    }

    /// Frees meshes a native frame no longer draws (`NativeFrame::forget`)
    /// on every path that holds them. `SOR_MESH_FORGET=0` keeps them.
    pub(crate) fn native_forget(&mut self, keys: &[MeshKey]) {
        if keys.is_empty() || !sor_native::frame::mesh_forget() {
            return;
        }
        if let Some(r) = self.scene.rhi.as_mut() {
            r.forget_meshes(keys);
        }
        if let Some(rt) = self.scene.rt.as_mut() {
            rt.forget_meshes(keys);
        }
        if let Some(be) = self.scene.backend.as_mut() {
            be.forget_meshes(keys);
        }
        self.ground_forget(keys);
        self.candles_forget(keys);
        self.scene.pending.retain(|(k, _)| !keys.contains(k));
        self.scene.pending_stage.retain(|(k, _)| !keys.contains(k));
        // A detailed mesh still being read for a forgotten key is dropped.
        for k in keys {
            self.scene.hd_loader.forget(k);
            self.scene.relief.forget(k);
            self.scene.seams.forget(k);
        }
        static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *TRACE.get_or_init(|| std::env::var_os("SOR_MESH_FORGET_TRACE").is_some()) {
            let held = self.scene.rhi.as_ref().map_or(0, |r| r.mesh_count());
            eprintln!("mesh forget: {} keys, {held} meshes held after", keys.len());
        }
    }

    /// Level meshes a native frame sends with it (each once).
    pub(crate) fn native_stage_uploads(&mut self, uploads: &mut Vec<(MeshKey, StageMesh)>) {
        let keys: Vec<MeshKey> = uploads.iter().map(|u| u.0).collect();
        self.candles_forget(&keys);
        for (k, m) in uploads.iter() {
            self.scene.foliage.note(*k, m);
            self.scene.relief.forget(k);
            self.scene.seams.forget(k);
        }
        if let Some(r) = self.scene.rhi.as_mut() {
            for (k, m) in uploads.iter() {
                r.upload_stage_mesh(*k, m);
            }
        }
        if let Some(rt) = self.scene.rt.as_mut() {
            for (k, m) in uploads.iter() {
                rt.add_stage_mesh(*k, m);
            }
        }
        match self.scene.backend.as_mut() {
            Some(be) => {
                for (k, m) in uploads.drain(..) {
                    be.upload_stage_mesh(k, &m);
                }
            }
            None => self.scene.pending_stage.append(uploads),
        }
    }

    fn scene_backend(&mut self) -> &mut Backend {
        if self.scene.backend.is_none() {
            let mut be = Backend::new(self.device.clone(), self.queue.clone());
            for (k, m) in self.scene.pending.drain(..) {
                be.upload_mesh(k, &m);
            }
            for (k, m) in self.scene.pending_stage.drain(..) {
                be.upload_stage_mesh(k, &m);
            }
            self.scene.backend = Some(be);
        }
        let smooth = self.settings.smooth_textures;
        let scale = self.settings.scale;
        if let Some(r) = self.scene.rhi.as_mut() {
            let p = r.prep();
            p.smooth_textures = smooth;
            p.set_pixel_shift(scale);
        }
        let be = self.scene.backend.as_mut().expect("just made");
        be.set_smooth_textures(smooth);
        be.set_pixel_shift(scale);
        be
    }

    /// Before a load warm-up's hidden replay: takes the textures and
    /// detailed meshes the helper threads finished since the last one. Only
    /// the end of a game frame took them, and a warm-up holds the game: the
    /// pack textures' last step (parallax, material and ray tracing maps)
    /// then ran in the first second of play, a few milliseconds a frame.
    pub fn warm_replay_begin(&mut self) {
        self.hd_take_finished();
        self.scene.tex_prep.pump(self.frame);
    }

    /// After it: tells the warm-up whether the helpers still work on
    /// something the replay asked for (or that waits to be drawn).
    pub fn warm_replay_end(&mut self) {
        let busy = self.scene.tex_prep.busy() > 0 || self.scene.hd_loader.busy() > 0;
        sor_native::warm::set_pending(sor_native::warm::PREPARING, busy);
    }

    /// End of a frame: textures not drawn for a while are dropped, history
    /// moves on.
    pub(crate) fn native_end_frame(&mut self) {
        let frame = self.frame;
        let _steps = crate::prof::Steps;
        crate::prof::step("end: detailed models");
        // Detailed meshes read meanwhile (also while no native frame comes).
        self.hd_take_finished();
        crate::prof::step("end: texture prep, relief, seams");
        self.scene.tex_prep.pump(frame);
        self.scene.textures_ahead();
        self.mem_trim();
        self.scene.relief_end_frame(frame);
        self.scene.seams_end_frame();
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
            if let Some(line) = self.scene.loads.stats_line() {
                eprintln!("{line}, texture prep waiting {}", self.scene.tex_prep.busy());
            }
        }
        if frame % 300 == 0 && self.ui_native.lists > 0 && sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
            let u = self.ui_native;
            eprintln!("native 2D: {} lists, {} draws, {} missing textures", u.lists, u.draws, u.missing);
        }
        if let Some(r) = self.scene.rhi.as_mut() {
            r.prep().stats.frames += 1;
            // Blood on skin: how hurt each character is, from the newest
            // frame (changes slowly; one frame late is fine).
            let blood = &mut r.prep().blood;
            blood.clear();
            if let Some(f) = self.native.values().next_back() {
                blood.extend(f.blood.iter().copied());
            }
            // Realistic blood: on or off, the game time (splats dry) and
            // the level's sun or moon (the strongest of its infinite
            // lights) for the wet highlight.
            let realistic = blood_look_env().unwrap_or(self.scene.blood_decals);
            let newest = self.native.values().next_back().map(|f| {
                let sun = f.lights.infinite.iter().filter(|l| l.color.iter().any(|&c| c > 1e-3)).max_by(|a, b| {
                    let lum = |c: [f32; 3]| c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
                    lum(a.color).total_cmp(&lum(b.color))
                });
                (f.frame, sun.map(|l| l.to_light))
            });
            let bd = &mut r.prep().blood_decals;
            bd.realistic = realistic;
            if let Some((frame, sun)) = newest {
                bd.set_time(frame as f32 / 60.0);
                if sun.is_some() {
                    bd.light = sun;
                }
            }
            // Waits for the graphics card when it is this many frames behind.
            crate::prof::step("end: renderer (may wait for the card)");
            r.end_frame();
            crate::prof::step("end: idle textures");
            let old = idle_textures(&self.scene.textures, frame);
            if let Some(be) = self.scene.backend.as_mut() {
                be.end_frame();
            }
            for k in old {
                r.drop_texture(k);
                if let Some(be) = self.scene.backend.as_mut() {
                    be.drop_texture(k);
                }
                self.scene.textures.remove(&k);
            }
            if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() && st_due(&mut self.scene.stats_next, frame) {
                let name = r.name();
                let st = std::mem::take(&mut r.prep().stats);
                let n = st.frames.max(1);
                eprintln!(
                    "native scene on {name}: per frame over {} frames: {} items, {} triangles ({} indexed, {} corner runs for the others), {} hand-overs, GS {} draws in {} passes, {} screen passes, {} textures, {} missing textures, skipped (total) {:?}",
                    st.frames,
                    st.items / n,
                    st.triangles / n,
                    st.indexed / n,
                    st.corners / n,
                    st.segments / n,
                    st.gs_draws / n,
                    st.gs_passes / n,
                    st.fs_passes / n,
                    self.scene.textures.len(),
                    self.scene.missing_textures,
                    st.skipped
                );
            }
            return;
        }
        let Some(be) = self.scene.backend.as_mut() else { return };
        be.end_frame();
        let old = idle_textures(&self.scene.textures, frame);
        for k in old {
            be.drop_texture(k);
            self.scene.textures.remove(&k);
        }
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() && frame >= self.scene.stats_next {
            self.scene.stats_next = frame + 300;
            eprintln!(
                "native scene: {} items, {} triangles, {} textures, {} missing textures, skipped {:?}",
                be.stats.items,
                be.stats.triangles,
                self.scene.textures.len(),
                self.scene.missing_textures,
                be.stats.skipped
            );
        }
    }

    /// The target, depth buffer and view changes for a scene item at its
    /// mark; GS draws recorded so far are flushed first.
    pub(crate) fn scene_prep(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, ctx: &NativeCtx, mem: &LocalMemory) -> Prep {
        let (fbp, fbw, fpsm) = (ctx.frame.fbp(), ctx.frame.fbw(), ctx.frame.psm());
        let st = self.settings;
        let squeeze = if st.widescreen {
            let a = st.aspect;
            if a.is_finite() && a > 0.0 { ((4.0 / 3.0) / a).clamp(0.375, 1.0) } else { 0.75 }
        } else {
            1.0
        };
        let fov = st.fov.max(0.1);
        // The PC frame: into the picture of its own (`pc_frame`).
        if let Some((key, zkey, tw, th, shift)) = self.pc_prep(enc, b, crate::tkey(fbp, fbw)) {
            self.scene_backend();
            let offset = [ctx.offset[0] + shift[0], ctx.offset[1] + shift[1]];
            // The picture's depth holds what the items write: values scaled
            // for the game's depth format. Readers of the depth (ray
            // tracing's composite, sky, photo, ground effects) scale by
            // `psm`: with the made-up Z32 the ray-traced light matched no
            // pixel and never showed.
            // SOR_PC_DEPTH_PSM=0: the old made-up Z32 (test switch).
            if sor_fast::env::var("SOR_PC_DEPTH_PSM").map_or(true, |v| v.trim() != "0") {
                if let Some(d) = self.depths.get_mut(&zkey) {
                    d.psm = ctx.zbuf.psm();
                }
            }
            return Prep { key, zkey, tw, th, zmsk: ctx.zbuf.zmsk(), zpsm: ctx.zbuf.psm(), kx: squeeze / fov, ky: 1.0 / fov, offset };
        }
        let key = self.ensure_target(enc, b, fbp, fbw, fpsm, ctx.scissor.y1() + 1, mem);
        if self.ui.layers.contains_key(&key) {
            // The buffer is being redrawn: its old HUD layer is gone (as for
            // any 3D draw on the GS path).
            self.flush(enc, b);
            self.ui.drop_layer(key);
        }
        let (tw, th) = {
            let t = &self.targets[&key];
            (t.width, t.height)
        };
        let zpsm = ctx.zbuf.psm();
        let zkey = self.ensure_depth(enc, b, ctx.zbuf.zbp(), zpsm, tw, th);
        self.flush(enc, b);
        if self.fresh_depth.contains(&zkey) {
            self.fresh_depth.retain(|&d| d != zkey);
            let view = &self.depths[&zkey].view;
            let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("native depth clear"),
                color_attachments: &[],
                depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Clear(0.0), store: gpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        let st = self.settings;
        let squeeze = if st.widescreen {
            let a = st.aspect;
            if a.is_finite() && a > 0.0 { ((4.0 / 3.0) / a).clamp(0.375, 1.0) } else { 0.75 }
        } else {
            1.0
        };
        // `Settings::fov` is what the app also hands the VU1 stage.
        let fov = st.fov.max(0.1);
        self.scene_backend();
        Prep { key, zkey, tw, th, zmsk: ctx.zbuf.zmsk(), zpsm, kx: squeeze / fov, ky: 1.0 / fov, offset: ctx.offset }
    }

    fn scene_encode(&mut self, enc: &mut gpu::CommandEncoder, p: &Prep, item: Item) {
        // Anti-aliasing / motion blur: models and levels write motion
        // vectors (`taa`), on the native backend too unless
        // SOR_RHI_MOTION=0 (then through the fallback backend).
        let mv_item = matches!(item, Item::Models(_) | Item::Model(_) | Item::Stage(_));
        if self.scene.rhi.is_some() && sor_native_rhi::supports(&item) && !(mv_item && self.taa_wgpu() && !rhi_motion()) {
            self.rhi_encode(enc, p, item);
            return;
        }
        self.rhi_flush(enc);
        let motion = if mv_item { self.taa_motion(enc, p.key, p.zkey).cloned() } else { None };
        let views = TargetViews {
            color: &self.targets[&p.key].view,
            depth: Some(&self.depths[&p.zkey].view),
            gs_size: [p.tw as f32, p.th as f32],
            zpsm: p.zpsm,
            motion: motion.as_ref(),
        };
        let be = self.scene.backend.as_mut().expect("made in scene_prep");
        be.encode(enc, &views, &[&item]);
        self.work[0] += 1;
    }

    /// Draws an item through the native backend, at this point of the
    /// frame. wgpu's use of the target ends with an empty pass (which puts
    /// colour and depth in the attachment layouts/states the backend
    /// records with), its encoder so far is closed, and the backend's
    /// commands follow it.
    fn rhi_encode(&mut self, enc: &mut gpu::CommandEncoder, p: &Prep, item: Item) {
        if self.scene.waiting.as_ref().is_some_and(|q| q.key != p.key || q.zkey != p.zkey) {
            self.rhi_flush(enc);
        }
        // Motion vectors: made or cleared (first use in a frame) before the
        // waiting items, which never write them.
        let mv_item = matches!(item, Item::Models(_) | Item::Model(_) | Item::Stage(_));
        let motion = if mv_item && self.taa_wgpu() {
            self.taa_motion(enc, p.key, p.zkey);
            self.taa_motion_texture(p.key)
        } else {
            None
        };
        if let (Some(m), Some(q)) = (motion.as_ref(), self.scene.waiting.as_mut()) {
            if q.motion.as_ref().is_some_and(|o| o.0 != m.0) {
                self.rhi_flush(enc);
            } else if q.motion.is_none() {
                q.motion = motion.clone();
            }
        }
        let q = self.scene.waiting.get_or_insert_with(|| Pending {
            key: p.key,
            zkey: p.zkey,
            sig: None,
            gs_size: [p.tw as f32, p.th as f32],
            zpsm: p.zpsm,
            items: Vec::new(),
            motion: None,
        });
        if q.motion.is_none() {
            q.motion = motion;
        }
        q.items.push(item);
        self.work[0] += 1;
    }

    /// Draws the waiting native items (`NativeScene::waiting`), at this
    /// point of the command stream. Called before anything else records
    /// into `enc`: every command other than a native model/level item, a
    /// submit, and a model/level item on another target or after GS draws.
    pub(crate) fn rhi_flush(&mut self, enc: &mut gpu::CommandEncoder) {
        let _prof = crate::prof::time(crate::prof::Part::RhiFlush);
        let Some(q) = self.scene.waiting.take() else { return };
        if q.items.is_empty() || self.scene.rhi.is_none() {
            return;
        }
        {
            let color = &self.targets[&q.key].view;
            let depth = &self.depths[&q.zkey].view;
            let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("native hand-over"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        let done = std::mem::replace(enc, self.device.create_command_encoder(&Default::default()));
        let t = &self.targets[&q.key];
        let size = t.tex.size();
        let target = sor_native_rhi::Target { gs_size: q.gs_size, size: [size.width, size.height], zpsm: q.zpsm, has_depth: true };
        let d = &self.depths[&q.zkey];
        // With ray tracing a big scene is recorded on the helper thread
        // (`beside`), into its place in the queue; so are the ones that
        // follow while it is. Without, nothing long enough goes on
        // meanwhile and the hand-over only costs.
        self.scene.start_recording();
        let beside = crate::beside::on() && self.rt_enabled() && (self.scene.rhi.is_away() || draw_count(&q.items) >= BESIDE_DRAWS);
        #[cfg(windows)]
        let beside = beside && !(sor_native_rhi::dx12::own_list() && matches!(self.scene.rhi.as_ref(), Some(Rhi::Dx12(_))));
        // What the path tracer paints over, as it stands now: the helper
        // records while ray tracing already works on the next list.
        let covered = self.rt_will_cover(q.key).unwrap_or_default();
        let unseen = self.unseen_draws();
        if beside {
            // What the encoding needs of the renderer, kept as it is now.
            let (color, color_view) = (t.tex.clone(), t.view.clone());
            let (depth, depth_view) = (d._tex.clone(), d.view.clone());
            // Ray tracing sets this one while the scene is being recorded.
            let relit = sor_native::rt::relight::active();
            self.scene.queued.push(done.finish());
            self.scene.queued.hold(move |r| {
                let items: Vec<&Item> = q.items.iter().collect();
                r.prep().relit = Some(relit);
                r.prep().covered = covered;
                r.prep().unseen = unseen;
                let cb = match r {
                    Rhi::Vk(r) => r.encode(
                        &sor_native_rhi::vk::VkTarget {
                            color: &color,
                            color_view: &color_view,
                            depth: Some((&depth, &depth_view)),
                            motion: q.motion.as_ref().map(|(t, v)| (t, v)),
                            t: target,
                        },
                        &items,
                    ),
                    #[cfg(windows)]
                    Rhi::Dx12(r) => r.encode(
                        &sor_native_rhi::dx12::DxTarget { color: &color, depth: Some(&depth), motion: q.motion.as_ref().map(|m| &m.0), t: target },
                        &items,
                    ),
                };
                r.prep().relit = None;
                cb
            });
            // Ray tracing starts it (`rt_run`), so that the recorder is
            // still here for the few draws that come before.
            if self.scene.rhi.is_away() {
                self.scene.start_recording();
            }
            self.gmark(enc, "native 3d (rhi)");
            return;
        }
        let items: Vec<&Item> = q.items.iter().collect();
        let prep = self.scene.rhi.as_mut().expect("checked").prep();
        prep.covered = covered;
        prep.unseen = unseen;
        match self.scene.rhi.as_mut().expect("checked") {
            Rhi::Vk(r) => {
                self.scene.queued.push(done.finish());
                let vt = sor_native_rhi::vk::VkTarget {
                    color: &t.tex,
                    color_view: &t.view,
                    depth: Some((&d._tex, &d.view)),
                    motion: q.motion.as_ref().map(|(t, v)| (t, v)),
                    t: target,
                };
                if let Some(cb) = r.encode(&vt, &items) {
                    self.scene.queued.push(cb);
                }
            }
            #[cfg(windows)]
            Rhi::Dx12(r) => {
                let dt = sor_native_rhi::dx12::DxTarget { color: &t.tex, depth: Some(&d._tex), motion: q.motion.as_ref().map(|m| &m.0), t: target };
                if sor_native_rhi::dx12::own_list() {
                    // Old way (SOR_DX12_OWN_LIST=1): our work so far goes to
                    // the queue first, then the native list, executed by
                    // `encode` itself on the same queue.
                    let mut cbs = self.scene.queued.take();
                    cbs.push(done.finish());
                    self.queue.submit(cbs);
                    let _ = r.encode(&dt, &items);
                } else {
                    // As Vulkan: the native draws are a command buffer
                    // queued with the rest (the GPU keeps working while
                    // they are recorded).
                    self.scene.queued.push(done.finish());
                    if let Some(cb) = r.encode(&dt, &items) {
                        self.scene.queued.push(cb);
                    }
                }
            }
        }
        self.gmark(enc, "native 3d (rhi)");
    }

    /// Before a model/level item's own preparation: the waiting items are
    /// drawn first unless this item can join them (same GS buffers, no GS
    /// draws batched since, so its preparation records nothing).
    pub(crate) fn rhi_flush_unless_joins(&mut self, enc: &mut gpu::CommandEncoder, b: &Batch, ctx: &NativeCtx) {
        let sig = (
            ctx.frame.fbp() as u32,
            ctx.frame.fbw() as u32,
            ctx.frame.psm() as u32,
            ctx.scissor.y1() as u32,
            ctx.zbuf.zbp() as u32,
            ctx.zbuf.psm() as u32,
        );
        let joins = self.scene.waiting.as_ref().is_some_and(|q| q.sig.is_none_or(|s| s == sig)) && b.draws.is_empty();
        if !joins {
            self.rhi_flush(enc);
        }
        if let Some(q) = self.scene.waiting.as_mut() {
            q.sig = Some(sig);
        }
    }

    /// Draws a model instance in place of its packets.
    pub(crate) fn draw_models(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        set: &ModelSet,
        ctx: &NativeCtx,
        mem: &LocalMemory,
    ) {
        let rhi = self.scene.rhi.is_some() && !(self.taa_wgpu() && !rhi_motion());
        if rhi {
            crate::prof::step("models: flush before");
            self.rhi_flush_unless_joins(enc, b, ctx);
        }
        crate::prof::step("models: target");
        let p = self.scene_prep(enc, b, ctx, mem);
        let frame = self.frame;
        let mut out = ModelSet { instance: set.instance, draws: Vec::with_capacity(set.draws.len()) };
        // Out of the picture, for the ray tracer only.
        let mut unseen: Vec<sor_native::items::ModelDraw> = Vec::new();
        let wgpu_too = !rhi || !set.draws.iter().all(sor_native_rhi::supports_model);
        crate::prof::step("models: ask packs");
        self.prefetch_packs(set.draws.iter().map(|d| &d.material), ctx, mem);
        let prep_prof = crate::prof::time(crate::prof::Part::ModelsPrep);
        crate::prof::step("models: rest");
        for d in &set.draws {
            let mut d = d.clone();
            p.view(&mut d.camera);
            if self.near_fade.now == Some(crate::near_fade::Fade::Traced) {
                d.part.part |= sor_native::items::MODEL_UNSEEN;
            }
            let traced_only = d.part.part & sor_native::items::MODEL_UNSEEN != 0;
            if traced_only && !self.rt_enabled() {
                continue;
            }
            // The see-through share of a soft edge (`alpha_fail`) keeps the
            // depth behind it: written there, whatever lay under the empty
            // end of a hair layer was lost to ray tracing and to anything
            // drawn later.
            d.material.depth_write = !p.zmsk && !d.material.alpha_fail;
            let tex0 = match d.material.texture {
                Some(TexRef::Gs { tex0, .. }) => Some(tex0),
                _ => None,
            };
            let texa = match d.material.texture {
                Some(TexRef::Gs { texa, .. }) => Some(texa),
                _ => None,
            };
            crate::prof::step("models: game texture");
            if !self.scene.native_texture_for(&mut d.material, ctx, mem, frame, wgpu_too) {
                continue;
            }
            if let Some(tex0) = tex0 {
                crate::prof::step("models: ray tracing maps");
                self.rt_pack_maps(tex0, ctx, mem);
                // A character look's own mesh wears the look's textures.
                let look = self.scene.hd.get(&d.mesh).filter(|e| e.look.is_some()).map(|e| e.hash);
                crate::prof::step("models: pack colour");
                self.pack_colour(&mut d.material, tex0, texa, look, ctx, mem, frame, wgpu_too);
                if rhi {
                    // Under the id the draw uses (a pack's colour has its own).
                    let key = match d.material.texture {
                        Some(TexRef::Native(k)) => Some(k),
                        _ => None,
                    };
                    crate::prof::step("models: material maps");
                    self.material_maps_for(tex0, key, ctx, mem);
                }
            }
            crate::prof::step("models: rest");
            if traced_only {
                unseen.push(d);
            } else {
                out.draws.push(d);
            }
        }
        drop(prep_prof);
        if self.near_fade.now == Some(crate::near_fade::Fade::Traced) {
            self.rt_collect_models(p.key, p.zkey, &ModelSet { instance: set.instance, draws: unseen });
            return;
        }
        if !out.draws.is_empty() {
            let parts: Vec<_> = out.draws.iter().map(|d| (d.part, d.camera.ws)).collect();
            if let Some((j, cut)) = self.taa_frame_parts(&parts) {
                self.scene.backend_begin_frame(j, cut);
            }
            {
                let _prof = crate::prof::time(crate::prof::Part::ModelsRt);
                crate::prof::step("models: ray tracing");
                // Else the tracer had it already.
                if !matches!(self.near_fade.now, Some(crate::near_fade::Fade::Late(_))) {
                    self.rt_collect_models(p.key, p.zkey, &out);
                }
                if !unseen.is_empty() {
                    self.rt_collect_models(p.key, p.zkey, &ModelSet { instance: set.instance, draws: unseen });
                }
            }
            let note_prof = crate::prof::time(crate::prof::Part::ModelsNote);
            {
                let lit = out.draws.iter().find(|d| {
                    !matches!(d.program, sor_native::items::ModelProgram::Effect(_) | sor_native::items::ModelProgram::Unlit | sor_native::items::ModelProgram::LightMap | sor_native::items::ModelProgram::LightMapClipped)
                });
                let cam = out.draws.iter().find(|d| !matches!(d.program, sor_native::items::ModelProgram::Effect(_))).map(|d| d.camera);
                self.photo_note(p.key, p.zkey, cam.as_ref(), lit.map(|d| &d.lights));
                if set.instance & 0x8000_0000 == 0 {
                    self.exposure_camera(cam.as_ref());
                }
            }
            crate::prof::step("models: footprints");
            self.ground_note_models(&out);
            drop(note_prof);
            let _prof = crate::prof::time(crate::prof::Part::ModelsEncode);
            crate::prof::step("models: record");
            self.scene_encode(enc, &p, Item::Models(out));
        }
    }

    /// Texture packs: has the replacements of these materials' textures
    /// decoded together, in parallel, before the draws ask for them one by
    /// one (a new area's level and characters arrive in one frame: one
    /// after another their PNGs held the game up for seconds). The game's
    /// own new textures too (`new_textures`).
    fn prefetch_packs<'m>(&mut self, mats: impl Iterator<Item = &'m Material>, ctx: &NativeCtx, mem: &LocalMemory) {
        let spread = crate::beside::on();
        if self.texture_replacer.is_none() && !spread {
            return;
        }
        let ts: Vec<GameTex<'_>> = mats
            .filter_map(|m| match m.texture {
                Some(TexRef::Gs { tex0, texa }) => self.scene.game_texture(tex0, Some(texa), ctx, mem),
                _ => None,
            })
            .collect();
        if ts.len() < 2 {
            return;
        }
        if spread {
            self.scene.new_textures(&ts, self.frame);
        }
        let refs: Vec<&sor_gs::tex::Texture> = ts.iter().map(|t| &**t).collect();
        if let Some(r) = self.texture_replacer.as_mut() {
            r.prefetch(&refs);
        }
    }

    /// Draws a level model's parts in place of their packets.
    pub(crate) fn draw_stage(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        set: &StageSet,
        ctx: &NativeCtx,
        mem: &LocalMemory,
    ) {
        let rhi = self.scene.rhi.is_some() && !(self.taa_wgpu() && !rhi_motion());
        if rhi {
            crate::prof::step("level: flush before");
            self.rhi_flush_unless_joins(enc, b, ctx);
        }
        crate::prof::step("level: target");
        let p = self.scene_prep(enc, b, ctx, mem);
        let frame = self.frame;
        let fog = ctx.fogcol.to_le_bytes();
        let depth = sor_native::parallax::strength(self.settings.parallax);
        let mut out = StageSet { instance: set.instance, draws: Vec::with_capacity(set.draws.len()) };
        // Out of the picture, for the ray tracer only.
        let mut unseen = Vec::new();
        let mut parts: Vec<(sor_native::items::PartKey, sor_native::items::Mat4)> = Vec::new();
        let wgpu_too = !rhi;
        let foliage_on = foliage::enabled();
        let relief_on = self.relief_on();
        let seams_on = self.seams_on();
        let sky = rhi && self.modern_sky_on();
        // The game's textures of a part's groups, before a pack's.
        let mut ids: Vec<Option<u64>> = Vec::new();
        let game_id = |m: &Material| if let Some(TexRef::Native(id)) = m.texture { Some(id) } else { None };
        let mut heights: Vec<Option<Option<std::sync::Arc<sor_native::relief::Relief>>>> = Vec::new();
        crate::prof::step("level: ask packs");
        self.prefetch_packs(set.draws.iter().flat_map(|d| d.groups.iter()), ctx, mem);
        // Wall candles: groups drawn as meshes of their own (index, content
        // id, the group's texture as the game has it).
        let mut holders: Vec<(usize, u64, Option<TexRef>)> = Vec::new();
        let mut candles: Vec<sor_native::items::StageDraw> = Vec::new();
        // Land painted into a sky the modern one replaces: drawn over it.
        let mut lands: Vec<(usize, Material)> = Vec::new();
        for d in &set.draws {
            let mut d = d.clone();
            let game_camera = d.camera;
            p.view(&mut d.camera);
            if d.part.part & sor_native::items::STAGE_UNSEEN != 0 {
                if self.rt_enabled() {
                    heights.clear();
                    ids.clear();
                    for m in &mut d.groups {
                        let tex0 = if let Some(TexRef::Gs { tex0, .. }) = m.texture { Some(tex0) } else { None };
                        self.scene.native_texture_for(m, ctx, mem, frame, wgpu_too);
                        ids.push(game_id(m));
                        heights.push(match (relief_on, tex0) {
                            (true, Some(tex0)) => self.relief_height(m, tex0, ctx, mem),
                            _ => Some(None),
                        });
                    }
                    if seams_on {
                        self.scene.seams_meet(&d, &ids, frame, false);
                    }
                    let mut none = Vec::new();
                    if !relief_on || !self.scene.relief_apply(&d, &heights, [p.tw as f32, p.th as f32], frame, wgpu_too, &mut none, &mut unseen) {
                        unseen.push(d);
                    }
                }
                continue;
            }
            heights.clear();
            ids.clear();
            let in_relief = relief_on && self.scene.relief.live(&d.mesh);
            holders.clear();
            lands.clear();
            for (g, m) in d.groups.iter_mut().enumerate() {
                heights.push(Some(None));
                ids.push(None);
                m.depth_write = !p.zmsk && !m.alpha_fail;
                // FOGCOL as the GS has it at the mark (the model's
                // first-trans block comes before its parts).
                if m.fog.is_some() {
                    m.fog = Some([fog[0], fog[1], fog[2]]);
                }
                // A group whose texture the replaced packets never drew with
                // drew nothing on the GS (all its triangles rejected or
                // clipped away, e.g. behind the camera): the backend skips
                // that group, the rest of the part is still drawn.
                let tex0 = match m.texture {
                    Some(TexRef::Gs { tex0, .. }) => Some(tex0),
                    _ => None,
                };
                let texa = match m.texture {
                    Some(TexRef::Gs { texa, .. }) => Some(texa),
                    _ => None,
                };
                let game = m.texture;
                crate::prof::step("level: game texture");
                let drawn = self.scene.native_texture_for(m, ctx, mem, frame, wgpu_too);
                *ids.last_mut().expect("just pushed") = game_id(m);
                // The modern sky in place of a painted one: nothing below
                // is for skies.
                if drawn && sky {
                    let mut painted = *m;
                    if self.modern_sky_for(m, frame) {
                        if let (Some(tex0), Some(land)) = (tex0, ids[g].and_then(sor_native::sky::land)) {
                            self.pack_colour(&mut painted, tex0, texa, None, ctx, mem, frame, wgpu_too);
                            lands.extend(self.scene.sky_land(painted, land).map(|m| (g, m)));
                        }
                        continue;
                    }
                }
                if !self.settings.effects.on(crate::effects::Effect::Haze) {
                    crate::sea::fog(m, game_id(m), &mut d.camera);
                }
                // A shadow the game paints on the level, where ray tracing
                // casts the real one: left out like an unresolved group.
                if matches!(m.texture, Some(TexRef::Native(id)) if sor_native::rt::relight::painted_shadow(id)) {
                    m.texture = game;
                    continue;
                }
                // A polished floor the game draws see-through over an
                // upside-down copy of the room: solid stone where rays
                // reflect in it. Its second pass (alpha test failed) would
                // only draw it again.
                if !matches!(m.blend, Blend::Opaque) && matches!(m.texture, Some(TexRef::Native(id)) if sor_native::rt::relight::solid_floor(id)) {
                    if m.alpha_fail {
                        m.texture = game;
                        continue;
                    }
                    m.blend = Blend::Opaque;
                    m.alpha_ref = None;
                    m.depth_write = true;
                }
                if let (true, Some(tex0)) = (relief_on, tex0) {
                    crate::prof::step("level: 3D wall heights");
                    let h = self.relief_height(m, tex0, ctx, mem);
                    *heights.last_mut().expect("just pushed") = h;
                }
                let holder = match m.texture {
                    Some(TexRef::Native(id)) if drawn && self.scene.hd_on && sor_native::candles::holder(id).is_some() => {
                        holders.push((g, id, game));
                        true
                    }
                    _ => false,
                };
                if let (true, Some(tex0)) = (drawn, tex0) {
                    crate::prof::step("level: ray tracing maps");
                    self.rt_pack_maps(tex0, ctx, mem);
                    crate::prof::step("level: pack colour");
                    self.pack_colour(m, tex0, texa, None, ctx, mem, frame, wgpu_too);
                }
                // Foliage: what the texture shows (worked out once).
                if let (true, true, Some(tex0), Some(TexRef::Native(id))) = (drawn, foliage_on, tex0, m.texture) {
                    crate::prof::step("level: foliage kind");
                    // The table's copy first, as the group draws with.
                    let texels = if self.scene.foliage.known(id) {
                        None
                    } else {
                        self.scene.game_texture(tex0, texa, ctx, mem).map(|t| (t.width, t.height, t.texels.to_vec()))
                    };
                    self.scene.foliage.kind(id, || texels);
                }
                if drawn && !holder && depth > 0.0 && !(in_relief && relief::takes_relief(m)) {
                    if let Some(tex0) = tex0 {
                        crate::prof::step("level: parallax");
                        self.parallax_for(m, tex0, ctx, mem, frame, wgpu_too, depth);
                    }
                }
                // Material maps under the key the group draws with (a
                // parallax variant's own key too).
                if let (true, true, Some(tex0), Some(TexRef::Native(k))) = (rhi, drawn, tex0, m.texture) {
                    crate::prof::step("level: material maps");
                    self.material_maps_for(tex0, Some(k), ctx, mem);
                }
            }
            crate::prof::step("level: rest");
            for (g, id, game) in holders.drain(..) {
                if let Some(c) = self.scene.candle_draw(&d, g, id, &game_camera, wgpu_too) {
                    candles.push(c);
                    d.groups[g].texture = game;
                }
            }
            if d.groups.iter().all(|m| matches!(m.texture, Some(TexRef::Gs { .. }))) {
                continue;
            }
            parts.push((d.part, d.camera.ws));
            if seams_on {
                self.scene.seams_meet(&d, &ids, frame, true);
            }
            if relief_on {
                let to = if self.rt_enabled() { &mut unseen } else { &mut Vec::new() };
                if self.scene.relief_apply(&d, &heights, [p.tw as f32, p.th as f32], frame, wgpu_too, &mut out.draws, to) {
                    continue;
                }
            }
            let over = if seams_on { self.scene.seams_over(&d) } else { None };
            let land = (!lands.is_empty()).then(|| {
                let mut over = d.clone();
                over.groups.fill(seams::nothing());
                for (g, m) in lands.drain(..) {
                    over.groups[g] = m;
                }
                over
            });
            out.draws.push(d);
            out.draws.extend(land);
            out.draws.extend(over);
        }
        if seams_on {
            crate::prof::step("level: ground joins");
            self.scene.seams_pump(frame);
        }
        if !out.draws.is_empty() || !candles.is_empty() {
            if let Some((j, cut)) = self.taa_frame_parts(&parts) {
                self.scene.backend_begin_frame(j, cut);
            }
            crate::prof::step("level: ray tracing");
            self.rt_collect_stage(p.key, p.zkey, &out);
            if !unseen.is_empty() {
                self.rt_collect_stage(p.key, p.zkey, &StageSet { instance: set.instance, draws: unseen });
            }
            // Foliage copies after ray tracing took the game's meshes.
            if foliage_on {
                crate::prof::step("level: foliage");
                self.scene.foliage_apply(&mut out, frame, wgpu_too);
            }
            out.draws.append(&mut candles);
            let cam = out.draws.first().map(|d| d.camera);
            self.photo_note(p.key, p.zkey, cam.as_ref(), None);
            if set.instance & 0xc000_0000 == 0 {
                self.exposure_camera(cam.as_ref());
            }
            crate::prof::step("level: record");
            self.scene_encode(enc, &p, Item::Stage(out));
        }
    }
}

impl Renderer {
    /// Draws planar shadows in place of the game's shadow packet. The
    /// packet's first primitive draws into its scratch buffer, so the
    /// target and depth buffer are context 1's at the mark (the frame the
    /// shadows multiply).
    pub(crate) fn draw_shadows(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        set: &PlanarShadows,
        ctx: &NativeCtx,
        mem: &LocalMemory,
    ) {
        let mut at = ctx.clone();
        let c1 = ctx.env.ctx[0];
        at.frame = c1.frame;
        at.zbuf = c1.zbuf;
        at.scissor = c1.scissor;
        // On a backend that draws shadows (D3D12) they join the waiting
        // native items.
        let probe = Item::Shadows(PlanarShadows { casters: Vec::new(), ..set.clone() });
        let rhi = self.scene.rhi.is_some() && sor_native_rhi::supports(&probe);
        if rhi {
            self.rhi_flush_unless_joins(enc, b, &at);
        }
        let p = self.scene_prep(enc, b, &at, mem);
        let frame = self.frame;
        let mut out = PlanarShadows { casters: Vec::with_capacity(set.casters.len()), ..set.clone() };
        out.casters.clear();
        for c in &set.casters {
            let mut c = c.clone();
            p.view(&mut c.draw.camera);
            if let Some(cam) = c.scene.as_mut() {
                p.view(cam);
            }
            if !self.scene.native_texture_for(&mut c.draw.material, ctx, mem, frame, !rhi) {
                continue;
            }
            out.casters.push(c);
        }
        if out.casters.is_empty() {
            return;
        }
        if rhi {
            self.scene_encode(enc, &p, Item::Shadows(out));
            return;
        }
        self.rhi_flush(enc);
        let px = {
            let t = &self.targets[&p.key];
            [t.tex.width(), t.tex.height()]
        };
        let views = TargetViews {
            color: &self.targets[&p.key].view,
            depth: Some(&self.depths[&p.zkey].view),
            gs_size: [p.tw as f32, p.th as f32],
            zpsm: p.zpsm,
            motion: None,
        };
        let be = self.scene.backend.as_mut().expect("made in scene_prep");
        be.encode_shadows(enc, &views, px, &out);
        self.work[0] += 1;
    }
}

/// Fewer draws than this are recorded where they are: handing them over
/// costs about as much as recording them.
const BESIDE_DRAWS: usize = 64;

fn draw_count(items: &[Item]) -> usize {
    items
        .iter()
        .map(|i| match i {
            Item::Models(s) => s.draws.len(),
            Item::Stage(s) => s.draws.len(),
            _ => 1,
        })
        .sum()
}

/// What [`Renderer::scene_prep`] found for an item.
/// Waiting native items (`NativeScene::waiting`).
pub(crate) struct Pending {
    pub(crate) key: u32,
    pub(crate) zkey: u32,
    /// GS FRAME/scissor/ZBUF of the items: a next item with the same ones
    /// can join without its preparation recording any wgpu work.
    sig: Option<(u32, u32, u32, u32, u32, u32)>,
    gs_size: [f32; 2],
    zpsm: u8,
    pub(crate) items: Vec<Item>,
    /// The motion-vector target models/levels among `items` write.
    motion: Option<(gpu::Texture, gpu::TextureView)>,
}

/// Models and levels with motion vectors (anti-aliasing, upscalers,
/// motion blur) on the native backend; SOR_RHI_MOTION=0 sends them through
/// the fallback backend as before.
pub(crate) fn rhi_motion() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RHI_MOTION").map_or(true, |v| v != "0"))
}

pub(crate) struct Prep {
    pub(crate) key: u32,
    pub(crate) zkey: u32,
    tw: u32,
    th: u32,
    zmsk: bool,
    zpsm: u8,
    kx: f32,
    ky: f32,
    /// `XYOFFSET` at the mark, in pixels.
    offset: [f32; 2],
}

impl Prep {
    /// The GS context's offset and the renderer's view changes.
    fn view(&self, c: &mut Camera) {
        c.offset = self.offset;
        if self.kx != 1.0 || self.ky != 1.0 {
            widen(&mut c.wc, &mut c.ws, self.kx, self.ky);
        }
    }
}

impl Renderer {
    /// `parallax_for`'s variant made on the texture prep threads: None
    /// while it is being made (or the frame has no budget left; no relief
    /// until then), else what `parallax` keeps for `id` (None: no variant).
    /// Ray tracing's copy and a pack variant's levels are made there too
    /// and handed over here.
    #[allow(clippy::type_complexity)]
    fn parallax_prepared(&mut self, id: u64, tex0: u64, ctx: &NativeCtx, mem: &LocalMemory, frame: u64) -> Option<Option<std::sync::Arc<ParallaxTex>>> {
        use crate::tex_prep::{Done, Job, Kind, Source};
        let t = self.scene.game_texture(tex0, None, ctx, mem)?;
        let rep = self.texture_replacer.as_mut().and_then(|r| r.replace(&t));
        if rep.is_none() && self.texture_replacer.as_mut().is_some_and(|tr| tr.pending(t.id)) {
            // The pack (maybe with a height map) is still being read.
            return None;
        }
        let src = Source::new(rep.as_ref());
        if !self.scene.tex_prep.is_ready(Kind::Parallax, id, &src) {
            let game = match &t {
                GameTex::Table(a) => a.clone(),
                GameTex::Gs(g) => std::sync::Arc::new((*g).clone()),
            };
            let mips = self.scene.rhi.as_mut().map(|b| b.smooth_textures());
            let rt = self.scene.rt.as_ref().is_some_and(|g| g.enabled());
            if self.scene.tex_prep.ask(Kind::Parallax, id, &src, Job::Parallax { game: game.clone(), mips, rt }, frame) {
                return None;
            }
            let d = crate::tex_prep::run(Kind::Parallax, &src, Job::Parallax { game, mips, rt });
            self.scene.tex_prep.put_back(Kind::Parallax, id, &src, d, frame);
        }
        drop(t);
        if !self.scene.loads.open(frame) {
            return None;
        }
        let t0 = std::time::Instant::now();
        let Some(Done::Parallax(d)) = self.scene.tex_prep.take(Kind::Parallax, id, &src) else { return None };
        let v = d.map(|p| {
            let v = p.tex;
            if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
                eprintln!("parallax: texture {:016x} {}x{} height from {}", id, v.w, v.h, if v.from_pack { "pack" } else { "colour" });
            }
            if let (Some(g), Some(pt)) = (self.scene.rt.as_mut(), p.rt) {
                if g.enabled() && !g.has_texture(v.id) {
                    g.add_prepared_texture(v.id, pt);
                }
            }
            if let (Some(b), Some(pr)) = (self.scene.rhi.as_mut(), p.rhi.as_ref()) {
                if !b.has_texture(v.id) {
                    // False (another mip setting): `parallax_for` uploads it.
                    let _ = b.upload_pack_texture_prepared(v.id, pr);
                }
            }
            v
        });
        self.scene.parallax.insert(id, v.clone());
        self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
        Some(v)
    }

    /// Parallax occlusion mapping for a level group (`sor_native::parallax`):
    /// swaps its texture for the variant with the height in alpha (made
    /// once per texture: a pack's `_height` map, else derived from the
    /// colour) and gives the backends its relief depth. Only tiling, plain
    /// MODULATE groups whose texture is fully opaque (alpha 0x80).
    #[allow(clippy::too_many_arguments)]
    fn parallax_for(&mut self, m: &mut Material, tex0: u64, ctx: &NativeCtx, mem: &LocalMemory, frame: u64, wgpu_too: bool, depth: f32) {
        use sor_native::items::{Blend, TexFunc};
        use sor_native::parallax as px;
        let Some(TexRef::Native(id)) = m.texture else { return };
        // The alpha test and its fail pass stay exact: the texture's alpha
        // is 0x80 everywhere and the shader gives it back as 0x80.
        if !m.repeat || m.tfx != TexFunc::Modulate || !matches!(m.blend, Blend::Opaque | Blend::Alpha) {
            return;
        }
        let v = match self.scene.parallax.get(&id) {
            Some(v) => v.clone(),
            None => {
                // Making the variant costs time: only in a frame with budget
                // left (no relief until then, nothing kept).
                if !crate::tex_prep::sync() {
                    match self.parallax_prepared(id, tex0, ctx, mem, frame) {
                        Some(v) => v,
                        None => return,
                    }
                } else {
                if !self.scene.loads.open(frame) {
                    return;
                }
                let t0 = std::time::Instant::now();
                let Some(t) = self.scene.game_texture(tex0, None, ctx, mem) else { return };
                let t = &*t;
                let v = if !px::opaque(&t.texels) {
                    None
                } else {
                    let rep = self.texture_replacer.as_mut().and_then(|r| r.replace(t));
                    if rep.is_none() && self.texture_replacer.as_mut().is_some_and(|tr| tr.pending(t.id)) {
                        // The pack (maybe with a height map) is still being
                        // read: no relief until it is, nothing kept.
                        return;
                    }
                    let pack = rep.and_then(|r| {
                        let hm = r.maps.iter().find(|mm| mm.kind == "height")?;
                        let opaque_colour: Vec<u32> = r.texels.iter().map(|&c| (c & 0x00ff_ffff) | 0x8000_0000).collect();
                        let h = px::soften(r.width, r.height, &px::pack_height(hm.width, hm.height, &hm.rgba(), r.width, r.height));
                        Some(ParallaxTex { id: px::variant_id(r.id), w: r.width, h: r.height, texels: px::pack(&opaque_colour, &h), from_pack: true })
                    });
                    Some(std::sync::Arc::new(pack.unwrap_or_else(|| {
                        let h = px::soften(t.width, t.height, &px::derive_height(t.width, t.height, &t.texels));
                        ParallaxTex { id: px::variant_id(t.id), w: t.width, h: t.height, texels: px::pack(&t.texels, &h), from_pack: false }
                    })))
                };
                if let Some(v) = &v {
                    if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
                        eprintln!(
                            "parallax: texture {:016x} {}x{} height from {}",
                            id,
                            v.w,
                            v.h,
                            if v.from_pack { "pack" } else { "colour" }
                        );
                    }
                }
                self.scene.parallax.insert(id, v.clone());
                self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
                v
                }
            }
        };
        let Some(v) = v else { return };
        let bytes: &[u8] = bytemuck::cast_slice(&v.texels);
        if !self.scene.textures.contains_key(&v.id) {
            // Ray tracing sees the plain colour (alpha opaque); the copy only
            // when it still needs it (the prepared path added it already).
            if self.scene.rt.as_ref().is_some_and(|g| g.enabled() && !g.has_texture(v.id)) {
                let plain: Vec<u32> = v.texels.iter().map(|&c| (c & 0x00ff_ffff) | 0x8000_0000).collect();
                Renderer::rt_texture(&mut self.scene, v.id, v.w, v.h, bytemuck::cast_slice(&plain));
            }
        }
        if let Some(rt) = self.scene.rt.as_mut() {
            rt.stands_for(v.id, id);
        }
        if let Some(r) = self.scene.rhi.as_mut() {
            if !r.has_texture(v.id) {
                // A pack's colour + height: pack-sized, so compressed with
                // the texture compression setting like the pack itself.
                if v.from_pack {
                    r.upload_pack_texture(v.id, v.w, v.h, bytes);
                } else {
                    r.upload_texture(v.id, v.w, v.h, bytes);
                }
            }
            r.prep().parallax.insert(v.id, depth);
        }
        if wgpu_too {
            let be = self.scene.backend.as_mut().expect("made in scene_prep");
            if !be.has_texture(v.id) {
                be.upload_texture(v.id, v.w, v.h, bytes);
            }
            be.set_parallax(v.id, depth);
        }
        self.scene.textures.insert(v.id, frame);
        self.scene.parallax_area.insert(id, self.scene.mem_area);
        m.texture = Some(TexRef::Native(v.id));
    }
}

impl NativeScene {
    /// Uploads a texture a frame sent itself (`held`) where the draw needs
    /// it, and keeps it from being dropped while drawn.
    fn held_texture(&mut self, id: u64, frame: u64, wgpu_too: bool) {
        let Some(t) = self.held.get(&id).cloned() else { return };
        let bytes: &[u8] = bytemuck::cast_slice(&t.texels);
        Renderer::rt_texture(self, id, t.width, t.height, bytes);
        if let Some(r) = self.rhi.as_mut() {
            if !r.has_texture(id) {
                r.upload_texture(id, t.width, t.height, bytes);
            }
        }
        if wgpu_too {
            if let Some(be) = self.backend.as_mut() {
                if !be.has_texture(id) {
                    be.upload_texture(id, t.width, t.height, bytes);
                }
            }
        }
        self.textures.insert(id, frame);
    }

    /// Sets the wgpu backend's jitter and drops its motion history on a
    /// cut (`taa`).
    pub(crate) fn backend_begin_frame(&mut self, jitter: [f32; 2], cut: bool) {
        self.start_recording();
        if let Some(be) = self.backend.as_mut() {
            be.begin_frame(jitter, cut);
        }
        if let Some(r) = self.rhi.as_mut() {
            r.prep().begin_frame(jitter, cut);
        }
    }

    /// Hands the held 3D recording (`queued`), if any, to the helper: before
    /// long work that needs no recorder, anything else recorded with it,
    /// and every submit.
    pub(crate) fn start_recording(&mut self) {
        self.queued.start(&mut self.rhi);
    }

    /// An in-between frame starts / ends (motion history, see
    /// `sor_native::backend::Backend::replay_begin`).
    pub(crate) fn motion_replay_begin(&mut self) {
        self.start_recording();
        if let Some(be) = self.backend.as_mut() {
            be.replay_begin();
        }
        if let Some(r) = self.rhi.as_mut() {
            r.prep().replay_begin();
        }
    }

    pub(crate) fn motion_replay_end(&mut self) {
        self.start_recording();
        if let Some(be) = self.backend.as_mut() {
            be.replay_end();
        }
        if let Some(r) = self.rhi.as_mut() {
            r.prep().replay_end();
        }
    }

    /// Resolves a GS texture to the one the GS model captured from the
    /// replaced packets, uploaded under its content id (to the native
    /// backend when there is one, and to wgpu when `wgpu_too`: it draws
    /// the item). False when it was not among them (the draw is dropped
    /// and counted).
    /// The texture table's copy of a game texture (`None`: the table is
    /// off or does not hold it).
    fn table_texture(&mut self, tex0: u64, texa: u64) -> Option<std::sync::Arc<sor_gs::tex::Texture>> {
        let t = self.tex_table.as_ref()?.lookup(tex0, texa)?;
        if let Some(g) = self.table_tex.get(&t.id) {
            return Some(g.clone());
        }
        if self.table_tex.len() >= 4096 {
            self.table_tex.clear();
        }
        let g = std::sync::Arc::new(sor_gs::tex::Texture {
            id: t.id,
            width: t.width,
            height: t.height,
            texels: t.texels.clone(),
            tex0: sor_gs::regs::Tex0(tex0),
        });
        self.table_tex.insert(t.id, g.clone());
        Some(g)
    }

    /// A game texture by `TEX0`: the texture table's copy first, else the
    /// GS path's (`texa`: the draw's; `None` takes the context's).
    /// Has the textures of the area being drawn made ready (`tex_ahead`).
    fn textures_ahead(&mut self) {
        let rt = self.rt.as_ref().filter(|g| g.enabled()).map(|g| g.path_tracing());
        let Some(mips) = self.rhi.as_mut().map(|r| r.smooth_textures()) else { return };
        self.tex_ahead.pump(self.tex_table.as_ref(), crate::tex_ahead::Want { mips, rt });
    }

    /// Hands a new texture over from `tex_ahead`: `to_rt` and `mips` (it is
    /// not in the native backend, whose mip setting this is) say who needs
    /// it. Returns the same for what is still to do.
    fn from_ahead(&mut self, id: u64, to_rt: bool, mips: Option<bool>, frame: u64) -> (bool, Option<bool>) {
        let (mut to_rt, mut left) = (to_rt, mips);
        if to_rt {
            if let (Some(p), Some(g)) = (self.tex_ahead.traced(id), self.rt.as_mut()) {
                g.add_prepared_texture(id, p);
                to_rt = false;
            }
        }
        if let (Some(m), Some(r)) = (mips, self.rhi.as_mut()) {
            if let Some(l) = self.tex_ahead.levels(id, m) {
                r.upload_texture_levels(id, l);
                self.textures.insert(id, frame);
                left = None;
            }
        }
        (to_rt, left)
    }

    /// Uploads the game textures of a set's draws that are new (all of a
    /// level's in its first picture), as `native_texture_for` would one by
    /// one, their levels and ray tracing's copies made over the cores first.
    fn new_textures(&mut self, ts: &[GameTex<'_>], frame: u64) {
        type Made = (Option<Vec<(u32, u32, Vec<u8>)>>, Option<sor_native::rt::game::PreparedTexture>);
        let mut jobs: Vec<(std::sync::Arc<sor_gs::tex::Texture>, Option<bool>, bool)> = Vec::new();
        for t in ts {
            let to_rt = self.rt.as_ref().is_some_and(|g| g.enabled() && !g.has_texture(t.id));
            let mips = self.rhi.as_mut().filter(|r| !r.has_texture(t.id)).map(|r| r.smooth_textures());
            let (to_rt, mips) = self.from_ahead(t.id, to_rt, mips, frame);
            if (mips.is_none() && !to_rt) || jobs.iter().any(|j| j.0.id == t.id) {
                continue;
            }
            let t = match t {
                GameTex::Table(t) => t.clone(),
                GameTex::Gs(t) => std::sync::Arc::new((*t).clone()),
            };
            jobs.push((t, mips, to_rt));
        }
        // One alone is as quick where it is drawn.
        if jobs.len() < 2 {
            return;
        }
        let ids: Vec<u64> = jobs.iter().map(|j| j.0.id).collect();
        let made = sor_native::pool::global().share_map(jobs, |(t, mips, to_rt)| -> Made {
            let bytes: &[u8] = bytemuck::cast_slice(&t.texels);
            (
                mips.map(|m| sor_native_rhi::texture_levels(t.width, t.height, bytes, m)),
                to_rt.then(|| sor_native::rt::game::prepare_texture(t.width, t.height, bytes)).flatten(),
            )
        });
        for (id, m) in ids.into_iter().zip(made) {
            // Lost: made where it is drawn.
            let Some((levels, traced)) = m else { continue };
            if let (Some(g), Some(p)) = (self.rt.as_mut(), traced) {
                g.add_prepared_texture(id, p);
            }
            if let (Some(r), Some(l)) = (self.rhi.as_mut(), levels) {
                r.upload_texture_levels(id, &l);
            }
            self.textures.insert(id, frame);
        }
    }

    pub(crate) fn game_texture<'a>(&mut self, tex0: u64, texa: Option<u64>, ctx: &'a NativeCtx, mem: &'a LocalMemory) -> Option<GameTex<'a>> {
        if let Some(t) = self.table_texture(tex0, texa.unwrap_or(ctx.texa.0)) {
            return Some(GameTex::Table(t));
        }
        Some(GameTex::Gs(ctx.texture(tex0)?.texture.get(mem)))
    }

    fn native_texture_for(&mut self, m: &mut Material, ctx: &NativeCtx, mem: &LocalMemory, frame: u64, wgpu_too: bool) -> bool {
        let (tex0, texa) = match m.texture {
            Some(TexRef::Gs { tex0, texa }) => (tex0, texa),
            Some(TexRef::Native(id)) => {
                self.held_texture(id, frame, wgpu_too);
                return true;
            }
            None => return true,
        };
        let nt = ctx.texture(tex0);
        let from_table = self.table_texture(tex0, texa);
        if self.tex_table.is_some() {
            use sor_native::textab;
            let hit = from_table.is_some();
            textab::count(|s| if hit { s.hits += 1 } else { s.misses += 1 });
            if !hit && textab::logging() && textab::stats().misses <= 50 {
                eprintln!("texture table: miss tex0 {tex0:#018x} (GS path has it: {})", nt.is_some());
            }
            // SOR_TEX_TABLE_CHECK=1: the table's texels must be the GS
            // path's.
            if let (true, Some(t), Some(nt)) = (textab::checking(), &from_table, nt) {
                let g = nt.texture.get(mem);
                let differ = g.id != t.id;
                textab::count(|s| {
                    s.checked += 1;
                    s.differ += differ as u64;
                });
                if differ && textab::stats().differ <= 20 {
                    eprintln!("texture table: DIFFERS from the GS path: tex0 {tex0:#018x} {}x{}", g.width, g.height);
                }
            }
        }
        let t: GameTex<'_> = match (&from_table, nt) {
            (Some(t), _) => GameTex::Table(t.clone()),
            (None, Some(nt)) => GameTex::Gs(nt.texture.get(mem)),
            (None, None) => {
                self.missing_textures += 1;
                return false;
            }
        };
        let t = &*t;
        let to_rt = self.rt.as_ref().is_some_and(|g| g.enabled() && !g.has_texture(t.id));
        let mips = self.rhi.as_mut().filter(|r| !r.has_texture(t.id)).map(|r| r.smooth_textures());
        if to_rt || mips.is_some() {
            self.from_ahead(t.id, to_rt, mips, frame);
        }
        Renderer::rt_texture(self, t.id, t.width, t.height, bytemuck::cast_slice(&t.texels));
        if let Some(r) = self.rhi.as_mut() {
            if !r.has_texture(t.id) {
                r.upload_texture(t.id, t.width, t.height, bytemuck::cast_slice(&t.texels));
            }
        }
        // wgpu holds it too when it draws the item (no native backend, or
        // an item the backend cannot draw yet).
        if wgpu_too {
            let be = self.backend.as_mut().expect("made in scene_prep");
            if !be.has_texture(t.id) {
                be.upload_texture(t.id, t.width, t.height, bytemuck::cast_slice(&t.texels));
            }
        }
        self.textures.insert(t.id, frame);
        m.texture = Some(TexRef::Native(t.id));
        // Items with their own state keep their own wrap mode (the
        // context's CLAMP at the mark is not theirs).
        if let (false, Some(nt)) = (ctx.own_state, nt) {
            m.repeat = nt.clamp.wms() == 0 && nt.clamp.wmt() == 0;
        }
        true
    }
}

/// A mesh with a detailed version and/or a character look's version.
struct HdEntry {
    game: std::sync::Arc<ModelMesh>,
    hd: Option<std::sync::Arc<ModelMesh>>,
    /// The look's mesh for the looks on now (None: no look applies).
    look: Option<std::sync::Arc<ModelMesh>>,
    /// The game mesh's content hash (`sor_native::hdmesh::hash`).
    hash: u64,
}

/// Read detailed/look meshes for one game mesh and looks (`hd_ready`).
#[derive(Clone)]
struct HdReady {
    hd: Option<std::sync::Arc<ModelMesh>>,
    look: Option<std::sync::Arc<ModelMesh>>,
    has_look: bool,
    made: Option<std::sync::Arc<crate::hd_load::HdMade>>,
    /// The area it was last asked for in (`crate::mem_trim`).
    area: u64,
}

impl NativeScene {
    pub(crate) fn hd_loader_busy(&self) -> bool {
        self.hd_loader.busy() > 0
    }

    /// Another area has settled (`crate::mem_trim`): what was made for the
    /// ones before it goes. Detailed meshes stay one area longer: the same
    /// people walk through neighbouring ones.
    pub(crate) fn mem_trim(&mut self) {
        let area = self.mem_area;
        let used = &self.parallax_area;
        let old: Vec<u64> = self.parallax.iter().filter(|(id, v)| v.is_some() && used.get(*id) != Some(&area)).map(|(id, _)| *id).collect();
        let old: Vec<_> = old.iter().filter_map(|id| self.parallax.remove(id)).collect();
        self.parallax_area.retain(|_, a| *a == area);
        self.hd_ready.retain(|_, r| r.area + 1 >= area);
        self.hd_loader.trim();
        let drawn = &self.textures;
        let traced = self.rt.as_mut().map(|rt| rt.forget_textures(|id| drawn.contains_key(&id)));
        let _ = std::thread::Builder::new().name("old areas freed".into()).spawn(move || drop((old, traced)));
    }

    /// Bytes of the parallax variants and the detailed meshes.
    pub(crate) fn mem_held(&self) -> (usize, usize) {
        (self.parallax.values().flatten().map(|v| v.texels.len() * 4).sum(), self.hd_loader.bytes())
    }
}

impl HdEntry {
    /// What to draw: a look first, then the detailed mesh when on.
    fn pick(&self, hd_on: bool) -> &ModelMesh {
        if let Some(l) = &self.look {
            return l;
        }
        match &self.hd {
            Some(h) if hd_on => h,
            _ => &self.game,
        }
    }
}

fn decode_hd(bytes: Option<Vec<u8>>, h: u64) -> Option<std::sync::Arc<ModelMesh>> {
    let bytes = bytes?;
    match sor_native::hdmesh::decode(&bytes).filter(|m| m.vertices.len() >= 3) {
        Some(m) => Some(std::sync::Arc::new(m)),
        None => {
            eprintln!("detailed models: {} is damaged", sor_native::hdmesh::file_name(h));
            None
        }
    }
}

impl Renderer {
    /// Character looks (bits of `sor_mod::texpack::LOOKS`; F1 > Display >
    /// Octavianus): a look mod's meshes are drawn in place of the game's
    /// and the detailed ones while its bit is on. Meshes already sent are
    /// swapped in place.
    pub fn set_looks(&mut self, looks: u32) {
        if looks == self.scene.looks {
            return;
        }
        self.scene.looks = looks;
        let Some(tr) = self.texture_replacer.as_mut() else { return };
        let hd_on = self.scene.hd_on;
        let mut again: Vec<(MeshKey, ModelMesh)> = Vec::new();
        for (k, e) in self.scene.hd.iter_mut() {
            if !tr.has_look_mesh(e.hash) {
                continue;
            }
            e.look = decode_hd(tr.look_mesh(e.hash, looks), e.hash);
            again.push((*k, e.pick(hd_on).clone()));
        }
        again.sort_by_key(|(k, _)| *k);
        if !again.is_empty() {
            eprintln!("character looks: {looks:#x} ({} mesh(es))", again.len());
        }
        self.upload_meshes(&mut again);
    }

    /// Detailed models on or off (F1 > Display > Detailed models,
    /// display.ini `detailed_models`; env `SOR_HD_MODELS=0|1` wins). Meshes
    /// already sent are swapped in place.
    pub fn set_hd_models(&mut self, on: bool) {
        let on = match sor_fast::env::var("SOR_HD_MODELS").ok().as_deref().map(str::trim) {
            Some("0") | Some("off") => false,
            Some("1") | Some("on") => true,
            _ => on,
        };
        if on == self.scene.hd_on {
            return;
        }
        self.scene.hd_on = on;
        let mut again: Vec<(MeshKey, ModelMesh)> =
            self.scene.hd.iter().filter(|(_, e)| e.hd.is_some() && e.look.is_none()).map(|(k, e)| (*k, e.pick(on).clone())).collect();
        again.sort_by_key(|(k, _)| *k);
        if !again.is_empty() {
            eprintln!("detailed models: {} ({} mesh(es))", if on { "on" } else { "off" }, again.len());
        }
        self.upload_meshes(&mut again);
    }

    /// Notes the meshes a mod has a detailed version of and, with detailed
    /// models on, swaps them in.
    ///
    /// The mesh files are read on worker threads (`crate::hd_load`): the
    /// game's mesh is uploaded now and the detailed one swapped in under
    /// the same key when it is ready (`hd_take_finished`). `SOR_HD_SYNC=1`:
    /// read here, as before.
    fn hd_swap(&mut self, uploads: &mut [(MeshKey, ModelMesh)]) {
        self.hd_take_finished();
        self.scene.hd_given.clear();
        let Some(tr) = self.texture_replacer.as_ref() else { return };
        if !tr.has_hd_meshes() {
            return;
        }
        if crate::hd_load::hd_sync() {
            return self.hd_swap_sync(uploads);
        }
        let looks = self.scene.looks;
        let frame = self.frame;
        for (k, m) in uploads.iter_mut() {
            if k.addr & 0xffff_0000 == 0xc10f_0000 {
                continue;
            }
            // A key sent again: whatever was still out for it is stale.
            self.scene.hd_loader.forget(k);
            let t0 = std::time::Instant::now();
            let h = sor_native::hdmesh::hash(m);
            let Some(tr) = self.texture_replacer.as_ref() else { return };
            let Some(files) = tr.hd_files(h, looks) else {
                // A replacer without file paths: read here.
                let mut one = [(*k, std::mem::take(m))];
                self.hd_swap_sync(&mut one);
                let [(_, back)] = one;
                *m = back;
                continue;
            };
            if files.hd.is_none() && !files.has_look {
                continue;
            }
            let area = self.scene.mem_area;
            if let Some(r) = self.scene.hd_ready.get_mut(&(h, looks)).map(|r| {
                r.area = area;
                r.clone()
            }) {
                self.hd_apply(*k, m, h, r);
                self.scene.loads.charge(frame, crate::hd_load::Load::Hd, t0);
                continue;
            }
            // Drawn as the game's until the files are read.
            self.scene.hd.remove(k);
            let job = crate::hd_load::HdJob {
                key: *k,
                ticket: 0,
                hash: h,
                looks,
                game: std::sync::Arc::new(m.clone()),
                hd: files.hd,
                has_look: files.has_look,
                look: files.look,
                hd_on: self.scene.hd_on,
                rt_on: self.scene.rt.is_some(),
            };
            if self.scene.hd_loader.ask(job).is_err() {
                // No worker thread: read here.
                let mut one = [(*k, std::mem::take(m))];
                self.hd_swap_sync(&mut one);
                let [(_, back)] = one;
                *m = back;
            }
            self.scene.loads.charge(frame, crate::hd_load::Load::Hd, t0);
        }
    }

    /// Puts a read detailed/look mesh in place of `m` (the game's mesh
    /// under `k`, content hash `h`).
    fn hd_apply(&mut self, k: MeshKey, m: &mut ModelMesh, h: u64, r: HdReady) {
        if r.hd.is_none() && !r.has_look {
            return;
        }
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
            let n = |x: &Option<std::sync::Arc<ModelMesh>>| x.as_ref().map_or(0, |m| m.vertices.len());
            eprintln!("detailed models: mesh {h:016x} ({} vertices) -> {} vertices, look {}", m.vertices.len(), n(&r.hd), n(&r.look));
        }
        let game = std::sync::Arc::new(std::mem::take(m));
        let e = HdEntry { game, hd: r.hd, look: r.look, hash: h };
        let drawn = e.pick(self.scene.hd_on);
        *m = drawn.clone();
        // Only for the mesh it was made from (the looks or F1's row may
        // have changed since).
        if let Some(d) = r.made.filter(|d| std::ptr::eq(drawn, &*d.mesh)) {
            self.scene.hd_made.insert(k, d);
        }
        self.scene.hd_given.insert(k, e.game.clone());
        self.scene.hd.insert(k, e);
    }

    /// Detailed meshes the workers have read: swapped in under their keys
    /// (every path, as `set_hd_models` does). Once a frame.
    pub(crate) fn hd_take_finished(&mut self) {
        let frame = self.frame;
        let looks = self.scene.looks;
        // One, and more within the frame's time for loads: the rest comes
        // with the next frame, the game's own meshes drawn meanwhile.
        let mut first = true;
        while std::mem::take(&mut first) || self.scene.loads.open(frame) {
            let Some(d) = self.scene.hd_loader.next_finished() else { return };
            let t0 = std::time::Instant::now();
            let mut again: Vec<(MeshKey, ModelMesh)> = Vec::new();
            let r = HdReady { hd: d.hd, look: d.look, has_look: d.has_look, made: d.made, area: self.scene.mem_area };
            self.scene.hd_ready.insert((d.hash, d.looks), r.clone());
            if d.has_look && d.looks != looks {
                // The looks changed while it was read: read the look's mesh
                // for the looks on now.
                if let Some(files) = self.texture_replacer.as_ref().and_then(|tr| tr.hd_files(d.hash, looks)) {
                    let job = crate::hd_load::HdJob {
                        key: d.key,
                        ticket: 0,
                        hash: d.hash,
                        looks,
                        game: d.game,
                        hd: files.hd,
                        has_look: files.has_look,
                        look: files.look,
                        hd_on: self.scene.hd_on,
                        rt_on: self.scene.rt.is_some(),
                    };
                    let _ = self.scene.hd_loader.ask(job);
                }
                continue;
            }
            let mut m = (*d.game).clone();
            self.hd_apply(d.key, &mut m, d.hash, r);
            if self.scene.hd.get(&d.key).is_some_and(|e| e.look.is_some() || (e.hd.is_some() && self.scene.hd_on)) {
                again.push((d.key, m));
            }
            self.upload_meshes(&mut again);
            self.scene.loads.charge(frame, crate::hd_load::Load::Hd, t0);
        }
    }

    /// [`Self::hd_swap`] reading the files here (`SOR_HD_SYNC=1`, the old way).
    fn hd_swap_sync(&mut self, uploads: &mut [(MeshKey, ModelMesh)]) {
        let Some(tr) = self.texture_replacer.as_mut() else { return };
        for (k, m) in uploads.iter_mut() {
            // Cloth parts (sor-machine native cloth) are re-sent every frame
            // under keys of their own: never a detailed mesh, skip hashing.
            if k.addr & 0xffff_0000 == 0xc10f_0000 {
                continue;
            }
            let h = sor_native::hdmesh::hash(m);
            let has_look = tr.has_look_mesh(h);
            let hd = decode_hd(tr.hd_mesh(h), h);
            if hd.is_none() && !has_look {
                continue;
            }
            let look = if has_look { decode_hd(tr.look_mesh(h, self.scene.looks), h) } else { None };
            if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
                let n = |x: &Option<std::sync::Arc<ModelMesh>>| x.as_ref().map_or(0, |m| m.vertices.len());
                eprintln!("detailed models: mesh {h:016x} ({} vertices) -> {} vertices, look {}", m.vertices.len(), n(&hd), n(&look));
            }
            let game = std::sync::Arc::new(std::mem::take(m));
            let e = HdEntry { game, hd, look, hash: h };
            *m = e.pick(self.scene.hd_on).clone();
            self.scene.hd_given.insert(*k, e.game.clone());
            self.scene.hd.insert(*k, e);
        }
    }

    /// Material shading on or off (F1 > Display > Material shading,
    /// display.ini `materials`). An `SOR_MATERIALS` environment value wins
    /// (it can also set the four strengths).
    pub fn set_materials(&mut self, on: bool) {
        let env = sor_fast::env::var("SOR_MATERIALS").ok().filter(|v| !v.trim().is_empty());
        let mut m = match env {
            Some(v) => sor_native_rhi::Materials::parse(Some(&v)),
            None => sor_native_rhi::Materials { on, ..Default::default() },
        };
        (m.eyes, m.sweat) = self.scene.skin;
        m.blood = self.scene.blood;
        m.hair = self.scene.hair;
        // Ray tracing then leaves the maps' bump and AO to this pass.
        sor_native::rt::game::set_raster_materials(m.on && m.normal > 0.0);
        self.scene.materials = Some(m);
    }

    /// Strand hair (F1 > Display > Strand hair; part of material shading):
    /// fine strands and the two highlights of real hair on hair texels.
    /// `SOR_STRAND_HAIR=0|1` wins.
    pub fn set_strand_hair(&mut self, on: bool) {
        let env = sor_fast::env::var("SOR_STRAND_HAIR").ok().map(|v| v.trim() == "1");
        self.scene.hair = env.unwrap_or(on);
        if let Some(m) = self.scene.materials.as_mut() {
            m.hair = self.scene.hair;
        }
    }

    /// Blood on skin (F1 > Display > Blood on skin; part of material
    /// shading): wet, dark red patches that spread on characters as they
    /// lose life. `amount` 0..1 (0 = off). The app also turns the machine's
    /// reader of characters' life on (`sor_machine::native::blood`).
    pub fn set_skin_blood(&mut self, amount: f32) {
        let env = sor_fast::env::var("SOR_SKIN_BLOOD").ok().and_then(|v| v.trim().parse::<f32>().ok());
        self.scene.blood = env.unwrap_or(amount).clamp(0.0, 1.0);
        if let Some(m) = self.scene.materials.as_mut() {
            m.blood = self.scene.blood;
        }
    }

    /// Blood on the ground (F1 > Display > World > Blood look): realistic
    /// draws each splat as a projected decal that lies on the real ground
    /// (steps, slopes, sand), wet and glossy dark red, drying to a matte
    /// brown; off draws the game's flat splats. `SOR_BLOOD_LOOK=original`
    /// or `realistic` wins.
    pub fn set_blood_decals(&mut self, realistic: bool) {
        self.scene.blood_decals = realistic;
    }

    /// Eye and teeth gloss and skin sweat (F1 > Display; parts of material
    /// shading, so they show only with it on). `sweat` 0..1.
    pub fn set_skin_detail(&mut self, eyes: bool, sweat: f32) {
        self.scene.skin = (eyes, sweat.clamp(0.0, 1.0));
        if let Some(m) = self.scene.materials.as_mut() {
            (m.eyes, m.sweat) = self.scene.skin;
        }
    }

    /// Texture packs on native models and level groups: the pack's colour
    /// (Enhanced/Remastered sets as F1 > Textures picks them, other mods'
    /// replacements, and on a look's own mesh (`look` = its content hash)
    /// that look's textures) drawn in place of the game's texture, under
    /// its own id.
    /// Ray tracing gets the same picture. `SOR_NATIVE_PACKS=0`: the game's
    /// textures only (the old way). Same on Vulkan and D3D12: both draw a
    /// `TexRef::Native` id they were handed. UVs are 0..1 of the texture,
    /// so any size fits (like the GS path's upscaled-source reads).
    #[allow(clippy::too_many_arguments)]
    fn pack_colour(&mut self, m: &mut Material, tex0: u64, texa: Option<u64>, look: Option<u64>, ctx: &NativeCtx, mem: &LocalMemory, frame: u64, wgpu_too: bool) {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ON.get_or_init(|| std::env::var("SOR_NATIVE_PACKS").map_or(true, |v| v.trim() != "0")) {
            return;
        }
        let Some(TexRef::Native(game_id)) = m.texture else { return };
        if self.texture_replacer.is_none() {
            return;
        }
        let Some(t) = self.scene.game_texture(tex0, texa, ctx, mem) else { return };
        let t = &*t;
        if t.id != game_id {
            return;
        }
        let t0 = std::time::Instant::now();
        let Some(r) = self.texture_replacer.as_mut().and_then(|tr| look.and_then(|h| tr.look_replace(t, h)).or_else(|| tr.replace(t))) else { return };
        // Maps only: the game's own colour (same id), nothing to swap.
        if r.id == game_id || r.texels.is_empty() || r.width == 0 || r.height == 0 {
            return;
        }
        // New to a path (first use, or dropped after going undrawn): the
        // copies below cost time, so they wait for a frame with budget left
        // (the game's texture is drawn meanwhile).
        let new = {
            let sc = &self.scene;
            sc.rhi.as_ref().is_some_and(|b| !b.has_texture(r.id))
                || sc.rt.as_ref().is_some_and(|rt| rt.enabled() && !rt.has_texture(r.id))
                || (wgpu_too && sc.backend.as_ref().is_some_and(|be| !be.has_texture(r.id)))
        };
        if new && !crate::tex_prep::sync() {
            // Levels, cache key and ray tracing's copies are made on the
            // texture prep threads; the game's texture is drawn until then.
            if !self.pack_colour_prepared(&r, frame, wgpu_too, t0) {
                return;
            }
        } else {
            if new && !self.scene.loads.open(frame) {
                return;
            }
            let bytes: &[u8] = bytemuck::cast_slice(&r.texels);
            let sc = &mut self.scene;
            Renderer::rt_texture(sc, r.id, r.width, r.height, bytes);
            if let Some(b) = sc.rhi.as_mut() {
                if !b.has_texture(r.id) {
                    b.upload_pack_texture(r.id, r.width, r.height, bytes);
                }
            }
            if wgpu_too {
                if let Some(be) = sc.backend.as_mut() {
                    if !be.has_texture(r.id) {
                        be.upload_texture(r.id, r.width, r.height, bytes);
                    }
                }
            }
            if new {
                self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
            }
        }
        self.scene.textures.insert(r.id, frame);
        // A look's picture is laid out for its own mesh: not the game's maps.
        if let Some(rt) = self.scene.rt.as_mut().filter(|_| look.is_none()) {
            rt.stands_for(r.id, game_id);
        }
        m.texture = Some(TexRef::Native(r.id));
    }

    /// `pack_colour` for a texture new to a path, with its CPU work done on
    /// the texture prep threads: asks for it, or (when it is ready and the
    /// frame has budget left) copies the prepared buffers out. True: `r`
    /// is uploaded everywhere it is drawn.
    fn pack_colour_prepared(&mut self, r: &std::sync::Arc<sor_gs::tex::Replacement>, frame: u64, wgpu_too: bool, t0: std::time::Instant) -> bool {
        use crate::tex_prep::{Done, Job, Kind, Source};
        let src = Source::new(Some(r));
        if !self.scene.tex_prep.is_ready(Kind::Colour, r.id, &src) {
            let mips = self.scene.rhi.as_mut().filter(|b| !b.has_texture(r.id)).map(|b| b.smooth_textures());
            let rt = self.scene.rt.as_ref().is_some_and(|g| g.enabled() && !g.has_texture(r.id));
            let job = Job::Colour { mips, rt };
            if self.scene.tex_prep.ask(Kind::Colour, r.id, &src, Job::Colour { mips, rt }, frame) {
                return false;
            }
            // No prep thread: done here.
            let d = crate::tex_prep::run(Kind::Colour, &src, job);
            self.scene.tex_prep.put_back(Kind::Colour, r.id, &src, d, frame);
        }
        if !self.scene.loads.open(frame) {
            return false;
        }
        let Some(Done::Colour { rhi, rt }) = self.scene.tex_prep.take(Kind::Colour, r.id, &src) else { return false };
        let bytes: &[u8] = bytemuck::cast_slice(&r.texels);
        let sc = &mut self.scene;
        if let Some(g) = sc.rt.as_mut() {
            if g.enabled() && !g.has_texture(r.id) {
                match rt {
                    Some(p) => g.add_prepared_texture(r.id, p),
                    // Ray tracing came on after the ask.
                    None => g.add_texture(r.id, r.width, r.height, bytes),
                }
            }
        }
        if let Some(b) = sc.rhi.as_mut() {
            if !b.has_texture(r.id) && !rhi.as_ref().is_some_and(|p| b.upload_pack_texture_prepared(r.id, p)) {
                // Made for another mip setting (or not asked): as before.
                b.upload_pack_texture(r.id, r.width, r.height, bytes);
            }
        }
        if wgpu_too {
            if let Some(be) = sc.backend.as_mut() {
                if !be.has_texture(r.id) {
                    be.upload_texture(r.id, r.width, r.height, bytes);
                }
            }
        }
        self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
        true
    }

    /// Material shading (`SOR_MATERIALS`): hands the native backend the
    /// texture's pack maps (normal, roughness, metal, AO, subsurface) once,
    /// so its models and level groups draw with `fs_material`, under `key`
    /// (default: the texture's own id). Off: nothing happens.
    fn material_maps_for(&mut self, tex0: u64, key: Option<u64>, ctx: &NativeCtx, mem: &LocalMemory) {
        let skin = self.scene.skin;
        let blood = self.scene.blood;
        let hair = self.scene.hair || sor_fast::env::var("SOR_STRAND_HAIR").is_ok_and(|v| v.trim() == "1");
        let m = *self.scene.materials.get_or_insert_with(|| {
            let mut m = sor_native_rhi::Materials::from_env();
            (m.eyes, m.sweat) = skin;
            m.hair = hair;
            // Without the app's setting (tools): SOR_SKIN_BLOOD=0..1.
            m.blood = if blood > 0.0 {
                blood
            } else {
                sor_fast::env::var("SOR_SKIN_BLOOD").ok().and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0).clamp(0.0, 1.0)
            };
            m
        });
        let Some(r) = self.scene.rhi.as_mut() else { return };
        r.prep().materials = m;
        if !m.on {
            return;
        }
        let Some(t) = self.scene.game_texture(tex0, None, ctx, mem) else { return };
        let t = &*t;
        let key = key.unwrap_or(t.id);
        if self.scene.rhi.as_ref().is_none_or(|r| r.has_material(key)) {
            return;
        }
        let t0 = std::time::Instant::now();
        let Some(rep) = self.texture_replacer.as_mut().and_then(|tr| tr.replace(t)) else { return };
        if rep.maps.is_empty() {
            return;
        }
        // Building the layers costs time: in a frame with budget left
        // (asked again next frame; flat shading meanwhile, as while a pack
        // is still being read).
        let frame = self.frame;
        if !crate::tex_prep::sync() {
            // The layers and their levels are made on the texture prep
            // threads; flat shading until they are uploaded.
            use crate::tex_prep::{Done, Job, Kind, Source};
            let src = Source::new(Some(&rep));
            if !self.scene.tex_prep.is_ready(Kind::Material, key, &src) {
                if !self.scene.tex_prep.ask(Kind::Material, key, &src, Job::Material, frame) {
                    let d = crate::tex_prep::run(Kind::Material, &src, Job::Material);
                    self.scene.tex_prep.put_back(Kind::Material, key, &src, d, frame);
                }
                return;
            }
            if !self.scene.loads.open(frame) {
                return;
            }
            match self.scene.tex_prep.take(Kind::Material, key, &src) {
                Some(Done::Material(Some((normal, rmas)))) => {
                    if let Some(r) = self.scene.rhi.as_mut() {
                        r.upload_material_prepared(key, &normal, &rmas);
                    }
                }
                // No normal map: nothing to upload, not asked again.
                Some(_) => self.scene.tex_prep.note_nothing(Kind::Material, key, &src),
                None => {}
            }
            self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
            return;
        }
        if !self.scene.loads.open(frame) {
            return;
        }
        let full: Vec<_> = rep.maps.iter().map(|m| (m.kind, m.width, m.height, m.rgba())).collect();
        let maps: Vec<(&str, u32, u32, &[u32])> = full.iter().map(|m| (m.0, m.1, m.2, &*m.3)).collect();
        if let Some((w, h, normal, rmas)) = sor_native_rhi::material_layers(&maps) {
            if let Some(r) = self.scene.rhi.as_mut() {
                r.upload_material(key, w, h, &normal, &rmas);
            }
        }
        self.scene.loads.charge(frame, crate::hd_load::Load::Pack, t0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widen_matches_the_vu1_stage_squeeze() {
        // A point at screen x = 2048 + 100 (w = 1) moves to 2048 + 75 at
        // 16:9; the centre stays.
        let id: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [2148.0, 2048.0, 0.0, 1.0]];
        let (mut wc, mut ws) = (id, id);
        widen(&mut wc, &mut ws, 0.75, 1.0);
        assert_eq!(ws[3][0], 2148.0 * 0.75 + 0.25 * 2048.0);
        assert_eq!(ws[3][0], 2048.0 + 75.0);
        assert_eq!(ws[0][0], 0.75);
        assert_eq!(wc[0][0], 0.75);
        assert_eq!(ws[3][1], 2048.0);
    }

    #[test]
    fn textures_stay_a_minute_unless_many_are_held() {
        // Out of view for 565 frames, as in the cell: still held.
        let mut t = sor_fast::HashMap::from([(1, 100), (2, 665)]);
        assert!(super::idle_textures(&t, 665).is_empty());
        // More than a minute: dropped, the one in use kept.
        t.insert(2, 3701);
        assert_eq!(super::idle_textures(&t, 3701), [1]);
        // Many held (area changes): the ones undrawn for two seconds go.
        t.extend((10..10 + super::TEXTURES_HELD as u64).map(|k| (k, 3701)));
        t.insert(3, 3580);
        assert_eq!(super::idle_textures(&t, 3701).iter().copied().collect::<std::collections::BTreeSet<_>>(), std::collections::BTreeSet::from([1, 3]));
    }
}

/// Stats lines: the first one 60 frames in (after the scene has started),
/// then every 300 frames.
fn st_due(next: &mut u64, frame: u64) -> bool {
    if *next == 0 {
        // `SOR_RENDER_STATS=5`: sooner, for short headless runs.
        let first = sor_fast::env::var("SOR_RENDER_STATS").ok().and_then(|v| v.trim().parse().ok()).filter(|&n: &u64| n > 1).unwrap_or(60);
        *next = frame + first;
        return false;
    }
    if frame < *next {
        return false;
    }
    *next = frame + 300;
    true
}

/// `SOR_BLOOD_LOOK=original|realistic`: wins over the setting.
fn blood_look_env() -> Option<bool> {
    static V: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("SOR_BLOOD_LOOK").ok().and_then(|v| match v.trim() {
            "original" | "ps2" | "0" | "off" => Some(false),
            "realistic" | "1" | "on" => Some(true),
            _ => None,
        })
    })
}
