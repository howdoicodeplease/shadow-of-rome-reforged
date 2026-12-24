//! A moving model as one piece for the rays.
//!
//! A person is drawn in several parts (body, armour, helmet, cape), and each
//! was a mesh of its own to the rays: their boxes lie in one another, so a
//! ray near a person entered them all, and each had its own build every tick.
//! Here the parts of one model are built into one BLAS with a geometry each,
//! as [`super::join`] does for the level. What a ray hits stays the same.

use std::collections::{HashMap, HashSet};

use super::gpu::{Blas, BlasDesc};

/// Updates between builds from scratch (up to three more, so people do not
/// all come due together).
pub(super) const UPDATES: u32 = 6;

/// A moving mesh as placed this frame.
#[derive(Clone, Copy)]
pub(super) struct Part {
    /// The model it belongs to.
    pub who: u64,
    pub mesh: u64,
    pub mask: u8,
    pub desc: BlasDesc,
    /// What its triangles are: the same number, the same triangles.
    pub triangles: u64,
    /// Its vertices moved since it was last built.
    pub moved: bool,
}

struct Whole {
    blas: Blas,
    parts: Vec<(u64, BlasDesc)>,
    triangles: Vec<u64>,
    updates: u32,
    frame: u64,
}

/// One model to trace: `slots` are the placed instances of its geometries.
pub(super) struct Placed {
    pub blas: Blas,
    pub mask: u8,
    pub slots: Vec<usize>,
    /// Build it first; true when bringing its boxes along is enough.
    pub build: Option<bool>,
}

#[derive(Default)]
pub(super) struct People {
    kept: HashMap<(u64, u8), Whole>,
    frame: u64,
}

impl People {
    /// Everything goes; returns the BLASes to free.
    pub fn clear(&mut self) -> Vec<Blas> {
        self.kept.drain().map(|(_, w)| w.blas).collect()
    }

    /// Puts this frame's parts together (`parts[i]` is of placed instance i;
    /// `None` stays on its own, and so does a model of one part). `make`
    /// makes the BLAS of a model's meshes; those no longer used go to `dead`.
    pub fn plan(&mut self, parts: &[Option<Part>], mut make: impl FnMut(&[BlasDesc]) -> Blas, dead: &mut Vec<Blas>) -> Vec<Placed> {
        self.frame += 1;
        let frame = self.frame;
        // A mesh placed twice needs a BLAS of its own.
        let mut seen = HashSet::new();
        let twice: HashSet<u64> = parts.iter().flatten().map(|p| p.mesh).filter(|&m| !seen.insert(m)).collect();
        let mut at: HashMap<(u64, u8), usize> = HashMap::new();
        let mut groups: Vec<((u64, u8), Vec<usize>)> = Vec::new();
        for (i, p) in parts.iter().enumerate() {
            let Some(p) = p.filter(|p| !twice.contains(&p.mesh)) else { continue };
            let key = (p.who, p.mask);
            let g = *at.entry(key).or_insert_with(|| {
                groups.push((key, Vec::new()));
                groups.len() - 1
            });
            groups[g].1.push(i);
        }
        let mut out = Vec::new();
        for (key, slots) in groups {
            if slots.len() < 2 {
                continue;
            }
            let of = || slots.iter().map(|&s| parts[s].as_ref().expect("grouped above"));
            let same = self.kept.get(&key).is_some_and(|w| w.parts.len() == slots.len() && w.parts.iter().zip(of()).all(|(a, b)| a.0 == b.mesh && a.1 == b.desc));
            let triangles: Vec<u64> = of().map(|p| p.triangles).collect();
            let build = if !same {
                let blas = make(&of().map(|p| p.desc).collect::<Vec<_>>());
                let whole = Whole { blas, parts: of().map(|p| (p.mesh, p.desc)).collect(), triangles, updates: 0, frame };
                dead.extend(self.kept.insert(key, whole).map(|w| w.blas));
                Some(false)
            } else {
                let w = self.kept.get_mut(&key).expect("just seen");
                w.frame = frame;
                let update = w.triangles == triangles && w.updates < UPDATES + (key.0 % 4) as u32 && of().all(|p| p.desc.refit);
                of().any(|p| p.moved).then(|| {
                    w.updates = if update { w.updates + 1 } else { 0 };
                    w.triangles = triangles;
                    update
                })
            };
            out.push(Placed { blas: self.kept[&key].blas, mask: key.1, slots, build });
        }
        self.kept.retain(|_, w| {
            if w.frame != frame {
                dead.push(w.blas);
            }
            w.frame == frame
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(who: u64, mesh: u64, moved: bool) -> Option<Part> {
        let desc = BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: false, refit: true, micromap: None };
        Some(Part { who, mesh, mask: 1, desc, triangles: mesh, moved })
    }

    #[test]
    fn a_persons_parts_are_one_piece() {
        let (mut people, mut made, mut dead) = (People::default(), 0, Vec::new());
        let mut plan = |parts: &[Option<Part>], dead: &mut Vec<Blas>| {
            people.plan(
                parts,
                |d| {
                    assert!(d.len() > 1);
                    made += 1;
                    Blas(made)
                },
                dead,
            )
        };
        // Two people (parts mixed), one lone thing and a level piece.
        let all = |moved| [part(4, 1, moved), None, part(5, 2, moved), part(4, 3, moved), part(6, 4, moved), part(5, 5, moved)];
        let p = plan(&all(true), &mut dead);
        assert_eq!(p.iter().map(|p| (p.slots.clone(), p.build)).collect::<Vec<_>>(), [(vec![0, 3], Some(false)), (vec![2, 5], Some(false))]);
        // Moving: updates, then one build from scratch, not both at once.
        let mut scratch = Vec::new();
        for f in 0..16 {
            for (k, p) in plan(&all(true), &mut dead).iter().enumerate() {
                if p.build == Some(false) {
                    scratch.push((f, k));
                }
            }
        }
        assert_eq!(scratch, [(6, 0), (7, 1), (13, 0), (15, 1)]);
        // Standing still: nothing to do.
        assert!(plan(&all(false), &mut dead).iter().all(|p| p.build.is_none()));
        // Other triangles in a part: from scratch, in the same BLAS.
        let mut other = all(true);
        other[0].as_mut().unwrap().triangles = 9;
        assert_eq!(plan(&other, &mut dead)[0].build, Some(false));
        assert!(dead.is_empty());
        // The same mesh in two places stays out.
        let mut twice = all(true).to_vec();
        twice.push(part(4, 3, true));
        assert_eq!(plan(&twice, &mut dead).len(), 1);
        assert_eq!(std::mem::take(&mut dead), [Blas(1)]);
        plan(&all(true), &mut dead);
        // A part put away: a new piece; a person gone: theirs is freed.
        let mut fewer = all(true);
        fewer[2] = None;
        assert_eq!(plan(&fewer, &mut dead).len(), 1);
        assert_eq!(std::mem::take(&mut dead), [Blas(2)]);
        fewer[2] = part(4, 2, true);
        assert_eq!(plan(&fewer, &mut dead)[0].slots, [0, 2, 3]);
        assert_eq!(dead, [Blas(3)]);
    }
}
