//! Replays a PCSX2 GS dump through `sor-gs` and `sor-render` and writes
//! the displayed frames as PNG files.
//!
//! ```text
//! gs-replay <dump.gs[.xz|.zst]> [--out DIR] [--scale N] [--frame N | --all]
//! ```
//!
//! Dumps are made from your own copy of the game and are never committed
//! (keep them in `captures/gs/`, which git ignores).

use std::path::{Path, PathBuf};
use std::time::Instant;

use sor_gs::dump::{GsDump, Packet};
use sor_gs::Command;
use sor_render::{Renderer, Settings};

struct Args {
    dump: PathBuf,
    out: PathBuf,
    scale: u32,
    frame: Option<usize>,
    all: bool,
    list: bool,
    /// Also write every render target at the chosen frame(s).
    targets: bool,
    /// Stop executing draws after this many in the chosen frame.
    stop: Option<usize>,
    native_textures: bool,
    /// The PS2's bitmap text instead of the crisp font sheet.
    bitmap_text: bool,
    /// Present at this size (the monitor's), as the PC build would.
    display: Option<(u32, u32)>,
    /// Time every frame (GPU work waited for) and write no pictures.
    bench: bool,
    /// Replay the dump this many times over (a long run for memory checks).
    repeat: usize,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut dump = None;
    let mut out = PathBuf::from("captures/frames");
    let mut scale = 1;
    let mut frame = None;
    let mut all = false;
    let mut list = false;
    let mut targets = false;
    let mut stop: Option<usize> = None;
    let mut native_textures = false;
    let mut bitmap_text = false;
    let mut display: Option<(u32, u32)> = None;
    let mut bench = false;
    let mut repeat = 1usize;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = it.next().ok_or("--out needs a folder")?.into(),
            "--bench" => bench = true,
            "--repeat" => {
                repeat = it
                    .next()
                    .ok_or("--repeat needs a number")?
                    .parse()
                    .map_err(|e| format!("--repeat: {e}"))?
            }
            "--scale" => {
                scale = it
                    .next()
                    .ok_or("--scale needs a number")?
                    .parse()
                    .map_err(|e| format!("--scale: {e}"))?
            }
            "--frame" => {
                frame = Some(
                    it.next()
                        .ok_or("--frame needs a number")?
                        .parse()
                        .map_err(|e| format!("--frame: {e}"))?,
                )
            }
            "--all" => all = true,
            "--list" => list = true,
            "--targets" => targets = true,
            "--native-textures" => native_textures = true,
            "--bitmap-text" => bitmap_text = true,
            "--display" => {
                let v = it.next().ok_or("--display needs WIDTHxHEIGHT")?;
                let (w, h) = v.split_once('x').ok_or("--display needs WIDTHxHEIGHT")?;
                display = Some((
                    w.parse().map_err(|e| format!("--display: {e}"))?,
                    h.parse().map_err(|e| format!("--display: {e}"))?,
                ));
            }
            "--stop" => {
                stop = Some(
                    it.next()
                        .ok_or("--stop needs a number")?
                        .parse()
                        .map_err(|e| format!("--stop: {e}"))?,
                )
            }
            "-h" | "--help" => return Err(String::new()),
            _ if dump.is_none() => dump = Some(PathBuf::from(a)),
            _ => return Err(format!("unexpected argument {a}")),
        }
    }
    Ok(Args {
        dump: dump.ok_or("missing dump path")?,
        out,
        scale,
        frame,
        all,
        list,
        targets,
        stop,
        native_textures,
        bitmap_text,
        display,
        bench,
        repeat,
    })
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgba).map_err(|e| e.to_string())?;
    Ok(())
}

fn run() -> Result<(), String> {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            return Err("usage: gs-replay <dump.gs[.xz|.zst]> [--out DIR] [--scale N] [--frame N | --all] [--display WxH] [--bench] [--repeat N] [--native-textures] [--bitmap-text] [--list] [--targets] [--stop N]".into());
        }
    };
    let t0 = Instant::now();
    let dump = GsDump::open(&args.dump).map_err(|e| e.to_string())?;
    let frames = dump.frames();
    println!(
        "dump: serial {:?}, crc {:08x}, state v{}, {} packets, {} frames (loaded in {:.2?})",
        dump.serial,
        dump.crc,
        dump.state_version,
        dump.packets.len(),
        frames,
        t0.elapsed()
    );
    let mut gs = dump.initial_gs().map_err(|e| e.to_string())?;
    // --display: present at the monitor's size, internal resolution to match.
    let settings = match args.display {
        Some((w, h)) => Settings::for_display(w, h),
        None => Settings {
            scale: [args.scale as f32; 2],
            ..Default::default()
        },
    };
    let mut r = Renderer::new(Settings {
        smooth_textures: !args.native_textures,
        crisp_text: !args.bitmap_text,
        effects: effects_from_env(),
        ..settings
    })
    .map_err(|e| e.to_string())?;
    // SOR_FX_STRENGTH=bloom=0.5,light_haze=0: effect strengths.
    if let Ok(v) = std::env::var("SOR_FX_STRENGTH") {
        for kv in v.split(',') {
            if let Some((n, x)) = kv.split_once('=') {
                match (sor_render::effects::Effect::from_name(n.trim()), x.trim().parse::<f32>()) {
                    (Some(e), Ok(x)) => r.set_effect_strength(e, x),
                    _ => eprintln!("SOR_FX_STRENGTH: bad entry {kv}"),
                }
            }
        }
    }
    std::fs::create_dir_all(&args.out).map_err(|e| format!("{}: {e}", args.out.display()))?;
    let want = |i: usize| args.all || args.frame.map(|f| f == i).unwrap_or(i + 1 == frames.max(1));
    let stem = args
        .dump
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.split('.').next().unwrap_or(s).to_string())
        .unwrap_or_else(|| "dump".into());

    let mut frame = 0usize;
    let mut draws = 0usize;
    let mut tris = 0usize;
    let mut draws_run = 0usize;
    let t1 = Instant::now();
    let mut bench_ms: Vec<f64> = Vec::new();
    let mut bench_last = Instant::now();
    // Time spent in the renderer (execute, present and the GPU wait), the
    // rest being GS emulation and dump reading.
    let mut render_s = 0.0f64;
    let n = dump.packets.len();
    let replay_from: usize = std::env::var("GS_REPLAY_FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for p in dump.packets.iter().cycle().take(n * args.repeat.max(1)) {
        match p {
            Packet::Transfer { path, data } => gs.feed_path(*path as usize, data),
            Packet::Registers(regs) => gs.priv_regs = **regs,
            Packet::ReadFifo { .. } => {}
            Packet::VSync { field } => gs.vsync(*field),
        }
        let cmds = gs.take_commands();
        for c in &cmds {
            if args.list && want(frame) {
                match c {
                    Command::Draw(d) => {
                        let st = &d.state;
                        if std::env::var_os("GS_REPLAY_VERTS").is_some() {
                            for v in &d.vertices {
                                println!(
                                    "  v x={} y={} z={} s={} t={} q={} rgba={:?}",
                                    v.x, v.y, v.z, v.s, v.t, v.q, v.rgba
                                );
                            }
                        }
                        if std::env::var_os("GS_REPLAY_PAL").is_some() {
                            if let Some(p) = &d.palette {
                                let v: Vec<String> = p.iter().map(|c| format!("{c:08x}")).collect();
                                println!("  palette {}", v.join(" "));
                            }
                        }
                        if let Some((px, py)) =
                            std::env::var("GS_REPLAY_PIXEL").ok().and_then(|v| {
                                let (a, b) = v.split_once(',')?;
                                Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))
                            })
                        {
                            let (px, py) = (px + 0.5, py + 0.5);
                            for (ti, tri) in d.vertices.chunks_exact(3).enumerate() {
                                let (a, b, c) = (&tri[0], &tri[1], &tri[2]);
                                let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
                                if area == 0.0 {
                                    continue;
                                }
                                let w0 = ((b.x - px) * (c.y - py) - (c.x - px) * (b.y - py)) / area;
                                let w1 = ((c.x - px) * (a.y - py) - (a.x - px) * (c.y - py)) / area;
                                let w2 = 1.0 - w0 - w1;
                                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                                    let z = w0 as f64 * a.z as f64
                                        + w1 as f64 * b.z as f64
                                        + w2 as f64 * c.z as f64;
                                    println!("  hit tri {ti} z={z:.0} rgba={:?}", a.rgba);
                                }
                            }
                        }
                        println!(
                            "  draw {:?} z={}..{} bbox={:.0},{:.0}-{:.0},{:.0} fogcol={:06x} n={} fbp={:#x} fbw={} fpsm={:#x} fbmsk={:08x} zbp={:#x} zmsk={} test={:#x} abe={} alpha={:#x} tme={} tex0={:#x} tbp={:#x} psm={:#x} tfx={} tcc={} clamp={:#x} scissor={:#x} fst={} fge={} zpsm={:#x} tex1={:#x} mxl={} mmin={} mmag={} dthe={} texa={:#x} fba={}",
                            d.kind, d.vertices.iter().map(|v| v.z).min().unwrap_or(0), d.vertices.iter().map(|v| v.z).max().unwrap_or(0), d.vertices.iter().map(|v| v.x).fold(f32::MAX, f32::min), d.vertices.iter().map(|v| v.y).fold(f32::MAX, f32::min), d.vertices.iter().map(|v| v.x).fold(f32::MIN, f32::max), d.vertices.iter().map(|v| v.y).fold(f32::MIN, f32::max), st.fogcol, d.vertices.len(), st.frame.fbp(), st.frame.fbw(), st.frame.psm(), st.frame.fbmsk(),
                            st.zbuf.zbp(), st.zbuf.zmsk(), st.test.0, st.abe, st.alpha.0, st.tme, st.tex0.0, st.tex0.tbp0(),
                            st.tex0.psm(), st.tex0.tfx(), st.tex0.tcc(), st.clamp.0, st.scissor.0, st.fst, st.fge, st.zbuf.psm(), st.tex1.0, st.tex1.mxl(), st.tex1.mmin(), st.tex1.mmag(), st.dthe, st.texa.0, st.fba
                        );
                        if std::env::var_os("GS_REPLAY_VERTS").is_some()
                            && d.kind == sor_gs::draw::DrawKind::Sprites
                        {
                            for v in d.vertices.iter().take(6) {
                                println!(
                                    "    v x={} y={} s={} t={} q={} rgba={:?}",
                                    v.x, v.y, v.s, v.t, v.q, v.rgba
                                );
                            }
                        }
                    }
                    Command::MemWrite { rect, .. } => println!("  memwrite {rect:?}"),
                    Command::MemRead(rect) => println!("  memread {rect:?}"),
                    Command::VSync { .. } => println!("  vsync"),
                    Command::Native { frame, anchor, .. } => println!("  native item {anchor} of frame {frame}"),
                }
            }
            if let (Command::Draw(d), true, Some(dir)) =
                (c, want(frame), std::env::var_os("GS_REPLAY_TEXTURES"))
            {
                if let Some(t) = &d.texture {
                    let t = t.get(&gs.mem);
                    let path = Path::new(&dir).join(format!(
                        "tex_{:06}_{:x}_psm{:02x}.png",
                        t.id,
                        t.tex0.tbp0(),
                        t.tex0.psm()
                    ));
                    if !path.exists() {
                        let _ = std::fs::create_dir_all(&dir);
                        let px: Vec<u8> = t
                            .texels
                            .iter()
                            .flat_map(|v| {
                                let b = v.to_le_bytes();
                                [b[0], b[1], b[2], 255]
                            })
                            .collect();
                        write_png(&path, t.width, t.height, &px)?;
                    }
                }
            }
            if let Command::Draw(d) = c {
                draws += 1;
                tris += d.vertices.len() / 3;
            }
        }
        let skip: Option<(usize, usize)> = std::env::var("GS_REPLAY_SKIP").ok().and_then(|v| {
            let (a, b) = v.split_once('-')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        });
        let skip_frame: Option<usize> = std::env::var("GS_REPLAY_SKIP_FRAME")
            .ok()
            .and_then(|v| v.parse().ok());
        let in_scope = match skip_frame {
            Some(f) => frame == f,
            None => want(frame),
        };
        let cmds: Vec<Command> = if (args.stop.is_some() || skip.is_some()) && in_scope {
            let n = args.stop.unwrap_or(usize::MAX);
            let mut kept = Vec::new();
            for c in cmds {
                let is_draw = matches!(c, Command::Draw(_));
                // Past --stop, memory uploads are held back too, so targets
                // show the state at that draw.
                if matches!(c, Command::MemWrite { .. }) && draws_run >= n {
                    continue;
                }
                if is_draw
                    && (draws_run >= n
                        || skip
                            .map(|(a, b)| draws_run >= a && draws_run < b)
                            .unwrap_or(false))
                {
                    if is_draw {
                        draws_run += 1;
                    }
                    continue;
                }
                if is_draw {
                    draws_run += 1;
                }
                kept.push(c);
            }
            kept
        } else {
            cmds
        };
        let te = Instant::now();
        // GS_REPLAY_FROM=N: only render from frame N (GS memory still
        // follows every frame), for quick looks deep into long dumps.
        if frame >= replay_from {
            r.execute(&cmds, &gs.mem);
        }
        render_s += te.elapsed().as_secs_f64();
        if let Packet::VSync { .. } = p {
            if args.bench {
                let te = Instant::now();
                r.present(&gs.priv_regs, &gs.mem);
                let _ = r.device.poll(wgpu::PollType::wait_indefinitely());
                render_s += te.elapsed().as_secs_f64();
                let now = Instant::now();
                bench_ms.push((now - bench_last).as_secs_f64() * 1000.0);
                bench_last = now;
            } else if want(frame) {
                if let Some(tex) = r.present(&gs.priv_regs, &gs.mem) {
                    let (w, h, px) = r.read_rgba(&tex);
                    let path = args
                        .out
                        .join(format!("{stem}_f{frame:03}_x{}.png", args.scale));
                    write_png(&path, w, h, &px)?;
                    println!("frame {frame}: {draws} draws, {tris} triangles, {} targets -> {} ({w}x{h})", r.target_count(), path.display());
                } else {
                    println!("frame {frame}: display off");
                }
                if args.targets {
                    for ((fbp, fbw), w, h, px) in r.read_targets() {
                        let path = args
                            .out
                            .join(format!("{stem}_f{frame:03}_fbp{fbp:03x}_w{fbw}.png"));
                        write_png(&path, w, h, &px)?;
                        let mut rgb = px.clone();
                        for p in rgb.chunks_mut(4) {
                            p[3] = 255;
                        }
                        write_png(
                            &args
                                .out
                                .join(format!("{stem}_f{frame:03}_fbp{fbp:03x}_w{fbw}_rgb.png")),
                            w,
                            h,
                            &rgb,
                        )?;
                        let alpha: Vec<u8> =
                            px.chunks(4).flat_map(|p| [p[3], p[3], p[3], 255]).collect();
                        write_png(
                            &args
                                .out
                                .join(format!("{stem}_f{frame:03}_fbp{fbp:03x}_w{fbw}_a.png")),
                            w,
                            h,
                            &alpha,
                        )?;
                    }
                }
            }
            frame += 1;
            draws_run = 0;
            draws = 0;
            tris = 0;
            // --frame N: nothing past it is wanted.
            if !args.all && !args.bench && args.frame.is_some_and(|f| frame > f) {
                break;
            }
        }
    }
    if frames == 0 {
        // A dump cut before its first VSync: show what was drawn.
        if let Some(tex) = r.present(&gs.priv_regs, &gs.mem) {
            let (w, h, px) = r.read_rgba(&tex);
            let path = args.out.join(format!("{stem}_end_x{}.png", args.scale));
            write_png(&path, w, h, &px)?;
            println!("end of dump -> {}", path.display());
        }
    }
    println!("replayed in {:.2?}", t1.elapsed());
    if args.bench && !bench_ms.is_empty() {
        // The first frames create buffers; report them apart.
        let warm = (bench_ms.len() / 2).min(5);
        let mut rest = bench_ms[warm..].to_vec();
        rest.sort_by(f64::total_cmp);
        if let (Some(lo), Some(hi)) = (rest.first(), rest.last()) {
            let mean = rest.iter().sum::<f64>() / rest.len() as f64;
            println!(
                "bench: {} frames (first {warm}: {:.1?} ms), then mean {mean:.2} ms, median {:.2} ms, min {lo:.2}, max {hi:.2} (scale {:?})",
                bench_ms.len(),
                &bench_ms[..warm],
                rest[rest.len() / 2],
                r.settings().scale
            );
            println!(
                "bench: renderer {:.0}% of the time ({:.1} ms a frame)",
                render_s * 100.0 / t1.elapsed().as_secs_f64(),
                render_s * 1000.0 / bench_ms.len() as f64
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

/// `SOR_FX_OFF=bloom,motion_blur,...` (or `all`): effects to leave out.
fn effects_from_env() -> sor_render::effects::Effects {
    use sor_render::effects::{Effect, Effects};
    let mut fx = Effects::ALL_ON;
    if let Ok(v) = std::env::var("SOR_FX_OFF") {
        for n in v.split(',').map(str::trim) {
            if n == "all" {
                Effect::ALL.into_iter().for_each(|e| fx.set(e, false));
            } else if let Some(e) = Effect::from_name(n) {
                fx.set(e, false);
            } else {
                eprintln!("SOR_FX_OFF: unknown effect {n}");
            }
        }
    }
    fx
}
