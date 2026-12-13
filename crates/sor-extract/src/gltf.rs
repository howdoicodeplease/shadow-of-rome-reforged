//! A small glTF 2.0 writer (`.gltf` + `.bin`, textures as PNG files beside
//! them), enough for the game's models: positions, normals, UVs, prelit
//! colours, two-joint skinning and a translation-only bind skeleton.

use std::fmt::Write as _;
use std::path::Path;

use crate::model::{joint_world, Model};

/// A texture a primitive uses: the PNG file name (relative to the
/// `.gltf`), or `None` when the model's texture was not found.
pub type TexName = Option<String>;

#[derive(Default)]
struct Buf {
    bin: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
}

impl Buf {
    fn view(&mut self, data: &[u8], target: Option<u32>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let off = self.bin.len();
        self.bin.extend_from_slice(data);
        let t = target.map(|t| format!(",\"target\":{t}")).unwrap_or_default();
        self.views.push(format!("{{\"buffer\":0,\"byteOffset\":{off},\"byteLength\":{}{t}}}", data.len()));
        self.views.len() - 1
    }

    fn floats(&mut self, v: &[f32], comps: usize, ty: &str, minmax: bool, target: Option<u32>) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let count = v.len() / comps;
        let mut mm = String::new();
        if minmax && count > 0 {
            let mut lo = vec![f32::MAX; comps];
            let mut hi = vec![f32::MIN; comps];
            for c in v.chunks(comps) {
                for k in 0..comps {
                    lo[k] = lo[k].min(c[k]);
                    hi[k] = hi[k].max(c[k]);
                }
            }
            let f = |x: &[f32]| x.iter().map(|v| fmt_f(*v)).collect::<Vec<_>>().join(",");
            mm = format!(",\"min\":[{}],\"max\":[{}]", f(&lo), f(&hi));
        }
        self.accessors.push(format!("{{\"bufferView\":{view},\"componentType\":5126,\"count\":{count},\"type\":\"{ty}\"{mm}}}"));
        self.accessors.len() - 1
    }

    fn u16s(&mut self, v: &[u16], ty: &str, count: usize, target: Option<u32>) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        self.accessors.push(format!("{{\"bufferView\":{view},\"componentType\":5123,\"count\":{count},\"type\":\"{ty}\"}}"));
        self.accessors.len() - 1
    }

    fn u32s(&mut self, v: &[u32]) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(34963));
        self.accessors.push(format!("{{\"bufferView\":{view},\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}", v.len()));
        self.accessors.len() - 1
    }
}

fn fmt_f(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "/").replace('"', "'")
}

/// Writes `dir/name.gltf` and `dir/name.bin`. `tex(tex_no, clut)` names
/// the PNG for a primitive (written by the caller into `dir`).
pub fn write(model: &Model, dir: &Path, name: &str, tex: &dyn Fn(u8, u8) -> TexName) -> Result<(), String> {
    let mut buf = Buf::default();
    let skinned = !model.joints.is_empty() && model.parts.iter().flatten().all(|p| !p.joints.is_empty());
    let mut materials: Vec<(TexName, String, bool)> = Vec::new();
    let mut images: Vec<String> = Vec::new();
    let mut meshes = Vec::new();
    for (pi, part) in model.parts.iter().enumerate() {
        let mut prims = Vec::new();
        for p in part {
            let pos: Vec<f32> = p.pos.iter().flatten().copied().collect();
            let nrm: Vec<f32> = p
                .normal
                .iter()
                .flat_map(|n| {
                    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    if l > 1e-6 && l.is_finite() {
                        [n[0] / l, n[1] / l, n[2] / l]
                    } else {
                        [0.0, 1.0, 0.0]
                    }
                })
                .collect();
            let uv: Vec<f32> = p.uv.iter().flatten().copied().collect();
            let a_pos = buf.floats(&pos, 3, "VEC3", true, Some(34962));
            let a_nrm = buf.floats(&nrm, 3, "VEC3", false, Some(34962));
            let a_uv = buf.floats(&uv, 2, "VEC2", false, Some(34962));
            let mut attrs = format!("\"POSITION\":{a_pos},\"NORMAL\":{a_nrm},\"TEXCOORD_0\":{a_uv}");
            if !p.color.is_empty() {
                let c: Vec<f32> = p.color.iter().flatten().copied().collect();
                let a = buf.floats(&c, 4, "VEC4", false, Some(34962));
                let _ = write!(attrs, ",\"COLOR_0\":{a}");
            }
            if skinned {
                let j: Vec<u16> = p
                    .joints
                    .iter()
                    .zip(&p.weights)
                    .flat_map(|(j, w)| [if w[0] > 0.0 { j[0] } else { 0 }, if w[1] > 0.0 { j[1] } else { 0 }, 0, 0])
                    .collect();
                let w: Vec<f32> = p.weights.iter().flat_map(|w| [w[0], w[1], 0.0, 0.0]).collect();
                let aj = buf.u16s(&j, "VEC4", p.joints.len(), Some(34962));
                let aw = buf.floats(&w, 4, "VEC4", false, Some(34962));
                let _ = write!(attrs, ",\"JOINTS_0\":{aj},\"WEIGHTS_0\":{aw}");
            }
            let ai = buf.u32s(&p.indices);
            let t = tex(p.tex_no, p.clut);
            let key = format!("{t:?}{}", p.alpha);
            let mi = match materials.iter().position(|m| m.1 == key) {
                Some(i) => i,
                None => {
                    materials.push((t, key, p.alpha));
                    materials.len() - 1
                }
            };
            prims.push(format!("{{\"attributes\":{{{attrs}}},\"indices\":{ai},\"material\":{mi},\"mode\":4}}"));
        }
        if !prims.is_empty() {
            meshes.push((pi, prims.join(",")));
        }
    }
    // Materials, textures, images.
    let mut mats = Vec::new();
    let mut texs = Vec::new();
    for (t, _, alpha) in &materials {
        match t {
            Some(file) => {
                let ii = images.iter().position(|i| i == file).unwrap_or_else(|| {
                    images.push(file.clone());
                    images.len() - 1
                });
                texs.push(format!("{{\"sampler\":0,\"source\":{ii}}}"));
                let am = if *alpha { "\"alphaMode\":\"MASK\",\"alphaCutoff\":0.25," } else { "" };
                mats.push(format!(
                    "{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorTexture\":{{\"index\":{}}},\"metallicFactor\":0,\"roughnessFactor\":1}},{am}\"doubleSided\":true}}",
                    esc(file.trim_end_matches(".png")),
                    texs.len() - 1
                ));
            }
            None => mats.push("{\"name\":\"untextured\",\"pbrMetallicRoughness\":{\"metallicFactor\":0,\"roughnessFactor\":1},\"doubleSided\":true}".into()),
        }
    }
    // Nodes: joints first (0..J), then one node per mesh.
    let mut nodes = Vec::new();
    let mut scene_roots = Vec::new();
    let mut skin = String::new();
    let jn = model.joints.len();
    let mut roots: Vec<String> = Vec::new();
    if skinned {
        let world = joint_world(&model.joints);
        for (j, jt) in model.joints.iter().enumerate() {
            let kids: Vec<String> = model.joints.iter().enumerate().filter(|(_, c)| c.parent == Some(j)).map(|(k, _)| k.to_string()).collect();
            let ch = if kids.is_empty() { String::new() } else { format!(",\"children\":[{}]", kids.join(",")) };
            nodes.push(format!(
                "{{\"name\":\"joint{j:02}\",\"translation\":[{},{},{}]{ch}}}",
                fmt_f(jt.offset[0]),
                fmt_f(jt.offset[1]),
                fmt_f(jt.offset[2])
            ));
            if jt.parent.is_none() {
                roots.push(j.to_string());
            }
        }
        // One armature node over the root joints: glTF wants the joints
        // to share a root, and some skeletons have several.
        nodes.push(format!("{{\"name\":\"armature\",\"children\":[{}]}}", roots.join(",")));
        scene_roots.push(jn);
        let ibm: Vec<f32> = world
            .iter()
            .flat_map(|w| [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -w[0], -w[1], -w[2], 1.0])
            .collect();
        let a = buf.floats(&ibm, 16, "MAT4", false, None);
        let joints: Vec<String> = (0..jn).map(|j| j.to_string()).collect();
        skin = format!(
            ",\"skins\":[{{\"inverseBindMatrices\":{a},\"joints\":[{}]{}}}]",
            joints.join(","),
            format!(",\"skeleton\":{jn}")
        );
    }
    let base = if skinned { jn + 1 } else { 0 };
    let mut mesh_json = Vec::new();
    for (k, (pi, prims)) in meshes.iter().enumerate() {
        mesh_json.push(format!("{{\"name\":\"part{pi:02}\",\"primitives\":[{prims}]}}"));
        let s = if skinned { ",\"skin\":0" } else { "" };
        nodes.push(format!("{{\"name\":\"part{pi:02}\",\"mesh\":{k}{s}}}"));
        scene_roots.push(base + k);
    }
    let bin_name = format!("{name}.bin");
    let imgs: Vec<String> = images.iter().map(|i| format!("{{\"uri\":\"{}\"}}", esc(i))).collect();
    let roots: Vec<String> = scene_roots.iter().map(|r| r.to_string()).collect();
    if mesh_json.is_empty() {
        return Err("no geometry".into());
    }
    let mut json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"Shadow of Rome: Reforged extractor\"}},\"scene\":0,\"scenes\":[{{\"name\":\"{}\",\"nodes\":[{}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}]",
        esc(name),
        roots.join(","),
        nodes.join(","),
        mesh_json.join(","),
        mats.join(",")
    );
    if !texs.is_empty() {
        let _ = write!(
            json,
            ",\"samplers\":[{{\"magFilter\":9729,\"minFilter\":9987,\"wrapS\":10497,\"wrapT\":10497}}],\"textures\":[{}],\"images\":[{}]",
            texs.join(","),
            imgs.join(",")
        );
    }
    let _ = write!(
        json,
        "{skin},\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"uri\":\"{}\",\"byteLength\":{}}}]}}",
        buf.accessors.join(","),
        buf.views.join(","),
        esc(&bin_name),
        buf.bin.len()
    );
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(dir.join(&bin_name), &buf.bin).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{name}.gltf")), json).map_err(|e| e.to_string())
}
