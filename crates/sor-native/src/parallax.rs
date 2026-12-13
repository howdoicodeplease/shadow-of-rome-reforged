//! Parallax occlusion mapping (POM) for level geometry: the CPU side.
//!
//! `stage.wgsl` marches the view ray through a height field in tangent
//! space (a frame it builds per pixel from screen derivatives, so the level
//! meshes need no tangents) and samples the colour where the ray meets the
//! relief. The height rides in the alpha channel of a variant of the
//! colour texture, uploaded under [`variant_id`]: only opaque textures
//! (every texel's alpha at the GS's 0x80) get one, so that alpha carries no
//! information and the bind layouts of every backend (wgpu, Vulkan, D3D12)
//! stay as they are. The shader treats the variant's alpha as opaque.
//!
//! Heights come from a texture pack's `_height` map when the pack has one
//! (`sor_gs::tex::Replacement::maps`), otherwise they are derived from the
//! colour ([`derive_height`]), the same luminance heuristic as
//! `pbr::derive_maps` with box blurs that cost O(texels).
//!
//! The strength (depth of the relief as a fraction of the texture's size)
//! goes to the shader in `StageParams::jitter.w`; 0 = off.

/// Depth of the relief per setting level (0 off, 1 low, 2 medium, 3 high),
/// as a fraction of one texture repeat.
pub const STRENGTH: [f32; 4] = [0.0, 0.018, 0.032, 0.05];

/// Setting names, in level order (display.ini `parallax`).
pub const LEVELS: [&str; 4] = ["off", "low", "medium", "high"];

/// The relief depth for a setting level.
pub fn strength(level: u8) -> f32 {
    STRENGTH[(level as usize).min(STRENGTH.len() - 1)]
}

/// The id the height-in-alpha variant of texture `id` is held under.
pub fn variant_id(id: u64) -> u64 {
    (id ^ 0x504f_4d5f_6865_6967).rotate_left(7)
}

/// Whether every texel's alpha is exactly the GS's opaque 0x80, so the
/// alpha channel can carry the height and the shader can give it back
/// unchanged (blending and the target's alpha stay the same).
pub fn opaque(texels: &[u32]) -> bool {
    texels.iter().all(|&t| (t >> 24) == 0x80)
}

/// Wrapping box blur along rows then columns, `r` texels, O(texels).
fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let n = (2 * r + 1) as f32;
    let line = |get: &dyn Fn(usize) -> f32, len: usize, out: &mut dyn FnMut(usize, f32)| {
        let at = |i: isize| get(i.rem_euclid(len as isize) as usize);
        let mut s: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for i in 0..len {
            out(i, s / n);
            s += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
        }
    };
    let mut tmp = vec![0.0; src.len()];
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        line(&|x| row[x], w, &mut |x, v| tmp[y * w + x] = v);
    }
    let mut out = vec![0.0; src.len()];
    for x in 0..w {
        line(&|y| tmp[y * w + x], h, &mut |y, v| out[y * w + x] = v);
    }
    out
}

/// A height map (0 deepest .. 255 top) from a colour texture (RGBA8 as
/// `sor_gs::tex::Texture::texels`, red in the low byte): luminance read as
/// height at two scales around the broad shape, normalised, flat textures
/// kept flat. Deterministic.
pub fn derive_height(w: u32, h: u32, texels: &[u32]) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    assert_eq!(texels.len(), w * h, "texel count");
    let lum: Vec<f32> = texels
        .iter()
        .map(|&t| {
            let (r, g, b) = ((t & 0xff) as f32, ((t >> 8) & 0xff) as f32, ((t >> 16) & 0xff) as f32);
            (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0
        })
        .collect();
    let fine = box_blur(&lum, w, h, 1);
    let broad = box_blur(&lum, w, h, (w.min(h) / 16).max(2));
    let wide = box_blur(&lum, w, h, (w.min(h) / 6).max(3));
    let hm: Vec<f32> = (0..w * h).map(|i| (fine[i] - broad[i]) * 1.5 + (broad[i] - wide[i])).collect();
    let (lo, hi) = hm.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let span = (hi - lo).max(1e-6);
    // A flat texture stays flat (all at the top) instead of amplifying
    // noise; a busy one uses the whole range.
    let gain = (span / 0.08).min(1.0);
    hm.iter()
        .map(|&v| {
            let t = 1.0 - (1.0 - (v - lo) / span) * gain;
            (t.clamp(0.0, 1.0) * 255.0).round() as u8
        })
        .collect()
}

/// Softens a height map (wrapping box blur, about 1/256 of the texture's
/// size, at least one texel): single-texel peaks (grass blades, specks,
/// upscaler noise in an enhanced pack) otherwise march as thin spikes.
pub fn soften(w: u32, h: u32, height: &[u8]) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let f: Vec<f32> = height.iter().map(|&v| v as f32).collect();
    box_blur(&f, w, h, (w.min(h) / 256).max(1)).iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect()
}

/// A pack's height map (RGBA8, red = height) resampled to `w` x `h`
/// (nearest; packs ship maps at the colour's size).
pub fn pack_height(map_w: u32, map_h: u32, map: &[u32], w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let sy = (y as u64 * map_h as u64 / h.max(1) as u64) as u32;
        for x in 0..w {
            let sx = (x as u64 * map_w as u64 / w.max(1) as u64) as u32;
            out.push((map[(sy * map_w + sx) as usize] & 0xff) as u8);
        }
    }
    out
}

/// The variant texture: colour as given, height in alpha.
pub fn pack(texels: &[u32], height: &[u8]) -> Vec<u32> {
    texels.iter().zip(height).map(|(&t, &h)| (t & 0x00ff_ffff) | (h as u32) << 24).collect()
}

/// CPU reference of the shader's march (`stage.wgsl` `pom_march`), for
/// tests: `height(u, v)` 0..1 with 1 at the surface; `shift` the UV move
/// at full depth. Returns the UV where the ray meets the relief and its
/// depth 0..1.
pub fn march(height: &dyn Fn(f32, f32) -> f32, uv: [f32; 2], shift: [f32; 2], steps: u32) -> ([f32; 2], f32) {
    let layer = 1.0 / steps as f32;
    let (mut d, mut pd) = (0.0f32, 0.0f32);
    let mut s = 1.0 - height(uv[0], uv[1]);
    let mut ps = s;
    let mut i = 0;
    while i < steps && d < s {
        pd = d;
        ps = s;
        d += layer;
        s = 1.0 - height(uv[0] + shift[0] * d, uv[1] + shift[1] * d);
        i += 1;
    }
    let after = s - d;
    let before = ps - pd;
    let den = before - after;
    let t = if den.abs() > 1e-6 { (before / den).clamp(0.0, 1.0) } else { 1.0 };
    let hit = pd + (d - pd) * t;
    ([uv[0] + shift[0] * hit, uv[1] + shift[1] * hit], hit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_texture_stays_at_the_top() {
        let t = vec![0x8040_4040u32; 64 * 64];
        assert!(derive_height(64, 64, &t).iter().all(|&h| h == 255));
    }

    #[test]
    fn dark_grooves_are_low() {
        // Bright with a dark vertical groove every 16 texels.
        let (w, h) = (64u32, 64u32);
        let t: Vec<u32> = (0..w * h).map(|i| if (i % w) % 16 == 0 { 0x8020_2020 } else { 0x80c0_c0c0 }).collect();
        let hm = derive_height(w, h, &t);
        assert!(hm[0] < 80, "groove {}", hm[0]);
        assert!(hm[8] > 150, "top {}", hm[8]);
    }

    #[test]
    fn blur_keeps_the_mean_and_wraps() {
        let src: Vec<f32> = (0..32 * 8).map(|i| (i % 7) as f32).collect();
        let b = box_blur(&src, 32, 8, 3);
        let m0: f32 = src.iter().sum::<f32>() / src.len() as f32;
        let m1: f32 = b.iter().sum::<f32>() / b.len() as f32;
        assert!((m0 - m1).abs() < 1e-3);
    }

    #[test]
    fn variant_packs_height_into_alpha_only() {
        let p = pack(&[0x8011_2233, 0x8044_5566], &[7, 250]);
        assert_eq!(p, vec![0x0711_2233, 0xfa44_5566]);
        assert_ne!(variant_id(5), 5);
        assert!(opaque(&[0x8000_0000, 0x8012_3456]));
        assert!(!opaque(&[0x7f00_0000]));
        assert!(!opaque(&[0xff00_0000]));
    }

    #[test]
    fn march_finds_a_step() {
        // Surface at full height for u < 0.5, a pit (height 0.5) beyond.
        let hf = |u: f32, _v: f32| if u < 0.5 { 1.0 } else { 0.5 };
        // Looking into the pit from straight above: no shift, stays put.
        let (uv, d) = march(&hf, [0.6, 0.0], [0.0, 0.0], 16);
        assert_eq!(uv, [0.6, 0.0]);
        assert!((d - 0.5).abs() < 0.07, "depth {d}");
        // Flat top: the hit is at depth 0.
        let (uv, d) = march(&hf, [0.2, 0.0], [0.1, 0.0], 16);
        assert_eq!((uv, d), ([0.2, 0.0], 0.0));
    }

    #[test]
    fn soften_rounds_off_a_spike() {
        let mut hm = vec![0u8; 16 * 16];
        hm[8 * 16 + 8] = 255;
        let s = soften(16, 16, &hm);
        assert!(s[8 * 16 + 8] < 40, "peak {}", s[8 * 16 + 8]);
        assert!(s[8 * 16 + 9] > 0);
    }

    #[test]
    fn pack_height_resamples() {
        let map = [10u32, 20, 30, 40];
        assert_eq!(pack_height(2, 2, &map, 4, 2), vec![10, 10, 20, 20, 30, 30, 40, 40]);
    }
}
