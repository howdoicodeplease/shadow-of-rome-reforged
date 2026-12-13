//! Model swaps: edited glTF models (named like the export names them)
//! built into new `IMAGE0` files, for the mod loader's file overlay.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::{import, models, pack};

/// One edited model: the export's name for it (`enemies-and-npcs/ch05/ch05`,
/// or just `ch05` when that is unique) and its glTF / glb file.
#[derive(Debug, Clone)]
pub struct Swap {
    pub model: String,
    pub gltf: PathBuf,
}

/// A rebuilt `IMAGE0` file.
#[derive(Debug, Clone)]
pub struct Built {
    pub file: usize,
    pub bytes: Vec<u8>,
}

/// What happened, for the mods log.
#[derive(Debug, Default, Clone)]
pub struct Outcome {
    pub built: Vec<Built>,
    pub log: Vec<String>,
    pub errors: Vec<String>,
}

fn norm(s: &str) -> String {
    let s = s.replace('\\', "/").to_ascii_lowercase();
    let s = s.trim_matches('/');
    let s = s.strip_suffix(".gltf").or_else(|| s.strip_suffix(".glb")).unwrap_or(s);
    s.to_string()
}

/// Builds every swap. `files`: the `IMAGE0` file numbers to look in,
/// `read(n)`: file n's bytes (after other mods' file replacements),
/// `names`: [`pack::file_names`].
pub fn build(
    names: &[String],
    files: &[usize],
    read: &mut dyn FnMut(usize) -> Option<Vec<u8>>,
    swaps: &[Swap],
    progress: &mut dyn FnMut(usize, usize),
) -> Outcome {
    let mut out = Outcome::default();
    if swaps.is_empty() {
        return out;
    }
    let wanted: Vec<String> = swaps.iter().map(|s| norm(&s.model)).collect();
    let stem = |m: &str| m.rsplit('/').next().unwrap_or(m).to_string();
    // Every use of a wanted model (full name or last component), with the
    // part bytes of its first copy.
    let mut uses: Vec<models::Entry> = Vec::new();
    let mut data: HashMap<String, (Vec<u8>, Option<Vec<u8>>)> = HashMap::new();
    let r = models::scan(names, files, read, progress, &mut |f| {
        let m = f.entry.model.to_ascii_lowercase();
        let s = stem(&m);
        if wanted.iter().any(|w| *w == m || *w == s) {
            uses.push(f.entry.clone());
            data.entry(m).or_insert_with(|| (f.link.data.clone(), f.texture.map(|t| t.data.clone())));
        }
        Ok(())
    });
    if let Err(e) = r {
        out.errors.push(e);
        return out;
    }
    // Swap -> model name.
    let mut per_file: HashMap<usize, Vec<(usize, Vec<u8>)>> = HashMap::new();
    for (sw, w) in swaps.iter().zip(&wanted) {
        let mut cands: Vec<String> = data.keys().filter(|m| *m == w).cloned().collect();
        if cands.is_empty() {
            cands = data.keys().filter(|m| stem(m) == *w).cloned().collect();
        }
        cands.sort();
        let model = match cands.len() {
            1 => cands.remove(0),
            0 => {
                out.errors.push(format!(
                    "{}: no game model is called {w} (use the name and folder the export gave it, like enemies-and-npcs/ch05/ch05.gltf)",
                    sw.gltf.display()
                ));
                continue;
            }
            _ => {
                out.errors.push(format!("{}: {w} is the name of several models ({}); put it in the same folder the export did", sw.gltf.display(), cands.join(", ")));
                continue;
            }
        };
        let (raw, tex) = &data[&model];
        match import::rebuild(raw, tex.as_deref(), &sw.gltf) {
            Ok((bytes, rep)) => {
                let parts: Vec<String> = rep.parts.iter().map(|(p, t, v)| format!("part{p:02} {t} triangles ({v} vertices)")).collect();
                let targets: Vec<&models::Entry> = uses.iter().filter(|e| e.model.to_ascii_lowercase() == model).collect();
                out.log.push(format!(
                    "models: {model} <- {}: {} in {} file(s)",
                    sw.gltf.display(),
                    if parts.is_empty() { "nothing changed".to_string() } else { parts.join(", ") },
                    targets.len()
                ));
                for n in rep.notes {
                    out.log.push(format!("models: {model}: {n}"));
                }
                for e in targets {
                    per_file.entry(e.file).or_default().push((e.part, bytes.clone()));
                }
            }
            Err(e) => out.errors.push(format!("{}: {e}", sw.gltf.display())),
        }
    }
    let mut nums: Vec<usize> = per_file.keys().copied().collect();
    nums.sort_unstable();
    for n in nums {
        let Some(mut b) = read(n) else {
            out.errors.push(format!("IMAGE0/{n:04}: could not read it"));
            continue;
        };
        for (part, raw) in &per_file[&n] {
            let stored = if pack::is_packed(&b, *part) { pack::cpk0(raw) } else { raw.clone() };
            match pack::link_replace(&b, *part, &stored) {
                Some(nb) => b = nb,
                None => out.errors.push(format!("IMAGE0/{n:04}: entry {part} is not in the pack")),
            }
        }
        out.built.push(Built { file: n, bytes: b });
    }
    out
}

/// Every `.gltf` / `.glb` under `dir` (a mod's `models` folder), named by
/// its path inside it without the extension.
pub fn find(dir: &std::path::Path) -> Vec<Swap> {
    fn walk(root: &std::path::Path, d: &std::path::Path, out: &mut Vec<Swap>, depth: usize) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 8 {
                    walk(root, &p, out, depth + 1);
                }
                continue;
            }
            let ext = p.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase);
            if !matches!(ext.as_deref(), Some("gltf" | "glb")) {
                continue;
            }
            if let Ok(rel) = p.strip_prefix(root) {
                out.push(Swap { model: norm(&rel.to_string_lossy()), gltf: p.clone() });
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out, 0);
    out.sort_by(|a, b| a.model.cmp(&b.model));
    out
}
