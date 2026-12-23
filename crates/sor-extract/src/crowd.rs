//! Spectator models for the detailed arena crowd (`sor_native::crowd`):
//! the game's own townsfolk, read from `game/IMAGE0`.

use std::collections::HashMap;
use std::path::Path;

use sor_native::crowd::{Assets, Person, Texture};
use sor_native::items::{ModelMesh, ModelVertex};

use crate::{hdmesh, model, oim, pack};

/// What a model is dressed as in the crowd.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The townsman body (a bare-chested labourer): given a knee-length
    /// belted tunic like the men in the crowd picture (painted on the
    /// torso, a real skirt down to the knees).
    Man,
    /// The townswoman in her long dress (recoloured to the picture's).
    Woman,
    /// Toga and robes, the well-off Romans (heavier: near only).
    Rich,
}

/// IMAGE0 file, model group and id, and which parts make one person
/// (empty: all of them), with the parts of its low-detail version.
struct Spec {
    file: usize,
    group: u8,
    id: u8,
    variants: &'static [(&'static [usize], &'static [usize])],
    kind: Kind,
}

const SPECS: &[Spec] = &[
    // Townsman: full body part 16 with one of six heads (parts 0, 2, 4, 6,
    // 9, 12); the game's low-detail versions are body 17 and heads 1, 3,
    // 5, 7, 10, 13.
    Spec {
        file: 299,
        group: 0x01,
        id: 0x01,
        variants: &[(&[16, 0], &[17, 1]), (&[16, 2], &[17, 3]), (&[16, 4], &[17, 5]), (&[16, 6], &[17, 7]), (&[16, 9], &[17, 10]), (&[16, 12], &[17, 13])],
        kind: Kind::Man,
    },
    // Townswoman: body 0, hands 1 2, dress 7 and a head with its hair (3
    // 4 5 6 / 8 9 10 11 12 / 13 14 15 16); low detail: body 19, dress 33,
    // heads 20 21 22 23 / 24 25 26 / 27 28 29 30.
    Spec {
        file: 385,
        group: 0x01,
        id: 0x12,
        variants: &[
            (&[0, 1, 2, 7, 3, 4, 5, 6], &[19, 33, 20, 21, 22, 23]),
            (&[0, 1, 2, 7, 8, 9, 10, 11, 12], &[19, 33, 24, 25, 26]),
            (&[0, 1, 2, 7, 13, 14, 15, 16], &[19, 33, 27, 28, 29, 30]),
        ],
        kind: Kind::Woman,
    },
    Spec { file: 310, group: 0x02, id: 0x28, variants: &[], kind: Kind::Rich },
    Spec { file: 314, group: 0x02, id: 0x2b, variants: &[], kind: Kind::Rich },
    Spec { file: 401, group: 0x02, id: 0x2a, variants: &[], kind: Kind::Rich },
];

/// Tunic colours as they look in the crowd picture (cream and white wool,
/// the blue-grey and the brown), with how often each is worn.
const TUNICS: &[([u8; 3], u32)] = &[
    ([226, 210, 178], 4),
    ([236, 230, 214], 3),
    ([150, 160, 178], 3),
    ([150, 108, 80], 2),
    ([200, 176, 140], 2),
];

/// Dress colours: the model's own and the picture's brown and cream.
const DRESSES: &[(Option<[u8; 3]>, u32)] = &[(None, 1), (Some([140, 96, 70]), 2), (Some([210, 192, 160]), 1), (Some([132, 140, 160]), 1)];

/// Belt leather.
const BELT: [u8; 3] = [88, 60, 40];

/// The one texture every spectator draws with (all pictures packed).
pub const ATLAS_ID: u64 = 0xc20d_a71a_5000_0001;

/// One group set (by part numbers) of a model file, joined per texture.
fn build(groups: &[hdmesh::Group], images: &[oim::Image], parts_of: &[usize]) -> Option<(Vec<(u64, ModelMesh)>, f32, f32)> {
    let mut by_tex: Vec<(u64, ModelMesh)> = Vec::new();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for g in groups.iter().filter(|g| parts_of.is_empty() || parts_of.contains(&g.part)) {
        let (pix, clut) = (g.texture.0 as usize, g.texture.1 as usize);
        let img = images.iter().find(|i| i.pix == pix && i.palette == clut).or_else(|| images.iter().find(|i| i.pix == pix))?;
        for v in &g.mesh.vertices {
            lo = lo.min(v.pos[1]);
            hi = hi.max(v.pos[1]);
        }
        let slot = match by_tex.iter().position(|(id, _)| *id == img.id) {
            Some(k) => k,
            None => {
                by_tex.push((img.id, ModelMesh::default()));
                by_tex.len() - 1
            }
        };
        append(&mut by_tex[slot].1, &g.mesh);
    }
    (!by_tex.is_empty() && hi > lo).then_some((by_tex, lo, hi))
}

/// `b` added after `a` as strips of their own (the first two vertices
/// close no triangle with `a`'s last ones).
pub(crate) fn append(a: &mut ModelMesh, b: &ModelMesh) {
    let at = a.vertices.len();
    a.vertices.extend_from_slice(&b.vertices);
    a.batches.extend_from_slice(&b.batches);
    for v in a.vertices.iter_mut().skip(at).take(2) {
        v.h |= 0x800;
    }
}

/// The triangles of `meshes` rasterised into a `w` x `h` texture: per
/// texel, the bind-pose position it shows (None where nothing maps),
/// keeping triangles `keep` accepts (by bind-pose centroid), grown by two
/// texels so seams are covered.
fn texel_map(meshes: &[&ModelMesh], w: u32, h: u32, keep: &dyn Fn([f32; 3]) -> bool) -> Vec<Option<[f32; 3]>> {
    let mut map: Vec<Option<[f32; 3]>> = vec![None; (w * h) as usize];
    for m in meshes {
        let vs = &m.vertices;
        for i in 2..vs.len() {
            if vs[i].h & 0x800 != 0 {
                continue;
            }
            let t = [vs[i - 2], vs[i - 1], vs[i]];
            let c = [0, 1, 2].map(|k| (t[0].pos[k] + t[1].pos[k] + t[2].pos[k]) / 3.0);
            if !keep(c) {
                continue;
            }
            let uv: Vec<[f32; 2]> = t.iter().map(|v| [(v.uv[0] as f32 / 4096.0).rem_euclid(1.0) * w as f32, (v.uv[1] as f32 / 4096.0).rem_euclid(1.0) * h as f32]).collect();
            let (x0, x1) = (uv.iter().map(|p| p[0]).fold(f32::MAX, f32::min), uv.iter().map(|p| p[0]).fold(f32::MIN, f32::max));
            let (y0, y1) = (uv.iter().map(|p| p[1]).fold(f32::MAX, f32::min), uv.iter().map(|p| p[1]).fold(f32::MIN, f32::max));
            // A triangle across the wrap seam: skip.
            if x1 - x0 > w as f32 * 0.5 || y1 - y0 > h as f32 * 0.5 {
                continue;
            }
            let edge = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let area = edge(uv[0], uv[1], uv[2]);
            if area.abs() < 1e-6 {
                continue;
            }
            for y in (y0.floor().max(0.0) as u32)..=(y1.ceil().min(h as f32 - 1.0) as u32) {
                for x in (x0.floor().max(0.0) as u32)..=(x1.ceil().min(w as f32 - 1.0) as u32) {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let (a, b, cc) = (edge(uv[1], uv[2], p) / area, edge(uv[2], uv[0], p) / area, edge(uv[0], uv[1], p) / area);
                    if a >= -0.02 && b >= -0.02 && cc >= -0.02 {
                        let q = [0, 1, 2].map(|k| a * t[0].pos[k] + b * t[1].pos[k] + cc * t[2].pos[k]);
                        map[(y * w + x) as usize] = Some(q);
                    }
                }
            }
        }
    }
    for _ in 0..2 {
        let m0 = map.clone();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if m0[(y as u32 * w + x as u32) as usize].is_some() {
                    continue;
                }
                let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().find_map(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 { m0[(ny as u32 * w + nx as u32) as usize] } else { None }
                });
                if near.is_some() {
                    map[(y as u32 * w + x as u32) as usize] = near;
                }
            }
        }
    }
    map
}

fn noise(i: u32, seed: u32) -> f32 {
    let mut x = i ^ seed.wrapping_mul(0x9e37_79b9);
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    ((x >> 8) & 0xff) as f32 / 255.0
}

/// A colour at the game's texture scale (0x80 = 1.0: halved), times `k`.
fn texel(c: [u8; 3], k: f32, alpha: u32) -> u32 {
    let ch = |v: u8| ((v as f32 * 0.5 * k).clamp(0.0, 255.0)) as u32;
    ch(c[0]) | (ch(c[1]) << 8) | (ch(c[2]) << 16) | (alpha << 24)
}

/// Bind-pose box of the man's tunic: from the thighs (the skirt hides
/// the rest) to the shoulders, with short sleeves on the upper arms.
fn in_tunic(p: [f32; 3]) -> bool {
    let (x, y) = (p[0].abs(), p[1]);
    (y > -48.0 && y < 40.0 && x < 27.0) || (y > 24.0 && y < 52.0 && x < 40.0)
}

/// Waist (belt) height of the townsman, bind pose.
const WAIST: f32 = 2.0;
/// Hem: just above the knees.
const HEM: f32 = -54.0;

/// The body texture with the tunic painted over it: flat wool (the
/// body's muscles do not show through), soft vertical folds, the belt
/// at the waist, the neckline a little darker.
fn paint_tunic(texels: &[u32], map: &[Option<[f32; 3]>], c: [u8; 3], seed: u32) -> Vec<u32> {
    texels
        .iter()
        .zip(map)
        .enumerate()
        .map(|(i, (&t, m))| {
            let Some(p) = m else { return t };
            if !in_tunic(*p) {
                return t;
            }
            let alpha = (t >> 24) & 0xff;
            if (p[1] - WAIST).abs() < 3.0 {
                return texel(BELT, 0.9 + 0.2 * noise(i as u32, seed), alpha);
            }
            // Folds hang from the belt and the shoulders.
            let fold = 0.92 + 0.08 * (p[0] * 0.45 + p[2] * 0.3).sin();
            let k = fold * (0.95 + 0.1 * noise(i as u32, seed)) * if p[1] > 34.0 && p[0].abs() < 9.0 { 0.85 } else { 1.0 };
            texel(c, k, alpha)
        })
        .collect()
}

/// A small cloth swatch for the skirt: vertical folds, a darker hem.
fn swatch(c: [u8; 3], seed: u32) -> (u32, u32, Vec<u32>) {
    let (w, h) = (32u32, 32u32);
    let t = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let fold = 0.88 + 0.12 * (x as f32 / w as f32 * std::f32::consts::TAU * 3.0).sin();
            let hem = if y >= h - 3 { 0.8 } else { 1.0 };
            texel(c, fold * hem * (0.95 + 0.1 * noise(i, seed)), 0x80)
        })
        .collect();
    (w, h, t)
}

/// A knee-length skirt around `body`'s hips (bind pose): rings from the
/// waist to the hem fitted around the legs, flaring a little, each vertex
/// skinned like the nearest body vertex, mapped onto a swatch.
fn skirt(body: &ModelMesh, segs: usize) -> ModelMesh {
    let rings = [WAIST - 1.0, -14.0, -32.0, HEM];
    let flare = [1.06, 1.14, 1.2, 1.26];
    let mut ring_pts: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::new();
    for (r, &y) in rings.iter().enumerate() {
        let near: Vec<&[f32; 3]> = body.vertices.iter().map(|v| &v.pos).filter(|p| (p[1] - y).abs() < 5.0 && p[0].abs() < 30.0).collect();
        if near.is_empty() {
            return ModelMesh::default();
        }
        let (x0, x1) = near.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
        let (z0, z1) = near.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[2]), b.max(p[2])));
        let (cx, cz) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
        let (rx, rz) = ((x1 - x0) * 0.5 * flare[r] + 1.0, (z1 - z0) * 0.5 * flare[r] + 1.0);
        let pts = (0..=segs)
            .map(|j| {
                let a = j as f32 / segs as f32 * std::f32::consts::TAU;
                let wave = 1.0 + if r == 0 { 0.0 } else { 0.035 * (a * 7.0 + r as f32).sin() };
                let p = [cx + rx * a.sin() * wave, y, cz + rz * a.cos() * wave];
                let n = [a.sin() / rx, 0.0, a.cos() / rz];
                let l = (n[0] * n[0] + n[2] * n[2]).sqrt().max(1e-6);
                (p, [n[0] / l, 0.0, n[2] / l])
            })
            .collect();
        ring_pts.push(pts);
    }
    let skin = |p: [f32; 3]| {
        let v = body
            .vertices
            .iter()
            .min_by(|a, b| {
                let d = |q: &[f32; 3]| (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2);
                d(&a.pos).total_cmp(&d(&b.pos))
            })
            .expect("body has vertices");
        (v.mat_a, v.mat_b, v.h & 0x3ff)
    };
    let mut m = ModelMesh::default();
    for r in 0..rings.len() - 1 {
        let start = m.vertices.len();
        for j in 0..=segs {
            for (rr, ring) in [(r, &ring_pts[r]), (r + 1, &ring_pts[r + 1])] {
                let (p, n) = ring[j];
                let (a, b, h) = skin(p);
                let u = (j as f32 / segs as f32 * 4095.0) as u16;
                let v = (rr as f32 / (rings.len() - 1) as f32 * 4095.0) as u16;
                m.vertices.push(ModelVertex { pos: p, mat_a: a, normal: n, mat_b: b, uv: [u, v], h });
            }
        }
        m.vertices[start].h |= 0x800;
        m.vertices[start + 1].h |= 0x800;
        m.batches.push((m.vertices.len() - start) as u32);
    }
    m
}

/// The dress recoloured: its own shading kept (brightness against the
/// dress's mean), the hue and level of `c`.
fn recolour(texels: &[u32], map: &[Option<[f32; 3]>], c: [u8; 3]) -> Vec<u32> {
    let lum = |t: u32| {
        let b = t.to_le_bytes();
        0.3 * b[0] as f32 + 0.59 * b[1] as f32 + 0.11 * b[2] as f32
    };
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for (t, m) in texels.iter().zip(map) {
        if m.is_some() {
            sum += lum(*t);
            n += 1.0;
        }
    }
    let mean = (sum / n.max(1.0)).max(1.0);
    texels.iter().zip(map).map(|(&t, m)| if m.is_some() { texel(c, (lum(t) / mean).clamp(0.5, 1.4), (t >> 24) & 0xff) } else { t }).collect()
}

/// Content id for a made texture (any value no game texture has).
fn made_id(base: u64, k: usize) -> u64 {
    (base ^ 0xd2e5_5ed0_0000_0000).rotate_left(7) ^ (k as u64 + 1)
}

/// Packs `textures` into one (rows of pictures, 4 texels of edge padding
/// so filtering never reaches a neighbour); returns it and each picture's
/// place (x, y, w, h) by id.
pub(crate) fn atlas(textures: &[Texture]) -> (Texture, HashMap<u64, (u32, u32, u32, u32)>) {
    const PAD: u32 = 4;
    const WIDTH: u32 = 2048;
    let mut order: Vec<&Texture> = textures.iter().collect();
    order.sort_by_key(|t| std::cmp::Reverse((t.height, t.width)));
    let mut at = HashMap::new();
    let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
    for t in &order {
        let (w, h) = (t.width + 2 * PAD, t.height + 2 * PAD);
        if x + w > WIDTH {
            x = 0;
            y += row;
            row = 0;
        }
        at.insert(t.id, (x + PAD, y + PAD, t.width, t.height));
        x += w;
        row = row.max(h);
    }
    let height = (y + row).next_power_of_two();
    let mut texels = vec![0u32; (WIDTH * height) as usize];
    for t in &order {
        let (x0, y0, w, h) = at[&t.id];
        for yy in 0..h + 2 * PAD {
            for xx in 0..w + 2 * PAD {
                let sx = (xx as i32 - PAD as i32).clamp(0, w as i32 - 1) as u32;
                let sy = (yy as i32 - PAD as i32).clamp(0, h as i32 - 1) as u32;
                texels[((y0 - PAD + yy) * WIDTH + x0 - PAD + xx) as usize] = t.texels[(sy * w + sx) as usize];
            }
        }
    }
    (Texture { id: ATLAS_ID, width: WIDTH, height, texels }, at)
}

/// `meshes` (one per picture) as one mesh on the atlas.
pub(crate) fn onto_atlas(meshes: &[(ModelMesh, u64)], at: &HashMap<u64, (u32, u32, u32, u32)>, aw: u32, ah: u32) -> ModelMesh {
    let mut out = ModelMesh::default();
    for (m, id) in meshes {
        let Some(&(x, y, w, h)) = at.get(id) else { continue };
        let mut m = m.clone();
        for v in &mut m.vertices {
            // Pictures repeat: keep inside one copy (half a texel in).
            let fu = (v.uv[0] as f32 / 4096.0).rem_euclid(1.0).clamp(0.5 / w as f32, 1.0 - 0.5 / w as f32);
            let fv = (v.uv[1] as f32 / 4096.0).rem_euclid(1.0).clamp(0.5 / h as f32, 1.0 - 0.5 / h as f32);
            v.uv = [((x as f32 + fu * w as f32) / aw as f32 * 4096.0).round() as u16, ((y as f32 + fv * h as f32) / ah as f32 * 4096.0).round() as u16];
        }
        append(&mut out, &m);
    }
    out
}

/// Loads every spectator model it can find under `game` (the folder with
/// `IMAGE0`); missing files are skipped. Every person draws with one
/// texture ([`ATLAS_ID`]), all in one mesh.
pub fn load(game: &Path) -> Assets {
    let mut people: Vec<(Person, Vec<(ModelMesh, u64)>)> = Vec::new();
    let mut textures: Vec<Texture> = Vec::new();
    let mut have: HashMap<u64, ()> = HashMap::new();
    let mut add_tex = |textures: &mut Vec<Texture>, id: u64, w: u32, h: u32, texels: Vec<u32>| {
        if have.insert(id, ()).is_none() {
            textures.push(Texture { id, width: w, height: h, texels });
        }
    };
    for s in SPECS {
        let Ok(b) = std::fs::read(game.join("IMAGE0").join(format!("{:04}.bin", s.file))) else { continue };
        let Some(parts) = pack::link(&b) else { continue };
        let Some(m) = parts.iter().find(|p| p.kind == 0x84 && p.group == s.group && p.id == s.id && model::is_model(&p.data)) else {
            continue;
        };
        let Some(tex) = parts.iter().find(|t| t.kind == 0x80 && t.group == s.group && t.id == s.id && oim::is_oim(&t.data)) else {
            continue;
        };
        let Some(parsed) = model::parse(&m.data) else { continue };
        let images = oim::decode(&tex.data);
        let groups = hdmesh::groups(&m.data);
        if groups.is_empty() {
            continue;
        }
        let parents: Vec<Option<usize>> = parsed.joints.iter().map(|j| j.parent).collect();
        let bind = model::joint_world(&parsed.joints);
        let variants: Vec<(&[usize], &[usize])> = if s.variants.is_empty() { vec![(&[][..], &[][..])] } else { s.variants.to_vec() };
        // Outfits: (picture swaps, extra skirt picture) per colour, weighted.
        let mut outfits: Vec<(Vec<(u64, u64)>, Option<u64>)> = vec![(Vec::new(), None)];
        let mut outfit_weights = vec![1u32];
        match s.kind {
            Kind::Man => {
                // The body picture, painted per tunic colour.
                let body_parts: Vec<usize> = variants.iter().flat_map(|(a, b)| [a[0], b[0]]).collect();
                if let (Some((bodies, _, _)), Some(first)) = (build(&groups, &images, &body_parts), build(&groups, &images, &[variants[0].0[0]])) {
                    let bid = first.0[0].0;
                    if let Some(img) = images.iter().find(|i| i.id == bid) {
                        let ms: Vec<&ModelMesh> = bodies.iter().filter(|(id, _)| *id == bid).map(|(_, m)| m).collect();
                        let map = texel_map(&ms, img.width, img.height, &|_| true);
                        outfits.clear();
                        outfit_weights.clear();
                        for (k, (c, n)) in TUNICS.iter().enumerate() {
                            let id = made_id(bid, k);
                            add_tex(&mut textures, id, img.width, img.height, paint_tunic(&img.texels, &map, *c, k as u32));
                            let sw = made_id(bid, 100 + k);
                            let (w, h, t) = swatch(*c, k as u32);
                            add_tex(&mut textures, sw, w, h, t);
                            outfits.push((vec![(bid, id)], Some(sw)));
                            outfit_weights.push(*n);
                        }
                    }
                }
            }
            Kind::Woman => {
                // The dress picture (parts 7 and 33), recoloured.
                if let Some((dress, _, _)) = build(&groups, &images, &[7, 33]) {
                    let did = dress[0].0;
                    if let Some(img) = images.iter().find(|i| i.id == did) {
                        let ms: Vec<&ModelMesh> = dress.iter().filter(|(id, _)| *id == did).map(|(_, m)| m).collect();
                        let map = texel_map(&ms, img.width, img.height, &|_| true);
                        outfits.clear();
                        outfit_weights.clear();
                        for (k, (c, n)) in DRESSES.iter().enumerate() {
                            match c {
                                None => outfits.push((Vec::new(), None)),
                                Some(c) => {
                                    let id = made_id(did, k);
                                    add_tex(&mut textures, id, img.width, img.height, recolour(&img.texels, &map, *c));
                                    outfits.push((vec![(did, id)], None));
                                }
                            }
                            outfit_weights.push(*n);
                        }
                    }
                }
            }
            Kind::Rich => {}
        }
        for (vi, (hi_parts, lo_parts)) in variants.iter().enumerate() {
            let Some((hi_m, lo, hi)) = build(&groups, &images, hi_parts) else { continue };
            let lo_m = if lo_parts.is_empty() { None } else { build(&groups, &images, lo_parts) };
            for (id, _) in hi_m.iter().chain(lo_m.iter().flat_map(|l| l.0.iter())) {
                if let Some(img) = images.iter().find(|i| i.id == *id) {
                    add_tex(&mut textures, img.id, img.width, img.height, img.texels.clone());
                }
            }
            for (oi, ((swaps, skirt_tex), n)) in outfits.iter().zip(&outfit_weights).enumerate() {
                let dress = |ms: &[(u64, ModelMesh)], segs: usize| -> Vec<(ModelMesh, u64)> {
                    let mut out: Vec<(ModelMesh, u64)> = ms.iter().map(|(id, m)| (m.clone(), swaps.iter().find(|s| s.0 == *id).map_or(*id, |s| s.1))).collect();
                    // The body: the mesh reaching lowest (the legs).
                    let body = ms.iter().map(|(_, m)| m).min_by(|a, b| {
                        let low = |m: &ModelMesh| m.vertices.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
                        low(a).total_cmp(&low(b))
                    });
                    if let (Some(sw), Some(body)) = (skirt_tex, body) {
                        let sk = skirt(body, segs);
                        if !sk.vertices.is_empty() {
                            out.push((sk, *sw));
                        }
                    }
                    out
                };
                for copy in 0..*n {
                    let lod = lo_m.as_ref().map(|(lm, llo, lhi)| {
                        people.push((
                            Person {
                                name: format!("{:02x}_{:02x}_{vi}_{oi}_{copy}_low", s.group, s.id),
                                parents: parents.clone(),
                                bind: bind.clone(),
                                meshes: Vec::new(),
                                min_y: *llo,
                                max_y: *lhi,
                                lod: None,
                                low: true,
                            },
                            dress(lm, 8),
                        ));
                        people.len() - 1
                    });
                    people.push((
                        Person {
                            name: format!("{:02x}_{:02x}_{vi}_{oi}_{copy}", s.group, s.id),
                            parents: parents.clone(),
                            bind: bind.clone(),
                            meshes: Vec::new(),
                            min_y: lo,
                            max_y: hi,
                            lod,
                            low: false,
                        },
                        dress(&hi_m, 14),
                    ));
                }
            }
        }
    }
    // One picture for everyone: a crowd card's people draw together.
    let (big, at) = atlas(&textures);
    let mut out = Assets::default();
    for (mut p, ms) in people {
        p.meshes = vec![(onto_atlas(&ms, &at, big.width, big.height), ATLAS_ID)];
        out.people.push(p);
    }
    out.textures.push(big);
    out
}

#[cfg(test)]
mod tests {
    /// With `SOR_TEST_GAME` set to an installed game folder: every
    /// spectator loads with its arms found.
    #[test]
    fn loads_spectators() {
        let Some(game) = std::env::var_os("SOR_TEST_GAME") else { return };
        let a = super::load(std::path::Path::new(&game));
        for p in &a.people {
            let rig = sor_native::crowd::Rig::find(p);
            let verts: usize = p.meshes.iter().map(|m| m.0.vertices.len()).sum();
            eprintln!("{} joints {} meshes {} verts {} y {:.0}..{:.0} rig {:?}", p.name, p.bind.len(), p.meshes.len(), verts, p.min_y, p.max_y, rig);
            assert!(rig.arms.iter().all(Option::is_some), "{}", p.name);
        }
        assert!(a.people.len() >= 40, "{}", a.people.len());
        eprintln!("{} textures", a.textures.len());
    }
}

#[cfg(test)]
mod picture {
    use sor_native::crowd::*;

    /// With `SOR_TEST_GAME` and `SOR_CROWD_DUMP` (a file): writes every
    /// spectator posed calm and cheering as triangles `x y z` lines, for a
    /// look (one blank line between people).
    #[test]
    fn dump_posed() {
        let (Some(game), Some(dump)) = (std::env::var_os("SOR_TEST_GAME"), std::env::var_os("SOR_CROWD_DUMP")) else { return };
        let a = super::load(std::path::Path::new(&game));
        let mut s = String::new();
        for (k, p) in a.people.iter().enumerate() {
            let rig = Rig::find(p);
            for (row, cheer, t) in [(0.0f32, 0.0f32, 0.0f32), (1.0, 1.0, 0.1), (2.0, 1.0, 0.45)] {
                let place = translate([k as f32 * 120.0, row * -250.0, 0.0]);
                let style = if row == 2.0 { 0.2 } else { 0.8 };
                let m = pose(p, &rig, Mood { t, cheer, style }, &place);
                for (mesh, _) in &p.meshes {
                    let mut at = 0usize;
                    for &b in &mesh.batches {
                        let vs = &mesh.vertices[at..at + b as usize];
                        at += b as usize;
                        let w: Vec<[f32; 3]> = vs
                            .iter()
                            .map(|v| {
                                let wa = ((v.h & 31) << 3) as f32;
                                let wb = (((v.h >> 5) & 31) << 3) as f32;
                                let (ja, jb) = ((v.mat_a / 4) as usize, (v.mat_b / 4) as usize);
                                let pa = apply(&m[ja.min(m.len() - 1)], v.pos);
                                if v.mat_b == 0 || wa + wb <= 0.0 {
                                    return pa;
                                }
                                let pb = apply(&m[jb.min(m.len() - 1)], v.pos);
                                let f = wa / (wa + wb);
                                [pa[0] * f + pb[0] * (1.0 - f), pa[1] * f + pb[1] * (1.0 - f), pa[2] * f + pb[2] * (1.0 - f)]
                            })
                            .collect();
                        for i in 2..vs.len() {
                            if vs[i].h & 0x800 != 0 {
                                continue;
                            }
                            for q in [w[i - 2], w[i - 1], w[i]] {
                                s += &format!("{} {} {}\n", q[0], q[1], q[2]);
                            }
                        }
                    }
                }
            }
        }
        std::fs::write(dump, s).unwrap();
    }
}

#[cfg(test)]
mod bench {
    /// With `SOR_TEST_GAME`: time to pose 800 spectators (release build).
    #[test]
    fn pose_cost() {
        let Some(game) = std::env::var_os("SOR_TEST_GAME") else { return };
        use sor_native::crowd::*;
        let a = super::load(std::path::Path::new(&game));
        let rigs: Vec<Rig> = a.people.iter().map(Rig::find).collect();
        let t0 = std::time::Instant::now();
        let mut sink = 0.0f32;
        for i in 0..800 {
            let k = i % a.people.len();
            let m = pose(&a.people[k], &rigs[k], Mood { t: i as f32 * 0.1, cheer: 0.5, style: 0.3 }, &translate([i as f32, 0.0, 0.0]));
            sink += m[0][3][0];
        }
        eprintln!("800 poses: {:.3} ms ({sink})", t0.elapsed().as_secs_f64() * 1000.0);
    }
}

#[cfg(test)]
mod find {
    /// `SOR_TEST_GAME` + `SOR_CROWD_FIND=1`: every group-1 model in IMAGE0.
    #[test]
    fn list_townsfolk() {
        let (Some(game), Some(_)) = (std::env::var_os("SOR_TEST_GAME"), std::env::var_os("SOR_CROWD_FIND")) else { return };
        for f in 0..2000 {
            let Ok(b) = std::fs::read(std::path::Path::new(&game).join("IMAGE0").join(format!("{f:04}.bin"))) else { continue };
            let Some(parts) = crate::pack::link(&b) else { continue };
            for p in parts.iter().filter(|p| p.kind == 0x84 && (p.group == 1 || p.group == 2) && crate::model::is_model(&p.data)) {
                let g = crate::hdmesh::groups(&p.data);
                let c: Vec<String> = g.iter().map(|g| format!("{}:{}", g.part, g.mesh.vertices.len())).collect();
                eprintln!("file {f:04} group {:02x} id {:02x}: {}", p.group, p.id, c.join(" "));
            }
        }
    }
}

#[cfg(test)]
mod export_one {
    /// `SOR_TEST_GAME` + `SOR_CROWD_EXPORT=file:group:id:outdir`.
    #[test]
    fn export_model() {
        let (Some(game), Some(spec)) = (std::env::var_os("SOR_TEST_GAME"), std::env::var("SOR_CROWD_EXPORT").ok()) else { return };
        let v: Vec<&str> = spec.split(':').collect();
        let (f, g, i, out) = (v[0].parse::<usize>().unwrap(), u8::from_str_radix(v[1], 16).unwrap(), u8::from_str_radix(v[2], 16).unwrap(), std::path::PathBuf::from(v[3]));
        let b = std::fs::read(std::path::Path::new(&game).join("IMAGE0").join(format!("{f:04}.bin"))).unwrap();
        let parts = crate::pack::link(&b).unwrap();
        let p = parts.iter().find(|p| p.kind == 0x84 && p.group == g && p.id == i).unwrap();
        let t = parts.iter().find(|t| t.kind == 0x80 && t.group == g && t.id == i && crate::oim::is_oim(&t.data));
        let images = t.map(|t| crate::oim::decode(&t.data)).unwrap_or_default();
        let m = crate::model::parse(&p.data).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let tex = |n: u8, c: u8| {
            let img = images.iter().find(|x| x.pix == n as usize && x.palette == c as usize).or_else(|| images.iter().find(|x| x.pix == n as usize))?;
            let file = format!("{:016x}.png", img.id);
            let mut png = Vec::new();
            {
                let mut e = png::Encoder::new(&mut png, img.width, img.height);
                e.set_color(png::ColorType::Rgba);
                let mut w = e.write_header().unwrap();
                let px: Vec<u8> = img.texels.iter().flat_map(|t| { let b = t.to_le_bytes(); [b[0], b[1], b[2], (b[3] as u32 * 255 / 128).min(255) as u8] }).collect();
                w.write_image_data(&px).unwrap();
            }
            std::fs::write(out.join(&file), png).unwrap();
            Some(file)
        };
        crate::gltf::write(&m, &out, &format!("m{g:02x}_{i:02x}"), &tex).unwrap();
    }
}

#[cfg(test)]
mod preview {
    use sor_native::crowd::*;

    /// `SOR_TEST_GAME` + `SOR_CROWD_PREVIEW=dir`: posed people (calm,
    /// cheering) as `tris.txt` (x y z u v per corner) + `atlas.rgba`.
    #[test]
    fn preview() {
        let (Some(game), Some(dir)) = (std::env::var_os("SOR_TEST_GAME"), std::env::var_os("SOR_CROWD_PREVIEW")) else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = super::load(std::path::Path::new(&game));
        let t = &a.textures[0];
        let bytes: Vec<u8> = t.texels.iter().flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(dir.join("atlas.rgba"), bytes).unwrap();
        let mut s = format!("{} {}\n", t.width, t.height);
        let pick: Vec<usize> = std::env::var("SOR_CROWD_PICK").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_else(|| (0..a.people.len()).collect());
        for (col, &k) in pick.iter().enumerate() {
            let p = &a.people[k];
            eprintln!("{col}: {k} {} verts {}", p.name, p.meshes.iter().map(|m| m.0.vertices.len()).sum::<usize>());
            let rig = Rig::find(p);
            for (row, cheer) in [(0.0f32, 0.0f32), (1.0, 1.0)] {
                let place = translate([col as f32 * 90.0, row * -230.0, 0.0]);
                let m = pose(p, &rig, Mood { t: 0.3, cheer, style: 0.8 }, &place);
                for (mesh, _) in &p.meshes {
                    let vs = &mesh.vertices;
                    let w: Vec<[f32; 3]> = vs
                        .iter()
                        .map(|v| {
                            let wa = ((v.h & 31) << 3) as f32;
                            let wb = (((v.h >> 5) & 31) << 3) as f32;
                            let (ja, jb) = ((v.mat_a / 4) as usize, (v.mat_b / 4) as usize);
                            let pa = apply(&m[ja.min(m.len() - 1)], v.pos);
                            if v.mat_b == 0 || wa + wb <= 0.0 {
                                return pa;
                            }
                            let pb = apply(&m[jb.min(m.len() - 1)], v.pos);
                            let f = wa / (wa + wb);
                            [pa[0] * f + pb[0] * (1.0 - f), pa[1] * f + pb[1] * (1.0 - f), pa[2] * f + pb[2] * (1.0 - f)]
                        })
                        .collect();
                    for i in 2..vs.len() {
                        if vs[i].h & 0x800 != 0 {
                            continue;
                        }
                        for q in [i - 2, i - 1, i] {
                            s += &format!("{} {} {} {} {}\n", w[q][0], w[q][1], w[q][2], vs[q].uv[0], vs[q].uv[1]);
                        }
                    }
                }
            }
        }
        std::fs::write(dir.join("tris.txt"), s).unwrap();
    }
}

