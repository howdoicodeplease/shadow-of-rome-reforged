//! Universal humanoid import: any rigged humanoid model (glTF, GLB or VRM:
//! Mixamo, Unreal mannequin, VRoid/VRM, Rigify, MakeHuman, ...) becomes a
//! character "look" mod that draws it in place of Agrippa or Octavianus.
//!
//! The game keeps its own skeleton, animations, hits and collisions: the
//! model is fitted onto the game's joints and only the picture changes
//! (renderer only, like the detailed models). What it does:
//!
//! 1. Finds the model's humanoid bones: VRM's own bone list, else bone
//!    names (`mixamorig:LeftForeArm`, `upperarm_l`, `DEF-forearm.L`, ...),
//!    else the skeleton's shape (lowest leaves are feet, widest are hands).
//! 2. Poses it into the game's bind pose (T-pose) and fits every limb
//!    segment's length to the game's joints, so the game's animations bend
//!    it at the right places; skin weights go to the matching game joints
//!    (two per vertex, as the game blends).
//! 3. Bakes its textures (and plain material colours) into one atlas,
//!    which replaces the original model's texture while the look is on.
//! 4. Writes the mod: `hd-models` (editable glTF exports, one per outfit),
//!    `hd-meshes` (what the renderer draws), `textures` (the atlas under
//!    each outfit's texture id) and `mod.toml` with a `[look]` table.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::model::{Model, Prim};
use crate::{gltf as gw, hdmesh, model, models, oim, pack, swap};

type Mat4 = [[f32; 4]; 4];
type V3 = [f32; 3];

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
fn point(m: &Mat4, p: V3) -> V3 {
    let mut o = [0.0; 3];
    for (r, v) in o.iter_mut().enumerate() {
        *v = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    }
    o
}
fn dirm(m: &Mat4, p: V3) -> V3 {
    let mut o = [0.0; 3];
    for (r, v) in o.iter_mut().enumerate() {
        *v = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2];
    }
    o
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-9 && l.is_finite() {
        scale(a, 1.0 / l)
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// 3x3 rotation, rows.
type Rot = [[f32; 3]; 3];
const ROT_I: Rot = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
fn rot_apply(r: &Rot, v: V3) -> V3 {
    [dot(r[0], v), dot(r[1], v), dot(r[2], v)]
}
/// The smallest rotation taking direction `a` to direction `b`.
fn rot_between(a: V3, b: V3) -> Rot {
    let (a, b) = (norm(a), norm(b));
    let c = dot(a, b);
    let v = cross(a, b);
    if c < -0.9999 {
        // Opposite: half turn about any axis at right angles to a.
        let ax = norm(if a[0].abs() < 0.9 { cross(a, [1.0, 0.0, 0.0]) } else { cross(a, [0.0, 1.0, 0.0]) });
        let mut r = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                r[i][j] = 2.0 * ax[i] * ax[j] - if i == j { 1.0 } else { 0.0 };
            }
        }
        return r;
    }
    let k = 1.0 / (1.0 + c);
    [
        [v[0] * v[0] * k + c, v[0] * v[1] * k - v[2], v[0] * v[2] * k + v[1]],
        [v[1] * v[0] * k + v[2], v[1] * v[1] * k + c, v[1] * v[2] * k - v[0]],
        [v[2] * v[0] * k - v[1], v[2] * v[1] * k + v[0], v[2] * v[2] * k + c],
    ]
}

/// Which side of the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    L,
    R,
}

/// A humanoid bone the importer fits to a game joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Hips,
    Spine,
    Chest,
    Neck,
    Head,
    Shoulder(Side),
    UpperArm(Side),
    LowerArm(Side),
    Hand(Side),
    UpperLeg(Side),
    LowerLeg(Side),
    Foot(Side),
}

impl Slot {
    fn all() -> Vec<Slot> {
        let mut v = vec![Slot::Hips, Slot::Spine, Slot::Chest, Slot::Neck, Slot::Head];
        for s in [Side::L, Side::R] {
            v.extend([Slot::Shoulder(s), Slot::UpperArm(s), Slot::LowerArm(s), Slot::Hand(s), Slot::UpperLeg(s), Slot::LowerLeg(s), Slot::Foot(s)]);
        }
        v
    }
    /// The slots a model must have.
    fn required() -> Vec<Slot> {
        let mut v = vec![Slot::Hips, Slot::Head];
        for s in [Side::L, Side::R] {
            v.extend([Slot::UpperArm(s), Slot::LowerArm(s), Slot::Hand(s), Slot::UpperLeg(s), Slot::LowerLeg(s), Slot::Foot(s)]);
        }
        v
    }
    /// The next slot down the chain (whose position sets this bone's
    /// direction and length).
    fn child(self) -> Option<Slot> {
        Some(match self {
            Slot::Spine => Slot::Chest,
            Slot::Chest => Slot::Neck,
            Slot::Neck => Slot::Head,
            Slot::Shoulder(s) => Slot::UpperArm(s),
            Slot::UpperArm(s) => Slot::LowerArm(s),
            Slot::LowerArm(s) => Slot::Hand(s),
            Slot::UpperLeg(s) => Slot::LowerLeg(s),
            Slot::LowerLeg(s) => Slot::Foot(s),
            _ => return None,
        })
    }
}

/// Words that mark a helper bone (twist, IK, fingers, ...), never a slot.
const HELPER: &[&str] = &[
    "twist", "roll", "aim", "sec", "ik", "pole", "end", "target", "thumb", "index", "middle", "ring", "pinky", "little", "finger", "eye", "jaw",
    "tongue", "hair", "breast", "bust", "skirt", "tip", "nub", "top", "ctrl", "mch", "org", "helper", "prop", "weapon", "cloth", "tail", "teeth",
];

/// A bone name in lower case words, with its side (`None` = middle).
fn words(name: &str) -> (Vec<String>, Option<Side>) {
    let mut s = name.to_string();
    // Prefixes such as `mixamorig:`, `Armature|`.
    if let Some(i) = s.rfind([':', '|']) {
        s = s[i + 1..].to_string();
    }
    // camelCase -> words.
    let mut spaced = String::new();
    let mut prev_lower = false;
    for ch in s.chars() {
        if ch.is_ascii_uppercase() && prev_lower {
            spaced.push(' ');
        }
        prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        spaced.push(ch.to_ascii_lowercase());
    }
    let mut w: Vec<String> = spaced.split(|c: char| !c.is_ascii_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_string).collect();
    // Glued digits (`spine1`, `bip01`) as their own word.
    let mut w2 = Vec::new();
    for x in w.drain(..) {
        let t = x.trim_end_matches(|c: char| c.is_ascii_digit());
        if !t.is_empty() && t.len() < x.len() {
            w2.push(t.to_string());
            w2.push(x[t.len()..].to_string());
        } else {
            w2.push(x);
        }
    }
    let mut side = None;
    let mut out = Vec::new();
    for x in w2 {
        match x.as_str() {
            "left" | "l" | "lft" => side = Some(Side::L),
            "right" | "r" | "rt" | "rgt" => side = Some(Side::R),
            "mixamorig" | "def" | "bip" | "j" | "jnt" | "joint" | "bone" | "b" | "c" | "cc" | "base" | "biped" => {}
            _ => {
                // `lhand`, `rupperarm` glued with the side.
                if (x.starts_with('l') || x.starts_with('r')) && x.len() > 3 {
                    let rest = &x[1..];
                    if ["hand", "arm", "upperarm", "forearm", "leg", "upleg", "thigh", "calf", "foot", "shoulder", "clavicle"].contains(&rest) {
                        side = Some(if x.starts_with('l') { Side::L } else { Side::R });
                        out.push(rest.to_string());
                        continue;
                    }
                }
                out.push(x)
            }
        }
    }
    (out, side)
}

/// The slot a bone name stands for (spine bones are sorted out later).
fn slot_of_name(name: &str) -> Option<Slot> {
    let (w, side) = words(name);
    if w.iter().any(|x| HELPER.contains(&x.as_str())) {
        return None;
    }
    let has = |k: &str| w.iter().any(|x| x == k);
    let j = w.join("");
    let sided = |f: fn(Side) -> Slot| side.map(f);
    if has("hips") || has("pelvis") || j == "hip" || j == "root" && false {
        return Some(Slot::Hips);
    }
    if has("neck") {
        return Some(Slot::Neck);
    }
    if j == "head" {
        return Some(Slot::Head);
    }
    if has("clavicle") || has("shoulder") || has("collar") || has("collarbone") {
        return sided(Slot::Shoulder);
    }
    if has("forearm") || j.contains("lowerarm") || j == "elbow" || (has("arm") && (has("lower") || has("fore"))) {
        return sided(Slot::LowerArm);
    }
    if j.contains("upperarm") || j == "arm" || (has("arm") && has("upper")) {
        return sided(Slot::UpperArm);
    }
    if has("hand") || has("wrist") {
        return sided(Slot::Hand);
    }
    if has("thigh") || j.contains("upleg") || j.contains("upperleg") || (has("leg") && has("upper")) {
        return sided(Slot::UpperLeg);
    }
    if has("calf") || has("shin") || has("knee") || j.contains("lowerleg") || j == "leg" || (has("leg") && has("lower")) {
        return sided(Slot::LowerLeg);
    }
    if has("foot") || has("ankle") {
        return sided(Slot::Foot);
    }
    None
}

fn is_spine_name(name: &str) -> bool {
    let (w, side) = words(name);
    side.is_none() && !w.iter().any(|x| HELPER.contains(&x.as_str())) && w.iter().any(|x| ["spine", "chest", "torso", "abdomen", "stomach", "waist"].contains(&x.as_str()))
}

/// An RGBA picture (sRGB, alpha 255 = opaque).
#[derive(Clone)]
struct Pic {
    w: u32,
    h: u32,
    px: Vec<[u8; 4]>,
}

impl Pic {
    fn at(&self, x: i64, y: i64) -> [u8; 4] {
        let x = x.clamp(0, self.w as i64 - 1) as usize;
        let y = y.clamp(0, self.h as i64 - 1) as usize;
        self.px[y * self.w as usize + x]
    }
    fn bilinear(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u * self.w as f32 - 0.5;
        let y = v * self.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let mut o = [0.0; 4];
        for (dx, dy, wt) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let p = self.at(x0 + dx, y0 + dy);
            for c in 0..4 {
                o[c] += f32::from(p[c]) * wt;
            }
        }
        o
    }
}

fn decode_image(bytes: &[u8]) -> Result<Pic, String> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut r = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; r.output_buffer_size().ok_or("png too large")?];
        let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let (w, h) = (info.width, info.height);
        let n = (w * h) as usize;
        let px: Vec<[u8; 4]> = match info.color_type {
            png::ColorType::Rgba => buf.chunks_exact(4).take(n).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
            png::ColorType::Rgb => buf.chunks_exact(3).take(n).map(|c| [c[0], c[1], c[2], 255]).collect(),
            png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).take(n).map(|c| [c[0], c[0], c[0], c[1]]).collect(),
            png::ColorType::Grayscale => buf.iter().take(n).map(|&c| [c, c, c, 255]).collect(),
            png::ColorType::Indexed => return Err("indexed png not expanded".into()),
        };
        return Ok(Pic { w, h, px });
    }
    if bytes.starts_with(&[0xff, 0xd8]) {
        let mut d = jpeg_decoder::Decoder::new(bytes);
        let data = d.decode().map_err(|e| format!("jpeg: {e}"))?;
        let info = d.info().ok_or("jpeg: no info")?;
        let (w, h) = (u32::from(info.width), u32::from(info.height));
        let px: Vec<[u8; 4]> = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => data.chunks_exact(3).map(|c| [c[0], c[1], c[2], 255]).collect(),
            jpeg_decoder::PixelFormat::L8 => data.iter().map(|&c| [c, c, c, 255]).collect(),
            jpeg_decoder::PixelFormat::L16 => data.chunks_exact(2).map(|c| [c[0], c[0], c[0], 255]).collect(),
            jpeg_decoder::PixelFormat::CMYK32 => data
                .chunks_exact(4)
                .map(|c| {
                    let k = 255 - u16::from(c[3]);
                    let f = |x: u8| ((255 - u16::from(x)) * k / 255) as u8;
                    [f(c[0]), f(c[1]), f(c[2]), 255]
                })
                .collect(),
        };
        return Ok(Pic { w, h, px });
    }
    Err("image is neither PNG nor JPEG (convert it in Blender)".into())
}

#[derive(Clone, Copy, PartialEq)]
enum Alpha {
    Opaque,
    Mask(f32),
    Blend,
}

#[derive(Clone)]
struct Mat {
    image: Option<usize>,
    tex_coord: u32,
    factor: [f32; 4],
    alpha: Alpha,
}

/// A vertex of the source model in the game's frame (Z up, facing -Y,
/// left = +X), bind pose, before fitting.
#[derive(Clone)]
struct SVert {
    pos: V3,
    nrm: V3,
    uv: [f32; 2],
    /// Source node, weight.
    w: Vec<(usize, f32)>,
}

struct Source {
    names: Vec<String>,
    parent: Vec<Option<usize>>,
    /// Bind-pose world position of each node, game frame.
    pos: Vec<V3>,
    /// Nodes that are bones (some skin's joint), parents included.
    bones: HashSet<usize>,
    verts: Vec<SVert>,
    tris: Vec<([u32; 3], usize)>,
    mats: Vec<Mat>,
    pics: Vec<Option<Pic>>,
    /// Bone slots VRM names (node per slot).
    vrm: HashMap<Slot, usize>,
    notes: Vec<String>,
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

/// The JSON chunk of a .glb/.vrm, or the whole .gltf.
fn json_of(bytes: &[u8]) -> Option<serde_json::Value> {
    if bytes.starts_with(b"glTF") && bytes.len() > 20 {
        let n = u32::from_le_bytes(bytes[12..16].try_into().ok()?) as usize;
        serde_json::from_slice(bytes.get(20..20 + n)?).ok()
    } else {
        serde_json::from_slice(bytes).ok()
    }
}

/// VRM 1.0 (`VRMC_vrm`) and 0.x (`VRM`) humanoid bone lists.
fn vrm_slots(j: &serde_json::Value) -> HashMap<Slot, usize> {
    let mut out = HashMap::new();
    let name_slot = |n: &str| -> Option<Slot> {
        Some(match n {
            "hips" => Slot::Hips,
            "spine" => Slot::Spine,
            "chest" => Slot::Chest,
            "neck" => Slot::Neck,
            "head" => Slot::Head,
            "leftShoulder" => Slot::Shoulder(Side::L),
            "rightShoulder" => Slot::Shoulder(Side::R),
            "leftUpperArm" => Slot::UpperArm(Side::L),
            "rightUpperArm" => Slot::UpperArm(Side::R),
            "leftLowerArm" => Slot::LowerArm(Side::L),
            "rightLowerArm" => Slot::LowerArm(Side::R),
            "leftHand" => Slot::Hand(Side::L),
            "rightHand" => Slot::Hand(Side::R),
            "leftUpperLeg" => Slot::UpperLeg(Side::L),
            "rightUpperLeg" => Slot::UpperLeg(Side::R),
            "leftLowerLeg" => Slot::LowerLeg(Side::L),
            "rightLowerLeg" => Slot::LowerLeg(Side::R),
            "leftFoot" => Slot::Foot(Side::L),
            "rightFoot" => Slot::Foot(Side::R),
            _ => return None,
        })
    };
    let ext = &j["extensions"];
    if let Some(hb) = ext["VRMC_vrm"]["humanoid"]["humanBones"].as_object() {
        for (k, v) in hb {
            if let (Some(s), Some(n)) = (name_slot(k), v["node"].as_u64()) {
                out.insert(s, n as usize);
            }
        }
    } else if let Some(hb) = ext["VRM"]["humanoid"]["humanBones"].as_array() {
        for b in hb {
            if let (Some(s), Some(n)) = (b["bone"].as_str().and_then(name_slot), b["node"].as_u64()) {
                out.insert(s, n as usize);
            }
        }
    }
    out
}

/// The importer's frame back to the game's model frame (the same as glTF's).
fn from_game(p: V3) -> V3 {
    [p[0], p[2], -p[1]]
}

fn to_game(p: V3) -> V3 {
    // glTF: Y up, the model faces +Z, its left is +X. Game: Z up, faces -Y,
    // left is +X.
    [p[0], -p[2], p[1]]
}

fn load_source(path: &Path) -> Result<Source, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw = json_of(&bytes).unwrap_or(serde_json::Value::Null);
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
        buffers.push(data);
    }
    let mut notes = Vec::new();
    // Images.
    let mut pics = Vec::new();
    for img in doc.images() {
        let data: Option<Vec<u8>> = match img.source() {
            ::gltf::image::Source::View { view, .. } => buffers.get(view.buffer().index()).and_then(|b| b.get(view.offset()..view.offset() + view.length())).map(<[u8]>::to_vec),
            ::gltf::image::Source::Uri { uri, .. } => {
                if let Some(rest) = uri.strip_prefix("data:") {
                    rest.split_once(";base64,").and_then(|(_, b)| base64(b).ok())
                } else {
                    std::fs::read(base.join(percent_decode(uri))).ok()
                }
            }
        };
        pics.push(match data.map(|d| decode_image(&d)) {
            Some(Ok(p)) => Some(p),
            Some(Err(e)) => {
                notes.push(format!("image {}: {e}: drawn in its material colour", img.index()));
                None
            }
            None => {
                notes.push(format!("image {}: not found: drawn in its material colour", img.index()));
                None
            }
        });
    }
    // Materials.
    let mut mats: Vec<Mat> = doc
        .materials()
        .map(|m| {
            let pbr = m.pbr_metallic_roughness();
            let (image, tex_coord) = match pbr.base_color_texture() {
                Some(t) => (Some(t.texture().source().index()), t.tex_coord()),
                None => (None, 0),
            };
            let alpha = match m.alpha_mode() {
                ::gltf::material::AlphaMode::Opaque => Alpha::Opaque,
                ::gltf::material::AlphaMode::Mask => Alpha::Mask(m.alpha_cutoff().unwrap_or(0.5)),
                ::gltf::material::AlphaMode::Blend => Alpha::Blend,
            };
            Mat { image, tex_coord, factor: pbr.base_color_factor(), alpha }
        })
        .collect();
    let default_mat = mats.len();
    mats.push(Mat { image: None, tex_coord: 0, factor: [0.8, 0.8, 0.8, 1.0], alpha: Alpha::Opaque });
    // Node tree and rest world matrices.
    let n = doc.nodes().count();
    let mut parent = vec![None; n];
    for node in doc.nodes() {
        for c in node.children() {
            parent[c.index()] = Some(node.index());
        }
    }
    let local: Vec<Mat4> = doc.nodes().map(|nd| nd.transform().matrix()).collect();
    let mut world = vec![IDENTITY; n];
    let mut done = vec![false; n];
    fn resolve(i: usize, parent: &[Option<usize>], local: &[Mat4], world: &mut [Mat4], done: &mut [bool], depth: usize) {
        if done[i] || depth > 256 {
            return;
        }
        world[i] = match parent[i] {
            Some(p) => {
                resolve(p, parent, local, world, done, depth + 1);
                mul(&world[p], &local[i])
            }
            None => local[i],
        };
        done[i] = true;
    }
    for i in 0..n {
        resolve(i, &parent, &local, &mut world, &mut done, 0);
    }
    let names: Vec<String> = doc.nodes().map(|nd| nd.name().unwrap_or("").to_string()).collect();
    let mut bones: HashSet<usize> = HashSet::new();
    for s in doc.skins() {
        for j in s.joints() {
            bones.insert(j.index());
        }
    }
    // Ancestors of bones that sit between them are bones too.
    for b in bones.clone() {
        let mut p = parent[b];
        while let Some(x) = p {
            if bones.iter().any(|&o| o != b && is_ancestor(&parent, x, o)) || names[x].to_ascii_lowercase().contains("hip") {
                bones.insert(x);
            }
            p = parent[x];
        }
    }
    let mut verts: Vec<SVert> = Vec::new();
    let mut tris = Vec::new();
    for node in doc.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let skin = node.skin();
        let mut jm: Vec<(usize, Mat4)> = Vec::new();
        if let Some(s) = &skin {
            let r = s.reader(|b| buffers.get(b.index()).map(|d| &d[..]));
            let ibm: Vec<Mat4> = r.read_inverse_bind_matrices().map(|i| i.collect()).unwrap_or_default();
            for (k, j) in s.joints().enumerate() {
                jm.push((j.index(), mul(&world[j.index()], ibm.get(k).unwrap_or(&IDENTITY))));
            }
        }
        // A mesh with no skin rides on its nearest bone ancestor.
        let rigid = {
            let mut p = Some(node.index());
            let mut found = None;
            while let Some(x) = p {
                if bones.contains(&x) {
                    found = Some(x);
                    break;
                }
                p = parent[x];
            }
            found
        };
        for prim in mesh.primitives() {
            if prim.mode() != ::gltf::mesh::Mode::Triangles {
                notes.push(format!("mesh {}: a primitive is not triangles: skipped", mesh.name().unwrap_or("?")));
                continue;
            }
            let mi = prim.material().index().unwrap_or(default_mat);
            let tc = mats[mi].tex_coord;
            let r = prim.reader(|b| buffers.get(b.index()).map(|d| &d[..]));
            let Some(pos) = r.read_positions().map(|i| i.collect::<Vec<V3>>()) else { continue };
            let nrm: Option<Vec<V3>> = r.read_normals().map(|i| i.collect());
            let uv: Vec<[f32; 2]> = r.read_tex_coords(tc).map(|i| i.into_f32().collect()).unwrap_or_else(|| vec![[0.0; 2]; pos.len()]);
            let jn: Option<Vec<[u16; 4]>> = r.read_joints(0).map(|i| i.into_u16().collect());
            let wt: Option<Vec<[f32; 4]>> = r.read_weights(0).map(|i| i.into_f32().collect());
            let idx: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..pos.len() as u32).collect(),
            };
            let skinned = !jm.is_empty() && jn.is_some() && wt.is_some();
            let first = verts.len() as u32;
            for i in 0..pos.len() {
                let (m, w) = if skinned {
                    let (j, w) = (jn.as_ref().unwrap()[i], wt.as_ref().unwrap()[i]);
                    let mut m = [[0.0f32; 4]; 4];
                    let mut ws = Vec::new();
                    let total: f32 = w.iter().sum();
                    for k in 0..4 {
                        if w[k] <= 0.0 {
                            continue;
                        }
                        let Some((node, jmat)) = jm.get(usize::from(j[k])) else { continue };
                        let f = w[k] / total.max(1e-12);
                        for c in 0..4 {
                            for rr in 0..4 {
                                m[c][rr] += jmat[c][rr] * f;
                            }
                        }
                        ws.push((*node, f));
                    }
                    if ws.is_empty() {
                        (world[node.index()], rigid.map(|b| vec![(b, 1.0)]).unwrap_or_default())
                    } else {
                        (m, ws)
                    }
                } else {
                    (world[node.index()], rigid.map(|b| vec![(b, 1.0)]).unwrap_or_default())
                };
                verts.push(SVert {
                    pos: to_game(point(&m, pos[i])),
                    nrm: to_game(norm(dirm(&m, nrm.as_ref().map_or([0.0, 0.0, 1.0], |n| n[i])))),
                    uv: uv[i],
                    w,
                });
            }
            for t in idx.chunks_exact(3) {
                if t.iter().all(|&x| (x as usize) < pos.len()) {
                    tris.push(([first + t[0], first + t[1], first + t[2]], mi));
                }
            }
        }
    }
    if tris.is_empty() {
        return Err("the model has no triangles".into());
    }
    let pos: Vec<V3> = world.iter().map(|m| to_game([m[3][0], m[3][1], m[3][2]])).collect();
    Ok(Source { names, parent, pos, bones, verts, tris, mats, pics, vrm: vrm_slots(&raw), notes })
}

fn is_ancestor(parent: &[Option<usize>], a: usize, mut b: usize) -> bool {
    let mut guard = 0;
    while let Some(p) = parent[b] {
        if p == a {
            return true;
        }
        b = p;
        guard += 1;
        if guard > 512 {
            break;
        }
    }
    false
}

fn depth(parent: &[Option<usize>], mut b: usize) -> usize {
    let mut d = 0;
    while let Some(p) = parent[b] {
        d += 1;
        b = p;
        if d > 512 {
            break;
        }
    }
    d
}

/// Slots of a skeleton from its shape alone (Z up, left = +X): the two
/// lowest leaves are the feet, the two widest leaves above the hips the
/// hands, the highest leaf the head. `bones`: the joints, `pos` world.
fn slots_by_shape(bones: &[usize], parent: &[Option<usize>], pos: &[V3]) -> HashMap<Slot, usize> {
    let mut out = HashMap::new();
    let set: HashSet<usize> = bones.iter().copied().collect();
    let kids = |b: usize| -> Vec<usize> { bones.iter().copied().filter(|&c| parent[c] == Some(b)).collect() };
    let leaves: Vec<usize> = bones.iter().copied().filter(|&b| kids(b).is_empty()).collect();
    if leaves.len() < 5 {
        return out;
    }
    let chain = |leaf: usize, stop: usize| -> Vec<usize> {
        // stop (exclusive) .. leaf (inclusive), top down.
        let mut v = vec![leaf];
        let mut p = parent[leaf];
        while let Some(x) = p {
            if x == stop || !set.contains(&x) {
                break;
            }
            v.push(x);
            p = parent[x];
        }
        v.reverse();
        v
    };
    let lca = |a: usize, b: usize| -> Option<usize> {
        let mut anc = HashSet::new();
        let mut p = Some(a);
        while let Some(x) = p {
            anc.insert(x);
            p = parent[x];
        }
        let mut p = Some(b);
        while let Some(x) = p {
            if anc.contains(&x) {
                return Some(x);
            }
            p = parent[x];
        }
        None
    };
    let zmin = leaves.iter().map(|&l| pos[l][2]).fold(f32::MAX, f32::min);
    let zmax = leaves.iter().map(|&l| pos[l][2]).fold(f32::MIN, f32::max);
    let h = (zmax - zmin).max(1e-6);
    // Feet: lowest leaf on each side.
    let low = |side: f32| leaves.iter().copied().filter(|&l| pos[l][0] * side > 0.0 && pos[l][2] < zmin + 0.25 * h).min_by(|&a, &b| pos[a][2].total_cmp(&pos[b][2]));
    let (Some(fl), Some(fr)) = (low(1.0), low(-1.0)) else { return out };
    let Some(hips) = lca(fl, fr) else { return out };
    out.insert(Slot::Hips, hips);
    for (side, leaf) in [(Side::L, fl), (Side::R, fr)] {
        let c = chain(leaf, hips);
        if c.len() < 3 {
            continue;
        }
        let top = pos[c[0]][2];
        let bottom = pos[*c.last().unwrap()][2];
        let mid = (top + bottom) / 2.0;
        let knee = (1..c.len()).min_by(|&a, &b| (pos[c[a]][2] - mid).abs().total_cmp(&(pos[c[b]][2] - mid).abs())).unwrap_or(1);
        let ankle = (knee + 1..c.len()).find(|&i| pos[c[i]][2] <= bottom + 0.15 * (top - bottom)).unwrap_or(c.len() - 1).max(knee + 1).min(c.len() - 1);
        out.insert(Slot::UpperLeg(side), c[0]);
        out.insert(Slot::LowerLeg(side), c[knee]);
        out.insert(Slot::Foot(side), c[ankle]);
    }
    let hz = pos[hips][2];
    let wide = |side: f32| {
        leaves
            .iter()
            .copied()
            .filter(|&l| pos[l][0] * side > 0.0 && pos[l][2] > hz && !is_ancestor(parent, *out.get(&Slot::UpperLeg(Side::L)).unwrap_or(&usize::MAX), l))
            .max_by(|&a, &b| (pos[a][0] * side).total_cmp(&(pos[b][0] * side)))
    };
    let (Some(hl), Some(hr)) = (wide(1.0), wide(-1.0)) else { return out };
    let Some(chest) = lca(hl, hr) else { return out };
    out.insert(Slot::Chest, chest);
    for (side, leaf, sg) in [(Side::L, hl, 1.0f32), (Side::R, hr, -1.0)] {
        let c = chain(leaf, chest);
        if c.len() < 3 {
            continue;
        }
        let x0 = pos[chest][0];
        let total = (pos[leaf][0] - x0) * sg;
        let up = c.iter().position(|&b| (pos[b][0] - x0) * sg >= 0.12 * total).unwrap_or(0);
        let up = if up == 0 && c.len() > 3 && (pos[c[0]][0] - x0) * sg < 0.3 * total { 1 } else { up };
        if up > 0 {
            out.insert(Slot::Shoulder(side), c[up - 1]);
        }
        let rest = &c[up..];
        let mut acc = vec![0.0f32];
        for w in rest.windows(2) {
            acc.push(acc.last().unwrap() + len(sub(pos[w[1]], pos[w[0]])));
        }
        let l = *acc.last().unwrap();
        let near = |f: f32| (1..rest.len()).min_by(|&a, &b| (acc[a] - f * l).abs().total_cmp(&(acc[b] - f * l).abs())).unwrap_or(1);
        let elbow = near(0.45);
        let wrist = near(0.85).max(elbow + 1).min(rest.len() - 1);
        out.insert(Slot::UpperArm(side), rest[0]);
        out.insert(Slot::LowerArm(side), rest[elbow]);
        out.insert(Slot::Hand(side), rest[wrist]);
    }
    // Head: the highest leaf above the chest.
    if let Some(top) = leaves.iter().copied().filter(|&l| is_ancestor(parent, chest, l) && pos[l][2] > pos[chest][2] && !out.iter().any(|(k, &v)| !matches!(k, Slot::Hips | Slot::Spine | Slot::Chest) && is_ancestor(parent, v, l))).max_by(|&a, &b| pos[a][2].total_cmp(&pos[b][2])) {
        let c = chain(top, chest);
        if c.len() >= 3 {
            out.insert(Slot::Neck, c[0]);
            out.insert(Slot::Head, c[1]);
        } else if c.len() == 2 {
            out.insert(Slot::Neck, c[0]);
            out.insert(Slot::Head, c[1]);
        } else {
            out.insert(Slot::Head, c[0]);
        }
    }
    // Spine: just below the chest on the way from the hips.
    let mut p = parent[chest];
    let mut below = None;
    while let Some(x) = p {
        if x == hips {
            break;
        }
        below = Some(x);
        p = parent[x];
        if parent[x] == Some(hips) {
            below = Some(x);
            break;
        }
    }
    if let Some(s) = below {
        out.insert(Slot::Spine, s);
    }
    out
}

/// The game skeleton's slots (joint index per slot) and world positions.
fn game_slots(m: &Model) -> Result<(HashMap<Slot, usize>, Vec<V3>), String> {
    // The game's joints in the importer's frame (Z up, faces -Y).
    let pos: Vec<V3> = model::joint_world(&m.joints).into_iter().map(to_game).collect();
    // Every player skeleton (Agrippa 24 joints, Octavianus 23) numbers the
    // humanoid joints the same way; the character's right is -X.
    let fixed = [
        (Slot::Hips, 0),
        (Slot::Spine, 7),
        (Slot::Chest, 8),
        (Slot::Neck, 9),
        (Slot::Head, 10),
        (Slot::UpperLeg(Side::R), 1),
        (Slot::LowerLeg(Side::R), 2),
        (Slot::Foot(Side::R), 3),
        (Slot::UpperLeg(Side::L), 4),
        (Slot::LowerLeg(Side::L), 5),
        (Slot::Foot(Side::L), 6),
        (Slot::Shoulder(Side::R), 11),
        (Slot::UpperArm(Side::R), 12),
        (Slot::LowerArm(Side::R), 13),
        (Slot::Hand(Side::R), 14),
        (Slot::Shoulder(Side::L), 15),
        (Slot::UpperArm(Side::L), 16),
        (Slot::LowerArm(Side::L), 17),
        (Slot::Hand(Side::L), 18),
    ];
    let looks_right = m.joints.len() >= 21
        && m.joints[3].parent == Some(2)
        && m.joints[14].parent == Some(13)
        && m.joints[18].parent == Some(17)
        && m.joints[10].parent == Some(9)
        && pos[14][0] < 0.0
        && pos[18][0] > 0.0;
    let s: HashMap<Slot, usize> = if looks_right {
        fixed.into_iter().collect()
    } else {
        let parent: Vec<Option<usize>> = m.joints.iter().map(|j| j.parent).collect();
        let bones: Vec<usize> = (0..m.joints.len()).collect();
        slots_by_shape(&bones, &parent, &pos)
    };
    for r in Slot::required() {
        if !s.contains_key(&r) {
            return Err(format!("the game model's skeleton has no {r:?} (not a humanoid?)"));
        }
    }
    Ok((s, pos))
}

/// The source model's slots: VRM's list, names, then shape for the rest.
fn source_slots(src: &mut Source) -> Result<HashMap<Slot, usize>, String> {
    let mut s: HashMap<Slot, usize> = src.vrm.clone();
    let how = if s.is_empty() { "bone names" } else { "VRM bone list" };
    if s.is_empty() {
        // Names: the bone nearest the root wins for each slot.
        let mut bones: Vec<usize> = src.bones.iter().copied().collect();
        bones.sort_by_key(|&b| (depth(&src.parent, b), b));
        for &b in &bones {
            if let Some(slot) = slot_of_name(&src.names[b]) {
                s.entry(slot).or_insert(b);
            }
        }
        // Spine and chest: spine-like bones between the hips and the arms.
        if let (Some(&hips), Some(&arm)) = (s.get(&Slot::Hips), s.get(&Slot::Shoulder(Side::L)).or(s.get(&Slot::UpperArm(Side::L)))) {
            let mut path = Vec::new();
            let mut p = src.parent[arm];
            while let Some(x) = p {
                if x == hips {
                    break;
                }
                path.push(x);
                p = src.parent[x];
            }
            path.reverse();
            let spine: Vec<usize> = path.iter().copied().filter(|&b| is_spine_name(&src.names[b]) || !s.values().any(|&v| v == b)).collect();
            if let Some(&last) = spine.last() {
                s.entry(Slot::Chest).or_insert(last);
            }
            if spine.len() >= 2 {
                s.entry(Slot::Spine).or_insert(spine[0]);
            }
        }
    }
    // Facing: the model's left arm must be on +X (the glTF convention says
    // models face +Z; VRM 0.x and some exports face -Z).
    if let (Some(&l), Some(&r)) = (s.get(&Slot::UpperArm(Side::L)), s.get(&Slot::UpperArm(Side::R))) {
        if src.pos[l][0] < src.pos[r][0] {
            src.notes.push("the model faces backwards: turned around".into());
            let turn = |p: V3| [-p[0], -p[1], p[2]];
            for p in src.pos.iter_mut() {
                *p = turn(*p);
            }
            for v in src.verts.iter_mut() {
                v.pos = turn(v.pos);
                v.nrm = turn(v.nrm);
            }
        }
    }
    // No head bone (simple rigs number their neck bones instead): the end
    // of the neck chain is the head.
    if !s.contains_key(&Slot::Head) {
        if let Some(&neck) = s.get(&Slot::Neck) {
            let mut b = neck;
            loop {
                let kids: Vec<usize> = src.bones.iter().copied().filter(|&c| src.parent[c] == Some(b)).collect();
                match kids.as_slice() {
                    [k] => b = *k,
                    _ => break,
                }
            }
            if b != neck {
                s.insert(Slot::Head, b);
            }
        }
    }
    let missing: Vec<Slot> = Slot::required().into_iter().filter(|r| !s.contains_key(r)).collect();
    if !missing.is_empty() {
        let mut bones: Vec<usize> = src.bones.iter().copied().collect();
        bones.sort();
        let shape = slots_by_shape(&bones, &src.parent, &src.pos);
        let all_by_shape = !s.contains_key(&Slot::Hips);
        for slot in Slot::all() {
            if all_by_shape || !s.contains_key(&slot) {
                if let Some(&b) = shape.get(&slot) {
                    s.insert(slot, b);
                }
            }
        }
        src.notes.push(format!("bones found by {how}, the rest ({}) by the skeleton's shape", missing.iter().map(|m| format!("{m:?}")).collect::<Vec<_>>().join(", ")));
    } else {
        src.notes.push(format!("bones found by {how}"));
    }
    let missing: Vec<Slot> = Slot::required().into_iter().filter(|r| !s.contains_key(r)).collect();
    if !missing.is_empty() {
        return Err(format!(
            "could not find these bones: {} (bones in the model: {})",
            missing.iter().map(|m| format!("{m:?}")).collect::<Vec<_>>().join(", "),
            {
                let mut b: Vec<&str> = src.bones.iter().map(|&b| src.names[b].as_str()).collect();
                b.sort();
                b.join(", ")
            }
        ));
    }
    Ok(s)
}

/// The fitted model: vertices in game space (bind pose of the game's
/// skeleton), two game joints each.
struct Fitted {
    pos: Vec<V3>,
    nrm: Vec<V3>,
    skin: Vec<([u16; 2], [f32; 2])>,
}

fn fit(src: &Source, ss: &HashMap<Slot, usize>, gs: &HashMap<Slot, usize>, gpos: &[V3]) -> Fitted {
    let sp = |s: Slot| src.pos[ss[&s]];
    let gp = |s: Slot| gpos[gs[&s]];
    let leg = |p: &dyn Fn(Slot) -> V3, side| len(sub(p(Slot::UpperLeg(side)), p(Slot::LowerLeg(side)))) + len(sub(p(Slot::LowerLeg(side)), p(Slot::Foot(side))));
    let src_size = leg(&sp, Side::L) + leg(&sp, Side::R) + 2.0 * len(sub(sp(Slot::Head), sp(Slot::Hips)));
    let game_size = leg(&gp, Side::L) + leg(&gp, Side::R) + 2.0 * len(sub(gp(Slot::Head), gp(Slot::Hips)));
    let s = game_size / src_size.max(1e-9);
    // Bones in parent-first order: every node that weights use, plus slots.
    let mut used: HashSet<usize> = src.verts.iter().flat_map(|v| v.w.iter().map(|w| w.0)).collect();
    used.extend(ss.values().copied());
    // All ancestors too, so the chain from a slot is known.
    for b in used.clone() {
        let mut p = src.parent[b];
        while let Some(x) = p {
            used.insert(x);
            p = src.parent[x];
        }
    }
    let mut order: Vec<usize> = used.into_iter().collect();
    let slot_of: HashMap<usize, Slot> = ss.iter().map(|(k, v)| (*v, *k)).collect();
    // Slot bones before helpers of the same depth (a helper may follow a
    // sibling slot bone).
    order.sort_by_key(|&b| (depth(&src.parent, b), !slot_of.contains_key(&b), b));
    // Per bone: rotation, stretch (along an axis), new position, game joint.
    struct B {
        rot: Rot,
        axis: V3,
        stretch: f32,
        new: V3,
        game: Option<u16>,
    }
    let mut bt: HashMap<usize, B> = HashMap::new();
    let hips_g = gs[&Slot::Hips] as u16;
    for &b in &order {
        let par = src.parent[b].and_then(|p| bt.get(&p).map(|x| (p, x)));
        let (prot, paxis, pstr, pnew, pgame, ppos) = match par {
            Some((p, x)) => (x.rot, x.axis, x.stretch, x.new, x.game, src.pos[p]),
            None => (ROT_I, [0.0, 0.0, 1.0], 1.0, gp(Slot::Hips), None, sp(Slot::Hips)),
        };
        let carry = |off: V3| -> V3 {
            // Parent's transform of an offset: stretch along its axis, scale, turn.
            let along = dot(off, paxis);
            let o = add(off, scale(paxis, along * (pstr - 1.0)));
            rot_apply(&prot, scale(o, s))
        };
        let entry = match slot_of.get(&b) {
            Some(&slot) => {
                let new = gp(slot);
                let game = Some(gs[&slot] as u16);
                match slot.child().filter(|c| ss.contains_key(c) && gs.contains_key(c)) {
                    Some(c) => {
                        let (from, to) = (sub(sp(c), sp(slot)), sub(gp(c), gp(slot)));
                        let (lf, lt) = (len(from) * s, len(to));
                        if lf > 1e-6 && lt > 1e-3 {
                            B { rot: rot_between(from, to), axis: norm(from), stretch: (lt / lf).clamp(0.35, 3.0), new, game }
                        } else {
                            B { rot: prot, axis: paxis, stretch: 1.0, new, game }
                        }
                    }
                    // Hands and head keep their parent's turn; feet stay flat;
                    // hips stay upright.
                    None => match slot {
                        Slot::Foot(_) | Slot::Hips => B { rot: ROT_I, axis: [0.0, 0.0, 1.0], stretch: 1.0, new, game },
                        _ => B { rot: prot, axis: [0.0, 0.0, 1.0], stretch: 1.0, new, game },
                    },
                }
            }
            None => {
                // A helper bone that lies along the next limb bone (twist
                // bones parented to the shoulder or elbow, as VRM and Unreal
                // rigs do) moves with that bone, not with its parent.
                let next = src.parent[b].and_then(|p| slot_of.get(&p)).and_then(|ps| ps.child()).filter(|c| ss.contains_key(c) && bt.contains_key(&ss[c]));
                let along = next.and_then(|c| {
                    let (a, z) = (sp(c), c.child().filter(|cc| ss.contains_key(cc)).map(|cc| sp(cc)));
                    let pa = src.parent[b].map(|p| src.pos[p])?;
                    let seg = |x: V3, y: V3| -> f32 {
                        let d = sub(y, x);
                        let t = (dot(sub(src.pos[b], x), d) / dot(d, d).max(1e-12)).clamp(0.0, 1.0);
                        len(sub(src.pos[b], add(x, scale(d, t))))
                    };
                    let on_next = z.map_or(len(sub(src.pos[b], a)), |z| seg(a, z));
                    (on_next < seg(pa, a) * 0.999 && dot(sub(src.pos[b], pa), sub(a, pa)) > 0.0).then_some(ss[&c])
                });
                match along {
                    Some(cb) => {
                        let x = &bt[&cb];
                        let off = sub(src.pos[b], src.pos[cb]);
                        let o = add(off, scale(x.axis, dot(off, x.axis) * (x.stretch - 1.0)));
                        let new = add(x.new, rot_apply(&x.rot, scale(o, s)));
                        B { rot: x.rot, axis: x.axis, stretch: x.stretch, new, game: x.game }
                    }
                    None => {
                        let new = add(pnew, carry(sub(src.pos[b], ppos)));
                        // Helper bones (fingers, toes, hair) follow the parent.
                        B { rot: prot, axis: paxis, stretch: pstr, new, game: pgame }
                    }
                }
            }
        };
        bt.insert(b, entry);
    }
    let mut out = Fitted { pos: Vec::new(), nrm: Vec::new(), skin: Vec::new() };
    for v in &src.verts {
        let ws: Vec<(usize, f32)> = if v.w.is_empty() { vec![(ss[&Slot::Hips], 1.0)] } else { v.w.clone() };
        let mut p = [0.0; 3];
        let mut n = [0.0; 3];
        let mut g: Vec<(u16, f32)> = Vec::new();
        for (b, w) in ws {
            let Some(x) = bt.get(&b) else { continue };
            let off = sub(v.pos, src.pos[b]);
            let along = dot(off, x.axis);
            let o = add(off, scale(x.axis, along * (x.stretch - 1.0)));
            p = add(p, scale(add(rot_apply(&x.rot, scale(o, s)), x.new), w));
            n = add(n, scale(rot_apply(&x.rot, v.nrm), w));
            let j = x.game.unwrap_or(hips_g);
            match g.iter_mut().find(|e| e.0 == j) {
                Some(e) => e.1 += w,
                None => g.push((j, w)),
            }
        }
        g.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (a, b) = (g.first().copied().unwrap_or((hips_g, 1.0)), g.get(1).copied().unwrap_or((0, 0.0)));
        let t = (a.1 + b.1).max(1e-9);
        out.pos.push(p);
        out.nrm.push(norm(n));
        out.skin.push(([a.0, b.0], [a.1 / t, b.1 / t]));
    }
    out
}

/// One rectangle of the atlas: a material's picture (or plain colour).
struct Tile {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// The atlas: RGBA, sRGB halved like the game's own textures (the game
/// draws 128 as full brightness).
struct Atlas {
    size: u32,
    px: Vec<[u8; 4]>,
    /// Per material: its tile (`None`: unused).
    tiles: Vec<Option<Tile>>,
}

fn srgb_to_lin(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn lin_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn build_atlas(src: &Source, size: u32) -> Atlas {
    let used: HashSet<usize> = src.tris.iter().map(|t| t.1).collect();
    // Wanted size per material: its picture's, or 8x8 for a plain colour.
    let mut want: Vec<(usize, u32, u32)> = Vec::new();
    for (mi, m) in src.mats.iter().enumerate() {
        if !used.contains(&mi) {
            continue;
        }
        let (w, h) = match m.image.and_then(|i| src.pics.get(i).and_then(Option::as_ref)) {
            Some(p) => (p.w, p.h),
            None => (8, 8),
        };
        want.push((mi, w, h));
    }
    let pad = 4u32;
    let area: f64 = want.iter().map(|&(_, w, h)| f64::from(w + 2 * pad) * f64::from(h + 2 * pad)).sum();
    let mut f = ((f64::from(size) * f64::from(size) * 0.85) / area.max(1.0)).sqrt().min(1.0);
    let place = |f: f64| -> Option<Vec<(usize, Tile)>> {
        let mut items: Vec<(usize, u32, u32)> =
            want.iter().map(|&(mi, w, h)| (mi, ((f64::from(w) * f).round() as u32).max(4), ((f64::from(h) * f).round() as u32).max(4))).collect();
        items.sort_by(|a, b| b.2.cmp(&a.2));
        let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
        let mut out = Vec::new();
        for (mi, w, h) in items {
            if x + w + 2 * pad > size {
                x = 0;
                y += row;
                row = 0;
            }
            if w + 2 * pad > size || y + h + 2 * pad > size {
                return None;
            }
            out.push((mi, Tile { x: x + pad, y: y + pad, w, h }));
            x += w + 2 * pad;
            row = row.max(h + 2 * pad);
        }
        Some(out)
    };
    let placed = loop {
        if let Some(p) = place(f) {
            break p;
        }
        f *= 0.9;
    };
    let mut atlas = Atlas { size, px: vec![[0, 0, 0, 255]; (size * size) as usize], tiles: (0..src.mats.len()).map(|_| None).collect() };
    for (mi, t) in placed {
        let m = &src.mats[mi];
        let pic = m.image.and_then(|i| src.pics.get(i).and_then(Option::as_ref));
        // Fill the tile and its padding (edge texels repeated).
        for yy in 0..t.h + 2 * pad {
            for xx in 0..t.w + 2 * pad {
                let u = ((xx as f32 - pad as f32 + 0.5) / t.w as f32).clamp(0.0, 1.0);
                let v = ((yy as f32 - pad as f32 + 0.5) / t.h as f32).clamp(0.0, 1.0);
                let c = match pic {
                    Some(p) => p.bilinear(u, v),
                    None => [255.0; 4],
                };
                let mut o = [0u8; 4];
                for k in 0..3 {
                    let lin = srgb_to_lin(c[k] / 255.0) * m.factor[k];
                    // Halved: the game's textures use 0..128 for 0..1.
                    o[k] = (lin_to_srgb(lin.clamp(0.0, 1.0)) * 255.0 / 2.0).round() as u8;
                }
                let a = c[3] / 255.0 * m.factor[3];
                o[3] = match m.alpha {
                    Alpha::Opaque => 255,
                    Alpha::Mask(cut) => {
                        if a >= cut {
                            255
                        } else {
                            0
                        }
                    }
                    Alpha::Blend => {
                        if a >= 0.5 {
                            255
                        } else {
                            0
                        }
                    }
                };
                let (px, py) = (t.x + xx - pad, t.y + yy - pad);
                if px < size && py < size {
                    atlas.px[(py * size + px) as usize] = o;
                }
            }
        }
        atlas.tiles[mi] = Some(t);
    }
    atlas
}

fn write_rgba_png(path: &Path, w: u32, h: u32, px: &[[u8; 4]]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    let data: Vec<u8> = px.iter().flatten().copied().collect();
    wr.write_image_data(&data).map_err(|e| e.to_string())
}

/// The characters a model can replace: the player's two, or any enemy or
/// NPC by its export folder (`ch05` = `extracted/models/enemies-and-npcs/ch05`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Character {
    Agrippa,
    Octavianus,
    /// An enemy or NPC (`chNN`, `g01_NN`), lower case.
    Other(String),
}

impl Character {
    pub fn parse(s: &str) -> Option<Character> {
        let s = s.trim().to_ascii_lowercase();
        let s = s.trim_start_matches("enemies-and-npcs/").trim_end_matches('/');
        match s {
            "agrippa" => Some(Character::Agrippa),
            "octavianus" | "octavian" => Some(Character::Octavianus),
            _ if !s.is_empty() && s.len() <= 16 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => Some(Character::Other(s.to_string())),
            _ => None,
        }
    }
    /// What `[look] character` says and the settings key.
    pub fn id(&self) -> &str {
        match self {
            Character::Agrippa => "agrippa",
            Character::Octavianus => "octavianus",
            Character::Other(id) => id,
        }
    }
    /// The name people see.
    pub fn display(&self) -> String {
        match self {
            Character::Agrippa => "Agrippa".into(),
            Character::Octavianus => "Octavianus".into(),
            Character::Other(id) => format!("character {id}"),
        }
    }
    /// Export names of the character's models: the player's outfit folders
    /// (`player/plNN00`), or the enemy's folder.
    fn outfit(&self, model: &str) -> bool {
        match self {
            Character::Other(id) => model.strip_prefix("enemies-and-npcs/").and_then(|r| r.strip_prefix(id.as_str())).is_some_and(|r| r.starts_with('/')),
            _ => {
                let Some(rest) = model.strip_prefix("player/pl") else { return false };
                let Ok(n) = rest.get(..2).unwrap_or("").parse::<u32>() else { return false };
                match self {
                    Character::Agrippa => n <= 9,
                    _ => (10..=18).contains(&n),
                }
            }
        }
    }
    /// The model that carries the body: `plNN00_body`, or the enemy's own
    /// (`ch05/ch05`); the folder's other models are extra pieces.
    fn is_body(&self, model: &str) -> bool {
        match self {
            Character::Other(id) => model.rsplit('/').next() == Some(id.as_str()),
            _ => model.ends_with("_body"),
        }
    }
}

/// Import options.
#[derive(Debug, Clone)]
pub struct Options {
    pub character: Character,
    /// Shown in the settings (defaults to the file name).
    pub name: Option<String>,
    /// Atlas size in texels (square).
    pub atlas: u32,
}

/// What [`import`] did.
#[derive(Debug, Default, Clone)]
pub struct Report {
    pub outfits: Vec<String>,
    pub meshes: usize,
    pub log: Vec<String>,
}

fn toml_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Imports `src_path` as a look mod in `mod_dir` (`mods/<id>`), for the
/// installed game in `game`.
pub fn import(game: &Path, src_path: &Path, mod_dir: &Path, opt: &Options) -> Result<Report, String> {
    let mut rep = Report::default();
    let mut src = load_source(src_path)?;
    let ss = source_slots(&mut src)?;
    for (slot, b) in {
        let mut v: Vec<(&Slot, &usize)> = ss.iter().collect();
        v.sort_by_key(|(s, _)| format!("{s:?}"));
        v
    } {
        rep.log.push(format!("bone {slot:?} = {}", src.names[*b]));
    }
    let atlas = build_atlas(&src, opt.atlas);
    // The character's outfits in the game files.
    let names = std::fs::read(game.join("disc").join("SLES_529.50")).map(|e| pack::file_names(&e)).unwrap_or_default();
    let files: Vec<usize> = (0..1000).filter(|n| game.join("IMAGE0").join(format!("{n:04}.bin")).exists()).collect();
    if files.is_empty() {
        return Err(format!("{}: no IMAGE0 files (install the game first)", game.display()));
    }
    let hd_models = mod_dir.join("hd-models");
    let tex_dir = mod_dir.join("textures");
    std::fs::create_dir_all(&tex_dir).map_err(|e| format!("{}: {e}", tex_dir.display()))?;
    let mut atlas_ids: HashSet<u64> = HashSet::new();
    let mut fitted_cache: Option<(usize, Fitted)> = None;
    let mut errors = Vec::new();
    models::scan(&names, &files, &mut |n| std::fs::read(game.join("IMAGE0").join(format!("{n:04}.bin"))).ok(), &mut |_, _| {}, &mut |f| {
        let name = f.entry.model.to_ascii_lowercase();
        if !f.entry.first || !opt.character.outfit(&name) {
            return Ok(());
        }
        let Some(m) = model::parse(&f.link.data) else { return Ok(()) };
        let images: Vec<oim::Image> = f.texture.map(|t| oim::decode(&t.data)).unwrap_or_default();
        let img_of = |tex_no: u8, clut: u8| images.iter().find(|i| i.pix == tex_no as usize && i.palette == clut as usize).or_else(|| images.iter().find(|i| i.pix == tex_no as usize));
        let is_body = opt.character.is_body(&name);
        // Untextured pieces (pl04/pl05 attachments) can't be named by a
        // texture id: they stay as they are.
        if images.is_empty() {
            rep.log.push(format!("{}: untextured, left as it is", f.entry.model));
            return Ok(());
        }
        // The new model: one part carries the whole body (one prim for
        // opaque materials, one for cut-out ones), every other part draws
        // nothing. Extra pieces of an outfit (armour, attachments) draw
        // nothing either.
        let mut out = Model { format: m.format, joints: m.joints.clone(), parts: Vec::new() };
        let mut target: Option<(usize, u8, u8)> = None;
        let mut target_a: Option<(usize, u8, u8)> = None;
        if is_body {
            let fitted = match &fitted_cache {
                Some((jn, fit_)) if *jn == m.joints.len() => fit_,
                _ => {
                    let (gs, gpos) = game_slots(&m)?;
                    // Source bones whose slot this game skeleton lacks (a
                    // crowd figure with no neck or chest) follow their parent.
                    let ss_here: HashMap<Slot, usize> = ss.iter().filter(|(k, _)| gs.contains_key(k)).map(|(k, v)| (*k, *v)).collect();
                    let ft = fit(&src, &ss_here, &gs, &gpos);
                    fitted_cache = Some((m.joints.len(), ft));
                    &fitted_cache.as_ref().unwrap().1
                }
            };
            let _ = fitted;
            let mut best: HashMap<(usize, u8, u8, bool), usize> = HashMap::new();
            for (pi, part) in m.parts.iter().enumerate() {
                for p in part {
                    *best.entry((pi, p.tex_no, p.clut, p.alpha)).or_default() += p.indices.len();
                }
            }
            // The part the new body goes in must always be drawn: a torso
            // part (mostly on the hips, spine or chest joints), never one of
            // a pair of alternatives (open/closed hands: the game shows one).
            let (gsl, _) = game_slots(&m)?;
            let torso: HashSet<u16> = [Slot::Hips, Slot::Spine, Slot::Chest].iter().filter_map(|k| gsl.get(k)).map(|&j| j as u16).collect();
            let main_joint = |pi: usize| -> (u16, usize) {
                let mut w: HashMap<u16, f32> = HashMap::new();
                let mut tris = 0;
                for p in &m.parts[pi] {
                    tris += p.indices.len() / 3;
                    for (j, x) in p.joints.iter().zip(&p.weights) {
                        *w.entry(j[0]).or_default() += x[0];
                    }
                }
                (w.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |e| e.0), tris)
            };
            let sig: Vec<(u16, usize)> = (0..m.parts.len()).map(main_joint).collect();
            let twin = |pi: usize| sig.iter().enumerate().any(|(o, x)| o != pi && *x == sig[pi]);
            let on_torso = |pi: usize| torso.contains(&sig[pi].0);
            let pick = |alpha: bool, prefer: Option<(u8, u8)>| -> Option<(usize, u8, u8)> {
                let mut v: Vec<(&(usize, u8, u8, bool), &usize)> = best.iter().filter(|(k, _)| k.3 == alpha && !twin(k.0)).collect();
                v.sort_by(|a, b| {
                    let ta = on_torso(a.0 .0);
                    let tb = on_torso(b.0 .0);
                    let pa = prefer.is_some_and(|p| (a.0 .1, a.0 .2) == p);
                    let pb = prefer.is_some_and(|p| (b.0 .1, b.0 .2) == p);
                    tb.cmp(&ta).then(pb.cmp(&pa)).then(b.1.cmp(a.1)).then(a.0 .0.cmp(&b.0 .0))
                });
                v.first().map(|(k, _)| (k.0, k.1, k.2))
            };
            target = pick(false, None);
            target_a = pick(true, target.map(|t| (t.1, t.2)));
        }
        let fitted = fitted_cache.as_ref().map(|x| &x.1);
        for (pi, part) in m.parts.iter().enumerate() {
            let mut prims = Vec::new();
            // Empty stand-ins, one per texture of the part.
            let mut seen = HashSet::new();
            for p in part {
                if seen.insert((p.tex_no, p.clut)) {
                    prims.push(Prim {
                        tex_no: p.tex_no,
                        clut: p.clut,
                        alpha: p.alpha,
                        pos: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.01], [0.0, 0.0, 0.02]],
                        normal: vec![[0.0, 0.0, 1.0]; 3],
                        uv: vec![[0.0; 2]; 3],
                        color: Vec::new(),
                        joints: vec![[0, 0]; 3],
                        weights: vec![[1.0, 0.0]; 3],
                        indices: vec![0, 1, 2],
                    });
                }
            }
            for (want_alpha, t) in [(false, target), (true, target_a)] {
                let (Some((tp, tex_no, clut)), Some(ft)) = (t, fitted) else { continue };
                if tp != pi {
                    continue;
                }
                let mut p = Prim { tex_no, clut, alpha: want_alpha, ..Default::default() };
                let mut remap: HashMap<(u32, u32), u32> = HashMap::new();
                for (tri, mi) in &src.tris {
                    let cut = !matches!(src.mats[*mi].alpha, Alpha::Opaque);
                    // With no cut-out part, cut-out materials go with the rest.
                    if cut != want_alpha && !(cut && target_a.is_none()) {
                        continue;
                    }
                    let Some(tile) = atlas.tiles[*mi].as_ref() else { continue };
                    // A triangle's UVs, moved into one repeat of the picture.
                    let uvs: Vec<[f32; 2]> = tri.iter().map(|&i| src.verts[i as usize].uv).collect();
                    let (ou, ov) = (uvs.iter().map(|u| u[0]).fold(f32::MAX, f32::min).floor(), uvs.iter().map(|u| u[1]).fold(f32::MAX, f32::min).floor());
                    for (k, &vi) in tri.iter().enumerate() {
                        let u = (uvs[k][0] - ou).clamp(0.0, 1.0);
                        let v = (uvs[k][1] - ov).clamp(0.0, 1.0);
                        let au = (tile.x as f32 + u * tile.w as f32) / atlas.size as f32;
                        let av = (tile.y as f32 + v * tile.h as f32) / atlas.size as f32;
                        let key = (vi, (au * 65536.0) as u32 ^ ((av * 65536.0) as u32) << 16);
                        let ni = *remap.entry(key).or_insert_with(|| {
                            let i = vi as usize;
                            p.pos.push(from_game(ft.pos[i]));
                            p.normal.push(from_game(ft.nrm[i]));
                            p.uv.push([au, av]);
                            p.joints.push(ft.skin[i].0);
                            p.weights.push(ft.skin[i].1);
                            (p.pos.len() - 1) as u32
                        });
                        p.indices.push(ni);
                    }
                }
                if p.indices.is_empty() {
                    continue;
                }
                if let Some(img) = img_of(tex_no, clut) {
                    atlas_ids.insert(img.id);
                }
                // Replace that part's stand-in of this texture.
                prims.retain(|q| !(q.tex_no == tex_no && q.clut == clut && q.indices.len() == 3 && q.pos[0] == [0.0, 0.0, 0.0]));
                prims.push(p);
            }
            out.parts.push(prims);
        }
        let (folder, mname) = f.entry.model.rsplit_once('/').unwrap_or(("", &f.entry.model));
        let dir = hd_models.join(folder);
        let tex_name = |tex_no: u8, clut: u8| -> gw::TexName { img_of(tex_no, clut).map(|i| format!("{:016x}.png", i.id)) };
        if let Err(e) = gw::write(&out, &dir, mname, &tex_name) {
            errors.push(format!("{}: {e}", f.entry.model));
            return Ok(());
        }
        // Point the glTF's pictures at the atlas in textures/, so the export
        // opens textured in Blender.
        let gp = dir.join(format!("{mname}.gltf"));
        if let Ok(j) = std::fs::read_to_string(&gp) {
            let up = "../".repeat(f.entry.model.matches('/').count() + 1);
            // Only the pictures ({"uri":"<id>.png"}), not the buffer.
            let mut o = String::new();
            let mut rest = j.as_str();
            while let Some(i) = rest.find("{\"uri\":\"") {
                let (head, tail) = rest.split_at(i + 8);
                o.push_str(head);
                if tail.split('"').next().is_some_and(|u| u.ends_with(".png")) {
                    o.push_str(&up);
                    o.push_str("textures/");
                }
                rest = tail;
            }
            o.push_str(rest);
            let j = o;
            let _ = std::fs::write(&gp, j);
        }
        rep.outfits.push(f.entry.model.clone());
        Ok(())
    })?;
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    if rep.outfits.is_empty() {
        return Err(format!("no models of {} found in the game files (export names: extracted\\models)", opt.character.display()));
    }
    for id in &atlas_ids {
        write_rgba_png(&tex_dir.join(format!("{id:016x}.png")), atlas.size, atlas.size, &atlas.px)?;
    }
    // Meshes the renderer draws.
    let swaps = swap::find(&hd_models);
    let hd = hdmesh::build(&names, &files, &mut |n| std::fs::read(game.join("IMAGE0").join(format!("{n:04}.bin"))).ok(), &swaps, &mod_dir.join("hd-meshes"), &mut |_, _| {});
    rep.meshes = hd.written;
    rep.log.extend(hd.log);
    if !hd.errors.is_empty() {
        return Err(hd.errors.join("\n"));
    }
    rep.log.extend(src.notes.iter().cloned());
    // mod.toml.
    let id = mod_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "imported".into());
    let name = opt.name.clone().unwrap_or_else(|| src_path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| id.clone()));
    let toml = format!(
        "# Made by sor-extract --character from {src}: a model drawn in place of\n\
         # {who} while F1 > Display > Characters picks it. Renderer only:\n\
         # the game's skeleton, animations, hits and collisions stay as they are.\n\
         [mod]\nid = {idq}\nname = {nameq}\nversion = \"1.0.0\"\nauthor = \"(see the model's licence)\"\n\
         description = {desc}\ngameplay = false\napi = 1\n\n[look]\ncharacter = \"{ch}\"\n",
        src = src_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        who = opt.character.display(),
        idq = toml_str(&id),
        nameq = toml_str(&name),
        desc = toml_str(&format!("{name} as {} (imported model, renderer only).", opt.character.display())),
        ch = opt.character.id(),
    );
    let tp = mod_dir.join("mod.toml");
    std::fs::write(&tp, toml).map_err(|e| format!("{}: {e}", tp.display()))?;
    rep.log.push(format!("{} vertices, {} triangles, {} materials, atlas {}x{}", src.verts.len(), src.tris.len(), atlas.tiles.iter().filter(|t| t.is_some()).count(), atlas.size, atlas.size));
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_map_to_slots() {
        assert_eq!(slot_of_name("mixamorig:LeftForeArm"), Some(Slot::LowerArm(Side::L)));
        assert_eq!(slot_of_name("mixamorig:RightArm"), Some(Slot::UpperArm(Side::R)));
        assert_eq!(slot_of_name("mixamorig:LeftUpLeg"), Some(Slot::UpperLeg(Side::L)));
        assert_eq!(slot_of_name("mixamorig:RightLeg"), Some(Slot::LowerLeg(Side::R)));
        assert_eq!(slot_of_name("mixamorig:Hips"), Some(Slot::Hips));
        assert_eq!(slot_of_name("upperarm_l"), Some(Slot::UpperArm(Side::L)));
        assert_eq!(slot_of_name("lowerarm_twist_01_l"), None);
        assert_eq!(slot_of_name("calf_r"), Some(Slot::LowerLeg(Side::R)));
        assert_eq!(slot_of_name("clavicle_l"), Some(Slot::Shoulder(Side::L)));
        assert_eq!(slot_of_name("pelvis"), Some(Slot::Hips));
        assert_eq!(slot_of_name("DEF-forearm.L"), Some(Slot::LowerArm(Side::L)));
        assert_eq!(slot_of_name("DEF-thigh.R"), Some(Slot::UpperLeg(Side::R)));
        assert_eq!(slot_of_name("J_Bip_L_UpperArm"), Some(Slot::UpperArm(Side::L)));
        assert_eq!(slot_of_name("J_Bip_R_LowerLeg"), Some(Slot::LowerLeg(Side::R)));
        assert_eq!(slot_of_name("Bip01 L Thigh"), Some(Slot::UpperLeg(Side::L)));
        assert_eq!(slot_of_name("Bip01 R Forearm"), Some(Slot::LowerArm(Side::R)));
        assert_eq!(slot_of_name("mixamorig:LeftHandIndex1"), None);
        assert_eq!(slot_of_name("mixamorig:HeadTop_End"), None);
        assert_eq!(slot_of_name("Head"), Some(Slot::Head));
        assert_eq!(slot_of_name("foot_l"), Some(Slot::Foot(Side::L)));
        assert!(is_spine_name("mixamorig:Spine2"));
        assert!(is_spine_name("spine_03"));
    }

    #[test]
    fn rotation_takes_a_to_b() {
        for (a, b) in [([0.0, 0.0, -1.0], [1.0, 0.0, 0.0]), ([0.3, 0.1, -1.0], [-1.0, 0.2, 0.1]), ([0.0, 0.0, 1.0], [0.0, 0.0, -1.0])] {
            let r = rot_between(a, b);
            let got = rot_apply(&r, norm(a));
            let want = norm(b);
            assert!(len(sub(got, want)) < 1e-4, "{got:?} vs {want:?}");
        }
    }
}

/// The enemies and NPCs of the installed game in `game` that can take an
/// imported model: their own body model has a humanoid skeleton and
/// textures. Ids (`ch05`, `g01_01`), sorted.
pub fn targets(game: &Path) -> Result<Vec<String>, String> {
    let names = std::fs::read(game.join("disc").join("SLES_529.50")).map(|e| pack::file_names(&e)).unwrap_or_default();
    let files: Vec<usize> = (0..1000).filter(|n| game.join("IMAGE0").join(format!("{n:04}.bin")).exists()).collect();
    if files.is_empty() {
        return Err(format!("{}: no IMAGE0 files (install the game first)", game.display()));
    }
    let mut out: std::collections::BTreeSet<String> = Default::default();
    models::scan(&names, &files, &mut |n| std::fs::read(game.join("IMAGE0").join(format!("{n:04}.bin"))).ok(), &mut |_, _| {}, &mut |f| {
        let name = f.entry.model.to_ascii_lowercase();
        let Some(rest) = name.strip_prefix("enemies-and-npcs/") else { return Ok(()) };
        let mut it = rest.split('/');
        let (Some(folder), Some(leaf)) = (it.next(), it.next()) else { return Ok(()) };
        if folder != leaf || !f.entry.first || f.texture.is_none() || out.contains(folder) {
            return Ok(());
        }
        if Character::parse(folder).is_none() {
            return Ok(());
        }
        if let Some(m) = model::parse(&f.link.data) {
            if game_slots(&m).is_ok() {
                out.insert(folder.to_string());
            }
        }
        Ok(())
    })?;
    Ok(out.into_iter().collect())
}
