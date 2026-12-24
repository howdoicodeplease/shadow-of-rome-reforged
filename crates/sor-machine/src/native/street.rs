//! 3D people in the crowds of streets and squares (F1 > "Street crowds").
//! Render side only: the game's RAM is never written.
//!
//! Those crowds are part of the level: cards with people painted on them and,
//! in the Forum at night, crude folded bodies ([`sor_native::street`]). When
//! a level part with such pictures is first drawn, its people are placed and
//! joined into blocks on a thread of their own, the blocks' meshes go out a
//! few a frame, and from then on the part is drawn without its flat people
//! and the blocks in view take their place: one draw a block, two small
//! matrices a person. Blocks close to the camera are drawn in full detail.
//!
//! The arena's stands are [`super::crowd`]'s.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use sor_native::crowd as cr;
use sor_native::items::{
    Blend, Camera, DepthTest, Filter, Joints, Mat4, Material, MeshKey, ModelDraw, ModelMesh, ModelProgram, ModelSet, PartKey, StageDraw, StageMesh, TexFunc, TexRef, STAGE_UNSEEN,
};
use sor_native::street::{self as st, Assets, Block, Picture};
use sor_native::{Item, NativeFrame};

use crate::mem::Ram;

static MODE: AtomicU32 = AtomicU32::new(u32::MAX);

/// Turns the 3D street crowds on or off.
pub fn set_enabled(on: bool) {
    MODE.store(on as u32, Ordering::Relaxed);
}

/// [`set_enabled`], else `SOR_CROWD` (1/on), else off.
pub fn enabled() -> bool {
    match MODE.load(Ordering::Relaxed) {
        u32::MAX => {
            let on = std::env::var("SOR_CROWD").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "yes" | "true"));
            set_enabled(on);
            on
        }
        n => n != 0,
    }
}

type Loader = Box<dyn FnOnce() -> Assets + Send>;

static LOADER: Mutex<Option<Loader>> = Mutex::new(None);

/// How to load the street people (run once, on a thread, the first time a
/// street crowd is seen with the detailed crowd on).
pub fn set_loader(f: impl FnOnce() -> Assets + Send + 'static) {
    if let Ok(mut l) = LOADER.lock() {
        *l = Some(Box::new(f));
    }
}

/// Meshes of people, and level parts without their flat ones (no guest
/// address is this high).
const PEOPLE_ADDR: u32 = 0xc20f_0000;
const CUT_ADDR: u32 = 0xc210_0000;
const CUT_GEN: u32 = 0xc210_c210;

/// The arena's stage: its stands belong to [`super::crowd`].
const ARENA_STAGE: u16 = 0x7;

/// Blocks whose nearest point is this close are drawn in full detail, until
/// they are `FAR_AGAIN` away; their mesh is made from `PREPARE` on. At `NEAR`
/// a person is about 220 lines tall on a 4K screen (330 at the 1200 before).
const NEAR: f32 = 1800.0;
const FAR_AGAIN: f32 = 2100.0;
const PREPARE: f32 = 2700.0;
/// Blocks further than this move every fourth frame (a quarter of them each).
const SLOW: f32 = 1800.0;
/// Meshes sent a frame, at most (each costs the render thread an upload).
const SEND: usize = 4;
/// People this far outside the picture (GS pixels from its middle) are left
/// out; the margin covers ultrawide screens and turning.
const VIEW: [f32; 2] = [760.0, 420.0];
/// A level part not drawn for this many frames gives its people back.
const REST: u64 = 1200;

enum Load {
    Idle,
    Loading(Receiver<Assets>),
    Ready(Arc<Assets>),
    Failed,
}

/// Meshes by the picture they wear (`None`: the shared one).
type Worn<T> = Vec<(Option<u64>, T)>;

/// One of a block's two versions.
enum Mesh {
    None,
    Making(Receiver<Worn<ModelMesh>>),
    /// Made, some of it sent.
    Made(Worn<ModelMesh>, Worn<MeshKey>),
    Sent(Worn<MeshKey>),
}

impl Mesh {
    /// The meshes the renderer holds.
    fn sent(self) -> Worn<MeshKey> {
        match self {
            Mesh::Made(_, k) | Mesh::Sent(k) => k,
            Mesh::None | Mesh::Making(_) => Vec::new(),
        }
    }
}

struct Group {
    block: Arc<Block>,
    far: Mesh,
    near: Mesh,
    close: bool,
    /// Its people's joints, as last posed.
    joints: Joints,
}

/// What a level part's people became.
enum State {
    /// No people here.
    Plain,
    /// Waiting for the models, then for the thread.
    New(Arc<Vec<Option<Picture>>>),
    Placing(Receiver<(Vec<Group>, StageMesh)>),
    /// Placed: its meshes go out, then it is drawn.
    Sending { groups: Vec<Group>, cut: Option<StageMesh>, key: MeshKey },
    Live { groups: Vec<Group>, key: MeshKey },
}

struct Part {
    mesh: Arc<StageMesh>,
    state: Option<State>,
    /// Lookups left before its pictures count as unknown.
    tries: u32,
    seen: u64,
    /// Of an area with street people ([`st::AREAS`]): kept for good. The
    /// game's level meshes are sent once, not again on a later visit.
    keep: bool,
}

#[derive(Default)]
struct Counts {
    people: usize,
    near: usize,
    draws: usize,
    vertices: usize,
}

pub struct StreetPass {
    parts: HashMap<MeshKey, Part>,
    load: Load,
    texture_sent: bool,
    next: u32,
    frame: u64,
    area: u16,
    /// The frame this area started in.
    since: u64,
    gone: Vec<MeshKey>,
    trace: bool,
    cost: f64,
}

impl Default for StreetPass {
    fn default() -> Self {
        StreetPass {
            parts: HashMap::new(),
            load: Load::Idle,
            texture_sent: false,
            next: 0,
            frame: 0,
            area: 0,
            since: 0,
            gone: Vec::new(),
            trace: std::env::var_os("SOR_CROWD_TRACE").is_some(),
            cost: 0.0,
        }
    }
}

/// `f`'s result, from a thread of its own.
fn spawn<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<Receiver<T>> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("street people".into())
        .spawn(move || {
            let _ = tx.send(f());
        })
        .ok()
        .map(|_| rx)
}

/// `SOR_STREET_SYNC=1` (tests): everyone is there from the first frame
/// instead of a few frames later.
fn sync() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_STREET_SYNC").is_ok_and(|v| v.trim() == "1"))
}

/// What a thread made, if it is done (`Ok(None)`: not yet).
fn made<T>(rx: &Receiver<T>) -> Result<Option<T>, ()> {
    if sync() {
        return rx.recv().map(Some).map_err(|_| ());
    }
    match rx.try_recv() {
        Ok(t) => Ok(Some(t)),
        Err(TryRecvError::Empty) => Ok(None),
        Err(TryRecvError::Disconnected) => Err(()),
    }
}

/// How far `p` is outside the box.
fn distance(p: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> f32 {
    (0..3).map(|k| (lo[k] - p[k]).max(p[k] - hi[k]).max(0.0).powi(2)).sum::<f32>().sqrt()
}

/// Whether any of the box can be in the picture of `ws` (to GS pixels, the
/// middle at 2048).
fn in_view(ws: &Mat4, lo: [f32; 3], hi: [f32; 3]) -> bool {
    // Bits: left, right, above, below, behind. Out when all corners share one.
    let mut all = 0x1fu32;
    for i in 0..8 {
        let p = [0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] });
        let c = [0, 1, 3].map(|r| ws[0][r] * p[0] + ws[1][r] * p[1] + ws[2][r] * p[2] + ws[3][r]);
        let (x, y, w) = (c[0] - 2048.0 * c[2], c[1] - 2048.0 * c[2], c[2]);
        let mut out = 0;
        if x < -VIEW[0] * w {
            out |= 1;
        }
        if x > VIEW[0] * w {
            out |= 2;
        }
        if y < -VIEW[1] * w {
            out |= 4;
        }
        if y > VIEW[1] * w {
            out |= 8;
        }
        if w <= 0.0 {
            out |= 16;
        }
        all &= out;
    }
    all == 0
}

impl StreetPass {
    /// A level mesh the frame sends (its people are found in it).
    pub fn note_stage(&mut self, key: MeshKey, mesh: &StageMesh) {
        let part = Part { mesh: Arc::new(mesh.clone()), state: None, tries: 600, seen: self.frame, keep: false };
        if let Some(old) = self.parts.insert(key, part) {
            self.release(old);
        }
    }

    fn release(&mut self, p: Part) {
        let (groups, key) = match p.state {
            Some(State::Sending { groups, cut, key }) => (groups, cut.is_none().then_some(key)),
            Some(State::Live { groups, key }) => (groups, Some(key)),
            _ => return,
        };
        self.gone.extend(key);
        for g in groups {
            for m in [g.far, g.near] {
                self.gone.extend(m.sent().into_iter().map(|x| x.1));
            }
        }
    }

    fn assets(&mut self) -> Option<Arc<Assets>> {
        match &self.load {
            Load::Ready(a) => return Some(a.clone()),
            Load::Failed => return None,
            Load::Idle => {
                let f = LOADER.lock().ok().and_then(|mut l| l.take());
                self.load = f.and_then(|f| spawn(f)).map_or(Load::Failed, Load::Loading);
            }
            Load::Loading(rx) => match made(rx) {
                Ok(Some(a)) if !a.figures.is_empty() && a.texture.is_some() => {
                    eprintln!("crowd: {} street figures", a.figures.len());
                    let a = Arc::new(a);
                    self.load = Load::Ready(a.clone());
                    return Some(a);
                }
                Ok(None) => {}
                Ok(Some(_)) | Err(()) => self.load = Load::Failed,
            },
        }
        None
    }

    pub fn apply(&mut self, frame: &mut NativeFrame, ram: &Ram, area: u16) {
        let t0 = std::time::Instant::now();
        self.run(frame, ram, area);
        frame.forget.append(&mut self.gone);
        if self.trace {
            self.cost += t0.elapsed().as_secs_f64();
            if self.frame % 120 == 0 {
                eprintln!("street: {:.3} ms per frame", self.cost * 1000.0 / 120.0);
                self.cost = 0.0;
            }
        }
    }

    /// Marks the meshes of this area (those sent just before it, while it
    /// loaded, too) if people stand in it.
    fn keep_parts(&mut self) {
        if st::AREAS.contains(&self.area) {
            for p in self.parts.values_mut().filter(|p| p.seen + REST > self.since) {
                p.keep = true;
            }
        }
    }

    fn run(&mut self, frame: &mut NativeFrame, ram: &Ram, area: u16) {
        self.frame += 1;
        let now = self.frame;
        let on = enabled() && sor_native::frame::mesh_forget() && area >> 4 != ARENA_STAGE;
        if area != self.area {
            self.keep_parts();
            self.since = now;
        }
        if !on || area != self.area {
            // Off, or another area: everyone goes; the level's meshes stay
            // known (they are sent only once).
            for k in self.parts.keys().copied().collect::<Vec<_>>() {
                let Some(p) = self.parts.get_mut(&k) else { continue };
                let mesh = p.mesh.clone();
                if matches!(p.state, None | Some(State::Plain | State::New(_))) {
                    if area != self.area {
                        p.state = None;
                        p.tries = 600;
                    }
                    continue;
                }
                let (seen, keep) = (p.seen, p.keep);
                if let Some(old) = self.parts.insert(k, Part { mesh, state: None, tries: 600, seen, keep }) {
                    self.release(old);
                }
            }
            self.area = area;
        }
        if now % 300 == 0 {
            let old: Vec<MeshKey> = self.parts.iter().filter(|(_, p)| p.seen + REST < now && matches!(p.state, Some(State::Sending { .. } | State::Live { .. }))).map(|(k, _)| *k).collect();
            for k in old {
                if let Some(p) = self.parts.get_mut(&k) {
                    let fresh = Part { mesh: p.mesh.clone(), state: None, tries: 600, seen: p.seen, keep: p.keep };
                    let p = std::mem::replace(p, fresh);
                    self.release(p);
                }
            }
            // Meshes of other levels, long gone.
            self.keep_parts();
            let since = self.since;
            self.parts.retain(|_, p| p.keep || p.seen + REST > since || p.seen + 20 * REST > now);
        }
        if !on {
            return;
        }

        // The parts with people drawn this frame, each with its camera.
        let mut drawn: Vec<(MeshKey, Camera, Option<[u8; 3]>)> = Vec::new();
        for e in &frame.entries {
            let Item::Stage(set) = &e.item else { continue };
            for d in &set.draws {
                let Some(p) = self.parts.get_mut(&d.mesh) else { continue };
                p.seen = now;
                if p.state.is_none() {
                    p.state = pictures(d, p);
                }
                if matches!(p.state, None | Some(State::Plain)) || drawn.iter().any(|x| x.0 == d.mesh) {
                    continue;
                }
                if d.part.part & STAGE_UNSEEN == 0 {
                    drawn.push((d.mesh, d.camera, d.groups.first().and_then(|m| m.fog)));
                }
            }
        }
        if drawn.is_empty() {
            return;
        }
        let Some(assets) = self.assets() else { return };

        // A character of this frame: its lights and target are the people's.
        let reference = frame.entries.iter().enumerate().find_map(|(i, e)| {
            let Item::Models(set) = &e.item else { return None };
            let lit = |d: &&ModelDraw| {
                matches!(d.program, ModelProgram::Base | ModelProgram::BackFace | ModelProgram::Clipped { .. }) && d.joints.len() > 1 && d.material.texture.is_some()
            };
            set.draws.iter().find(lit).map(|d| (i, d.lights, d.alpha, d.target))
        });
        let Some((at, lights, alpha, target)) = reference else { return };

        let mut budget = if sync() { usize::MAX } else { SEND };
        let mut draws: Vec<ModelDraw> = Vec::new();
        let mut swap: HashMap<MeshKey, MeshKey> = HashMap::new();
        let mut counts = Counts::default();
        let borrow = super::lights::crowd_borrows();
        let t = now as f32 / 60.0;
        let mut next = self.next;
        let mut key = |addr: u32, generation: u32| {
            next = next.wrapping_add(1);
            MeshKey { addr: addr | (next & 0xffff), generation }
        };
        for (mesh, _, _) in &drawn {
            let Some(p) = self.parts.get_mut(mesh) else { continue };
            advance(p, &assets, st::focus(area), frame, &mut budget, &mut key);
        }
        // Flat and 3D people never mix: they change over together.
        let ready = drawn.iter().all(|(m, ..)| matches!(self.parts.get(m).and_then(|p| p.state.as_ref()), Some(State::Live { .. })));
        if ready {
            if !self.texture_sent {
                self.texture_sent = true;
                let all = assets.texture.iter().chain(assets.pictures.iter().map(|p| &p.texture));
                frame.textures.extend(all.map(|t| Arc::new(t.clone())));
            }
            // A picture's texture, and whether it has holes.
            let look = |key: Option<u64>| match key {
                Some(key) => assets.pictures.iter().find(|p| p.key == key).map_or((None, false), |p| (Some(p.texture.id), p.cut_out)),
                None => (assets.texture.as_ref().map(|t| t.id), true),
            };
            for (mesh, camera, fog) in &drawn {
                let Some(Part { state: Some(State::Live { groups, key: cut }), .. }) = self.parts.get_mut(mesh) else { continue };
                swap.insert(*mesh, *cut);
                let Some(eye) = cr::eye(&camera.wc) else { continue };
                for (i, g) in groups.iter_mut().enumerate() {
                    let away = distance(eye, g.block.lo, g.block.hi);
                    detail(g, &assets, away, frame, &mut budget, &mut key, &mut self.gone);
                    if !in_view(&camera.ws, g.block.lo, g.block.hi) {
                        continue;
                    }
                    if away < SLOW || g.joints.is_empty() || (now + i as u64) % 4 == 0 {
                        g.joints = st::pose(&g.block, &assets, t).into();
                    }
                    let (Mesh::Sent(meshes), near) = (if g.close { (&g.near, true) } else { (&g.far, false) }) else { continue };
                    counts.people += g.block.spots.len();
                    counts.draws += meshes.len();
                    counts.near += if near { g.block.spots.len() } else { 0 };
                    counts.vertices += g.block.figures.iter().map(|&f| {
                        let f = &assets.figures[f];
                        if near { f.near.iter().map(|m| m.1.vertices.len()).sum() } else { f.far.vertices.len() }
                    }).sum::<usize>();
                    // The light where they stand, not the first drawn
                    // character's, which changed with who was in view.
                    let mid = [0, 1, 2].map(|k| (g.block.lo[k] + g.block.hi[k]) * 0.5);
                    let lights = Some(lights).filter(|_| borrow).or_else(|| super::lights::model_lights(ram, mid, super::lights::Pick::Place)).unwrap_or(lights);
                    draws.extend(meshes.iter().map(|&(picture, k)| ModelDraw {
                        // One key per mesh: in-betweens blend a part's joints
                        // with its previous ones.
                        part: PartKey { instance: k.addr, part: 0 },
                        mesh: k,
                        program: ModelProgram::Base,
                        joints: g.joints.clone(),
                        camera: *camera,
                        lights,
                        alpha,
                        material: Material {
                            texture: look(picture).0.map(TexRef::Native),
                            filter: Filter::Linear,
                            tfx: TexFunc::Modulate,
                            tcc: true,
                            blend: Blend::Opaque,
                            depth_test: DepthTest::GreaterEqual,
                            depth_write: true,
                            alpha_ref: look(picture).1.then_some(0x40),
                            fog: *fog,
                            repeat: picture.is_some(),
                            alpha_fail: false,
                        },
                        target,
                    }));
                }
            }
        }
        self.next = next;
        if self.trace && (now % 120 == 0 || now == 10) {
            let all: usize = self.parts.values().map(|p| if let Some(State::Live { groups, .. }) = &p.state { groups.iter().map(|g| g.block.spots.len()).sum() } else { 0 }).sum();
            eprintln!("street: {} parts drawn, {all} people placed, {} in view ({} near), {} draws, {} vertices", drawn.len(), counts.people, counts.near, counts.draws, counts.vertices);
        }
        if swap.is_empty() {
            return;
        }
        for e in &mut frame.entries {
            let Item::Stage(set) = &mut e.item else { continue };
            for d in &mut set.draws {
                if let Some(k) = swap.get(&d.mesh) {
                    d.mesh = *k;
                }
            }
        }
        if let Item::Models(ModelSet { draws: d, .. }) = &mut frame.entries[at].item {
            d.extend(draws);
        }
    }
}

/// The people pictures of a level part's groups: `None` while its textures
/// are not known yet.
fn pictures(d: &StageDraw, p: &mut Part) -> Option<State> {
    if p.tries == 0 {
        return Some(State::Plain);
    }
    p.tries -= 1;
    let table = sor_native::textab::current();
    let mut unknown = false;
    let found: Vec<Option<Picture>> = d
        .groups
        .iter()
        .map(|m| {
            let id = match m.texture {
                Some(TexRef::Native(id)) => Some(id),
                Some(TexRef::Gs { tex0, texa }) => table.lookup(tex0, texa).map(|t| t.id),
                None => return None,
            };
            unknown |= id.is_none();
            id.and_then(st::picture)
        })
        .collect();
    match (unknown, found.iter().any(Option::is_some)) {
        (true, _) => None,
        (_, true) => Some(State::New(Arc::new(found))),
        _ => Some(State::Plain),
    }
}

/// Moves a part on towards being drawn: placed, sent.
fn advance(p: &mut Part, assets: &Arc<Assets>, focus: Option<st::Focus>, frame: &mut NativeFrame, budget: &mut usize, key: &mut dyn FnMut(u32, u32) -> MeshKey) {
    p.state = match p.state.take() {
        Some(State::New(pics)) => {
            let (mesh, assets) = (p.mesh.clone(), assets.clone());
            let work = move || {
                let spots = st::people(&mesh, &pics, focus);
                let groups = st::blocks(&spots, &assets)
                    .into_iter()
                    .map(|b| Group { far: Mesh::Made(st::join(&b, &assets, false), Vec::new()), near: Mesh::None, block: Arc::new(b), close: false, joints: Joints::none() })
                    .collect();
                (groups, st::without(&mesh, &pics))
            };
            Some(spawn(work).map_or(State::Plain, State::Placing))
        }
        Some(State::Placing(rx)) => Some(match made(&rx) {
            Ok(Some((groups, cut))) => State::Sending { groups, cut: Some(cut), key: key(CUT_ADDR, CUT_GEN) },
            Ok(None) => State::Placing(rx),
            Err(_) => State::Plain,
        }),
        Some(State::Sending { mut groups, mut cut, key: ck }) => {
            for g in &mut groups {
                if *budget == 0 {
                    break;
                }
                send(&mut g.far, frame, budget, key);
            }
            if *budget > 0 && groups.iter().all(|g| matches!(g.far, Mesh::Sent(_))) {
                if let Some(c) = cut.take() {
                    *budget -= 1;
                    frame.stage_uploads.push((ck, c));
                }
                Some(State::Live { groups, key: ck })
            } else {
                Some(State::Sending { groups, cut, key: ck })
            }
        }
        s => s,
    };
}

fn send(m: &mut Mesh, frame: &mut NativeFrame, budget: &mut usize, key: &mut dyn FnMut(u32, u32) -> MeshKey) {
    let Mesh::Made(left, sent) = m else { return };
    while *budget > 0 {
        let Some((picture, mesh)) = left.pop() else { break };
        *budget -= 1;
        let k = key(PEOPLE_ADDR, st::GEN);
        frame.uploads.push((k, mesh));
        sent.push((picture, k));
    }
    if left.is_empty() {
        *m = Mesh::Sent(std::mem::take(sent));
    }
}

/// Which of its two meshes a block at `away` from the camera is drawn with:
/// the full one is made and sent before it is needed, and let go far away.
fn detail(g: &mut Group, assets: &Arc<Assets>, away: f32, frame: &mut NativeFrame, budget: &mut usize, key: &mut dyn FnMut(u32, u32) -> MeshKey, gone: &mut Vec<MeshKey>) {
    g.near = match std::mem::replace(&mut g.near, Mesh::None) {
        Mesh::None if away < PREPARE => {
            let (b, a) = (g.block.clone(), assets.clone());
            spawn(move || st::join(&b, &a, true)).map_or(Mesh::None, Mesh::Making)
        }
        Mesh::Making(rx) => match made(&rx) {
            Ok(Some(m)) => Mesh::Made(m, Vec::new()),
            Ok(None) => Mesh::Making(rx),
            Err(_) => Mesh::None,
        },
        m @ Mesh::Sent(_) if away > PREPARE * 1.5 => {
            gone.extend(m.sent().into_iter().map(|x| x.1));
            Mesh::None
        }
        m => m,
    };
    send(&mut g.near, frame, budget, key);
    let sent = matches!(g.near, Mesh::Sent(_));
    g.close = sent && away < if g.close { FAR_AGAIN } else { NEAR };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_visit_still_has_the_forum() {
        let mut p = StreetPass::default();
        let mesh = || StageMesh { groups: Vec::new(), ..Default::default() };
        let key = |addr| MeshKey { addr, generation: 1 };
        let ram = Box::new(Ram::new());
        let run = |p: &mut StreetPass, area, n: u64| (0..n).for_each(|_| p.run(&mut NativeFrame::default(), &ram, area));
        run(&mut p, 0x30, 10);
        p.note_stage(key(1), &mesh()); // while the Forum loads
        run(&mut p, 0xa0, 50);
        p.note_stage(key(2), &mesh());
        run(&mut p, 0x30, 100);
        p.note_stage(key(3), &mesh()); // a street without people
        run(&mut p, 0x30, 30 * REST);
        assert!(p.parts.contains_key(&key(3)), "still in it");
        run(&mut p, 0x31, 30 * REST);
        let mut left: Vec<u32> = p.parts.keys().map(|k| k.addr).collect();
        left.sort();
        assert_eq!(left, [1, 2]);
    }

    #[test]
    fn sees_what_is_in_front() {
        // Looking along +Z from the origin: x and y in GS pixels about 2048.
        let ws: Mat4 = [[500.0, 0.0, 0.0, 0.0], [0.0, 500.0, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [0.0; 4]];
        assert!(in_view(&ws, [-1.0, -1.0, 5.0], [1.0, 1.0, 6.0]));
        assert!(!in_view(&ws, [-1.0, -1.0, -6.0], [1.0, 1.0, -5.0]));
        assert!(!in_view(&ws, [50.0, -1.0, 5.0], [60.0, 1.0, 6.0]));
        // Around the camera: in view though no corner is.
        assert!(in_view(&ws, [-100.0, -100.0, -100.0], [100.0, 100.0, 100.0]));
        assert_eq!(distance([0.0; 3], [3.0, -1.0, 4.0], [5.0, 1.0, 9.0]), 5.0);
    }
}
