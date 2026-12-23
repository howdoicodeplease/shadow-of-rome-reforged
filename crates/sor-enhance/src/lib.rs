//! Optional enhance steps, run once on the player's own PC. Nothing is
//! uploaded or bundled: the inputs are the player's installed game data and
//! texture dump, and the outputs stay in the game folder.
//!
//! - [`movies`]: every movie field (see `sor_platform::hdmovie`) is upscaled
//!   with Real-ESRGAN on the GPU (Vulkan) and encoded as an HD MPEG-2 stream
//!   in `game/movies-hd`, which the renderer plays instead of the original
//!   when `movies = hd` (display.ini).
//! - [`textures`]: every texture in the texture dump (`mods/_dump/textures`)
//!   is upscaled the same way, then height, normal, roughness and AO maps
//!   are derived from it (`sor_native::pbr::derive_maps`). The result is a
//!   texture pack mod, `mods/enhanced-textures`, using the pack naming
//!   (`<id>.png`, `<id>_normal.png`, ...).
//!
//! Both resume where they stopped: finished movies, finished movie chunks
//! and finished textures are skipped.
//!
//! Tools (downloaded on first use into `enhance-tools/` beside the game, or
//! found on PATH): `realesrgan-ncnn-vulkan` (BSD-3-Clause, with its released
//! models) and `ffmpeg` (for the MPEG-2 encode).

#![forbid(unsafe_code)]

pub mod remaster;

use std::fmt::Write as _;
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::Command;

use sor_platform::hdmovie::{fields_rgb, index_line, INDEX};
use sor_platform::mpeg::{next_packet, Packet, VideoStream};

/// Progress: a short phase name, items done, items in all.
pub type Progress<'a> = &'a mut dyn FnMut(&str, u64, u64);

/// Real-ESRGAN ncnn-vulkan v0.2.5.0, the last release with prebuilt
/// binaries; the zip holds the exe and its models.
#[cfg(windows)]
const ESRGAN_URL: &str =
    "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesrgan-ncnn-vulkan-20220424-windows.zip";
#[cfg(windows)]
const ESRGAN_SHA256: &str = "abc02804e17982a3be33675e4d471e91ea374e65b70167abc09e31acb412802d";
#[cfg(not(windows))]
const ESRGAN_URL: &str =
    "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesrgan-ncnn-vulkan-20220424-ubuntu.zip";
#[cfg(not(windows))]
const ESRGAN_SHA256: &str = "e5aa6eb131234b87c0c51f82b89390f5e3e642b7b70f2b9bbe95b6a285a40c96";
/// FFmpeg, GPL build by BtbN (GitHub releases).
#[cfg(windows)]
const FFMPEG_URL: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";
#[cfg(not(windows))]
const FFMPEG_URL: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz";

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

/// The external programs.
#[derive(Debug, Clone)]
pub struct Tools {
    pub esrgan: PathBuf,
    pub ffmpeg: PathBuf,
}

fn find_file(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    let mut sub = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            sub.push(p);
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    sub.into_iter().find_map(|d| find_file(&d, name, depth - 1))
}

fn runs(p: &Path, arg: &str) -> bool {
    Command::new(p)
        .arg(arg)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
}

fn sha256_file(p: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut f = fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    }))
}

fn download(url: &str, to: &Path) -> Result<(), String> {
    let status = if cfg!(windows) {
        Command::new("powershell")
            .env_remove("PSModulePath")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{}'",
                    to.display()
                ),
            ])
            .status()
    } else {
        Command::new("curl").args(["-fsSL", "-o"]).arg(to).arg(url).status()
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        _ => Err(format!("could not download {url}")),
    }
}

fn unpack(archive: &Path, dir: &Path) -> Result<(), String> {
    let name = archive.to_string_lossy().to_string();
    let status = if cfg!(windows) {
        Command::new("powershell")
            // Started from PowerShell 7, the inherited module path makes
            // Windows PowerShell load 7's Archive module, which fails.
            .env_remove("PSModulePath")
            .args([
                "-NoProfile",
                "-Command",
                &format!("Expand-Archive -Force -Path '{}' -DestinationPath '{}'", archive.display(), dir.display()),
            ])
            .status()
    } else if name.ends_with(".zip") {
        Command::new("unzip").args(["-o", "-q"]).arg(archive).arg("-d").arg(dir).status()
    } else {
        Command::new("tar").arg("xf").arg(archive).arg("-C").arg(dir).status()
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        _ => Err(format!("could not unpack {}", archive.display())),
    }
}

impl Tools {
    /// Finds the tools in `dir` (from [`Tools::setup`]) or on PATH.
    pub fn find(dir: &Path) -> Option<Tools> {
        let esrgan = find_file(dir, &format!("realesrgan-ncnn-vulkan{EXE}"), 3)?;
        let ffmpeg = find_file(dir, &format!("ffmpeg{EXE}"), 4)
            .or_else(|| runs(Path::new("ffmpeg"), "-version").then(|| PathBuf::from("ffmpeg")))?;
        Some(Tools { esrgan, ffmpeg })
    }

    /// Finds the tools, downloading what is missing into `dir`.
    pub fn setup(dir: &Path, log: &mut dyn FnMut(&str)) -> Result<Tools, String> {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        if find_file(dir, &format!("realesrgan-ncnn-vulkan{EXE}"), 3).is_none() {
            log("Downloading Real-ESRGAN (about 45 MB)...");
            let zip = dir.join("realesrgan.zip");
            download(ESRGAN_URL, &zip)?;
            let got = sha256_file(&zip)?;
            if got != ESRGAN_SHA256 {
                let _ = fs::remove_file(&zip);
                return Err(format!("the Real-ESRGAN download is not the expected file (SHA-256 {got})"));
            }
            unpack(&zip, &dir.join("realesrgan"))?;
            let _ = fs::remove_file(&zip);
            #[cfg(unix)]
            if let Some(p) = find_file(dir, "realesrgan-ncnn-vulkan", 3) {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o755));
            }
        }
        let have_ffmpeg = find_file(dir, &format!("ffmpeg{EXE}"), 4).is_some() || runs(Path::new("ffmpeg"), "-version");
        if !have_ffmpeg {
            log("Downloading FFmpeg (about 200 MB)...");
            let name = if cfg!(windows) { "ffmpeg.zip" } else { "ffmpeg.tar.xz" };
            let a = dir.join(name);
            download(FFMPEG_URL, &a)?;
            unpack(&a, &dir.join("ffmpeg"))?;
            let _ = fs::remove_file(&a);
        }
        Tools::find(dir).ok_or_else(|| format!("the tools are not in {} after setup", dir.display()))
    }

    fn upscale(&self, model: Model, input: &Path, output: &Path) -> Result<(), String> {
        fs::create_dir_all(output).map_err(|e| format!("{}: {e}", output.display()))?;
        let models = self.esrgan.parent().map(|p| p.join("models")).unwrap_or_default();
        let out = Command::new(&self.esrgan)
            .arg("-i")
            .arg(input)
            .arg("-o")
            .arg(output)
            .args(["-n", model.name(), "-s", "4", "-f", "png"])
            .arg("-m")
            .arg(&models)
            .output()
            .map_err(|e| format!("{}: {e}", self.esrgan.display()))?;
        if !out.status.success() {
            return Err(format!(
                "Real-ESRGAN failed (does your GPU driver support Vulkan?): {}",
                String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")
            ));
        }
        Ok(())
    }
}

/// The Real-ESRGAN model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// realesrgan-x4plus: best for the game's CG and photographic textures; slower.
    Quality,
    /// realesr-animevideov3: several times faster, softer.
    Fast,
}

impl Model {
    fn name(self) -> &'static str {
        match self {
            Model::Quality => "realesrgan-x4plus",
            Model::Fast => "realesr-animevideov3",
        }
    }
}

fn write_png(path: &Path, w: u32, h: u32, color: png::ColorType, data: &[u8]) -> Result<(), String> {
    let f = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(BufWriter::new(f), w, h);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(data).map_err(|e| e.to_string())
}

/// Reads a PNG as RGBA8.
fn read_png_rgba(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("png too large")?];
    let info = r.next_frame(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
    let (w, h) = (info.width, info.height);
    let px = (w * h) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..px * 4].to_vec(),
        png::ColorType::Rgb => buf[..px * 3].chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..px * 2].chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(format!("{}: unexpected palette PNG", path.display())),
    };
    Ok((w, h, rgba))
}

/// Puts the alpha of the PNG `orig` (scaled to `w` x `h`, bilinear) into
/// `rgba`. Fully opaque originals change nothing.
fn alpha_from(orig: &Path, w: u32, h: u32, rgba: &mut [u8]) -> Result<bool, String> {
    let (ow, oh, o) = read_png_rgba(orig)?;
    if o.chunks_exact(4).all(|p| p[3] == 255) || ow == 0 || oh == 0 {
        return Ok(false);
    }
    let a = |x: u32, y: u32| f32::from(o[((y.min(oh - 1) * ow + x.min(ow - 1)) * 4 + 3) as usize]);
    for y in 0..h {
        let fy = ((y as f32 + 0.5) * oh as f32 / h as f32 - 0.5).max(0.0);
        let (y0, ty) = (fy as u32, fy.fract());
        for x in 0..w {
            let fx = ((x as f32 + 0.5) * ow as f32 / w as f32 - 0.5).max(0.0);
            let (x0, tx) = (fx as u32, fx.fract());
            let top = a(x0, y0) * (1.0 - tx) + a(x0 + 1, y0) * tx;
            let bot = a(x0, y0 + 1) * (1.0 - tx) + a(x0 + 1, y0 + 1) * tx;
            rgba[((y * w + x) * 4 + 3) as usize] = (top * (1.0 - ty) + bot * ty + 0.5) as u8;
        }
    }
    Ok(true)
}

/// Packs enhanced before alpha was kept: give every finished texture its
/// original's alpha again (no new upscaling). Runs once per pack.
fn repair_alpha(originals: &[PathBuf], out: &Path, log: &mut dyn FnMut(&str)) -> Result<(), String> {
    let mark = out.join(".alpha-fixed");
    if mark.is_file() {
        return Ok(());
    }
    let jobs: Vec<(&PathBuf, PathBuf)> = originals
        .iter()
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?;
            let up = out.join(format!("{stem}.png"));
            (out.join(format!("{stem}_height.png")).is_file() && up.is_file()).then_some((p, up))
        })
        .collect();
    if !jobs.is_empty() {
        let fixed = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let per = jobs.len().div_ceil(threads).max(1);
        let results: Vec<Result<(), String>> = std::thread::scope(|s| {
            let fixed = &fixed;
            let hs: Vec<_> = jobs
                .chunks(per)
                .map(|part| {
                    s.spawn(move || {
                        part.iter().try_for_each(|(orig, up)| {
                            let (w, h, mut rgba) = read_png_rgba(up)?;
                            if alpha_from(orig, w, h, &mut rgba)? {
                                write_png(up, w, h, png::ColorType::Rgba, &rgba)?;
                                fixed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            }
                            Ok(())
                        })
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a worker failed".into()))).collect()
        });
        for r in results {
            r?;
        }
        log(&format!("see-through parts restored in {} already enhanced textures", fixed.into_inner()));
    }
    fs::write(&mark, b"").map_err(|e| e.to_string())
}

fn clear_dir(d: &Path) {
    let _ = fs::remove_dir_all(d);
}

// ---------------------------------------------------------------------
// Movies

/// Options for [`movies`].
#[derive(Debug, Clone)]
pub struct MovieOptions {
    pub model: Model,
    /// HD frame size (the shape of the 512x320 original; default 3x).
    pub width: u32,
    pub height: u32,
    /// Only these movies (bank, index); all when empty.
    pub only: Vec<(u8, u16)>,
}

impl Default for MovieOptions {
    fn default() -> Self {
        MovieOptions { model: Model::Quality, width: 1536, height: 960, only: Vec::new() }
    }
}

/// Fields per chunk: the unit of resuming, and of temporary disk use
/// (about 1 GB of upscaled PNGs).
const CHUNK: usize = 600;

/// The movie files of the installed game data.
pub fn movie_list(game: &Path) -> Vec<(u8, u16, PathBuf)> {
    let mut v = Vec::new();
    for bank in [1u8, 2] {
        let d = game.join(format!("IMAGE{bank}"));
        let Ok(rd) = fs::read_dir(&d) else { continue };
        let mut names: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        names.sort();
        for p in names {
            let idx = p
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<u16>().ok());
            if let (Some(i), true) = (idx, p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pss"))) {
                v.push((bank, i, p));
            }
        }
    }
    v
}

/// Decodes a PSS movie's pictures, calling `each` with every picture.
fn decode_pss(data: &[u8], mut each: impl FnMut(filmcraft_mpeg2v::Picture) -> Result<(), String>) -> Result<u32, String> {
    let mut v = VideoStream::new();
    let mut p = 0;
    let mut n = 0u32;
    loop {
        match next_packet(&data[p..]) {
            Packet::Incomplete | Packet::End => break,
            Packet::Skip(k) | Packet::Junk(k) => p += k,
            Packet::Pes { len, stream_id, payload, .. } => {
                if (0xe0..=0xef).contains(&stream_id) {
                    v.push(&data[p + payload..p + len]);
                    while let Some(pic) = v.next_picture(false) {
                        each(pic)?;
                        n += 1;
                    }
                }
                p += len;
            }
        }
    }
    while let Some(pic) = v.next_picture(true) {
        each(pic)?;
        n += 1;
    }
    Ok(n)
}

/// Pictures (frames) in an MPEG-2 elementary stream: picture start codes.
pub fn count_pictures(es: &[u8]) -> u32 {
    es.windows(4).filter(|w| *w == [0, 0, 1, 0]).count() as u32
}

const SEQUENCE_END: [u8; 4] = [0, 0, 1, 0xb7];

/// Enhances the movies into `game/movies-hd`. `progress` gets fields done
/// and fields in all for the movie in hand.
pub fn movies(game: &Path, tools: &Tools, opt: &MovieOptions, log: &mut dyn FnMut(&str), progress: Progress) -> Result<(), String> {
    let out = game.join("movies-hd");
    let list: Vec<_> = movie_list(game)
        .into_iter()
        .filter(|(b, i, _)| opt.only.is_empty() || opt.only.contains(&(*b, *i)))
        .collect();
    if list.is_empty() {
        return Err(format!("no movies in {} (install the game first)", game.display()));
    }
    for (k, (bank, index, src)) in list.iter().enumerate() {
        let name = format!("IMAGE{bank}/{index:04}");
        let dst = out.join(format!("IMAGE{bank}")).join(format!("{index:04}.m2v"));
        let info = dst.with_extension("info");
        if dst.is_file() && info.is_file() {
            continue;
        }
        log(&format!("Movie {} of {}: {name}", k + 1, list.len()));
        one_movie(&out, *bank, *index, src, &dst, tools, opt, progress)?;
        write_index(&out)?;
    }
    write_index(&out)?;
    let _ = fs::remove_dir(out.join(".work"));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn one_movie(
    out: &Path,
    bank: u8,
    index: u16,
    src: &Path,
    dst: &Path,
    tools: &Tools,
    opt: &MovieOptions,
    progress: Progress,
) -> Result<(), String> {
    let data = fs::read(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let work = out.join(".work").join(format!("IMAGE{bank}-{index:04}"));
    fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    // Count first, for progress (decoding is fast next to upscaling).
    let pictures = decode_pss(&data, |_| Ok(()))?;
    let fields = pictures as usize * 2;
    let chunks = fields.div_ceil(CHUNK);
    let seg = |c: usize| work.join(format!("seg{c:04}.m2v"));
    let ok = |c: usize| work.join(format!("seg{c:04}.ok"));
    let mut pending: Vec<[Vec<u8>; 2]> = Vec::new();
    let mut chunk = 0usize;
    let (fw, fh) = (512u32, 160u32);
    let flush = |pending: &mut Vec<[Vec<u8>; 2]>, chunk: usize, size: (u32, u32)| -> Result<(), String> {
        let done = ok(chunk).is_file() && seg(chunk).is_file();
        if !done {
            let (inp, up) = (work.join("in"), work.join("up"));
            let n = pending.len() * 2;
            let count = |d: &Path| fs::read_dir(d).map_or(0, |r| r.count());
            // An upscale that finished before a stop is kept (it is the slow
            // part); its input is rewritten each time.
            let kept = work.join(format!("up{chunk:04}.ok")).is_file() && count(&up) == n;
            if !kept {
                clear_dir(&inp);
                clear_dir(&up);
                fs::create_dir_all(&inp).map_err(|e| e.to_string())?;
                for (j, f) in pending.iter().flatten().enumerate() {
                    write_png(&inp.join(format!("{j:06}.png")), size.0, size.1, png::ColorType::Rgb, f)?;
                }
                tools.upscale(opt.model, &inp, &up)?;
                if count(&up) != n {
                    return Err(format!("the upscaler made {} of {n} frames", count(&up)));
                }
                fs::write(work.join(format!("up{chunk:04}.ok")), b"").map_err(|e| e.to_string())?;
            }
            let st = Command::new(&tools.ffmpeg)
                .args(["-y", "-v", "error", "-framerate", "60000/1001", "-start_number", "0", "-i"])
                .arg(up.join("%06d.png"))
                .args([
                    "-vf",
                    &format!(
                        "scale={}:{}:flags=lanczos:out_color_matrix=bt601:out_range=tv,format=yuv420p",
                        opt.width, opt.height
                    ),
                    "-c:v",
                    "mpeg2video",
                    "-q:v",
                    "3",
                    "-g",
                    "30",
                    "-bf",
                    "2",
                    "-flags",
                    "+cgop",
                    "-sc_threshold",
                    "1000000000",
                    "-f",
                    "mpeg2video",
                ])
                .arg(seg(chunk))
                .status()
                .map_err(|e| format!("{}: {e}", tools.ffmpeg.display()))?;
            if !st.success() {
                return Err("FFmpeg could not encode the HD movie".into());
            }
            let es = fs::read(seg(chunk)).map_err(|e| e.to_string())?;
            let want = pending.len() as u32 * 2;
            if count_pictures(&es) != want {
                return Err(format!("chunk {chunk}: {} HD frames for {want} fields", count_pictures(&es)));
            }
            fs::write(ok(chunk), b"").map_err(|e| e.to_string())?;
            let _ = fs::remove_file(work.join(format!("up{chunk:04}.ok")));
            clear_dir(&inp);
            clear_dir(&up);
        }
        pending.clear();
        Ok(())
    };
    let mut seen = 0usize;
    let mut size = (fw, fh);
    decode_pss(&data, |pic| {
        seen += 2;
        let c = (seen - 1) / CHUNK;
        // Skip the conversion work for chunks already done.
        if !(ok(c).is_file() && seg(c).is_file()) {
            size = (pic.width, pic.height / 2);
            pending.push(fields_rgb(&pic));
        } else {
            pending.push([Vec::new(), Vec::new()]);
        }
        if pending.len() * 2 >= CHUNK {
            flush(&mut pending, chunk, size)?;
            chunk += 1;
            progress("Upscaling", (chunk * CHUNK).min(fields) as u64, fields as u64);
        }
        Ok(())
    })?;
    if !pending.is_empty() {
        flush(&mut pending, chunk, size)?;
        chunk += 1;
    }
    progress("Upscaling", fields as u64, fields as u64);
    debug_assert_eq!(chunk, chunks);
    // Join the chunks: one stream, sequence end only at the very end.
    let mut es = Vec::new();
    for c in 0..chunk {
        let mut s = fs::read(seg(c)).map_err(|e| e.to_string())?;
        while s.ends_with(&SEQUENCE_END) {
            s.truncate(s.len() - 4);
        }
        es.extend_from_slice(&s);
    }
    es.extend_from_slice(&SEQUENCE_END);
    if count_pictures(&es) as usize != fields {
        return Err(format!("{}: HD frame count does not match the original", dst.display()));
    }
    if let Some(d) = dst.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = dst.with_extension("m2v.partial");
    fs::write(&tmp, &es).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    fs::write(dst.with_extension("info"), index_line(bank, index, pictures, opt.width, opt.height))
        .map_err(|e| e.to_string())?;
    clear_dir(&work);
    Ok(())
}

/// Rewrites `index.txt` from the finished movies' `.info` files.
fn write_index(out: &Path) -> Result<(), String> {
    let mut text = String::from(
        "# HD movies made by the enhance step from your own disc. One line per movie:\n\
         # frames = 2 x the original's pictures (one HD frame per field, top half first).\n",
    );
    for bank in [1u8, 2] {
        let Ok(rd) = fs::read_dir(out.join(format!("IMAGE{bank}"))) else { continue };
        let mut infos: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "info"))
            .collect();
        infos.sort();
        for p in infos {
            if let Ok(l) = fs::read_to_string(&p) {
                text.push_str(l.trim());
                text.push('\n');
            }
        }
    }
    fs::write(out.join(INDEX), text).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------
// Textures

/// The texture pack mod the texture step writes.
pub const TEXTURE_MOD: &str = "enhanced-textures";

const MOD_TOML: &str = r#"# Made on this PC by the enhance step (reforged --enhance textures) from
# your texture dump: each texture upscaled 4x with Real-ESRGAN, with height,
# normal, roughness and AO maps derived for the native renderer.
[mod]
id = "enhanced-textures"
name = "Enhanced textures (upscaled + PBR maps)"
version = "1.0.0"
author = "Shadow of Rome: Reforged enhance step"
description = "4x upscaled textures with derived PBR maps, made from your own texture dump."
gameplay = false
api = 1
"#;

/// Textures smaller than this (either side) are left as they are: fonts,
/// gradients and masks gain nothing.
const MIN_SIDE: u32 = 8;
const TEX_BATCH: usize = 200;

/// True if `dir` (or a folder in it) holds any `.png`.
pub fn has_pngs(dir: &Path) -> bool {
    let mut v = Vec::new();
    collect_pngs(dir, &mut v);
    !v.is_empty()
}

/// Every `.png` under `dir`, in sub-folders too, except material maps
/// (`_normal`, `_height`, ...).
fn collect_pngs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_pngs(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
            if !["_normal", "_roughness", "_metal", "_ao", "_height"].iter().any(|k| stem.ends_with(k)) {
                out.push(p);
            }
        }
    }
}

/// Upscales every texture under `dump` (a texture dump, or the exported
/// textures in sub-folders) not done yet and derives its PBR maps.
/// `dump`: `mods/_dump/textures`; `mods`: the mods folder.
pub fn textures(dump: &Path, mods: &Path, tools: &Tools, model: Model, log: &mut dyn FnMut(&str), progress: Progress) -> Result<u32, String> {
    let pack = mods.join(TEXTURE_MOD);
    let out = pack.join("textures");
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    if !pack.join("mod.toml").is_file() {
        fs::write(pack.join("mod.toml"), MOD_TOML).map_err(|e| e.to_string())?;
    }
    let mut todo = Vec::new();
    let mut pngs = Vec::new();
    collect_pngs(dump, &mut pngs);
    if pngs.is_empty() {
        return Err(format!(
            "No textures in {}. Run \"Shadow of Rome.exe\" --extract textures (or Options > Game > \
             Modding > Export textures and models) to export them from the game files.",
            dump.display()
        ));
    }
    repair_alpha(&pngs, &out, log)?;
    let mut total = 0u64;
    for p in pngs {
        total += 1;
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        if out.join(format!("{stem}_height.png")).is_file() || out.join(format!("{stem}.skip")).is_file() {
            continue;
        }
        todo.push(p);
    }
    todo.sort();
    log(&format!("{} textures found, {} to enhance", total, todo.len()));
    let work = pack.join(".work");
    let mut done = total - todo.len() as u64;
    let mut made = 0u32;
    for batch in todo.chunks(TEX_BATCH) {
        let (inp, up, orig) = (work.join("in"), work.join("up"), work.join("orig"));
        clear_dir(&inp);
        clear_dir(&up);
        clear_dir(&orig);
        fs::create_dir_all(&inp).map_err(|e| e.to_string())?;
        fs::create_dir_all(&orig).map_err(|e| e.to_string())?;
        let mut any = false;
        for p in batch {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            let (w, h, mut rgba) = read_png_rgba(p)?;
            if w < MIN_SIDE || h < MIN_SIDE {
                fs::write(out.join(format!("{stem}.skip")), b"").map_err(|e| e.to_string())?;
                continue;
            }
            fs::copy(p, orig.join(format!("{stem}.png"))).map_err(|e| e.to_string())?;
            let to = inp.join(format!("{stem}.png"));
            if rgba.chunks_exact(4).all(|p| p[3] == 255) {
                fs::copy(p, to).map_err(|e| e.to_string())?;
            } else {
                // Solid for the upscaler, which leaves see-through texels
                // black; `texture_maps` puts the alpha back. Many of these
                // are drawn solid and need the colours (`sor_mod::hidden`).
                rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                write_png(&to, w, h, png::ColorType::Rgba, &rgba)?;
            }
            any = true;
        }
        if any {
            tools.upscale(model, &inp, &up)?;
            let ups: Vec<PathBuf> = fs::read_dir(&up)
                .map_err(|e| e.to_string())?
                .flatten()
                .map(|e| e.path())
                .collect();
            let results: Vec<Result<(), String>> = std::thread::scope(|s| {
                let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
                let per = ups.len().div_ceil(threads).max(1);
                let (out, orig) = (&out, &orig);
                let handles: Vec<_> = ups
                    .chunks(per)
                    .map(|part| s.spawn(move || part.iter().try_for_each(|p| texture_maps(p, orig, out))))
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a worker failed".into()))).collect()
            });
            for r in results {
                r?;
            }
            made += ups.len() as u32;
        }
        done += batch.len() as u64;
        progress("Enhancing textures", done, total);
    }
    clear_dir(&work);
    Ok(made)
}

fn texture_maps(up: &Path, originals: &Path, out: &Path) -> Result<(), String> {
    use sor_native::pbr::{derive_maps, DeriveOptions};
    let stem = up.file_stem().and_then(|s| s.to_str()).ok_or("bad name")?.to_string();
    let (w, h, mut rgba) = read_png_rgba(up)?;
    // The upscaler loses the see-through parts (leaves, tassels, plumes):
    // take the alpha from the original, scaled up.
    alpha_from(&originals.join(format!("{stem}.png")), w, h, &mut rgba)?;
    let m = derive_maps(w, h, &rgba, DeriveOptions::default());
    let gray = |v: &[f32]| v.iter().map(|x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect::<Vec<u8>>();
    let normal: Vec<u8> = m
        .normal
        .iter()
        .flat_map(|n| n.map(|c| ((c * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
        .collect();
    write_png(&out.join(format!("{stem}.png")), w, h, png::ColorType::Rgba, &rgba)?;
    write_png(&out.join(format!("{stem}_normal.png")), w, h, png::ColorType::Rgb, &normal)?;
    write_png(&out.join(format!("{stem}_roughness.png")), w, h, png::ColorType::Grayscale, &gray(&m.roughness))?;
    write_png(&out.join(format!("{stem}_ao.png")), w, h, png::ColorType::Grayscale, &gray(&m.ao))?;
    // Written last: its presence marks the texture done.
    write_png(&out.join(format!("{stem}_height.png")), w, h, png::ColorType::Grayscale, &gray(&m.height_map))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_picture_start_codes() {
        let es = [0, 0, 1, 0xb3, 9, 0, 0, 1, 0, 5, 0, 0, 1, 0, 7, 0, 0, 1, 0xb7];
        assert_eq!(count_pictures(&es), 2);
    }

    #[test]
    fn texture_maps_from_a_png() {
        let dir = std::env::temp_dir().join(format!("sor-enhance-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (w, h) = (16u32, 16u32);
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i * 7) as u8, (i * 3) as u8, 90, 255]).collect();
        write_png(&dir.join("abc.png"), w, h, png::ColorType::Rgba, &rgba).unwrap();
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        texture_maps(&dir.join("abc.png"), &dir, &out).unwrap();
        for s in ["", "_normal", "_roughness", "_ao", "_height"] {
            assert!(out.join(format!("abc{s}.png")).is_file(), "{s}");
        }
        assert_eq!(read_png_rgba(&out.join("abc.png")).unwrap().2, rgba);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn alpha_comes_from_the_original_scaled_up() {
        let dir = std::env::temp_dir().join(format!("sor-enhance-a-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // 2x1 original: left see-through, right solid.
        write_png(&dir.join("o.png"), 2, 1, png::ColorType::Rgba, &[9, 9, 9, 0, 9, 9, 9, 255]).unwrap();
        let mut up = vec![50u8; 8 * 4 * 4];
        assert!(alpha_from(&dir.join("o.png"), 8, 4, &mut up).unwrap());
        assert_eq!(up[3], 0);
        assert_eq!(up[7 * 4 + 3], 255);
        assert_eq!(up[0], 50);
        let _ = fs::remove_dir_all(&dir);
    }
}
