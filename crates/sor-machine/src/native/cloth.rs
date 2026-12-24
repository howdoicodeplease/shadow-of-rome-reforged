//! Cloth physics (F1 > Display > "Cloth physics", display.ini
//! `cloth_physics`): kilts, tunic hems, skirts and loincloths swing and
//! sway instead of moving rigidly with the hips. Render side only: the game
//! animates the characters exactly as before (same RAM); this replaces the
//! native draw's mesh with one whose loose vertices were simulated.
//!
//! The game has no cloth: its cloth hook (`pCloth_wk`, part +0x10) is never
//! set, and kilts are ordinary parts skinned to the hips and thighs. So the
//! loose vertices are found from the meshes themselves, in the model's bind
//! pose (Y up, the hip joint at the origin, as every humanoid model file
//! is laid out):
//!
//! - Leg joints: joints whose own vertices sit low and off the centre line.
//! - A vertex below the hips hangs: its freedom grows with the drop below
//!   the hips, less the more it is skinned to a leg. Everything above
//!   follows the animation exactly (freedom 0).
//! - A part is cloth only when its vertices below the hips sit, as a
//!   median, further out than the legs' skin (thighs measure 0.7-0.9 leg
//!   radii, kilts and robes 1.1-1.4) and are not mostly skinned to the
//!   legs (greaves, boots).
//!
//! Each frame the hanging vertices are simulated (`sor_native::cloth`, XPBD
//! with tethers: a vertex can stray from where the animation puts it by at
//! most `freedom * max_distance`, so cloth never leaves the character), the
//! leg bones push the cloth out, and the result is skinned back into the
//! part's bind pose and sent as a mesh of its own (one fixed key per part,
//! re-sent every frame). The GPU then skins it exactly like the original.
//!
//! Reads go straight to RAM (never through the guest bus), so the game sees
//! nothing: RAM hashes are identical with this on or off.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use sor_native::cloth::{self as sim, ClothParams, ClothSet, Collider, LentPiece, V3};
use sor_native::items::{MeshKey, ModelDraw, ModelMesh, ModelProgram, ModelVertex, PartKey};
use sor_native::pool::Later;
use sor_native::{Item, NativeFrame};
use sor_native::frame::mesh_forget;

use crate::mem::{Ram, RAM_SIZE};

/// Simulated meshes' keys: an address no guest data has.
const CLOTH_ADDR: u32 = 0xc10f_0000;
const CLOTH_GEN: u32 = 0xc10f_c10f;
/// Cloth mesh keys per cloth mesh, used in turn (one per frame): more
/// than the frames between a frame's arrival at the renderer and its
/// drawing (2 normally; up to 16 when the render thread falls far behind,
/// which this does not cover). Each key holds a copy on the GPU.
const KEY_RING: u64 = 6;

static MODE: AtomicU32 = AtomicU32::new(u32::MAX);

/// Turns cloth physics on or off.
pub fn set_enabled(on: bool) {
    MODE.store(on as u32, Ordering::Relaxed);
}

/// [`set_enabled`], else `SOR_CLOTH` (1/on), else off.
pub fn enabled() -> bool {
    match MODE.load(Ordering::Relaxed) {
        u32::MAX => {
            let on = std::env::var("SOR_CLOTH").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "yes" | "true"));
            MODE.store(on as u32, Ordering::Relaxed);
            on
        }
        n => n != 0,
    }
}

/// `SOR_CLOTH_AHEAD=0`: every step waits for the end of the game's frame.
fn ahead_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_CLOTH_AHEAD").map_or(true, |v| v.trim() != "0"))
}

fn rd32(ram: &Ram, addr: u32) -> u32 {
    let a = (addr & 0x1fff_ffff) as usize;
    if a < 0x1000 || a + 4 > RAM_SIZE {
        return 0;
    }
    u32::from_le_bytes(ram.main[a..a + 4].try_into().unwrap())
}

/// `Global.Area_no` (u16).
const AREA_NO: u32 = 0x4be200 + 0xe8;

/// The two skinning weights of a vertex, as (joint, weight) pairs that sum
/// to 1.
fn weights(v: &ModelVertex) -> [(u32, f32); 2] {
    if v.mat_b == 0 {
        return [(v.mat_a / 4, 1.0), (0, 0.0)];
    }
    let wa = ((v.h & 31) << 3) as f32;
    let wb = (((v.h >> 5) & 31) << 3) as f32;
    let s = wa + wb;
    if s <= 0.0 {
        return [(v.mat_a / 4, 1.0), (0, 0.0)];
    }
    [(v.mat_a / 4, wa / s), (v.mat_b / 4, wb / s)]
}

/// Tuning, in units of the character's bind-pose height `H`.
mod tune {
    /// Leg joints: centroid below the hips by this much...
    pub const LEG_DY: f32 = 0.08;
    /// ...and this far off the centre line.
    pub const LEG_X: f32 = 0.03;
    /// Vertices this close below the hips stay pinned.
    pub const PIN_DY: f32 = 0.02;
    /// Freedom reaches 1 this far below the pinned band.
    pub const FULL_DY: f32 = 0.2;
    /// A cloth part has at least this many vertices below the hips...
    pub const MIN_VERTS: usize = 8;
    /// ...that sit, as a median, further out than the legs' skin (in leg
    /// radii; thighs measure 0.7-0.9, kilts and robes 1.1-1.4)...
    pub const MIN_OUT: f32 = 1.0;
    /// ...and are not mostly skinned to the legs (greaves, boots).
    pub const MAX_LEGW: f32 = 0.8;
    /// How much a vertex's leg weight holds it to the leg (1 = fully).
    pub const LEG_HOLD: f32 = 0.9;
    /// How far a fully free vertex may stray from the animation.
    pub const MAX_DISTANCE: f32 = 0.06;
}

/// A leg bone as a capsule in bind space.
#[derive(Debug, Clone, Copy)]
struct Bone {
    joint: u32,
    a: V3,
    b: V3,
    radius: f32,
}

/// One cloth part: its meshes in group order and, over all their vertices
/// concatenated, each vertex's freedom and the vertex it is welded to.
#[derive(Debug)]
struct Plan {
    meshes: Vec<MeshKey>,
    free: Arc<Vec<f32>>,
    canon: Arc<Vec<u32>>,
}

/// What one model instance's cloth is, worked out once from its meshes.
#[derive(Debug, Default)]
struct Profile {
    /// Bind-pose height.
    height: f32,
    /// Part index (`PartKey::part >> 8`) -> its meshes in group order and
    /// the freedom of every vertex of them, concatenated.
    parts: HashMap<u32, Plan>,
    legs: Vec<Bone>,
}

fn classify(meshes: &[(u32, MeshKey, &ModelMesh)]) -> Option<Profile> {
    let mut ymin = f32::MAX;
    let mut ymax = f32::MIN;
    let mut seen = std::collections::HashSet::new();
    let mut acc: HashMap<u32, ([f32; 3], f32)> = HashMap::new();
    for &(_, key, m) in meshes {
        if !seen.insert(key) {
            continue;
        }
        for v in &m.vertices {
            ymin = ymin.min(v.pos[1]);
            ymax = ymax.max(v.pos[1]);
            let w = weights(v);
            let (j, wt) = if w[0].1 >= w[1].1 { w[0] } else { w[1] };
            if wt >= 0.6 {
                let e = acc.entry(j).or_insert(([0.0; 3], 0.0));
                for k in 0..3 {
                    e.0[k] += v.pos[k];
                }
                e.1 += 1.0;
            }
        }
    }
    let h = ymax - ymin;
    // Humanoids only: the hips at the origin, feet well below, head above.
    if !(100.0..=400.0).contains(&h) || ymin > -0.3 * h || ymax < 0.2 * h {
        return None;
    }
    let centroid: HashMap<u32, [f32; 3]> = acc.iter().map(|(&j, &(s, n))| (j, [s[0] / n, s[1] / n, s[2] / n])).collect();
    let legs_j: Vec<u32> =
        centroid.iter().filter(|(_, c)| c[1] < -tune::LEG_DY * h && c[0].abs() > tune::LEG_X * h).map(|(&j, _)| j).collect();
    if legs_j.is_empty() {
        return None;
    }
    // Leg capsules: each leg joint's own vertices, vertical in bind pose.
    // `axes` keeps each leg's centre line and typical radius.
    let mut legs = Vec::new();
    let mut axes: Vec<([f32; 3], f32)> = Vec::new();
    for &j in &legs_j {
        let c = centroid[&j];
        let (mut lo, mut hi, mut r2) = (f32::MAX, f32::MIN, Vec::new());
        seen.clear();
        for &(_, key, m) in meshes {
            if !seen.insert(key) {
                continue;
            }
            for v in &m.vertices {
                let w = weights(v);
                let (jj, wt) = if w[0].1 >= w[1].1 { w[0] } else { w[1] };
                if jj == j && wt >= 0.6 {
                    lo = lo.min(v.pos[1]);
                    hi = hi.max(v.pos[1]);
                    r2.push(((v.pos[0] - c[0]).powi(2) + (v.pos[2] - c[2]).powi(2)).sqrt());
                }
            }
        }
        if r2.len() < 4 {
            continue;
        }
        r2.sort_by(f32::total_cmp);
        let rmed = r2[r2.len() / 2].max(1.0);
        axes.push((c, rmed));
        let radius = rmed * 0.85;
        // Shrink the ends by the radius so the capsule stays inside.
        let (a, b) = ([c[0], (hi - radius).max(lo), c[2]], [c[0], (lo + radius).min(hi), c[2]]);
        legs.push(Bone { joint: j, a, b, radius });
    }
    if axes.is_empty() {
        return None;
    }
    // How far out from the nearest leg a point is, in that leg's radii:
    // skin sits at about 1, a kilt or robe flares out past it.
    let out = |p: [f32; 3]| -> f32 {
        axes.iter().map(|(c, r)| ((p[0] - c[0]).powi(2) + (p[2] - c[2]).powi(2)).sqrt() / r).fold(f32::MAX, f32::min)
    };

    // Parts: group meshes by part index, keep group order.
    let mut by_part: Vec<(u32, Vec<(MeshKey, &ModelMesh)>)> = Vec::new();
    for &(p, key, m) in meshes {
        match by_part.iter_mut().find(|(q, _)| *q == p) {
            Some((_, list)) => {
                if !list.iter().any(|(k, _)| *k == key) {
                    list.push((key, m));
                }
            }
            None => by_part.push((p, vec![(key, m)])),
        }
    }
    let pin_y = -tune::PIN_DY * h;
    let mut parts = HashMap::new();
    for (p, list) in by_part {
        let mut free = Vec::new();
        let (mut outs, mut legw_sum) = (Vec::new(), 0.0f32);
        for (_, m) in &list {
            for v in &m.vertices {
                let legw: f32 = weights(v).iter().filter(|(j, _)| legs_j.contains(j)).map(|(_, w)| w).sum();
                if v.pos[1] < pin_y {
                    outs.push(out(v.pos));
                    legw_sum += legw;
                    let drop = ((pin_y - v.pos[1]) / (tune::FULL_DY * h)).clamp(0.0, 1.0);
                    free.push(drop * (1.0 - tune::LEG_HOLD * legw).clamp(0.0, 1.0));
                } else {
                    free.push(0.0);
                }
            }
        }
        if outs.len() < tune::MIN_VERTS {
            continue;
        }
        // Seams: vertices at the same bind position are one point of
        // cloth. Give each such group one freedom (the least, so a seam
        // that touches the waistband stays pinned).
        let mut canon: Vec<u32> = Vec::with_capacity(free.len());
        let mut first: HashMap<[u32; 3], u32> = HashMap::new();
        for (_, m) in &list {
            for v in &m.vertices {
                let i = canon.len() as u32;
                canon.push(*first.entry(v.pos.map(f32::to_bits)).or_insert(i));
            }
        }
        for i in 0..free.len() {
            let c = canon[i] as usize;
            let f = free[i].min(free[c]);
            free[c] = f;
        }
        for i in 0..free.len() {
            free[i] = free[canon[i] as usize];
        }
        let mean_legw = legw_sum / outs.len() as f32;
        outs.sort_by(f32::total_cmp);
        let med_out = outs[outs.len() / 2];
        let pinned = free.iter().filter(|&&f| f <= 0.0).count();
        if med_out > tune::MIN_OUT && mean_legw < tune::MAX_LEGW && pinned > 0 && pinned < free.len() {
            parts.insert(p, Plan { meshes: list.iter().map(|(k, _)| *k).collect(), free: Arc::new(free), canon: Arc::new(canon) });
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(Profile { height: h, parts, legs })
}

fn skinned(d: &ModelDraw) -> bool {
    d.program != ModelProgram::World && !matches!(d.program, ModelProgram::Effect(_))
}

fn apply(m: &sor_native::items::Mat4, p: V3) -> V3 {
    std::array::from_fn(|k| m[0][k] * p[0] + m[1][k] * p[1] + m[2][k] * p[2] + m[3][k])
}

/// Where a piece's result goes.
struct Place {
    /// Index of the model instance in the frame's entries.
    entry: usize,
    key: PartKey,
    /// The game's meshes, in the order of the job's.
    keys: Vec<MeshKey>,
}

/// One piece's step, with everything it reads: it runs on any thread.
struct Job {
    piece: LentPiece,
    free: Arc<Vec<f32>>,
    canon: Arc<Vec<u32>>,
    /// A draw of each mesh (its joints and program).
    draws: Vec<ModelDraw>,
    meshes: Vec<Arc<ModelMesh>>,
    params: ClothParams,
    colliders: Vec<Collider>,
    wind: V3,
}

/// A stepped piece.
struct Done {
    piece: LentPiece,
    /// The meshes to draw instead; `None`: draw it as the game posed it.
    meshes: Option<Vec<ModelMesh>>,
    /// Furthest any vertex is from where the animation put it.
    stray: f32,
}

impl Job {
    fn run(self) -> Done {
        let Job { mut piece, free, canon, draws, meshes, params, colliders, wind } = self;
        let mut targets: Vec<V3> = Vec::with_capacity(free.len());
        for (d, m) in draws.iter().zip(&meshes) {
            targets.extend(sim::skinned_positions(d, m));
        }
        let indices = || {
            let mut idx = Vec::new();
            let mut base = 0u32;
            for m in &meshes {
                idx.extend(sim::strip_triangles(m).into_iter().map(|i| i + base));
                base += m.vertices.len() as u32;
            }
            idx
        };
        let Some(cloth) = piece.step_free(&free, indices, &canon, &targets, params, &colliders, wind, 1.0 / 60.0) else {
            return Done { piece, meshes: None, stray: 0.0 };
        };
        let mut pos = sim::ClothSolver::positions(cloth).to_vec();
        // Close seams exactly: every welded vertex takes its group's first
        // position.
        for i in 0..pos.len() {
            let c = canon[i] as usize;
            if c != i {
                pos[i] = pos[c];
            }
        }
        let stray = pos
            .iter()
            .zip(&targets)
            .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt())
            .fold(0.0f32, f32::max);
        let mut at = 0usize;
        let mut made = Vec::with_capacity(meshes.len());
        for (d, m) in draws.iter().zip(&meshes) {
            let mut out: ModelMesh = (**m).clone();
            for (i, v) in out.vertices.iter_mut().enumerate() {
                if free[at + i] > 0.0 {
                    if let Some(local) = sim::unskin(d, v, pos[at + i]) {
                        if local.iter().all(|c| c.is_finite()) {
                            v.pos = local;
                        }
                    }
                }
            }
            at += m.vertices.len();
            made.push(out);
        }
        Done { piece, meshes: Some(made), stray }
    }
}

#[derive(Default)]
pub struct ClothPass {
    /// Every model mesh sent so far, by key (the simulation needs the
    /// vertices; they are sent to the renderer only once).
    meshes: HashMap<MeshKey, Arc<ModelMesh>>,
    /// Profiles by the set of meshes an instance draws (`None`: no cloth).
    profiles: HashMap<u64, Option<Arc<Profile>>>,
    set: ClothSet,
    /// Each simulated part's own mesh key.
    keys: HashMap<(u32, u32, u32, u32), MeshKey>,
    /// With `mesh_forget`: each simulated mesh's key of the last frame it
    /// was sent (a fresh key every frame; the one before is forgotten).
    live: HashMap<(u32, u32, u32), (MeshKey, u64)>,
    next_key: u32,
    /// World up, voted by every character's hips.
    up: [f32; 3],
    frame: u64,
    area: Option<u32>,
    /// Pieces simulated last frame (`SOR_CLOTH_TRACE`).
    trace: bool,
    /// The frame being gathered; `None` until its first model.
    now: Option<Gathered>,
}

/// One frame's cloth, stepped beside the game while the game still builds
/// the rest of the frame.
struct Gathered {
    /// Entries of the frame looked at so far.
    seen: usize,
    /// [`ClothPass::up`] before the frame.
    up: [f32; 3],
    /// Steps handed to the pool, one per model instance, oldest first.
    out: Vec<(Vec<Place>, Later<Vec<Done>>)>,
    /// Steps that came back, in the order they were gathered.
    back: Vec<(Place, Option<Vec<ModelMesh>>)>,
}

impl ClothPass {
    /// A model mesh the frame sends (see `Capture::end_built`).
    pub fn note_mesh(&mut self, key: MeshKey, mesh: &ModelMesh) {
        if self.meshes.len() > 40_000 {
            self.meshes.clear();
            self.profiles.clear();
        }
        self.meshes.insert(key, Arc::new(mesh.clone()));
    }

    fn profile(&mut self, draws: &[ModelDraw]) -> Option<Arc<Profile>> {
        let mut list: Vec<(u32, MeshKey)> = draws.iter().filter(|d| skinned(d)).map(|d| (d.part.part >> 8, d.mesh)).collect();
        list.sort_unstable_by_key(|(p, k)| (*p, k.addr, k.generation));
        list.dedup();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (p, k) in &list {
            for v in [*p, k.addr, k.generation] {
                h = (h ^ v as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
        if let Some(p) = self.profiles.get(&h) {
            return p.clone();
        }
        let have: Vec<(u32, MeshKey, Arc<ModelMesh>)> =
            list.iter().filter_map(|&(p, k)| self.meshes.get(&k).map(|m| (p, k, m.clone()))).collect();
        if have.len() != list.len() {
            // A mesh sent before this pass existed: no cloth for it.
            return None;
        }
        let refs: Vec<(u32, MeshKey, &ModelMesh)> = have.iter().map(|(p, k, m)| (*p, *k, &**m)).collect();
        let prof = classify(&refs).map(Arc::new);
        if self.trace {
            let verts: usize = refs.iter().map(|r| r.2.vertices.len()).sum();
            let (mut ymin, mut ymax) = (f32::MAX, f32::MIN);
            for r in &refs {
                for v in &r.2.vertices {
                    ymin = ymin.min(v.pos[1]);
                    ymax = ymax.max(v.pos[1]);
                }
            }
            match &prof {
                Some(p) => eprintln!(
                    "cloth: profile {h:#x}: {} meshes, {verts} verts, y {ymin:.0}..{ymax:.0}, {} legs, cloth parts {:?}",
                    refs.len(),
                    p.legs.len(),
                    { let mut k: Vec<_> = p.parts.iter().map(|(q, pl)| (*q, pl.free.iter().filter(|&&x| x > 0.0).count())).collect(); k.sort(); k }
                ),
                None => eprintln!("cloth: profile {h:#x}: {} meshes, {verts} verts, y {ymin:.0}..{ymax:.0}: no cloth", refs.len()),
            }
        }
        if self.profiles.len() > 4096 {
            self.profiles.clear();
        }
        self.profiles.insert(h, prof.clone());
        prof
    }

    /// Waits for the steps handed out so far.
    fn settle(&mut self, g: &mut Gathered) {
        for (places, step) in g.out.drain(..) {
            // A step that panicked loses its pieces: drawn as the game
            // posed them, and started afresh next frame.
            let mut done = step.get().unwrap_or_default().into_iter();
            for place in places {
                let Some(Done { piece, meshes, stray }) = done.next() else { continue };
                self.set.give_back(place.key, piece);
                if let (true, Some(meshes)) = (self.trace && self.frame % 60 == 0, &meshes) {
                    let verts: usize = meshes.iter().map(|m| m.vertices.len()).sum();
                    eprintln!("cloth: inst {:#x} part {}: {verts} verts, max off animation {stray:.2}", place.key.instance, place.key.part >> 8);
                }
                g.back.push((place, meshes));
            }
        }
    }

    /// Hands out mesh keys in the order the pieces were gathered, so the
    /// frame is the same whichever core did what. Returns how many pieces
    /// were simulated.
    fn hand_out(
        &mut self,
        back: Vec<(Place, Option<Vec<ModelMesh>>)>,
        swaps: &mut Vec<(usize, MeshKey, MeshKey)>,
        uploads: &mut Vec<(MeshKey, ModelMesh)>,
        forget: &mut Vec<MeshKey>,
    ) -> usize {
        let mut pieces = 0;
        for (place, meshes) in back {
            let Some(meshes) = meshes else { continue };
            pieces += 1;
            let inst = place.key.instance;
            for (out, orig) in meshes.into_iter().zip(place.keys) {
                let next = &mut self.next_key;
                if mesh_forget() {
                    // A fresh key every frame; the last one is freed
                    // once no frame the renderer keeps draws it.
                    *next = next.wrapping_add(1);
                    let ck = MeshKey { addr: CLOTH_ADDR | (*next & 0xffff), generation: CLOTH_GEN ^ (*next >> 16) };
                    if let Some((old, _)) = self.live.insert((inst, orig.addr, orig.generation), (ck, self.frame)) {
                        forget.push(old);
                    }
                    uploads.push((ck, out));
                    swaps.push((place.entry, orig, ck));
                    continue;
                }
                // A key per frame in a ring: the renderer takes a frame's
                // meshes when it arrives, frames ahead of drawing it, and
                // a mesh replaced under a key an older frame still draws
                // pulled the cloth off the body (stretched ribbons).
                let slot = (self.frame % KEY_RING) as u32;
                let ck = *self.keys.entry((inst, orig.addr, orig.generation, slot)).or_insert_with(|| {
                    *next += 1;
                    MeshKey { addr: CLOTH_ADDR | (*next & 0xffff), generation: CLOTH_GEN ^ (*next >> 16) }
                });
                uploads.push((ck, out));
                swaps.push((place.entry, orig, ck));
            }
        }
        pieces
    }

    /// Starts the cloth of the models built since the last call, on other
    /// cores, while the game goes on with its frame. [`ClothPass::apply`]
    /// starts what this has not seen.
    pub fn ahead(&mut self, frame: &NativeFrame, ram: &Ram) {
        if enabled() && ahead_on() {
            self.gather(frame, ram);
        }
    }

    /// Gathers the pieces of the entries not looked at yet and hands their
    /// steps out.
    fn gather(&mut self, frame: &NativeFrame, ram: &Ram) {
        let mut g = self.now.take().unwrap_or_else(|| {
            self.frame += 1;
            self.set.begin_frame();
            Gathered { seen: 0, up: self.up, out: Vec::new(), back: Vec::new() }
        });
        for ei in g.seen..frame.entries.len() {
            let Item::Models(set) = &frame.entries[ei].item else { continue };
            let inst = set.instance;
            // Attached models (helmets, armour, props) have their own
            // layout; their parents carry the clothes.
            if rd32(ram, inst) & 0x2000 != 0 {
                continue;
            }
            let Some(prof) = self.profile(&set.draws) else { continue };
            // World up from this character's hips (bind Y axis).
            if let Some(d) = set.draws.iter().find(|d| skinned(d) && !d.joints.is_empty()) {
                let c = d.joints[0][1];
                let n = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
                if n > 1e-6 {
                    for k in 0..3 {
                        self.up[k] = self.up[k] * 0.995 + c[k] / n * 0.005;
                    }
                }
            }
            // Level worlds are axis aligned: snap the vote to the nearest
            // axis, so characters lying down or leaning never tilt it.
            let up = {
                let k = (0..3).max_by(|&a, &b| self.up[a].abs().total_cmp(&self.up[b].abs())).unwrap_or(1);
                let mut u = [0.0; 3];
                u[k] = if self.up[k] < 0.0 { -1.0 } else { 1.0 };
                if self.up[k].abs() < 1e-3 {
                    u = [0.0, 1.0, 0.0];
                }
                u
            };
            let h = prof.height;
            let params = ClothParams {
                gravity: up.map(|c| -c * 5.3 * h),
                stretch_compliance: 0.0,
                bend_compliance: 0.002 * h,
                damping: 0.9,
                drag: 1.2,
                friction: 0.3,
                thickness: 0.006 * h,
                max_distance: tune::MAX_DISTANCE * h,
                teleport_distance: 0.25 * h,
                substeps: 8,
            };
            // A soft breeze across the arena, with slow gusts.
            let side = {
                let a = if up[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
                let d = a[0] * up[0] + a[1] * up[1] + a[2] * up[2];
                let s = [a[0] - up[0] * d, a[1] - up[1] * d, a[2] - up[2] * d];
                let n = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt().max(1e-6);
                s.map(|c| c / n)
            };
            let t = self.frame as f32 / 60.0;
            let gust = 0.35 + 0.25 * (t * 0.7).sin() + 0.15 * (t * 1.9 + 1.3).sin();
            let wind = side.map(|c| c * gust * 0.6 * h);
            let joints = &set.draws.iter().find(|d| skinned(d)).map(|d| d.joints.clone()).unwrap_or_default();
            let colliders: Vec<Collider> = prof
                .legs
                .iter()
                .filter_map(|b| {
                    let m = joints.get(b.joint as usize)?;
                    Some(Collider::Capsule { a: apply(m, b.a), b: apply(m, b.b), radius: b.radius })
                })
                .collect();
            let (mut places, mut jobs) = (Vec::new(), Vec::new());
            let mut parts: Vec<(&u32, &Plan)> = prof.parts.iter().collect();
            parts.sort_unstable_by_key(|(p, _)| **p);
            for (&p, plan) in parts {
                let keys = &plan.meshes;
                // One representative draw per mesh (its first pass).
                let firsts: Option<Vec<ModelDraw>> = keys
                    .iter()
                    .map(|k| set.draws.iter().find(|d| d.part.part >> 8 == p && d.mesh == *k && skinned(d)).cloned())
                    .collect();
                let Some(draws) = firsts else { continue };
                let meshes: Option<Vec<Arc<ModelMesh>>> = keys.iter().map(|k| self.meshes.get(k).cloned()).collect();
                let Some(meshes) = meshes else { continue };
                let key = PartKey { instance: inst, part: p << 8 };
                if g.out.iter().any(|(at, _)| at.iter().any(|at| at.key == key)) {
                    // The same piece again (its model is drawn twice): the
                    // second step continues from the first.
                    self.settle(&mut g);
                }
                places.push(Place { entry: ei, key, keys: keys.clone() });
                jobs.push(Job {
                    piece: self.set.lend(key),
                    free: plan.free.clone(),
                    canon: plan.canon.clone(),
                    draws,
                    meshes,
                    params,
                    colliders: colliders.clone(),
                    wind,
                });
            }
            if jobs.is_empty() {
                continue;
            }
            g.out.push((places, sor_native::pool::global().later(jobs, |jobs| jobs.into_iter().map(Job::run).collect())));
            if !sor_native::pool::on() {
                self.settle(&mut g);
            }
        }
        g.seen = frame.entries.len();
        self.now = Some(g);
    }

    /// Runs once per frame on the frame's items, before they are sent.
    pub fn apply(&mut self, frame: &mut NativeFrame, ram: &Ram) {
        if !enabled() {
            self.now = None;
            if !self.set.is_empty() {
                self.set.clear();
            }
            frame.forget.extend(self.live.drain().map(|(_, (k, _))| k));
            return;
        }
        self.trace = super::env_set!("SOR_CLOTH_TRACE");
        let area = rd32(ram, AREA_NO) & 0xffff;
        if self.area != Some(area) {
            self.area = Some(area);
            if let Some(mut g) = self.now.take() {
                // Begun with the cloth of the area that was left: again,
                // from nothing.
                self.settle(&mut g);
                self.up = g.up;
                g.back.clear();
                g.seen = 0;
                self.now = Some(g);
            }
            self.set.clear();
        }
        self.gather(frame, ram);
        let mut back = Vec::new();
        if let Some(mut g) = self.now.take() {
            self.settle(&mut g);
            back = g.back;
        }
        let mut uploads: Vec<(MeshKey, ModelMesh)> = Vec::new();
        // (entry, the game's mesh, the simulated one drawn instead)
        let mut swaps: Vec<(usize, MeshKey, MeshKey)> = Vec::new();
        let pieces = self.hand_out(back, &mut swaps, &mut uploads, &mut frame.forget);
        for (ei, orig, ck) in swaps {
            // Simulated keys are never a mesh the game sent, so an entry's
            // swaps cannot chain.
            if let Item::Models(set) = &mut frame.entries[ei].item {
                for d in set.draws.iter_mut().filter(|d| d.mesh == orig) {
                    d.mesh = ck;
                }
            }
        }
        if self.keys.len() > 60_000 {
            self.keys.clear();
        }
        // Pieces not simulated this frame (gone, out of view, area left).
        let now = self.frame;
        let forget = &mut frame.forget;
        self.live.retain(|_, (k, at)| {
            let keep = *at == now;
            if !keep {
                forget.push(*k);
            }
            keep
        });
        if self.trace && self.frame % 60 == 0 {
            eprintln!("cloth: {pieces} pieces, {} uploads, up {:?}", uploads.len(), self.up);
        }
        frame.uploads.extend(uploads);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(pos: [f32; 3], a: u32, b: u32, wa: u32, wb: u32) -> ModelVertex {
        ModelVertex { pos, mat_a: a * 4, normal: [0.0, 0.0, 1.0], mat_b: if b == 0 { 0 } else { b * 4 }, uv: [0, 0], h: wa | wb << 5 }
    }

    /// A body (hips joint 0, legs joints 1/2) and a kilt skinned to the hips.
    fn body() -> (ModelMesh, ModelMesh, ModelMesh) {
        let mut torso = ModelMesh::default();
        for y in [0.0, 20.0, 40.0, 70.0] {
            for x in [-15.0, 15.0] {
                torso.vertices.push(v([x, y, 0.0], 0, 0, 0, 0));
            }
        }
        torso.batches.push(torso.vertices.len() as u32);
        let mut legs = ModelMesh::default();
        for y in [-10.0, -50.0, -90.0, -110.0] {
            for (x, j) in [(-12.0, 1), (12.0, 2)] {
                legs.vertices.push(v([x, y, 0.0], j, 0, 0, 0));
                legs.vertices.push(v([x + 3.0, y, 4.0], j, 0, 0, 0));
            }
        }
        legs.batches.push(legs.vertices.len() as u32);
        let mut kilt = ModelMesh::default();
        for y in [2.0, -10.0, -25.0, -40.0] {
            for x in [-20.0, -7.0, 7.0, 20.0] {
                kilt.vertices.push(v([x, y, 10.0], 0, 0, 0, 0));
            }
        }
        kilt.batches.push(kilt.vertices.len() as u32);
        (torso, legs, kilt)
    }

    #[test]
    fn finds_the_kilt_not_the_legs() {
        let (torso, legs, kilt) = body();
        let k = |a| MeshKey { addr: a, generation: 1 };
        let prof = classify(&[(0, k(1), &torso), (1, k(2), &legs), (2, k(3), &kilt)]).expect("a humanoid");
        assert!(prof.parts.contains_key(&2), "kilt");
        assert!(!prof.parts.contains_key(&1), "legs");
        assert!(!prof.parts.contains_key(&0), "torso");
        let free = &prof.parts[&2].free;
        assert_eq!(free[0], 0.0, "waistband pinned");
        assert!(free[free.len() - 1] > 0.5, "hem free");
        assert_eq!(prof.legs.len(), 2);
    }

    #[test]
    fn small_props_have_no_cloth() {
        let (_, _, kilt) = body();
        assert!(classify(&[(0, MeshKey { addr: 1, generation: 1 }, &kilt)]).is_none());
    }
}
