//! Foliage wind and denser grass on native level parts (F1 > Display >
//! "Foliage wind and grass", display.ini `foliage`; env `SOR_FOLIAGE=0|1`
//! wins). See `sor_native::foliage` for the method. Render side only.
//!
//! A level mesh with plant or grass groups is drawn from a copy: plant
//! vertices moved by the wind, and grass tufts appended as extra groups
//! (each with the ground group's material on the blade texture). The copy
//! is re-sent every frame under a key of its own; ray tracing keeps the
//! game's mesh (it is collected before the swap).

use sor_fast::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use sor_native::crowd::Texture;
use sor_native::foliage::{self as fo, Kind};
use sor_native::items::{Blend, Filter, MeshKey, StageMesh, StageProgram, StageSet, TexFunc, TexRef};

use super::NativeScene;

static MODE: AtomicU32 = AtomicU32::new(u32::MAX);

/// Turns foliage wind and grass on or off (any thread).
pub fn set_enabled(on: bool) {
    MODE.store(on as u32, Ordering::Relaxed);
}

/// `SOR_FOLIAGE` (0/1) wins over [`set_enabled`]; off until set.
pub fn enabled() -> bool {
    match sor_fast::env::var("SOR_FOLIAGE").ok().as_deref().map(str::trim) {
        Some("1") | Some("on") => return true,
        Some("0") | Some("off") => return false,
        _ => {}
    }
    MODE.load(Ordering::Relaxed) == 1
}

/// Copies keys: no guest address or other native key is this high.
const FOLIAGE_ADDR: u32 = 0xf011_0000;
const FOLIAGE_GEN: u32 = 0xf011_f011;

/// What a mesh's copy holds.
struct Plan {
    /// The game's mesh plus the tufts (appended groups, in `tufts` order).
    base: StageMesh,
    /// Plant groups: vertex range, sway weight per vertex, amplitude.
    plants: Vec<(std::ops::Range<usize>, Vec<f32>, f32)>,
    /// Appended tuft groups: (the ground group they grew from, range).
    tufts: Vec<(usize, std::ops::Range<usize>)>,
    key: MeshKey,
}

#[derive(Default)]
pub(crate) struct Foliage {
    /// Level meshes as sent (CPU copies).
    meshes: HashMap<MeshKey, Arc<StageMesh>>,
    /// Texture content id -> kind, and a ground texture's texels.
    kinds: HashMap<u64, (Kind, Option<Arc<Texture>>)>,
    plans: HashMap<MeshKey, Option<Arc<Plan>>>,
    /// Frame each copy was last sent.
    sent: HashMap<MeshKey, u64>,
    next: u32,
}

impl Foliage {
    /// A level mesh as sent.
    pub(crate) fn mesh(&self, k: &MeshKey) -> Option<Arc<StageMesh>> {
        self.meshes.get(k).cloned()
    }

    /// A level mesh the frame sends.
    pub(crate) fn note(&mut self, key: MeshKey, mesh: &StageMesh) {
        self.plans.remove(&key);
        self.meshes.insert(key, Arc::new(mesh.clone()));
    }

    /// The kind of the texture a group draws with (content id `id`),
    /// worked out once from its texels.
    /// Whether `id` was classified already.
    pub(crate) fn known(&self, id: u64) -> bool {
        self.kinds.contains_key(&id)
    }

    pub(crate) fn kind(&mut self, id: u64, texels: impl FnOnce() -> Option<(u32, u32, Vec<u32>)>) -> Kind {
        if let Some(k) = self.kinds.get(&id) {
            return k.0;
        }
        let Some((w, h, t)) = texels() else { return Kind::Other };
        let k = fo::classify(&t);
        let tex = (k != Kind::Other).then(|| Arc::new(Texture { id, width: w, height: h, texels: t }));
        if sor_fast::env::var_os("SOR_FOLIAGE_TRACE").is_some() && k != Kind::Other {
            eprintln!("foliage: texture {id:016x} {w}x{h} is {k:?}");
        }
        self.kinds.insert(id, (k, tex));
        k
    }
}

impl NativeScene {
    /// Swaps level parts with plants or grass for their swaying copies
    /// (after ray tracing collected the game's). `texs` holds each draw's
    /// groups' content ids, as `draw_stage` resolved them.
    pub(crate) fn foliage_apply(&mut self, set: &mut StageSet, frame: u64, wgpu_too: bool) {
        if !enabled() {
            return;
        }
        let t = frame as f32 / 60.0;
        let mut used_blades = false;
        for d in &mut set.draws {
            let ids: Vec<Option<u64>> = d.groups.iter().map(|m| if let Some(TexRef::Native(id)) = m.texture { Some(id) } else { None }).collect();
            let plan = match self.foliage.plans.get(&d.mesh) {
                Some(p) => p.clone(),
                None => {
                    let p = self.foliage_plan(d.mesh, &ids, d.program);
                    self.foliage.plans.insert(d.mesh, p.clone());
                    p
                }
            };
            let Some(plan) = plan else { continue };
            // This frame's copy, once.
            if self.foliage.sent.get(&plan.key) != Some(&frame) {
                self.foliage.sent.insert(plan.key, frame);
                let mut m = plan.base.clone();
                for (r, w, amp) in &plan.plants {
                    for (v, &k) in m.vertices[r.clone()].iter_mut().zip(w) {
                        if k > 0.0 {
                            let o = fo::wind(t, v.pos, amp * k);
                            v.pos[0] += o[0];
                            v.pos[2] += o[1];
                        }
                    }
                }
                for (_, r) in &plan.tufts {
                    for (i, v) in m.vertices[r.clone()].iter_mut().enumerate() {
                        if i % 4 < 2 {
                            let o = fo::wind(t, v.pos, 7.0);
                            v.pos[0] += o[0];
                            v.pos[2] += o[1];
                        }
                    }
                }
                if let Some(r) = self.rhi.as_mut() {
                    r.upload_stage_mesh(plan.key, &m);
                }
                if wgpu_too {
                    if let Some(be) = self.backend.as_mut() {
                        be.upload_stage_mesh(plan.key, &m);
                    }
                }
            }
            d.mesh = plan.key;
            for (g, _) in &plan.tufts {
                let mut m = d.groups[*g];
                m.texture = Some(TexRef::Native(fo::BLADE_ID));
                m.blend = Blend::Opaque;
                m.alpha_ref = Some(0x40);
                m.alpha_fail = false;
                m.tcc = true;
                m.tfx = TexFunc::Modulate;
                m.repeat = false;
                m.filter = Filter::Linear;
                d.groups.push(m);
                used_blades = true;
            }
        }
        if used_blades {
            self.held.entry(fo::BLADE_ID).or_insert_with(|| {
                Arc::new(Texture { id: fo::BLADE_ID, width: fo::BLADE_W, height: fo::BLADE_H, texels: fo::blade_texture() })
            });
            self.held_texture(fo::BLADE_ID, frame, wgpu_too);
        }
        if frame % 600 == 0 {
            // Forget copies of meshes no longer drawn.
            let stale: Vec<MeshKey> = self.foliage.sent.iter().filter(|(_, &f)| f + 600 < frame).map(|(&k, _)| k).collect();
            for k in stale {
                self.foliage.sent.remove(&k);
            }
        }
    }

    fn foliage_plan(&mut self, key: MeshKey, ids: &[Option<u64>], program: StageProgram) -> Option<Arc<Plan>> {
        let mesh = self.foliage.meshes.get(&key)?.clone();
        if ids.len() != mesh.groups.len() {
            return None;
        }
        let mut base = (*mesh).clone();
        let mut plants = Vec::new();
        let mut tufts = Vec::new();
        let two_sided = matches!(program, StageProgram::PrelitBackFace | StageProgram::LitBackFace);
        for (g, id) in ids.iter().enumerate() {
            let Some(id) = id else { continue };
            let Some((kind, tex)) = self.foliage.kinds.get(id).cloned() else { continue };
            let flat = fo::is_flat(&mesh, g);
            match kind {
                Kind::Plant if !flat => {
                    let (w, amp) = fo::plant_weights(&mesh, g);
                    plants.push((fo::group_range(&mesh, g), w, amp));
                }
                Kind::Plant | Kind::Ground if flat => {
                    let Some(tex) = tex.or_else(|| self.foliage.kinds.get(id).and_then(|k| k.1.clone())) else { continue };
                    let opts = fo::Tufts { two_sided, ..Default::default() };
                    let vs = fo::tufts(&mesh, g, &fo::Texels { width: tex.width, height: tex.height, texels: &tex.texels }, opts, key.addr ^ (g as u32) << 20);
                    if vs.is_empty() {
                        continue;
                    }
                    let s = base.vertices.len();
                    base.vertices.extend_from_slice(&vs);
                    base.groups.push(vs.len() as u32);
                    tufts.push((g, s..base.vertices.len()));
                }
                _ => {}
            }
        }
        if plants.is_empty() && tufts.is_empty() {
            return None;
        }
        self.foliage.next += 1;
        let n = self.foliage.next;
        let key = MeshKey { addr: FOLIAGE_ADDR | (n & 0xffff), generation: FOLIAGE_GEN ^ (n >> 16) };
        if sor_fast::env::var_os("SOR_FOLIAGE_TRACE").is_some() {
            let tv: usize = tufts.iter().map(|(_, r)| r.len()).sum();
            eprintln!("foliage: mesh {:08x}: {} plant groups, {} tuft groups ({} tufts)", key.addr, plants.len(), tufts.len(), tv / 8);
        }
        Some(Arc::new(Plan { base, plants, tufts, key }))
    }
}
