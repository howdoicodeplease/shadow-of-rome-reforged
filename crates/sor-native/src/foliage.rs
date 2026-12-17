//! Foliage wind and denser grass (F1 > Display > "Foliage wind and
//! grass"): the GPU-free part. Render side only; the game never sees it.
//!
//! The game's plants are level geometry (stage meshes) drawn with cut-out
//! textures: tree canopies and bushes as upright cards, grass as flat
//! patches painted on the ground. This module
//!
//! - classifies a texture (cut-out green plant, green ground cover, other),
//! - sways a plant group's vertices in the wind (more the higher up the
//!   group, the base stays put),
//! - grows grass tufts (two crossed upright blades cards each) over ground
//!   groups, coloured from the ground texture under them, which sway too.
//!
//! Everything works in the stage mesh's own space (levels are +Y up).

use crate::items::{StageMesh, StageVertex};

/// What a level texture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Leaves, bushes, vines: green with cut-out (sharp) alpha.
    Plant,
    /// Green ground cover (grass patches, meadows).
    Ground,
    Other,
}

/// Classifies texels (RGBA8, R in the low byte, alpha 0..=0x80).
pub fn classify(texels: &[u32]) -> Kind {
    if texels.is_empty() {
        return Kind::Other;
    }
    let (mut opaque, mut soft, mut clear) = (0usize, 0usize, 0usize);
    let mut sum = [0f64; 3];
    for &c in texels {
        let a = (c >> 24) & 0xff;
        if a >= 0x70 {
            opaque += 1;
            sum[0] += (c & 0xff) as f64;
            sum[1] += ((c >> 8) & 0xff) as f64;
            sum[2] += ((c >> 16) & 0xff) as f64;
        } else if a <= 0x10 {
            clear += 1;
        } else {
            soft += 1;
        }
    }
    let n = texels.len() as f64;
    if opaque == 0 {
        return Kind::Other;
    }
    let (r, g, b) = (sum[0] / opaque as f64, sum[1] / opaque as f64, sum[2] / opaque as f64);
    let green = g > r * 1.0 && g > b * 1.15 && g > 24.0;
    if !green {
        return Kind::Other;
    }
    let (o, s, c) = (opaque as f64 / n, soft as f64 / n, clear as f64 / n);
    // Cut-out: a good share see-through, few half-transparent texels.
    if c > 0.08 && o > 0.12 && s < 0.25 * (o + s) {
        return Kind::Plant;
    }
    if o + s > 0.3 {
        return Kind::Ground;
    }
    Kind::Other
}

/// The wind at a point and time: a horizontal offset direction scaled
/// 0..~1.3 (steady breeze plus gusts that roll across the level).
pub fn wind(t: f32, p: [f32; 3], strength: f32) -> [f32; 2] {
    let dir = [0.83f32, 0.55];
    let phase = (p[0] * dir[0] + p[2] * dir[1]) * 0.0015;
    let gust = ((t * 0.35 - phase * 0.5).sin() * 0.5 + 0.5).powi(2);
    let sway = (t * 1.7 - phase * 3.0).sin() * 0.6 + (t * 3.1 + p[0] * 0.004 + p[2] * 0.003).sin() * 0.25;
    let k = strength * (0.35 + 0.65 * gust) * (0.6 + 0.4 * sway);
    // A little flutter across the wind.
    let side = (t * 4.3 + p[2] * 0.01).sin() * 0.15 * strength;
    [dir[0] * k - dir[1] * side, dir[1] * k + dir[0] * side]
}

/// The vertex range of a group.
pub fn group_range(mesh: &StageMesh, group: usize) -> std::ops::Range<usize> {
    let s: u32 = mesh.groups.iter().take(group).sum();
    let n = mesh.groups.get(group).copied().unwrap_or(0);
    let e = (s + n).min(mesh.vertices.len() as u32);
    s as usize..e as usize
}

/// Whether a group lies flat (ground) rather than standing up.
pub fn is_flat(mesh: &StageMesh, group: usize) -> bool {
    let r = group_range(mesh, group);
    if r.is_empty() {
        return false;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &mesh.vertices[r] {
        for k in 0..3 {
            lo[k] = lo[k].min(v.pos[k]);
            hi[k] = hi[k].max(v.pos[k]);
        }
    }
    let flat = (hi[0] - lo[0]).max(hi[2] - lo[2]);
    hi[1] - lo[1] < 0.12 * flat
}

/// Per-vertex sway weight of a plant group: 0 at its lowest point, 1 at
/// its top (squared, so trunks and stems bend more near the top), and the
/// amplitude for its size.
pub fn plant_weights(mesh: &StageMesh, group: usize) -> (Vec<f32>, f32) {
    let r = group_range(mesh, group);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for v in &mesh.vertices[r.clone()] {
        lo = lo.min(v.pos[1]);
        hi = hi.max(v.pos[1]);
    }
    let h = (hi - lo).max(1e-3);
    let w = mesh.vertices[r].iter().map(|v| ((v.pos[1] - lo) / h).clamp(0.0, 1.0).powi(2)).collect();
    (w, (0.02 * h).clamp(3.0, 28.0))
}

/// A texture sampler for colouring tufts from the ground under them.
pub struct Texels<'a> {
    pub width: u32,
    pub height: u32,
    pub texels: &'a [u32],
}

impl Texels<'_> {
    fn at(&self, u: f32, v: f32) -> [u8; 4] {
        let x = ((u.rem_euclid(1.0)) * self.width as f32) as u32 % self.width.max(1);
        let y = ((v.rem_euclid(1.0)) * self.height as f32) as u32 % self.height.max(1);
        let c = self.texels.get((y * self.width + x) as usize).copied().unwrap_or(0);
        c.to_le_bytes()
    }
}

/// Tunables for [`tufts`].
#[derive(Debug, Clone, Copy)]
pub struct Tufts {
    /// Average distance between tufts.
    pub spacing: f32,
    pub height: f32,
    pub width: f32,
    /// At most this many tufts per group.
    pub max: usize,
    /// Emit each blade card twice (both windings), for back-face culling
    /// programs.
    pub two_sided: bool,
}

impl Default for Tufts {
    fn default() -> Self {
        Tufts { spacing: 22.0, height: 30.0, width: 26.0, max: 3000, two_sided: false }
    }
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn unit(x: u32) -> f32 {
    (hash(x) >> 8) as f32 / (1u32 << 24) as f32
}

/// Grass tufts over a ground group: vertices (strips of four, restart
/// flags set, so they can be appended as a group of their own) with UVs
/// into the blade texture ([`blade_texture`]) and colours from the ground
/// texture and prelit colour where each stands. Tufts stand on the
/// group's triangles that face up, never where the ground texture is
/// see-through or bare (dark or not green). The top two vertices of each
/// card are the ones to sway (`v % 4 < 2` is the top).
pub fn tufts(mesh: &StageMesh, group: usize, ground: &Texels<'_>, opts: Tufts, seed: u32) -> Vec<StageVertex> {
    let r = group_range(mesh, group);
    let vs = &mesh.vertices;
    let mut tris = Vec::new();
    for i in r.start + 2..r.end {
        if vs[i].rgbf[3] & 2 != 0 {
            continue;
        }
        let (a, b, c) = (vs[i - 2], vs[i - 1], vs[i]);
        let e1 = [b.pos[0] - a.pos[0], b.pos[1] - a.pos[1], b.pos[2] - a.pos[2]];
        let e2 = [c.pos[0] - a.pos[0], c.pos[1] - a.pos[1], c.pos[2] - a.pos[2]];
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        // Ground: mostly level (either winding).
        if len <= 1e-3 || n[1].abs() < 0.8 * len {
            continue;
        }
        tris.push((a, b, c, 0.5 * len));
    }
    let total: f32 = tris.iter().map(|t| t.3).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let want = ((total / (opts.spacing * opts.spacing)) as usize).min(opts.max);
    let mut out = Vec::new();
    let mut k = 0u32;
    for (ti, &(a, b, c, area)) in tris.iter().enumerate() {
        // This triangle's share, with the fraction carried at random.
        let share = area / total * want as f32;
        let mut n = share.floor() as u32;
        if unit(seed ^ (ti as u32).wrapping_mul(0x9e37_79b9)) < share.fract() {
            n += 1;
        }
        for _ in 0..n {
            k += 1;
            let h0 = seed ^ k.wrapping_mul(0x85eb_ca6b);
            let (mut s, mut t) = (unit(h0), unit(h0 ^ 1));
            if s + t > 1.0 {
                s = 1.0 - s;
                t = 1.0 - t;
            }
            let w = [1.0 - s - t, s, t];
            let lerp = |f: &dyn Fn(&StageVertex) -> f32| f(&a) * w[0] + f(&b) * w[1] + f(&c) * w[2];
            let p = [lerp(&|v| v.pos[0]), lerp(&|v| v.pos[1]), lerp(&|v| v.pos[2])];
            let (u, v) = (lerp(&|v| v.uv[0] as f32) / 4096.0, lerp(&|v| v.uv[1] as f32) / 4096.0);
            let g = ground.at(u, v);
            // Only on grass: visible, green enough, not too dark.
            if g[3] < 0x40 || (g[1] as f32) < (g[0] as f32) * 0.9 || (g[1] as u32) < 28 {
                continue;
            }
            let lit = [lerp(&|v| v.rgbf[0] as f32), lerp(&|v| v.rgbf[1] as f32), lerp(&|v| v.rgbf[2] as f32)];
            // Colour: the ground texel times the prelit colour (0x80 =
            // 1.0), so tufts match the patch they grow from.
            let col = |i: usize, dim: f32| ((g[i] as f32 / 128.0 * lit[i] * dim).clamp(0.0, 255.0)) as u8;
            let size = 0.75 + 0.5 * unit(h0 ^ 2);
            let (hh, ww) = (opts.height * size, opts.width * size * 0.5);
            let yaw = unit(h0 ^ 3) * std::f32::consts::PI;
            // Two crossed cards; each picks one of the texture's four
            // blade columns.
            for card in 0..2 {
                let a = yaw + card as f32 * std::f32::consts::FRAC_PI_2;
                let (dx, dz) = (a.cos() * ww, a.sin() * ww);
                let col0 = ((hash(h0 ^ (4 + card)) % 4) as u16) * 1024;
                let base_dim = 0.7;
                let top = [col(0, 1.05), col(1, 1.05), col(2, 1.05)];
                let bot = [col(0, base_dim), col(1, base_dim), col(2, base_dim)];
                let quad = [
                    ([p[0] - dx, p[1] + hh, p[2] - dz], [col0, 0u16], top),
                    ([p[0] + dx, p[1] + hh, p[2] + dz], [col0 + 1023, 0], top),
                    ([p[0] - dx, p[1], p[2] - dz], [col0, 4095], bot),
                    ([p[0] + dx, p[1], p[2] + dz], [col0 + 1023, 4095], bot),
                ];
                let sides: &[bool] = if opts.two_sided { &[false, true] } else { &[false] };
                for &flip in sides {
                    for (i, q) in quad.iter().enumerate() {
                        // Strip restart on the first two; the winding bit
                        // alternates (flipped for the second side).
                        let parity = ((i as u8) & 1) ^ flip as u8;
                        let f = if i < 2 { 2 | parity } else { parity };
                        out.push(StageVertex { pos: q.0, uv: q.1, rgbf: [q.2[0], q.2[1], q.2[2], f] });
                    }
                }
            }
        }
    }
    out
}

/// Size of [`blade_texture`].
pub const BLADE_W: u32 = 128;
pub const BLADE_H: u32 = 64;

/// The grass blade texture: four columns of 32 texels, each a tuft of
/// thin tapered blades, near-white (the vertex colour gives the green),
/// with cut-out alpha (0x80 on a blade, 0 elsewhere).
pub fn blade_texture() -> Vec<u32> {
    let (w, h) = (BLADE_W as usize, BLADE_H as usize);
    let mut px = vec![0u32; w * h];
    for col in 0..4usize {
        for b in 0..8u32 {
            let s = (col as u32) * 97 + b * 13;
            let x0 = col as f32 * 32.0 + 4.0 + unit(s) * 24.0;
            let lean = (unit(s ^ 1) - 0.5) * 14.0;
            let top = (unit(s ^ 2) * 0.45) * h as f32;
            let shade = 0.78 + 0.22 * unit(s ^ 3);
            for y in (top as usize)..h {
                // 0 at the blade tip, 1 at its root.
                let f = (y as f32 - top) / (h as f32 - top).max(1.0);
                let half = 0.25 + 0.85 * f;
                let cx = x0 + lean * (1.0 - f) * (1.0 - f);
                let lo = (cx - half).floor().max(col as f32 * 32.0) as usize;
                let hi = (cx + half).ceil().min(col as f32 * 32.0 + 31.0) as usize;
                for x in lo..=hi {
                    let tone = shade * (0.82 + 0.18 * (1.0 - f));
                    let g = (0x88 as f32 * tone) as u32;
                    let r = (g as f32 * 0.93) as u32;
                    let bl = (g as f32 * 0.85) as u32;
                    px[y * w + x] = r | (g << 8) | (bl << 16) | (0x80 << 24);
                }
            }
        }
    }
    px
}

/// The blade texture's id (no game texture's content hash is this).
pub const BLADE_ID: u64 = 0xf011_a6e0_0000_0001;

#[cfg(test)]
mod tests {
    use super::*;

    fn tex(n: usize, f: impl Fn(usize) -> u32) -> Vec<u32> {
        (0..n).map(f).collect()
    }

    #[test]
    fn classifies() {
        // Leaves: half see-through, green, sharp alpha.
        let leaves = tex(1000, |i| if i % 2 == 0 { 0x8020_6010 } else { 0 });
        assert_eq!(classify(&leaves), Kind::Plant);
        // Meadow: opaque green.
        let meadow = tex(1000, |_| 0x8020_7030);
        assert_eq!(classify(&meadow), Kind::Ground);
        // Stone: grey.
        let stone = tex(1000, |_| 0x8060_6060);
        assert_eq!(classify(&stone), Kind::Other);
        // Soft smoke: mostly half alpha.
        let smoke = tex(1000, |i| if i % 3 == 0 { 0x8020_6010 } else { 0x3020_6010 });
        assert_ne!(classify(&smoke), Kind::Plant);
    }

    #[test]
    fn grows_tufts_on_level_grass() {
        let v = |x: f32, z: f32, u: u16, vv: u16, f: u8| StageVertex { pos: [x, 0.0, z], uv: [u, vv], rgbf: [0x80, 0x80, 0x80, f] };
        let mesh = StageMesh { vertices: vec![v(0.0, 0.0, 0, 0, 2), v(300.0, 0.0, 4095, 0, 2), v(0.0, 300.0, 0, 4095, 0), v(300.0, 300.0, 4095, 4095, 1)], groups: vec![4] };
        let green = vec![0x8020_7030u32; 16];
        let t = tufts(&mesh, 0, &Texels { width: 4, height: 4, texels: &green }, Tufts::default(), 7);
        // 90000 / 484 = 186 tufts x 2 cards x 4 vertices.
        assert!((1300..=1700).contains(&t.len()), "{}", t.len());
        assert_eq!(t.len() % 4, 0);
        for q in t.chunks(4) {
            assert!(q[0].rgbf[3] & 2 != 0 && q[1].rgbf[3] & 2 != 0 && q[2].rgbf[3] & 2 == 0 && q[3].rgbf[3] & 2 == 0);
            assert!(q[0].pos[1] > 10.0 && q[2].pos[1] == 0.0);
        }
        // Bare ground grows none.
        let dirt = vec![0x8030_5070u32; 16];
        assert!(tufts(&mesh, 0, &Texels { width: 4, height: 4, texels: &dirt }, Tufts::default(), 7).is_empty());
    }

    #[test]
    fn blade_texture_has_cut_out_blades() {
        let t = blade_texture();
        assert_eq!(t.len(), (BLADE_W * BLADE_H) as usize);
        let on = t.iter().filter(|&&c| c >> 24 == 0x80).count();
        assert!(on > t.len() / 10 && on < t.len() / 2, "{on}");
    }

    #[test]
    fn wind_moves_and_varies() {
        let a = wind(0.0, [0.0; 3], 1.0);
        let b = wind(1.0, [0.0; 3], 1.0);
        assert!(a != b);
        assert!(a[0].abs() < 1.5 && a[1].abs() < 1.5);
    }
}
