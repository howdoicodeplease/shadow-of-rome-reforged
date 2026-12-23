//! Colours an upscale lost under see-through texels.
//!
//! Some of the game's textures keep a second picture in their alpha (how
//! much sand lies on the ground, where a wall is wet) and are drawn solid.
//! The enhanced set's upscaler takes alpha for transparency and leaves
//! those texels black, so the ground had black patches with ragged edges.
//! The original still has the colours: they are put back here, with the
//! fine detail (and the material maps) of a part of the same upscale that
//! is not see-through.
//!
//! Textures whose upscale kept its colours, and cut-outs whose original is
//! black there too, are left as they are.

use sor_gs::tex::MaterialMap;

/// Below this original alpha (GS range, 0x80 = solid) a texel counts as
/// see-through when the upscale is much darker there.
const SOLID: f32 = 120.0;
/// Below this one it always does.
const CLEAR: f32 = 2.0;

fn luma(c: u32) -> f32 {
    ((c & 0xff) + (c >> 8 & 0xff) + (c >> 16 & 0xff)) as f32 / 3.0
}

/// `orig` at the upscale's texel (`x`, `y`), bilinear and centre-aligned.
fn sample(orig: &[u32], ow: usize, oh: usize, w: usize, h: usize, x: usize, y: usize) -> [f32; 4] {
    let axis = |p: usize, n: usize, o: usize| {
        let f = ((p as f32 + 0.5) * o as f32 / n as f32 - 0.5).clamp(0.0, (o - 1) as f32);
        let i = f as usize;
        (i, (i + 1).min(o - 1), f - i as f32)
    };
    let (x0, x1, tx) = axis(x, w, ow);
    let (y0, y1, ty) = axis(y, h, oh);
    std::array::from_fn(|i| {
        let c = |x: usize, y: usize| (orig[y * ow + x] >> (8 * i) & 0xff) as f32;
        let top = c(x0, y0) * (1.0 - tx) + c(x1, y0) * tx;
        let low = c(x0, y1) * (1.0 - tx) + c(x1, y1) * tx;
        top * (1.0 - ty) + low * ty
    })
}

/// Whether the upscale `rep` is black where the original is see-through
/// and coloured. Looks at the original's texels only (cheap).
fn lost(rep: &[u32], w: usize, h: usize, orig: &[u32], ow: usize, oh: usize) -> bool {
    let (mut n, mut had, mut has) = (0usize, 0.0f32, 0.0f32);
    for (i, &o) in orig.iter().enumerate().take(ow * oh) {
        if ((o >> 24) as f32) < CLEAR {
            let (x, y) = (i % ow * w / ow + w / ow / 2, i / ow * h / oh + h / oh / 2);
            n += 1;
            had += luma(o);
            has += luma(rep[y.min(h - 1) * w + x.min(w - 1)]);
        }
    }
    n * 100 > ow * oh && had > 8.0 * n as f32 && has < 0.35 * had
}

/// Puts the original's colours back where `rep` lost them. True: it had.
pub fn restore(rep: &mut [u32], w: usize, h: usize, orig: &[u32], ow: usize, oh: usize, maps: &mut [MaterialMap]) -> bool {
    if ow == 0 || oh == 0 || w < ow || h < oh || orig.len() < ow * oh || rep.len() < w * h || !lost(rep, w, h, orig, ow, oh) {
        return false;
    }
    let base: Vec<[f32; 4]> = (0..w * h).map(|i| sample(orig, ow, oh, w, h, i % w, i / w)).collect();
    let dark: Vec<bool> = (0..w * h)
        .map(|i| {
            let b = base[i];
            b[3] < CLEAR || (b[3] < SOLID && luma(rep[i]) < 0.6 * (b[0] + b[1] + b[2]) / 3.0)
        })
        .collect();
    // The upscale fades to black over a texel or two: those go as well.
    let near = |x: usize, y: usize| {
        (y.saturating_sub(2)..(y + 3).min(h)).any(|v| (x.saturating_sub(2)..(x + 3).min(w)).any(|u| dark[v * w + u]))
    };
    let gone: Vec<bool> = (0..w * h).map(|i| dark[i] || (base[i][3] < SOLID && near(i % w, i / w))).collect();
    // Where to take the detail from: the same upscale moved by quarters of
    // its size, the move that finds most of what is missing first.
    let moved = |i: usize, m: (usize, usize)| (i / w + m.1) % h * w + (i % w + m.0) % w;
    let step = (w * h / 4096).max(1);
    let mut moves: Vec<(usize, (usize, usize))> = (1..16)
        .map(|k| (k % 4 * w / 4, k / 4 * h / 4))
        .map(|m| ((0..w * h).step_by(step).filter(|&i| gone[i] && !gone[moved(i, m)]).count(), m))
        .collect();
    moves.sort_by_key(|m| std::cmp::Reverse(m.0));
    let from = |i: usize| moves.iter().map(|m| moved(i, m.1)).find(|&j| !gone[j]);
    let old = rep.to_vec();
    for i in (0..w * h).filter(|&i| gone[i]) {
        let source = from(i);
        let mut c = rep[i] & 0xff00_0000;
        for k in 0..3 {
            let detail = source.map_or(0.0, |j| (old[j] >> (8 * k) & 0xff) as f32 - base[j][k]);
            c |= ((base[i][k] + detail + 0.5).clamp(0.0, 255.0) as u32) << (8 * k);
        }
        rep[i] = c;
    }
    for m in maps {
        let (mw, mh) = (m.width as usize, m.height as usize);
        if mw == 0 || mh == 0 || m.texels.len() < mw * mh {
            continue;
        }
        let old = m.texels.clone();
        for i in 0..mw * mh {
            let at = i / mw * h / mh * w + i % mw * w / mw;
            if gone[at] {
                if let Some(j) = from(at) {
                    m.texels[i] = old[j / w * mh / h * mw + j % w * mw / w];
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16 x 16, lower half see-through; 4x upscale.
    fn pair(under: u32, up_under: u32) -> (Vec<u32>, Vec<u32>) {
        let orig = (0..256).map(|i| if i < 128 { 0x8040_4040 } else { under }).collect();
        let up = (0..64 * 64).map(|i| if i < 64 * 32 { 0x8040_4040 } else { up_under }).collect();
        (orig, up)
    }

    #[test]
    fn black_under_alpha_gets_its_colour_back() {
        let (orig, mut up) = pair(0x0030_5070, 0);
        let mut maps = [MaterialMap { kind: "height", width: 64, height: 64, texels: (0..64 * 64).map(|i| if i < 64 * 32 { 0x80 } else { 0 }).collect() }];
        assert!(restore(&mut up, 64, 64, &orig, 16, 16, &mut maps));
        assert_eq!(up[60 * 64 + 5], 0x0030_5070, "colour back, alpha kept");
        assert_eq!(up[3 * 64 + 5], 0x8040_4040, "solid part untouched");
        assert_eq!(maps[0].texels[60 * 64 + 5], 0x80, "maps from the solid part");
    }

    #[test]
    fn kept_colours_and_black_cut_outs_stay() {
        for (under, up_under) in [(0x0030_5070, 0x0031_5171), (0, 0)] {
            let (orig, mut up) = pair(under, up_under);
            let before = up.clone();
            assert!(!restore(&mut up, 64, 64, &orig, 16, 16, &mut []));
            assert_eq!(up, before);
        }
    }
}
