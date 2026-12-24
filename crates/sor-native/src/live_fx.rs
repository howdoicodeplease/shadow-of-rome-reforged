//! The game's effects at a moment between two of its 60 steps a second.
//!
//! [`at`] takes the list the picture is built on and another one, a step
//! before or after it, and gives the first moved the share `a` of the way
//! to the second, both as the camera of the picture sees them. With the
//! game's logic on delta time that is the last whole step and the next one
//! (a trial of the game's own code); without it, the newest step and the
//! one before. Nothing here changes the game.
//!
//! A record moves only towards the record the same effect entered at the
//! same place; a particle only towards itself. What has no partner in the
//! other list stays as the first has it, and what only the other has is
//! left out, as in the original.

use sor_fast::HashMap;

use crate::fx::{Particle, ParticleDraw};
use crate::items::{HudKind, HudRec, HudVert, Mat4};

/// Which effect entered a record, and which of its records it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Key {
    /// `classEFC_WORK`, or 0.
    pub work: u32,
    /// The routine that entered it (`entryNN`), or 0 when not known.
    pub entry: u32,
    /// Tells a reused work slot from the effect that had it before.
    pub same: u32,
    pub ord: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Shape(HudKind),
    Sprite(Sprite),
    /// One batch of particles; `ids`: each one's own number (empty when not
    /// known: then their order counts).
    Particles { header: u32, draw: ParticleDraw, ids: Vec<u16> },
    /// A record this does not read: it stays with the whole step's draw.
    Other(u32),
}

/// A scaled sprite (`SPRT_EX_UV`), or one turned about its middle
/// (`SPRT_EX_R_UV`). It moves by its place, size and angle, so that a
/// spinning one stays the same size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub prim: u16,
    pub tex0: u64,
    pub rgba: u32,
    /// Screen place (1/16 px) and depth: the middle, or with `corner` the
    /// point `corner` is counted from.
    pub at: [f32; 3],
    /// 1/16 px per 1/16 texel.
    pub scale: f32,
    /// First texel and size, in 1/16 texels.
    pub uv: [u16; 2],
    pub size: [u16; 2],
    /// Drawn the other way round.
    pub flip: bool,
    pub how: Turn,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// Upright, from this corner (texels).
    Corner([i16; 2]),
    /// About the middle, 4096 to a turn.
    Angle(f32),
}

impl Sprite {
    /// The sprite as `draw_tag_make` draws it: two corners, or four when it
    /// turns. `None`: too small, or off the coordinates.
    pub fn shape(&self) -> Option<HudKind> {
        let k = self.scale;
        if !(k > 0.0) {
            return None;
        }
        let [w, h] = [self.size[0] as f32 * k, self.size[1] as f32 * k];
        let [x, y, z] = self.at;
        let [u, v] = self.uv;
        let [uw, vh] = [u.wrapping_add(self.size[0]), v.wrapping_add(self.size[1])];
        let (u0, u1) = if self.flip { (uw, u) } else { (u, uw) };
        let corner = |x: f32, y: f32, u: u16, v: u16| {
            if !(0.0..65536.0).contains(&x) || !(0.0..65536.0).contains(&y) {
                return None;
            }
            Some(HudVert { uv: u as u32 | (v as u32) << 16, ..HudVert::at(join([x, y, z, 0.0])) })
        };
        let verts = match self.how {
            Turn::Corner(o) => {
                // The game's squeeze of the picture: 37 / 64.
                let (x0, y0) = (x + o[0] as f32 * 16.0 * k, y + o[1] as f32 * 16.0 * k * 0.578_125);
                vec![corner(x0, y0, u0, v)?, corner(x0 + w, y0 + h * 0.578_125, u1, vh)?]
            }
            Turn::Angle(r) => {
                let (s, c) = (r * std::f32::consts::TAU / 4096.0).sin_cos();
                // Half the size; the height squeezed after the turn (18 / 32).
                let p = |w: f32, h: f32| [(c * w - s * h) * 0.5, (s * w + c * h) * 0.281_25];
                let (a, b) = (p(w, h), p(-w, h));
                vec![corner(x - a[0], y - a[1], u0, v)?, corner(x - b[0], y - b[1], u1, v)?, corner(x + b[0], y + b[1], u0, vh)?, corner(x + a[0], y + a[1], u1, vh)?]
            }
        };
        Some(HudKind::Prim { prim: self.prim, tex0: Some(self.tex0), rgba: self.rgba, verts })
    }

    /// [`Self::shape`] always as four corners, so that a view may turn it.
    fn card(&self) -> Option<HudKind> {
        let mut k = self.shape()?;
        if let HudKind::Prim { prim, verts, .. } = &mut k {
            if let (SPRITE, &[a, b]) = (*prim & 7, verts.as_slice()) {
                // X and U of one, Y and V of the other.
                let of = |x: &HudVert, y: &HudVert| HudVert { xyz: x.xyz & !0xffff_0000 | y.xyz & 0xffff_0000, uv: x.uv & 0xffff | y.uv & 0xffff_0000, ..*x };
                *prim = *prim & !7 | TRIANGLE_STRIP;
                *verts = vec![a, of(&b, &a), of(&a, &b), b];
            }
        }
        Some(k)
    }

    fn mix(&self, t: &Sprite, a: f32) -> Sprite {
        let far = (self.at[0] - t.at[0]).abs().max((self.at[1] - t.at[1]).abs()) > JUMP * 16.0;
        if far || self.prim != t.prim {
            return *self;
        }
        let how = match (self.how, t.how) {
            (Turn::Angle(f), Turn::Angle(t)) => {
                let d = (t - f + 2048.0).rem_euclid(4096.0) - 2048.0;
                Turn::Angle(f + d * a)
            }
            (h, _) => h,
        };
        Sprite {
            rgba: mix_u8s(self.rgba, t.rgba, a),
            at: std::array::from_fn(|i| mix(self.at[i], t.at[i], a)),
            // On its own size: an animation's next drawing may be larger.
            scale: mix(self.scale, t.scale, a),
            how,
            ..*self
        }
    }

    /// `self`, on its way to `t`, as two sprites: a flame whose next drawing
    /// is another one fades from the one to the other. Only right where the
    /// sprite adds its light by its own alpha ([`GLOWS`]): the two then add
    /// up to one. `None`: it is the same drawing.
    fn fade(&self, t: &Sprite, a: f32) -> Option<[Sprite; 2]> {
        let cell = |s: &Sprite| (s.tex0, s.uv, s.size, s.flip);
        if self.prim != t.prim || self.prim & ALPHA_BLENDED == 0 || cell(self) == cell(t) {
            return None;
        }
        let [r, g, b, alpha] = self.rgba.to_le_bytes();
        let to = (alpha as f32 * a).round() as u8;
        let how = match t.how {
            Turn::Corner(_) => t.how,
            Turn::Angle(_) => self.how,
        };
        let with = |alpha| u32::from_le_bytes([r, g, b, alpha]);
        let (tex0, uv, size, flip) = cell(t);
        Some([Sprite { rgba: with(alpha - to), ..*self }, Sprite { rgba: with(to), tex0, uv, size, flip, how, ..*self }])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rec {
    pub key: Key,
    pub kind: Kind,
}

/// The effect list, in drawing order, and the world-to-screen matrix it was
/// made with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fx {
    pub recs: Vec<Rec>,
    pub ws: Mat4,
    /// The step's own HUD; none from a trial step.
    pub hud: crate::live_hud::Lists,
}

/// How far (px of the game's 512x448 picture) a corner may move in one step
/// and still count as moving; further is a jump.
const JUMP: f32 = 160.0;
/// The same for a particle, against its size and the batch's own spread.
const FAR: f32 = 400.0;

/// `classEFC_SYS_COMMON::entry00`..`entry17`: routines that put world
/// points on the screen. Others (a flash, the lens flare) draw on the
/// screen itself.
const IN_WORLD: std::ops::RangeInclusive<u32> = 0x1e_d3a0..=0x1f_9240;

/// The picture's list: `from`'s records in its order. `ws`: the picture's own
/// world-to-screen matrix.
pub fn at(from: &Fx, to: &Fx, a: f32, ws: &Mat4) -> Vec<Rec> {
    seen(from, to, a, ws, false)
}

/// [`at`] for a view of its own, away from the game's camera `ws` (a split
/// screen's, a headset's eye): the list as the world holds it, seen with
/// `view`. What that view cannot place (behind it, or drawn on the game's
/// own screen) is left out, where a picture of the game's camera keeps it
/// as it was.
///
/// A sprite is turned corner by corner, as a card in the world that faces
/// the game's camera: so it has its right size and depth for each eye,
/// whatever the view's angles, and does not lean with the head. A line is
/// turned as such a card too, a pixel of the game's picture wide.
pub fn at_aside(from: &Fx, to: &Fx, a: f32, ws: &Mat4, view: &Mat4) -> Vec<Rec> {
    let recs = seen(from, to, a, ws, true);
    let Some(m) = turn(ws, view) else { return Vec::new() };
    recs.into_iter()
        .flat_map(|r| {
            let kinds = match &r.kind {
                Kind::Sprite(s) => s.card().into_iter().map(Kind::Shape).collect(),
                Kind::Shape(k) => line_cards(k).map_or_else(|| vec![r.kind.clone()], |c| c.into_iter().map(Kind::Shape).collect()),
                k => vec![k.clone()],
            };
            let key = r.key;
            kinds.into_iter().filter_map(move |k| Some(Rec { key, kind: turned(&k, &m)? }))
        })
        .collect()
}

/// `PRIM`'s type bits.
const LINE: u16 = 1;
const LINE_STRIP: u16 = 2;
const TRIANGLE_STRIP: u16 = 4;
const SPRITE: u16 = 6;
/// `PRIM`'s blending bit, and the one that picks the second set of settings.
const ALPHA_BLENDED: u16 = 1 << 6;
const SECOND: u16 = 1 << 9;
/// `ALPHA_1`, and its value for "colour times own alpha, added".
const ALPHA_1: u8 = 0x42;
const GLOWS: u64 = 0x48;

/// The lines of a shape as strips of four corners, a pixel wide as the GS
/// draws them. `None`: it is not made of lines.
fn line_cards(k: &HudKind) -> Option<Vec<HudKind>> {
    let HudKind::Prim { prim, tex0, rgba, verts } = k else { return None };
    let step = match prim & 7 {
        LINE => 2,
        LINE_STRIP => 1,
        _ => return None,
    };
    let cards = verts.windows(2).step_by(step).map(|l| {
        let (a, b) = (split(l[0].xyz), split(l[1].xyz));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        // Half a pixel to each side (1/16 px).
        let k = 8.0 / dx.hypot(dy).max(1e-6);
        let off = |v: &HudVert, s: f32| {
            let p = split(v.xyz);
            HudVert { xyz: join([p[0] - dy * k * s, p[1] + dx * k * s, p[2], p[3]]), ..*v }
        };
        HudKind::Prim { prim: prim & !7 | TRIANGLE_STRIP, tex0: *tex0, rgba: *rgba, verts: vec![off(&l[0], 1.0), off(&l[1], 1.0), off(&l[0], -1.0), off(&l[1], -1.0)] }
    });
    Some(cards.collect())
}

fn seen(from: &Fx, to: &Fx, a: f32, ws: &Mat4, aside: bool) -> Vec<Rec> {
    if a <= 0.0 && *ws == from.ws {
        return from.recs.clone();
    }
    // Records of one key come in order (the settings of a shape first).
    let mut there: HashMap<Key, Vec<&Kind>> = HashMap::with_capacity(to.recs.len());
    for r in &to.recs {
        there.entry(r.key).or_default().push(&r.kind);
    }
    let mut taken: HashMap<Key, usize> = HashMap::new();
    let from_turn = (*ws != from.ws).then(|| turn(&from.ws, ws)).flatten();
    let to_turn = (*ws != to.ws).then(|| turn(&to.ws, ws)).flatten();
    let mut glows = [false; 2];
    let mut out = Vec::with_capacity(from.recs.len() + 16);
    for r in &from.recs {
        if let Kind::Shape(HudKind::Reg { reg: reg @ (0x42 | 0x43), value }) = r.kind {
            glows[usize::from(reg != ALPHA_1)] = value & 0xff == GLOWS;
        }
        let mut next = None;
        let kind = (|| {
            let n = taken.entry(r.key).or_default();
            let to = (r.key.entry != 0).then(|| there.get(&r.key).and_then(|v| v.get(*n))).flatten();
            *n += 1;
            let world = IN_WORLD.contains(&r.key.entry);
            let place = |k: &Kind, m: &Option<M64>| match m {
                Some(m) if world => turned(k, m),
                _ => Some(k.clone()),
            };
            let from = match place(&r.kind, &from_turn) {
                // (Settings and particles have no place of their own here.)
                Some(k) if !aside || world || !matches!(k, Kind::Shape(HudKind::Prim { .. }) | Kind::Sprite(_)) => k,
                None if !aside => r.kind.clone(),
                _ => return None,
            };
            let to = to.and_then(|t| place(t, &to_turn).or_else(|| (!aside).then(|| Kind::clone(t))));
            let kind = match (from, to) {
                (Kind::Shape(f), Some(Kind::Shape(t))) => Kind::Shape(shape(&f, &t, a)),
                (Kind::Sprite(f), Some(Kind::Sprite(t))) => {
                    // One the game leaves out, or that would fall off the
                    // coordinates, stays as it was.
                    let s = f.mix(&t, a);
                    if s.shape().is_some() != f.shape().is_some() {
                        return Some(Kind::Sprite(f));
                    }
                    let near = s.at != f.at || f.at == t.at;
                    let glows = glows[usize::from(f.prim & SECOND != 0)];
                    match s.fade(&t, a).filter(|_| near && glows) {
                        Some([s, to]) => {
                            next = Some(Kind::Sprite(to)).filter(|_| to.rgba >> 24 != 0 && to.shape().is_some());
                            // (The other cannot be drawn: this one stays whole.)
                            Kind::Sprite(if next.is_some() { s } else { f.mix(&t, a) })
                        }
                        None => Kind::Sprite(s),
                    }
                }
                (Kind::Particles { header, draw, ids }, Some(Kind::Particles { draw: td, ids: tids, .. })) => {
                    Kind::Particles { header, draw: particles(&draw, &ids, &td, &tids, a), ids }
                }
                (k, _) => k,
            };
            Some(kind)
        })();
        out.extend(kind.into_iter().chain(next).map(|kind| Rec { key: r.key, kind }));
    }
    out
}

fn mix(f: f32, t: f32, a: f32) -> f32 {
    f + (t - f) * a
}

fn mix_u8s(f: u32, t: u32, a: f32) -> u32 {
    let (f, t) = (f.to_le_bytes(), t.to_le_bytes());
    u32::from_le_bytes(std::array::from_fn(|i| mix(f[i] as f32, t[i] as f32, a).round() as u8))
}

/// `XYZF2`: X and Y in 1/16 px, Z 24 bits, F 8.
fn split(v: u64) -> [f32; 4] {
    [(v & 0xffff) as f32, (v >> 16 & 0xffff) as f32, (v >> 32 & 0xff_ffff) as f32, (v >> 56) as f32]
}

fn join(v: [f32; 4]) -> u64 {
    let q = |x: f32, max: f32| x.round().clamp(0.0, max) as u64;
    q(v[0], 65535.0) | q(v[1], 65535.0) << 16 | q(v[2], 16_777_215.0) << 32 | q(v[3], 255.0) << 56
}

fn shape(f: &HudKind, t: &HudKind, a: f32) -> HudKind {
    match (f, t) {
        // ALPHA: the fixed factor fades.
        (HudKind::Reg { reg, value: v }, HudKind::Reg { reg: r, value: w }) if reg == r && (0x42..=0x43).contains(reg) && *v as u32 == *w as u32 => {
            let fix = mix((v >> 32 & 0xff) as f32, (w >> 32 & 0xff) as f32, a).round() as u64;
            HudKind::Reg { reg: *reg, value: *v as u32 as u64 | fix << 32 }
        }
        (HudKind::Prim { prim, tex0, rgba, verts }, HudKind::Prim { prim: p, tex0: tx, rgba: c, verts: w }) if prim == p && verts.len() == w.len() => {
            let far = verts.iter().zip(w).any(|(f, t)| {
                let (f, t) = (split(f.xyz), split(t.xyz));
                (f[0] - t[0]).abs().max((f[1] - t[1]).abs()) > JUMP * 16.0
            });
            if far {
                return f_clone(prim, tex0, rgba, verts);
            }
            let tex = tex0 == tx && same_cells(verts, w);
            let verts = verts.iter().zip(w).map(|(f, t)| vert(f, t, a, tex)).collect();
            HudKind::Prim { prim: *prim, tex0: *tex0, rgba: mix_u8s(*rgba, *c, a), verts }
        }
        _ => f.clone(),
    }
}

fn f_clone(prim: &u16, tex0: &Option<u64>, rgba: &u32, verts: &[HudVert]) -> HudKind {
    HudKind::Prim { prim: *prim, tex0: *tex0, rgba: *rgba, verts: verts.to_vec() }
}

fn uv(v: &HudVert) -> [f32; 2] {
    match (v.st, v.q) {
        (Some(st), q) => {
            let q = q.map_or(1.0, f32::from_bits);
            let q = if q.abs() > 1e-12 { q } else { 1.0 };
            [f32::from_bits(st as u32) / q * 1024.0, f32::from_bits((st >> 32) as u32) / q * 1024.0]
        }
        _ => [(v.uv & 0xffff) as f32 / 16.0, (v.uv >> 16) as f32 / 16.0],
    }
}

/// Whether the texture slides. A flip to another drawing in the texture (an
/// animation's next one) must not: it changes at the whole step.
fn same_cells(f: &[HudVert], t: &[HudVert]) -> bool {
    f.iter().zip(t).all(|(f, t)| {
        let (a, b) = (uv(f), uv(t));
        (a[0] - b[0]).abs() <= 24.0 && (a[1] - b[1]).abs() <= 24.0
    })
}

fn vert(f: &HudVert, t: &HudVert, a: f32, tex: bool) -> HudVert {
    let (x, y) = (split(f.xyz), split(t.xyz));
    let q = |v: &HudVert| v.q.map_or(1.0, f32::from_bits);
    let (qf, qt) = (q(f), q(t));
    let qm = mix(qf, qt, a);
    let st = f.st.map(|sf| {
        // The texture's place moves; its perspective follows the corner.
        let place = |s: u64, q: f32| [f32::from_bits(s as u32) / q, f32::from_bits((s >> 32) as u32) / q];
        let p = place(sf, qf);
        let w = if tex { place(t.st.unwrap_or(sf), qt) } else { p };
        let s = [mix(p[0], w[0], a) * qm, mix(p[1], w[1], a) * qm];
        s[0].to_bits() as u64 | (s[1].to_bits() as u64) << 32
    });
    HudVert {
        xyz: join(std::array::from_fn(|i| mix(x[i], y[i], a))),
        uv: if tex && f.st.is_none() {
            let m = |s: u32| mix((f.uv >> s & 0xffff) as f32, (t.uv >> s & 0xffff) as f32, a).round() as u32 & 0xffff;
            m(0) | m(16) << 16
        } else {
            f.uv
        },
        rgba: f.rgba.map(|c| mix_u8s(c, t.rgba.unwrap_or(c), a)),
        st: if qf.abs() > 1e-12 && qt.abs() > 1e-12 { st } else { f.st },
        q: f.q.map(|_| if qf.abs() > 1e-12 && qt.abs() > 1e-12 { qm.to_bits() } else { qf.to_bits() }),
    }
}

fn particles(f: &ParticleDraw, fi: &[u16], t: &ParticleDraw, ti: &[u16], a: f32) -> ParticleDraw {
    let mut out = f.clone();
    if f.mode != t.mode {
        return out;
    }
    let known = fi.len() == f.particles.len() && ti.len() == t.particles.len();
    let by: HashMap<u16, usize> = if known { ti.iter().enumerate().map(|(i, &n)| (n, i)).collect() } else { HashMap::new() };
    if !known && f.particles.len() != t.particles.len() {
        return out;
    }
    for (i, p) in out.particles.iter_mut().enumerate() {
        let j = if known { by.get(&fi[i]).copied() } else { Some(i) };
        if let Some(q) = j.map(|j| &t.particles[j]) {
            *p = particle(p, q, a);
        }
    }
    out
}

fn particle(f: &Particle, t: &Particle, a: f32) -> Particle {
    let d = (0..3).map(|i| (f.pos[i] - t.pos[i]).powi(2)).sum::<f32>().sqrt();
    // A packet closed and opened again within the step is another particle.
    if !(d < FAR) || !(t.pos[3] > 0.0) {
        return *f;
    }
    // The short way round: the two are a sine and a cosine.
    let rot = if f.rot == t.rot {
        f.rot
    } else {
        let r: [f32; 2] = std::array::from_fn(|i| mix(f.rot[i] as f32, t.rot[i] as f32, a));
        let l = r[0].hypot(r[1]);
        if l > 1000.0 { r.map(|v| (v / l * 32767.0) as i16) } else { f.rot }
    };
    Particle {
        pos: std::array::from_fn(|i| mix(f.pos[i], t.pos[i], a)),
        rot,
        uv: f.uv,
        rgba: mix_u8s(u32::from_le_bytes(f.rgba), u32::from_le_bytes(t.rgba), a).to_le_bytes(),
    }
}

type M64 = [[f64; 4]; 4];

/// From the screen of one camera to that of another: `inv(from) * to`, for
/// row vectors.
fn turn(from: &Mat4, to: &Mat4) -> Option<M64> {
    let m: M64 = std::array::from_fn(|r| std::array::from_fn(|c| from[r][c] as f64));
    let i = inverse(&m)?;
    Some(std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| i[r][k] * to[k][c] as f64).sum())))
}

fn inverse(m: &M64) -> Option<M64> {
    let mut a: [[f64; 8]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| if c < 4 { m[r][c] } else { f64::from(u8::from(c - 4 == r)) }));
    for c in 0..4 {
        let p = (c..4).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs()))?;
        if a[p][c].abs() < 1e-30 {
            return None;
        }
        a.swap(c, p);
        let d = a[c][c];
        a[c].iter_mut().for_each(|v| *v /= d);
        let row = a[c];
        for (r, o) in a.iter_mut().enumerate() {
            if r != c {
                let k = o[c];
                o.iter_mut().zip(row).for_each(|(v, w)| *v -= k * w);
            }
        }
    }
    Some(std::array::from_fn(|r| std::array::from_fn(|c| a[r][c + 4])))
}

/// A point of the screen (1/16 px, depth) as another camera sees it, and how
/// much larger things there get. `None`: behind it, or off the coordinates.
fn turn_point(m: &M64, s: [f32; 3]) -> Option<([f32; 3], f32)> {
    let p = [s[0] as f64 / 16.0, s[1] as f64 / 16.0, s[2] as f64, 1.0];
    let o: [f64; 4] = std::array::from_fn(|c| (0..4).map(|k| p[k] * m[k][c]).sum());
    if !(o[3] > 0.05 && o[3] < 20.0) {
        return None;
    }
    let (x, y, z) = (o[0] / o[3] * 16.0, o[1] / o[3] * 16.0, o[2] / o[3]);
    let on = (0.0..65536.0).contains(&x) && (0.0..65536.0).contains(&y);
    on.then_some(([x as f32, y as f32, z as f32], (1.0 / o[3]) as f32))
}

/// `k` as another camera sees it. `None`: it would come out behind the
/// camera or off the coordinates.
fn turned(k: &Kind, m: &M64) -> Option<Kind> {
    let mut k = k.clone();
    match &mut k {
        Kind::Shape(HudKind::Prim { verts, .. }) => turn_shape(m, verts)?,
        Kind::Sprite(s) => {
            let (at, by) = turn_point(m, s.at)?;
            let t = Sprite { at, scale: s.scale * by, ..*s };
            if t.shape().is_some() != s.shape().is_some() {
                return None;
            }
            *s = t;
        }
        _ => {}
    }
    Some(k)
}

/// A shape's corners as another camera sees them.
fn turn_shape(m: &M64, verts: &mut [HudVert]) -> Option<()> {
    let moved: Vec<HudVert> = verts
        .iter()
        .map(|v| {
            let s = split(v.xyz);
            let (p, k) = turn_point(m, [s[0], s[1], s[2]])?;
            let by = |b: u32| (f32::from_bits(b) * k).to_bits();
            let mut n = *v;
            n.xyz = join([p[0], p[1], p[2], s[3]]);
            if let Some(q) = v.q {
                n.q = Some(by(q));
                n.st = v.st.map(|s| by(s as u32) as u64 | (by((s >> 32) as u32) as u64) << 32);
            }
            Some(n)
        })
        .collect::<Option<_>>()?;
    verts.copy_from_slice(&moved);
    Some(())
}

/// The shapes of a list as the game's own 2D records, for the renderer.
pub fn records(recs: &[Rec]) -> Vec<HudRec> {
    recs.iter()
        .filter_map(|r| {
            let kind = match &r.kind {
                Kind::Shape(k) => k.clone(),
                Kind::Sprite(s) => s.shape()?,
                _ => return None,
            };
            Some(HudRec { elem: 0, part: 0, kind })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera at `x`, looking along +z, 512 px to the unit at depth 1.
    fn cam(x: f32) -> Mat4 {
        [[512.0, 0.0, 0.0, 0.0], [0.0, 512.0, 0.0, 0.0], [2048.0, 2048.0, -4000.0, 1.0], [-512.0 * x, 0.0, 4_000_000.0, 0.0]]
    }

    fn see(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
        let o: [f32; 4] = std::array::from_fn(|c| p[0] * m[0][c] + p[1] * m[1][c] + p[2] * m[2][c] + m[3][c]);
        [o[0] / o[3] * 16.0, o[1] / o[3] * 16.0, o[2] / o[3]]
    }

    fn sprite(m: &Mat4, p: [f32; 3], angle: f32) -> Kind {
        Kind::Sprite(Sprite { prim: 0x54, tex0: 1, rgba: 0x8080_8080, at: see(m, p), scale: 4.0 / p[2], uv: [0, 0], size: [256, 256], flip: false, how: Turn::Angle(angle) })
    }

    fn list(m: Mat4, recs: Vec<(u16, Kind)>) -> Fx {
        let key = |ord| Key { work: 0x100, entry: 0x1f_2d20, same: 7, ord };
        Fx { recs: recs.into_iter().map(|(o, kind)| Rec { key: key(o), kind }).collect(), ws: m, hud: Default::default() }
    }

    fn place(r: &Rec) -> [f32; 3] {
        let Kind::Sprite(s) = &r.kind else { panic!("a sprite") };
        s.at
    }

    #[test]
    fn at_its_own_step_nothing_changes() {
        let f = list(cam(0.0), vec![(1, sprite(&cam(0.0), [0.5, 0.2, 10.0], 4000.0))]);
        let t = list(cam(0.0), vec![(1, sprite(&cam(0.0), [0.9, 0.2, 10.0], 100.0))]);
        assert_eq!(at(&f, &t, 0.0, &f.ws), f.recs);
    }

    #[test]
    fn a_spark_keeps_its_place_in_the_world_as_the_camera_moves() {
        // The two lists are seen by two cameras and the picture by a third.
        let (a, b, now) = (cam(0.0), cam(1.0), cam(0.4));
        let f = list(a, vec![(1, sprite(&a, [0.5, 0.2, 10.0], 0.0)), (2, sprite(&a, [2.0, 0.0, 30.0], 0.0))]);
        let t = list(b, vec![(2, sprite(&b, [2.0, 0.0, 30.0], 0.0)), (1, sprite(&b, [0.7, 0.2, 10.0], 0.0))]);
        let r = at(&f, &t, 0.5, &now);
        for (r, p) in r.iter().zip([[0.6, 0.2, 10.0], [2.0, 0.0, 30.0]]) {
            let (got, want) = (place(r), see(&now, p));
            assert!((0..2).all(|i| (got[i] - want[i]).abs() < 1.0), "{got:?} {want:?}");
        }
    }

    #[test]
    fn an_eye_sees_a_spark_at_its_place_and_size() {
        // The game's camera, and an eye aside of it with a wider field, not
        // the same along x and y, and the head on one side.
        let game = cam(0.0);
        let (s, c) = 0.5f32.sin_cos();
        let (fx, fy) = (300.0, 420.0);
        let eye: Mat4 = [[fx * c, fy * s, 0.0, 0.0], [-fx * s, fy * c, 0.0, 0.0], [2048.0, 2048.0, -4000.0, 1.0], [-fx * 0.3 * c, -fy * 0.3 * s, 4_000_000.0, 0.0]];
        let p = [0.5, 0.2, 10.0];
        for how in [Turn::Angle(0.0), Turn::Corner([-8, -8])] {
            let Kind::Sprite(mut spark) = sprite(&game, p, 0.0) else { unreachable!() };
            spark.how = how;
            if let Turn::Corner(_) = how {
                spark.prim = 0x56;
            }
            let f = list(game, vec![(1, Kind::Sprite(spark))]);
            let r = at_aside(&f, &f, 0.5, &game, &eye);
            let Kind::Shape(HudKind::Prim { prim, verts, .. }) = &r[0].kind else { panic!("a shape") };
            assert_eq!((prim & 7, verts.len()), (4, 4));
            // Its corners in the world: on the game's screen `split` / 16 px
            // from the middle, at its depth.
            let Some(HudKind::Prim { verts: flat, .. }) = spark.card() else { panic!() };
            for (v, w) in verts.iter().zip(&flat) {
                let (v, w) = (split(v.xyz), split(w.xyz));
                let world = [(w[0] / 16.0 - 2048.0) / 512.0 * p[2], (w[1] / 16.0 - 2048.0) / 512.0 * p[2], p[2]];
                let want = see(&eye, world);
                assert!((0..2).all(|i| (v[i] - want[i]).abs() < 2.0) && (v[2] - want[2]).abs() < 2.0, "{v:?} {want:?}");
            }
        }
    }

    #[test]
    fn a_line_in_an_eye_is_as_wide_as_in_the_world() {
        // Half the angle of the game's picture: half as wide a line.
        let game = cam(0.0);
        let eye: Mat4 = [[256.0, 0.0, 0.0, 0.0], [0.0, 256.0, 0.0, 0.0], [2048.0, 2048.0, -4000.0, 1.0], [0.0, 0.0, 4_000_000.0, 0.0]];
        let at_px = |x: f32, y: f32| HudVert::at(join([x * 16.0, y * 16.0, 396_000.0, 0.0]));
        let k = HudKind::Prim { prim: 0x4a, tex0: None, rgba: 0, verts: vec![at_px(2048.0, 2048.0), at_px(2068.0, 2048.0), at_px(2068.0, 2068.0)] };
        let f = list(game, vec![(1, Kind::Shape(k))]);
        let r = at_aside(&f, &f, 0.5, &game, &eye);
        assert_eq!(r.len(), 2);
        let Kind::Shape(HudKind::Prim { prim, verts, .. }) = &r[0].kind else { panic!("a shape") };
        let p: Vec<_> = verts.iter().map(|v| split(v.xyz)).collect();
        assert_eq!((prim & 7, p.len()), (4, 4));
        assert_eq!(((p[1][0] - p[0][0]) / 16.0, (p[0][1] - p[2][1]).abs() / 16.0), (10.0, 0.5));
    }

    #[test]
    fn a_flame_fades_to_its_next_drawing() {
        let m = cam(0.0);
        let flame = |uv: [u16; 2]| {
            let Kind::Sprite(s) = sprite(&m, [0.0, 0.0, 10.0], 0.0) else { unreachable!() };
            Kind::Sprite(Sprite { uv, ..s })
        };
        let glow = |v| Kind::Shape(HudKind::Reg { reg: ALPHA_1, value: v });
        let seen = |v, a| {
            let f = list(m, vec![(0, glow(v)), (1, flame([0, 0]))]);
            let t = list(m, vec![(0, glow(v)), (1, flame([256, 0]))]);
            at(&f, &t, a, &cam(0.001)).iter().filter_map(|r| if let Kind::Sprite(s) = &r.kind { Some((s.uv, s.rgba >> 24)) } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(seen(GLOWS, 0.25), [([0, 0], 96), ([256, 0], 32)]);
        assert_eq!(seen(GLOWS, 0.0), [([0, 0], 128)]);
        // What covers the picture instead (smoke) would grow thin half way.
        assert_eq!(seen(0x44, 0.25), [([0, 0], 128)]);
    }

    #[test]
    fn a_turn_goes_the_short_way() {
        let m = cam(0.0);
        let f = list(m, vec![(1, sprite(&m, [0.0, 0.0, 10.0], 4000.0))]);
        let t = list(m, vec![(1, sprite(&m, [0.0, 0.0, 10.0], 104.0))]);
        let Kind::Sprite(Sprite { how: Turn::Angle(r), .. }) = at(&f, &t, 0.5, &m)[0].kind else { panic!() };
        assert!((r.rem_euclid(4096.0) - 4.0).abs() < 0.01, "{r}");
    }

    #[test]
    fn what_ends_or_starts_or_jumps_stays() {
        let m = cam(0.0);
        let f = list(m, vec![(1, sprite(&m, [0.0, 0.0, 10.0], 0.0)), (2, sprite(&m, [-3.0, 0.0, 10.0], 0.0))]);
        let t = list(m, vec![(3, sprite(&m, [0.1, 0.0, 10.0], 0.0)), (2, sprite(&m, [3.0, 0.0, 10.0], 0.0))]);
        assert_eq!(at(&f, &t, 0.5, &m), f.recs);
    }

    #[test]
    fn a_particle_goes_to_itself_when_another_ends() {
        let p = |x: f32| Particle { pos: [x, 0.0, 0.0, 5.0], rot: [0, 0], uv: [0; 4], rgba: [128; 4] };
        let d = |v: Vec<Particle>| ParticleDraw { particles: v, ..empty_batch() };
        let mix = particles(&d(vec![p(0.0), p(10.0), p(20.0)]), &[4, 9, 2], &d(vec![p(12.0), p(22.0), p(90.0)]), &[9, 2, 5], 0.5);
        assert_eq!(mix.particles.iter().map(|p| p.pos[0]).collect::<Vec<_>>(), [0.0, 11.0, 21.0]);
    }

    fn empty_batch() -> ParticleDraw {
        ParticleDraw {
            camera: Default::default(),
            billboard: [[0.0; 4]; 4],
            mode: 1,
            param: 0,
            depth: [0.0; 2],
            particles: Vec::new(),
            material: crate::items::Material {
                texture: None,
                filter: crate::items::Filter::Linear,
                tfx: crate::items::TexFunc::Modulate,
                tcc: true,
                blend: crate::items::Blend::Alpha,
                depth_test: crate::items::DepthTest::GreaterEqual,
                depth_write: false,
                alpha_ref: None,
                fog: None,
                repeat: false,
                alpha_fail: false,
            },
            gs_alpha: None,
        }
    }
}
