//! Export every model of the installed game as glTF, sorted like the
//! textures (player, enemies, weapons, levels), each with its textures as
//! PNGs named by their texture-pack id.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::oim::{self, Image};
use crate::textures::{folder_of, stem, write_png, Source};
use crate::{gltf, model, pack};

/// Model kinds in `LINK` packs and the texture part each one uses.
fn is_model_kind(k: u8) -> bool {
    matches!(k, 0x84 | 0x8b | 0xc0 | 0x18)
}

fn texture_kind(model_kind: u8) -> u8 {
    match model_kind {
        0x8b => 0x90,
        0x18 => 0x17,
        _ => 0x80,
    }
}

fn hash(data: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for d in data {
        for &b in *d {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        h = h.rotate_left(7) ^ d.len() as u64;
    }
    h
}

/// Writes `models/<folder>/<name>/<name>.gltf` for every model, plus
/// `models/index.csv`. Returns the number written.
pub fn export(game: &Path, out: &Path, progress: &mut dyn FnMut(usize, usize)) -> Result<usize, String> {
    let names = std::fs::read(game.join("disc").join("SLES_529.50")).map(|e| pack::file_names(&e)).unwrap_or_default();
    let dir = game.join("IMAGE0");
    let mut files: Vec<(usize, PathBuf)> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e} (install the game first)", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            Some((p.file_stem()?.to_str()?.parse().ok()?, p))
        })
        .collect();
    files.sort();
    let root = out.join("models");
    std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut seen: HashMap<u64, String> = HashMap::new();
    let mut used_dirs: HashSet<String> = HashSet::new();
    let mut csv = String::from("model,image0_file,original_name,part,kind,group,res,sub,parts,joints,triangles,same_as\n");
    let mut count = 0;
    for (fi, (num, path)) in files.iter().enumerate() {
        progress(fi, files.len());
        let Ok(b) = std::fs::read(path) else { continue };
        let Some(parts) = pack::link(&b) else { continue };
        let name = names.get(*num).cloned().unwrap_or_default();
        for (pi, p) in parts.iter().enumerate() {
            if !is_model_kind(p.kind) || !model::is_model(&p.data) {
                continue;
            }
            // Its texture file: same key with the texture kind; attached
            // models (0xc0) use their parent's (`custom` = parent group, id).
            let tk = texture_kind(p.kind);
            let tex_part = parts
                .iter()
                .find(|t| t.kind == tk && t.group == p.group && t.id == p.id && t.sub == p.sub && oim::is_oim(&t.data))
                .or_else(|| parts.iter().find(|t| t.kind == tk && t.group == p.group && t.id == p.id && oim::is_oim(&t.data)))
                .or_else(|| {
                    let (g, i) = ((p.custom & 0xff) as u8, ((p.custom >> 8) & 0xff) as u8);
                    parts.iter().find(|t| t.kind == 0x80 && t.group == g && t.id == i && oim::is_oim(&t.data))
                })
                .or_else(|| if p.kind == 0x18 { parts.iter().find(|t| t.kind == 0x17 && oim::is_oim(&t.data)) } else { None });
            let key = hash(&[&p.data, tex_part.map_or(&[][..], |t| &t.data[..])]);
            let src = Source {
                file: *num,
                name: name.clone(),
                part: pi,
                kind: if p.kind == 0xc0 { 0x84 } else { p.kind },
                group: if p.kind == 0xc0 { (p.custom & 0xff) as u8 } else { p.group },
                res: if p.kind == 0xc0 { ((p.custom >> 8) & 0xff) as u8 } else { p.id },
                sub: p.sub,
                pix: 0,
                palette: 0,
            };
            let (_, folder) = folder_of(&src);
            let mname = match p.kind {
                0x18 => format!("{}_level", stem(&name)),
                0x8b => format!("{}_body", stem(&name)),
                0xc0 => format!("attach_{:02x}{:02x}_{:02x}", p.group, p.id, p.sub),
                _ => {
                    let pre = match p.group {
                        0x02 => "ch",
                        0x04 => "wp",
                        0x08 => "om",
                        0x01 => "g01_",
                        _ => "md",
                    };
                    if p.sub == 0 { format!("{pre}{:02x}", p.id) } else { format!("{pre}{:02x}_{:02x}", p.id, p.sub) }
                }
            };
            let Some(m) = model::parse(&p.data) else { continue };
            let tris: usize = m.parts.iter().flatten().map(|x| x.indices.len() / 3).sum();
            let rel = format!("{folder}/{mname}");
            let line = |same: &str| {
                format!(
                    "{rel},{num:04},{},{pi},{:02x},{:02x},{:02x},{:02x},{},{},{tris},{same}\n",
                    name.replace(',', "_"),
                    p.kind,
                    p.group,
                    p.id,
                    p.sub,
                    m.parts.len(),
                    m.joints.len()
                )
            };
            if let Some(first) = seen.get(&key) {
                csv.push_str(&line(first));
                continue;
            }
            if tris == 0 {
                continue;
            }
            // Same name, different content (a level's version of an enemy):
            // keep both, numbered.
            let mut rel_u = rel.clone();
            let mut k = 2;
            while used_dirs.contains(&rel_u) {
                rel_u = format!("{rel}_{k}");
                k += 1;
            }
            used_dirs.insert(rel_u.clone());
            let mdir = root.join(&folder);
            let images: Vec<Image> = tex_part.map(|t| oim::decode(&t.data)).unwrap_or_default();
            let written: std::cell::RefCell<HashSet<u64>> = Default::default();
            let err: std::cell::RefCell<Option<String>> = Default::default();
            let mname_u = rel_u.rsplit('/').next().unwrap_or(&mname).to_string();
            std::fs::create_dir_all(&mdir).map_err(|e| format!("{}: {e}", mdir.display()))?;
            let tex = |tex_no: u8, clut: u8| -> gltf::TexName {
                let img = images
                    .iter()
                    .find(|i| i.pix == tex_no as usize && i.palette == clut as usize)
                    .or_else(|| images.iter().find(|i| i.pix == tex_no as usize))?;
                let file = format!("{:016x}.png", img.id);
                if written.borrow_mut().insert(img.id) {
                    if let Err(e) = write_png(&mdir.join(&file), img.width, img.height, &img.texels) {
                        *err.borrow_mut() = Some(e);
                    }
                }
                Some(file)
            };
            gltf::write(&m, &mdir, &mname_u, &tex)?;
            if let Some(e) = err.into_inner() {
                return Err(e);
            }
            seen.insert(key, rel_u.clone());
            csv.push_str(&line(""));
            count += 1;
        }
    }
    progress(files.len(), files.len());
    std::fs::write(root.join("index.csv"), csv).map_err(|e| e.to_string())?;
    Ok(count)
}
