//! The marks the PC lays over people (the lock-on wreath, co-op name tags,
//! Team Fights' arrows) on pictures drawn between two game steps
//! (`crate::game::game_step`): each goes with its person and with the
//! picture's own camera, and is shown with that picture.

use std::collections::VecDeque;

use super::*;
use sor_machine::live::Poses;
use sor_native::items::Mat4;

/// `classMODEL` in a character's work.
const MODEL: u32 = sor_machine::live_pose::MODEL;
/// Marks of steps and pictures still on their way.
const KEEP: usize = 8;

/// A point that goes with a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Held {
    pub work: u32,
    pub point: [f32; 3],
    /// With the hips (the first joint), not with where the model stands.
    pub hips: bool,
}

/// What a step marks.
#[derive(Debug, Clone, Default)]
pub(super) struct Marked {
    pub wreath: Option<Held>,
    pub tags: Vec<(crate::coop_tags::Tag, Held)>,
}

/// Where the marks are on one picture (0..1 of the game's 4:3).
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Placed {
    pub wreath: Option<(f32, f32)>,
    pub tags: Vec<crate::coop_tags::Tag>,
}

#[derive(Default)]
pub(super) struct Marks {
    /// By the number of the step.
    steps: VecDeque<(u64, Marked)>,
    /// By the picture's moment.
    pictures: VecDeque<(f64, Placed)>,
}

/// The point as `share` of the way from one step to the next: moved by as
/// much as what it goes with.
fn point_at(h: &Held, from: &Poses, to: &Poses, share: f32) -> [f32; 3] {
    let of = |p: &Poses| {
        let m = p.rigs.models.iter().find(|m| m.model == h.work + MODEL)?;
        let w = if h.hips { m.joints.first()?.world } else { m.world };
        Some(([w[3][0], w[3][1], w[3][2]], m.unq))
    };
    match (of(from), of(to)) {
        (Some((f, a)), Some((t, b))) if a == b => std::array::from_fn(|i| h.point[i] + (t[i] - f[i]) * share),
        _ => h.point,
    }
}

impl Marks {
    /// After step `n`.
    pub fn step(&mut self, n: u64, marked: Marked) {
        self.steps.retain(|s| s.0 < n);
        self.steps.push_back((n, marked));
        while self.steps.len() > KEEP {
            self.steps.pop_front();
        }
    }

    /// The picture `key`, `share` of the way from step `n` to the next, is
    /// asked for with the camera `ws`.
    pub fn picture(&mut self, key: f64, n: u64, from: &Poses, to: &Poses, share: f32, ws: &Mat4) {
        let Some((_, m)) = self.steps.iter().find(|s| s.0 == n) else { return };
        let at = |h: &Held| sor_machine::project_with(ws, point_at(h, from, to, share));
        let placed = Placed {
            wreath: m.wreath.as_ref().and_then(at),
            tags: m.tags.iter().filter_map(|(t, h)| {
                    let p = if t.notice.is_some() { crate::coop_tags::anywhere(ws, point_at(h, from, to, share)) } else { at(h)? };
                    Some(crate::coop_tags::Tag { at: p, ..t.clone() })
                }).collect(),
        };
        self.pictures.push_back((key, placed));
        while self.pictures.len() > KEEP {
            self.pictures.pop_front();
        }
    }

    /// The marks of the picture on show.
    pub fn shown(&self, key: f64) -> Option<&Placed> {
        self.pictures.iter().rev().find(|p| p.0 == key).map(|p| &p.1)
    }
}

impl super::Game {
    /// Puts the marks where the picture on show has their people. What the
    /// last step says about whether they are shown at all goes first.
    pub(super) fn marks_with_picture(&mut self) {
        let Some(key) = self.game_step.shown_moment() else { return };
        let Some(p) = self.marks.shown(key) else { return };
        game_step::note(|| format!("marks,{key:.4},{:?},{:?}", p.wreath, p.tags.iter().map(|t| t.at).collect::<Vec<_>>()));
        if self.marks_on.0 {
            self.marker = p.wreath;
        }
        if self.marks_on.1 {
            self.tags.clone_from(&p.tags);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_machine::live_pose::{Joint, ModelPose, Who};

    fn poses(x: f32, unq: u32) -> Poses {
        let mut w = sor_native::interp::IDENTITY;
        w[3][0] = x;
        let mut j = w;
        j[3][1] = 2.0 * x;
        let joints = vec![Joint { world: j, ofs: w, drawn: j, parent: 0 }];
        let m = ModelPose { model: 0x1000 + MODEL, who: Who::Object, unq, module: 0, world: w, wmat: 0, joints };
        let mut p = Poses::default();
        p.rigs.models.push(m);
        p
    }

    #[test]
    fn a_mark_goes_with_its_person() {
        let h = |hips| Held { work: 0x1000, point: [5.0, 100.0, 0.0], hips };
        let (a, b) = (poses(0.0, 1), poses(4.0, 1));
        assert_eq!(point_at(&h(false), &a, &b, 0.5), [7.0, 100.0, 0.0]);
        assert_eq!(point_at(&h(true), &a, &b, 0.5), [7.0, 104.0, 0.0]);
        // Somebody else in the same place, or nobody: it stays.
        assert_eq!(point_at(&h(true), &a, &poses(4.0, 2), 0.5), [5.0, 100.0, 0.0]);
        assert_eq!(point_at(&h(true), &a, &Poses::default(), 0.5), [5.0, 100.0, 0.0]);
    }

    #[test]
    fn a_step_run_again_replaces_its_marks() {
        let mut m = Marks::default();
        for n in [5, 6, 7, 6] {
            m.step(n, Marked::default());
        }
        assert_eq!(m.steps.iter().map(|s| s.0).collect::<Vec<_>>(), [5, 6]);
    }
}
