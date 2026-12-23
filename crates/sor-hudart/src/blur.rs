//! Small helpers for pictures held as floats.

/// Gaussian blur of a picture `w` wide, `sigma` in pixels (edges repeat).
pub fn blur(a: &mut Vec<f32>, w: usize, sigma: f32) {
    if sigma < 0.05 || w == 0 || a.is_empty() {
        return;
    }
    let rad = (sigma * 3.0).ceil() as usize;
    let mut k: Vec<f32> = (0..=rad).map(|i| (-0.5 * (i as f32 / sigma).powi(2)).exp()).collect();
    let sum = k[0] + 2.0 * k[1..].iter().sum::<f32>();
    k.iter_mut().for_each(|v| *v /= sum);
    let h = a.len() / w;
    let mut line = vec![0f32; w + 2 * rad];
    for row in a.chunks_exact_mut(w) {
        if row.iter().all(|&v| v == row[0]) {
            continue;
        }
        line[..rad].fill(row[0]);
        line[rad..rad + w].copy_from_slice(row);
        line[rad + w..].fill(row[w - 1]);
        for (x, o) in row.iter_mut().enumerate() {
            let c = x + rad;
            *o = k[0] * line[c] + (1..=rad).map(|i| k[i] * (line[c - i] + line[c + i])).sum::<f32>();
        }
    }
    let src = a.clone();
    for (y, out) in a.chunks_exact_mut(w).enumerate() {
        let row = |y: usize| &src[y * w..(y + 1) * w];
        for (o, s) in out.iter_mut().zip(row(y)) {
            *o = s * k[0];
        }
        for (i, &k) in k.iter().enumerate().skip(1) {
            let (up, down) = (row(y.saturating_sub(i)), row((y + i).min(h - 1)));
            for ((o, u), d) in out.iter_mut().zip(up).zip(down) {
                *o += k * (u + d);
            }
        }
    }
}

/// Premultiplied colour in 0..1 as a sheet texel (straight RGBA8, alpha
/// 0x80 opaque).
pub fn pack(p: [f32; 4]) -> u32 {
    let a = p[3].clamp(0.0, 1.0);
    if a < 1.0 / 256.0 {
        return 0;
    }
    let c = |v: f32| (v / a * 255.0).round().clamp(0.0, 255.0) as u32;
    c(p[0]) | c(p[1]) << 8 | c(p[2]) << 16 | ((a * 128.0).round() as u32) << 24
}
