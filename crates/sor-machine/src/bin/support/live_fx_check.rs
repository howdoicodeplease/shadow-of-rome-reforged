//! `SOR_LIVE_FX=1` with `sor-boot --live`: checks the effects between steps.
//!
//! - `list`: the trial's list against the next whole step's (equal with
//!   `:full`, or with `SOR_LIVE_FX_OWN=1`);
//! - `end`: the list for a picture at the very end of the step, seen by the
//!   next step's camera, against that step's own, in px;
//! - `still`: how far the same records are off when they are left as the last
//!   step drew them, which is what the game does now.

use std::collections::BTreeMap;

use sor_native::items::HudKind;
use sor_native::live_fx::{at, Fx, Key, Kind, Rec};

#[derive(Default)]
pub struct Check {
    pub said: Option<(std::sync::Arc<Fx>, std::sync::Arc<Fx>)>,
    steps: u64,
    same: u64,
    kinds: BTreeMap<String, u64>,
    /// Per routine: records, with a partner, corners' distances.
    end: BTreeMap<u32, (u64, u64, Vec<f32>, Vec<f32>)>,
    parts: (u64, u64, Vec<f32>, Vec<f32>),
    zero: u64,
}

fn name(r: &Rec) -> String {
    let k = match &r.kind {
        Kind::Shape(HudKind::Reg { reg, .. }) => format!("reg {reg:#x}"),
        Kind::Shape(HudKind::Prim { prim, tex0, verts, .. }) => format!("prim {prim:#x} {} corners tex {}", verts.len(), tex0.is_some()),
        Kind::Particles { ids, draw, .. } => format!("particles mode {} ids {}", draw.mode, ids.len() == draw.particles.len()),
        Kind::Sprite(s) => format!("sprite {:?}", s.how).split('(').next().unwrap_or("").to_string(),
        Kind::Other(k) => format!("OTHER {k}"),
    };
    format!("{:#x} {k}", r.key.entry)
}

fn far(a: &HudKind, b: &HudKind) -> Option<f32> {
    let (HudKind::Prim { verts: a, .. }, HudKind::Prim { verts: b, .. }) = (a, b) else { return None };
    if a.len() != b.len() {
        return None;
    }
    let p = |v: u64, s: u32| (v >> s & 0xffff) as f32 / 16.0;
    Some(a.iter().zip(b).map(|(a, b)| (p(a.xyz, 0) - p(b.xyz, 0)).hypot(p(a.xyz, 16) - p(b.xyz, 16))).fold(0.0, f32::max))
}

fn by_key(f: &Fx) -> BTreeMap<(u32, u32, u32, u16, usize), &Rec> {
    let mut n: BTreeMap<(u32, u32, u32, u16), usize> = BTreeMap::new();
    f.recs
        .iter()
        .map(|r| {
            let Key { work, entry, same, ord } = r.key;
            let c = n.entry((work, entry, same, ord)).or_default();
            *c += 1;
            ((work, entry, same, ord, *c - 1), r)
        })
        .collect()
}

impl Check {
    pub fn step(&mut self, frame: u64, from: &Fx, to: &Fx, now: &Fx) {
        self.steps += 1;
        if to.recs == now.recs {
            self.same += 1;
        } else if std::env::var_os("SOR_LIVE_SAY").is_some() {
            let i = to.recs.iter().zip(&now.recs).position(|(a, b)| a != b);
            println!("FX {frame}: {} trial, {} real, first off at {i:?}: {:?} / {:?}", to.recs.len(), now.recs.len(), i.map(|i| &to.recs[i]), i.map(|i| &now.recs[i]));
        }
        if at(from, to, 0.0, &from.ws) != from.recs {
            self.zero += 1;
            if self.zero < 3 {
                let z = at(from, to, 0.0, &from.ws);
                let i = z.iter().zip(&from.recs).position(|(a, b)| a != b).unwrap_or(0);
                println!("FXZERO {:?}\nFXZERO {:?}", z[i], from.recs[i]);
            }
        }
        for r in &now.recs {
            *self.kinds.entry(name(r)).or_default() += 1;
        }
        let end = Fx { recs: at(from, to, 1.0, &now.ws), ws: now.ws, hud: Default::default() };
        let (end, was, now) = (by_key(&end), by_key(from), by_key(now));
        for (k, r) in &now {
            match &r.kind {
                Kind::Shape(p @ HudKind::Prim { .. }) => {
                    let e = self.end.entry(k.1).or_default();
                    e.0 += 1;
                    let d = |m: &BTreeMap<_, &Rec>| m.get(k).and_then(|o| if let Kind::Shape(o) = &o.kind { far(o, p) } else { None });
                    if let (Some(a), Some(b)) = (d(&end), d(&was)) {
                        e.1 += 1;
                        e.2.push(a);
                        e.3.push(b);
                    }
                }
                Kind::Particles { draw, ids, .. } => {
                    let get = |m: &BTreeMap<_, &Rec>| match m.get(k).map(|o| &o.kind) {
                        Some(Kind::Particles { draw, ids, .. }) => ids.iter().copied().zip(draw.particles.iter().map(|p| p.pos)).collect::<BTreeMap<u16, [f32; 4]>>(),
                        _ => Default::default(),
                    };
                    let (e, w) = (get(&end), get(&was));
                    self.parts.0 += draw.particles.len() as u64;
                    for (id, p) in ids.iter().zip(&draw.particles) {
                        if let (Some(a), Some(b)) = (e.get(id), w.get(id)) {
                            let d = |q: &[f32; 4]| (0..3).map(|i| (q[i] - p.pos[i]).powi(2)).sum::<f32>().sqrt();
                            self.parts.1 += 1;
                            self.parts.2.push(d(a));
                            self.parts.3.push(d(b));
                        }
                    }
                }
                Kind::Sprite(p) => {
                    let e = self.end.entry(k.1).or_default();
                    e.0 += 1;
                    let d = |m: &BTreeMap<_, &Rec>| m.get(k).and_then(|o| if let Kind::Sprite(o) = &o.kind { Some((o.at[0] - p.at[0]).hypot(o.at[1] - p.at[1]) / 16.0) } else { None });
                    if let (Some(a), Some(b)) = (d(&end), d(&was)) {
                        if a > 20.0 && std::env::var_os("SOR_LIVE_SAY").is_some() {
                            println!("FXFAR {frame}: {a:.1} px (still {b:.1}) {k:x?}\n  now {p:?}\n  end {:?}\n  was {:?}", end[k].kind, was[k].kind);
                        }
                        e.1 += 1;
                        e.2.push(a);
                        e.3.push(b);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn print(&mut self) {
        if self.steps == 0 {
            return;
        }
        println!("FX {} steps: the trial's list is the next step's in {}; share 0 is not the last step's own in {}", self.steps, self.same, self.zero);
        for (k, n) in &self.kinds {
            println!("FX   {n} x {k}");
        }
        let q = |v: &mut Vec<f32>| {
            v.sort_by(f32::total_cmp);
            let p = |x: f64| v.get(((v.len().max(1) - 1) as f64 * x) as usize).copied().unwrap_or(0.0);
            format!("half within {:.2}, 95% {:.2}, worst {:.2}", p(0.5), p(0.95), p(1.0))
        };
        for (k, e) in &mut self.end {
            println!("FX   {k:#x}: {} shapes, {} with a partner; px off at the end: {}; left still: {}", e.0, e.1, q(&mut e.2), q(&mut e.3));
        }
        let e = &mut self.parts;
        println!("FX   particles: {}, {} with a partner; world units off at the end: {}; left still: {}", e.0, e.1, q(&mut e.2), q(&mut e.3));
    }
}
