//! The model effect passes (docs/vu1/model-effects.md): mask plane cull
//! (model[14]), screen-space UV for semi-transparent parts (model[15]) and
//! refraction (model[10]), the specular light-map passes (model[11], one
//! pass; model[12], lit pass plus light-map pass in one kick) and the
//! shadow-map caster (model[16]).

use crate::clip::backfacing;
use crate::mem::VuMem;
use crate::programs::{
    chain, clip_bits, ftoi, itof12, kick_mem, lanes, madd_s, mul_s, part_alpha, ps, Call, Native,
    VuState, V4,
};
use sor_ps2::Ps2F32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fx {
    /// model[14] 0x40c360: lit, plus a per-vertex plane cull.
    Mask,
    /// model[15] 0x40c370: lit, ST from the screen position and normal.
    Semi,
    /// model[10] 0x40c320: constant colour, ST into the copied frame.
    Refract,
    /// model[11] 0x40c330: light-map pass, constant colour, back-face cull.
    Spec2,
    /// model[12] 0x40c340: lit pass and light-map pass in one kick.
    Spec3,
    /// model[16] 0x40c390: shadow-map caster.
    Shadow,
}

/// `I = 1/1024` for the screen-space UVs.
const I_1024: u32 = 0x3a80_0000;
const MASK_MAT: u32 = 0x284;
const CONST_RGBA: u32 = 0x3e7;
const R_MAT: u32 = 0x3e8;
const H_VEC: u32 = 0x3eb;
const TEX_PACKET: u32 = 0x3ec;
const ENV_A: u32 = 0x1ae;
const ENV_B: u32 = 0x1b5;

#[derive(Clone, Copy)]
struct Header {
    alpha: u32,
    fog_word: u32,
    base: V4,
    wc: [V4; 4],
    ws: [V4; 4],
    lc: [V4; 4],
    lv: [V4; 4],
    rate: Ps2F32,
    /// Matrices and constants the init loads into registers.
    m_col: [V4; 4],
    m_tex: [V4; 4],
    r: [V4; 4],
    hvec: V4,
    krgba: [u32; 4],
}

pub(crate) struct Effect {
    fx: Fx,
    h: Option<Header>,
    /// First MSCNT after MSCAL (one-time kick, first-chunk layout).
    first: bool,
    /// Screen positions of the previous two vertices (model[11]).
    scr: [[Ps2F32; 3]; 2],
    /// Last two output vertices of each pass (model[12] replay).
    replay: [[[u32; 4]; 6]; 2],
}

impl Effect {
    pub(crate) fn new(fx: Fx) -> Self {
        Effect {
            fx,
            h: None,
            first: true,
            scr: [[Ps2F32::ZERO; 3]; 2],
            replay: [[[0; 4]; 6]; 2],
        }
    }
}

/// Follows GIF tags from `addr` to EOP (as `XGKICK` does) and returns the
/// packet length in qwords.
pub(crate) fn gif_len(mem: &VuMem, addr: u32) -> u32 {
    let mut a = addr;
    for _ in 0..64 {
        let t = mem.q(a);
        let nloop = t[0] & 0x7fff;
        let nreg = match t[1] >> 28 {
            0 => 16,
            n => n,
        };
        let flg = (t[1] >> 26) & 3;
        let n = match flg {
            0 => nloop * nreg,
            1 => (nloop * nreg).div_ceil(2),
            _ => nloop,
        };
        a += 1 + n;
        if t[0] & 0x8000 != 0 {
            break;
        }
    }
    a - addr
}

/// The skinning matrix of a vertex (model-base.md §3.4 item 1).
pub(crate) fn blend(mem: &VuMem, pq: [u32; 4], nq: [u32; 4], hv: [u32; 4]) -> [V4; 4] {
    let ma = mem.mat(pq[3]);
    if nq[3] == 0 {
        return ma;
    }
    let w_scale = Ps2F32::ONE * Ps2F32::from_bits(0x3b84_2108);
    let wx = Ps2F32::from_i32(hv[0] as i32) * w_scale;
    let wy = Ps2F32::from_i32(hv[1] as i32) * w_scale;
    let mb = mem.mat(nq[3]);
    [0, 1, 2, 3].map(|c| madd_s(mul_s(ma[c], wx), mb[c], wy))
}

/// `nV = R·nW + (0,0,0,1)` and `X = nV × H` (OPMULA/OPMSUB); returns
/// `0.5 + X.xy * rate` (ADDAi 0.5, then MADD by the rate).
pub(crate) fn env_uv(r: [V4; 4], h: V4, nw: V4, rate: Ps2F32) -> [Ps2F32; 2] {
    let one = Ps2F32::ONE;
    let zero = Ps2F32::ZERO;
    let unit = [zero, zero, zero, one];
    let rm = [r[0], r[1], r[2], unit];
    let nv = chain(&rm, [nw[0], nw[1], nw[2], one], [0, 1, 2, 3]);
    let x = [
        h[1].mul_sub(nv[2], nv[1] * h[2]),
        h[2].mul_sub(nv[0], nv[2] * h[0]),
    ];
    let half = zero + ps(0.5);
    [x[0].mul_add(rate, half), x[1].mul_add(rate, half)]
}

impl Native for Effect {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        let fx = self.fx;
        if call.entry.is_some() {
            let it = call.itop;
            let b = mem.f(it + 1);
            let base4 = [b[0], b[1], b[2], ps(128.0)];
            let lc = mem.mat(it + 10);
            let rate = match fx {
                Fx::Spec2 | Fx::Spec3 => mem.f(TEX_PACKET)[3],
                _ => Ps2F32::ZERO,
            };
            self.h = Some(Header {
                alpha: part_alpha(mem),
                fog_word: mem.lane(it + 1, 3),
                base: base4,
                wc: mem.mat(it + 2),
                ws: mem.mat(it + 6),
                lc: lc.map(|c| lanes(|l| c[l] * base4[l])),
                lv: mem.mat(it + 14),
                rate,
                m_col: mem.mat(0x3f8),
                m_tex: mem.mat(0x3fc),
                r: mem.mat(R_MAT),
                hvec: mem.f(H_VEC),
                krgba: mem.q(CONST_RGBA),
            });
            self.first = true;
            return;
        }
        let Some(h) = self.h else { return };
        if fx == Fx::Spec2 && self.first && mem.lane(TEX_PACKET, 2) != 0 {
            let n = gif_len(mem, TEX_PACKET);
            kick_mem(mem, TEX_PACKET, n, kicks);
        }
        let first = std::mem::replace(&mut self.first, false);
        let one = Ps2F32::ONE;
        let zero = Ps2F32::ZERO;
        let clamp = [ps(255.0), ps(255.0), ps(255.0), ps(128.0)];
        let top = call.top;
        let tag = mem.q(top);
        let n = tag[0] & 0x7fff;
        let out = top + 1 + 4 * n;
        // Output layout: one pass, or model[12]'s two passes.
        let mut cur = out + 1;
        let mut cur2 = 0;
        let extra = u32::from(!first) * 2;
        if fx == Fx::Spec3 {
            for k in 0..7 {
                let q = mem.q(ENV_A + k);
                mem.set_q(out + k, q);
            }
            let mut t1 = tag;
            t1[0] = n + extra;
            mem.set_q(out + 7, t1);
            cur = out + 8;
            let out2 = cur + 3 * (n + extra);
            for k in 0..7 {
                mem.set_q(out2 + k, mem.q(ENV_B + k));
            }
            let mut t2 = tag;
            if !first {
                // MTIR/MFIR: the 16-bit word + 2, sign-extended.
                t2[0] = (tag[0] & 0xffff).wrapping_add(2) as u16 as i16 as i32 as u32;
            }
            mem.set_q(out2 + 7, t2);
            cur2 = out2 + 8;
            if !first {
                for (k, (a, b)) in self.replay[0].iter().zip(&self.replay[1]).enumerate() {
                    mem.set_q(cur + k as u32, *a);
                    mem.set_q(cur2 + k as u32, *b);
                }
                cur += 6;
                cur2 += 6;
            }
        } else {
            mem.set_q(out, tag);
        }
        if fx == Fx::Shadow {
            kick_mem(mem, TEX_PACKET, gif_len(mem, TEX_PACKET), kicks);
        }
        let mk = mem.mat(MASK_MAT);
        for k in 0..n {
            let iq = top + 1 + 4 * k;
            let pq = mem.q(iq);
            let nq = mem.q(iq + 1);
            let uv = mem.q(iq + 2);
            let hv = mem.q(iq + 3);
            let f = Ps2F32::from_bits;
            let p = [f(pq[0]), f(pq[1]), f(pq[2]), one];
            let nv = [f(nq[0]), f(nq[1]), f(nq[2]), one];
            let m = if fx == Fx::Shadow {
                mem.mat(pq[3])
            } else {
                blend(mem, pq, nq, hv)
            };
            let nw = madd_s(madd_s(mul_s(m[0], nv[0]), m[1], nv[1]), m[2], nv[2]);
            let pw = chain(&m, p, [0, 1, 2, 3]);
            let pw1 = [pw[0], pw[1], pw[2], one];
            let nw1 = [nw[0], nw[1], nw[2], one];
            let order = if fx == Fx::Spec2 {
                [3, 0, 1, 2]
            } else {
                [0, 1, 2, 3]
            };
            let sc = chain(&h.ws, pw1, order);
            let qq = one / sc[3];
            let sq = [sc[0] * qq, sc[1] * qq, sc[2] * qq];
            let kc = chain(&h.wc, pw1, [0, 1, 2, 3]);
            let lit = || {
                let d = chain(&h.lv, nw1, [0, 1, 2, 3]);
                let d = lanes(|l| d[l].max(zero));
                let c = chain(&h.lc, d, [3, 0, 1, 2]);
                let c = lanes(|l| c[l].min(clamp[l]));
                [ftoi(c[0], 0), ftoi(c[1], 0), ftoi(c[2], 0), h.alpha]
            };
            // Screen-space UV of model[15]/[10]: ((Sq*I - c*I) + k*nW)*Q.
            let screen_uv = |c: [Ps2F32; 2], kk: Ps2F32| {
                let i = Ps2F32::from_bits(I_1024);
                let s = [0, 1].map(|l| {
                    let acc = c[l].mul_sub(i, sq[l] * i);
                    (nw[l] * kk).mul_add(one, acc)
                });
                [s[0] * qq, s[1] * qq, one * qq, zero * qq]
            };
            let (stq, rgba) = match fx {
                Fx::Mask | Fx::Spec3 => (
                    [itof12(uv[0]) * qq, itof12(uv[1]) * qq, one * qq, zero * qq],
                    lit(),
                ),
                Fx::Semi => (screen_uv([ps(237.0), ps(127.0)], one), lit()),
                Fx::Refract => {
                    let r = mem.f(0x3e8);
                    let b = h.base;
                    (
                        screen_uv([r[0], r[1]], r[2]),
                        [ftoi(b[0], 0), ftoi(b[1], 0), ftoi(b[2], 0), h.alpha],
                    )
                }
                Fx::Spec2 => {
                    let e = env_uv(h.r, h.hvec, nw, h.rate);
                    ([e[0] * qq, e[1] * qq, one * qq, zero * qq], h.krgba)
                }
                Fx::Shadow => {
                    let t = chain(&h.m_tex, pw1, [0, 1, 2, 3]);
                    let c = chain(&h.m_col, pw1, [0, 1, 2, 3]);
                    (t, c.map(|x| ftoi(x, 0)))
                }
            };
            let stw = stq.map(Ps2F32::to_bits);
            st.clip = ((st.clip << 6) | clip_bits(kc)) & 0xff_ffff;
            let mut vi05 = (hv[2] & 0x10) + u32::from(st.clip & 0x3ffff != 0);
            match fx {
                Fx::Mask => {
                    let z = chain(&mk, pw1, [0, 1, 2, 3])[2];
                    vi05 += z.to_bits() >> 31;
                }
                Fx::Spec2 => {
                    let [p2, p1] = self.scr;
                    if backfacing(p2, p1, sq, hv[2] & 0x08 != 0) {
                        vi05 |= 0x20;
                    }
                    self.scr = [p1, sq];
                }
                _ => {}
            }
            let fw = if fx == Fx::Shadow {
                (vi05 as u16).wrapping_neg() as u32
            } else if vi05 != 0 {
                0x8000 | h.fog_word
            } else {
                h.fog_word
            };
            let xyz = [ftoi(sq[0], 4), ftoi(sq[1], 4), ftoi(sq[2], 4), fw];
            mem.set_q(cur, stw);
            mem.set_q(cur + 1, rgba);
            mem.set_q(cur + 2, xyz);
            cur += 3;
            if fx == Fx::Spec3 {
                let e = env_uv(mem.mat(R_MAT), mem.f(H_VEC), nw, h.rate);
                let st2 = [e[0] * qq, e[1] * qq, one * qq, zero * qq];
                mem.set_q(cur2, st2.map(Ps2F32::to_bits));
                mem.set_q(cur2 + 1, mem.q(CONST_RGBA));
                mem.set_q(cur2 + 2, xyz);
                cur2 += 3;
            }
        }
        let end = if fx == Fx::Spec3 {
            let [r1, r2] = &mut self.replay;
            for (k, (a, b)) in r1.iter_mut().zip(r2.iter_mut()).enumerate() {
                *a = mem.q(cur - 6 + k as u32);
                *b = mem.q(cur2 - 6 + k as u32);
            }
            cur2
        } else {
            cur
        };
        kick_mem(mem, out, end - out, kicks);
    }
}
