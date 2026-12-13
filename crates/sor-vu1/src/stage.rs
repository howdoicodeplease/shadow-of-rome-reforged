//! The stage (SCR) and blood-decal programs (docs/vu1/stage.md), with their
//! full-clipping versions (docs/vu1/clipping.md §7).
//!
//! One implementation covers the family; each member is a combination of:
//! the colour source (prelit bytes, point lights, a constant, or blood with
//! per-vertex alpha), an optional screen-space back-face test (normal or
//! mirrored sense) and either the trivial reject or full polygon clipping.

use crate::clip::{backfacing, clip_triangle, trivially_out, Rec, NULL_TAG, PRIM0, PRIM1, VMAT};
use crate::mem::VuMem;
use crate::programs::{
    chain, clip_bits, ftoi, itof12, kick_mem, lanes, madd_s, part_alpha, ps, Call, Native, VuState,
    V4,
};
use sor_ps2::Ps2F32;

/// Where a stage vertex's colour comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StageColour {
    /// The prelit bytes as uploaded; alpha = 0x3ee.z.
    Prelit,
    /// Prelit plus four point lights (stage[2], stage.md §5.3).
    Lit,
    /// The raw words of 0x3ef (stage[21], §5.6).
    Const,
    /// Blood: all four bytes, the flag byte as alpha (§5.9).
    Blood,
}

/// Back-face test sense.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cull {
    None,
    /// `f & 1 ? neg : !neg` (stage[1], [3], [5], [7]).
    Normal,
    /// The opposite sense, for the mirrored water-reflection pass (0x40c3f0).
    Mirror,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StageVariant {
    pub colour: StageColour,
    pub cull: Cull,
    pub clip: bool,
}

#[derive(Clone, Copy)]
struct Header {
    alpha: u32,
    fs: Ps2F32,
    konst: [u32; 4],
    wc: [V4; 4],
    ws: [V4; 4],
    lc: [V4; 4],
    lv: [V4; 4],
}

pub(crate) struct StageProg {
    v: StageVariant,
    h: Option<Header>,
    /// Screen positions of the previous two vertices (back-face history).
    scr: [[Ps2F32; 3]; 2],
    // Clipping versions only:
    first: bool,
    hist: [V4; 3],
    saved_in: [[u32; 4]; 8],
    saved_out: [[u32; 4]; 6],
}

impl StageProg {
    pub(crate) fn new(v: StageVariant) -> Self {
        StageProg {
            v,
            h: None,
            scr: [[Ps2F32::ZERO; 3]; 2],
            first: true,
            hist: [[Ps2F32::ZERO; 4]; 3],
            saved_in: [[0; 4]; 8],
            saved_out: [[0; 4]; 6],
        }
    }

    fn cull(&self, p2: [Ps2F32; 3], p1: [Ps2F32; 3], p0: [Ps2F32; 3], f: u32) -> bool {
        match self.v.cull {
            Cull::None => false,
            Cull::Normal => backfacing(p2, p1, p0, f & 1 != 0),
            Cull::Mirror => !backfacing(p2, p1, p0, f & 1 != 0),
        }
    }

    /// The clipping versions' emit: the fan packet at 0x106, fog recomputed
    /// from `V·p` (and dropped by the GS: Prim1 clears FGE).
    fn emit_clip(
        &self,
        mem: &mut VuMem,
        h: &Header,
        poly: &[Rec],
        parity: u32,
        kicks: &mut Vec<Vec<u8>>,
    ) {
        kick_mem(mem, NULL_TAG, 1, kicks);
        kick_mem(mem, NULL_TAG, 1, kicks);
        let n = poly.len() as u32;
        mem.set_lane(PRIM1, 0, n | 0x8000);
        let v = mem.mat(VMAT);
        let one = Ps2F32::ONE;
        let c255 = ps(255.0);
        // The ST qword's w is never written: it keeps the register's old
        // value, Wc[2].w in the prelit and blood versions (VF28).
        let st_w = if self.v.colour == StageColour::Lit {
            0
        } else {
            h.wc[2][3].to_bits()
        };
        let mut scr = Vec::with_capacity(poly.len());
        for (k, r) in poly.iter().enumerate() {
            let s = chain(&v, r.pos, [0, 1, 2, 3]);
            let q = one / s[3];
            let sw = h.fs * s[2];
            let sp = [s[0] * q, s[1] * q, s[2] * q, (sw * q).min(c255)];
            let o = PRIM1 + 1 + 3 * k as u32;
            mem.set_q(
                o,
                [
                    (r.st[0] * q).to_bits(),
                    (r.st[1] * q).to_bits(),
                    (one * q).to_bits(),
                    st_w,
                ],
            );
            let alpha = if self.v.colour == StageColour::Blood {
                ftoi(r.col[3], 0)
            } else {
                h.alpha
            };
            mem.set_q(
                o + 1,
                [
                    ftoi(r.col[0], 0),
                    ftoi(r.col[1], 0),
                    ftoi(r.col[2], 0),
                    alpha,
                ],
            );
            mem.set_q(o + 2, sp.map(|x| ftoi(x, 4)));
            scr.push([sp[0], sp[1], sp[2]]);
            if k == 2 && self.cull(scr[0], scr[1], scr[2], parity) {
                return;
            }
        }
        kick_mem(mem, PRIM1, 1 + 3 * n, kicks);
    }
}

fn itof0(q: [u32; 4]) -> V4 {
    q.map(|x| Ps2F32::from_i32(x as i32))
}

impl Native for StageProg {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        if call.entry.is_some() {
            let it = call.itop;
            let base = mem.f(it + 1);
            self.h = Some(Header {
                alpha: part_alpha(mem),
                fs: mem.f(it)[3],
                konst: mem.q(it + 1),
                wc: mem.mat(it + 2),
                ws: mem.mat(it + 6),
                lc: mem.mat(it + 10).map(|c| lanes(|l| c[l] * base[l])),
                lv: mem.mat(it + 14),
            });
            self.first = true;
            return;
        }
        let Some(h) = self.h else { return };
        let v = self.v;
        let top = call.top;
        let tag = mem.q(top);
        let n = tag[0] & 0x7fff;
        let one = Ps2F32::ONE;
        let c255 = ps(255.0);
        let outtag = top + 1 + 4 * n;
        let mut cur = outtag + 1;
        if v.clip {
            let mut prim0 = mem.q(PRIM0);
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
        } else {
            mem.set_q(outtag, tag);
        }
        for k in 0..n {
            let iq = top + 1 + 4 * k;
            let pf = mem.f(iq);
            let p = [pf[0], pf[1], pf[2], one];
            let uv = mem.q(iq + 2);
            let rgbf = mem.q(iq + 3);
            let sc = chain(&h.ws, p, [3, 0, 1, 2]);
            let kc = chain(&h.wc, p, [0, 1, 2, 3]);
            let qq = one / sc[3];
            let sw = h.fs * sc[2];
            let sv = [sc[0] * qq, sc[1] * qq, sc[2] * qq, (sw * qq).min(c255)];
            let stq = [
                itof12(uv[0]) * qq,
                itof12(uv[1]) * qq,
                one * qq,
                Ps2F32::ZERO * qq,
            ];
            let rgba = match v.colour {
                StageColour::Prelit => [rgbf[0], rgbf[1], rgbf[2], h.alpha],
                StageColour::Blood => rgbf,
                StageColour::Const => h.konst,
                StageColour::Lit => {
                    let c = itof0(rgbf);
                    let d = [0, 1, 2].map(|r| lanes(|l| h.lv[r][l] - p[r]));
                    let d2 = lanes(|l| {
                        let a = d[0][l] * d[0][l];
                        let a = d[1][l].mul_add(d[1][l], a);
                        d[2][l].mul_add(d[2][l], a)
                    });
                    let t = lanes(|l| one - d2[l] * h.lv[3][l]);
                    let a = lanes(|l| t[l].max(Ps2F32::ZERO));
                    let mut acc = lanes(|l| c[l] * one);
                    for (j, &aj) in a.iter().enumerate() {
                        acc = madd_s(acc, h.lc[j], aj);
                    }
                    let col = lanes(|l| acc[l].max(Ps2F32::ZERO).min(c255));
                    [ftoi(col[0], 0), ftoi(col[1], 0), ftoi(col[2], 0), h.alpha]
                }
            };
            let stw = stq.map(Ps2F32::to_bits);
            mem.set_q(cur, stw);
            mem.set_q(cur + 1, rgba);
            let scr = [sv[0], sv[1], sv[2]];
            let mut cull = false;
            if v.cull != Cull::None {
                let [p2, p1] = self.scr;
                cull = self.cull(p2, p1, scr, rgbf[3]);
                self.scr = [p1, scr];
            }
            let fog = ftoi(sv[3], 4);
            let adc = if v.clip {
                self.hist = [self.hist[1], self.hist[2], kc];
                let flags = (clip_bits(self.hist[0]) << 12)
                    | (clip_bits(self.hist[1]) << 6)
                    | clip_bits(self.hist[2]);
                st.clip = ((st.clip << 18) | flags) & 0xff_ffff;
                let vi05 = (rgbf[3] & 2) + u32::from(flags & 0x3ffff != 0) + 0x20 * u32::from(cull);
                if vi05 & 3 == 1 && !trivially_out(st.clip) {
                    let from_output = v.colour == StageColour::Lit;
                    let rec = |pos: V4, back: u32| Rec {
                        pos,
                        col: itof0(if from_output {
                            mem.q(cur + 1 - 3 * back)
                        } else {
                            mem.q(iq + 3 - 4 * back)
                        }),
                        st: mem.q(iq + 2 - 4 * back).map(itof12),
                    };
                    let tri = [
                        rec(self.hist[0], 2),
                        rec(self.hist[1], 1),
                        rec(self.hist[2], 0),
                    ];
                    let poly = clip_triangle(tri);
                    if !poly.is_empty() {
                        self.emit_clip(mem, &h, &poly, rgbf[3], kicks);
                    }
                }
                vi05 != 0
            } else {
                st.clip = ((st.clip << 6) | clip_bits(kc)) & 0xff_ffff;
                st.clip & 0x3ffff != 0 || rgbf[3] & 2 != 0 || cull
            };
            let fw = if adc { (fog & 0xffff) | 0x8000 } else { fog };
            mem.set_q(
                cur + 2,
                [ftoi(sv[0], 4), ftoi(sv[1], 4), ftoi(sv[2], 4), fw],
            );
            cur += 3;
        }
        let total = cur - outtag - 1;
        if v.clip {
            kick_mem(mem, outtag, 1 + total, kicks);
            if n >= 2 {
                for (k, q) in self.saved_in.iter_mut().enumerate() {
                    *q = mem.q(top + 1 + 4 * (n - 2) + k as u32);
                }
            }
            for (k, q) in self.saved_out.iter_mut().enumerate() {
                *q = mem.q(cur - 6 + k as u32);
            }
        } else {
            kick_mem(mem, outtag, 1 + total, kicks);
        }
    }
}
