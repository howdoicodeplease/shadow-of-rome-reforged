//! Detailed arena crowd (F1 > Display > "Detailed crowd", display.ini
//! `detailed_crowd`). Render side only: the game's RAM is never written
//! (reads go straight to RAM), so it plays exactly the same either way.
//!
//! The arena stands are covered by about 250 upright cards, each showing
//! the whole of one 256x128 picture of 14 people (a 4-bit texture). This
//! finds those cards in the level's meshes and draws 3D spectators on
//! every one in view in their place (all cards are cut out of a copy of
//! the level mesh, so flat and 3D people never mix). The people of one
//! card are one mesh and one draw (near cards full detail, far ones the
//! game's low-detail models, re-posed every other frame). The spectators
//! are the game's own townsfolk models (`sor_extract::crowd`, loaded once
//! in the background by the loader the front end gives [`set_loader`]),
//! posed by `sor_native::crowd::pose`: they sway and look around, and
//! cheer, pump their fists or clap as the arena's crowd meter fills.
//!
//! The spectators are ordinary skinned model draws (no ray tracing, no
//! effects) appended to a model set
//! of the frame (the first lit character's, whose target they share; the
//! light is the arena's own), with their own meshes and textures sent with the
//! frame (`NativeFrame::uploads`, `NativeFrame::textures`).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use sor_native::crowd::{self as cr, Assets, Card, Mood, Rig};
use sor_native::items::{Blend, DepthTest, Filter, Mat4, Material, MeshKey, ModelDraw, ModelProgram, PartKey, StageMesh, TexFunc, TexRef};
use sor_native::{Item, NativeFrame};
use sor_native::frame::mesh_forget;

use crate::mem::{Ram, RAM_SIZE};

static MODE: AtomicU32 = AtomicU32::new(u32::MAX);

/// Turns the detailed crowd on or off.
pub fn set_enabled(on: bool) {
    MODE.store(on as u32, Ordering::Relaxed);
}

/// [`set_enabled`], else `SOR_CROWD` (1/on), else off.
pub fn enabled() -> bool {
    match MODE.load(Ordering::Relaxed) {
        u32::MAX => {
            let on = std::env::var("SOR_CROWD").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "yes" | "true"));
            MODE.store(on as u32, Ordering::Relaxed);
            on
        }
        n => n != 0,
    }
}

type Loader = Box<dyn FnOnce() -> Assets + Send>;

static LOADER: Mutex<Option<Loader>> = Mutex::new(None);

/// How to load the spectator models (run once, on a thread of its own,
/// the first time crowd cards are seen with the crowd on).
pub fn set_loader(f: impl FnOnce() -> Assets + Send + 'static) {
    if let Ok(mut l) = LOADER.lock() {
        *l = Some(Box::new(f));
    }
}

fn rd32(ram: &Ram, addr: u32) -> u32 {
    let a = (addr & 0x1fff_ffff) as usize;
    if a < 0x1000 || a + 4 > RAM_SIZE {
        return 0;
    }
    u32::from_le_bytes(ram.main[a..a + 4].try_into().unwrap())
}

/// `classAUDIENCE` (the crowd meter; see docs in `crowd-meter`).
const AUDIENCE: u32 = 0x4fe920;
/// `Global::Area_no` (hex-named areas; the stage is `area >> 4`).
const AREA_NO: u32 = 0x4be200 + 0xe8;
/// Stages whose crowd cards are spectators: the Colosseum (stage 7, where
/// the crowd picture comes from).
const ARENA_STAGES: [u32; 1] = [0x7];

/// Spectator meshes' keys (no guest address is this high).
const PERSON_ADDR: u32 = 0xc20d_0000;
const PERSON_GEN: u32 = 0xc20d_c20d;

/// How a spectator is drawn: solid. The first drawn character's material
/// used to be taken, so the crowd was cut out, or blended, as that one was.
const PERSON_MATERIAL: Material = Material {
    texture: None,
    filter: Filter::Linear,
    tfx: TexFunc::Modulate,
    tcc: false,
    blend: Blend::Opaque,
    depth_test: DepthTest::GreaterEqual,
    depth_write: true,
    alpha_ref: None,
    fog: None,
    repeat: true,
    alpha_fail: false,
};
/// Level meshes with their near cards flattened.
const FLAT_ADDR: u32 = 0xc20e_0000;
const FLAT_GEN: u32 = 0xc20e_c20e;

/// Tuning.
mod tune {
    /// Cards drawn as 3D spectators (`SOR_CROWD_CARDS` overrides; 0 =
    /// every card, the default: a mix of flat and 3D people looks worse
    /// than either).
    pub const CARDS: usize = 0;
    /// Cards up to this rank get the full-detail models (robes and togas
    /// too); the rest the game's low-detail townsfolk.
    pub const NEAR: usize = 24;
    /// People are made only for cards within this many GS pixels of the
    /// screen centre (the cards further out are cut but nobody sees them).
    pub const VIEW_X: f32 = 760.0;
    pub const VIEW_Y: f32 = 420.0;
    /// People in the back row stand this far behind the front row, in
    /// spectator heights.
    pub const ROW: f32 = 0.22;
    /// A card already chosen stays while it ranks within this many times
    /// `CARDS` (no flicker as the camera moves).
    pub const KEEP: f32 = 1.3;
    /// Spectator height: the card's height times this, within limits.
    pub const HEIGHT_OF_CARD: f32 = 0.68;
    pub const MIN_HEIGHT: f32 = 140.0;
    pub const MAX_HEIGHT: f32 = 185.0;
    /// Space per spectator along a card, in spectator heights.
    pub const SPACING: f32 = 0.25;
    /// Send meshes and textures again this often (frames), for replays.
    pub const RESEND: u64 = 600;
    /// Card meshes sent a frame on entering the arena (the first send,
    /// `resend_spread`): about 0.8 ms of render-thread uploads each.
    pub const FIRST_SEND: usize = 8;
    /// Cards posed by one core at a time (about 20 people).
    pub const SHARE: usize = 4;
}

/// The crowd picture's format: `TEX0` TW 8, TH 7 (256x128), PSM 0x14 (T4).
fn is_crowd_texture(tex0: u64) -> bool {
    let psm = (tex0 >> 20) & 0x3f;
    let tw = (tex0 >> 26) & 0xf;
    let th = (tex0 >> 30) & 0xf;
    psm == 0x14 && tw == 8 && th == 7
}

/// Loaded spectators: each with its rig and mesh keys.
struct Ready {
    people: Vec<(cr::Person, Rig)>,
    /// Shared with the frames that send them (the picture of all the people
    /// is several MB: no copy on the game thread).
    textures: Vec<Arc<cr::Texture>>,
}

enum Load {
    Idle,
    Loading(Arc<Mutex<Option<Assets>>>),
    Ready(Arc<Ready>),
    Failed,
}

/// One card seen this frame.
#[derive(Clone, Copy)]
struct Seen {
    /// Level mesh, texture group and the card's first vertex: who the
    /// card is.
    mesh: MeshKey,
    group: usize,
    first: u32,
    base: [f32; 3],
    along: [f32; 3],
    width: f32,
    height: f32,
}

impl Seen {
    fn seed(&self) -> u32 {
        cr::hash(self.mesh.addr ^ self.first.wrapping_mul(0x9e37_79b9))
    }

    /// The `j`th person's own seed.
    fn person_seed(&self, j: usize) -> u32 {
        cr::hash(self.seed() ^ (j as u32).wrapping_mul(0x85eb_ca6b))
    }

    fn person_height(&self) -> f32 {
        (self.height * tune::HEIGHT_OF_CARD).clamp(tune::MIN_HEIGHT, tune::MAX_HEIGHT)
    }
}

/// What every spectator's pose depends on this frame.
#[derive(Clone, Copy)]
struct Show {
    /// The arena's middle (they face it).
    centre: [f32; 3],
    /// How loud the crowd is, 0..1.
    roar: f32,
    /// Seconds since the start.
    t: f32,
}

/// The joints of the people of one card (`picks`), one after another.
fn pose_card(ready: &Ready, show: &Show, s: &Seen, picks: &[usize]) -> Vec<Mat4> {
    let count = picks.len();
    let ph = s.person_height();
    let mut joints = Vec::with_capacity(picks.iter().map(|&k| ready.people[k].0.bind.len()).sum());
    for (j, &pick) in picks.iter().enumerate() {
        let seed = s.person_seed(j);
        let (p, rig) = &ready.people[pick];
        let along = -0.5 * s.width + (j as f32 + 0.5 + (cr::unit(seed ^ 1) - 0.5) * 0.4) * s.width / count as f32;
        // Two rows, as the picture has: every other person a step
        // back from the arena.
        let to = [show.centre[0] - s.base[0], show.centre[2] - s.base[2]];
        let tl = (to[0] * to[0] + to[1] * to[1]).sqrt().max(1e-3);
        let back = if j % 2 == 1 { tune::ROW * ph } else { 0.0 };
        let pos = [s.base[0] + s.along[0] * along - to[0] / tl * back, s.base[1], s.base[2] + s.along[2] * along - to[1] / tl * back];
        // Face the arena, give or take.
        let to = [show.centre[0] - pos[0], show.centre[2] - pos[2]];
        let yaw = to[0].atan2(to[1]) + (cr::unit(seed ^ 2) - 0.5) * 0.7;
        let size = ph * (0.92 + 0.16 * cr::unit(seed ^ 3)) / (p.max_y - p.min_y).max(1.0);
        let place = cr::mul(&cr::mul(&cr::translate(pos), &cr::rot(1, yaw)), &cr::mul(&cr::scale(size), &cr::translate([0.0, -p.min_y, 0.0])));
        // Each person cheers or not (half-raised arms look like a
        // T-pose), for spells of 3-6 s: the fuller the meter, the
        // more of them; a short blend between spells.
        let temper = 0.6 + 0.6 * cr::unit(seed ^ 4);
        let want = (show.roar * temper).min(1.0);
        let spell = 3.0 + 3.0 * cr::unit(seed ^ 7);
        let tt = show.t + spell * cr::unit(seed ^ 8);
        let k = (tt / spell).floor() as u32;
        let on = |k: u32| if cr::unit(seed ^ k.wrapping_mul(0x2545_f491)) < want { 1.0f32 } else { 0.0 };
        let blend = ((tt - k as f32 * spell) / 0.5).clamp(0.0, 1.0);
        let blend = blend * blend * (3.0 - 2.0 * blend);
        let cheer = on(k.wrapping_sub(1)) + (on(k) - on(k.wrapping_sub(1))) * blend;
        let mood = Mood { t: show.t + 10.0 * cr::unit(seed ^ 5), cheer, style: cr::unit(seed ^ 6) };
        cr::pose_onto(p, rig, mood, &place, &mut joints);
    }
    joints
}

/// One card's joints this frame: posed anew, or its last pose again.
enum Todo {
    Pose(Seen, Vec<usize>),
    Copy(Arc<Vec<Mat4>>),
}

/// A card's joints: the frame's own and the ones kept for the next frame.
struct Posed {
    joints: Vec<Mat4>,
    keep: Arc<Vec<Mat4>>,
}

impl Todo {
    fn run(&self, ready: &Ready, show: &Show) -> Posed {
        let keep = match self {
            Todo::Pose(s, picks) => Arc::new(pose_card(ready, show, s, picks)),
            Todo::Copy(last) => Arc::clone(last),
        };
        Posed { joints: (*keep).clone(), keep }
    }
}

/// A level mesh's flattened copy.
struct Flat {
    key: MeshKey,
    cards: Vec<(usize, u32)>,
}

pub struct CrowdPass {
    /// Level meshes as sent (cards are found in them), with the frame they
    /// were last drawn in.
    stage: HashMap<MeshKey, (Arc<StageMesh>, u64)>,
    /// Those of the arena, kept for good: a level mesh is sent once, not
    /// again on a later visit (the stands stayed flat after 20 s away).
    keep: HashSet<MeshKey>,
    /// Whether the last frame was in the arena, and since when.
    inside: bool,
    since: u64,
    cards: HashMap<(MeshKey, usize), Arc<Vec<Card>>>,
    load: Load,
    /// Frame the meshes and textures were last sent in.
    sent: Option<u64>,
    chosen: Vec<(MeshKey, u32)>,
    flats: HashMap<MeshKey, Flat>,
    next_flat: u32,
    frame: u64,
    trace: bool,
    /// Seconds spent (trace), and of them posing and making draws.
    cost: f64,
    pose_cost: f64,
    /// Each card's people as one mesh (one draw per card), by card.
    card_meshes: HashMap<(MeshKey, u32), CardMesh>,
    next_card: u32,
    /// Card meshes sent since the last resend.
    card_sent: HashSet<MeshKey>,
    /// Every card mesh in view went out once since entering the arena (the
    /// first send, a few a frame): until then the stands keep their flat
    /// cards and no spectator is drawn.
    warmed: bool,
    /// Every card's world base once seen: the arena centre is their
    /// middle (from the cards drawn this frame alone it moved with the
    /// camera, and the people turned and slid with it).
    bases: BTreeMap<(MeshKey, u32), [f32; 3]>,
    /// Keys of card meshes no longer drawn, with the frame they were let
    /// go: reused only after `KEY_REST` frames.
    free_keys: VecDeque<(MeshKey, u64)>,
    /// Meshes let go this frame, for `NativeFrame::forget` (the renderer
    /// frees them once no frame it keeps draws them).
    gone: Vec<MeshKey>,
    /// Picture formats (`TEX0`) of the stands' crowd groups: a group with
    /// fewer cards (a front row) counts when its picture is one of them.
    crowd_tex: HashSet<u64>,
}

/// Sends the resend's meshes and textures a few a frame over the whole
/// [`tune::RESEND`] window instead of all in one frame (that frame cost the
/// game thread 15-30 ms and the render thread 130 ms of uploads every 10 s
/// in the arena, Dec 22). Each still goes out once per window, so a
/// recording or replay starting mid-way has them as before. The first send
/// in the arena is spread too ([`tune::FIRST_SEND`] card meshes a frame,
/// the stands keep their flat cards until all are out: it cost the render
/// thread 150 ms in one frame after a load).
/// `SOR_CROWD_RESEND_SPREAD=0`: all at once (the old way).
fn resend_spread() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_CROWD_RESEND_SPREAD").map_or(true, |v| v.trim() != "0"))
}

/// The frame of the [`tune::RESEND`] window (`now % RESEND`) item `i` of `n`
/// goes out in: spread evenly over the window.
fn texture_slot(i: usize, n: usize) -> u64 {
    (i as u64 * tune::RESEND) / n.max(1) as u64
}

/// The frame of the window a mesh goes out in, from its key.
fn mesh_slot(k: MeshKey) -> u64 {
    let h = (u64::from(k.addr) ^ (u64::from(k.generation) << 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (h >> 32) % tune::RESEND
}

/// One card's spectators joined in one mesh: whose meshes (by person,
/// each with its joints after the ones before) and their last pose.
struct CardMesh {
    key: MeshKey,
    picks: Vec<usize>,
    joints: Arc<Vec<Mat4>>,
}

/// Frames a card mesh key rests before it is used again. The renderer
/// takes a frame's meshes when the frame arrives (up to 16 frames ahead of
/// drawing) and keeps drawing older frames and their in-betweens with
/// them: a mesh replaced under a key still in use put one layout of
/// people under another's joints (long streaks across the stands).
const KEY_REST: u64 = 120;

/// A card mesh key that rested long enough, else a new one. With
/// `mesh_forget` every card mesh gets a key of its own (old ones are
/// forgotten, never reused); `live` are the keys cards hold now.
fn card_key(next: &mut u32, free: &mut VecDeque<(MeshKey, u64)>, now: u64, live: &HashSet<MeshKey>) -> MeshKey {
    if !mesh_forget() {
        if let Some(&(k, at)) = free.front() {
            if at + KEY_REST <= now {
                free.pop_front();
                return k;
            }
        }
    }
    loop {
        *next += 1;
        // The generation marks spectators (RT, ground effects): only the
        // address counts, so skip keys a card still holds after a wrap.
        let k = MeshKey { addr: PERSON_ADDR | (*next & 0xffff), generation: PERSON_GEN };
        if !live.contains(&k) {
            return k;
        }
    }
}

/// A card mesh key no card uses any more: forgotten by the renderer
/// (`mesh_forget`), else rested and reused.
fn release(k: MeshKey, now: u64, free: &mut VecDeque<(MeshKey, u64)>, gone: &mut Vec<MeshKey>) {
    if mesh_forget() {
        gone.push(k);
    } else {
        free.push_back((k, now));
    }
}

impl Default for CrowdPass {
    fn default() -> Self {
        CrowdPass {
            stage: HashMap::new(),
            keep: HashSet::new(),
            inside: false,
            since: 0,
            cards: HashMap::new(),
            load: Load::Idle,
            sent: None,
            chosen: Vec::new(),
            flats: HashMap::new(),
            next_flat: 0,
            frame: 0,
            trace: std::env::var_os("SOR_CROWD_TRACE").is_some(),
            cost: 0.0,
            pose_cost: 0.0,
            card_meshes: HashMap::new(),
            next_card: 0,
            card_sent: HashSet::new(),
            warmed: false,
            bases: BTreeMap::new(),
            free_keys: VecDeque::new(),
            gone: Vec::new(),
            crowd_tex: HashSet::new(),
        }
    }
}

/// A card's people (`picks`) as one mesh: each person's joints after the
/// ones before (indices are VU qword addresses, joint * 4; B = 0 stays
/// "rigid on A"), each person's strip starting afresh.
fn card_mesh(ready: &Ready, picks: &[usize]) -> sor_native::items::ModelMesh {
    let mut m = sor_native::items::ModelMesh::default();
    let mut base = 0u32;
    for &pk in picks {
        let p = &ready.people[pk].0;
        let at = m.vertices.len();
        if let Some((pm, _)) = p.meshes.first() {
            m.vertices.extend(pm.vertices.iter().map(|v| {
                let mut v = *v;
                v.mat_a += base * 4;
                if v.mat_b != 0 {
                    v.mat_b += base * 4;
                }
                v
            }));
            m.batches.extend_from_slice(&pm.batches);
        }
        for v in m.vertices.iter_mut().skip(at).take(2) {
            v.h |= 0x800;
        }
        base += p.bind.len() as u32;
    }
    m
}

/// General 4x4 inverse (column-major).
fn invert(m: &Mat4) -> Option<Mat4> {
    let mut a = [[0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = m[c][r] as f64;
        }
        a[r][4 + r] = 1.0;
    }
    for c in 0..4 {
        let p = (c..4).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs()))?;
        if a[p][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, p);
        let d = a[c][c];
        for k in 0..8 {
            a[c][k] /= d;
        }
        for r in 0..4 {
            if r != c {
                let f = a[r][c];
                for k in 0..8 {
                    a[r][k] -= f * a[c][k];
                }
            }
        }
    }
    let mut o = [[0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            o[c][r] = a[r][4 + c] as f32;
        }
    }
    Some(o)
}

fn dir(m: &Mat4, v: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (r, x) in o.iter_mut().enumerate() {
        *x = m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2];
    }
    o
}

fn len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

impl CrowdPass {
    /// A level mesh the frame sends (kept: crowd cards are found in it).
    pub fn note_stage(&mut self, key: MeshKey, mesh: &StageMesh) {
        // Replacing a mesh under the same key forgets its cards.
        self.cards.retain(|(k, _), _| *k != key);
        self.stage.insert(key, (Arc::new(mesh.clone()), self.frame));
    }

    fn ready(&mut self) -> Option<Arc<Ready>> {
        match &self.load {
            Load::Ready(r) => return Some(r.clone()),
            Load::Failed => return None,
            Load::Idle => {
                let f = LOADER.lock().ok().and_then(|mut l| l.take());
                let Some(f) = f else {
                    if self.trace {
                        eprintln!("crowd: no loader (no game folder)");
                    }
                    self.load = Load::Failed;
                    return None;
                };
                let slot = Arc::new(Mutex::new(None));
                let out = slot.clone();
                let r = std::thread::Builder::new().name("crowd models".into()).spawn(move || {
                    let a = f();
                    if let Ok(mut o) = out.lock() {
                        *o = Some(a);
                    }
                });
                self.load = if r.is_ok() { Load::Loading(slot) } else { Load::Failed };
                return None;
            }
            Load::Loading(slot) => {
                let a = slot.lock().ok().and_then(|mut s| s.take())?;
                let people: Vec<_> = a
                    .people
                    .into_iter()
                    .map(|p| {
                        let rig = Rig::find(&p);
                        (p, rig)
                    })
                    .collect();
                eprintln!("crowd: {} spectator models, {} textures", people.len(), a.textures.len());
                if people.is_empty() {
                    self.load = Load::Failed;
                    return None;
                }
                let r = Arc::new(Ready { people, textures: a.textures.into_iter().map(Arc::new).collect() });
                self.load = Load::Ready(r.clone());
                Some(r)
            }
        }
    }

    pub fn apply(&mut self, frame: &mut NativeFrame, ram: &Ram) {
        let t0 = std::time::Instant::now();
        self.run(frame, ram);
        if !self.gone.is_empty() {
            if self.trace {
                eprintln!("crowd: forget {} meshes", self.gone.len());
            }
            frame.forget.append(&mut self.gone);
        }
        if self.trace {
            self.cost += t0.elapsed().as_secs_f64();
            if self.frame % 120 == 0 {
                eprintln!("crowd: {:.2} ms per frame ({:.2} posing)", self.cost * 1000.0 / 120.0, self.pose_cost * 1000.0 / 120.0);
                self.cost = 0.0;
                self.pose_cost = 0.0;
            }
        }
    }

    /// Lets go of the level meshes long unseen, but for the arena's.
    fn tidy_levels(&mut self, now: u64, arena: bool) {
        if arena && !self.inside {
            self.since = now;
        }
        // Those sent just before the arena, while it loaded, are its too.
        if (now % 300 == 0 && arena) || (self.inside && !arena) {
            let since = self.since;
            self.keep.extend(self.stage.iter().filter(|(_, (_, last))| *last + 1200 >= since).map(|(k, _)| *k));
        }
        self.inside = arena;
        if now % 300 == 0 {
            let keep = &self.keep;
            self.stage.retain(|k, (_, last)| *last + 1200 >= now || keep.contains(k));
        }
    }

    fn run(&mut self, frame: &mut NativeFrame, ram: &Ram) {
        self.frame += 1;
        let now = self.frame;
        let area = rd32(ram, AREA_NO) & 0xffff;
        let arena = ARENA_STAGES.contains(&(area >> 4));
        self.tidy_levels(now, arena);
        if now % 300 == 0 {
            let live: HashSet<MeshKey> = self.stage.iter().filter(|(_, (_, last))| *last + 1200 >= now).map(|(k, _)| *k).collect();
            self.cards.retain(|(k, _), _| live.contains(k));
            let gone = &mut self.gone;
            self.flats.retain(|k, f| {
                let keep = live.contains(k);
                if !keep && mesh_forget() {
                    gone.push(f.key);
                }
                keep
            });
            self.bases.retain(|(k, _), _| live.contains(k));
            let (free, gone) = (&mut self.free_keys, &mut self.gone);
            self.card_meshes.retain(|(k, _), cm| {
                let keep = live.contains(k);
                if !keep {
                    release(cm.key, now, free, gone);
                }
                keep
            });
        }
        // The Colosseum only (stage 7: its areas 0x70-0x7f): elsewhere
        // pictures of the same size are tents, roofs and the distant
        // Colosseum, not spectators.
        if !enabled() || !arena {
            self.chosen.clear();
            // Out of the arena: its people and cut stands are let go.
            if mesh_forget() && !(self.card_meshes.is_empty() && self.flats.is_empty()) {
                self.gone.extend(self.card_meshes.drain().map(|(_, cm)| cm.key));
                self.gone.extend(self.flats.drain().map(|(_, f)| f.key));
                self.card_sent.clear();
                self.warmed = false;
            }
            return;
        }
        // The reference character draw: camera (world to clip), lights,
        // target.
        let picture = frame.entries.iter().find_map(|e| if let Item::Stage(set) = &e.item { set.draws.first().map(|d| d.target) } else { None });
        let mut reference: Option<(usize, ModelDraw)> = None;
        for (ei, e) in frame.entries.iter().enumerate() {
            let Item::Models(set) = &e.item else { continue };
            let d = set.draws.iter().find(|d| {
                matches!(d.program, ModelProgram::Base | ModelProgram::BackFace | ModelProgram::Clipped { .. })
                    && !d.joints.is_empty()
                    && d.material.texture.is_some()
                    // In the picture itself: not in a side buffer (a model
                    // fading out near the camera, a reflection).
                    && (picture.is_none_or(|t| t == d.target) || super::lights::crowd_borrows())
            });
            if let Some(d) = d {
                reference = Some((ei, d.clone()));
                break;
            }
        }
        // SOR_CROWD_LIGHT_LOG=1: that character's lights beside the ones
        // read from the game's light list where the player stands (they
        // agree, but for the few frames the game takes to fade a shade).
        if super::env_set!("SOR_CROWD_LIGHT_LOG") {
            use super::lights::{model_lights, Pick};
            if let Some((_, d)) = &reference {
                let l = |l: &sor_native::items::ModelLights| format!("lc {:.2?} lv {:.2?}", l.lc, l.lv);
                eprintln!("crowd light: f{now} character {:08x}.{:x} {}", d.part.instance, d.part.part, l(&d.lights));
                let w = rd32(ram, crate::coop::PLAYER_SLOTS);
                let p = [0u32, 4, 8].map(|o| f32::from_bits(rd32(ram, w.wrapping_add(crate::PL_POS + o))));
                for (n, k) in [("place", Pick::Place), ("sky", Pick::Sky)] {
                    eprintln!("crowd light: f{now} {n} {:.0?} {}", p, model_lights(ram, p, k).map_or("none".into(), |v| l(&v)));
                }
            }
        }
        // The crowd's world: the space of the stands themselves (the
        // first crowd level part's camera). Characters' clip matrices
        // carry a small per-frame shift and shear of their own, so a world
        // taken from them moved the people against the stands as the
        // camera (and the character) moved.
        let anchor = frame
            .entries
            .iter()
            .filter_map(|e| if let Item::Stage(set) = &e.item { Some(set) } else { None })
            .flat_map(|set| set.draws.iter())
            .filter(|d| d.groups.iter().any(|m| matches!(m.texture, Some(TexRef::Gs { tex0, .. }) if is_crowd_texture(tex0))))
            .min_by_key(|d| (d.mesh.addr, d.mesh.generation))
            .map(|d| d.camera);
        // The crowd cards drawn this frame, in world space.
        let world_of = anchor.as_ref().and_then(|c| invert(&c.wc));
        let mut seen: Vec<Seen> = Vec::new();
        let mut taken: Vec<(MeshKey, usize)> = Vec::new();
        let mut alpha = None;
        // The crowd group's fog (its colour, when the level part fogs).
        let mut fog = None;
        for e in &frame.entries {
            let Item::Stage(set) = &e.item else { continue };
            for d in &set.draws {
                if let Some(s) = self.stage.get_mut(&d.mesh) {
                    s.1 = now;
                }
                for (gi, m) in d.groups.iter().enumerate() {
                    let Some(TexRef::Gs { tex0, .. }) = m.texture else { continue };
                    if !is_crowd_texture(tex0) {
                        continue;
                    }
                    let Some((mesh, _)) = self.stage.get(&d.mesh) else { continue };
                    let trace = self.trace;
                    let cards = self
                        .cards
                        .entry((d.mesh, gi))
                        .or_insert_with(|| {
                            let c = Arc::new(cr::cards(mesh, gi));
                            if trace {
                                let start: u32 = mesh.groups.iter().take(gi).sum();
                                let n = mesh.groups[gi];
                                let flags: String = (start..start + n.min(40)).map(|i| char::from(b'0' + (mesh.vertices[i as usize].rgbf[3] & 3))).collect();
                                let uv: Vec<_> = (start..start + n.min(8)).map(|i| mesh.vertices[i as usize].uv).collect();
                                eprintln!("crowd: mesh {:08x} group {gi}: {n} vertices, {} cards, flags {flags} uv {uv:?}", d.mesh.addr, c.len());
                            }
                            c
                        })
                        .clone();
                    // A crowd is many cards (a banner or a sign with the
                    // same texture size is not).
                    let tex_key = tex0 & 0x1fff_ffff_ffff_ffff;
                    if cards.len() >= 16 {
                        self.crowd_tex.insert(tex_key);
                    } else if cards.is_empty() || !self.crowd_tex.contains(&tex_key) {
                        continue;
                    }
                    let Some(w) = world_of else { continue };
                    // The stands' own part: exactly their space.
                    let ms = if anchor.is_some_and(|c| c.wc == d.camera.wc) { cr::ident() } else { cr::mul(&w, &d.camera.wc) };
                    alpha.get_or_insert(d.alpha);
                    fog.get_or_insert(m.fog);
                    if self.trace && now % 120 == 0 {
                        if let Some(c) = cards.first() {
                            let pr = |m: &Mat4, p: [f32; 3]| {
                                let v: Vec<f32> = (0..4).map(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r]).collect();
                                [v[0] / v[3], v[1] / v[3]]
                            };
                            let wb = cr::apply(&ms, c.base);
                            let rws = reference.as_ref().map(|r| r.1.camera.ws).unwrap_or(cr::ident());
                            eprintln!(
                                "crowd: card {} screen via stage {:?} via world {:?}; stage ws==model ws {}",
                                c.first,
                                pr(&d.camera.ws, c.base),
                                pr(&rws, wb),
                                d.camera.wc == reference.as_ref().map(|r| r.1.camera.wc).unwrap_or(cr::ident())
                            );
                        }
                    }
                    // The same part can be drawn twice in a frame (two
                    // passes): one set of people per card.
                    if taken.contains(&(d.mesh, gi)) {
                        continue;
                    }
                    taken.push((d.mesh, gi));
                    let up = len(dir(&ms, [0.0, 1.0, 0.0]));
                    for c in cards.iter() {
                        let along = dir(&ms, c.along);
                        let k = len(along).max(1e-6);
                        seen.push(Seen {
                            mesh: d.mesh,
                            group: gi,
                            first: c.first,
                            base: cr::apply(&ms, c.base),
                            along: [along[0] / k, along[1] / k, along[2] / k],
                            width: c.width * k,
                            height: c.height * up,
                        });
                    }
                }
            }
        }
        if seen.is_empty() {
            self.chosen.clear();
            return;
        }
        let Some(ready) = self.ready() else { return };
        let Some((ref_entry, mut rd)) = reference else { return };
        // Drawn with the stands' camera (the world above).
        if let Some(c) = anchor {
            rd.camera = c;
        }
        let Some(eye) = cr::eye(&rd.camera.wc) else { return };

        // Meshes and textures: once, then again now and then (a few a
        // frame, `resend_spread`).
        let spread = resend_spread() && self.sent.is_some();
        let slot = now % tune::RESEND;
        if spread {
            let n = ready.textures.len();
            frame.textures.extend(ready.textures.iter().enumerate().filter(|(i, _)| texture_slot(*i, n) == slot).map(|(_, t)| t.clone()));
        } else if self.sent.is_none_or(|f| f + tune::RESEND <= now) {
            self.sent = Some(now);
            self.card_sent.clear();
            frame.textures.extend(ready.textures.iter().cloned());
            for f in self.flats.values_mut() {
                f.cards.clear(); // re-sent below
            }
        }

        // Arena centre: the middle of all the cards seen so far.
        for s in &seen {
            self.bases.insert((s.mesh, s.first), s.base);
        }
        let n = self.bases.len() as f32;
        let centre = self.bases.values().fold([0.0f32; 3], |a, b| [a[0] + b[0] / n, a[1] + b[1] / n, a[2] + b[2] / n]);
        // Look direction: towards the clip w axis (row 3 of Wc).
        let fwd = {
            let w = [rd.camera.wc[0][3], rd.camera.wc[1][3], rd.camera.wc[2][3]];
            let l = len(w).max(1e-6);
            [w[0] / l, w[1] / l, w[2] / l]
        };
        let ws = rd.camera.ws;
        let score = |s: &Seen| {
            let mid = [s.base[0], s.base[1] + s.height * 0.5, s.base[2]];
            let d = [mid[0] - eye[0], mid[1] - eye[1], mid[2] - eye[2]];
            let dist = len(d);
            let ahead = (d[0] * fwd[0] + d[1] * fwd[1] + d[2] * fwd[2]) / dist.max(1e-6);
            // On screen: the card's middle within the frame (Ws gives GS
            // primitive pixels, the screen centred on 2048), widened by a
            // margin (and for wide screens).
            let c: [f32; 4] = std::array::from_fn(|r| ws[0][r] * mid[0] + ws[1][r] * mid[1] + ws[2][r] * mid[2] + ws[3][r]);
            let on_screen = c[3] > 0.0 && {
                let (x, y) = (c[0] / c[3] - 2048.0, c[1] / c[3] - 2048.0);
                x.abs() <= 460.0 && y.abs() <= 260.0
            };
            // Cards off screen count as further away (they still get
            // people when there are few on screen, for when the camera
            // turns).
            dist * if on_screen { 1.0 } else if ahead > 0.0 { 4.0 } else { 6.0 }
        };
        let mut order: Vec<(f32, usize)> = seen.iter().enumerate().map(|(i, s)| (score(s), i)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        static CARDS: OnceLock<usize> = OnceLock::new();
        let want = *CARDS.get_or_init(|| std::env::var("SOR_CROWD_CARDS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(tune::CARDS));
        let want = if want == 0 { usize::MAX } else { want };
        // Rank of each card of `seen`, nearest first, and whether it is drawn
        // as people.
        let mut rank = vec![0usize; seen.len()];
        for (r, &(_, i)) in order.iter().enumerate() {
            rank[i] = r;
        }
        let mut chosen = vec![want >= seen.len(); seen.len()];
        if want < seen.len() {
            // The ones already chosen stay a little longer.
            let keep_rank = (want as f32 * tune::KEEP) as usize;
            let before: HashSet<(MeshKey, u32)> = self.chosen.iter().copied().collect();
            let mut n = 0;
            for (i, s) in seen.iter().enumerate() {
                chosen[i] = rank[i] < keep_rank && before.contains(&(s.mesh, s.first));
                n += chosen[i] as usize;
            }
            for &(_, i) in &order {
                if n >= want {
                    break;
                }
                n += !chosen[i] as usize;
                chosen[i] = true;
            }
        }
        self.chosen.clear();
        self.chosen.extend(seen.iter().zip(&chosen).filter(|(_, c)| **c).map(|(s, _)| (s.mesh, s.first)));

        // Flatten the chosen cards in copies of their level meshes.
        let mut by_mesh: BTreeMap<MeshKey, Vec<(usize, u32)>> = BTreeMap::new();
        for s in seen.iter().zip(&chosen).filter(|(_, c)| **c).map(|(s, _)| s) {
            by_mesh.entry(s.mesh).or_default().push((s.group, s.first));
        }
        // The first send in the arena, a few card meshes a frame: until
        // every one in view is out the stands stay as the game draws them
        // (no cut, no spectators: a mix looks worse than either).
        let warming = resend_spread() && !self.warmed;
        let mut swap: HashMap<MeshKey, MeshKey> = HashMap::new();
        for (m, firsts) in by_mesh.into_iter().filter(|_| !warming) {
            let Some((mesh, _)) = self.stage.get(&m) else { continue };
            let flat = self.flats.entry(m).or_insert_with(|| {
                self.next_flat += 1;
                Flat { key: MeshKey { addr: FLAT_ADDR | (self.next_flat & 0xffff), generation: FLAT_GEN ^ (self.next_flat >> 16) }, cards: Vec::new() }
            });
            let mut firsts = firsts;
            firsts.sort();
            if flat.cards != firsts || (spread && mesh_slot(flat.key) == slot) {
                // Never replace a mesh under a key in use: older frames
                // still draw the old cut.
                if mesh_forget() && !flat.cards.is_empty() && flat.cards != firsts {
                    self.gone.push(flat.key);
                    self.next_flat += 1;
                    flat.key = MeshKey { addr: FLAT_ADDR | (self.next_flat & 0xffff), generation: FLAT_GEN ^ (self.next_flat >> 16) };
                }
                // Later groups first: cutting a group moves only the
                // vertices after it.
                let mut copy = (**mesh).clone();
                let mut gs: Vec<usize> = firsts.iter().map(|f| f.0).collect();
                gs.dedup();
                for &g in gs.iter().rev() {
                    let drop: Vec<u32> = firsts.iter().filter(|f| f.0 == g).map(|f| f.1).collect();
                    copy = cr::without(&copy, g, &drop);
                }
                frame.stage_uploads.push((flat.key, copy));
                flat.cards = firsts;
            }
            swap.insert(m, flat.key);
        }
        for e in &mut frame.entries {
            let Item::Stage(set) = &mut e.item else { continue };
            for d in &mut set.draws {
                if let Some(k) = swap.get(&d.mesh) {
                    d.mesh = *k;
                }
            }
        }

        // The spectators.
        let (meter, max, state) = (rd32(ram, AUDIENCE + 0xc98) as i32, rd32(ram, AUDIENCE + 0xc9c) as i32, rd32(ram, AUDIENCE + 0xc54) & 0xff);
        let fill = if max > 0 { (meter as f32 / max as f32).clamp(0.0, 1.0) } else { 0.3 };
        let roar = if max > 0 && (1..=3).contains(&state) { 1.0 } else { fill };
        let t = now as f32 / 60.0;
        // The stands sit in the arena's haze: softer, greyer light than
        // the fighters' (the cards' picture is pale), so the spectators
        // do not glow orange against them.
        // The game's lights over the stands, not that character's own: the
        // whole crowd went dark with the player in the shade of the wall.
        let own = !super::lights::crowd_borrows();
        let mut lights = Some(rd.lights).filter(|_| !own).or_else(|| super::lights::model_lights(ram, centre, super::lights::Pick::Sky)).unwrap_or(rd.lights);
        for (i, c) in lights.lc.iter_mut().enumerate() {
            let k = if i < 3 { 0.75 } else { 1.3 };
            let grey = (c[0] + c[1] + c[2]) / 3.0;
            for v in c.iter_mut().take(3) {
                *v = (grey + (*v - grey) * 0.6) * k;
            }
        }
        let mut draws: Vec<ModelDraw> = Vec::new();
        // Everyone's model, card after card.
        let mut picks: Vec<usize> = Vec::new();
        // Per card: its place in `seen`, its people (`picks` range) and
        // whether it is posed this frame.
        let mut plans: Vec<(usize, std::ops::Range<usize>, bool)> = Vec::new();
        // Near cards: any full-detail person; far ones: the low-detail
        // versions of the townsfolk (the game's own LOD models).
        let full: Vec<usize> = (0..ready.people.len()).filter(|&i| !ready.people[i].0.low).collect();
        let robes: Vec<usize> = full.iter().copied().filter(|&i| ready.people[i].0.lod.is_none()).collect();
        // Who could be on screen (a wide margin: the camera turns).
        let in_view = |s: &Seen| {
            let half = [s.along[0] * s.width * 0.5, s.along[1] * s.width * 0.5, s.along[2] * s.width * 0.5];
            let pts = [
                [s.base[0], s.base[1] + s.height * 0.5, s.base[2]],
                [s.base[0] + half[0], s.base[1] + half[1], s.base[2] + half[2]],
                [s.base[0] - half[0], s.base[1] - half[1], s.base[2] - half[2]],
                [s.base[0], s.base[1] + s.height, s.base[2]],
            ];
            pts.iter().any(|m| {
                let c: [f32; 4] = std::array::from_fn(|r| ws[0][r] * m[0] + ws[1][r] * m[1] + ws[2][r] * m[2] + ws[3][r]);
                c[3] > 0.0 && (c[0] / c[3] - 2048.0).abs() <= tune::VIEW_X && (c[1] / c[3] - 2048.0).abs() <= tune::VIEW_Y
            })
        };
        for (si, s) in seen.iter().enumerate().filter(|(i, s)| chosen[*i] && in_view(s)) {
            let near = rank[si] < tune::NEAR;
            let count = ((s.width / (s.person_height() * tune::SPACING)).floor() as usize).clamp(1, 16);
            let first_pick = picks.len();
            for j in 0..count {
                let seed = s.person_seed(j);
                // The same person near or far (no swap of clothes when a
                // card changes rank as the camera moves): the robes have
                // no low-detail version and stay as they are.
                // A fifth in the togas and robes (the well-off).
                let hi = if !robes.is_empty() && cr::unit(seed ^ 9) < 0.2 { robes[seed as usize % robes.len()] } else { full[seed as usize % full.len()] };
                picks.push(if near { hi } else { ready.people[hi].0.lod.unwrap_or(hi) });
            }
            // Far cards are re-posed every other frame (half of them each
            // frame); the renderer blends in-between frames anyway.
            let fresh = near || (now + s.seed() as u64) % 2 == 0;
            plans.push((si, first_pick..picks.len(), fresh));
        }
        let tp = std::time::Instant::now();
        // Whose cards need a pose this frame (new cards too); the others
        // take a copy of their last one.
        let todo: Vec<Todo> = plans
            .iter()
            .map(|(si, range, fresh)| {
                let (s, picks) = (seen[*si], &picks[range.clone()]);
                match self.card_meshes.get(&(s.mesh, s.first)) {
                    Some(c) if !*fresh && c.picks == picks && !c.joints.is_empty() => Todo::Copy(Arc::clone(&c.joints)),
                    _ => Todo::Pose(s, picks.to_vec()),
                }
            })
            .collect();
        // Posing (hundreds of people): a few cards at a time, shared with
        // the persistent workers (no thread starts a frame).
        let show = Show { centre, roar, t };
        let posed: Vec<Option<Posed>> = if todo.len() < tune::SHARE || !sor_native::pool::on() {
            todo.iter().map(|c| Some(c.run(&ready, &show))).collect()
        } else {
            let n = todo.len();
            let todo = Arc::new(todo);
            let ready = Arc::clone(&ready);
            let parts: Vec<usize> = (0..n).step_by(tune::SHARE).collect();
            let done = sor_native::pool::global()
                .share_map(parts, move |at| todo[at..(at + tune::SHARE).min(n)].iter().map(|c| c.run(&ready, &show)).collect::<Vec<_>>());
            // (A part that was lost: nobody on its cards this frame.)
            let mut posed = Vec::with_capacity(n);
            for (k, part) in done.into_iter().enumerate() {
                match part {
                    Some(p) => posed.extend(p.into_iter().map(Some)),
                    None => posed.resize_with(((k + 1) * tune::SHARE).min(n), || None),
                }
            }
            posed
        };
        // No ray-tracing stand-ins: the spectators stay out of the rays
        // (and every other effect), to cost next to nothing.
        let mut material = if own { PERSON_MATERIAL } else { rd.material };
        if let Some(f) = fog {
            material.fog = f;
        }
        let mut budget = tune::FIRST_SEND;
        let mut unsent = 0usize;
        for ((si, range, _), posed) in plans.iter().zip(posed) {
            let id = (seen[*si].mesh, seen[*si].first);
            let picks = &picks[range.clone()];
            let live: HashSet<MeshKey> = if self.card_meshes.get(&id).is_some_and(|c| c.picks == picks) {
                HashSet::new()
            } else {
                self.card_meshes.values().map(|c| c.key).collect()
            };
            let (next, free, gone) = (&mut self.next_card, &mut self.free_keys, &mut self.gone);
            let cm = self.card_meshes.entry(id).or_insert_with(|| CardMesh { key: card_key(next, free, now, &live), picks: Vec::new(), joints: Arc::default() });
            let send = if cm.picks != picks {
                // Never replace a mesh under a key in use: a new key.
                if !cm.picks.is_empty() {
                    release(cm.key, now, free, gone);
                    cm.key = card_key(next, free, now, &live);
                }
                // A reused key may still be marked from its last card.
                self.card_sent.remove(&cm.key);
                cm.picks = picks.to_vec();
                cm.joints = Arc::default();
                true
            } else {
                // Not sent yet (a later frame of the first send), or again
                // after a resend (for replays).
                !self.card_sent.contains(&cm.key) || (spread && mesh_slot(cm.key) == slot)
            };
            if send {
                if warming && budget == 0 {
                    unsent += 1; // a later frame
                } else {
                    budget = budget.saturating_sub(1);
                    frame.uploads.push((cm.key, card_mesh(&ready, &cm.picks)));
                    self.card_sent.insert(cm.key);
                }
            }
            let Some(posed) = posed else { continue };
            cm.joints = posed.keep;
            if warming {
                continue;
            }
            let tex = ready.people.get(cm.picks[0]).and_then(|p| p.0.meshes.first()).map_or(0, |m| m.1);
            draws.push(ModelDraw {
                // One key per card mesh: in-between frames and motion blend
                // a part's joints with its previous ones, so two cards (or
                // two builds of one) must never share one.
                part: PartKey { instance: cm.key.addr, part: 0 },
                mesh: cm.key,
                program: ModelProgram::Base,
                joints: posed.joints.into(),
                camera: rd.camera,
                lights,
                alpha: alpha.unwrap_or(rd.alpha),
                material: Material { texture: Some(TexRef::Native(tex)), ..material },
                target: rd.target,
            });
        }
        // Every card mesh in view is out: from the next frame the stands are
        // cut and the spectators drawn.
        if warming && unsent == 0 && !plans.is_empty() {
            self.warmed = true;
        }
        let people = picks.len();
        if self.trace {
            self.pose_cost += tp.elapsed().as_secs_f64();
        }
        if self.trace && now % 120 == 0 {
            let s0 = &seen[order[0].1];
            let on = order.iter().filter(|(sc, i)| {
                let s = &seen[*i];
                let d = [s.base[0] - eye[0], s.base[1] + s.height * 0.5 - eye[1], s.base[2] - eye[2]];
                (*sc - len(d)).abs() < 1.0
            });
            eprintln!("crowd: {} cards on screen", on.count());
            eprintln!(
                "crowd: {} cards seen, {} chosen, {} people, eye {:?}, nearest card base {:?} w {:.0} h {:.0}, meter {}/{} state {}",
                seen.len(),
                self.chosen.len(),
                people,
                eye.map(|v| v.round()),
                s0.base.map(|v| v.round()),
                s0.width,
                s0.height,
                meter,
                max,
                state
            );
        }
        if let Item::Models(set) = &mut frame.entries[ref_entry].item {
            set.draws.extend(draws);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_visit_still_has_the_stands() {
        let mut p = CrowdPass::default();
        let key = |addr| MeshKey { addr, generation: 1 };
        let go = |p: &mut CrowdPass, frames: u64, arena: bool| {
            for _ in 0..frames {
                p.frame += 1;
                p.tidy_levels(p.frame, arena);
            }
        };
        p.note_stage(key(1), &StageMesh::default()); // another level's
        go(&mut p, 3000, false);
        p.note_stage(key(2), &StageMesh::default()); // while the arena loads
        go(&mut p, 50, false);
        go(&mut p, 5, true);
        p.note_stage(key(3), &StageMesh::default());
        go(&mut p, 40, true);
        go(&mut p, 100, false);
        p.note_stage(key(4), &StageMesh::default());
        go(&mut p, 5000, false);
        let mut left: Vec<u32> = p.stage.keys().map(|k| k.addr).collect();
        left.sort();
        assert_eq!(left, [2, 3]);
    }

    #[test]
    fn spread_resend_sends_each_once_per_window() {
        for n in [1usize, 7, 64, 600, 1500] {
            let mut sent = vec![0u32; n];
            for now in 1000..1000 + tune::RESEND {
                for (i, c) in sent.iter_mut().enumerate() {
                    if texture_slot(i, n) == now % tune::RESEND {
                        *c += 1;
                    }
                }
            }
            assert!(sent.iter().all(|&c| c == 1), "n {n}");
        }
        // The resend no longer lands all in one frame.
        let busiest = (0..tune::RESEND).map(|s| (0..64).filter(|&i| texture_slot(i, 64) == s).count()).max();
        assert_eq!(busiest, Some(1));
        let slots: HashSet<u64> = (0..200u32).map(|a| mesh_slot(MeshKey { addr: 0x0c00_0000 | a, generation: 7 })).collect();
        assert!(slots.iter().all(|&s| s < tune::RESEND));
        assert!(slots.len() > 150, "card meshes spread over the window: {}", slots.len());
    }
    #[test]
    fn inverse_round_trips() {
        let m = cr::mul(&cr::translate([3.0, -2.0, 7.0]), &cr::mul(&cr::rot(1, 0.7), &cr::scale(2.0)));
        let mut p = m;
        p[2][3] = 1.0; // a projective row too
        let i = invert(&p).unwrap();
        let id = cr::mul(&p, &i);
        for (c, col) in id.iter().enumerate() {
            for (r, &v) in col.iter().enumerate() {
                assert!((v - if r == c { 1.0 } else { 0.0 }).abs() < 1e-4, "{id:?}");
            }
        }
    }

    #[test]
    fn crowd_texture_format() {
        let tex0 = (0x14u64 << 20) | (8 << 26) | (7 << 30);
        assert!(is_crowd_texture(tex0));
        assert!(!is_crowd_texture((0x13u64 << 20) | (8 << 26) | (7 << 30)));
    }
}
