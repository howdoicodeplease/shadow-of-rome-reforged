//! The mean of four texels, two channels at a time: a texture's next smaller
//! level, one row of it at a time.

const LANES: u32 = 0x00ff_00ff;

/// `(a + b + c + d + 2) / 4` in each channel.
fn mean(a: u32, b: u32, c: u32, d: u32) -> u32 {
    // A sum of four fits a channel's 16 bits.
    let even = (a & LANES) + (b & LANES) + (c & LANES) + (d & LANES) + 0x0002_0002;
    let odd = (a >> 8 & LANES) + (b >> 8 & LANES) + (c >> 8 & LANES) + (d >> 8 & LANES) + 0x0002_0002;
    (even >> 2 & LANES) | (odd >> 2 & LANES) << 8
}

/// A row of the smaller level (RGBA8) from the two rows above it.
pub fn row(top: &[u8], bottom: &[u8], out: &mut [u8]) {
    let px = |p: &[u8], i: usize| u32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]);
    for ((t, b), o) in top.chunks_exact(8).zip(bottom.chunks_exact(8)).zip(out.chunks_exact_mut(4)) {
        o.copy_from_slice(&mean(px(t, 0), px(t, 4), px(b, 0), px(b, 4)).to_le_bytes());
    }
}

/// One level down from `w * h` RGBA8 texels: a 2x2 box, edges repeated.
pub fn down(w: u32, h: u32, src: &[u8]) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let line = w as usize * 4;
    let mut out = vec![0u8; nw as usize * nh as usize * 4];
    for (y, o) in out.chunks_exact_mut(nw as usize * 4).enumerate() {
        let at = |y: usize| &src[y.min(h as usize - 1) * line..][..line];
        let (top, bottom) = (at(y * 2), at(y * 2 + 1));
        if w == 1 {
            row(&[top, top].concat(), &[bottom, bottom].concat(), o);
        } else {
            row(top, bottom, o);
        }
    }
    (nw, nh, out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn down_is_the_plain_mean() {
        for (w, h) in [(1u32, 1u32), (1, 7), (8, 1), (2, 2), (5, 3), (64, 32), (33, 17)] {
            let src: Vec<u8> = (0..w * h * 4).map(|i| (i.wrapping_mul(2654435761) >> 11) as u8).collect();
            let (nw, nh, got) = super::down(w, h, &src);
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                            .iter()
                            .map(|&(dx, dy)| src[(((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4 + c) as usize] as u32)
                            .sum();
                        assert_eq!(got[((y * nw + x) * 4 + c) as usize] as u32, (s + 2) / 4, "{w}x{h} at {x},{y}");
                    }
                }
            }
        }
    }
}
