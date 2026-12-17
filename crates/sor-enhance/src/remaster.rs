//! The remastered texture set (`mods/remastered-textures`): every texture
//! of the game upscaled 4x by 4xTextureDAT2 (Philip Hofmann, CC-BY-4.0), a
//! model trained on game textures, run on the player's GPU through ONNX
//! Runtime (DirectML on Windows, the CPU elsewhere).
//!
//! Only the colour is written: the material maps come from the PBR pack
//! (`mods/pbr-materials`, Make materials.bat), and the game picks the set
//! in F1 > Display > World > Textures (`sor_mod::texpack::COLOUR_SET`).
//!
//! Each texture is padded before it is upscaled, so its edges come out
//! clean: level textures repeat (wrap), others clamp. The image is cut into
//! fixed-size tiles so the GPU runs one graph shape for every texture.
//! Alpha comes from the original, scaled up, as in the first set.
//! Resumes: finished textures are skipped.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{download, read_png_rgba, sha256_file, unpack, write_png, Progress};

/// The pack mod this writes.
pub const REMASTER_MOD: &str = "remastered-textures";

const MOD_TOML: &str = r#"# Made on this PC by the enhance step (reforged --enhance remaster) from the
# game's own textures: each one upscaled 4x by 4xTextureDAT2 (Philip
# Hofmann, CC-BY-4.0, https://openmodeldb.info/models/4x-TextureDAT2-otf).
# Choose it in F1 > Display > World > Textures.
[mod]
id = "remastered-textures"
name = "Remastered textures (4x, game-texture model)"
version = "1.0.0"
author = "Shadow of Rome: Reforged enhance step; model by Philip Hofmann (CC-BY-4.0)"
description = "Every texture 4x sharper, upscaled on this PC by a model trained on game textures."
gameplay = false
api = 1
"#;

const MODEL_URL: &str = "https://github.com/Phhofm/models/releases/download/4xTextureDAT2_otf/4xTextureDAT2_otf_fp32_opset17.onnx";
const MODEL_SHA256: &str = "1983ca762d159b33e029e36adfca3b90b7d934321f0d64ffb0a2ca692f682559";
const MODEL_FILE: &str = "4xTextureDAT2_otf_fp32_opset17.onnx";

/// ONNX Runtime 1.24.4 with DirectML (NuGet), and DirectML 1.15.4.
#[cfg(windows)]
const RUNTIME: [(&str, &str, &str, &str); 2] = [
    (
        "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime.directml/1.24.4/microsoft.ml.onnxruntime.directml.1.24.4.nupkg",
        "57e9f11b73437bef7a309496135d4c1f96b1a8e9ddba60013fa27bfc1d788681",
        "onnxruntime.dll",
        "ONNX Runtime (about 12 MB)",
    ),
    (
        "https://api.nuget.org/v3-flatcontainer/microsoft.ai.directml/1.15.4/microsoft.ai.directml.1.15.4.nupkg",
        "4e7cb7ddce8cf837a7a75dc029209b520ca0101470fcdf275c1f49736a3615b9",
        "DirectML.dll",
        "DirectML (about 200 MB)",
    ),
];
#[cfg(not(windows))]
const RUNTIME: [(&str, &str, &str, &str); 1] = [(
    "https://github.com/microsoft/onnxruntime/releases/download/v1.24.4/onnxruntime-linux-x64-1.24.4.tgz",
    "3a211fbea252c1e66290658f1b735b772056149f28321e71c308942cdb54b747",
    "libonnxruntime.so.1.24.4",
    "ONNX Runtime (about 8 MB)",
)];

/// The runtime library ort loads.
const RUNTIME_LIB: &str = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so.1.24.4" };

/// Model tile: TILE x TILE texels of the texture plus PAD on every side.
pub const TILE: usize = 128;
pub const PAD: usize = 16;
const SCALE: usize = 4;
/// Tiles per GPU run. The exported model mixes the images of a batch
/// (checked: a tile beside three blank ones comes out wrong), so one.
const BATCH: usize = 1;
/// Textures smaller than this (either side) are left as they are.
const MIN_SIDE: u32 = 8;

/// The model and the runtime, ready to load.
#[derive(Debug, Clone)]
pub struct RemasterTools {
    pub model: PathBuf,
    pub runtime: PathBuf,
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    crate::find_file(dir, name, 6)
}

impl RemasterTools {
    /// Finds the model and runtime in `dir`, downloading what is missing.
    /// On Windows the runtime's two DLLs are also copied beside `exe_dir`
    /// (the game's folder), where Windows looks first, so the newer
    /// DirectML is used instead of the older one in System32.
    pub fn setup(dir: &Path, exe_dir: Option<&Path>, log: &mut dyn FnMut(&str)) -> Result<RemasterTools, String> {
        if let Ok(p) = std::env::var("SOR_ORT_DYLIB") {
            // Tests and developers: a runtime library already on disk.
            let model = std::env::var("SOR_REMASTER_MODEL").map(PathBuf::from).unwrap_or_else(|_| dir.join("models").join(MODEL_FILE));
            return Ok(RemasterTools { model, runtime: PathBuf::from(p) });
        }
        let models = dir.join("models");
        fs::create_dir_all(&models).map_err(|e| format!("{}: {e}", models.display()))?;
        let model = models.join(MODEL_FILE);
        if !model.is_file() {
            log("Downloading the texture model 4xTextureDAT2 (about 48 MB)...");
            let part = models.join(format!("{MODEL_FILE}.partial"));
            download(MODEL_URL, &part)?;
            let got = sha256_file(&part)?;
            if got != MODEL_SHA256 {
                let _ = fs::remove_file(&part);
                return Err(format!("the model download is not the expected file (SHA-256 {got})"));
            }
            fs::rename(&part, &model).map_err(|e| e.to_string())?;
        }
        let rt = dir.join("onnxruntime");
        for (url, sha, lib, what) in RUNTIME {
            if find(&rt, lib).is_some() {
                continue;
            }
            log(&format!("Downloading {what}..."));
            fs::create_dir_all(&rt).map_err(|e| format!("{}: {e}", rt.display()))?;
            // NuGet packages are zips; Expand-Archive wants the extension.
            let a = rt.join(if url.ends_with(".tgz") { "download.tgz" } else { "download.zip" });
            download(url, &a)?;
            let got = sha256_file(&a)?;
            if got != sha {
                let _ = fs::remove_file(&a);
                return Err(format!("the {what} download is not the expected file (SHA-256 {got})"));
            }
            let into = rt.join(lib.trim_end_matches(".dll"));
            unpack(&a, &into)?;
            let _ = fs::remove_file(&a);
        }
        // The x64 Windows copies (the DirectML package also holds Xbox ones).
        let pick = |lib: &str| -> Option<PathBuf> {
            let mut v = Vec::new();
            collect_named(&rt, lib, &mut v);
            v.sort_by_key(|p| {
                let s = p.to_string_lossy().to_ascii_lowercase();
                !(s.contains("win-x64") || s.contains("x64-win") || !cfg!(windows))
            });
            v.into_iter().next()
        };
        let runtime = pick(RUNTIME_LIB).ok_or_else(|| format!("{RUNTIME_LIB} is not in {} after setup", rt.display()))?;
        #[cfg(windows)]
        let runtime = {
            let dml = pick("DirectML.dll").ok_or("DirectML.dll is missing after setup")?;
            match exe_dir {
                Some(d) => {
                    for src in [&runtime, &dml] {
                        let to = d.join(src.file_name().unwrap_or_default());
                        let same = to.is_file() && sha256_file(&to).ok() == sha256_file(src).ok();
                        if !same {
                            fs::copy(src, &to).map_err(|e| format!("{}: {e}", to.display()))?;
                        }
                    }
                    d.join(RUNTIME_LIB)
                }
                None => runtime,
            }
        };
        #[cfg(not(windows))]
        let _ = exe_dir;
        Ok(RemasterTools { model, runtime })
    }
}

fn collect_named(dir: &Path, name: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_named(&p, name, out);
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            out.push(p);
        }
    }
}

/// How a texture's border is padded before upscaling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Repeating textures (levels): the far side continues.
    Wrap,
    /// Atlases (characters, weapons, menus): the edge texel repeats.
    Clamp,
}

/// Edge mode from the texture's folder under `extracted/textures`.
pub fn edge_for(rel: &Path) -> Edge {
    if rel.components().next().is_some_and(|c| c.as_os_str() == "levels") {
        Edge::Wrap
    } else {
        Edge::Clamp
    }
}

/// The tiles of a `w` x `h` texture: origins in the (at least TILE-sized)
/// canvas, stepping TILE, the last one moved back to end at the edge.
pub fn tile_origins(w: usize, h: usize) -> Vec<(usize, usize)> {
    let steps = |n: usize| -> Vec<usize> {
        let c = n.max(TILE);
        let mut v: Vec<usize> = (0..c).step_by(TILE).map(|o| o.min(c - TILE)).collect();
        v.dedup();
        v
    };
    let (xs, ys) = (steps(w), steps(h));
    ys.iter().flat_map(|&y| xs.iter().map(move |&x| (x, y))).collect()
}

/// The model input for the tile at `(ox, oy)`: planar RGB 0-1, (TILE +
/// 2 PAD) square, texels read with `edge` outside the texture.
pub fn tile_input(rgba: &[u8], w: usize, h: usize, edge: Edge, ox: usize, oy: usize, out: &mut Vec<f32>) {
    let n = TILE + 2 * PAD;
    let at = |v: isize, len: usize| -> usize {
        match edge {
            Edge::Wrap => v.rem_euclid(len as isize) as usize,
            Edge::Clamp => v.clamp(0, len as isize - 1) as usize,
        }
    };
    let base = out.len();
    out.resize(base + 3 * n * n, 0.0);
    for y in 0..n {
        let sy = at(oy as isize + y as isize - PAD as isize, h);
        for x in 0..n {
            let sx = at(ox as isize + x as isize - PAD as isize, w);
            let s = (sy * w + sx) * 4;
            for c in 0..3 {
                out[base + c * n * n + y * n + x] = rgba[s + c] as f32 / 255.0;
            }
        }
    }
}

/// Upscales `rgba` (w x h) with `run` (a batch of tile inputs -> outputs,
/// planar RGB, (TILE + 2 PAD) * SCALE square each). Returns RGBA 4x, with
/// alpha scaled up from the original.
pub fn upscale_rgba(
    rgba: &[u8],
    w: usize,
    h: usize,
    edge: Edge,
    run: &mut dyn FnMut(&[f32], usize) -> Result<Vec<f32>, String>,
) -> Result<Vec<u8>, String> {
    let (ow, oh) = (w * SCALE, h * SCALE);
    let mut out = vec![0u8; ow * oh * 4];
    let n = TILE + 2 * PAD;
    let on = n * SCALE;
    let tiles = tile_origins(w, h);
    for chunk in tiles.chunks(BATCH) {
        let mut inp = Vec::with_capacity(chunk.len() * 3 * n * n);
        for &(ox, oy) in chunk {
            tile_input(rgba, w, h, edge, ox, oy, &mut inp);
        }
        let res = run(&inp, chunk.len())?;
        if res.len() != chunk.len() * 3 * on * on {
            return Err(format!("the model returned {} values, expected {}", res.len(), chunk.len() * 3 * on * on));
        }
        for (t, &(ox, oy)) in chunk.iter().enumerate() {
            let r = &res[t * 3 * on * on..(t + 1) * 3 * on * on];
            // The tile's centre (without the padding) covers canvas texels
            // ox..ox+TILE; only those inside the texture are kept.
            for y in 0..TILE * SCALE {
                let dy = oy * SCALE + y;
                if dy >= oh {
                    break;
                }
                for x in 0..TILE * SCALE {
                    let dx = ox * SCALE + x;
                    if dx >= ow {
                        break;
                    }
                    let si = (y + PAD * SCALE) * on + x + PAD * SCALE;
                    let d = (dy * ow + dx) * 4;
                    for c in 0..3 {
                        out[d + c] = (r[c * on * on + si].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    }
                }
            }
        }
    }
    // Alpha: the original's, bilinear (centre-aligned), so cut-outs keep
    // their shape.
    for y in 0..oh {
        let fy = ((y as f32 + 0.5) / SCALE as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (y0, ty) = (fy.floor() as usize, fy.fract());
        let y1 = (y0 + 1).min(h - 1);
        for x in 0..ow {
            let fx = ((x as f32 + 0.5) / SCALE as f32 - 0.5).clamp(0.0, (w - 1) as f32);
            let (x0, tx) = (fx.floor() as usize, fx.fract());
            let x1 = (x0 + 1).min(w - 1);
            let a = |xx: usize, yy: usize| rgba[(yy * w + xx) * 4 + 3] as f32;
            let top = a(x0, y0) * (1.0 - tx) + a(x1, y0) * tx;
            let bot = a(x0, y1) * (1.0 - tx) + a(x1, y1) * tx;
            out[(y * ow + x) * 4 + 3] = (top * (1.0 - ty) + bot * ty + 0.5) as u8;
        }
    }
    Ok(out)
}

/// The ONNX model, loaded once.
pub struct Upscaler {
    session: ort::session::Session,
    _env: ort::environment::Environment,
    pub device: &'static str,
}

impl Upscaler {
    pub fn load(tools: &RemasterTools, log: &mut dyn FnMut(&str)) -> Result<Upscaler, String> {
        let e = |x: ort::Error| x.to_string();
        let env = ort::init_from(&tools.runtime)
            .map_err(|x| format!("could not load ONNX Runtime from {}: {x}", tools.runtime.display()))?
            .with_name("sor-remaster")
            .build()
            .map_err(e)?;
        let n = (TILE + 2 * PAD) as i64;
        let build = |gpu: bool| -> Result<ort::session::Session, String> {
            let mut b = ort::session::Session::builder(&env).map_err(e)?;
            if gpu {
                #[cfg(windows)]
                {
                    // DirectML wants fixed shapes, no memory pattern and
                    // sequential execution.
                    b = b
                        .with_execution_providers([ort::ep::DirectML::default().build().error_on_failure()])
                        .map_err(|x| x.to_string())?
                        .with_memory_pattern(false)
                        .map_err(|x| x.to_string())?
                        .with_parallel_execution(false)
                        .map_err(|x| x.to_string())?;
                }
                #[cfg(not(windows))]
                return Err("no GPU runtime on this system".into());
            }
            for (name, v) in [("batch_size", BATCH as i64), ("height", n), ("width", n)] {
                b = b.with_dimension_override(name, v).map_err(|x| x.to_string())?;
            }
            b.commit_from_file(&tools.model).map_err(e)
        };
        let (session, device) = match build(true) {
            Ok(s) => (s, "GPU (DirectML)"),
            Err(why) => {
                log(&format!("GPU not available for the model ({why}); using the CPU, which is much slower."));
                (build(false)?, "CPU")
            }
        };
        Ok(Upscaler { session, _env: env, device })
    }

    /// Runs `count` tiles (`inp`: count x 3 x n x n); a short batch is
    /// filled up to the fixed batch size.
    pub fn run(&mut self, inp: &[f32], count: usize) -> Result<Vec<f32>, String> {
        let n = TILE + 2 * PAD;
        let mut data = inp.to_vec();
        data.resize(BATCH * 3 * n * n, 0.0);
        let t = ort::value::Tensor::from_array(([BATCH, 3, n, n], data)).map_err(|x| x.to_string())?;
        let out = self.session.run(ort::inputs!["input" => t]).map_err(|x| x.to_string())?;
        let (_, v) = out["output"].try_extract_tensor::<f32>().map_err(|x| x.to_string())?;
        let on = n * SCALE;
        Ok(v[..count * 3 * on * on].to_vec())
    }
}

/// Every `<id>.png` under `src` (the exported textures, sorted in folders),
/// with its path relative to `src`.
fn collect(src: &Path, dir: &Path, out: &mut Vec<(PathBuf, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(src, &p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            if stem.len() == 16 && stem.chars().all(|c| c.is_ascii_hexdigit()) {
                let rel = p.strip_prefix(src).unwrap_or(&p).to_path_buf();
                out.push((rel, p));
            }
        }
    }
}

/// The exported textures under `src` (one per id; a level copy wins, so
/// repeating textures wrap) and those of them not done yet in `out`.
fn pending(src: &Path, out: &Path, only: &[String]) -> (u64, Vec<(PathBuf, PathBuf)>) {
    let mut all = Vec::new();
    collect(src, src, &mut all);
    all.sort_by_key(|(rel, _)| (rel.file_name().map(|n| n.to_os_string()), edge_for(rel) != Edge::Wrap));
    all.dedup_by_key(|(rel, _)| rel.file_name().map(|n| n.to_os_string()));
    let total = all.len() as u64;
    let todo = all
        .into_iter()
        .filter(|(rel, _)| only.is_empty() || only.iter().any(|o| rel.to_string_lossy().replace('\\', "/").contains(o.as_str())))
        .filter(|(rel, _)| {
            let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            !out.join(format!("{stem}.png")).is_file() && !out.join(format!("{stem}.skip")).is_file()
        })
        .collect();
    (total, todo)
}

/// How many textures are still to remaster.
pub fn left(src: &Path, mods: &Path, only: &[String]) -> usize {
    pending(src, &mods.join(REMASTER_MOD).join("textures"), only).1.len()
}

/// Upscales every exported texture under `src` (`extracted/textures`) not
/// done yet into `mods/remastered-textures/textures/<id>.png`; at most
/// `limit` of them when it is not 0 (the launcher runs the work in a row of
/// short-lived processes, because the GPU runtime's memory grows per
/// texture until Windows ends the process).
pub fn remaster(src: &Path, mods: &Path, tools: &RemasterTools, only: &[String], limit: usize, log: &mut dyn FnMut(&str), progress: Progress) -> Result<u32, String> {
    let pack = mods.join(REMASTER_MOD);
    let out = pack.join("textures");
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    if !pack.join("mod.toml").is_file() {
        fs::write(pack.join("mod.toml"), MOD_TOML).map_err(|e| e.to_string())?;
    }
    let (total, mut todo) = pending(src, &out, only);
    if total == 0 {
        return Err(format!("No exported textures in {}.", src.display()));
    }
    let all_left = todo.len();
    if limit > 0 {
        todo.truncate(limit);
    }
    log(&format!("{total} textures found, {all_left} to remaster"));
    if todo.is_empty() {
        return Ok(0);
    }
    let mut up = Upscaler::load(tools, log)?;
    log(&format!("Running the model on the {}", up.device));
    let mut done = total - all_left as u64;
    let mut made = 0;
    let started = std::time::Instant::now();
    for (rel, p) in todo {
        let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let (w, h, rgba) = read_png_rgba(&p)?;
        if w < MIN_SIDE || h < MIN_SIDE {
            fs::write(out.join(format!("{stem}.skip")), b"").map_err(|e| e.to_string())?;
        } else {
            let big = upscale_rgba(&rgba, w as usize, h as usize, edge_for(&rel), &mut |i, n| up.run(i, n))?;
            let tmp = out.join(format!("{stem}.png.partial"));
            write_png(&tmp, w * SCALE as u32, h * SCALE as u32, png::ColorType::Rgba, &big)?;
            fs::rename(&tmp, out.join(format!("{stem}.png"))).map_err(|e| e.to_string())?;
            made += 1;
        }
        done += 1;
        progress("Remastering textures", done, total);
    }
    log(&format!("\n{made} textures in {} s", started.elapsed().as_secs()));
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_cover_every_texel() {
        assert_eq!(tile_origins(64, 32), vec![(0, 0)]);
        assert_eq!(tile_origins(256, 128), vec![(0, 0), (128, 0)]);
        assert_eq!(tile_origins(200, 128), vec![(0, 0), (72, 0)]);
        assert_eq!(edge_for(Path::new("levels/stage04/area045/x.png")), Edge::Wrap);
        assert_eq!(edge_for(Path::new("player/pl0500/x.png")), Edge::Clamp);
    }

    /// With a stand-in model (nearest 4x), the tiling puts every texel back
    /// in place, for wrapped and clamped edges, odd sizes and part batches.
    #[test]
    fn tiling_round_trips_with_a_nearest_model() {
        let n = TILE + 2 * PAD;
        let on = n * SCALE;
        let mut nearest = |inp: &[f32], count: usize| -> Result<Vec<f32>, String> {
            let mut o = vec![0.0; count * 3 * on * on];
            for t in 0..count {
                for c in 0..3 {
                    for y in 0..on {
                        for x in 0..on {
                            o[t * 3 * on * on + c * on * on + y * on + x] = inp[t * 3 * n * n + c * n * n + (y / SCALE) * n + x / SCALE];
                        }
                    }
                }
            }
            Ok(o)
        };
        for (w, h) in [(16usize, 8usize), (130, 260), (512, 64)] {
            let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i % 251) as u8, (i / 7 % 253) as u8, (i * 3 % 241) as u8, (i % 129) as u8]).collect();
            for edge in [Edge::Wrap, Edge::Clamp] {
                let big = upscale_rgba(&rgba, w, h, edge, &mut nearest).unwrap();
                for y in 0..h * SCALE {
                    for x in 0..w * SCALE {
                        let s = ((y / SCALE) * w + x / SCALE) * 4;
                        let d = (y * w * SCALE + x) * 4;
                        assert_eq!(&big[d..d + 3], &rgba[s..s + 3], "{w}x{h} {edge:?} at {x},{y}");
                    }
                }
            }
        }
    }

    /// The real model on the CPU, when a runtime and the model are given
    /// (SOR_ORT_DYLIB, SOR_REMASTER_MODEL): a 64x48 texture comes out 4x
    /// with its colours kept.
    #[test]
    fn real_model_when_available() {
        let (Ok(_), Ok(model)) = (std::env::var("SOR_ORT_DYLIB"), std::env::var("SOR_REMASTER_MODEL")) else {
            eprintln!("skipped: set SOR_ORT_DYLIB and SOR_REMASTER_MODEL");
            return;
        };
        let tools = RemasterTools::setup(Path::new("."), None, &mut |_| {}).unwrap();
        assert_eq!(tools.model, PathBuf::from(model));
        let mut up = Upscaler::load(&tools, &mut |m| eprintln!("{m}")).unwrap();
        let (w, h) = (64, 48);
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| if (i % w) < w / 2 { [200, 60, 40, 255] } else { [40, 80, 200, 128] }).collect();
        let big = upscale_rgba(&rgba, w, h, Edge::Clamp, &mut |i, n| up.run(i, n)).unwrap();
        let px = |x: usize, y: usize| &big[(y * w * 4 + x) * 4..(y * w * 4 + x) * 4 + 4];
        let l = px(20, 100);
        let r = px(220, 100);
        assert!(l[0] > 150 && l[2] < 90 && l[3] == 255, "{l:?}");
        assert!(r[2] > 150 && r[0] < 90 && r[3] == 128, "{r:?}");
    }
}
