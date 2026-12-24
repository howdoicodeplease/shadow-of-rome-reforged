//! Real 3D walls and ground (F1 > Display > "3D walls and ground",
//! display.ini `relief`; env `SOR_RELIEF=0|1` wins): level parts are drawn
//! from finer meshes whose surface follows the textures' height maps. See
//! `sor_native::relief` for the method. Render side only; raster and ray
//! tracing draw the same meshes.
//!
//! Everything is made on worker threads and handed to the GPU a little per
//! frame. The game's own mesh is drawn until every piece of a part is
//! ready, and a piece keeps its old detail until the new one is.
//!
//! `SOR_RELIEF_ALL=1`: every area, not only `relief::AREAS`;
//! `SOR_RELIEF_SYNC=1`: made on the render thread at once (tests).

use sor_fast::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};

use sor_gs::draw::NativeCtx;
use sor_gs::tex::{Replacement, Texture};
use sor_gs::LocalMemory;
use sor_native::items::{Blend, Material, MeshKey, StageDraw, StageMesh, TexFunc, TexRef, STAGE_UNSEEN};
use sor_native::relief::{self, Borders, Built, Options, Relief, Topology, LODS, V3};
use sor_native::rt::game::{prepare_relief, PreparedStage};

use super::{GameTex, NativeScene};
use crate::Renderer;

static MODE: AtomicU32 = AtomicU32::new(u32::MAX);

/// Turns real 3D walls and ground on or off (any thread).
pub fn set_enabled(on: bool) {
    MODE.store(on as u32, Ordering::Relaxed);
}

/// `SOR_RELIEF` (0/1) wins over [`set_enabled`]; off until set.
pub fn enabled() -> bool {
    match sor_fast::env::var("SOR_RELIEF").ok().as_deref().map(str::trim) {
        Some("1") | Some("on") => return true,
        Some("0") | Some("off") => return false,
        _ => {}
    }
    MODE.load(Ordering::Relaxed) == 1
}

fn flag(cell: &'static std::sync::OnceLock<bool>, name: &str) -> bool {
    *cell.get_or_init(|| std::env::var(name).is_ok_and(|v| v.trim() == "1"))
}

fn everywhere() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    flag(&V, "SOR_RELIEF_ALL")
}

fn sync() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    flag(&V, "SOR_RELIEF_SYNC")
}

/// Triangles handed to the GPU per frame (at least one piece).
const FRAME_TRIANGLES: u32 = 40_000;
/// Parts not drawn, and pieces' unused details, are let go after this.
const KEEP_FRAMES: u64 = 900;
/// Pieces nearer than this can reach behind the eye: clipped exactly.
const CLIP_NEAR: f32 = 60.0;
const THREADS: usize = 2;
/// How long a part waits for textures that are not there yet.
const WAIT_FRAMES: u64 = 600;

/// A level part as its neighbours see it.
struct Near {
    mesh: Arc<StageMesh>,
    bounds: (V3, V3),
    /// Made by the first worker that needs them.
    borders: OnceLock<Borders>,
}

enum Job {
    Height { id: u64, game: Arc<Texture>, rep: Option<Arc<Replacement>> },
    Part { mesh: MeshKey, ticket: u64, src: Arc<StageMesh>, relief: Vec<Option<Arc<Relief>>>, near: Vec<Arc<Near>> },
    Piece { mesh: MeshKey, ticket: u64, topo: Arc<Topology>, piece: usize, lod: usize },
}

enum Done {
    Height { id: u64, relief: Option<Arc<Relief>> },
    Part { mesh: MeshKey, ticket: u64, topo: Option<Arc<Topology>> },
    Piece { mesh: MeshKey, ticket: u64, piece: usize, lod: usize, made: Box<Made> },
}

struct Made {
    built: Built,
    rt: Arc<PreparedStage>,
}

fn run(job: Job) -> Done {
    match job {
        Job::Height { id, game, rep } => {
            use sor_native::parallax as px;
            let maps = rep.as_deref().map(|r| r.maps.as_slice()).unwrap_or_default();
            let slopes = if maps.iter().any(|m| m.kind == "normal") { relief::tune()[3] } else { 1.0 };
            // No holes, nothing see-through.
            let relief = game.texels.iter().all(|&t| t >> 24 >= 0x80).then(|| {
                let r = match maps.iter().find(|m| m.kind == "height") {
                    Some(m) => Relief::from_height(m.width, m.height, &m.rgba().iter().map(|&t| t as u8).collect::<Vec<u8>>()),
                    None => Relief::from_height(game.width, game.height, &px::derive_height(game.width, game.height, &game.texels)),
                };
                Arc::new(r.with_slopes(slopes).of_texture(id))
            });
            Done::Height { id, relief }
        }
        Job::Part { mesh, ticket, src, relief, near } => {
            let near: Vec<&Borders> = near.iter().map(|n| n.borders.get_or_init(|| Borders::new(&n.mesh))).collect();
            Done::Part { mesh, ticket, topo: Topology::new(&src, relief, &near, &Options::default()).map(Arc::new) }
        }
        Job::Piece { mesh, ticket, topo, piece, lod } => {
            let mut built = topo.chunk(piece, &LODS[lod]);
            let (traced, normals, flat) = built.traced();
            let rt = Arc::new(prepare_relief(&traced, &normals, &flat));
            (built.normals, built.flat, built.back) = Default::default();
            Done::Piece { mesh, ticket, piece, lod, made: Box::new(Made { built, rt }) }
        }
    }
}

/// One piece at one level of detail.
#[derive(Default)]
enum Slot {
    #[default]
    None,
    Asked,
    Made(Box<Made>),
    /// On the GPU since `since`, last drawn at `used`.
    Live { since: u64, used: u64, triangles: u32, bytes: usize },
}

struct Piece {
    slots: [Slot; LODS.len()],
    /// The detail it is drawn at.
    now: Option<usize>,
}

enum State {
    Waiting,
    /// Nothing in it has relief.
    Plain,
    Ready { topo: Arc<Topology>, pieces: Vec<Piece>, live: bool },
}

struct Part {
    ticket: u64,
    /// Its pieces' keys start here ([`relief::key`]).
    base: u32,
    seen: u64,
    state: State,
    /// A neighbour turned up after it was made: to be made again.
    stale: bool,
}

/// What one frame drew.
#[derive(Default, Clone, Copy)]
struct Tally {
    pieces: [u32; LODS.len()],
    triangles: u64,
    hidden: u32,
}

#[derive(Default)]
pub(crate) struct ReliefMeshes {
    tx: Option<Sender<Job>>,
    rx: Option<Receiver<Done>>,
    inline: Vec<Done>,
    /// Texture content id -> its relief (None: being made).
    heights: HashMap<u64, Option<Option<Arc<Relief>>>>,
    parts: HashMap<MeshKey, Part>,
    /// Drawn instead of the part of this key until that one is ready.
    old: HashMap<MeshKey, Part>,
    /// Every level part drawn in this area, as a neighbour.
    near: HashMap<MeshKey, Arc<Near>>,
    area: Option<u16>,
    /// Parts whose textures are not all known yet, since when.
    waiting: HashMap<MeshKey, u64>,
    next_key: u32,
    next_ticket: u64,
    /// Frame `sent` counts for, triangles handed over in it.
    frame: u64,
    sent: u32,
    gone: Vec<MeshKey>,
    tally: Tally,
}

impl ReliefMeshes {
    fn ask(&mut self, job: Job) {
        if sync() || !self.start() {
            self.inline.push(run(job));
            return;
        }
        if let Some(Err(e)) = self.tx.as_ref().map(|tx| tx.send(job)) {
            self.inline.push(run(e.0));
        }
    }

    fn start(&mut self) -> bool {
        if self.tx.is_some() {
            return true;
        }
        let (tx, jobs) = channel::<Job>();
        let (done, rx) = channel();
        let jobs = Arc::new(Mutex::new(jobs));
        for i in 0..THREADS {
            let (jobs, done) = (Arc::clone(&jobs), done.clone());
            let ok = std::thread::Builder::new()
                .name(format!("3D walls {i}"))
                .spawn(move || loop {
                    let job = jobs.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok(job) = job else { break };
                    if done.send(run(job)).is_err() {
                        break;
                    }
                })
                .is_ok();
            if !ok && i == 0 {
                return false;
            }
        }
        (self.tx, self.rx) = (Some(tx), Some(rx));
        true
    }

    fn take_finished(&mut self) {
        let mut all = std::mem::take(&mut self.inline);
        if let Some(rx) = &self.rx {
            all.extend(rx.try_iter());
        }
        for d in all {
            match d {
                Done::Height { id, relief } => {
                    self.heights.insert(id, Some(relief));
                }
                Done::Part { mesh, ticket, topo } => {
                    let Some(p) = self.parts.get_mut(&mesh).filter(|p| p.ticket == ticket) else { continue };
                    p.state = match topo {
                        None => State::Plain,
                        Some(topo) => {
                            p.base = self.next_key;
                            self.next_key += (topo.bounds.len() * LODS.len()) as u32;
                            let pieces = topo.bounds.iter().map(|_| Piece { slots: Default::default(), now: None }).collect();
                            State::Ready { topo, pieces, live: false }
                        }
                    };
                }
                Done::Piece { mesh, ticket, piece, lod, made } => {
                    let Some(p) = self.parts.get_mut(&mesh).filter(|p| p.ticket == ticket) else { continue };
                    if let State::Ready { pieces, .. } = &mut p.state {
                        pieces[piece].slots[lod] = Slot::Made(made);
                    }
                }
            }
        }
    }

    /// A level mesh was sent (again): what was made from the old one goes.
    pub(crate) fn forget(&mut self, mesh: &MeshKey) {
        self.waiting.remove(mesh);
        for p in [self.parts.remove(mesh), self.old.remove(mesh)].into_iter().flatten() {
            self.free(mesh, &p);
        }
    }

    fn free(&mut self, mesh: &MeshKey, p: &Part) {
        if let State::Ready { pieces, .. } = &p.state {
            for (i, piece) in pieces.iter().enumerate() {
                for (l, s) in piece.slots.iter().enumerate() {
                    if matches!(s, Slot::Live { .. }) {
                        self.gone.push(piece_key(p.base, i, l, *mesh));
                    }
                }
            }
        }
    }

    /// The area on screen: what the last one left is no neighbour here.
    pub(crate) fn enter(&mut self, area: Option<u16>) {
        if self.area != area {
            self.area = area;
            self.near.clear();
            for k in self.parts.keys().chain(self.old.keys()).copied().collect::<Vec<_>>() {
                self.forget(&k);
            }
        }
    }

    /// A level part is drawn: the first time, those it touches get to know
    /// it (content is part of a key, so a key's mesh never changes).
    fn meet(&mut self, key: &MeshKey, foliage: &super::foliage::Foliage) {
        if self.near.contains_key(key) {
            return;
        }
        let Some(mesh) = foliage.mesh(key) else { return };
        let bounds = relief::bounds(&mesh);
        for (o, p) in &mut self.parts {
            p.stale |= self.near.get(o).is_some_and(|n| relief::touch(&n.bounds, &bounds));
        }
        self.near.insert(*key, Arc::new(Near { mesh, bounds, borders: OnceLock::new() }));
    }

    /// Whether `mesh` is drawn with relief now.
    pub(crate) fn live(&self, mesh: &MeshKey) -> bool {
        let live = |p: Option<&Part>| matches!(p, Some(Part { state: State::Ready { live: true, .. }, .. }));
        live(self.parts.get(mesh)) || live(self.old.get(mesh))
    }

    pub(crate) fn busy(&self) -> bool {
        !self.parts.is_empty() || !self.old.is_empty() || !self.gone.is_empty()
    }
}

fn piece_key(base: u32, piece: usize, lod: usize, mesh: MeshKey) -> MeshKey {
    relief::key(base + (piece * LODS.len() + lod) as u32, mesh)
}

/// Whether a group's own triangles can carry relief at all.
pub(crate) fn takes_relief(m: &Material) -> bool {
    m.repeat && m.tfx == TexFunc::Modulate && m.blend == Blend::Opaque && !m.alpha_fail
}

/// From the eye to a box.
fn distance(eye: V3, (lo, hi): (V3, V3)) -> f32 {
    (0..3).map(|k| (lo[k] - eye[k]).max(eye[k] - hi[k]).max(0.0).powi(2)).sum::<f32>().sqrt()
}

/// Sends a part's pieces at the detail they have now: seen ones to `out`,
/// ones out of the picture to `unseen`.
#[allow(clippy::too_many_arguments)]
fn draw_pieces(
    part: &mut Part,
    d: &StageDraw,
    size: [f32; 2],
    eye: V3,
    frame: u64,
    tally: &mut Tally,
    out: &mut Vec<StageDraw>,
    unseen: &mut Vec<StageDraw>,
) {
    let base = part.base;
    let State::Ready { topo, pieces, .. } = &mut part.state else { return };
    for (i, p) in pieces.iter_mut().enumerate() {
        let Some(lod) = p.now else { continue };
        let Slot::Live { used, triangles, .. } = &mut p.slots[lod] else { continue };
        *used = frame;
        let (lo, hi) = topo.bounds[i];
        let mut c = d.clone();
        c.mesh = piece_key(base, i, lod, d.mesh);
        c.clip = lod >= 2 || distance(eye, (lo, hi)) < CLIP_NEAR;
        tally.triangles += *triangles as u64;
        tally.pieces[lod] += 1;
        if d.part.part & STAGE_UNSEEN != 0 || hidden(&d.camera.ws, d.camera.offset, size, lo, hi) {
            c.part.part |= STAGE_UNSEEN;
            tally.hidden += 1;
            unseen.push(c);
        } else {
            out.push(c);
        }
    }
}

/// Outside the picture: all corners of the box beyond one of its borders
/// (a quarter wider, as the shader's band) or behind the eye.
fn hidden(ws: &sor_native::items::Mat4, offset: [f32; 2], size: [f32; 2], lo: [f32; 3], hi: [f32; 3]) -> bool {
    let (x0, y0) = (offset[0] - size[0] * 0.25, offset[1] - size[1] * 0.25);
    let (x1, y1) = (x0 + size[0] * 1.5, y0 + size[1] * 1.5);
    let mut all = 31u32;
    for i in 0..8 {
        let p = [0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] });
        let s = |r: usize| ws[0][r] * p[0] + ws[1][r] * p[1] + ws[2][r] * p[2] + ws[3][r];
        let (x, y, w) = (s(0), s(1), s(3));
        let out = [x < x0 * w, x > x1 * w, y < y0 * w, y > y1 * w, w <= 0.0];
        all &= out.iter().enumerate().fold(0, |m, (k, &o)| m | (o as u32) << k);
    }
    all != 0
}

impl Renderer {
    /// Whether the area on screen gets relief.
    pub(crate) fn relief_on(&mut self) -> bool {
        if !enabled() {
            return false;
        }
        let area = self.native.values().next_back().map(|f| f.area);
        self.scene.relief.enter(area);
        everywhere() || area.is_some_and(|a| relief::AREAS.contains(&a))
    }

    /// The relief of a group's texture (as `native_texture_for` left
    /// it): None while it is not known yet.
    pub(crate) fn relief_height(&mut self, m: &Material, tex0: u64, ctx: &NativeCtx, mem: &LocalMemory) -> Option<Option<Arc<Relief>>> {
        if !takes_relief(m) {
            return Some(None);
        }
        let TexRef::Native(id) = m.texture? else { return None };
        if let Some(h) = self.scene.relief.heights.get(&id) {
            return h.clone();
        }
        let t = self.scene.game_texture(tex0, None, ctx, mem)?;
        let rep = self.texture_replacer.as_mut().and_then(|r| r.replace(&t));
        if rep.is_none() && self.texture_replacer.as_mut().is_some_and(|tr| tr.pending(t.id)) {
            return None;
        }
        let game = match &t {
            GameTex::Table(a) => a.clone(),
            GameTex::Gs(g) => Arc::new((*g).clone()),
        };
        drop(t);
        self.scene.relief.heights.insert(id, None);
        self.scene.relief.ask(Job::Height { id, game, rep });
        None
    }
}

impl NativeScene {
    /// Replaces a level part by its relief pieces: seen ones go to `out`,
    /// ones out of the picture to `unseen`. False: not ready, draw `d`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn relief_apply(
        &mut self,
        d: &StageDraw,
        heights: &[Option<Option<Arc<Relief>>>],
        size: [f32; 2],
        frame: u64,
        wgpu_too: bool,
        out: &mut Vec<StageDraw>,
        unseen: &mut Vec<StageDraw>,
    ) -> bool {
        // In step with the workers; tests make everything in one go.
        for _ in 0..if sync() { 4 } else { 1 } {
            self.relief.take_finished();
            if self.relief_part(d, heights, size, frame, wgpu_too, out, unseen) {
                return true;
            }
        }
        self.relief_old(d, size, frame, out, unseen)
    }

    #[allow(clippy::too_many_arguments)]
    fn relief_part(
        &mut self,
        d: &StageDraw,
        heights: &[Option<Option<Arc<Relief>>>],
        size: [f32; 2],
        frame: u64,
        wgpu_too: bool,
        out: &mut Vec<StageDraw>,
        unseen: &mut Vec<StageDraw>,
    ) -> bool {
        let NativeScene { relief: r, foliage, rhi, rt, backend, .. } = self;
        if r.frame != frame {
            (r.frame, r.sent) = (frame, 0);
        }
        r.meet(&d.mesh, foliage);
        if r.parts.get(&d.mesh).is_some_and(|p| p.stale && matches!(p.state, State::Ready { .. })) {
            // Made again; what there is stays in the picture until then.
            let mut p = r.parts.remove(&d.mesh).expect("checked");
            if matches!(p.state, State::Ready { live: true, .. }) {
                (p.stale, p.seen) = (false, frame);
                if let Some(o) = r.old.insert(d.mesh, p) {
                    r.free(&d.mesh, &o);
                }
            } else {
                r.free(&d.mesh, &p);
            }
        }
        if !r.parts.contains_key(&d.mesh) {
            // A texture may stay unknown for good (a group the game never
            // draws): the rest does not wait for it for ever.
            let since = *r.waiting.entry(d.mesh).or_insert(frame);
            if since + WAIT_FRAMES > frame && heights.iter().any(Option::is_none) {
                return false;
            }
            r.waiting.remove(&d.mesh);
            let relief: Vec<_> = heights.iter().map(|h| h.clone().flatten()).collect();
            let Some(src) = foliage.mesh(&d.mesh) else { return false };
            r.next_ticket += 1;
            let ticket = r.next_ticket;
            let any = relief.len() == src.groups.len() && relief.iter().any(Option::is_some);
            r.parts.insert(d.mesh, Part { ticket, base: 0, seen: frame, state: if any { State::Waiting } else { State::Plain }, stale: false });
            if any {
                let near = match r.near.get(&d.mesh) {
                    Some(me) => r.near.iter().filter(|(k, n)| **k != d.mesh && relief::touch(&n.bounds, &me.bounds)).map(|(_, n)| n.clone()).collect(),
                    None => Vec::new(),
                };
                r.ask(Job::Part { mesh: d.mesh, ticket, src, relief, near });
            }
            return false;
        }
        let part = r.parts.get_mut(&d.mesh).expect("checked");
        part.seen = frame;
        let (base, ticket) = (part.base, part.ticket);
        let State::Ready { topo, pieces, live } = &mut part.state else { return false };
        let Some(eye) = sor_native_rhi::eye_of(&d.camera.wc) else { return false };

        let mut jobs = Vec::new();
        let mut ready = true;
        let dist = |b| distance(eye, b);
        for (i, p) in pieces.iter_mut().enumerate() {
            let want = relief::pick_lod(dist(topo.bounds[i]), p.now);
            match &p.slots[want] {
                Slot::None => {
                    p.slots[want] = Slot::Asked;
                    jobs.push((dist(topo.bounds[i]), Job::Piece { mesh: d.mesh, ticket, topo: topo.clone(), piece: i, lod: want }));
                }
                Slot::Made(m) if r.sent == 0 || r.sent + m.built.triangles <= FRAME_TRIANGLES || sync() => {
                    let key = piece_key(base, i, want, d.mesh);
                    r.sent += m.built.triangles;
                    if let Some(b) = rhi.as_mut() {
                        b.upload_stage_mesh(key, &m.built.mesh);
                    }
                    if let Some(b) = backend.as_mut().filter(|_| wgpu_too) {
                        b.upload_stage_mesh(key, &m.built.mesh);
                    }
                    if let Some(t) = rt.as_mut() {
                        t.add_relief_mesh(key, m.rt.clone());
                    }
                    let bytes = m.built.mesh.vertices.len() * 32 + m.rt.bytes();
                    p.slots[want] = Slot::Live { since: frame, used: frame, triangles: m.built.triangles, bytes };
                }
                _ => {}
            }
            // Drawn from the frame after it was handed over: its ray
            // tracing structure is built by then.
            let usable = |s: &Slot| matches!(s, Slot::Live { since, .. } if *since < frame);
            if usable(&p.slots[want]) {
                p.now = Some(want);
            }
            ready &= p.now.is_some();
        }
        if ready {
            *live = true;
            draw_pieces(part, d, size, eye, frame, &mut r.tally, out, unseen);
        }
        // The nearest first.
        jobs.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, j) in jobs {
            r.ask(j);
        }
        if ready {
            if let Some(o) = r.old.remove(&d.mesh) {
                r.free(&d.mesh, &o);
            }
        }
        ready
    }

    /// Draws the pieces a part had before it was made again. False: none.
    fn relief_old(&mut self, d: &StageDraw, size: [f32; 2], frame: u64, out: &mut Vec<StageDraw>, unseen: &mut Vec<StageDraw>) -> bool {
        let r = &mut self.relief;
        let (Some(p), Some(eye)) = (r.old.get_mut(&d.mesh), sor_native_rhi::eye_of(&d.camera.wc)) else { return false };
        p.seen = frame;
        draw_pieces(p, d, size, eye, frame, &mut r.tally, out, unseen);
        true
    }

    /// Frees meshes no longer drawn (at the end of a frame).
    pub(crate) fn relief_end_frame(&mut self, frame: u64) {
        if !self.relief.busy() {
            return;
        }
        let r = &mut self.relief;
        if frame % 60 == 0 {
            let old: Vec<MeshKey> = r.parts.iter().chain(&r.old).filter(|(_, p)| p.seen + KEEP_FRAMES < frame).map(|(&k, _)| k).collect();
            for k in old {
                r.forget(&k);
            }
            for (mesh, p) in &mut r.parts {
                let State::Ready { pieces, .. } = &mut p.state else { continue };
                for (i, piece) in pieces.iter_mut().enumerate() {
                    for (l, s) in piece.slots.iter_mut().enumerate() {
                        let old = matches!(s, Slot::Live { used, .. } if used.saturating_add(KEEP_FRAMES) < frame);
                        if old && piece.now != Some(l) {
                            *s = Slot::None;
                            r.gone.push(piece_key(p.base, i, l, *mesh));
                        }
                    }
                }
            }
            if r.parts.is_empty() && r.waiting.is_empty() {
                r.heights.clear();
            }
        }
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() && (frame % 120 == 0 || sync()) {
            let (mut n, mut tris, mut bytes) = (0, 0u64, 0usize);
            for p in r.parts.values().chain(r.old.values()) {
                let State::Ready { pieces, .. } = &p.state else { continue };
                for s in pieces.iter().flat_map(|p| &p.slots) {
                    if let Slot::Live { triangles, bytes: b, .. } = s {
                        (n, tris, bytes) = (n + 1, tris + *triangles as u64, bytes + b);
                    }
                }
            }
            let t = r.tally;
            eprintln!(
                "3D walls: drawn {} pieces at detail {:?} ({} out of the picture), {} triangles; held {n} meshes, {tris} triangles, about {} MB",
                t.pieces.iter().sum::<u32>(),
                t.pieces,
                t.hidden,
                t.triangles,
                bytes >> 20
            );
        }
        r.tally = Tally::default();
        let gone = std::mem::take(&mut r.gone);
        if gone.is_empty() {
            return;
        }
        if let Some(b) = self.rhi.as_mut() {
            b.forget_meshes(&gone);
        }
        if let Some(b) = self.backend.as_mut() {
            b.forget_meshes(&gone);
        }
        if let Some(t) = self.rt.as_mut() {
            t.forget_meshes(&gone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_out_of_the_picture_are_hidden() {
        // Looks along +z from the origin; a 640x448 picture at (0, 0).
        let ws = [[320.0, 0.0, 0.0, 0.0], [0.0, 224.0, 0.0, 0.0], [320.0, 224.0, 1.0, 1.0], [0.0; 4]];
        let hid = |lo, hi| hidden(&ws, [0.0, 0.0], [640.0, 448.0], lo, hi);
        assert!(!hid([-10.0, -10.0, 50.0], [10.0, 10.0, 70.0]));
        assert!(hid([-10.0, -10.0, -70.0], [10.0, 10.0, -50.0]), "behind");
        assert!(hid([200.0, -10.0, 50.0], [220.0, 10.0, 70.0]), "beside");
        assert!(!hid([-900.0, -10.0, -900.0], [900.0, 10.0, 900.0]), "all around");
    }
}
