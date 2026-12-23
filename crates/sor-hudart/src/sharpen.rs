//! Sharpens the game's small item pictures (weapons, shields, food, vases:
//! about 30 texels each) for high resolutions, whatever they show: no
//! picture is replaced, so the designs stay the game's.
//!
//! Enlarging alone gives soft, stepped outlines. A coherence-enhancing
//! shock filter (Weickert 2003) then pulls every soft edge together along
//! its own direction: outlines and the lines inside become clean curves.
//! Smooth areas keep part of their original shading and grain.

use crate::blur::{blur, pack};
use crate::resample;

/// Working pixels per sheet texel.
const WORK: u32 = 4;

/// How far the edges are pulled: blur of the edge finder, blur of its
/// directions (working pixels), steps; first a slight blur against the
/// steps of the small picture's texels.
struct Pull {
    calm: f32,
    edge: f32,
    flow: f32,
    steps: u32,
}

fn planes(src: &[u32]) -> [Vec<f32>; 4] {
    let ch = |i: u32| -> Vec<f32> {
        src.iter()
            .map(|v| {
                let a = ((v >> 24) as f32 / 128.0).min(1.0);
                if i == 3 { a } else { (v >> (8 * i) & 0xff) as f32 / 255.0 * a }
            })
            .collect()
    };
    [ch(0), ch(1), ch(2), ch(3)]
}

fn shock(u: &mut [Vec<f32>; 4], w: usize, p: &Pull) {
    let n = u[0].len();
    let h = n / w;
    for _ in 0..p.steps {
        // What the eye reads as an edge: brightness and the outline.
        let mut v: Vec<f32> = (0..n).map(|i| (u[0][i] + u[1][i] + u[2][i]) / 3.0 + 0.8 * u[3][i]).collect();
        blur(&mut v, w, p.edge);
        let grad = |a: &[f32], x: usize, y: usize| -> (f32, f32) {
            let i = y * w + x;
            ((a[i + 1] - a[i - 1]) * 0.5, (a[i + w] - a[i - w]) * 0.5)
        };
        let mut j = [vec![0f32; n], vec![0f32; n], vec![0f32; n]];
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let (gx, gy) = grad(&v, x, y);
                let i = y * w + x;
                j[0][i] = gx * gx;
                j[1][i] = gy * gy;
                j[2][i] = gx * gy;
            }
        }
        for a in &mut j {
            blur(a, w, p.flow);
        }
        // Which way each pixel moves: the curvature across the edge.
        let mut sign = vec![0f32; n];
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                if j[0][i] + j[1][i] < 1e-9 {
                    continue;
                }
                let (s, c) = (0.5 * (2.0 * j[2][i]).atan2(j[0][i] - j[1][i])).sin_cos();
                let xx = v[i + 1] + v[i - 1] - 2.0 * v[i];
                let yy = v[i + w] + v[i - w] - 2.0 * v[i];
                let xy = (v[i + w + 1] + v[i - w - 1] - v[i + w - 1] - v[i - w + 1]) * 0.25;
                sign[i] = ((c * c * xx + 2.0 * c * s * xy + s * s * yy) * 900.0).tanh();
            }
        }
        for a in u.iter_mut() {
            let old = a.clone();
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let i = y * w + x;
                    let k = sign[i];
                    if k == 0.0 {
                        continue;
                    }
                    let o = old[i];
                    let f = if k > 0.0 { -1.0 } else { 1.0 };
                    let gy = ((old[i - w] - o) * f).max((old[i + w] - o) * f).max(0.0);
                    let gx = ((old[i - 1] - o) * f).max((old[i + 1] - o) * f).max(0.0);
                    a[i] = o - 0.4 * k * (gx * gx + gy * gy).sqrt();
                }
            }
        }
    }
}

/// `texels` (`w` x `h`) sharpened, `scale` times larger. `base` is a
/// texture pack's larger copy of the same picture, used instead when it
/// has one.
pub fn sharpen(texels: &[u32], w: u32, h: u32, base: Option<(u32, u32, &[u32])>, scale: u32) -> Vec<u32> {
    let (ww, wh) = (w * WORK, h * WORK);
    let base = base.filter(|(bw, bh, t)| *bw > w && *bh > h && t.len() == (bw * bh) as usize);
    let (soft, pull) = match base {
        Some((bw, bh, t)) if (bw, bh) == (ww, wh) => (t.to_vec(), Pull { calm: 0.6, edge: 0.8, flow: 2.0, steps: 4 }),
        Some((bw, bh, t)) => (resample(t, bw, bh, ww, wh), Pull { calm: 0.6, edge: 0.8, flow: 2.0, steps: 4 }),
        None => (resample(texels, w, h, ww, wh), Pull { calm: 1.9, edge: 1.3, flow: 4.0, steps: 12 }),
    };
    let old = planes(&soft);
    let mut new = old.clone();
    for (c, a) in new.iter_mut().enumerate() {
        // The outline shows the steps most; the colours need their detail.
        blur(a, ww as usize, if c == 3 { pull.calm } else { pull.calm * 0.45 });
    }
    shock(&mut new, ww as usize, &pull);
    // The pulled edges are a pixel wide: soften them just enough to
    // enlarge without steps.
    for (c, a) in new.iter_mut().enumerate() {
        blur(a, ww as usize, if c == 3 { 0.8 } else { 0.55 });
    }
    // Inside a picture keep some of its own shading; its outline is the
    // sharp one alone.
    let mut inside = old[3].clone();
    blur(&mut inside, ww as usize, 1.5);
    let keep = if base.is_some() { 0.55 } else { 0.45 };
    for c in 0..3 {
        for (i, v) in new[c].iter_mut().enumerate() {
            let k = ((inside[i] - 0.9) / 0.1).clamp(0.0, 1.0) * keep;
            *v += (old[c][i] - *v) * k;
        }
    }
    let mid: Vec<u32> = (0..new[0].len()).map(|i| pack([new[0][i], new[1][i], new[2][i], new[3][i]])).collect();
    let mut out = resample(&mid, ww, wh, w * scale, h * scale);
    // Firm the outline up again.
    for v in &mut out {
        let a = (*v >> 24).min(128) as f32 / 128.0;
        let a = ((a - 0.5) * 2.4 + 0.5).clamp(0.0, 1.0);
        *v = if a <= 0.0 { 0 } else { *v & 0xff_ffff | ((a * 128.0).round() as u32) << 24 };
    }
    out
}
