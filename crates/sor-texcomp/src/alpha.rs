//! Exact alpha for pack colours.
//!
//! Game alpha is in the GS range (0x80 = opaque) and the game's alpha
//! tests compare it with references such as 0x80, so a texel that should
//! read 0x80 must not come back as 0x7e. The ISPC BC7 encoder minimises
//! overall error and can move flat alpha by 1-2. Blocks where a texel at
//! the block's lowest or highest alpha comes back different are written
//! again as BC7 mode 5 (8-bit alpha endpoints = that lowest and highest
//! value, so both come back exactly; colour from 7-bit endpoints along the
//! colours' main axis).

/// Writes `n` bits of `v` at bit `at` (LSB first).
fn put(out: &mut u128, at: &mut u32, n: u32, v: u32) {
    *out |= u128::from(v & ((1u32 << n) - 1)) << *at;
    *at += n;
}

const W2: [u32; 4] = [0, 21, 43, 64];

fn lerp(e0: u32, e1: u32, w: u32) -> u32 {
    ((64 - w) * e0 + w * e1 + 32) >> 6
}

fn expand7(v: u32) -> u32 {
    (v << 1) | (v >> 6)
}

/// A BC7 mode 5 block for 16 RGBA texels (row-major 4x4).
pub fn mode5(px: &[[u8; 4]; 16]) -> [u8; 16] {
    // Colour endpoints: extremes along the main axis.
    let mean: [f32; 3] =
        std::array::from_fn(|c| px.iter().map(|p| p[c] as f32).sum::<f32>() / 16.0);
    let mut cov = [[0f32; 3]; 3];
    for p in px {
        let d: [f32; 3] = std::array::from_fn(|c| p[c] as f32 - mean[c]);
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let mut axis = [1.0f32, 1.0, 1.0];
    for _ in 0..8 {
        let n: [f32; 3] = std::array::from_fn(|i| (0..3).map(|j| cov[i][j] * axis[j]).sum());
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len < 1e-6 {
            break;
        }
        axis = n.map(|v| v / len);
    }
    let proj = |p: &[u8; 4]| {
        (0..3)
            .map(|c| (p[c] as f32 - mean[c]) * axis[c])
            .sum::<f32>()
    };
    let (lo, hi) = px.iter().fold((f32::MAX, f32::MIN), |(a, b), p| {
        (a.min(proj(p)), b.max(proj(p)))
    });
    let q7 = |t: f32| -> [u32; 3] {
        std::array::from_fn(|c| {
            ((mean[c] + axis[c] * t).clamp(0.0, 255.0) / 255.0 * 127.0).round() as u32
        })
    };
    let (mut c0, mut c1) = (q7(lo), q7(hi));
    let (mut a0, mut a1) = px.iter().fold((255u32, 0u32), |(a, b), p| {
        (a.min(p[3] as u32), b.max(p[3] as u32))
    });
    let pick = |c0: &[u32; 3], c1: &[u32; 3], a0: u32, a1: u32| -> ([u32; 16], [u32; 16]) {
        let pal: [[u32; 3]; 4] = std::array::from_fn(|k| {
            std::array::from_fn(|c| lerp(expand7(c0[c]), expand7(c1[c]), W2[k]))
        });
        let apal: [u32; 4] = std::array::from_fn(|k| lerp(a0, a1, W2[k]));
        let ci = std::array::from_fn(|i| {
            (0..4)
                .min_by_key(|&k| {
                    (0..3)
                        .map(|c| (pal[k][c] as i32 - px[i][c] as i32).pow(2))
                        .sum::<i32>()
                })
                .unwrap() as u32
        });
        let ai = std::array::from_fn(|i| {
            (0..4)
                .min_by_key(|&k| (apal[k] as i32 - px[i][3] as i32).abs())
                .unwrap() as u32
        });
        (ci, ai)
    };
    let (mut ci, mut ai) = pick(&c0, &c1, a0, a1);
    // Texel 0's indices are stored with their top bit implied 0.
    if ci[0] >= 2 {
        std::mem::swap(&mut c0, &mut c1);
        ci = ci.map(|i| 3 - i);
    }
    if ai[0] >= 2 {
        std::mem::swap(&mut a0, &mut a1);
        ai = ai.map(|i| 3 - i);
    }
    let mut b = 0u128;
    let mut at = 0;
    put(&mut b, &mut at, 6, 0b10_0000); // mode 5
    put(&mut b, &mut at, 2, 0); // no rotation
    for c in 0..3 {
        put(&mut b, &mut at, 7, c0[c]);
        put(&mut b, &mut at, 7, c1[c]);
    }
    put(&mut b, &mut at, 8, a0);
    put(&mut b, &mut at, 8, a1);
    for (i, &v) in ci.iter().enumerate() {
        put(&mut b, &mut at, if i == 0 { 1 } else { 2 }, v);
    }
    for (i, &v) in ai.iter().enumerate() {
        put(&mut b, &mut at, if i == 0 { 1 } else { 2 }, v);
    }
    debug_assert_eq!(at, 128);
    b.to_le_bytes()
}

const W4: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// A BC7 mode 6 block for 16 texels that share one even alpha `a`
/// (p-bits 0, so alpha comes back exactly; colour gets 16 levels along its
/// main axis, refined once by least squares).
pub fn mode6_flat(px: &[[u8; 4]; 16], a: u8) -> [u8; 16] {
    debug_assert!(a % 2 == 0 && px.iter().all(|p| p[3] == a));
    let mean: [f32; 3] =
        std::array::from_fn(|c| px.iter().map(|p| p[c] as f32).sum::<f32>() / 16.0);
    let mut cov = [[0f32; 3]; 3];
    for p in px {
        let d: [f32; 3] = std::array::from_fn(|c| p[c] as f32 - mean[c]);
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let mut axis = [0.577f32, 0.577, 0.577];
    for _ in 0..8 {
        let n: [f32; 3] = std::array::from_fn(|i| (0..3).map(|j| cov[i][j] * axis[j]).sum());
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len < 1e-6 {
            break;
        }
        axis = n.map(|v| v / len);
    }
    let proj = |p: &[u8; 4]| {
        (0..3)
            .map(|c| (p[c] as f32 - mean[c]) * axis[c])
            .sum::<f32>()
    };
    let (lo, hi) = px.iter().fold((f32::MAX, f32::MIN), |(x, y), p| {
        (x.min(proj(p)), y.max(proj(p)))
    });
    let mut e0: [f32; 3] = std::array::from_fn(|c| mean[c] + axis[c] * lo);
    let mut e1: [f32; 3] = std::array::from_fn(|c| mean[c] + axis[c] * hi);
    // 7-bit endpoints with p-bit 0: value = v << 1.
    let q = |e: &[f32; 3]| -> [u32; 3] {
        std::array::from_fn(|c| (e[c].clamp(0.0, 254.0) / 2.0).round() as u32)
    };
    let indices = |c0: &[u32; 3], c1: &[u32; 3]| -> [u32; 16] {
        let pal: [[u32; 3]; 16] =
            std::array::from_fn(|k| std::array::from_fn(|c| lerp(c0[c] << 1, c1[c] << 1, W4[k])));
        std::array::from_fn(|i| {
            (0..16)
                .min_by_key(|&k| {
                    (0..3)
                        .map(|c| (pal[k][c] as i32 - px[i][c] as i32).pow(2))
                        .sum::<i32>()
                })
                .unwrap() as u32
        })
    };
    let err = |c0: &[u32; 3], c1: &[u32; 3], ix: &[u32; 16]| -> i64 {
        (0..16)
            .map(|i| {
                (0..3)
                    .map(|c| {
                        (lerp(c0[c] << 1, c1[c] << 1, W4[ix[i] as usize]) as i64 - px[i][c] as i64)
                            .pow(2)
                    })
                    .sum::<i64>()
            })
            .sum()
    };
    let (mut c0, mut c1) = (q(&e0), q(&e1));
    let mut ix = indices(&c0, &c1);
    // One least-squares refit of the endpoints for those indices.
    let (mut aa, mut ab, mut bb) = (0f32, 0f32, 0f32);
    let (mut ax, mut bx) = ([0f32; 3], [0f32; 3]);
    for i in 0..16 {
        let t = W4[ix[i] as usize] as f32 / 64.0;
        let (wa, wb) = (1.0 - t, t);
        aa += wa * wa;
        ab += wa * wb;
        bb += wb * wb;
        for c in 0..3 {
            ax[c] += wa * px[i][c] as f32;
            bx[c] += wb * px[i][c] as f32;
        }
    }
    let det = aa * bb - ab * ab;
    if det.abs() > 1e-3 {
        e0 = std::array::from_fn(|c| (ax[c] * bb - bx[c] * ab) / det);
        e1 = std::array::from_fn(|c| (bx[c] * aa - ax[c] * ab) / det);
        let (n0, n1) = (q(&e0), q(&e1));
        let nix = indices(&n0, &n1);
        if err(&n0, &n1, &nix) < err(&c0, &c1, &ix) {
            (c0, c1, ix) = (n0, n1, nix);
        }
    }
    let a7 = u32::from(a) >> 1;
    if ix[0] >= 8 {
        std::mem::swap(&mut c0, &mut c1);
        ix = ix.map(|i| 15 - i);
    }
    let mut b = 0u128;
    let mut at = 0;
    put(&mut b, &mut at, 7, 0b100_0000); // mode 6
    for c in 0..3 {
        put(&mut b, &mut at, 7, c0[c]);
        put(&mut b, &mut at, 7, c1[c]);
    }
    put(&mut b, &mut at, 7, a7);
    put(&mut b, &mut at, 7, a7);
    put(&mut b, &mut at, 2, 0); // p-bits
    for (i, &v) in ix.iter().enumerate() {
        put(&mut b, &mut at, if i == 0 { 3 } else { 4 }, v);
    }
    debug_assert_eq!(at, 128);
    b.to_le_bytes()
}

/// GS alpha for "opaque".
const OPAQUE: u8 = 0x80;

/// Rewrites blocks of a BC7 level where an opaque texel (0x80) or a clear
/// one (0) came back different: below 0x80 flips alpha tests, above it
/// blends past opaque.
/// Returns how many blocks were rewritten.
pub fn repair(w: u32, h: u32, rgba: &[u8], blocks: &mut [u8]) -> usize {
    let bw = w.div_ceil(4) as usize;
    let mut fixed = 0;
    for (i, b) in blocks.chunks_exact_mut(crate::BLOCK).enumerate() {
        let (bx, by) = (i % bw, i / bw);
        let px: [[u8; 4]; 16] = std::array::from_fn(|j| {
            let x = (bx * 4 + j % 4).min(w as usize - 1);
            let y = (by * 4 + j / 4).min(h as usize - 1);
            let o = (y * w as usize + x) * 4;
            [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]
        });
        let mut dec = [0u8; 64];
        bcdec_rs::bc7(b, &mut dec, 16);
        let bad = px.iter().enumerate().any(|(j, p)| {
            let d = dec[j * 4 + 3];
            (p[3] == OPAQUE || p[3] == 0) && d != p[3]
        });
        if bad {
            let a = px[0][3];
            let flat = a % 2 == 0 && px.iter().all(|p| p[3] == a);
            b.copy_from_slice(&if flat { mode6_flat(&px, a) } else { mode5(&px) });
            fixed += 1;
        }
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode5_keeps_alpha_extremes_and_colour_close() {
        let mut px = [[0u8; 4]; 16];
        // 16 evenly spread colours on a line: 4 levels, so within half a step.
        for (i, p) in px.iter_mut().enumerate() {
            *p = [
                (i * 13) as u8,
                (200 - i * 7) as u8,
                90,
                if i % 3 == 0 { 0 } else { 0x80 },
            ];
        }
        let b = mode5(&px);
        let mut dec = [0u8; 64];
        bcdec_rs::bc7(&b, &mut dec, 16);
        for (i, p) in px.iter().enumerate() {
            assert_eq!(dec[i * 4 + 3], p[3], "alpha of texel {i}");
            for c in 0..3 {
                assert!(
                    (dec[i * 4 + c] as i32 - p[c] as i32).abs() <= 33,
                    "texel {i} channel {c}: {} vs {}",
                    dec[i * 4 + c],
                    p[c]
                );
            }
        }
        // Flat colour, flat alpha: exact.
        let flat = [[10u8, 20, 30, 0x80]; 16];
        bcdec_rs::bc7(&mode5(&flat), &mut dec, 16);
        assert!(dec
            .chunks(4)
            .all(|c| c[3] == 0x80 && (c[0] as i32 - 10).abs() <= 1));
    }

    #[test]
    fn mode6_keeps_flat_alpha_and_colour_closer() {
        let mut px = [[0u8; 4]; 16];
        for (i, p) in px.iter_mut().enumerate() {
            *p = [
                (40 + i * 9) as u8,
                (200 - i * 5) as u8,
                (60 + (i % 4) * 3) as u8,
                0x80,
            ];
        }
        let mut dec = [0u8; 64];
        bcdec_rs::bc7(&mode6_flat(&px, 0x80), &mut dec, 16);
        for (i, p) in px.iter().enumerate() {
            assert_eq!(dec[i * 4 + 3], 0x80);
            for c in 0..3 {
                assert!(
                    (dec[i * 4 + c] as i32 - p[c] as i32).abs() <= 8,
                    "texel {i} channel {c}: {} vs {}",
                    dec[i * 4 + c],
                    p[c]
                );
            }
        }
    }
}
