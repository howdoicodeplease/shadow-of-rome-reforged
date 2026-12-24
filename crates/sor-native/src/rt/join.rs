//! The level as one piece for the rays.
//!
//! Every texture group of the level is a mesh of its own, and their boxes
//! overlap everywhere (a street's walls, trims, beams and floor each span
//! the street). With a BLAS each, a ray enters six to eight of them where
//! it needs one, and starts over in each. So the meshes that stand still
//! are also built into one BLAS with a geometry per mesh
//! ([`create_joined_blas`](super::gpu::RtGpu::create_joined_blas)), and the instance table gets a run of
//! entries that a hit finds by its geometry index.
//!
//! What a ray hits does not change: the same triangles at the same places,
//! cut-out ones still asking the texture. The separate BLASes stay, so a
//! frame that lacks one of the joined meshes is traced as before while a
//! new set settles.

use std::collections::{HashMap, HashSet};

use super::gpu::Blas;
use super::scene::RtInstance;

/// Frames in a row a mesh must have been placed before it is joined.
const SETTLED: u32 = 8;
/// Meshes that came after the last join wait for this many frames, so a
/// level still loading is not joined again for every piece.
const REJOIN: u64 = 30;
/// A mesh gone for this many frames is left out: the level is joined again
/// without it, though not within [`AGAIN`] frames of the last time. (Joining
/// costs about what tracing the pieces apart costs in one frame.)
const GONE: u32 = 2;
const AGAIN: u64 = 8;
/// A mesh that broke the joined piece this often by going missing stays
/// separate, until it has been there for [`FORGIVEN`] frames in a row.
const FLAKY: u32 = 3;
const FORGIVEN: u32 = 600;

/// How far a mesh may be from where it was made and still count as there:
/// turned (2e-6 is 0.04 units at the far end of a 20000 unit street) and
/// moved (a person is about 180 units tall).
const NEAR_TURN: f32 = 2e-6;
const NEAR_MOVE: f32 = 0.02;

/// A mesh and the place it stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Part {
    pub mesh: u64,
    place: Place,
}

/// What the meshes of one joined piece share: its instance's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Place {
    transform: [u32; 12],
    mask: u8,
}

impl Part {
    pub fn new(i: &RtInstance) -> Self {
        // The level's place is worked out back from the camera's matrices,
        // so its last digits change with every camera move.
        let here = i.transform.iter().zip(RtInstance::IDENTITY).enumerate().all(|(k, (a, b))| (a - b).abs() <= if k % 4 == 3 { NEAR_MOVE } else { NEAR_TURN });
        let transform = if here { RtInstance::IDENTITY } else { i.transform };
        // -0.0 and 0.0 are the same place.
        Part { mesh: i.mesh, place: Place { transform: transform.map(|v| (v + 0.0).to_bits()), mask: i.mask } }
    }
}

struct Seen {
    frames: u32,
    last: u64,
    broke: u32,
    /// Asked for its texture's holes at some time. It keeps being asked: a
    /// level piece out of view comes without its texture, and then has none.
    cutout: bool,
}

/// One joined piece.
pub(super) struct Joined {
    pub blas: Blas,
    pub parts: Vec<Part>,
    /// Which of them were built to be asked for holes.
    cutout: Vec<bool>,
    pub transform: [f32; 12],
    pub mask: u8,
}

/// What this frame's level is traced as.
#[derive(Default)]
pub(super) struct Plan {
    /// Joined pieces to use: index into [`Join::pieces`], and for each of
    /// its parts the placed instance that is it.
    pub use_pieces: Vec<(usize, Vec<usize>)>,
    /// Placed instances traced on their own, in order.
    pub alone: Vec<usize>,
    /// Pieces made this frame, to build first.
    pub build: Vec<usize>,
}

impl Plan {
    /// Every one of `n` instances on its own.
    pub fn separate(n: usize) -> Self {
        Plan { alone: (0..n).collect(), ..Plan::default() }
    }
}

#[derive(Default)]
pub(super) struct Join {
    seen: HashMap<Part, Seen>,
    pub pieces: Vec<Joined>,
    frame: u64,
    joined_at: u64,
    /// Frames in a row a piece has lacked a part.
    away: u32,
}

impl Join {
    /// Everything goes (area load); returns the BLASes to free.
    pub fn clear(&mut self) -> Vec<Blas> {
        self.seen.clear();
        self.joined_at = 0;
        self.away = 0;
        self.pieces.drain(..).map(|p| p.blas).collect()
    }

    /// Sorts this frame's instances into joined pieces and the rest.
    /// `joinable` says whether an instance's mesh stands still and has no
    /// micromap; `make` makes the BLAS of a piece's meshes (and which of them
    /// are cut-out); replaced ones go to `dead`.
    pub fn plan(&mut self, placed: &[RtInstance], joinable: impl Fn(&RtInstance) -> bool, mut make: impl FnMut(&[(u64, bool)]) -> Blas, dead: &mut Vec<Blas>) -> Plan {
        self.frame += 1;
        let frame = self.frame;
        // The first instance of each part; a second one in the same place
        // stays on its own.
        let mut at: HashMap<Part, usize> = HashMap::with_capacity(placed.len());
        let mut order = Vec::new();
        for (i, inst) in placed.iter().enumerate() {
            if !joinable(inst) {
                continue;
            }
            let part = Part::new(inst);
            if let std::collections::hash_map::Entry::Vacant(e) = at.entry(part) {
                e.insert(i);
                order.push(part);
            }
        }
        for part in &order {
            let s = self.seen.entry(*part).or_insert(Seen { frames: 0, last: frame, broke: 0, cutout: false });
            s.frames = if s.last + 1 >= frame { s.frames.saturating_add(1) } else { 1 };
            s.last = frame;
            if s.frames >= FORGIVEN {
                s.broke = 0;
            }
            s.cutout |= placed[at[part]].cutout;
        }
        // Things that move get a new place, and so an entry, every frame.
        if frame % 256 == 0 {
            self.seen.retain(|_, s| s.last + 600 > frame);
        }
        // A piece needs all its parts. While one is away the piece is not
        // used; when it stays away, the rest is joined again without it.
        let mut away = false;
        for part in self.pieces.iter().flat_map(|p| &p.parts).filter(|p| !at.contains_key(p)) {
            away = true;
            if let Some(s) = self.seen.get_mut(part) {
                // Once for each time it went.
                if s.last + 1 == frame {
                    s.broke += 1;
                }
            }
        }
        self.away = if away { self.away + 1 } else { 0 };
        // Holes nobody had asked about when it was built.
        let holes: Vec<bool> = self.pieces.iter().map(|p| p.parts.iter().zip(&p.cutout).any(|(part, &c)| !c && self.seen.get(part).is_some_and(|s| s.cutout))).collect();
        let mut plan = Plan::default();
        let since = if self.joined_at == 0 { REJOIN } else { frame - self.joined_at };
        if since >= AGAIN {
            let joined: HashSet<Part> = self.pieces.iter().flat_map(|p| &p.parts).copied().collect();
            // In a piece and here again counts as settled.
            let steady = |p: &Part| self.seen.get(p).is_some_and(|s| s.broke < FLAKY && (s.frames >= SETTLED || joined.contains(p)));
            let mut places: Vec<(Place, Vec<Part>)> = Vec::new();
            for p in order.iter().filter(|p| steady(p)) {
                match places.iter_mut().find(|(place, _)| *place == p.place) {
                    Some((_, v)) => v.push(*p),
                    None => places.push((p.place, vec![*p])),
                }
            }
            places.retain(|(_, v)| v.len() > 1);
            let more = since >= REJOIN && places.iter().flat_map(|(_, v)| v).any(|p| !joined.contains(p));
            let fewer = self.away >= GONE || holes.contains(&true) || joined.iter().any(|p| self.seen.get(p).is_some_and(|s| s.broke >= FLAKY));
            if !places.is_empty() && (more || fewer) {
                dead.extend(self.pieces.drain(..).map(|p| p.blas));
                for (place, parts) in places {
                    let cutout: Vec<bool> = parts.iter().map(|p| self.seen[p].cutout).collect();
                    let blas = make(&parts.iter().zip(&cutout).map(|(p, &c)| (p.mesh, c)).collect::<Vec<_>>());
                    plan.build.push(self.pieces.len());
                    self.pieces.push(Joined { blas, parts, cutout, transform: place.transform.map(f32::from_bits), mask: place.mask });
                }
                self.joined_at = frame;
                self.away = 0;
            }
        }
        let mut taken = vec![false; placed.len()];
        for (n, p) in self.pieces.iter().enumerate() {
            // (One made this frame knows them all.)
            if plan.build.is_empty() && holes[n] {
                continue;
            }
            let Some(slots) = p.parts.iter().map(|part| at.get(part).copied()).collect::<Option<Vec<usize>>>() else {
                continue;
            };
            for &s in &slots {
                taken[s] = true;
            }
            plan.use_pieces.push((n, slots));
        }
        plan.alone = (0..placed.len()).filter(|&i| !taken[i]).collect();
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pbr::PbrId;

    /// Runs frames of instances through a [`Join`]; BLASes are numbers.
    struct Run {
        join: Join,
        made: std::cell::Cell<u32>,
        freed: Vec<Blas>,
    }

    impl Run {
        fn new() -> Self {
            Run { join: Join::default(), made: std::cell::Cell::new(100), freed: Vec::new() }
        }

        fn frame(&mut self, placed: &[RtInstance]) -> Plan {
            let made = &self.made;
            let plan = self.join.plan(placed, |i| i.mesh < 1000, |parts| {
                assert!(parts.len() > 1);
                made.set(made.get() + 1);
                Blas(made.get())
            }, &mut self.freed);
            // Every instance is traced once.
            let mut all: Vec<usize> = plan.alone.iter().copied().chain(plan.use_pieces.iter().flat_map(|p| p.1.iter().copied())).collect();
            all.sort_unstable();
            assert_eq!(all, (0..placed.len()).collect::<Vec<_>>());
            for (n, slots) in &plan.use_pieces {
                let p = &self.join.pieces[*n];
                for (part, &s) in p.parts.iter().zip(slots) {
                    assert_eq!(*part, Part::new(&placed[s]));
                    assert_eq!(p.mask, placed[s].mask);
                    assert!(p.transform.iter().zip(placed[s].transform).all(|(a, b)| (a - b).abs() < 1e-3));
                }
            }
            plan
        }
    }

    fn at(mesh: u64) -> RtInstance {
        RtInstance::new(mesh, PbrId(0))
    }

    #[test]
    fn a_still_level_is_joined_and_people_are_not() {
        let mut r = Run::new();
        // Three level meshes (one with -0.0 in its place) and two people.
        let mut level = vec![at(1), at(5000), at(2), at(3), at(5001)];
        level[2].transform[1] = -0.0;
        for _ in 0..SETTLED - 1 {
            assert!(r.frame(&level).use_pieces.is_empty());
        }
        let plan = r.frame(&level);
        assert_eq!((plan.build.len(), plan.use_pieces.len(), plan.alone), (1, 1, vec![1, 4]));
        for _ in 0..200 {
            let plan = r.frame(&level);
            assert!(plan.build.is_empty() && plan.use_pieces.len() == 1);
        }
        assert!(r.freed.is_empty());
        assert_eq!(r.join.clear(), vec![Blas(101)]);
    }

    #[test]
    fn the_cameras_rounding_does_not_part_the_level() {
        let mut r = Run::new();
        let mut plan = Plan::default();
        for f in 0..20u32 {
            let e = (f as f32 * 1.7).sin();
            let mut level = vec![at(1), at(2)];
            for i in &mut level {
                i.transform[0] += e * 6e-8;
                i.transform[3] = e * 2.4e-4;
                i.transform[6] = -e * 6e-8;
            }
            plan = r.frame(&level);
        }
        assert_eq!((plan.use_pieces.len(), r.join.pieces[0].transform), (1, RtInstance::IDENTITY));
    }

    #[test]
    fn a_missing_mesh_splits_the_level_for_that_frame_only() {
        let mut r = Run::new();
        let level = [at(1), at(2), at(3)];
        for _ in 0..50 {
            r.frame(&level);
        }
        assert!(r.frame(&level[..2]).use_pieces.is_empty());
        let plan = r.frame(&level);
        assert!(plan.use_pieces.len() == 1 && plan.build.is_empty());
        // Gone for good: joined again without it.
        let mut builds = 0;
        for _ in 0..60 {
            builds += r.frame(&level[..2]).build.len();
        }
        assert_eq!(builds, 1);
        assert_eq!(r.frame(&level[..2]).use_pieces[0].1.len(), 2);
        assert_eq!(r.freed, vec![Blas(101)]);
    }

    #[test]
    fn a_blinking_mesh_is_left_out() {
        let mut r = Run::new();
        let level = [at(1), at(2), at(3)];
        for f in 0..400 {
            r.frame(if f % 40 == 39 { &level[..2] } else { &level });
        }
        let plan = r.frame(&level);
        assert_eq!((plan.use_pieces[0].1.len(), plan.alone), (2, vec![2]));
    }

    #[test]
    fn a_cut_out_mesh_stays_one_out_of_view() {
        let mut r = Run::new();
        let level = |cutout| [at(1), at(2), RtInstance { cutout, ..at(3) }];
        for _ in 0..50 {
            r.frame(&level(false));
        }
        // Seen for the first time: not through the piece that has no holes.
        assert!(r.frame(&level(true)).build.len() == 1);
        r.join.joined_at = r.join.frame;
        for f in 0..60 {
            let plan = r.frame(&level(f % 2 == 0));
            assert!(plan.build.is_empty() && plan.use_pieces.len() == 1);
        }
        assert_eq!(r.join.pieces[0].cutout, [false, false, true]);
    }

    #[test]
    fn moving_things_and_later_meshes() {
        let mut r = Run::new();
        let mut door = at(9);
        let mut builds = 0;
        for f in 0..120u32 {
            door.transform[3] = f as f32;
            let mut v = vec![at(1), at(2), door];
            if f > 20 {
                v.push(at(3));
                let mut c = at(4);
                c.cutout = true;
                v.push(c);
                // The same mesh twice in one place.
                v.push(at(3));
            }
            builds += r.frame(&v).build.len();
        }
        assert_eq!(builds, 2);
        door.transform[3] = 500.0;
        let plan = r.frame(&[at(1), at(2), door, at(3), RtInstance { cutout: true, ..at(4) }, at(3)]);
        assert_eq!((plan.use_pieces[0].1.clone(), plan.alone), (vec![0, 1, 3, 4], vec![2, 5]));
    }
}
