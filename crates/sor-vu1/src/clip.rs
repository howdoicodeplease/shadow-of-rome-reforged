//! The full-clipping programs: model[3] (0x40c2b0) and model[4] (0x40c2c0),
//! with the clipper they share with the stage and blood programs
//! (docs/vu1/clipping.md).
//!
//! A triangle of the strip that has a vertex outside the Wc volume is not
//! dropped as in the non-clipping siblings: it is clipped against the six
//! planes `|x|, |y|, |z| <= w` (Sutherland–Hodgman, in the order −z, +z,
//! −x, +x, −y, +y) and the piece is sent at once as its own triangle fan.
//! The strip vertex itself always gets ADC.
//!
//! Like the microcode, this reads the previous two vertices' colours and
//! texture coordinates back from VU memory (output and input areas), and it
//! keeps the batch-continuation copies the programs make, so a strip that
//! continues across a batch clips the same way.

use crate::mem::VuMem;
use crate::programs::{
    chain, clip_bits, ftoi, itof12, kick_mem, lanes, madd_s, mul_s, part_alpha, ps, Call, Native,
    VuState, V4,
};
use sor_ps2::Ps2F32;

/// Null GIF tag kicked twice before a clipped polygon (a sync idiom).
pub(crate) const NULL_TAG: u32 = 0x100;
/// Prim0: the batch output tag (strip).
pub(crate) const PRIM0: u32 = 0x101;
/// V: clip space to screen.
pub(crate) const VMAT: u32 = 0x102;
/// Prim1: the clipped polygon's tag (fan); its packet follows.
pub(crate) const PRIM1: u32 = 0x106;

/// One clipper record: clip-space position, colour, texture coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rec {
    pub pos: V4,
    pub col: V4,
    pub st: V4,
}

fn add0(v: V4) -> V4 {
    lanes(|l| v[l] + Ps2F32::ZERO)
}

/// The intersect sub: the point where edge P→Q crosses `pos[c] = s*w`,
/// with every attribute (record qword) interpolated in clip space.
fn intersect<const N: usize>(p: &[V4; N], q: &[V4; N], c: usize, s: Ps2F32) -> [V4; N] {
    let pw = p[0][3] * s;
    let qw = q[0][3] * s;
    let dpv = lanes(|l| p[0][l] - pw);
    let dqv = lanes(|l| q[0][l] - qw);
    let den = dqv[c] - dpv[c];
    let t = (Ps2F32::ZERO + dpv[c] / den).abs();
    std::array::from_fn(|k| lanes(|l| (q[k][l] - p[k][l]) * t + p[k][l]))
}

/// The shared six-plane clipper over records of `N` qwords, the first
/// being the clip-space position (model[13] carries a fourth qword).
pub(crate) fn clip_records<const N: usize>(tri: [[V4; N]; 3]) -> Vec<[V4; N]> {
    // (flag bit, component, sign) per pass: −z, +z, −x, +x, −y, +y.
    const PASSES: [(u32, usize, f32); 6] = [
        (5, 2, -1.0),
        (4, 2, 1.0),
        (1, 0, -1.0),
        (0, 0, 1.0),
        (3, 1, -1.0),
        (2, 1, 1.0),
    ];
    let mut src: Vec<[V4; N]> = vec![tri[0], tri[1], tri[2], tri[0]];
    let mut count = 3;
    for &(bit, c, s) in &PASSES {
        let s = ps(s);
        let mut dst = Vec::with_capacity(count + 4);
        for e in 0..count {
            let p = src[e].map(add0);
            let q = src[e + 1];
            let pout = clip_bits(p[0]) & (1 << bit) != 0;
            let qout = clip_bits(q[0]) & (1 << bit) != 0;
            match (pout, qout) {
                (true, false) => dst.push(intersect(&p, &q, c, s)),
                (true, true) => {}
                (false, true) => {
                    dst.push(p);
                    dst.push(intersect(&p, &q, c, s));
                }
                (false, false) => dst.push(p),
            }
        }
        if dst.is_empty() {
            return Vec::new();
        }
        count = dst.len();
        dst.push(dst[0]);
        src = dst;
    }
    src.truncate(count);
    src
}

/// Clips the triangle (records in strip order) against the six planes.
/// Returns the final polygon, or an empty list when a pass leaves nothing.
pub(crate) fn clip_triangle(tri: [Rec; 3]) -> Vec<Rec> {
    clip_records(tri.map(|r| [r.pos, r.col, r.st]))
        .into_iter()
        .map(|[pos, col, st]| Rec { pos, col, st })
        .collect()
}

/// `ITOF0` of a qword.
pub(crate) fn itof0(q: [u32; 4]) -> V4 {
    q.map(|x| Ps2F32::from_i32(x as i32))
}

/// `ITOF12` of a qword.
pub(crate) fn itof12q(q: [u32; 4]) -> V4 {
    q.map(itof12)
}

/// Screen-space back-face test of the triangle (p2, p1, p0), p0 newest:
/// `z = (a × b).z` with `a = p1 − p0`, `b = p2 − p0` (OPMULA/OPMSUB), its
/// sign flag against the strip parity.
pub(crate) fn backfacing(p2: [Ps2F32; 3], p1: [Ps2F32; 3], p0: [Ps2F32; 3], parity: bool) -> bool {
    let a = [p1[0] - p0[0], p1[1] - p0[1]];
    let b = [p2[0] - p0[0], p2[1] - p0[1]];
    let cz = b[0].mul_sub(a[1], a[0] * b[1]);
    let neg = cz.to_bits() >> 31 != 0;
    if parity {
        neg
    } else {
        !neg
    }
}

/// The trivial reject of the dispatcher: all three vertices beyond the same
/// plane (`FCOR` over the 18 flag bits of the triangle).
pub(crate) fn trivially_out(flags: u32) -> bool {
    [
        0xff7df7u32,
        0xffbefb,
        0xffdf7d,
        0xffefbe,
        0xfdf7df,
        0xfefbef,
    ]
    .iter()
    .any(|&m| (flags | m) & 0xff_ffff == 0xff_ffff)
}

#[derive(Clone, Copy)]
struct Header {
    alpha: u32,
    fog_word: u32,
    wc: [V4; 4],
    lc: [V4; 4],
}

/// model[3] (0x40c2b0) and, with `back`, model[4] (0x40c2c0).
pub(crate) struct ModelClip {
    back: bool,
    h: Option<Header>,
    first: bool,
    /// Clip-space positions of the last three vertices (VF05..VF07).
    hist: [V4; 3],
    /// Screen positions of the previous two vertices (model[4]).
    scr: [[Ps2F32; 3]; 2],
    /// Input qwords of the previous batch's last two vertices.
    saved_in: [[u32; 4]; 8],
    /// Output qwords of the previous batch's last two vertices.
    saved_out: [[u32; 4]; 6],
}

impl ModelClip {
    pub(crate) fn new(back: bool) -> Self {
        ModelClip {
            back,
            h: None,
            first: true,
            hist: [[Ps2F32::ZERO; 4]; 3],
            scr: [[Ps2F32::ZERO; 3]; 2],
            saved_in: [[0; 4]; 8],
            saved_out: [[0; 4]; 6],
        }
    }

    /// The emit sub: builds the fan packet at 0x106 and kicks it.
    fn emit(
        &self,
        mem: &mut VuMem,
        h: &Header,
        poly: &[Rec],
        parity: bool,
        kicks: &mut Vec<Vec<u8>>,
    ) {
        kick_mem(mem, NULL_TAG, 1, kicks);
        kick_mem(mem, NULL_TAG, 1, kicks);
        let n = poly.len() as u32;
        mem.set_lane(PRIM1, 0, n | 0x8000);
        let v = mem.mat(VMAT);
        let one = Ps2F32::ONE;
        // model[4] converts the raw 0xff0 word with FTOI4 (a denormal: 0).
        let fw = if self.back {
            ftoi(Ps2F32::from_bits(h.fog_word), 4)
        } else {
            h.fog_word
        };
        let mut scr = Vec::with_capacity(poly.len());
        for (k, r) in poly.iter().enumerate() {
            let s = chain(&v, r.pos, [0, 1, 2, 3]);
            let q = one / s[3];
            let sp = [s[0] * q, s[1] * q, s[2] * q];
            let o = PRIM1 + 1 + 3 * k as u32;
            mem.set_q(
                o,
                [
                    (r.st[0] * q).to_bits(),
                    (r.st[1] * q).to_bits(),
                    (one * q).to_bits(),
                    0,
                ],
            );
            mem.set_q(
                o + 1,
                [
                    ftoi(r.col[0], 0),
                    ftoi(r.col[1], 0),
                    ftoi(r.col[2], 0),
                    h.alpha,
                ],
            );
            mem.set_q(o + 2, [ftoi(sp[0], 4), ftoi(sp[1], 4), ftoi(sp[2], 4), fw]);
            scr.push(sp);
            if self.back && k == 2 && backfacing(scr[0], scr[1], scr[2], parity) {
                return;
            }
        }
        kick_mem(mem, PRIM1, 1 + 3 * n, kicks);
    }
}

impl Native for ModelClip {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        if call.entry.is_some() {
            let it = call.itop;
            let b = mem.f(it + 1);
            let base4 = [b[0], b[1], b[2], ps(128.0)];
            self.h = Some(Header {
                alpha: part_alpha(mem),
                fog_word: mem.lane(it + 1, 3),
                wc: mem.mat(it + 2),
                lc: mem.mat(it + 10).map(|c| lanes(|l| c[l] * base4[l])),
            });
            self.first = true;
            return;
        }
        let Some(h) = self.h else { return };
        let it = call.itop;
        let ws = mem.mat(it + 6);
        let lv = mem.mat(it + 14);
        let w_scale = Ps2F32::ONE * Ps2F32::from_bits(0x3b84_2108);
        let one = Ps2F32::ONE;
        let zero = Ps2F32::ZERO;
        let clamp = [ps(255.0), ps(255.0), ps(255.0), ps(128.0)];
        let top = call.top;
        let tag = mem.q(top);
        let n = tag[0] & 0x7fff;
        let outtag = top + 1 + 4 * n;
        let mut prim0 = mem.q(PRIM0);
        let mut cur = outtag + 1;
        if self.first {
            prim0[0] = tag[0];
            self.first = false;
        } else {
            for (k, q) in self.saved_in.iter().enumerate() {
                mem.set_q(top - 7 + k as u32, *q);
            }
            prim0[0] = tag[0].wrapping_add(2);
            for q in self.saved_out {
                mem.set_q(cur, q);
                cur += 1;
            }
        }
        mem.set_q(outtag, prim0);
        for k in 0..n {
            let iq = top + 1 + 4 * k;
            let pq = mem.q(iq);
            let nq = mem.q(iq + 1);
            let uv = mem.q(iq + 2);
            let hv = mem.q(iq + 3);
            let f = Ps2F32::from_bits;
            let ma = mem.mat(pq[3]);
            let m: [V4; 4] = if nq[3] == 0 {
                ma
            } else {
                let wx = Ps2F32::from_i32(hv[0] as i32) * w_scale;
                let wy = Ps2F32::from_i32(hv[1] as i32) * w_scale;
                let mb = mem.mat(nq[3]);
                [0, 1, 2, 3].map(|c| madd_s(mul_s(ma[c], wx), mb[c], wy))
            };
            let nv = [f(nq[0]), f(nq[1]), f(nq[2]), one];
            let p = [f(pq[0]), f(pq[1]), f(pq[2]), one];
            let nw = madd_s(madd_s(mul_s(m[0], nv[0]), m[1], nv[1]), m[2], nv[2]);
            let pw = chain(&m, p, [0, 1, 2, 3]);
            let pw1 = [pw[0], pw[1], pw[2], one];
            let nw1 = [nw[0], nw[1], nw[2], one];
            let d = chain(&lv, nw1, [0, 1, 2, 3]);
            let d = lanes(|l| d[l].max(zero));
            let sc = chain(&ws, pw1, [0, 1, 2, 3]);
            let c = chain(&h.lc, d, [3, 0, 1, 2]);
            let c = lanes(|l| c[l].min(clamp[l]));
            let qq = one / sc[3];
            let scr = [sc[0] * qq, sc[1] * qq, sc[2] * qq];
            let stq = [itof12(uv[0]) * qq, itof12(uv[1]) * qq, one * qq, zero * qq];
            let rgba = [ftoi(c[0], 0), ftoi(c[1], 0), ftoi(c[2], 0), h.alpha];
            mem.set_q(cur, stq.map(Ps2F32::to_bits));
            mem.set_q(cur + 1, rgba);

            self.hist = [self.hist[1], self.hist[2], chain(&h.wc, pw1, [0, 1, 2, 3])];
            let flags = (clip_bits(self.hist[0]) << 12)
                | (clip_bits(self.hist[1]) << 6)
                | clip_bits(self.hist[2]);
            st.clip = ((st.clip << 18) | flags) & 0xff_ffff;
            let mut vi05 = (hv[2] & 0x10) + u32::from(flags & 0x3ffff != 0);
            let parity = hv[2] & 0x08 != 0;
            if self.back {
                let [p2, p1] = self.scr;
                if backfacing(p2, p1, scr, parity) {
                    vi05 |= 0x20;
                }
                self.scr = [p1, scr];
            }
            if vi05 & 0x11 == 1 && !trivially_out(st.clip) {
                let rec = |pos: V4, o: u32, i: u32| Rec {
                    pos,
                    col: itof0(mem.q(o)),
                    st: itof12q(mem.q(i)),
                };
                let tri = [
                    rec(self.hist[0], cur + 1 - 6, iq + 2 - 8),
                    rec(self.hist[1], cur + 1 - 3, iq + 2 - 4),
                    rec(self.hist[2], cur + 1, iq + 2),
                ];
                let poly = clip_triangle(tri);
                if !poly.is_empty() {
                    self.emit(mem, &h, &poly, parity, kicks);
                }
            }
            let fw = if vi05 != 0 {
                0x8000 | h.fog_word
            } else {
                h.fog_word
            };
            mem.set_q(
                cur + 2,
                [ftoi(scr[0], 4), ftoi(scr[1], 4), ftoi(scr[2], 4), fw],
            );
            cur += 3;
        }
        let total = cur - outtag - 1;
        kick_mem(mem, outtag, 1 + total, kicks);
        if n >= 2 {
            for (k, q) in self.saved_in.iter_mut().enumerate() {
                *q = mem.q(top + 1 + 4 * (n - 2) + k as u32);
            }
        }
        for (k, q) in self.saved_out.iter_mut().enumerate() {
            *q = mem.q(cur - 6 + k as u32);
        }
    }
}
