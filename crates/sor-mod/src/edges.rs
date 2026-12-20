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
//!   textures that met cleanly no longer match. Fix: the outer half
//!   original texel of an upscaled colour blends to the original's own
//!   (bilinear) colour, so neighbours meet as in the game.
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

/// Blends the outer half original texel of an upscaled colour (`rep`,
/// `rw` x `rh`, a whole multiple of `orig`'s `ow` x `oh`) to the original
/// upscaled bilinearly (centre-aligned, edges clamped): weight 1 on the
/// outermost texel, falling off inside. Colour only: alpha is kept.
/// Nothing happens unless the sizes are a whole multiple of 2 or more.
pub fn anchor_colour_edges(rep: &mut [u32], rw: usize, rh: usize, orig: &[u32], ow: usize, oh: usize) {
    if ow == 0 || oh == 0 || rw % ow != 0 || rh % oh != 0 || orig.len() < ow * oh || rep.len() < rw * rh {
        return;
    }
    let (sx, sy) = (rw / ow, rh / oh);
    if sx < 2 || sy < 2 {
        return;
    }
    let (bx, by) = ((sx / 2).max(1), (sy / 2).max(1));
    let ch = |c: u32, i: u32| ((c >> (8 * i)) & 0xff) as f32;
    let bilinear = |x: usize, y: usize| -> [f32; 3] {
        let fx = ((x as f32 + 0.5) / sx as f32 - 0.5).clamp(0.0, (ow - 1) as f32);
        let fy = ((y as f32 + 0.5) / sy as f32 - 0.5).clamp(0.0, (oh - 1) as f32);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(ow - 1), (y0 + 1).min(oh - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |xx: usize, yy: usize| orig[yy * ow + xx];
        let mut out = [0.0; 3];
        for (i, o) in out.iter_mut().enumerate() {
            let i = i as u32;
            let top = ch(at(x0, y0), i) * (1.0 - tx) + ch(at(x1, y0), i) * tx;
            let bot = ch(at(x0, y1), i) * (1.0 - tx) + ch(at(x1, y1), i) * tx;
            *o = top * (1.0 - ty) + bot * ty;
        }
        out
    };
    let weight = |d: usize, band: usize| if d < band { 1.0 - d as f32 / band as f32 } else { 0.0 };
    for y in 0..rh {
        let ky = weight(y.min(rh - 1 - y), by);
        for x in 0..rw {
            let k = ky.max(weight(x.min(rw - 1 - x), bx));
            if k <= 0.0 {
                continue;
            }
            let c = rep[y * rw + x];
            let o = bilinear(x, y);
            let mut n = c & 0xff00_0000;
            for (i, ov) in o.iter().enumerate() {
                let v = ch(c, i as u32) * (1.0 - k) + ov * k;
                n |= ((v.round().clamp(0.0, 255.0) as u32) & 0xff) << (8 * i);
            }
            rep[y * rw + x] = n;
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

    #[test]
    fn sizes_that_are_not_a_multiple_are_left_alone() {
        let orig = vec![0x8000_0000u32; 9];
        let mut rep = vec![0x80ff_ffffu32; 100];
        anchor_colour_edges(&mut rep, 10, 10, &orig, 3, 3);
        assert!(rep.iter().all(|&c| c == 0x80ff_ffff));
    }
}
