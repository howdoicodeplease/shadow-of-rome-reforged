//! Native renderer capture: builds draw items at the game's draw functions
//! (`sor_native::hooks`) and records which guest memory each item's call
//! wrote, so the front end can find the packets the item replaces.
//!
//! Off unless `SOR_NATIVE` turns a system on, and even then a hook only runs
//! for addresses that have a [`Builder`]. The original function always
//! runs: rendering never changes what the simulation sees. Builders only
//! read guest memory.

use std::ops::Range;

use std::collections::HashSet;

use sor_native::hooks::{self, Hook, Role};
use sor_native::items::{MeshKey, ModelMesh, StageMesh};
use sor_native::ownership::{Owner, WriteRanges};
use sor_native::{Item, Mode, NativeFrame, Switches};
use sor_sim::guest::Guest;

/// Whether an environment variable is set, looked up once: builders ask
/// for every model, and a lookup takes a lock and, on Windows, a system
/// call.
macro_rules! env_set {
    ($name:literal) => {{
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var_os($name).is_some())
    }};
}
/// Whether an environment variable has this value, looked up once.
macro_rules! env_is {
    ($name:literal, $value:literal) => {{
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var_os($name).is_some_and(|v| v == $value))
    }};
}
use {env_is, env_set};

pub mod bodies;
pub mod lights;
pub mod blood;
pub mod sand;
pub mod camera_walls;
pub mod cloth;
pub mod crowd;
pub mod street;
pub(crate) mod frame;
mod fx;
pub(crate) use fx::particle_draw;
pub mod hud;
mod model;
pub mod post;
mod post_color;
mod post_edge;
mod post_misc;
pub use post_edge::install_test_patch as install_post_test_patch;
mod post_focus;
mod post_glow;
mod spec;
mod shadow;
mod stage;
mod water;

/// Reads one item's inputs at the start of a hooked call (`int` are the
/// call's integer arguments). `None` when the call draws nothing.
pub type Builder = fn(&mut dyn Guest, &[u64]) -> Option<Item>;

/// Reads one item's inputs after a hooked call returned (`int` are the
/// call's integer arguments), for systems whose call itself works out what
/// is drawn (a model's lights, visible parts and VU1 programs). `None` when
/// the call drew nothing native.
pub type PostBuilder = fn(&mut dyn Guest, &[u64], &Seen) -> Option<Built>;

/// What the capture has noticed about the game's calls so far, for
/// builders that must leave something to the GS path.
#[derive(Debug, Default, Clone)]
pub struct Seen {
    /// `classSCR`s drawn through the water reflection path
    /// (`classSCR::entry(QWORD*)`, 0x223ac0). That pass calls the same
    /// group chains as the normal one, so claiming them would hide the
    /// reflection: these stay on the GS path unless the reflection is
    /// native too (`stage::mirror_entry`).
    pub mirrored: HashSet<u32>,
    /// Model parts (`classMODEL_BASE`, part number) drawn into a shadow
    /// map as well (`classSHADOW::packet_obj_draw` / `packet_scr_draw`).
    /// The shadow pass reuses the parts' chains, so claiming them would
    /// put the native item in the shadow pass and drop the part from the
    /// picture: these parts stay on the GS path until shadows are native.
    pub shadowed: HashSet<(u32, u32)>,
    /// Models that went through `classMODEL::draw_entry`, with the frame
    /// they last did (detailed shadows look for a character's attached
    /// models among them).
    pub models: std::collections::HashMap<u32, u64>,
    /// The frame now (for `models`).
    pub frame: u64,
    /// Water surfaces are native: their builder also builds the water
    /// reflection's stage (`stage::take_mirrors`).
    pub water_native: bool,
}

/// The water reflection's `classSCR::entry` (see [`Seen::mirrored`]).
const SCR_MIRROR_ENTRY: u32 = 0x223ac0;
/// `classMD_SYS::ot_semi_entry` / `ot_semi_entry_prim`: a model part's own
/// packet linked into the ordering table (see `model::note_entry`).
const OT_SEMI_ENTRY: u32 = 0x149d30;
const OT_SEMI_ENTRY_PRIM: u32 = 0x149c60;
/// `classMODEL::draw_entry`, the model builder's hook.
const MODEL_DRAW_ENTRY: u32 = 0x1526f0;
/// `classSHADOW::packet_obj_draw` / `packet_scr_draw(this, p, model,
/// part, vu_type, ..)` (see [`Seen::shadowed`]).
const SHADOW_OBJ_DRAW: u32 = 0x3befa0;
const SHADOW_SCR_DRAW: u32 = 0x3bedd0;
/// A screen effect's module step ([`post::note_module`]).
const SCREFC_MODULE: u32 = 0x2e2ae0;
/// The functions [`Capture::observe`] looks for.
pub(crate) const OBSERVED: &[u32] = &[
    MODEL_DRAW_ENTRY,
    SCR_MIRROR_ENTRY,
    OT_SEMI_ENTRY,
    OT_SEMI_ENTRY_PRIM,
    SCREFC_MODULE,
    stage::MAKE_SCIS,
    SHADOW_OBJ_DRAW,
    SHADOW_SCR_DRAW,
];

/// What a [`PostBuilder`] made.
#[derive(Debug, Clone)]
pub struct Built {
    pub item: Item,
    /// The guest ranges whose DMA tags carry the packets the item replaces.
    /// These replace the call's write ranges: packet chains built once and
    /// relinked every frame are not written by the call, and a call may
    /// also build packets the item leaves to the GS path.
    pub claims: Vec<Range<u32>>,
    /// The meshes the item draws, loaded and sent once.
    pub meshes: Vec<MeshSource>,
}

/// Where a mesh's data is, by its key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshSource {
    pub key: MeshKey,
    /// A model group table, or a stage part's group table list.
    pub group: u32,
    pub kind: MeshKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeshKind {
    Model,
    /// A level part: `groups` tables at `group + i * 8 + wb * 4`.
    Stage { groups: u32, wb: u32 },
}

/// A loaded mesh.
#[derive(Debug, Clone)]
pub enum Mesh {
    Model(ModelMesh),
    Stage(StageMesh),
}

/// Bumped by [`resend_meshes`].
static RESEND: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Sends every mesh again as it is next drawn (render side only: the game
/// is untouched), so a texture replacer handed over mid-game (a character
/// model imported from F1) gets to swap in its meshes.
pub fn resend_meshes() {
    RESEND.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Loads a mesh named by [`Built::meshes`].
pub fn load_mesh(g: &mut dyn Guest, src: &MeshSource) -> Mesh {
    match src.kind {
        MeshKind::Model => Mesh::Model(model::load_mesh(g, src)),
        MeshKind::Stage { groups, wb } => Mesh::Stage(stage::load_mesh(g, src.group, groups, wb)),
    }
}

/// How a hook builds its item.
#[derive(Clone, Copy)]
pub enum Build {
    Pre(Builder),
    Post(PostBuilder),
}

/// Builders by retail address. Each phase of the plan adds its system's.
pub fn builder(addr: u32) -> Option<Builder> {
    BUILDERS.iter().find(|(a, _)| *a == addr).map(|(_, b)| *b)
}

const BUILDERS: &[(u32, Builder)] = &[(MOVIE_SET_IMAGE, movie_frame)];

/// `Cms_MovieSetImage(mstr, image, packet, base)`.
pub const MOVIE_SET_IMAGE: u32 = 0x30ec50;

/// The movie item for the field `Cms_MovieSetImage` uploads from `image`,
/// from the decoder's own picture (YCbCr planes, converted on the GPU).
pub fn movie_item(pic: &sor_platform::mpeg::HostPicture, image: u32) -> Option<Item> {
    use sor_native::items::{MovieFrame, MovieSource, MovieYuv, TargetKey};
    let (half, f) = pic.field_at(image)?;
    if f.width == 0 || f.height == 0 {
        return None;
    }
    let (w, h) = (pic.mb[0] * 16, (pic.mb[1] / 2) * 16);
    Some(Item::Movie(MovieFrame {
        width: w,
        height: h,
        rgba: Vec::new(),
        rect: [0.0, 32.0, w as f32, 32.0 + h as f32],
        target: TargetKey { fbp: 0, fbw: (w / 64).max(1), psm: 0, zbuf: None },
        yuv: Some(MovieYuv { width: f.width, height: f.height, y: f.y, chroma: f.chroma, cb: f.cb, cr: f.cr }),
        source: pic.movie.map(|(bank, index)| MovieSource { bank, index, picture: pic.number, half }),
    }))
}

/// Post-call builders by retail address (see [`PostBuilder`]).
pub fn post_builder(addr: u32) -> Option<PostBuilder> {
    POST_BUILDERS.iter().find(|(a, _)| *a == addr).map(|(_, b)| *b)
}

const POST_BUILDERS: &[(u32, PostBuilder)] =
    &[
    (0x1526f0, model::draw_entry), (0x223e30, stage::entry), (0x2e4960, post::apply_effect), (hud::DRAW, hud::entry),
    (0x3ba060, fx::particles),
    (0x384880, fx::blood),
    (fx::BLOOD_ENTRY, fx::blood_entry),
    (shadow::PLANNER_DRAW, shadow::planner),
    (shadow::PANEL_DRAW, shadow::panel),
    (shadow::SHADOWMAP_DRAW, shadow::shadowmap),
    (shadow::REFLECT_DRAW, shadow::reflect),
    (0x304740, water::surface_draw),
    (frame::DRAW_TO_DISP, frame::draw_to_disp),
];

/// A value a post-call builder needs from before the call (appended to its
/// arguments), by retail address.
/// `classWATER_SURFACE::frame_to_stencil_tag(this, p)` (0x3062d0).
pub const FRAME_TO_STENCIL: u32 = 0x3062d0;

/// Before `frame_to_stencil_tag` runs: where its packet starts
/// (`water::note_frame_copy`).
pub fn note_frame_copy(g: &mut dyn Guest, int: &[u64]) {
    water::note_frame_copy(g, int);
}

/// See [`post::note_area_fx`].
pub fn note_area_fx(g: &mut dyn Guest, wk: u32) {
    post::note_area_fx(g, wk);
}

pub fn pre_peek(g: &mut dyn Guest, addr: u32, slot: u32) -> Option<u64> {
    match addr {
        hud::DRAW => Some(hud::packet_start(g)),
        shadow::PLANNER_DRAW | shadow::PANEL_DRAW | shadow::SHADOWMAP_DRAW | shadow::REFLECT_DRAW => Some(shadow::packet_start(g)),
        post::APPLY_EFFECT => {
            post::note_area_fx(g, slot);
            Some(post::packet_start(g))
        }
        _ => None,
    }
}

/// `Cms_MovieSetImage(mstr, image, packet, base)` (0x30ec50): uploads the
/// decoded picture's macroblocks (RGBA32, 16x16, 1 KiB each, down each
/// column) to frame buffer 0 at y = 32. Per column only the first
/// `height / 2` macroblocks go up. The item is that same picture.
fn movie_frame(g: &mut dyn Guest, int: &[u64]) -> Option<Item> {
    use sor_native::items::{MovieFrame, TargetKey};
    let (mstr, image) = (*int.first()? as u32, *int.get(1)? as u32);
    // CMS_MOVIE_STREAM.CmsMoviePictureWidth / Height, in macroblocks.
    let mbw = g.read_u8(mstr.wrapping_add(0x12c)) as u32;
    let mbh = g.read_u8(mstr.wrapping_add(0x12d)) as u32;
    let rows = mbh / 2;
    if mbw == 0 || rows == 0 {
        return None;
    }
    let (w, h) = (mbw * 16, rows * 16);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for i in 0..mbw {
        // The game steps `rows` macroblocks, then half a column more.
        let column = image.wrapping_add(i * (rows * 0x400 + mbh * 0x400 / 2));
        for j in 0..rows {
            let mb = column.wrapping_add(j * 0x400);
            for y in 0..16 {
                for x in 0..16 {
                    let p = g.read_u32(mb + (y * 16 + x) * 4).to_le_bytes();
                    let o = (((j * 16 + y) * w + i * 16 + x) * 4) as usize;
                    rgba[o..o + 4].copy_from_slice(&p);
                }
            }
        }
    }
    Some(Item::Movie(MovieFrame {
        width: w,
        height: h,
        rgba,
        rect: [0.0, 32.0, w as f32, 32.0 + h as f32],
        target: TargetKey { fbp: 0, fbw: (w / 64).max(1), psm: 0, zbuf: None },
        yuv: None,
        source: None,
    }))
}

struct Active {
    hook: &'static Hook,
    /// Nested hooked calls inside this one (they write into its packets).
    depth: u32,
    writes: WriteRanges,
    item: Option<Item>,
    /// A post-call builder and the call's arguments.
    post: Option<(PostBuilder, Vec<u64>)>,
}

pub struct Capture {
    pub switches: Switches,
    /// Frames since capture started (the frame number in [`Owner`]).
    pub frame: u64,
    /// This frame's items so far.
    pub items: NativeFrame,
    /// This frame's claims so far.
    pub claims: Vec<(Owner, Vec<Range<u32>>)>,
    active: Option<Active>,
    /// Meshes already sent (in some frame's `uploads`).
    sent: HashSet<MeshKey>,
    /// [`RESEND`] when `sent` was last emptied.
    resend_seen: u32,
    pub seen: Seen,
    /// Ranges post-call builders claimed this frame, and in the last two
    /// frames (oldest first): part chains are persistent and double
    /// buffered, so a chain claimed two frames ago and not since goes back
    /// to the GS path (see [`sor_native::ownership::RELEASE`]).
    post_claims: Vec<Range<u32>>,
    post_history: std::collections::VecDeque<Vec<Range<u32>>>,
    /// `SOR_NATIVE_TRACE`: a line per post-call build (what was built and
    /// claimed), to see why a system draws nothing natively.
    trace: bool,
    /// Persistent bodies (`bodies`): kept dead enemies, render side only.
    bodies: bodies::Bodies,
    /// Cloth physics (`cloth`): simulated kilts and hems, render side only.
    cloth: cloth::ClothPass,
    /// Detailed crowd (`crowd`): 3D spectators on the near crowd cards.
    crowd: crowd::CrowdPass,
    /// Its other half: the crowds of streets and squares.
    street: street::StreetPass,
    /// The level as drawn, for the orbit camera.
    pub walls: camera_walls::CameraWalls,
    /// Whether player 1 stands under a roof (`walls`), and the area that
    /// was found in: looked up twice a second.
    roof: (u16, Option<bool>),
    /// This frame's model parts out of the picture, for the rays alone
    /// (`model::host_unseen`).
    unseen: Vec<sor_native::items::ModelDraw>,
    /// Claimed packet lines of this frame's and the last frame's items
    /// whose vertex data the front end skips (`elide_ok`): their `ref`
    /// payloads need not be captured (`sor_platform::hw::Elide`).
    elide: Vec<(u64, Range<u32>)>,
    elide_dirty: bool,
    /// The last frame a level or character was noted in `elide`.
    elide_scene: Option<u64>,
    /// How many of `elide` the capture has, while it is not dirty.
    elide_sent: usize,
}

/// Whether an item's packets carry vertex data the front end never reads:
/// levels, characters and shadow casters that name their own textures and
/// state (`sor_native::declared`). `SOR_DMA_ELIDE=0`: capture it all.
fn elide_ok(item: &sor_native::Item) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_DMA_ELIDE").map_or(true, |v| v != "0"))
        && elide_kind(item)
        && sor_native::declared::at_mark()
        && sor_native::declared::own_state(item)
        && sor_native::declared::textures(item).is_some()
}

/// Levels, characters and shadows take the textures the texture table
/// holds from it alone (`SOR_TEX_BY_ID=0`: also copied from PS2 memory).
fn tex_by_id() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_TEX_BY_ID").map_or(true, |v| v != "0"))
}

/// Item kinds whose packets the capture may leave out: levels, characters
/// and shadow casters; with `SOR_DMA_SKIP_MORE` (default on) also screen
/// effects, the HUD and 2D lists, and effects, whose native draws take
/// nothing from their packets (they keep no GS-path fallback).
fn elide_kind(item: &sor_native::Item) -> bool {
    use sor_native::Item;
    static MORE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    match item {
        Item::Models(_) | Item::Stage(_) | Item::Shadows(_) => true,
        Item::Post(_) | Item::Hud(_) | Item::Ui(_) | Item::Fx(_) => *MORE.get_or_init(|| std::env::var("SOR_DMA_SKIP_MORE").map_or(true, |v| v != "0")),
        _ => false,
    }
}

impl Capture {
    /// From `SOR_NATIVE`; `None` when every system is on the GS path.
    pub fn from_env() -> Option<Capture> {
        let switches = Switches::from_env();
        switches.any().then(|| Capture::new(switches))
    }

    pub fn new(switches: Switches) -> Capture {
        Capture {
            switches,
            frame: 0,
            items: NativeFrame::default(),
            claims: Vec::new(),
            active: None,
            sent: HashSet::new(),
            resend_seen: RESEND.load(std::sync::atomic::Ordering::Relaxed),
            seen: Seen::default(),
            post_claims: Vec::new(),
            post_history: std::collections::VecDeque::new(),
            trace: std::env::var_os("SOR_NATIVE_TRACE").is_some(),
            bodies: bodies::Bodies::default(),
            cloth: cloth::ClothPass::default(),
            crowd: crowd::CrowdPass::default(),
            street: street::StreetPass::default(),
            walls: Default::default(),
            roof: (0, None),
            unseen: Vec::new(),
            elide: Vec::new(),
            elide_dirty: false,
            elide_scene: None,
            elide_sent: 0,
        }
    }

    /// Brings `sor_platform::hw::Elide` up to date: the lines noted since
    /// the last call, or all of them after some were taken away.
    pub fn send_elide(&mut self, to: &mut sor_platform::hw::Elide) {
        if std::mem::take(&mut self.elide_dirty) {
            to.set(self.elide.iter().map(|(_, r)| (r.start, r.end)));
        } else if self.elide_sent < self.elide.len() {
            to.add(self.elide[self.elide_sent..].iter().map(|(_, r)| (r.start, r.end)));
        }
        self.elide_sent = self.elide.len();
    }

    /// After a snapshot load or a rewind: the lines noted so far belong to
    /// the run being replaced; the loaded memory holds other packets there.
    pub fn forget_elide(&mut self) {
        self.elide.clear();
        self.elide_scene = None;
        self.elide_dirty = true;
    }

    /// Whether levels and characters draw natively with textures from the
    /// table (their vertex lines are left out, see [`elide_ok`]): the
    /// GS-memory copies of the area's textures then have no reader.
    pub fn textures_native(&self) -> bool {
        self.elide_scene.is_some_and(|f| f + 1 >= self.frame)
            && self.switches.get(sor_native::System::Model) != Mode::Gs
            && self.switches.get(sor_native::System::Stage) != Mode::Gs
    }

    fn note_elide(&mut self, item: &sor_native::Item, ranges: &[Range<u32>]) {
        if elide_ok(item) && !ranges.is_empty() {
            if matches!(item, sor_native::Item::Models(_) | sor_native::Item::Stage(_) | sor_native::Item::Shadows(_)) {
                self.elide_scene = Some(self.frame);
            }
            self.elide.extend(ranges.iter().map(|r| (self.frame, r.clone())));
        }
    }

    /// Whether writes are being recorded now.
    pub fn recording(&self) -> bool {
        self.active.is_some()
    }

    #[inline]
    pub fn record(&mut self, addr: u32, len: u32) {
        if let Some(a) = self.active.as_mut() {
            a.writes.record(addr, len);
        }
    }

    /// The hook to run for a call to `addr`, if any: an item hook of a
    /// system that is on, with a builder, not inside another hooked call.
    pub fn wants(&mut self, addr: u32) -> Option<(&'static Hook, Builder)> {
        match self.wants_any(addr)? {
            (h, Build::Pre(b)) => Some((h, b)),
            (_, Build::Post(_)) => None,
        }
    }

    /// `SOR_NATIVE_TRACE` output for one post-call build.
    pub fn trace_built(&self, addr: u32, int: &[u64], built: Option<&Built>, uploads: usize) {
        if !self.trace {
            return;
        }
        let this = int.first().copied().unwrap_or(0) as u32;
        match built {
            None => eprintln!("native trace f{} {addr:#x} this={this:#x}: nothing native", self.frame),
            Some(b) => {
                let draws = match &b.item {
                    Item::Models(m) => m.draws.len(),
                    Item::Stage(s) => s.draws.len(),
                    Item::Post(p) => {
                        eprintln!("native trace f{} post effect {:?}", self.frame, p.effect);
                        1
                    }
                    Item::Ui(u) => u.ops.len(),
                    Item::Hud(h) => h.recs.len(),
                    Item::Shadows(s) => s.casters.len(),
                    _ => 1,
                };
                let bytes: u32 = b.claims.iter().map(|r| r.end - r.start).sum();
                eprintln!(
                    "native trace f{} {addr:#x} this={this:#x}: {draws} draws, {} claims ({bytes} bytes), {uploads} new meshes",
                    self.frame,
                    b.claims.len()
                );
            }
        }
    }

    /// Notes calls builders need to know about (see [`Seen`]). Reads
    /// nothing from the guest. Only calls to [`OBSERVED`] and hooked
    /// functions come here.
    pub fn observe(&mut self, addr: u32, int: &[u64]) {
        self.seen.frame = self.frame;
        self.seen.water_native = self.switches.get(sor_native::System::Water) != Mode::Gs;
        match addr {
            MODEL_DRAW_ENTRY => {
                if self.active.is_none() {
                    model::clear_scis();
                }
                if let Some(&this) = int.first() {
                    let frame = self.frame;
                    self.seen.models.insert(this as u32, frame);
                    if self.seen.models.len() > 4096 {
                        self.seen.models.retain(|_, f| *f + 2 >= frame);
                    }
                }
            }
            SCR_MIRROR_ENTRY => {
                if let Some(&this) = int.first() {
                    self.seen.mirrored.insert(this as u32);
                }
                stage::note_mirror(int);
            }
            OT_SEMI_ENTRY | OT_SEMI_ENTRY_PRIM => {
                if self.active.as_ref().is_some_and(|a| a.hook.addr == MODEL_DRAW_ENTRY) {
                    if let (Some(&start), Some(&end)) = (int.get(1), int.get(2)) {
                        model::note_entry(start as u32, end as u32);
                    }
                }
            }
            SCREFC_MODULE => post::note_module(int),
            stage::MAKE_SCIS => {
                if self.active.as_ref().is_some_and(|a| a.hook.addr == 0x223e30) {
                    stage::note_scis(int);
                } else if self.active.as_ref().is_some_and(|a| a.hook.addr == MODEL_DRAW_ENTRY) {
                    model::note_scis(int);
                }
            }
            SHADOW_OBJ_DRAW | SHADOW_SCR_DRAW => {
                // Inside a native planar shadow pass the pass is claimed
                // whole, its calls into the parts' chains with it: the parts
                // can be native.
                if self.active.as_ref().is_some_and(|a| a.hook.addr == shadow::PLANNER_DRAW
                    || (a.hook.addr == shadow::REFLECT_DRAW && shadow::reflect_native())
                    || (a.hook.addr == shadow::SHADOWMAP_DRAW && sor_native::items::shadow_quality() > 0))
                {
                    return;
                }
                if let (Some(&model), Some(&part)) = (int.get(2), int.get(3)) {
                    self.seen.shadowed.insert((model as u32, part as u32));
                }
            }
            _ => {}
        }
    }

    /// As [`Capture::wants`], for both kinds of builder.
    pub fn wants_any(&mut self, addr: u32) -> Option<(&'static Hook, Build)> {
        if let Some(a) = self.active.as_mut() {
            if hooks::lookup(addr).is_some() {
                a.depth += 1;
            }
            return None;
        }
        let h = hooks::lookup(addr)?;
        if h.role != Role::Item || self.switches.get(h.system) == Mode::Gs {
            return None;
        }
        if let Some(b) = builder(addr) {
            return Some((h, Build::Pre(b)));
        }
        Some((h, Build::Post(post_builder(addr)?)))
    }

    pub fn begin(&mut self, hook: &'static Hook, item: Option<Item>) {
        self.active = Some(Active { hook, depth: 0, writes: WriteRanges::default(), item, post: None });
    }

    /// Starts a hooked call whose item is built after it returns.
    pub fn begin_post(&mut self, hook: &'static Hook, post: PostBuilder, int: &[u64]) {
        self.active = Some(Active {
            hook,
            depth: 0,
            writes: WriteRanges::default(),
            item: None,
            post: Some((post, int.to_vec())),
        });
    }

    /// The post-call builder to run now, when the return from `addr` ends
    /// the active hooked call and it has one.
    /// The system of the hooked call being captured.
    pub fn active_system(&self) -> Option<sor_native::System> {
        self.active.as_ref().map(|a| a.hook.system)
    }

    pub fn post_due(&self, addr: u32) -> Option<(PostBuilder, Vec<u64>)> {
        let a = self.active.as_ref()?;
        if a.hook.addr != addr || a.depth > 0 {
            return None;
        }
        a.post.clone()
    }

    /// Of `meshes`, those not sent yet (now counted as sent).
    pub fn unsent(&mut self, meshes: &[MeshSource]) -> Vec<MeshSource> {
        let g = RESEND.load(std::sync::atomic::Ordering::Relaxed);
        if g != self.resend_seen {
            self.resend_seen = g;
            self.sent.clear();
        }
        meshes.iter().filter(|m| self.sent.insert(m.key)).copied().collect()
    }

    /// Ends a hooked call that has a post-call builder, with what it built
    /// and the meshes loaded for it (see [`Capture::end`]).
    pub fn end_built(
        &mut self,
        addr: u32,
        dma_writes: Vec<(u32, u32)>,
        built: Option<Built>,
        uploads: Vec<(MeshKey, Mesh)>,
        area: u16,
    ) {
        if self.post_due(addr).is_none() {
            return self.end(addr, dma_writes);
        }
        let Some(a) = self.active.take() else { return };
        for (k, m) in uploads {
            match m {
                Mesh::Model(m) => {
                    self.cloth.note_mesh(k, &m);
                    self.items.uploads.push((k, m))
                }
                Mesh::Stage(m) => {
                    self.walls.note_mesh(k, &m);
                    self.crowd.note_stage(k, &m);
                    self.street.note_stage(k, &m);
                    self.items.stage_uploads.push((k, m))
                }
            }
        }
        for b in built.into_iter().chain(fx::take_more()).chain(water::take_more()) {
            if let Item::Models(m) = &b.item {
                if m.draws.first().is_some_and(|d| d.part.part & sor_native::items::MODEL_UNSEEN != 0) {
                    self.unseen.extend(m.draws.iter().cloned());
                    continue;
                }
            }
            if let Item::Stage(set) = &b.item {
                self.walls.note_drawn(set, area);
            }
            self.note_elide(&b.item, &b.claims);
            let anchor = self.items.push(a.hook.system, a.hook.addr, b.item);
            self.post_claims.extend(b.claims.iter().cloned());
            self.claims.push((Owner { frame: self.frame, anchor }, b.claims));
        }
    }

    /// After a call to `addr` returns; `dma_writes` are guest ranges DMA
    /// wrote during it (packets copied out of scratchpad).
    pub fn end(&mut self, addr: u32, dma_writes: Vec<(u32, u32)>) {
        let Some(a) = self.active.as_mut() else { return };
        if a.hook.addr != addr || a.depth > 0 {
            if hooks::lookup(addr).is_some() {
                a.depth = a.depth.saturating_sub(1);
            }
            return;
        }
        let Some(mut a) = self.active.take() else { return };
        for (at, len) in dma_writes {
            a.writes.record(at, len);
        }
        if let Some(item) = a.item {
            let ranges = a.writes.finish();
            self.note_elide(&item, &ranges);
            let anchor = self.items.push(a.hook.system, a.hook.addr, item);
            self.claims.push((Owner { frame: self.frame, anchor }, ranges));
        }
    }

    /// Starts the cloth of the models built so far on other cores (see
    /// [`cloth::ClothPass::ahead`]).
    pub fn cloth_ahead(&mut self, ram: &crate::mem::Ram) {
        self.cloth.ahead(&self.items, ram);
    }

    /// Persistent bodies: keeps dead enemies' last poses in this frame's
    /// items (reads RAM directly; see `bodies`). Call before
    /// [`Capture::take_frame`].
    pub fn keep_bodies(&mut self, ram: &crate::mem::Ram) {
        if self.switches.any() {
            // Cloth first, so kept bodies keep their simulated clothes.
            use crate::slow_parts::time;
            time("cloth", || self.cloth.apply(&mut self.items, ram));
            time("bodies", || self.bodies.apply(&mut self.items, ram));
            time("crowd", || {
                self.crowd.apply(&mut self.items, ram);
                self.street.apply(&mut self.items, ram, lights::area(ram));
            });
            // Last: the passes above go by what the picture shows.
            model::host_unseen(&mut self.items, std::mem::take(&mut self.unseen), ram);
            if lights::enabled() {
                let log = env_set!("SOR_LIGHTS_LOG") && self.frame % 120 == 0;
                self.items.lights = time("lights", || lights::read(ram, log));
            }
            self.items.area = lights::area(ram);
            let (area, known) = self.roof;
            if area != self.items.area || known.is_none() || self.frame % 30 == 0 {
                let roof = lights::players(ram).next().and_then(|p| self.walls.roofed(self.items.area, p));
                self.roof = (self.items.area, roof);
            }
            self.items.roof = self.roof.1;
            if blood::enabled() {
                self.items.blood = time("blood", || blood::read(ram));
            }
            if sand::enabled() {
                self.items.sand = time("sand", || sand::read(ram));
            }
        }
    }

    /// Ends a frame: its items and claims, for the front end and renderer.
    pub fn take_frame(&mut self, vsync: u64) -> (NativeFrame, Vec<(Owner, Vec<Range<u32>>)>) {
        let mut f = std::mem::take(&mut self.items);
        f.vsync = vsync;
        f.frame = self.frame;
        f.area_fx = sor_native::areafx::take();
        if sor_native::textab::enabled() {
            f.tex_table = Some(sor_native::textab::current());
        }
        let mut claims = std::mem::take(&mut self.claims);
        let cur = std::mem::take(&mut self.post_claims);
        if self.post_history.len() == 2 {
            let old = self.post_history.pop_front().unwrap_or_default();
            let mut keep = cur.clone();
            keep.extend(self.post_history.iter().flatten().cloned());
            let gone = subtract(&old, &keep);
            if !gone.is_empty() {
                claims.push((Owner { frame: self.frame, anchor: sor_native::ownership::RELEASE }, gone));
            }
        }
        self.post_history.push_back(cur);
        if sor_native::declared::enabled() {
            // Items that name their own textures: their data skips VU1 and
            // the GS model (`sor_native::declared`).
            // Textures the table holds are looked up there by the
            // renderer: the GS stage need not copy them out of PS2 memory
            // (`SOR_TEX_BY_ID=0`: it still does).
            let table = f.tex_table.clone().filter(|_| tex_by_id());
            f.table_only = table.is_some();
            for (i, e) in f.entries.iter().enumerate() {
                if let Some(mut t) = sor_native::declared::textures(&e.item) {
                    if let (Some(tab), true) = (&table, matches!(e.item, Item::Models(_) | Item::Stage(_) | Item::Shadows(_))) {
                        t.retain(|&x| tab.get(x).is_none());
                    }
                    sor_native::declared::put(f.frame, i as u32, &e.item, t);
                }
            }
            sor_native::declared::retire_before(f.frame.saturating_sub(16));
        }
        // This frame's packets may go out during the next one: keep its
        // lines one more frame (packet buffers alternate between frames).
        let before = self.elide.len();
        let keep_from = self.frame;
        self.elide.retain(|(f, _)| *f >= keep_from);
        self.elide_dirty |= self.elide.len() != before;
        self.frame += 1;
        (f, claims)
    }
}

/// Parts of `from` that no range of `minus` covers: each range of `from`
/// in turn, its uncovered parts in address order.
///
/// Sorts and merges `minus` once and walks it, instead of splitting every
/// piece against every range (that cost ~7% of a gameplay tick with
/// thousands of post-effect claims). Covers the same addresses as the
/// split-by-split version (`subtract_slow` in the tests); an empty range of
/// `from` is kept unless a non-empty range of `minus` strictly contains it,
/// as before.
fn subtract(from: &[Range<u32>], minus: &[Range<u32>]) -> Vec<Range<u32>> {
    let mut sorted: Vec<Range<u32>> = minus.iter().filter(|m| m.start < m.end).cloned().collect();
    sorted.sort_unstable_by_key(|m| m.start);
    let mut merged: Vec<Range<u32>> = Vec::with_capacity(sorted.len());
    for m in &sorted {
        match merged.last_mut() {
            Some(l) if m.start <= l.end => l.end = l.end.max(m.end),
            _ => merged.push(m.clone()),
        }
    }
    let mut out = Vec::new();
    for r in from {
        if r.start >= r.end {
            if !sorted.iter().any(|m| m.start < r.start && r.start < m.end) {
                out.push(r.clone());
            }
            continue;
        }
        let mut at = r.start;
        let mut i = merged.partition_point(|m| m.end <= at);
        loop {
            match merged.get(i) {
                Some(m) if m.start < r.end => {
                    if at < m.start {
                        out.push(at..m.start);
                    }
                    at = at.max(m.end);
                    i += 1;
                    if at >= r.end {
                        break;
                    }
                }
                _ => {
                    out.push(at..r.end);
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod release_tests {
    use super::subtract;

    use std::ops::Range;

    #[test]
    fn subtract_keeps_uncovered_pieces() {
        assert_eq!(subtract(&[0x100..0x200, 0x300..0x310], &[0x140..0x150, 0x300..0x400]), vec![0x100..0x140, 0x150..0x200]);
    }

    /// The original split-every-piece version.
    fn subtract_slow(from: &[Range<u32>], minus: &[Range<u32>]) -> Vec<Range<u32>> {
        let mut out = Vec::new();
        for r in from {
            let mut pieces = vec![r.clone()];
            for m in minus {
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| {
                        if m.end <= p.start || p.end <= m.start {
                            vec![p]
                        } else {
                            let mut v = Vec::new();
                            if p.start < m.start {
                                v.push(p.start..m.start);
                            }
                            if m.end < p.end {
                                v.push(m.end..p.end);
                            }
                            v
                        }
                    })
                    .collect();
            }
            out.extend(pieces);
        }
        out
    }

    /// Joins touching pieces (the slow version can split a range at an
    /// empty `minus` range without a gap).
    fn joined(v: Vec<Range<u32>>) -> Vec<Range<u32>> {
        let mut out: Vec<Range<u32>> = Vec::new();
        for r in v {
            match out.last_mut() {
                Some(l) if l.end == r.start && r.start < r.end && l.start < l.end => l.end = r.end,
                _ => out.push(r),
            }
        }
        out
    }

    #[test]
    fn subtract_matches_the_slow_version() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut rnd = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as u32
        };
        for _ in 0..20_000 {
            let mut ranges = |count: u32| -> Vec<Range<u32>> {
                (0..rnd(count))
                    .map(|_| {
                        let a = rnd(200);
                        a..a + rnd(40)
                    })
                    .collect()
            };
            let from = ranges(6);
            let minus = ranges(10);
            // Per range of `from`, compare (pieces of different ranges of
            // `from` may touch and must not be joined).
            for r in &from {
                let one = std::slice::from_ref(r);
                assert_eq!(subtract(one, &minus), joined(subtract_slow(one, &minus)), "{r:?} - {minus:?}");
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use sor_native::items::*;
    use sor_native::System;

    fn sprites() -> Item {
        Item::Sprites(SpriteBatch {
            layer: Layer::Ui,
            sprites: vec![],
            tex_size: [0, 0],
            material: Material::default(),
            target: TargetKey { fbp: 0, fbw: 10, psm: 0, zbuf: None },
        })
    }

    #[test]
    fn off_systems_and_unbuilt_hooks_do_nothing() {
        let mut c = Capture::new(Switches::default());
        assert!(c.wants(0x137850).is_none());
        let mut on = Switches::default();
        on.set(System::Hud, Mode::Shadow);
        let mut c = Capture::new(on);
        // No builder registered yet for PRIM_OT::draw.
        assert!(c.wants(0x137850).is_none());
        assert!(!c.recording());
    }

    #[test]
    fn a_hooked_call_claims_what_it_and_its_nested_calls_wrote() {
        let mut on = Switches::default();
        on.set(System::Hud, Mode::Shadow);
        let mut c = Capture::new(on);
        let h = hooks::lookup(0x137850).unwrap();
        c.begin(h, Some(sprites()));
        c.record(0x1000, 16);
        assert!(c.wants(0x133960).is_none()); // nested PRIM_OT::draw_tag_make
        c.record(0x1010, 16);
        c.end(0x133960, vec![]);
        assert!(c.recording());
        c.end(0x137850, vec![(0x8000, 32)]);
        assert!(!c.recording());
        let (f, claims) = c.take_frame(9);
        assert_eq!(f.entries.len(), 1);
        assert_eq!(f.vsync, 9);
        assert_eq!(claims[0].1, vec![0x1000..0x1020, 0x8000..0x8020]);
        assert_eq!(c.frame, 1);
    }
}

/// Gives every model and level draw of a finished frame the scene camera
/// as it stands at the frame's end.
///
/// The builders run inside `draw_entry`, but the game moves the camera
/// later in the frame, and the GS path's VU1 programs see the camera only
/// when the packets are kicked, so a camera read at draw time lags the
/// GS path's by a frame on fast moves (characters drawn 2-10 pixels off).
/// The read goes straight to RAM, not through the guest bus, so it changes
/// nothing the game sees.
pub fn late_camera(frame: &mut NativeFrame, ram: &mut crate::mem::Ram) {
    let mut mat = |at: u32| {
        let mut m = [[0.0f32; 4]; 4];
        for (c, col) in m.iter_mut().enumerate() {
            for (r, v) in col.iter_mut().enumerate() {
                *v = f32::from_le_bytes(ram.read_n::<4>(at + c as u32 * 16 + r as u32 * 4));
            }
        }
        m
    };
    let (wc, ws) = (mat(model::SCENE_WC), mat(model::SCENE_WS));
    if env_set!("SOR_CAMERA_LOG") {
        eprintln!("camera f{} ws {ws:?}", frame.frame);
    }
    for e in frame.entries.iter_mut() {
        match &mut e.item {
            // A floor reflection (`shadow::reflect`) keeps its mirrored
            // camera.
            Item::Models(set) if set.instance & 0x8000_0000 != 0 => {}
            Item::Models(set) => {
                for d in set.draws.iter_mut() {
                    d.camera.wc = wc;
                    d.camera.ws = ws;
                }
            }
            // The water's planar reflection (`stage::mirror_entry`) has its
            // own mirrored camera, sent in its packet.
            // A moving stage part (`stage::entry`, instance bit 30) keeps
            // the matrices its packet sent.
            Item::Stage(set) if set.instance & 0xc000_0000 != 0 => {}
            Item::Stage(set) => {
                for d in set.draws.iter_mut() {
                    d.camera.wc = wc;
                    d.camera.ws = ws;
                }
            }
            Item::Fx(set) => {
                for d in set.draws.iter_mut() {
                    let c = d.camera_mut();
                    c.wc = wc;
                    c.ws = ws;
                }
            }
            // The shadow pass sends its own flattened camera in its packet
            // (`set_matrix`), so the GS path draws shadows with the camera
            // as it was at draw time: no late camera for them.
            Item::Water(set) => {
                set.draw.camera.wc = wc;
                set.draw.camera.ws = ws;
            }
            _ => {}
        }
    }
}
