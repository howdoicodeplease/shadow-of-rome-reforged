//! Export every texture of the installed game, sorted into folders.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::oim::{self, Image};
use crate::pack;

/// Where a texture was found.
#[derive(Debug, Clone)]
pub struct Source {
    /// `IMAGE0` file number.
    pub file: usize,
    /// Its original path (`\Area\stage01\area016.ldt`), may be empty.
    pub name: String,
    pub part: usize,
    pub kind: u8,
    pub group: u8,
    pub res: u8,
    pub sub: u8,
    pub pix: usize,
    pub palette: usize,
}

/// One texture (one id) and every place it is used.
pub struct Found {
    pub image: Image,
    pub sources: Vec<Source>,
}

/// Lowercase file stem of an original path (`area016`).
pub fn stem(name: &str) -> String {
    let base = name.rsplit('\\').next().unwrap_or(name);
    base.split('.').next().unwrap_or(base).to_ascii_lowercase()
}

/// The folder (relative, `/`-separated) a single use of a texture belongs
/// in, and its priority (lower wins when a texture is used in several).
pub fn folder_of(s: &Source) -> (u8, String) {
    let n = s.name.replace('\\', "/");
    let parts: Vec<&str> = n.split('/').filter(|p| !p.is_empty()).collect();
    let top = parts.first().map(|p| p.to_ascii_lowercase()).unwrap_or_default();
    let st = stem(&s.name);
    // Characters and weapons first: they are shared between levels.
    if s.kind == 0x90 || s.kind == 0x8b || top == "pld" {
        if st.starts_with("wp") {
            return (2, format!("weapons-and-armour/{st}"));
        }
        return (0, format!("player/{st}"));
    }
    let model_tex = matches!(s.kind, 0x80 | 0xc0 | 0x84);
    if model_tex {
        match s.group {
            0x02 => return (1, format!("enemies-and-npcs/ch{:02x}", s.res)),
            0x04 => return (2, format!("weapons-and-armour/wp{:02x}", s.res)),
            0x01 => return (1, format!("enemies-and-npcs/g01_{:02x}", s.res)),
            _ => {}
        }
    }
    if top == "area" {
        let stage = parts.get(1).map(|p| p.to_ascii_lowercase()).unwrap_or_default();
        let ui_kind = matches!(s.kind, 0x81 | 0x91 | 0x93 | 0x97 | 0x9a | 0x9c) || matches!(s.group, 0x10..=0x13 | 0x1f | 0x23);
        if ui_kind {
            return (3, format!("ui/levels/{stage}/{st}"));
        }
        let sub = if model_tex && s.group == 0x08 { "/objects" } else { "" };
        return (4, format!("levels/{stage}/{st}{sub}"));
    }
    if n.is_empty() {
        return (5, format!("other/IMAGE0-{:04}", s.file));
    }
    let dir = parts[..parts.len().saturating_sub(1)].iter().map(|p| p.to_ascii_lowercase()).collect::<Vec<_>>().join("/");
    (3, if dir.is_empty() { format!("ui/{st}") } else { format!("ui/{dir}/{st}") })
}

/// The folder for a texture used in several places: the highest priority
/// use; level textures used in several areas go to the stage's `_shared`
/// (or `levels/_shared` across stages).
pub fn place(sources: &[Source]) -> String {
    let mut best: Option<(u8, String)> = None;
    let mut level_dirs: Vec<String> = Vec::new();
    for s in sources {
        let (p, f) = folder_of(s);
        if p == 4 {
            let area = f.trim_end_matches("/objects").to_string();
            if !level_dirs.contains(&area) {
                level_dirs.push(area);
            }
        }
        if best.as_ref().is_none_or(|(bp, _)| p < *bp) {
            best = Some((p, f));
        }
    }
    let (p, f) = best.unwrap_or((5, "other".into()));
    if p == 4 && level_dirs.len() > 1 {
        let stages: Vec<&str> = level_dirs.iter().filter_map(|d| d.split('/').nth(1)).collect();
        let objects = f.ends_with("/objects");
        let base = if stages.iter().all(|s| *s == stages[0]) { format!("levels/{}/_shared", stages[0]) } else { "levels/_shared".into() };
        return if objects { format!("{base}/objects") } else { base };
    }
    f
}

/// Reads every `IMAGE0` file under `game` and collects its textures by id.
pub fn scan(game: &Path, progress: &mut dyn FnMut(usize, usize)) -> Result<BTreeMap<u64, Found>, String> {
    let names = std::fs::read(game.join("disc").join("SLES_529.50")).map(|e| pack::file_names(&e)).unwrap_or_default();
    let dir = game.join("IMAGE0");
    let mut files: Vec<(usize, PathBuf)> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e} (install the game first)", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let n = p.file_stem()?.to_str()?.parse().ok()?;
            Some((n, p))
        })
        .collect();
    files.sort();
    let total = files.len();
    // Decode files on all cores; merge in file order so output is stable.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: std::sync::Mutex<Vec<(usize, Vec<(Image, Source)>)>> = std::sync::Mutex::new(Vec::new());
    let done = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((num, path)) = files.get(i) else { break };
                let name = names.get(*num).cloned().unwrap_or_default();
                let found = scan_file(*num, &name, path);
                results.lock().unwrap().push((i, found));
                done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            });
        }
        loop {
            let d = done.load(std::sync::atomic::Ordering::Relaxed);
            progress(d, total);
            if d >= total {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|r| r.0);
    let mut out: BTreeMap<u64, Found> = BTreeMap::new();
    for (_, list) in results {
        for (img, src) in list {
            out.entry(img.id).or_insert_with(|| Found { image: img, sources: Vec::new() }).sources.push(src);
        }
    }
    Ok(out)
}

/// Every texture in one `IMAGE0` file (nothing when it has none).
pub fn of_file(path: &Path) -> Vec<Image> {
    scan_file(0, "", path).into_iter().map(|(img, _)| img).collect()
}

fn scan_file(num: usize, name: &str, path: &Path) -> Vec<(Image, Source)> {
    let Ok(b) = std::fs::read(path) else { return Vec::new() };
    let mut out = Vec::new();
    let Some(parts) = pack::link(&b) else { return out };
    for (pi, p) in parts.iter().enumerate() {
        if !oim::is_oim(&p.data) {
            continue;
        }
        for img in oim::decode(&p.data) {
            let src = Source {
                file: num,
                name: name.to_string(),
                part: pi,
                kind: p.kind,
                group: p.group,
                res: p.id,
                sub: p.sub,
                pix: img.pix,
                palette: img.palette,
            };
            out.push((img, src));
        }
    }
    out
}

/// GS alpha (0..=0x80) to PNG alpha, as the texture dump writes it.
fn alpha_out(a: u32) -> u8 {
    (a * 2).min(255) as u8
}

pub fn write_png(path: &Path, w: u32, h: u32, texels: &[u32]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    let mut data = Vec::with_capacity(texels.len() * 4);
    for &t in texels {
        data.extend_from_slice(&[t as u8, (t >> 8) as u8, (t >> 16) as u8, alpha_out(t >> 24)]);
    }
    wr.write_image_data(&data).map_err(|e| e.to_string())
}

/// Writes `textures/<folder>/<id>.png` for every texture plus
/// `textures/index.csv` (every use of every id). Returns the count.
pub fn export(found: &BTreeMap<u64, Found>, out: &Path, progress: &mut dyn FnMut(usize, usize)) -> Result<usize, String> {
    let root = out.join("textures");
    std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut csv = String::from("id,folder,width,height,format,palette,image0_file,original_name,part,kind,group,res,sub,picture\n");
    let mut by_folder: HashMap<String, usize> = HashMap::new();
    let list: Vec<(&u64, &Found)> = found.iter().collect();
    let total = list.len();
    let jobs: Vec<(String, &Found)> = list
        .iter()
        .map(|(_, f)| (place(&f.sources), *f))
        .collect();
    for (folder, f) in &jobs {
        *by_folder.entry(folder.clone()).or_default() += 1;
        for s in &f.sources {
            csv.push_str(&format!(
                "{:016x},{},{},{},{},{},{:04},{},{},{:02x},{:02x},{:02x},{:02x},{}\n",
                f.image.id,
                folder,
                f.image.width,
                f.image.height,
                psm_name(f.image.psm),
                s.palette,
                s.file,
                s.name.replace(',', "_"),
                s.part,
                s.kind,
                s.group,
                s.res,
                s.sub,
                s.pix
            ));
        }
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::atomic::AtomicUsize::new(0);
    let err: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((folder, f)) = jobs.get(i) else { break };
                let dir = root.join(folder);
                let p = dir.join(format!("{:016x}.png", f.image.id));
                let r = std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("{}: {e}", dir.display()))
                    .and_then(|_| write_png(&p, f.image.width, f.image.height, &f.image.texels));
                if let Err(e) = r {
                    *err.lock().unwrap() = Some(e);
                }
                done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            });
        }
        loop {
            let d = done.load(std::sync::atomic::Ordering::Relaxed);
            progress(d, total);
            if d >= total {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    });
    if let Some(e) = err.into_inner().unwrap() {
        return Err(e);
    }
    std::fs::write(root.join("index.csv"), csv).map_err(|e| e.to_string())?;
    let mut summary: Vec<_> = by_folder.into_iter().collect();
    summary.sort();
    let mut text = String::from("# Textures per folder (see index.csv for where each one is used)\n");
    for (f, n) in summary {
        text.push_str(&format!("{n:6}  {f}\n"));
    }
    std::fs::write(root.join("folders.txt"), text).map_err(|e| e.to_string())?;
    Ok(total)
}

pub fn psm_name(p: u8) -> &'static str {
    match p {
        0x00 => "CT32",
        0x01 => "CT24",
        0x02 => "CT16",
        0x0a => "CT16S",
        0x13 => "T8",
        0x14 => "T4",
        0x1b => "T8H",
        0x24 => "T4HL",
        0x2c => "T4HH",
        _ => "other",
    }
}
