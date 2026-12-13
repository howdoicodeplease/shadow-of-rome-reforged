//! Edited glTF models back into the game's model format (`MOD_HEAD`).
//!
//! The model file is kept as it is (skeleton, parts, effects, every header
//! field) and only the triangles of the parts the glTF has change: each
//! such part gets new groups (one per texture) with new vertex arrays,
//! appended to the file, and a new bounding sphere. The skeleton must stay
//! the one the export wrote (joints `jointNN`), so the game's animations
//! keep fitting.
//!
//! What maps to what:
//! - glTF node / mesh `partNN` -> part NN of the model (Blender suffixes
//!   such as `.001` are ignored). A part the glTF leaves out stays as it was.
//! - material -> texture: the material's name or its image's file name is
//!   the texture's id (`0123456789abcdef`), one of the model's own textures.
//!   Repaint textures with a texture pack (`textures/<id>.png`).
//! - `JOINTS_0`/`WEIGHTS_0`: the two strongest joints of each vertex
//!   (the game blends two), weights in 1/31 steps.
//! - `COLOR_0` (levels): the baked light, 1.0 = the texture as it is.

use std::collections::HashMap;
use std::path::Path;

use crate::oim;

type Mat4 = [[f32; 4]; 4];

const IDENTITY: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut r = [[0.0; 4]; 4];
    for (c, col) in r.iter_mut().enumerate() {
        for (row, v) in col.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[k][row] * b[c][k]).sum();
        }
    }
    r
}

fn point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (r, v) in o.iter_mut().enumerate() {
        *v = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    }
    o
}

fn dir(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (r, v) in o.iter_mut().enumerate() {
        *v = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2];
    }
    o
}

fn normalize(n: [f32; 3]) -> [f32; 3] {
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l > 1e-12 && l.is_finite() {
        [n[0] / l, n[1] / l, n[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `part07.001` -> `part07`.
fn base_name(s: &str) -> &str {
    match s.rfind('.') {
        Some(i) if s[i + 1..].chars().all(|c| c.is_ascii_digit()) && i + 1 < s.len() => &s[..i],
        _ => s,
    }
}

fn part_number(name: &str) -> Option<usize> {
    base_name(name).strip_prefix("part")?.parse().ok()
}

fn joint_number(name: &str) -> Option<usize> {
    base_name(name).strip_prefix("joint")?.parse().ok()
}

/// A texture id in a name: 16 hex digits (`.png` and Blender suffixes
/// ignored).
fn texture_id(name: &str) -> Option<u64> {
    let n = name.rsplit(['/', '\\']).next()?;
    let n = n.strip_suffix(".png").or_else(|| n.strip_suffix(".PNG")).unwrap_or(n);
    let n = base_name(n);
    (n.len() == 16).then(|| u64::from_str_radix(n, 16).ok()).flatten()
}

fn base64(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err("bad base64 in a data: URI".into()),
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// One vertex of an imported triangle, in the model's own space.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Vert {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
    /// Game joint indices and weights, strongest first (`None` = rigid:
    /// take the part's original binding).
    skin: Option<([u16; 2], [f32; 2])>,
}

impl Vert {
    fn key(&self) -> Vec<u32> {
        let mut k: Vec<u32> = self.pos.iter().chain(&self.normal).chain(&self.uv).chain(&self.color).map(|f| f.to_bits()).collect();
        if let Some((j, w)) = self.skin {
            k.extend([u32::from(j[0]), u32::from(j[1]), w[0].to_bits(), w[1].to_bits()]);
        }
        k
    }
}

/// Triangles of one part, by texture (picture, palette).
type PartTris = HashMap<(u8, u8), Vec<[Vert; 3]>>;

/// What [`rebuild`] did.
#[derive(Debug, Default, Clone)]
pub struct Report {
    /// Parts replaced: (part, triangles, vertices written).
    pub parts: Vec<(usize, usize, usize)>,
    /// Things worth telling the modder.
    pub notes: Vec<String>,
}

/// The parsed glTF: triangles per part number.
struct Imported {
    parts: HashMap<usize, PartTris>,
    notes: Vec<String>,
}

fn load_gltf(path: &Path, textures: &[oim::Image], joints: usize) -> Result<Imported, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc = ::gltf::Gltf::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    for b in doc.buffers() {
        let data = match b.source() {
            ::gltf::buffer::Source::Bin => doc.blob.clone().ok_or("the .glb has no binary chunk")?,
            ::gltf::buffer::Source::Uri(uri) => {
                if let Some(rest) = uri.strip_prefix("data:") {
                    let (_, b64) = rest.split_once(";base64,").ok_or("data: URI is not base64")?;
                    base64(b64)?
                } else {
                    let p = base.join(percent_decode(uri));
                    std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?
                }
            }
        };
        if data.len() < b.length() {
            return Err(format!("buffer {} is shorter than the glTF says", b.index()));
        }
        buffers.push(data);
    }

    // World matrix of every node.
    let n_nodes = doc.nodes().len();
    let mut parent = vec![None; n_nodes];
    for n in doc.nodes() {
        for c in n.children() {
            parent[c.index()] = Some(n.index());
        }
    }
    let local: Vec<Mat4> = doc.nodes().map(|n| n.transform().matrix()).collect();
    let mut world: Vec<Option<Mat4>> = vec![None; n_nodes];
    fn world_of(i: usize, parent: &[Option<usize>], local: &[Mat4], world: &mut Vec<Option<Mat4>>, depth: usize) -> Mat4 {
        if let Some(m) = world[i] {
            return m;
        }
        let m = match parent[i] {
            Some(p) if depth < 256 => mul(&world_of(p, parent, local, world, depth + 1), &local[i]),
            _ => local[i],
        };
        world[i] = Some(m);
        m
    }
    let worlds: Vec<Mat4> = (0..n_nodes).map(|i| world_of(i, &parent, &local, &mut world, 0)).collect();

    // Material -> (picture, palette).
    let find_tex = |id: u64| textures.iter().find(|t| t.id == id).map(|t| (t.pix as u8, t.palette as u8));
    let mut notes = Vec::new();
    let mut mat_tex: HashMap<Option<usize>, (u8, u8)> = HashMap::new();
    for m in doc.materials() {
        let mut ids = Vec::new();
        if let Some(n) = m.name() {
            ids.extend(texture_id(n));
        }
        if let Some(t) = m.pbr_metallic_roughness().base_color_texture() {
            let img = t.texture().source();
            if let Some(n) = img.name() {
                ids.extend(texture_id(n));
            }
            if let ::gltf::image::Source::Uri { uri, .. } = img.source() {
                ids.extend(texture_id(&percent_decode(uri)));
            }
        }
        match ids.iter().find_map(|&id| find_tex(id)) {
            Some(t) => {
                mat_tex.insert(m.index(), t);
            }
            None => {
                return Err(format!(
                    "material \"{}\" does not use one of this model's textures. Name the material (or its image) after one of the model's texture ids, like the export does; to repaint a texture use a texture pack.",
                    m.name().unwrap_or("?")
                ))
            }
        }
    }

    let mut parts: HashMap<usize, PartTris> = HashMap::new();
    for node in doc.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let Some(pn) = node.name().and_then(part_number).or_else(|| mesh.name().and_then(part_number)) else {
            notes.push(format!("mesh \"{}\" is not named partNN: skipped", node.name().or(mesh.name()).unwrap_or("?")));
            continue;
        };
        // Joint matrices (bind pose): world(joint) * inverse bind.
        let skin = node.skin();
        let mut skin_mats: Vec<(Mat4, Option<usize>)> = Vec::new();
        if let Some(s) = &skin {
            let r = s.reader(|b| buffers.get(b.index()).map(|d| &d[..]));
            let ibm: Vec<Mat4> = r.read_inverse_bind_matrices().map(|i| i.collect()).unwrap_or_default();
            for (k, j) in s.joints().enumerate() {
                let inv = ibm.get(k).copied().unwrap_or(IDENTITY);
                let game = j.name().and_then(joint_number).filter(|&g| g < joints);
                skin_mats.push((mul(&worlds[j.index()], &inv), game));
            }
        }
        let tris = parts.entry(pn).or_default();
        for prim in mesh.primitives() {
            if prim.mode() != ::gltf::mesh::Mode::Triangles {
                notes.push(format!("part{pn:02}: a primitive is not triangles: skipped"));
                continue;
            }
            let tex = *mat_tex.get(&prim.material().index()).ok_or_else(|| format!("part{pn:02}: a primitive has no material (it needs one of the model's textures)"))?;
            let r = prim.reader(|b| buffers.get(b.index()).map(|d| &d[..]));
            let pos: Vec<[f32; 3]> = r.read_positions().ok_or(format!("part{pn:02}: no positions"))?.collect();
            let nrm: Option<Vec<[f32; 3]>> = r.read_normals().map(|i| i.collect());
            let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|i| i.into_f32().collect()).unwrap_or_else(|| vec![[0.0; 2]; pos.len()]);
            let col: Option<Vec<[f32; 4]>> = r.read_colors(0).map(|i| i.into_rgba_f32().collect());
            let jnt: Option<Vec<[u16; 4]>> = r.read_joints(0).map(|i| i.into_u16().collect());
            let wgt: Option<Vec<[f32; 4]>> = r.read_weights(0).map(|i| i.into_f32().collect());
            let idx: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..pos.len() as u32).collect(),
            };
            let skinned = !skin_mats.is_empty() && jnt.is_some() && wgt.is_some();
            let mut verts = Vec::with_capacity(pos.len());
            for i in 0..pos.len() {
                let n = nrm.as_ref().and_then(|n| n.get(i).copied());
                let (m, sk) = if skinned {
                    let (j, w) = (jnt.as_ref().unwrap()[i], wgt.as_ref().unwrap()[i]);
                    let mut m = [[0.0f32; 4]; 4];
                    let mut game: Vec<(u16, f32)> = Vec::new();
                    let total: f32 = w.iter().sum();
                    for k in 0..4 {
                        if w[k] <= 0.0 {
                            continue;
                        }
                        let Some((jm, g)) = skin_mats.get(usize::from(j[k])) else {
                            return Err(format!("part{pn:02}: a vertex uses joint {} that the skin does not have", j[k]));
                        };
                        let f = w[k] / total.max(1e-12);
                        for c in 0..4 {
                            for rr in 0..4 {
                                m[c][rr] += jm[c][rr] * f;
                            }
                        }
                        let g = g.ok_or_else(|| format!("part{pn:02}: a vertex is weighted to a bone that is not one of the game's joints (jointNN). The skeleton cannot change."))?;
                        match game.iter_mut().find(|x| x.0 == g as u16) {
                            Some(x) => x.1 += f,
                            None => game.push((g as u16, f)),
                        }
                    }
                    if game.is_empty() {
                        (worlds[node.index()], None)
                    } else {
                        game.sort_by(|a, b| b.1.total_cmp(&a.1));
                        let (a, b) = (game[0], game.get(1).copied().unwrap_or((0, 0.0)));
                        let s = a.1 + b.1;
                        (m, Some(([a.0, b.0], [a.1 / s, b.1 / s])))
                    }
                } else {
                    (worlds[node.index()], None)
                };
                verts.push(Vert {
                    pos: point(&m, pos[i]),
                    normal: n.map(|n| normalize(dir(&m, n))).unwrap_or([0.0; 3]),
                    uv: uv[i],
                    color: col.as_ref().and_then(|c| c.get(i).copied()).unwrap_or([1.0; 4]),
                    skin: sk,
                });
            }
            let list = tris.entry(tex).or_default();
            for t in idx.chunks_exact(3) {
                let (Some(&a), Some(&b), Some(&c)) = (verts.get(t[0] as usize), verts.get(t[1] as usize), verts.get(t[2] as usize)) else {
                    return Err(format!("part{pn:02}: index out of range"));
                };
                let mut tri = [a, b, c];
                // Missing normals: the face's.
                let f = normalize(cross(sub3(b.pos, a.pos), sub3(c.pos, a.pos)));
                for v in &mut tri {
                    if v.normal == [0.0; 3] {
                        v.normal = f;
                    }
                }
                list.push(tri);
            }
        }
    }
    Ok(Imported { parts, notes })
}

/// One vertex in strip order: the vertex, whether it does not close a
/// triangle, and the winding bit of the triangle it closes.
type StripVert = (Vert, bool, bool);

/// Triangles as strips (greedy). Each closing vertex carries whether its
/// strip triangle (i-2, i-1, i) keeps the glTF triangle's winding (the
/// games' back-face bit: set = counter-clockwise front).
fn stripify(tris: &[[Vert; 3]]) -> Vec<StripVert> {
    // Shared vertices by exact value.
    let mut ids: HashMap<Vec<u32>, u32> = HashMap::new();
    let mut verts: Vec<Vert> = Vec::new();
    let mut t3: Vec<[u32; 3]> = Vec::with_capacity(tris.len());
    for t in tris {
        let mut o = [0u32; 3];
        for (k, v) in t.iter().enumerate() {
            let key = v.key();
            o[k] = *ids.entry(key).or_insert_with(|| {
                verts.push(*v);
                verts.len() as u32 - 1
            });
        }
        if o[0] != o[1] && o[1] != o[2] && o[0] != o[2] {
            t3.push(o);
        }
    }
    let mut by_edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    let ek = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
    for (i, t) in t3.iter().enumerate() {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            by_edge.entry(ek(a, b)).or_default().push(i);
        }
    }
    let mut used = vec![false; t3.len()];
    let mut out: Vec<StripVert> = Vec::with_capacity(t3.len() * 2);
    // Does (x, y, z) keep the winding of triangle t?
    let same_winding = |t: &[u32; 3], x: u32, y: u32| {
        let i = t.iter().position(|&v| v == x).unwrap();
        t[(i + 1) % 3] == y
    };
    // Start from triangles with few neighbours (strip ends), and from the
    // rotation that gives the longest strip.
    let neighbours = |i: usize| -> usize {
        let t = t3[i];
        [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].iter().map(|&(a, b)| by_edge[&ek(a, b)].len() - 1).sum()
    };
    let mut order: Vec<usize> = (0..t3.len()).collect();
    order.sort_by_key(|&i| neighbours(i));
    let walk = |used: &mut Vec<bool>, x0: u32, y0: u32, commit: bool| -> Vec<(u32, usize)> {
        let (mut x, mut y) = (x0, y0);
        let mut got = Vec::new();
        loop {
            let Some(next) = by_edge.get(&ek(x, y)).and_then(|l| {
                l.iter().copied().filter(|&i| !used[i] && !got.iter().any(|g: &(u32, usize)| g.1 == i)).min_by_key(|&i| neighbours(i))
            }) else {
                break;
            };
            let z = *t3[next].iter().find(|&&v| v != x && v != y).unwrap();
            got.push((z, next));
            (x, y) = (y, z);
        }
        if commit {
            for g in &got {
                used[g.1] = true;
            }
        }
        got
    };
    for start in order {
        if used[start] {
            continue;
        }
        used[start] = true;
        let t0 = t3[start];
        let t = [[t0[0], t0[1], t0[2]], [t0[1], t0[2], t0[0]], [t0[2], t0[0], t0[1]]]
            .into_iter()
            .max_by_key(|r| walk(&mut used, r[1], r[2], false).len())
            .unwrap_or(t0);
        out.push((verts[t[0] as usize], true, false));
        out.push((verts[t[1] as usize], true, false));
        out.push((verts[t[2] as usize], false, true));
        let (mut x, mut y) = (t[1], t[2]);
        for (z, ti) in walk(&mut used, t[1], t[2], true) {
            out.push((verts[z as usize], false, same_winding(&t3[ti], x, y)));
            (x, y) = (y, z);
        }
    }
    out
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

fn align16(b: &mut Vec<u8>) {
    while b.len() % 16 != 0 {
        b.push(0);
    }
}

fn put_f32s(b: &mut Vec<u8>, v: &[f32]) {
    for f in v {
        b.extend_from_slice(&f.to_le_bytes());
    }
}

fn uv16(x: f32) -> u16 {
    (x * 4096.0).round().clamp(0.0, 65535.0) as u16
}

/// Room in the model file: spans the replaced parts no longer use (reused
/// first, so the file grows as little as possible), then the end.
#[derive(Default)]
struct Space {
    free: Vec<(usize, usize)>,
}

impl Space {
    /// Frees `[start, start + len)`, zeroed.
    fn release(&mut self, out: &mut [u8], start: usize, len: usize) {
        if len == 0 || start + len > out.len() {
            return;
        }
        out[start..start + len].fill(0);
        self.free.push((start, start + len));
        self.free.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (a, b) in self.free.drain(..) {
            match merged.last_mut() {
                Some(l) if a <= l.1 => l.1 = l.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        self.free = merged;
    }

    /// Puts `data` 16-byte aligned somewhere; returns its offset.
    fn place(&mut self, out: &mut Vec<u8>, data: &[u8]) -> usize {
        for k in 0..self.free.len() {
            let (a, b) = self.free[k];
            let s = a.div_ceil(16) * 16;
            if s + data.len() <= b {
                out[s..s + data.len()].copy_from_slice(data);
                let mut rest = Vec::new();
                if a < s {
                    rest.push((a, s));
                }
                if s + data.len() < b {
                    rest.push((s + data.len(), b));
                }
                self.free.splice(k..k + 1, rest);
                return s;
            }
        }
        align16(out);
        let s = out.len();
        out.extend_from_slice(data);
        s
    }
}

/// Byte spans a group's data takes (format 0 or 1), shapes included.
fn group_spans(model: &[u8], e: usize, format: u8) -> Vec<(usize, usize)> {
    let n = usize::from(u16_at(model, e));
    let mut v = Vec::new();
    let ptr = |o: usize| u32_at(model, e + o) as usize;
    if format == 0 {
        v.extend([(ptr(4), n * 12), (ptr(8), n * 12), (ptr(0xc), n * 4), (ptr(0x10), n * 2), (ptr(0x14), n * 2)]);
        let list = ptr(0x18);
        if list >= 16 && list < model.len() {
            let count = u32_at(model, list - 8) as usize;
            if count <= 256 {
                v.push((list - 16, 16 + count * 4));
                for k in 0..count {
                    v.push((u32_at(model, list + k * 4) as usize, n * 12));
                }
            }
        }
    } else {
        let b = n.div_ceil(20);
        v.extend([(ptr(4), b * 0xf0), (ptr(0xc), b * 0x50), (ptr(0x10), b * 0x50)]);
        if ptr(8) != 0 {
            v.push((ptr(8), b * 0xf0));
        }
    }
    v.retain(|&(a, l)| a != 0 && a + l <= model.len());
    v
}

/// A part's shape (morph) offsets, by original vertex.
struct Shapes {
    /// The 16 bytes before each group's pointer list (count at +8).
    head: [u8; 16],
    count: usize,
    pos: Vec<[f32; 3]>,
    /// `offsets[vertex][shape]`.
    offsets: Vec<Vec<[f32; 3]>>,
    grid: HashMap<[i32; 3], Vec<u32>>,
    cell: f32,
}

impl Shapes {
    fn read(model: &[u8], gt: usize, gn: usize) -> Option<Shapes> {
        let mut sh: Option<Shapes> = None;
        for g in 0..gn {
            let e = gt + g * 0x1c;
            let list = u32_at(model, e + 0x18) as usize;
            if list < 16 {
                continue;
            }
            let count = u32_at(model, list - 8) as usize;
            if count == 0 || count > 256 {
                continue;
            }
            let s = sh.get_or_insert_with(|| Shapes {
                head: model[list - 16..list].try_into().unwrap(),
                count,
                pos: Vec::new(),
                offsets: Vec::new(),
                grid: HashMap::new(),
                cell: 1.0,
            });
            if s.count != count {
                continue;
            }
            let (n, vert) = (usize::from(u16_at(model, e)), u32_at(model, e + 4) as usize);
            for i in 0..n {
                let f = |o: usize| f32::from_le_bytes(model[o..o + 4].try_into().unwrap());
                s.pos.push([f(vert + i * 12), f(vert + i * 12 + 4), f(vert + i * 12 + 8)]);
                s.offsets.push(
                    (0..count)
                        .map(|k| {
                            let d = u32_at(model, list + k * 4) as usize + i * 12;
                            [f(d), f(d + 4), f(d + 8)]
                        })
                        .collect(),
                );
            }
        }
        let mut s = sh?;
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &s.pos {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        let ext = (0..3).map(|a| hi[a] - lo[a]).fold(0.0f32, f32::max);
        s.cell = (ext / 32.0).max(1e-3);
        for (i, p) in s.pos.iter().enumerate() {
            s.grid.entry(s.cell_of(*p)).or_default().push(i as u32);
        }
        Some(s)
    }

    fn cell_of(&self, p: [f32; 3]) -> [i32; 3] {
        p.map(|x| (x / self.cell).floor() as i32)
    }

    fn nearest(&self, p: [f32; 3]) -> usize {
        let c = self.cell_of(p);
        let mut best = (f32::MAX, 0usize);
        for r in 0..64i32 {
            for dx in -r..=r {
                for dy in -r..=r {
                    for dz in -r..=r {
                        if dx.abs().max(dy.abs()).max(dz.abs()) != r {
                            continue;
                        }
                        if let Some(l) = self.grid.get(&[c[0] + dx, c[1] + dy, c[2] + dz]) {
                            for &i in l {
                                let d = sub3(self.pos[i as usize], p);
                                let d = dot(d, d);
                                if d < best.0 {
                                    best = (d, i as usize);
                                }
                            }
                        }
                    }
                }
            }
            // Anything in ring r+1 is at least r cells away.
            if best.0 < (r as f32 * self.cell).powi(2) {
                break;
            }
        }
        if best.0 == f32::MAX {
            for (i, q) in self.pos.iter().enumerate() {
                let d = sub3(*q, p);
                if dot(d, d) < best.0 {
                    best = (dot(d, d), i);
                }
            }
        }
        best.1
    }

    /// Places a group's shape list for `strip`; returns the list's offset.
    fn write(&self, out: &mut Vec<u8>, space: &mut Space, strip: &[StripVert]) -> usize {
        let near: Vec<usize> = strip.iter().map(|v| self.nearest(v.0.pos)).collect();
        let mut block = self.head.to_vec();
        for k in 0..self.count {
            let mut arr = Vec::with_capacity(near.len() * 12);
            for &i in &near {
                put_f32s(&mut arr, &self.offsets[i][k]);
            }
            let at = space.place(out, &arr);
            block.extend_from_slice(&(at as u32).to_le_bytes());
        }
        space.place(out, &block) + 16
    }
}

/// Rebuilds a model file (`model`, the `LINK` part's decompressed bytes)
/// with the parts the glTF at `gltf_path` has. `texture` is the model's
/// texture file (`OIM3`), for the material -> texture mapping.
pub fn rebuild(model: &[u8], texture: Option<&[u8]>, gltf_path: &Path) -> Result<(Vec<u8>, Report), String> {
    let parsed = crate::model::parse(model).ok_or("not a model file")?;
    let textures = texture.map(oim::decode).unwrap_or_default();
    let imp = load_gltf(gltf_path, &textures, parsed.joints.len())?;
    let mut rep = Report { notes: imp.notes, ..Default::default() };
    let parts_num = usize::from(u16_at(model, 0));
    let format = model[0x10 + 0x1a];
    let mut out = model.to_vec();
    let mut keys: Vec<usize> = imp.parts.keys().copied().collect();
    keys.sort_unstable();
    // Parts that will be replaced (the loop below says why others are not),
    // and the room their old data leaves.
    let part_groups = |pn: usize| -> (usize, usize) {
        let p = 0x10 + pn * 0x50;
        (u32_at(model, p + 0x20) as usize, usize::from(model[p + 0x24]))
    };
    let replaced: Vec<usize> = keys
        .iter()
        .copied()
        .filter(|&pn| {
            if pn >= parts_num || imp.parts[&pn].values().all(Vec::is_empty) {
                return false;
            }
            let (gt, gn) = part_groups(pn);
            gn > 0 && !(format == 1 && ((0..gn).any(|g| u32_at(model, gt + g * 0x1c + 0x18) != 0) || model[0x10 + pn * 0x50 + 0x39] != 0))
        })
        .collect();
    let mut space = Space::default();
    {
        let spans_of = |pn: usize| -> Vec<(usize, usize)> {
            let (gt, gn) = part_groups(pn);
            let mut v = vec![(gt, gn * 0x1c)];
            for g in 0..gn {
                v.extend(group_spans(model, gt + g * 0x1c, format));
            }
            v
        };
        let kept: Vec<(usize, usize)> = (0..parts_num).filter(|p| !replaced.contains(p)).flat_map(spans_of).collect();
        for &pn in &replaced {
            for (a, l) in spans_of(pn) {
                if !kept.iter().any(|&(b, m)| a < b + m && b < a + l) {
                    space.release(&mut out, a, l);
                }
            }
        }
    }
    for pn in keys {
        let tris = &imp.parts[&pn];
        if pn >= parts_num {
            rep.notes.push(format!("part{pn:02}: the model has only {parts_num} parts: skipped"));
            continue;
        }
        let p = 0x10 + pn * 0x50;
        let gt = u32_at(model, p + 0x20) as usize;
        let gn = usize::from(model[p + 0x24]);
        if gn == 0 {
            rep.notes.push(format!("part{pn:02}: has no geometry in the game file: kept"));
            continue;
        }
        if format == 1 && ((0..gn).any(|g| u32_at(model, gt + g * 0x1c + 0x18) != 0) || model[p + 0x39] != 0) {
            rep.notes.push(format!("part{pn:02}: has shape animation: kept as it was"));
            continue;
        }
        // Shapes (morphs, e.g. faces): per group, a list of per-vertex
        // offsets. New vertices take the offsets of the nearest original
        // vertex (exact for vertices left where they were).
        let shapes = if format == 0 { Shapes::read(model, gt, gn) } else { None };
        // The part's original binding, for vertices the glTF does not skin:
        // the most common (mat a, mat b, weights) of its vertices.
        let mut rigid: HashMap<(u8, u8, u16), usize> = HashMap::new();
        // Original prelit colours (levels) by position + uv: COLOR_0 can
        // only hold up to 1.0 (128), the game goes to 2.0.
        let mut orig_col: HashMap<[u32; 5], Vec<[u8; 3]>> = HashMap::new();
        for g in 0..gn {
            let e = gt + g * 0x1c;
            let n = usize::from(u16_at(model, e));
            if format == 0 {
                let (mat, matw) = (u32_at(model, e + 0x10) as usize, u32_at(model, e + 0x14) as usize);
                for i in 0..n {
                    let h = u16_at(model, matw + i * 2) & 0x3ff;
                    *rigid.entry((model[mat + i * 2], model[mat + i * 2 + 1], h)).or_default() += 1;
                }
            } else {
                let (vert, tex, rgbf) = (u32_at(model, e + 4) as usize, u32_at(model, e + 0xc) as usize, u32_at(model, e + 0x10) as usize);
                for i in 0..n {
                    let (bi, k) = (i / 20, i % 20);
                    let v = vert + bi * 0xf0 + k * 12;
                    let t = tex + bi * 0x50 + k * 4;
                    let c = rgbf + bi * 0x50 + k * 4;
                    let key = [u32_at(model, v), u32_at(model, v + 4), u32_at(model, v + 8), u32::from(u16_at(model, t)), u32::from(u16_at(model, t + 2))];
                    orig_col.entry(key).or_default().push([model[c], model[c + 1], model[c + 2]]);
                }
            }
        }
        let rigid = rigid.into_iter().max_by_key(|x| x.1).map(|x| x.0).unwrap_or((0, 0, 31));
        let template: Vec<u8> = model[gt..gt + 0x1c].to_vec();

        // Group per texture, in a stable order.
        let mut texs: Vec<(u8, u8)> = tris.keys().copied().filter(|k| !tris[k].is_empty()).collect();
        texs.sort_unstable();
        if texs.is_empty() {
            rep.notes.push(format!("part{pn:02}: no triangles in the glTF: kept as it was (to hide a part, scale it to nothing)"));
            continue;
        }
        if texs.len() > 255 {
            return Err(format!("part{pn:02}: more than 255 textures"));
        }
        let mut groups: Vec<[u8; 0x1c]> = Vec::new();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        let mut all_pos: Vec<[f32; 3]> = Vec::new();
        let (mut tri_count, mut vert_count) = (0, 0);
        for tex in texs {
            // UVs: the game stores 0..16 (u16 / 4096) and repeats the
            // texture, so move each triangle by whole repeats into range.
            let mut list: Vec<[Vert; 3]> = tris[&tex].clone();
            for t in &mut list {
                for a in 0..2 {
                    let min = t.iter().map(|v| v.uv[a]).fold(f32::MAX, f32::min);
                    let max = t.iter().map(|v| v.uv[a]).fold(f32::MIN, f32::max);
                    if min < 0.0 || max > 15.99 {
                        let s = min.floor();
                        for v in t.iter_mut() {
                            v.uv[a] -= s;
                        }
                    }
                }
            }
            tri_count += list.len();
            let strip = stripify(&list);
            if strip.len() > 65535 {
                return Err(format!("part{pn:02}: more than 65535 strip vertices for one texture; split the part"));
            }
            let n = strip.len();
            vert_count += n;
            for (v, _, _) in &strip {
                for a in 0..3 {
                    lo[a] = lo[a].min(v.pos[a]);
                    hi[a] = hi[a].max(v.pos[a]);
                }
                all_pos.push(v.pos);
            }
            let mut e = [0u8; 0x1c];
            e.copy_from_slice(&template);
            e[0..2].copy_from_slice(&(n as u16).to_le_bytes());
            e[2] = tex.0;
            e[3] = tex.1;
            e[0x14..0x1c].fill(0);
            let mut set = |o: usize, at: usize| e[o..o + 4].copy_from_slice(&(at as u32).to_le_bytes());
            if format == 0 {
                let mut pos = Vec::with_capacity(n * 12);
                put_f32s(&mut pos, &strip.iter().flat_map(|v| v.0.pos).collect::<Vec<_>>());
                let mut nrm = Vec::with_capacity(n * 12);
                put_f32s(&mut nrm, &strip.iter().flat_map(|v| v.0.normal).collect::<Vec<_>>());
                let mut uvs = Vec::with_capacity(n * 4);
                for (v, _, _) in &strip {
                    uvs.extend_from_slice(&uv16(v.uv[0]).to_le_bytes());
                    uvs.extend_from_slice(&uv16(v.uv[1]).to_le_bytes());
                }
                let mut mats = Vec::with_capacity(n * 2);
                let mut hs = Vec::with_capacity(n * 2);
                for (v, nokick, ccw) in &strip {
                    let (ma, mb, w) = match v.skin {
                        Some((j, w)) => {
                            let wa = (w[0] * 31.0).round().clamp(0.0, 31.0) as u16;
                            if wa >= 31 || j[0] == j[1] {
                                ((j[0] * 4) as u8, 0u8, 31u16)
                            } else if wa == 0 {
                                ((j[1] * 4) as u8, 0u8, 31u16)
                            } else if j[1] == 0 {
                                // mat b = 0 means "no blend": put joint 0 first.
                                (0u8, (j[0] * 4) as u8, (31 - wa) | (wa << 5))
                            } else {
                                ((j[0] * 4) as u8, (j[1] * 4) as u8, wa | ((31 - wa) << 5))
                            }
                        }
                        None => (rigid.0, rigid.1, rigid.2 & 0x3ff),
                    };
                    mats.push(ma);
                    mats.push(mb);
                    let h = (w & 0x3ff) | if *ccw { 0x400 } else { 0 } | if *nokick { 0x800 } else { 0 };
                    hs.extend_from_slice(&h.to_le_bytes());
                }
                set(4, space.place(&mut out, &pos));
                set(8, space.place(&mut out, &nrm));
                set(0xc, space.place(&mut out, &uvs));
                set(0x10, space.place(&mut out, &mats));
                set(0x14, space.place(&mut out, &hs));
                if let Some(sh) = &shapes {
                    let at = sh.write(&mut out, &mut space, &strip);
                    set(0x18, at);
                }
            } else {
                // Levels: 20-vertex batches, positions/normals 0xf0 apart,
                // UVs and colours 0x50 apart.
                let batches = n.div_ceil(20);
                let mut posb = vec![0u8; batches * 0xf0];
                let mut nrmb = vec![0u8; batches * 0xf0];
                let mut texb = vec![0u8; batches * 0x50];
                let mut colb = vec![0u8; batches * 0x50];
                for (i, (v, nokick, ccw)) in strip.iter().enumerate() {
                    let (bi, k) = (i / 20, i % 20);
                    for a in 0..3 {
                        posb[bi * 0xf0 + k * 12 + a * 4..][..4].copy_from_slice(&v.pos[a].to_le_bytes());
                        nrmb[bi * 0xf0 + k * 12 + a * 4..][..4].copy_from_slice(&v.normal[a].to_le_bytes());
                    }
                    let (u, w) = (uv16(v.uv[0]), uv16(v.uv[1]));
                    texb[bi * 0x50 + k * 4..][..2].copy_from_slice(&u.to_le_bytes());
                    texb[bi * 0x50 + k * 4 + 2..][..2].copy_from_slice(&w.to_le_bytes());
                    let key = [v.pos[0].to_bits(), v.pos[1].to_bits(), v.pos[2].to_bits(), u32::from(u), u32::from(w)];
                    let byte = |c: f32| (c * 128.0).round().clamp(0.0, 255.0) as u8;
                    let mut rgb = [byte(v.color[0]), byte(v.color[1]), byte(v.color[2])];
                    // Unchanged vertex: bring back channels the glTF
                    // clamped to 1.0 (128).
                    if rgb.contains(&128) {
                        let fits = |o: &[u8; 3]| (0..3).all(|a| if rgb[a] == 128 { o[a] >= 128 } else { o[a] == rgb[a] });
                        if let Some(o) = orig_col.get(&key).and_then(|l| l.iter().find(|o| fits(o))) {
                            rgb = *o;
                        }
                    }
                    let c = bi * 0x50 + k * 4;
                    colb[c..c + 3].copy_from_slice(&rgb);
                    colb[c + 3] = u8::from(*ccw) | if *nokick { 2 } else { 0 };
                }
                set(4, space.place(&mut out, &posb));
                set(8, space.place(&mut out, &nrmb));
                set(0xc, space.place(&mut out, &texb));
                set(0x10, space.place(&mut out, &colb));
            }
            groups.push(e);
        }
        // New group table, then the part points at it.
        let table = space.place(&mut out, &groups.concat());
        out[p + 0x20..p + 0x24].copy_from_slice(&(table as u32).to_le_bytes());
        out[p + 0x24] = groups.len() as u8;
        // Bounding sphere (model space, used for culling).
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let r = all_pos.iter().map(|q| dot(sub3(*q, c), sub3(*q, c)).sqrt()).fold(0.0f32, f32::max);
        for (a, v) in [c[0], c[1], c[2], r].iter().enumerate() {
            out[p + a * 4..p + a * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        rep.parts.push((pn, tri_count, vert_count));
    }
    align16(&mut out);
    Ok((out, rep))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32) -> Vert {
        Vert { pos: [x, y, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.0; 2], color: [1.0; 4], skin: None }
    }

    #[test]
    fn names() {
        assert_eq!(part_number("part07.001"), Some(7));
        assert_eq!(joint_number("joint12"), Some(12));
        assert_eq!(texture_id("1234567890abcdef.png"), Some(0x1234_5678_90ab_cdef));
        assert_eq!(texture_id("1234567890abcdef.002"), Some(0x1234_5678_90ab_cdef));
        assert_eq!(base64("aGVsbG8=").unwrap(), b"hello");
    }

    #[test]
    fn strips_keep_every_triangle_and_winding() {
        // A quad (two triangles sharing an edge) and a lone triangle.
        let q = [[v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0)], [v(0.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)], [v(5.0, 5.0), v(6.0, 5.0), v(5.0, 6.0)]];
        let s = stripify(&q);
        let mut got = Vec::new();
        for i in 2..s.len() {
            if s[i].1 {
                continue;
            }
            let (a, b, c) = (s[i - 2].0.pos, s[i - 1].0.pos, s[i].0.pos);
            // Wound as the bit says: ccw bit set -> as is, else reversed.
            let t = if s[i].2 { [a, b, c] } else { [a, c, b] };
            let n = cross(sub3(t[1], t[0]), sub3(t[2], t[0]));
            assert!(n[2] > 0.0, "triangle {i} lost its winding");
            got.push(t);
        }
        assert_eq!(got.len(), 3);
        assert_eq!(s.len(), 4 + 3, "the quad is one 4-vertex strip");
    }
}
