//! Natural ground without hard joins (F1 "Texture edges"; env
//! `SOR_SEAMS=0|1` wins). See `sor_native::seams` for the method. Render
//! side only; raster, ray tracing and path tracing draw the same.
//!
//! The level's ground parts are collected as they are drawn. A worker makes
//! what grows over each of them, again whenever parts turn up; until then
//! the ground is drawn as the game has it. `SOR_SEAMS_SYNC=1`: made on the
//! render thread at once (tests).

use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use sor_fast::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use sor_native::items::{Blend, DepthTest, Mat4, Material, MeshKey, StageDraw, StageMesh, TexFunc, TexRef};
use sor_native::reference::stage_mirror;
use sor_native::seams::{self, Overlay, Part};

use super::foliage::Foliage;
use super::NativeScene;
use crate::Renderer;

static MODE: AtomicU32 = AtomicU32::new(1);

/// Hides the joins of natural ground, or leaves them as the game has them
/// (any thread).
pub fn set_enabled(on: bool) {
    MODE.store(on as u32, Ordering::Relaxed);
}

/// `SOR_SEAMS` (0/1) wins over [`set_enabled`].
pub fn enabled() -> bool {
    static V: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    let env = V.get_or_init(|| match std::env::var("SOR_SEAMS").ok()?.trim() {
        "1" | "on" => Some(true),
        "0" | "off" => Some(false),
        _ => None,
    });
    env.unwrap_or_else(|| MODE.load(Ordering::Relaxed) == 1)
}

fn sync() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_SEAMS_SYNC").is_ok_and(|v| v.trim() == "1"))
}

/// Vertices handed to the GPU per frame (at least one part's).
const FRAME_VERTICES: usize = 60_000;
/// Parts that turn up together are looked at together: this many frames
/// without a new one, but never longer than the second.
const QUIET_FRAMES: u64 = 3;
const LONGEST_WAIT: u64 = 30;
/// Overlays nearer than this can reach behind the eye: clipped exactly.
const CLIP_NEAR: f32 = 60.0;

struct Live {
    key: MeshKey,
    hash: u64,
    grounds: Vec<u8>,
    lo: [f32; 3],
    hi: [f32; 3],
}

type Made = (Vec<MeshKey>, Vec<Overlay>);

#[derive(Default)]
pub(crate) struct Seams {
    area: Option<u16>,
    /// The area's level parts by mesh; None: no ground in it.
    parts: HashMap<MeshKey, Option<Part>>,
    /// Where the parts stand (all in the level's own space).
    place: Option<Mat4>,
    placed_at: u64,
    /// A part turned up: first and last frame.
    new: Option<(u64, u64)>,
    job: Option<Receiver<Made>>,
    live: HashMap<MeshKey, Live>,
    /// Made, not on the GPU yet.
    queue: VecDeque<(MeshKey, Overlay, u64)>,
    /// How each ground was last drawn.
    materials: HashMap<u8, Material>,
    next_key: u32,
    gone: Vec<MeshKey>,
}

fn hash(o: &Overlay) -> u64 {
    let mut h = DefaultHasher::new();
    o.grounds.hash(&mut h);
    o.mesh.groups.hash(&mut h);
    for v in &o.mesh.vertices {
        (v.pos.map(f32::to_bits), v.uv, v.rgbf).hash(&mut h);
    }
    h.finish()
}

fn bounds(m: &StageMesh) -> ([f32; 3], [f32; 3]) {
    m.vertices.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), v| ([0, 1, 2].map(|k| lo[k].min(v.pos[k])), [0, 1, 2].map(|k| hi[k].max(v.pos[k]))))
}

impl Seams {
    fn clear(&mut self) {
        self.gone.extend(self.live.drain().map(|(_, l)| l.key));
        self.parts.clear();
        self.queue.clear();
        self.materials.clear();
        (self.place, self.new, self.job) = (None, None, None);
    }

    /// A mesh was sent (again) or dropped.
    pub(crate) fn forget(&mut self, mesh: &MeshKey) {
        if let Some(Some(_)) = self.parts.remove(mesh) {
            self.gone.extend(self.live.remove(mesh).map(|l| l.key));
            self.queue.retain(|(k, ..)| k != mesh);
            // One being made may hold it.
            self.job = None;
            self.new = self.new.or(Some((0, 0)));
        }
    }

    /// A level part is drawn; `ids`: its groups' textures as the game has
    /// them, None where not known (yet).
    fn meet(&mut self, d: &StageDraw, ids: &[Option<u64>], foliage: &Foliage, frame: u64) {
        let grounds: Vec<Option<u8>> = ids.iter().map(|id| id.and_then(seams::ground)).collect();
        match self.parts.get(&d.mesh) {
            None => {}
            Some(None) if grounds.iter().all(Option::is_none) => return,
            Some(Some(p)) if grounds.iter().zip(&p.grounds).all(|(g, k)| g.is_none() || g == k) => return,
            _ => {}
        }
        if grounds.iter().all(Option::is_none) {
            self.parts.insert(d.mesh, None);
            return;
        }
        // Something that moves, or a reflection, is no part of the ground.
        if stage_mirror(d.program) {
            return;
        }
        if self.placed_at != frame || self.place.is_none() {
            (self.place, self.placed_at) = (Some(d.camera.ws), frame);
        }
        if self.place != Some(d.camera.ws) {
            return;
        }
        let Some(mesh) = foliage.mesh(&d.mesh) else { return };
        if mesh.groups.len() != grounds.len() {
            return;
        }
        let old = self.parts.get_mut(&d.mesh).and_then(Option::take).map(|p| p.grounds);
        let grounds = grounds.into_iter().enumerate().map(|(i, g)| g.or_else(|| old.as_ref()?[i])).collect();
        self.parts.insert(d.mesh, Some(Part { mesh, grounds }));
        self.new = Some((self.new.map_or(frame, |n| n.0), frame));
    }

    /// Starts and ends the worker's jobs. True: something was made.
    fn work(&mut self, frame: u64) -> bool {
        let made = match self.job.as_ref().map(Receiver::try_recv) {
            Some(Ok(m)) => Some(m),
            Some(Err(TryRecvError::Empty)) => return false,
            _ => None,
        };
        self.job = None;
        let any = made.is_some();
        if let Some(m) = made {
            self.take(m);
        }
        let due = self.new.is_some_and(|(first, last)| last + QUIET_FRAMES <= frame || first + LONGEST_WAIT <= frame);
        if due || (sync() && self.new.is_some()) {
            self.new = None;
            let mut parts: Vec<(MeshKey, Part)> = self.parts.iter().filter_map(|(k, p)| Some((*k, p.clone()?))).collect();
            parts.sort_unstable_by_key(|p| p.0);
            let run = move || -> Made {
                let t = std::time::Instant::now();
                let (keys, parts): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
                let made = seams::build(&parts);
                if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
                    let v: usize = made.iter().map(|o| o.mesh.vertices.len()).sum();
                    eprintln!("ground joins: {} parts, {} with overlays, {} triangles, {:.0} ms", parts.len(), made.len(), v / 3, t.elapsed().as_secs_f32() * 1e3);
                }
                (keys, made)
            };
            if sync() {
                self.take(run());
                return true;
            }
            let (tx, rx) = channel();
            // Without a thread the joins stay as they are.
            if std::thread::Builder::new().name("ground joins".into()).spawn(move || tx.send(run())).is_ok() {
                self.job = Some(rx);
            }
        }
        any
    }

    fn take(&mut self, (keys, made): Made) {
        self.queue.clear();
        let mut kept = sor_fast::HashSet::new();
        for o in made {
            let (part, h) = (keys[o.part], hash(&o));
            kept.insert(part);
            if self.live.get(&part).is_none_or(|l| l.hash != h) {
                self.queue.push_back((part, o, h));
            }
        }
        let over: Vec<MeshKey> = self.live.keys().filter(|k| !kept.contains(*k)).copied().collect();
        self.gone.extend(over.iter().filter_map(|k| self.live.remove(k)).map(|l| l.key));
    }
}

/// A group nothing is drawn for.
/// A group that draws nothing.
pub(crate) fn nothing() -> Material {
    Material { texture: Some(TexRef::Gs { tex0: 0, texa: 0 }), ..Default::default() }
}

impl Renderer {
    /// Whether this frame hides the ground's joins; once per level set.
    pub(crate) fn seams_on(&mut self) -> bool {
        // The older renderer has no overlays.
        let on = enabled() && self.scene.rhi.is_some();
        let area = self.native.values().next_back().map(|f| f.area);
        let s = &mut self.scene;
        if s.seams.area != area || !on {
            if !s.seams.parts.is_empty() {
                s.seams.clear();
            }
            s.seams.area = area;
        }
        if !on {
            if let Some(r) = s.rhi.as_mut() {
                r.prep().grounds.clear();
            }
            if let Some(rt) = s.rt.as_mut() {
                rt.grounds.clear();
            }
        }
        on
    }
}

impl NativeScene {
    /// A level part as this frame draws it, its textures resolved. `ids`:
    /// the game's textures of its groups.
    pub(crate) fn seams_meet(&mut self, d: &StageDraw, ids: &[Option<u64>], frame: u64, seen: bool) {
        self.seams.meet(d, ids, &self.foliage, frame);
        for (m, id) in d.groups.iter().zip(ids) {
            let (Some(g), Some(TexRef::Native(k))) = (id.and_then(seams::ground), m.texture) else { continue };
            if seams::GROUNDS[g as usize].kind == seams::Kind::Root {
                continue;
            }
            if let Some(r) = self.rhi.as_mut() {
                r.prep().grounds.insert(k, g);
            }
            if let Some(rt) = self.rt.as_mut() {
                rt.grounds.insert(k, g);
            }
            if seen && m.repeat && m.tfx == TexFunc::Modulate {
                self.seams.materials.insert(g, *m);
            }
        }
    }

    /// Hands finished overlays to the GPU.
    pub(crate) fn seams_pump(&mut self, frame: u64) {
        self.seams.work(frame);
        let mut sent = 0;
        while let Some((part, o, hash)) = self.seams.queue.pop_front() {
            if sent > 0 && sent + o.mesh.vertices.len() > FRAME_VERTICES && !sync() {
                self.seams.queue.push_front((part, o, hash));
                break;
            }
            sent += o.mesh.vertices.len();
            let key = seams::key(self.seams.next_key);
            self.seams.next_key = self.seams.next_key.wrapping_add(1);
            if let Some(b) = self.rhi.as_mut() {
                b.upload_stage_mesh(key, &o.mesh);
            }
            if let Some(t) = self.rt.as_mut() {
                t.add_stage_mesh(key, &o.mesh);
            }
            let (lo, hi) = bounds(&o.mesh);
            if let Some(l) = self.seams.live.insert(part, Live { key, hash, grounds: o.grounds, lo, hi }) {
                self.seams.gone.push(l.key);
            }
        }
    }

    /// What grows over a part, to be drawn right after it.
    pub(crate) fn seams_over(&self, d: &StageDraw) -> Option<StageDraw> {
        let l = self.seams.live.get(&d.mesh).filter(|_| !stage_mirror(d.program))?;
        let rhi = self.rhi.as_ref()?;
        let base = d.groups.first()?;
        let fog = d.groups.iter().find_map(|m| m.fog);
        let groups: Vec<Material> = l
            .grounds
            .iter()
            .map(|g| match self.seams.materials.get(g) {
                Some(m) if matches!(m.texture, Some(TexRef::Native(k)) if rhi.has_texture(k)) => {
                    Material { blend: Blend::Alpha, depth_test: DepthTest::GreaterEqual, depth_write: false, alpha_ref: None, alpha_fail: true, fog, filter: base.filter, ..*m }
                }
                _ => nothing(),
            })
            .collect();
        if groups.iter().all(|m| matches!(m.texture, Some(TexRef::Gs { .. }))) {
            return None;
        }
        let eye = sor_native_rhi::eye_of(&d.camera.wc)?;
        let far = (0..3).map(|k| (l.lo[k] - eye[k]).max(eye[k] - l.hi[k]).max(0.0).powi(2)).sum::<f32>().sqrt();
        Some(StageDraw { mesh: l.key, groups, clip: far < CLIP_NEAR, ..d.clone() })
    }

    /// Frees overlays no longer drawn (at the end of a frame).
    pub(crate) fn seams_end_frame(&mut self) {
        let gone = std::mem::take(&mut self.seams.gone);
        if gone.is_empty() {
            return;
        }
        if let Some(b) = self.rhi.as_mut() {
            b.forget_meshes(&gone);
        }
        if let Some(t) = self.rt.as_mut() {
            t.forget_meshes(&gone);
        }
    }
}
