//! Headless native Vulkan scene renderer.
//!
//! Loads a `.sorsnap` (the scene suite's snapshots), runs the game frames
//! through `sor-gfx`, draws them with `sor_render::native_vk::NativeRenderer`
//! and writes the displayed picture as PNG. No window, no wgpu.
//!
//! Usage:
//! `native-vk-scene --game game --snap tests/scenes/snapshots/cell.sorsnap
//!   --frames 120 --shots 10,60 --out _to_delete/native-vk-cell`

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sor_machine::Boot;
use sor_platform::pad::PadInput;
use sor_render::native_vk::NativeRenderer;

fn main() {
    let mut game = PathBuf::from("game");
    let mut snap = None;
    let mut frames = 120u64;
    let mut shots = String::from("10,60");
    let mut out = PathBuf::from("_to_delete/native-vk-scene");
    let mut scale = 1.0f32;
    let mut target: Option<u32> = None;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--game" => game = it.next().map(PathBuf::from).unwrap_or(game),
            "--snap" => snap = it.next().map(PathBuf::from),
            "--frames" => frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(frames),
            "--shots" => shots = it.next().unwrap_or(shots),
            "--out" => out = it.next().map(PathBuf::from).unwrap_or(out),
            "--scale" => scale = it.next().and_then(|v| v.parse().ok()).unwrap_or(scale),
            "--target" => target = it.next().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()),
            "-h" | "--help" => {
                println!("native-vk-scene --game game --snap FILE [--frames N] [--shots a,b] [--out DIR] [--scale S]");
                return;
            }
            other => {
                eprintln!("native-vk-scene: unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    if let Err(e) = run(&game, snap.as_deref(), frames, &shots, &out, scale, target) {
        eprintln!("native-vk-scene: {e}");
        std::process::exit(1);
    }
}

fn run(game: &Path, snap: Option<&Path>, frames: u64, shots: &str, out: &Path, scale: f32, target: Option<u32>) -> Result<(), String> {
    if sor_install::installed(game).is_err() {
        return Err(format!("{} has no installed game data", game.display()));
    }
    let disc = Box::new(sor_install::ExtractedDisc::open(game)?);
    let mut boot = Boot::new(disc, None, sor_machine::BootOptions::default())?;
    let mut fe_state = None;
    if let Some(path) = snap {
        let (g, f) = read_snapshot(path)?;
        boot.restore(&g).map_err(|e| format!("{}: {e}", path.display()))?;
        fe_state = f;
    }
    let table = sor_vu1::ProgramTable::from_ram(&boot.machine().ok_or("no machine")?.ram.main);
    let mut fe = sor_gfx::Pipeline::new(table, false);
    if let Some(s) = fe_state {
        fe.load_state(s).map_err(|e| format!("graphics state: {e}"))?;
    }
    fe.set_aspect(4.0 / 3.0);
    fe.set_fov(1.0);
    let ctx = Arc::new(rhi_vk::Context::new(&rhi_vk::Options::default()).map_err(|e| e.to_string())?);
    println!("native-vk-scene: {}", ctx.info.name);
    let mut r = NativeRenderer::new(ctx, [scale.max(0.1), scale.max(0.1)])?;
    let shots: HashSet<u64> = shots
        .split(',')
        .filter_map(|v| v.trim().parse::<u64>().ok())
        .collect();
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut written = 0;
    for f in 0..frames {
        if let Some(m) = boot.machine() {
            m.plat.pads.set_input(0, PadInput::default());
        }
        let field = boot.machine().map_or(0, |m| m.plat.hw.field() as u8);
        let o = boot.frame();
        fe.submit(o.writes, o.packets, field);
        for (sub, fr) in fe.frames_keeping(2).into_iter().enumerate() {
            if std::env::var_os("SOR_NATIVE_VK_TRACE").is_some() {
                let mut paths = [0u32; 4];
                let mut targets: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
                for c in &fr.commands {
                    if let sor_gs::draw::Command::Draw(d) = c {
                        paths[(d.path as usize).min(3)] += 1;
                        *targets
                            .entry(sor_render::native_vk::tkey(d.state.frame.fbp(), d.state.frame.fbw()))
                            .or_default() += 1;
                    }
                }
                eprintln!("f{f}: draws by path {paths:?}, targets {targets:x?}");
            }
            r.execute(&fr.commands, &fr.mem);
            if shots.contains(&f) {
                let pic = match target { Some(k) => r.read_target(k), None => r.read_display_rect(&fr.priv_regs) };
                if let Some((w, h, px)) = pic {
                    let path = out.join(format!("f{f:05}_{sub}.png"));
                    write_png(&path, w, h, &px)?;
                    println!("f{f}: {}x{} -> {}", w, h, path.display());
                    written += 1;
                }
            }
        }
    }
    if written == 0 {
        return Err("no shot had a display circuit".into());
    }
    Ok(())
}

fn read_snapshot(path: &Path) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let mut file = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if file.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(&file[..])
            .read_to_end(&mut out)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        file = out;
    }
    if !file.starts_with(b"SORSNAP1") {
        return Ok((file, None));
    }
    const HEADER: usize = 8 + 4 + 4 + 8 + 8 + 4 + 8;
    if file.len() < HEADER {
        return Err("snapshot file is damaged".into());
    }
    let len = u64::from_le_bytes(file[36..44].try_into().unwrap_or([0; 8]));
    let mut body = Vec::new();
    flate2::read::DeflateDecoder::new(&file[HEADER..])
        .take(len)
        .read_to_end(&mut body)
        .map_err(|_| "snapshot file is damaged".to_string())?;
    let part = |at: usize| -> Result<(usize, usize), String> {
        let n = body
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .ok_or("damaged")?;
        if at + 4 + n > body.len() {
            return Err("snapshot file is damaged".into());
        }
        Ok((at + 4, at + 4 + n))
    };
    let (a, b) = part(0)?;
    let (c, d) = part(b)?;
    Ok((body[a..b].to_vec(), Some(body[c..d].to_vec())))
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(rgba).map_err(|e| e.to_string())
}
