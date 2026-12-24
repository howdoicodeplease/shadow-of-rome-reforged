//! Pictures between the game's steps: cloth (`sor-machine`'s native cloth:
//! kilts, skirts, hems) between its last two steps.
//!
//! Cloth is simulated once a step and sent as a mesh in the part's bind
//! pose, a new key each step. The body under it moves with every picture;
//! the swing of the cloth would still change only at the steps. So each
//! picture gets a mesh of its own: the step before's moved towards the kept
//! one's. (Never past it: a guess could put the cloth through a leg.)

use std::collections::VecDeque;
use sor_fast::HashMap;

use sor_native::items::{MeshKey, ModelMesh, PartKey};
use sor_native::live_hud::Behind;
use sor_native::{Item, NativeFrame};

use crate::Renderer;

/// `sor-machine` native cloth's keys, and the ones made here (no guest
/// address is this high).
const CLOTH: u32 = 0xc10f_0000;
const LIVE: u32 = 0xc10e_0000;
/// Steps kept: the renderer may hold a few frames it has not drawn yet.
const STEPS: usize = 8;

/// One step's cloth: which part a mesh is of (and which of its meshes), and
/// back.
#[derive(Default)]
struct Step {
    /// Its [`NativeFrame::frame`].
    frame: u64,
    of: HashMap<MeshKey, (PartKey, usize)>,
    mesh: HashMap<(PartKey, usize), MeshKey>,
    data: HashMap<MeshKey, ModelMesh>,
}

#[derive(Default)]
pub(crate) struct State {
    on: bool,
    /// What the pictures drawn next show, in steps' frame numbers.
    at: Option<f64>,
    behind: Behind,
    steps: VecDeque<Step>,
    next: u32,
    /// This picture's meshes, by the kept one's key.
    made: HashMap<MeshKey, MeshKey>,
    /// Meshes blended so far.
    pub meshes: u64,
}

fn is_cloth(k: &MeshKey) -> bool {
    k.addr & 0xffff_0000 == CLOTH
}

/// `f` moved the share `a` of the way to `t`; `None`: not the same mesh.
fn mix(f: &ModelMesh, t: &ModelMesh, a: f32) -> Option<ModelMesh> {
    if f.batches != t.batches || f.vertices.len() != t.vertices.len() {
        return None;
    }
    let go = |f: [f32; 3], t: [f32; 3]| std::array::from_fn(|i| f[i] + (t[i] - f[i]) * a);
    let vertices = f
        .vertices
        .iter()
        .zip(&t.vertices)
        .map(|(f, t)| {
            let n: [f32; 3] = go(f.normal, t.normal);
            // As long as the kept one's: the light uses it as it is.
            let len = |n: [f32; 3]| n.iter().map(|x| x * x).sum::<f32>().sqrt();
            let k = if len(n) > 1e-6 { len(t.normal) / len(n) } else { 0.0 };
            let mut v = *t;
            v.pos = go(f.pos, t.pos);
            v.normal = if k > 0.0 { n.map(|x| x * k) } else { t.normal };
            v
        })
        .collect();
    Some(ModelMesh { vertices, batches: t.batches.clone() })
}

/// Which two of the steps `frames` (oldest first) `at` lies between, and how
/// far from the first to the second.
fn around(frames: impl DoubleEndedIterator<Item = u64> + ExactSizeIterator + Clone, at: f64) -> Option<(usize, usize, f32)> {
    let last = frames.len().checked_sub(2)?;
    let b = frames.clone().rposition(|f| f as f64 <= at).unwrap_or(0).min(last);
    let mut two = frames.skip(b);
    let (f, t) = (two.next()? as f64, two.next()? as f64);
    Some((b, b + 1, ((at - f) / (t - f).max(1.0)).clamp(0.0, 1.0) as f32))
}

impl Renderer {
    /// The moment of the pictures drawn next, in steps' frame numbers
    /// ([`NativeFrame::frame`]; 12.3: a share 0.3 after step 12): their cloth
    /// goes by it. `None`: by the replay's `alpha`, between the kept frame's
    /// step and the one before it.
    pub fn set_live_cloth(&mut self, moment: Option<f64>) {
        let s = &mut self.live_cloth;
        s.at = moment.zip(s.steps.back()).map(|(m, n)| s.behind.time(m, n.frame as f64));
    }

    /// Whether pictures between steps are drawn (else nothing is kept).
    pub(crate) fn live_cloth_on(&mut self, on: bool) {
        if self.live_cloth.on && !on {
            self.live_cloth_clear();
            self.live_cloth.steps.clear();
        }
        self.live_cloth.on = on;
    }

    /// A step's frame has come in.
    pub(crate) fn live_cloth_note(&mut self, f: &NativeFrame) {
        if !self.live_cloth.on {
            return;
        }
        let mut s = Step { frame: f.frame, data: f.uploads.iter().filter(|u| is_cloth(&u.0)).cloned().collect(), ..Default::default() };
        let mut n: HashMap<PartKey, usize> = HashMap::new();
        for e in &f.entries {
            let Item::Models(set) = &e.item else { continue };
            for d in set.draws.iter().filter(|d| is_cloth(&d.mesh)) {
                if s.of.contains_key(&d.mesh) {
                    continue;
                }
                let i = n.entry(d.part).or_default();
                s.of.insert(d.mesh, (d.part, *i));
                s.mesh.insert((d.part, *i), d.mesh);
                *i += 1;
            }
        }
        if self.live_cloth.steps.len() == STEPS {
            self.live_cloth.steps.pop_front();
        }
        self.live_cloth.steps.push_back(s);
    }

    /// Before a picture between steps: the last one's meshes go.
    pub(crate) fn live_cloth_clear(&mut self) {
        let gone: Vec<MeshKey> = std::mem::take(&mut self.live_cloth.made).into_values().collect();
        self.native_forget(&gone);
    }

    /// The mesh to draw instead of `k` at the share `a`.
    fn live_cloth_mesh(&mut self, kept: MeshKey, a: f32) -> Option<MeshKey> {
        let s = &mut self.live_cloth;
        if let Some(k) = s.made.get(&kept) {
            return Some(*k);
        }
        let i = s.steps.iter().rposition(|s| s.of.contains_key(&kept))?;
        let part = s.steps[i].of[&kept];
        let (b, i, a) = match s.at {
            Some(at) => around(s.steps.iter().map(|s| s.frame), at)?,
            None => (i.checked_sub(1)?, i, a),
        };
        let (was, k) = (s.steps[b].mesh.get(&part)?, s.steps[i].mesh.get(&part)?);
        let mesh = mix(s.steps[b].data.get(was)?, s.steps[i].data.get(k)?, a)?;
        if sor_fast::env::var_os("SOR_LIVE_HUD_LOG").is_some() {
            let v = |m: &ModelMesh| m.vertices.get(m.vertices.len() / 2).map(|v| v.pos);
            eprintln!("live cloth: step {i} of {} part {part:x?} a {a} {was:x?} {:?} -> {k:x?} {:?}", s.steps.len(), v(&s.steps[b].data[was]), v(&s.steps[i].data[k]));
        }
        s.next = s.next.wrapping_add(1);
        let key = MeshKey { addr: LIVE | (s.next & 0xffff), generation: s.next >> 16 };
        s.made.insert(kept, key);
        s.meshes += 1;
        // (Nothing held may still be recorded with the mesh before this one.)
        self.scene.start_recording();
        self.upload_meshes(&mut vec![(key, mesh)]);
        Some(key)
    }

    /// The kept item's cloth as it is at the share `a`.
    pub(crate) fn live_cloth_item(&mut self, item: &mut Item, a: f32) {
        // Without freeing meshes one by one they would pile up.
        if !self.live_cloth.on || !sor_native::frame::mesh_forget() {
            return;
        }
        let mut swap = |m: &mut MeshKey| {
            if is_cloth(m) {
                *m = self.live_cloth_mesh(*m, a).unwrap_or(*m);
            }
        };
        match item {
            Item::Models(s) => s.draws.iter_mut().for_each(|d| swap(&mut d.mesh)),
            Item::Model(d) => swap(&mut d.mesh),
            Item::Shadows(s) => s.casters.iter_mut().for_each(|c| swap(&mut c.draw.mesh)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_native::items::ModelVertex;

    fn mesh(x: f32, normal: [f32; 3]) -> ModelMesh {
        ModelMesh { vertices: vec![ModelVertex { pos: [x, 1.0, 2.0], normal, mat_a: 4, ..Default::default() }; 3], batches: vec![3] }
    }

    #[test]
    fn cloth_is_halfway_at_half() {
        let m = mix(&mesh(2.0, [1.0, 0.0, 0.0]), &mesh(4.0, [0.0, 1.0, 0.0]), 0.5).unwrap();
        assert_eq!(m.vertices[0].pos, [3.0, 1.0, 2.0]);
        let n = m.vertices[0].normal;
        assert!((n[0] - n[1]).abs() < 1e-6 && (n[0].hypot(n[1]) - 1.0).abs() < 1e-5, "{n:?}");
        assert_eq!(m.vertices[0].mat_a, 4);
    }

    #[test]
    fn a_moment_lies_between_its_steps() {
        let f = |at| around([10u64, 11, 13].into_iter(), at);
        assert_eq!(f(10.25), Some((0, 1, 0.25)));
        assert_eq!(f(12.0), Some((1, 2, 0.5)));
        // Never past what is known, never before it.
        assert_eq!(f(14.0), Some((1, 2, 1.0)));
        assert_eq!(f(9.0), Some((0, 1, 0.0)));
        assert_eq!(around([10u64].into_iter(), 10.0), None);
    }

    #[test]
    fn another_mesh_is_not_mixed() {
        let mut b = mesh(4.0, [0.0; 3]);
        b.batches = vec![2, 1];
        assert!(mix(&mesh(2.0, [0.0; 3]), &b, 0.5).is_none());
    }
}
