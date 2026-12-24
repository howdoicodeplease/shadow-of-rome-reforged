//! The HUD between two of the game's steps.
//!
//! The steps' own lists are known, each with its step's number, and so is
//! the moment of the picture (step 12.3: a share 0.3 after step 12). The
//! HUD is shown a step late, so that it always lies between two known
//! lists. Bars, sliding text and fades move; what is chosen (a digit, an
//! icon) is the kept picture's, never halfway.
//!
//! Elements that stand in the scene (the arrow or label over an item, the
//! throw cursor, an enemy's gauge: [`HudPlace::World`]) would trail the
//! camera by that step, so they are placed at the picture's very moment:
//! between two steps where it lies there, or carried on from the newest by
//! how they moved in it. A label or arrow over something ([`Label`]) is
//! known better: the picture's own camera says where its point is.
//!
//! The picture's moment, not the kept frame's: pictures are shown some ms
//! after the game's clock, so the kept frame is often a step newer than the
//! moment shown. Going by it, labels stood still and leapt in turns.

use sor_fast::HashMap;

use crate::items::{hud_elem, HudKind, HudPlace, HudRec, HudVert};

/// How far (px of the game's 512x448 picture) a corner may move in a step
/// and still count as moving; further is another place.
const JUMP: f32 = 64.0;
/// The same for one carried past the newest step: a guess, so less.
const AHEAD: f32 = 32.0;
/// Texels a corner's texture may shift and still show the same picture (a
/// bar's fill grows); further is another digit or icon.
const TEXELS: i32 = 6;

fn place(v: &HudVert) -> [f32; 2] {
    [(v.xyz & 0xffff) as f32 / 16.0, (v.xyz >> 16 & 0xffff) as f32 / 16.0]
}

fn put(v: &HudVert, at: [f32; 2]) -> HudVert {
    let c = |x: f32| (x * 16.0).round().clamp(0.0, 65535.0) as u64;
    HudVert { xyz: v.xyz & !0xffff_ffff | c(at[1]) << 16 | c(at[0]), ..*v }
}

fn colour(f: u32, t: u32, a: f32) -> u32 {
    (0..4).fold(0, |o, i| {
        let (x, y) = ((f >> (i * 8) & 0xff) as f32, (t >> (i * 8) & 0xff) as f32);
        o | ((x + (y - x) * a).round() as u32) << (i * 8)
    })
}

/// Whether two shapes show the same thing: same settings, same texture,
/// (nearly) the same part of it.
fn same(f: &HudKind, t: &HudKind) -> bool {
    let (HudKind::Prim { prim: p, tex0: x, verts: v, .. }, HudKind::Prim { prim: q, tex0: y, verts: w, .. }) = (f, t) else { return false };
    let uv = |v: &HudVert, s: u32| (v.uv >> s & 0x3fff) as i32;
    p == q
        && x == y
        && v.len() == w.len()
        && v.iter().zip(w).all(|(v, w)| {
            v.st == w.st && v.q == w.q && v.rgba.is_some() == w.rgba.is_some() && [0, 16].iter().all(|&s| (uv(v, s) - uv(w, s)).abs() <= TEXELS * 16)
        })
}

fn within(v: &[HudVert], w: &[HudVert], px: f32) -> bool {
    v.iter().zip(w).all(|(v, w)| {
        let (a, b) = (place(v), place(w));
        (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) <= px
    })
}

/// `f` moved the share `a` towards `t`. `None`: too far to be a movement.
fn between(f: &HudKind, t: &HudKind, a: f32) -> Option<HudKind> {
    if f == t {
        return Some(f.clone());
    }
    let (HudKind::Prim { prim, tex0, rgba, verts }, HudKind::Prim { rgba: c, verts: w, .. }) = (f, t) else { return None };
    if !within(verts, w, JUMP) {
        return None;
    }
    let verts = verts
        .iter()
        .zip(w)
        .map(|(f, t)| {
            let (p, q) = (place(f), place(t));
            let uv = [0, 16].iter().fold(0, |o, &s| {
                let (x, y) = ((f.uv >> s & 0x3fff) as f32, (t.uv >> s & 0x3fff) as f32);
                o | ((x + (y - x) * a).round() as u32) << s
            });
            let rgba = f.rgba.zip(t.rgba).map(|(f, t)| colour(f, t, a));
            HudVert { uv, rgba, ..put(f, [0, 1].map(|i| p[i] + (q[i] - p[i]) * a)) }
        })
        .collect();
    Some(HudKind::Prim { prim: *prim, tex0: *tex0, rgba: colour(*rgba, *c, a), verts })
}

/// `t` carried on by the share `a` of how it moved from `s`, the step
/// before.
fn ahead(s: &HudKind, t: &HudKind, a: f32) -> Option<HudKind> {
    let (HudKind::Prim { verts: s, .. }, HudKind::Prim { prim, tex0, rgba, verts: t }) = (s, t) else { return None };
    if !within(s, t, AHEAD) {
        return None;
    }
    let verts = s
        .iter()
        .zip(t)
        .map(|(s, t)| {
            let (p, q) = (place(s), place(t));
            put(t, [0, 1].map(|i| q[i] + (q[i] - p[i]) * a))
        })
        .collect();
    Some(HudKind::Prim { prim: *prim, tex0: *tex0, rgba: *rgba, verts })
}

/// `classITEM_DISP::entry_arrow_icon`: the label or arrow over a thing.
pub const LABEL: u32 = 0x204dc0;

/// Where a [`LABEL`] stands, as the game worked it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    /// The point in the scene.
    pub at: [f32; 3],
    /// That point on the screen (1/16 px) and the label's width (px);
    /// `None`: an arrow on the point itself.
    pub text: Option<([i32; 2], u32)>,
}

/// A step's HUD.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lists {
    /// The lists, by their address.
    pub lists: Vec<(u32, std::sync::Arc<Vec<HudRec>>)>,
    /// Of each shape of a [`LABEL`] in the gameplay HUD's list, in order.
    pub labels: std::sync::Arc<Vec<Option<Label>>>,
}

/// Where the game puts the left end of a label `width` px wide over the
/// screen point `s`, all in 1/16 px: aside of it, further out towards the
/// picture's sides, and kept in the picture. `whole`: to the game's whole
/// px (the label would step along).
fn label_place(s: [f32; 2], width: f32, whole: bool) -> [f32; 2] {
    const MID: f32 = 32768.0;
    let aside = |d: f32| {
        let a = (d / 64.0).min(32.0);
        (if whole { a.floor() } else { a }) * 16.0
    };
    let half = if whole { (width / 2.0).floor() } else { width / 2.0 } * 16.0;
    let x = if s[0] >= MID { (s[0] + aside(s[0] - MID) - half).min(36864.0 - width * 16.0) } else { (s[0] - aside(MID - s[0]) - half).max(28928.0) };
    [x, (s[1] - 384.0).min(34048.0)]
}

/// The newest step's labels, and what the picture sees them with.
pub struct Labels<'a> {
    pub step: u64,
    pub now: &'a [Option<Label>],
    /// The step before's.
    pub before: &'a [Option<Label>],
    /// The picture's world-to-screen matrix.
    pub ws: crate::items::Mat4,
}

/// How far a label's point may move in a step and still count as moving.
const STRIDE: f32 = 60.0;

impl Labels<'_> {
    /// The label shape `t` (the `i`th) at `moment`.
    fn place(&self, i: usize, t: &HudKind, moment: f64) -> Option<HudKind> {
        let l = (*self.now.get(i)?)?;
        let mut p = l.at;
        if let Some(b) = self.before.get(i).copied().flatten() {
            let d: [f32; 3] = std::array::from_fn(|k| l.at[k] - b.at[k]);
            if d.iter().all(|d| d.abs() < STRIDE) {
                let a = (moment - self.step as f64).clamp(-1.0, 2.0) as f32;
                p = std::array::from_fn(|k| p[k] + d[k] * a);
            }
        }
        let see = |p: [f32; 3]| {
            let o: [f32; 4] = std::array::from_fn(|c| p[0] * self.ws[0][c] + p[1] * self.ws[1][c] + p[2] * self.ws[2][c] + self.ws[3][c]);
            (o[3] > 1e-3).then(|| [o[0] / o[3] * 16.0, o[1] / o[3] * 16.0])
        };
        let s = see(p)?;
        let (from, to) = match l.text {
            Some((at, w)) => (label_place([at[0] as f32, at[1] as f32], w as f32, true), label_place(s, w as f32, false)),
            None => return None,
        };
        let HudKind::Prim { prim, tex0, rgba, verts } = t else { return None };
        let by = [0, 1].map(|k| (to[k] - from[k]) / 16.0);
        let verts = verts
            .iter()
            .map(|v| {
                let q = place(v);
                put(v, [q[0] + by[0], q[1] + by[1]])
            })
            .collect();
        Some(HudKind::Prim { prim: *prim, tex0: *tex0, rgba: *rgba, verts })
    }
}

/// The moment shown of what only whole steps tell (the HUD, cloth). A
/// picture may lie a step or two past the newest one known, by how much
/// changes from picture to picture; so this stays behind by the most it was
/// lately, and goes on evenly instead of from step to step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Behind {
    by: f64,
    /// The last picture's moment, and what it showed.
    last: Option<(f64, f64)>,
}

impl Behind {
    /// Steps it may be behind; further off is another time.
    const MOST: f64 = 3.0;
    /// What it catches up a picture.
    const BACK: f64 = 0.002;

    /// What a picture of `moment` shows, with the steps up to `newest`
    /// known. The same for each view of one picture.
    pub fn time(&mut self, moment: f64, newest: f64) -> f64 {
        let last = self.last.filter(|l| (0.0..=Self::MOST).contains(&(moment - l.0)));
        if let Some((_, t)) = last.filter(|l| l.0 == moment) {
            return t;
        }
        let by = if last.is_some() { self.by - Self::BACK } else { 0.0 };
        self.by = by.max(moment - newest).clamp(0.0, Self::MOST);
        let t = (moment - self.by).min(newest);
        // It never goes back.
        let t = last.map_or(t, |l| t.max(l.1.min(newest)));
        self.last = Some((moment, t));
        t
    }
}

type By<'a> = HashMap<(u32, u32, usize), &'a HudKind>;

/// The shapes by element, part, and which of its shapes.
fn by(recs: &[HudRec]) -> By<'_> {
    let mut n: HashMap<(u32, u32), usize> = HashMap::new();
    recs.iter()
        .filter(|r| matches!(r.kind, HudKind::Prim { .. }))
        .map(|r| {
            let i = n.entry((r.elem, r.part)).or_default();
            *i += 1;
            ((r.elem, r.part, *i - 1), &r.kind)
        })
        .collect()
}

/// The kept list at `moment` (`lists`: the steps' own with their numbers,
/// oldest first); what does not stand in the world at `late` ([`Behind`]).
/// `None`: nothing moves. The result has the kept list's
/// records, in their order.
pub fn at(kept: &[HudRec], lists: &[(u64, &[HudRec])], moment: f64, late: f64, labels: Option<&Labels<'_>>) -> Option<Vec<HudRec>> {
    let labels = labels.filter(|l| l.now.iter().any(Option::is_some));
    if labels.is_none() && lists.iter().all(|l| l.1 == kept) {
        return None;
    }
    // The newest step's label shapes: which of them each is.
    let mut named = HashMap::new();
    if let (Some(_), Some((_, l))) = (labels, lists.last()) {
        let mut n: HashMap<u32, usize> = HashMap::new();
        for (i, r) in l.iter().filter(|r| r.elem == LABEL && matches!(r.kind, HudKind::Prim { .. })).enumerate() {
            let c = n.entry(r.part).or_default();
            named.insert((r.elem, r.part, *c), (i, &r.kind));
            *c += 1;
        }
    }
    // The two steps around a moment, and the share of the way between them;
    // past the newest, more than 1.
    let around = |t: f64| {
        let j = lists.iter().rposition(|l| l.0 as f64 <= t).unwrap_or(0).min(lists.len().checked_sub(2)?);
        let (f, g) = (lists[j].0 as f64, lists[j + 1].0 as f64);
        Some((by(lists[j].1), by(lists[j + 1].1), ((t - f) / (g - f).max(1.0)).max(0.0) as f32))
    };
    let (late, now) = (around(late)?, around(moment)?);
    let mut n: HashMap<(u32, u32), usize> = HashMap::new();
    let mut moved = false;
    let recs = kept
        .iter()
        .map(|r| {
            if !matches!(r.kind, HudKind::Prim { .. }) {
                return r.clone();
            }
            let c = n.entry((r.elem, r.part)).or_default();
            *c += 1;
            let key = (r.elem, r.part, *c - 1);
            if let Some((l, &(i, t))) = labels.zip(named.get(&key)).filter(|(_, (_, t))| same(&r.kind, t)) {
                if let Some(kind) = l.place(i, t, moment).filter(|k| near(&r.kind, k)) {
                    moved |= kind != r.kind;
                    return HudRec { kind, ..*r };
                }
            }
            let world = hud_elem(r.elem) == HudPlace::World;
            let (f, g, a) = if world { &now } else { &late };
            let to = f.get(&key).zip(g.get(&key)).and_then(|(&f, &g)| {
                if !same(&r.kind, f) || !same(&r.kind, g) || !same(f, g) {
                    return None;
                }
                let k = match *a {
                    a if a <= 1.0 => between(f, g, a),
                    a if world => ahead(f, g, a - 1.0),
                    _ => Some(g.clone()),
                }?;
                near(&r.kind, &k).then_some(k)
            });
            match to {
                Some(kind) => {
                    moved |= kind != r.kind;
                    HudRec { kind, ..*r }
                }
                None => r.clone(),
            }
        })
        .collect();
    moved.then_some(recs)
}

fn near(f: &HudKind, t: &HudKind) -> bool {
    let (HudKind::Prim { verts: f, .. }, HudKind::Prim { verts: t, .. }) = (f, t) else { return false };
    within(f, t, JUMP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(elem: u32, part: u32, x: f32, u: u32, rgba: u32) -> HudRec {
        let v = |x: f32, u: u32| put(&HudVert { xyz: 0x7f_0000_0000, uv: u * 16, rgba: None, st: None, q: None }, [x, 100.0]);
        HudRec { elem, part, kind: HudKind::Prim { prim: 0x156, tex0: Some(5), rgba, verts: vec![v(x, u), v(x + 20.0, u + 16)] } }
    }

    fn x(r: &HudRec) -> f32 {
        let HudKind::Prim { verts, .. } = &r.kind else { panic!() };
        place(&verts[0])[0]
    }

    const BAR: u32 = 0x20f400;
    const ARROW: u32 = 0x204dc0;

    /// The lists of steps 10, 11..
    fn steps(l: &[Vec<HudRec>]) -> Vec<(u64, &[HudRec])> {
        l.iter().enumerate().map(|(i, l)| (10 + i as u64, l.as_slice())).collect()
    }

    #[test]
    fn what_is_behind_goes_on_evenly() {
        // Pictures four to a step, each 1 to 2 steps past the newest known.
        let mut b = Behind::default();
        let mut was = None;
        for i in 0..400 {
            let moment = 100.0 + i as f64 / 4.0;
            let newest = (moment - 1.0).floor();
            let t = b.time(moment, newest);
            assert!(t <= newest);
            assert_eq!(b.time(moment, newest), t, "the other eye");
            if let Some(w) = was.replace(t).filter(|_| i > 8) {
                assert!((t - w - 0.25f64).abs() < 0.02, "{i}: {}", t - w);
            }
        }
        // Another time (a loaded game): at once.
        assert_eq!(b.time(10.5, 10.0), 10.0);
    }

    #[test]
    fn a_still_hud_is_left_alone() {
        let l = vec![vec![rec(BAR, 1, 50.0, 0, 9)]; 3];
        assert_eq!(at(&l[1], &steps(&l), 11.5, 11.5 - 1.0, None), None);
    }

    #[test]
    fn a_sliding_word_is_halfway_at_half() {
        let l = [vec![rec(BAR, 1, 50.0, 0, 0x8000_0000)], vec![rec(BAR, 1, 58.0, 0, 0x4000_0000)]];
        // Shown a step late, whichever step's picture is kept.
        for kept in &l {
            let r = at(kept, &steps(&l), 11.5, 11.5 - 1.0, None).unwrap();
            assert_eq!(x(&r[0]), 54.0);
            assert!(matches!(r[0].kind, HudKind::Prim { rgba: 0x6000_0000, .. }));
        }
        assert_eq!(at(&l[0], &steps(&l), 12.0, 12.0 - 1.0, None).unwrap(), l[1]);
        // Nothing is known past the newest step: it waits there.
        assert_eq!(at(&l[0], &steps(&l), 12.6, 12.6 - 1.0, None).unwrap(), l[1]);
    }

    #[test]
    fn a_digit_changes_with_its_step() {
        let l = [vec![rec(BAR, 1, 50.0, 0, 9)], vec![rec(BAR, 1, 50.0, 16, 9)]];
        assert_eq!(at(&l[0], &steps(&l), 11.9, 11.9 - 1.0, None), None);
    }

    #[test]
    fn something_new_in_front_does_not_mix_the_rest_up() {
        let l = [vec![rec(BAR, 1, 50.0, 0, 9)], vec![rec(0x207490, 1, 300.0, 0, 9), rec(BAR, 1, 52.0, 0, 9)]];
        assert_eq!(x(&at(&l[0], &steps(&l), 11.5, 11.5 - 1.0, None).unwrap()[0]), 51.0);
    }

    #[test]
    fn a_marker_in_the_scene_is_where_the_picture_is() {
        // 4 px a step, at an even pace, whichever step's picture is kept.
        let l: Vec<_> = [100.0, 104.0, 108.0].map(|x| vec![rec(ARROW, 1, x, 0, 9)]).into();
        for kept in &l {
            for (moment, want) in [(10.5, 102.0), (11.25, 105.0), (11.75, 107.0), (12.25, 109.0), (12.75, 111.0)] {
                let r = at(kept, &steps(&l), moment, moment - 1.0, None).unwrap();
                assert_eq!(x(&r[0]), want, "{moment}");
            }
        }
    }

    #[test]
    fn a_marker_on_another_target_stays_with_the_kept_picture() {
        let l = [vec![rec(ARROW, 1, 104.0, 0, 9)], vec![rec(ARROW, 1, 400.0, 0, 9)]];
        assert_eq!(at(&l[0], &steps(&l), 11.25, 11.25 - 1.0, None), None);
        assert_eq!(at(&l[1], &steps(&l), 11.25, 11.25 - 1.0, None), None);
    }

    #[test]
    fn a_label_stays_over_its_point_as_the_camera_turns() {
        // 512 px to the unit at depth 1, looking along +z from `x`.
        let cam = |x: f32| [[512.0, 0.0, 0.0, 0.0], [0.0, 256.0, 0.0, 0.0], [2048.0, 2048.0, -4000.0, 1.0], [-512.0 * x, 0.0, 4_000_000.0, 0.0]];
        let p = [1.0, 0.0, 10.0];
        let screen = |x: f32| [((2048.0 + 512.0 * (p[0] - x) / 10.0) * 16.0) as i32, 2048 * 16];
        let put = |x: f32| {
            let s = screen(x);
            label_place([s[0] as f32, s[1] as f32], 40.0, true)[0] / 16.0
        };
        let label = |x: f32| [Some(Label { at: p, text: Some((screen(x), 40)) })];
        let l = [vec![rec(LABEL, 1, put(0.0), 0, 9)], vec![rec(LABEL, 1, put(0.2), 0, 9)]];
        // The camera stopped where nobody could guess it.
        for eye in [0.2, 0.25, 0.1] {
            let labels = Labels { step: 11, now: &label(0.2), before: &label(0.0), ws: cam(eye) };
            let r = at(&l[1], &steps(&l), 11.6, 11.6 - 1.0, Some(&labels)).unwrap();
            let s = 512.0 * (p[0] - eye) / 10.0;
            assert!((x(&r[0]) - (2048.0 + s * 1.25 - 20.0)).abs() < 0.1, "{} {eye}", x(&r[0]));
        }
    }
}
