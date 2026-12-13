//! Stage[22], 0x40c4c0: the shadow-map receiver pass (docs/vu1/special.md
//! §4). Stage geometry is drawn again as a strip with a constant colour and
//! the shadow map projected through the light's texture matrix `L`.
//! Triangles that cross the view volume or the light's near plane go
//! through a clipper of its own (passes −z, +x, −x, +y, −y, then light
//! depth > 1) and are sent at once as fans with a depth bias.
//!
//! Register details the clipper leaves in its output are kept: screen and
//! light records are carried raw while clip-space ones pass through `+0`,
//! and in the light pass the light record's w is whatever the last −y step
//! left in VF11.

use crate::mem::VuMem;
use crate::programs::{chain, clip_bits, ftoi, gif_qwords, kick_mem, lanes, Call, Native};
use crate::programs::{VuState, V4};
use sor_ps2::Ps2F32;

const PREFIX_TAG: u32 = 0x000;
const STRIP_TAG: u32 = 0x001;
const TEX_PACKET: u32 = 0x3ec;
const WC: u32 = 0x3f0;
const WS: u32 = 0x3f4;
const LIGHT: u32 = 0x3fc;
const FAN_OUT: u32 = 0x7d;
const W_FIRST: [usize; 4] = [3, 0, 1, 2];
const X_FIRST: [usize; 4] = [0, 1, 2, 3];
/// Light-behind flags of the last three vertices in the VI11 history.
const BEHIND3: u32 = 0xe0;
/// `FCOR` masks of the reject test: −z, +x, −x, +y, −y (never +z).
const REJECT: [u32; 5] = [0xfdf7df, 0xffefbe, 0xffdf7d, 0xffbefb, 0xff7df7];

/// A clipper vertex: clip space, screen (homogeneous), light.
#[derive(Clone, Copy)]
struct Rec {
    k: V4,
    s: V4,
    l: V4,
}

#[derive(Default)]
pub(crate) struct ShadowReceiver {
    /// The next batch is the first after `MSCAL` (no strip continuation).
    first: bool,
    wc: [V4; 4],
    ws: [V4; 4],
    light: [V4; 4],
    colour: [u32; 4],
    /// History: clip (VF09-11), screen (VF20-22), light (VF25, VF15, VF16).
    k: [V4; 3],
    s: [V4; 3],
    l: [V4; 3],
    /// VI11: light-behind bits, shifted once per vertex (never cleared).
    behind: u32,
    /// VI06 at the end of the previous batch: one past its last output.
    prev_end: u32,
}

fn push_clip(st: &mut VuState, bits: u32) {
    st.clip = ((st.clip << 6) | bits) & 0xff_ffff;
}

fn add0(v: V4) -> V4 {
    lanes(|l| v[l] + Ps2F32::ZERO)
}

fn sub(a: V4, b: V4) -> V4 {
    lanes(|l| a[l] - b[l])
}

/// `MULAq ACC, d, Q; MADDw out, a, VF00w`: `ACC + a*1`.
fn lerp(d: V4, q: Ps2F32, a: V4) -> V4 {
    lanes(|l| a[l].mul_add(Ps2F32::ONE, d[l] * q))
}

/// `t = -dA/(dB - dA)` from the pass's `d` vectors, as the passes form it:
/// `VF30 = ACC(dB) - dA*1`, `VF29 = dA * -1`, `DIV Q, VF29c, VF30c`.
fn crossing(da: V4, db: V4, c: usize) -> Ps2F32 {
    let den = da[c].mul_sub(Ps2F32::ONE, db[c]);
    let neg = da[c] * Ps2F32::from_f32_bits(-1.0);
    neg / den
}

/// One of the five view passes. `bit` is the plane's clip flag, `c` the
/// component, `plus` true for `d = K + K.w` and false for `d = K - K.w`.
/// Returns the closed output polygon, or `None` when it is empty, and the
/// light w the last step left in VF11.
fn view_pass(st: &mut VuState, src: &[Rec], bit: u32, c: usize, plus: bool) -> (Vec<Rec>, Ps2F32) {
    let d = |k: V4| {
        if plus {
            lanes(|l| k[l] + k[3])
        } else {
            lanes(|l| k[l] - k[3])
        }
    };
    let count = src.len() - 1;
    let mut out = Vec::with_capacity(count + 4);
    // VF11 is moved from the A light every step: the last A is src[count-1].
    let vf11w = src[count - 1].l[3];
    let mut a = src[0];
    for b in &src[1..] {
        let fa = clip_bits(a.k);
        push_clip(st, fa);
        push_clip(st, clip_bits(b.k));
        let a_out = fa & bit != 0;
        let b_out = clip_bits(b.k) & bit != 0;
        let a0 = add0(a.k);
        if !a_out {
            out.push(Rec {
                k: a0,
                s: a.s,
                l: a.l,
            });
        }
        let b0 = add0(b.k);
        if a_out != b_out {
            let q = crossing(d(a.k), d(b.k), c);
            out.push(Rec {
                k: lerp(sub(b0, a0), q, a0),
                s: lerp(sub(b.s, a.s), q, a.s),
                l: lerp(sub(b.l, a.l), q, a.l),
            });
        }
        a = Rec {
            k: b0,
            s: b.s,
            l: b.l,
        };
    }
    if !out.is_empty() {
        out.push(out[0]);
    }
    (out, vf11w)
}

/// The light pass: keeps `Lv.z > 1` (the side the +z flag marks).
fn light_pass(st: &mut VuState, src: &[Rec], stale_w: Ps2F32) -> Vec<Rec> {
    let one = Ps2F32::ONE;
    let with_w = |l: V4, w: Ps2F32| [l[0], l[1], l[2], w];
    let count = src.len() - 1;
    let mut out = Vec::with_capacity(count + 4);
    let (mut ak, mut as_, mut al) = (src[0].k, src[0].s, with_w(src[0].l, one));
    for b in &src[1..] {
        let fa = clip_bits(al);
        let fb = clip_bits(with_w(b.l, one));
        push_clip(st, fa);
        push_clip(st, fb);
        let (a_in, b_in) = (fa & 0x10 != 0, fb & 0x10 != 0);
        let a0 = add0(ak);
        let a_l = with_w(al, stale_w);
        if a_in {
            out.push(Rec {
                k: a0,
                s: as_,
                l: a_l,
            });
        }
        let bl = with_w(add0(b.l), one);
        if a_in != b_in {
            let da = lanes(|l| al[l] - one);
            let db = lanes(|l| b.l[l] - one);
            let q = crossing(da, db, 2);
            out.push(Rec {
                k: lerp(sub(b.k, a0), q, a0),
                s: lerp(sub(b.s, as_), q, as_),
                l: lerp(sub(bl, a_l), q, a_l),
            });
        }
        (ak, as_, al) = (b.k, b.s, bl);
    }
    if !out.is_empty() {
        out.push(out[0]);
    }
    out
}

impl ShadowReceiver {
    /// The clipper for the current triangle; kicks the fan if anything is
    /// left.
    fn clip(&self, mem: &mut VuMem, st: &mut VuState, kicks: &mut Vec<Vec<u8>>) {
        let rec = |i: usize| Rec {
            k: self.k[i],
            s: self.s[i],
            l: self.l[i],
        };
        let mut poly = vec![rec(0), rec(1), rec(2), rec(0)];
        const PASSES: [(u32, usize, bool); 5] = [
            (0x20, 2, true),
            (0x01, 0, false),
            (0x02, 0, true),
            (0x04, 1, false),
            (0x08, 1, true),
        ];
        let mut stale_w = Ps2F32::ZERO;
        for (bit, c, plus) in PASSES {
            let (next, w) = view_pass(st, &poly, bit, c, plus);
            if next.is_empty() {
                return;
            }
            poly = next;
            stale_w = w;
        }
        poly = light_pass(st, &poly, stale_w);
        if poly.is_empty() {
            return;
        }
        let count = poly.len() - 1;
        kick_mem(mem, PREFIX_TAG, gif_qwords(mem.q(PREFIX_TAG)), kicks);
        let mut tag = mem.q(PREFIX_TAG);
        tag[0] = (count as u32 + 0x8000) & 0xffff;
        mem.set_q(FAN_OUT, tag);
        let bias = Ps2F32::from_f32_bits(160000.0);
        for (i, r) in poly[..count].iter().enumerate() {
            let q = Ps2F32::ONE / r.s[3];
            let s = [r.s[0], r.s[1], r.s[2] + bias, r.s[3]];
            let o = FAN_OUT + 1 + 3 * i as u32;
            mem.set_q(o, lanes(|l| r.l[l] * q).map(Ps2F32::to_bits));
            mem.set_q(o + 1, self.colour);
            mem.set_q(o + 2, s.map(|x| ftoi(x * q, 4)));
        }
        kick_mem(mem, TEX_PACKET, gif_qwords(mem.q(TEX_PACKET)), kicks);
        kick_mem(mem, FAN_OUT, 1 + 3 * count as u32, kicks);
    }
}

impl Native for ShadowReceiver {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        let one = Ps2F32::ONE;
        if call.entry.is_some() {
            self.wc = mem.mat(WC);
            self.ws = mem.mat(WS);
            self.light = mem.mat(LIGHT);
            let c = |x: f32| ftoi(Ps2F32::from_f32_bits(x), 0);
            self.colour = [c(128.0), c(255.0), c(128.0), c(128.0)];
            self.first = true;
            return;
        }
        let top = call.top;
        let x = mem.lane(top, 0) & 0xffff;
        let n = x & 0x7fff;
        let out = top + 1 + 4 * n;
        let mut tag = mem.q(STRIP_TAG);
        let mut o = out + 1;
        if self.first {
            tag[0] = x;
            mem.set_q(out, tag);
        } else {
            tag[0] = (x + 2) & 0xffff;
            mem.set_q(out, tag);
            for k in 0..6 {
                mem.set_q(o + k, mem.q(self.prev_end - 6 + k));
            }
            o += 6;
        }
        self.first = false;
        for i in 0..n {
            let iq = top + 1 + 4 * i;
            let p = mem.f(iq);
            let v = [p[0], p[1], p[2], one];
            let flag = mem.lane(iq + 3, 3) & 2;
            self.k = [chain(&self.wc, v, X_FIRST), self.k[0], self.k[1]];
            self.s = [chain(&self.ws, v, W_FIRST), self.s[0], self.s[1]];
            self.l = [chain(&self.light, v, X_FIRST), self.l[0], self.l[1]];
            for k in self.k {
                push_clip(st, clip_bits(k));
            }
            let behind = if self.l[0][2].to_bits() >> 31 != 0 {
                0x20
            } else {
                0
            };
            self.behind = ((self.behind << 1) | behind) & 0xffff;
            let recent = self.behind & BEHIND3;
            let any_out = u32::from(st.clip & 0x3ffff != 0);
            let pending = recent + any_out;
            let q = one / self.s[0][3];
            let xyz = [0, 1, 2].map(|l| ftoi(self.s[0][l] * q, 4));
            let adc = 0u32.wrapping_sub(flag + pending) & 0xffff;
            mem.set_q(o, lanes(|l| self.l[0][l] * q).map(Ps2F32::to_bits));
            mem.set_q(o + 1, self.colour);
            mem.set_q(o + 2, [xyz[0], xyz[1], xyz[2], adc]);
            if pending != 0
                && flag == 0
                && recent != BEHIND3
                && !REJECT
                    .iter()
                    .any(|m| (st.clip | m) & 0xff_ffff == 0xff_ffff)
            {
                // The clipper's CLIPs stay in the flag register; the next
                // vertex refills the window it reads.
                self.clip(mem, st, kicks);
            }
            o += 3;
        }
        self.prev_end = o;
        kick_mem(mem, TEX_PACKET, gif_qwords(mem.q(TEX_PACKET)), kicks);
        kick_mem(mem, out, gif_qwords(mem.q(out)), kicks);
    }
}
