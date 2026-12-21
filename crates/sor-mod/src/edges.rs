//! Texture edge repair for pack textures (F1 > Display > World > "Texture
//! edges", display.ini `texture_edges`, [`crate::texpack::EDGE_FIX`]).
//!
//! Two things made texture seams show with the upscaled sets:
//! - The material maps (`sor-matgen`) are worked out as if every texture
//!   repeated: at a border the "next" texel is the far side's. Where the
//!   two sides differ (most level textures: their neighbour on the wall is
//!   another texture, or the art simply doesn't tile) the normal map gets a
//!   steep ridge along every edge, ~2x the tilt of the rest (median over
//!   the arena's 73 textures; up to 14x). Lit, that is a bright or dark
//!   line around each texture. Roughness and height have the same, wider.
//!   Fix: the outer band of those maps repeats the texel just inside it.
//! - The upscalers redraw a texture's outer texels from padding (wrap or
//!   clamp), so the upscale's border drifts from the colour the artist put
//!   there (outer row ~12/255 off on average vs ~5 inside), and two
//!   textures that met cleanly no longer match. Worse, the enhanced pack
//!   was upscaled with no wrap at all, so textures that repeat (the arena
//!   sand: wrap jump 1.8x its texel step) stop repeating cleanly (4.1x):
//!   a seam at every repeat, a grid on the floor. Fix, per axis: if the
//!   original repeats and the upscale doesn't, the jump across the wrap
//!   (smoothed along the edge) is shared out over a band of four original
//!   texels on each side, so the two sides meet again and the upscale
//!   keeps its own detail and tone; if the original doesn't repeat, the
//!   outer half texel fades to its own edge colour; an upscale that
//!   repeats cleanly is left alone.
//!
//! Both only touch a thin border, CPU side when a pack file is read, so
//! every renderer (Vulkan, DX12, the GS path) gets the same texels.

/// Border width, in texels, a map of `kind` repeats (0 = left as it is).
pub fn map_band(kind: &str, w: u32, h: u32) -> usize {
    let m = w.min(h) as usize;
    match kind {
        "normal" => (m / 256).max(2),
        "roughness" => (m / 128).max(2),
        "height" => (m / 96).max(3),
        _ => 0,
    }
}

/// Makes the outer `band` texels of each side a copy of the texel just
/// inside the band (rows, then columns). Textures too small for it are
/// left as they are.
pub fn extend_band(t: &mut [u32], w: usize, h: usize, band: usize) {
    if band == 0 || w <= 2 * band + 1 || h <= 2 * band + 1 || t.len() < w * h {
        return;
    }
    for y in 0..band {
        let (src_top, src_bot, dst_bot) = (band * w, (h - 1 - band) * w, (h - 1 - y) * w);
        t.copy_within(src_top..src_top + w, y * w);
        t.copy_within(src_bot..src_bot + w, dst_bot);
    }
    for row in t[..w * h].chunks_exact_mut(w) {
        let (l, r) = (row[band], row[w - 1 - band]);
        row[..band].fill(l);
        row[w - band..].fill(r);
    }
}

/// Repairs the borders of a replacement's material maps (see the module
/// docs). Maps of other kinds are left as they are.
pub fn fix_maps(maps: &mut [sor_gs::tex::MaterialMap]) {
    for m in maps {
        let band = map_band(m.kind, m.width, m.height);
        extend_band(&mut m.texels, m.width as usize, m.height as usize, band);
    }
}

/// An original texture repeats cleanly along an axis when the jump from
/// its last texel back to its first is no bigger than this many times its
/// average texel-to-texel step (the arena sand: 1.8 / 2.0).
pub const TILES: f32 = 2.5;
/// An upscale is taken to repeat cleanly as well up to this (remastered
/// sand 1.2 / 1.0; the enhanced pack, upscaled with no wrap: 4.1 / 4.4).
pub const UPSCALE_TILES: f32 = 2.0;

/// How a texture's wrap-around jump compares with its ordinary
/// texel-to-texel step, across x (`vertical` false: last column back to
/// the first) or y. RGB only. Infinity for a texture with no detail.
pub fn seam_ratio(t: &[u32], w: usize, h: usize, vertical: bool) -> f32 {
    if w < 2 || h < 2 || t.len() < w * h {
        return f32::INFINITY;
    }
    let d = |a: u32, b: u32| (0..3).map(|i| (((a >> (8 * i)) & 0xff) as i32 - ((b >> (8 * i)) & 0xff) as i32).unsigned_abs()).sum::<u32>() as f64;
    let (mut step, mut n) = (0.0f64, 0u64);
    let mut seam = 0.0f64;
    if vertical {
        for y in 0..h - 1 {
            for x in 0..w {
                step += d(t[y * w + x], t[(y + 1) * w + x]);
            }
        }
        n += ((h - 1) * w) as u64;
        for x in 0..w {
            seam += d(t[x], t[(h - 1) * w + x]);
        }
        seam /= w as f64;
    } else {
        for y in 0..h {
            for x in 0..w - 1 {
                step += d(t[y * w + x], t[y * w + x + 1]);
            }
            seam += d(t[y * w], t[y * w + w - 1]);
        }
        n += (h * (w - 1)) as u64;
        seam /= h as f64;
    }
    let step = step / n as f64;
    if step < 0.5 {
        return if seam < 0.5 { 0.0 } else { f32::INFINITY };
    }
    (seam / step) as f32
}

/// What [`anchor_colour_edges`] does along one axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EdgeMode {
    /// Left as the upscale drew it (original and upscale both repeat cleanly).
    Keep,
    /// The original repeats but the upscale doesn't (drawn with no wrap):
    /// the jump across the wrap is shared out over a band of `n` texels on
    /// each side ([`close_wrap_seam`]).
    Wrap(usize),
    /// The original doesn't repeat (its neighbour is another texture):
    /// a band of `n` texels fades to the original's own edge colour.
    Clamp(usize),
}

/// Picks the [`EdgeMode`] along one axis (`vertical`: y) for an upscale of
/// `scale` x.
pub fn edge_mode(orig: &[u32], ow: usize, oh: usize, rep: &[u32], rw: usize, rh: usize, scale: usize, vertical: bool) -> EdgeMode {
    if seam_ratio(orig, ow, oh, vertical) > TILES {
        EdgeMode::Clamp((scale / 2).max(1))
    } else if seam_ratio(rep, rw, rh, vertical) > UPSCALE_TILES {
        EdgeMode::Wrap(4 * scale)
    } else {
        EdgeMode::Keep
    }
}

/// Makes an upscaled colour (`rep`, `rw` x `rh`, a whole multiple of
/// `orig`'s `ow` x `oh`) meet its neighbours like the original did, per
/// axis ([`edge_mode`]): a band at the edge fades to the original upscaled
/// bilinearly (centre-aligned; wrapping or clamped), weight 1 on the
/// outermost texel. Colour only: alpha is kept. Nothing happens unless the
/// sizes are a whole multiple of 2 or more.
pub fn anchor_colour_edges(rep: &mut [u32], rw: usize, rh: usize, orig: &[u32], ow: usize, oh: usize) {
    if ow == 0 || oh == 0 || rw % ow != 0 || rh % oh != 0 || orig.len() < ow * oh || rep.len() < rw * rh {
        return;
    }
    let (sx, sy) = (rw / ow, rh / oh);
    if sx < 2 || sy < 2 {
        return;
    }
    let mx = edge_mode(orig, ow, oh, rep, rw, rh, sx, false);
    let my = edge_mode(orig, ow, oh, rep, rw, rh, sy, true);
    if mx == EdgeMode::Keep && my == EdgeMode::Keep {
        return;
    }
    for (m, vertical) in [(mx, false), (my, true)] {
        if let EdgeMode::Wrap(band) = m {
            close_wrap_seam(rep, rw, rh, vertical, band, sx.max(sy));
        }
    }
    let clamp_band = |m: EdgeMode| if let EdgeMode::Clamp(n) = m { n } else { 0 };
    let (bx, by) = (clamp_band(mx), clamp_band(my));
    if bx == 0 && by == 0 {
        return;
    }
    let ch = |c: u32, i: u32| ((c >> (8 * i)) & 0xff) as f32;
    // Source texels and weight along one axis at upscaled position p
    // (centre-aligned, clamped).
    let taps = |p: usize, s: usize, n: usize| -> (usize, usize, f32) {
        let f = ((p as f32 + 0.5) / s as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let i0 = f.floor() as usize;
        (i0, (i0 + 1).min(n - 1), f - i0 as f32)
    };
    for y in 0..rh {
        let ky = falloff(y.min(rh - 1 - y), by);
        let (y0, y1, ty) = taps(y, sy, oh);
        for x in 0..rw {
            let k = ky.max(falloff(x.min(rw - 1 - x), bx));
            if k <= 0.0 {
                continue;
            }
            let (x0, x1, tx) = taps(x, sx, ow);
            let at = |xx: usize, yy: usize| orig[yy * ow + xx];
            let c = rep[y * rw + x];
            let mut n = c & 0xff00_0000;
            for i in 0..3u32 {
                let top = ch(at(x0, y0), i) * (1.0 - tx) + ch(at(x1, y0), i) * tx;
                let bot = ch(at(x0, y1), i) * (1.0 - tx) + ch(at(x1, y1), i) * tx;
                let o = top * (1.0 - ty) + bot * ty;
                let v = ch(c, i) * (1.0 - k) + o * k;
                n |= ((v.round().clamp(0.0, 255.0) as u32) & 0xff) << (8 * i);
            }
            rep[y * rw + x] = n;
        }
    }
}

/// Weight `d` texels in from the edge of a band of `b`: 1 on the outermost
/// texel, smoothly down to 0 at the band's end.
fn falloff(d: usize, b: usize) -> f32 {
    if d >= b {
        return 0.0;
    }
    let t = 1.0 - d as f32 / b as f32;
    t * t * (3.0 - 2.0 * t)
}

/// Joins the two sides of a texture across its wrap (`vertical` false:
/// last column to first; true: last row to first): the jump between them,
/// per row (column) and smoothed along the edge over `smooth` texels, is
/// shared out: half taken off one side and half added to the other,
/// fading in over `band` texels. Colour only.
pub fn close_wrap_seam(t: &mut [u32], w: usize, h: usize, vertical: bool, band: usize, smooth: usize) {
    let (len, across) = if vertical { (w, h) } else { (h, w) };
    if len == 0 || across < 2 * band + 2 || t.len() < w * h {
        return;
    }
    let idx = |along: usize, i: usize| if vertical { i * w + along } else { along * w + i };
    let ch = |c: u32, k: u32| ((c >> (8 * k)) & 0xff) as f32;
    // Jump (first minus last) per channel along the edge.
    let jump: Vec<[f32; 3]> = (0..len)
        .map(|a| {
            let (f, l) = (t[idx(a, 0)], t[idx(a, across - 1)]);
            [0, 1, 2].map(|k| ch(f, k) - ch(l, k))
        })
        .collect();
    // Smoothed along the edge (it wraps too: the edge of a repeating texture).
    let r = smooth as isize;
    let jump: Vec<[f32; 3]> = (0..len as isize)
        .map(|a| {
            let mut s = [0.0f32; 3];
            for d in -r..=r {
                let j = jump[(a + d).rem_euclid(len as isize) as usize];
                for k in 0..3 {
                    s[k] += j[k];
                }
            }
            s.map(|v| v / (2 * r + 1) as f32)
        })
        .collect();
    for (a, j) in jump.iter().enumerate() {
        for d in 0..band {
            let f = falloff(d, band) * 0.5;
            for (i, sign) in [(d, -1.0f32), (across - 1 - d, 1.0)] {
                let c = t[idx(a, i)];
                let mut n = c & 0xff00_0000;
                for k in 0..3u32 {
                    let v = ch(c, k) + sign * f * j[k as usize];
                    n |= ((v.round().clamp(0.0, 255.0) as u32) & 0xff) << (8 * k);
                }
                t[idx(a, i)] = n;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_repeats_the_texel_inside() {
        let (w, h) = (8, 6);
        let mut t: Vec<u32> = (0..(w * h) as u32).collect();
        let before = t.clone();
        extend_band(&mut t, w, h, 2);
        // Inside untouched.
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                assert_eq!(t[y * w + x], before[y * w + x]);
            }
        }
        // Rows/columns 0..2 copy row/column 2 (corners the inner corner).
        assert_eq!(t[0], before[2 * w + 2]);
        assert_eq!(t[w - 1], before[2 * w + w - 3]);
        assert_eq!(t[(h - 1) * w], before[(h - 3) * w + 2]);
        assert_eq!(t[1 * w + 4], before[2 * w + 4]);
        assert_eq!(t[(h - 1) * w + 4], before[(h - 3) * w + 4]);
        assert_eq!(t[3 * w], before[3 * w + 2]);
        assert_eq!(t[3 * w + w - 1], before[3 * w + w - 3]);
    }

    #[test]
    fn tiny_textures_are_left_alone() {
        let mut t = vec![1u32, 2, 3, 4];
        extend_band(&mut t, 2, 2, 2);
        assert_eq!(t, [1, 2, 3, 4]);
    }

    #[test]
    fn normal_ridge_at_the_edge_is_gone() {
        // Flat normal (128,128,255) inside, a steep ridge on the outer 2.
        let (w, h) = (512u32, 512u32);
        let flat = 0xff_ff_80_80u32;
        let ridge = 0xff_c0_20_f0u32;
        let mut t = vec![flat; (w * h) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                if x < 2 || y < 2 || x >= 510 || y >= 510 {
                    t[y * 512 + x] = ridge;
                }
            }
        }
        let mut maps = vec![
            sor_gs::tex::MaterialMap { kind: "normal", width: w, height: h, texels: t.clone() },
            sor_gs::tex::MaterialMap { kind: "metal", width: w, height: h, texels: t.clone() },
        ];
        fix_maps(&mut maps);
        assert!(maps[0].texels.iter().all(|&c| c == flat));
        assert_eq!(maps[1].texels, t, "metal is not touched");
    }

    #[test]
    fn colour_border_meets_the_original() {
        // 4x4 original, 4x upscale that drifted by +40 everywhere.
        let (ow, oh) = (4usize, 4usize);
        let orig: Vec<u32> = (0..16u32).map(|i| 0x8000_0000 | (i * 10) | ((i * 10) << 8) | ((i * 10) << 16)).collect();
        let (rw, rh) = (16usize, 16usize);
        let mut rep: Vec<u32> = (0..rw * rh)
            .map(|i| {
                let (x, y) = (i % rw / 4, i / rw / 4);
                let v = (y * 4 + x) as u32 * 10 + 40;
                0x8000_0000 | v | (v << 8) | (v << 16)
            })
            .collect();
        anchor_colour_edges(&mut rep, rw, rh, &orig, ow, oh);
        // Outermost texel: the original (bilinear of a clamped corner = itself).
        assert_eq!(rep[0], orig[0]);
        assert_eq!(rep[rw * rh - 1] & 0xff, orig[15] & 0xff);
        // Alpha kept, inside untouched.
        assert!(rep.iter().all(|c| c >> 24 == 0x80));
        let mid = 6 * rw + 6;
        assert_eq!(rep[mid] & 0xff, (1 * 4 + 1) * 10 + 40);
        // Half way into the band: half the drift.
        let x1 = 8 * rw + 1; // row 8, column 1: weight 0.5
        let v = rep[x1] & 0xff;
        assert!(v < (2 * 4) as u32 * 10 + 40 && v > 0, "pulled toward the original: {v}");
    }

    /// A repeating original (smooth waves) with an upscale that has a hard
    /// jump at its wrap (drawn with no wrap) comes out repeating cleanly;
    /// an upscale that already repeats is left exactly as it is.
    #[test]
    fn repeating_textures_repeat_again() {
        let (ow, oh, s) = (32usize, 32usize, 4usize);
        let wave = |x: f32, y: f32| {
            let v = 128.0 + 50.0 * (x * std::f32::consts::TAU).sin() * (y * std::f32::consts::TAU).cos();
            let v = v.round() as u32;
            0x8000_0000 | v | (v << 8) | (v << 16)
        };
        let orig: Vec<u32> = (0..ow * oh).map(|i| wave((i % ow) as f32 / ow as f32, (i / ow) as f32 / oh as f32)).collect();
        let (rw, rh) = (ow * s, oh * s);
        let good: Vec<u32> = (0..rw * rh).map(|i| wave(((i % rw) as f32 + 0.5) / rw as f32, ((i / rw) as f32 + 0.5) / rh as f32)).collect();
        assert!(seam_ratio(&orig, ow, oh, false) <= TILES && seam_ratio(&orig, ow, oh, true) <= TILES);
        assert!(seam_ratio(&good, rw, rh, false) <= UPSCALE_TILES);
        let mut kept = good.clone();
        anchor_colour_edges(&mut kept, rw, rh, &orig, ow, oh);
        assert_eq!(kept, good, "a cleanly repeating upscale is not touched");
        // The bad one: brightened +40 on the right and bottom quarter, so its
        // wrap jumps.
        let mut bad = good.clone();
        for y in 0..rh {
            for x in 0..rw {
                if x >= rw * 3 / 4 || y >= rh * 3 / 4 {
                    let c = bad[y * rw + x];
                    let v = ((c & 0xff) + 40).min(255);
                    bad[y * rw + x] = 0x8000_0000 | v | (v << 8) | (v << 16);
                }
            }
        }
        assert!(seam_ratio(&bad, rw, rh, false) > UPSCALE_TILES);
        assert_eq!(edge_mode(&orig, ow, oh, &bad, rw, rh, s, false), EdgeMode::Wrap(16));
        anchor_colour_edges(&mut bad, rw, rh, &orig, ow, oh);
        assert!(seam_ratio(&bad, rw, rh, false) <= UPSCALE_TILES, "{}", seam_ratio(&bad, rw, rh, false));
        assert!(seam_ratio(&bad, rw, rh, true) <= UPSCALE_TILES, "{}", seam_ratio(&bad, rw, rh, true));
        // Away from the edges the upscale's own texels stay.
        assert_eq!(bad[(rh / 2) * rw + rw / 2], good[(rh / 2) * rw + rw / 2]);
    }

    #[test]
    fn sizes_that_are_not_a_multiple_are_left_alone() {
        let orig = vec![0x8000_0000u32; 9];
        let mut rep = vec![0x80ff_ffffu32; 100];
        anchor_colour_edges(&mut rep, 10, 10, &orig, 3, 3);
        assert!(rep.iter().all(|&c| c == 0x80ff_ffff));
    }
}
