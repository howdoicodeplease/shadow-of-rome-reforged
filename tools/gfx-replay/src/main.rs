//! `gfx-replay REC[.zst] [--out DIR] [--from N] [--every K] [--to N]
//!            [--scale S | --display WxH] [--no-render] [--fix-tte] [--vu-check]
//!            [--pipeline] [--ring-dump N:FILE]`
//!
//! A bug report's `gfx.sorgfx` (`SORGFX2`, see `sor_gfx::record::Ring`)
//! starts from a saved front-end state and plays the same way; frame 0 is
//! the first frame it holds.
//!
//! Replays a front-end recording (`SOR_GFX_RECORD`, see `sor_gfx::record`)
//! through the VU1 stage, the GS model and the renderer, writing every K-th
//! frame from N on as PNG and printing what the front end could not handle.

#![forbid(unsafe_code)]

use std::io::Read;
use std::path::PathBuf;
use std::time::Instant;

use sor_gfx::record::{self, Event};
use sor_platform::hw::Channel;
use sor_render::{Renderer, Settings};

mod census;

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut h| h.write_image_data(rgba))
        .map_err(|e| e.to_string())
}

/// Repairs a VIF1 stream recorded before the DMA's TTE fix, which put a
/// tag's two VIFcodes in the first half of its quadword instead of the
/// second, so data following them started 8 bytes late. At each VIFcode
/// on a quadword boundary followed by two zero words, the halves swap.
fn fix_tte(d: &[u8]) -> Vec<u8> {
    let mut d = d.to_vec();
    let w = |d: &[u8], i: usize| -> u32 {
        d.get(i..i + 4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            .unwrap_or(0)
    };
    let (mut cl, mut wl) = (1u32, 1u32);
    let mut i = 0usize;
    while i + 4 <= d.len() {
        if i % 16 == 0 && i + 16 <= d.len() && w(&d, i + 8) == 0 && w(&d, i + 12) == 0 {
            let (a, b) = d[i..i + 16].split_at_mut(8);
            a.swap_with_slice(b);
            i += 8;
            continue;
        }
        let code = w(&d, i);
        i += 4;
        let cmd = (code >> 24) & 0x7f;
        let num = (code >> 16) & 0xff;
        let imm = code & 0xffff;
        match cmd {
            0x01 => {
                cl = (imm & 0xff).max(1);
                wl = ((imm >> 8) & 0xff).max(1);
            }
            0x20 => i += 4,
            0x30 | 0x31 => i += 16,
            0x4a => i += if num == 0 { 256 } else { num } as usize * 8,
            0x50 | 0x51 => {
                i = (i + 15) & !15;
                i += if imm == 0 { 65536 } else { imm } as usize * 16;
            }
            c if c & 0x60 == 0x60 => {
                let n = if num == 0 { 256 } else { num };
                // Vectors read: with WL > CL, filled rows read nothing.
                let reads = if wl <= cl {
                    n
                } else {
                    cl * (n / wl) + (n % wl).min(cl)
                };
                let (vn, vl) = ((c >> 2) & 3, c & 3);
                let vbits = if vl == 3 { 16 } else { (32 >> vl) * (vn + 1) };
                i += (reads * vbits).div_ceil(32) as usize * 4;
            }
            _ => {}
        }
    }
    d
}

/// Runs each traced native call again on the original microcode and
/// compares what both kicked to the GIF.
struct VuCheck {
    vm: vu1_dis::sim::Vu1,
    calls: std::collections::BTreeMap<String, (u64, u64)>,
    shown: std::collections::BTreeMap<String, u32>,
}

impl VuCheck {
    fn new() -> Self {
        VuCheck {
            vm: vu1_dis::sim::Vu1::new(vec![(0, 0); 2048]),
            calls: Default::default(),
            shown: Default::default(),
        }
    }

    fn check(&mut self, frame: u64, t: sor_vu1::vif::Traced) {
        let vm = &mut self.vm;
        vm.code = t
            .micro
            .chunks_exact(8)
            .map(|c| {
                (
                    u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                    u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                )
            })
            .collect();
        vm.executed = vec![0; vm.code.len()];
        for a in 0..1024u32 {
            vm.mem[a as usize] = t.mem.q(a);
        }
        vm.top = t.top as u16;
        vm.itop = t.itop as u16;
        vm.kicks.clear();
        vm.hazards.clear();
        let name = format!("{:?}", t.kind);
        if std::env::var_os("SOR_VU_DUMP").is_some() && !self.calls.contains_key(&name) {
            let fl = |a: u32| t.mem.q(a).map(f32::from_bits);
            println!(
                "{name} itop {:#x}: Wc {:?} {:?} {:?} {:?}",
                t.itop,
                fl(0x3f0),
                fl(0x3f1),
                fl(0x3f2),
                fl(0x3f3)
            );
            println!(
                "  Ws {:?} {:?} {:?} {:?}",
                fl(0x3f4),
                fl(0x3f5),
                fl(0x3f6),
                fl(0x3f7)
            );
            println!(
                "  V {:?} {:?} {:?} {:?}",
                fl(0x102),
                fl(0x103),
                fl(0x104),
                fl(0x105)
            );
        }
        let res = vm.run(t.entry, 2_000_000);
        let orig: Vec<Vec<u8>> = vm
            .kicks
            .iter()
            .map(|k| {
                let mut v = Vec::new();
                for b in &k.blocks {
                    for w in b.tag.iter().chain(b.data.iter().flatten()) {
                        v.extend_from_slice(&w.to_le_bytes());
                    }
                }
                v
            })
            .collect();
        let e = self.calls.entry(name.clone()).or_default();
        e.0 += 1;
        if res.is_ok() && orig == t.kicks {
            return;
        }
        e.1 += 1;
        let n = self.shown.entry(name.clone()).or_default();
        if *n >= 3 {
            return;
        }
        *n += 1;
        println!(
            "vu-check {name} frame {frame} entry {:?} top {} itop {}: {:?}, kicks native {} original {}",
            t.entry,
            t.top,
            t.itop,
            res.err(),
            t.kicks.len(),
            orig.len()
        );
        for (k, (a, b)) in t.kicks.iter().zip(&orig).enumerate() {
            if a != b {
                println!(
                    "  kick {k}: native {} bytes, original {} bytes",
                    a.len(),
                    b.len()
                );
                let mut shown = 0;
                for q in 0..a.len().max(b.len()) / 16 {
                    let qa = a.get(q * 16..q * 16 + 16);
                    let qb = b.get(q * 16..q * 16 + 16);
                    if qa != qb {
                        let h = |x: Option<&[u8]>| {
                            x.map(|x| {
                                x.chunks(4)
                                    .map(|w| {
                                        format!(
                                            "{:08x}",
                                            u32::from_le_bytes([w[0], w[1], w[2], w[3]])
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            })
                            .unwrap_or_default()
                        };
                        println!("    qw {q}: native {} | original {}", h(qa), h(qb));
                        shown += 1;
                        if shown >= 6 {
                            break;
                        }
                    }
                }
                break;
            }
        }
    }
}

fn run() -> Result<(), String> {
    let mut it = std::env::args().skip(1);
    let mut input = None;
    let mut out = PathBuf::from("captures/gfx");
    let mut fb_bases = std::collections::HashSet::new();
    let (mut from, mut every, mut to) = (0u64, 60u64, u64::MAX);
    let mut scale = 1.0f32;
    let mut display = None;
    let mut render = true;
    let mut tte = false;
    let mut vu_check = None;
    let mut pipeline = false;
    let mut ring_dump: Option<(u64, PathBuf)> = None;
    let mut wide = false;
    let mut aspect = 16.0f32 / 9.0;
    let mut hud = f32::INFINITY;
    let mut fix_2d = true;
    let mut fov = 1.0f32;
    let mut cut43 = false;
    let mut menus43 = false;
    let mut wide_art: Option<(String, bool)> = None;
    let mut census = None;
    let ratio = |v: Option<String>, what: &str| -> Result<f32, String> {
        let v = v.ok_or(format!("{what} needs W:H or a number"))?;
        match v.split_once(':') {
            Some((a, b)) => Ok(a.parse::<f32>().map_err(|e| e.to_string())? / b.parse::<f32>().map_err(|e| e.to_string())?),
            None if v == "edges" => Ok(f32::INFINITY),
            None => v.parse().map_err(|e: std::num::ParseFloatError| e.to_string()),
        }
    };
    let num = |v: Option<String>, what: &str| -> Result<u64, String> {
        v.ok_or(format!("{what} needs a number"))?
            .parse()
            .map_err(|e| format!("{what}: {e}"))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = it.next().ok_or("--out needs a folder")?.into(),
            "--from" => from = num(it.next(), "--from")?,
            "--every" => every = num(it.next(), "--every")?.max(1),
            "--to" => to = num(it.next(), "--to")?,
            "--scale" => scale = num(it.next(), "--scale")? as f32,
            "--display" => {
                let v = it.next().ok_or("--display needs WxH")?;
                let (w, h) = v.split_once('x').ok_or("--display needs WxH")?;
                display = Some((
                    w.parse().map_err(|_| "--display width")?,
                    h.parse().map_err(|_| "--display height")?,
                ));
            }
            "--no-render" => render = false,
            "--fix-tte" => tte = true,
            "--vu-check" => vu_check = Some(VuCheck::new()),
            "--pipeline" => pipeline = true,
            // Bug-report ring buffer test: replays through the pipeline
            // with the ring on and writes it out after frame N.
            "--ring-dump" => {
                let v = it.next().ok_or("--ring-dump N:FILE")?;
                let (n, f) = v.split_once(':').ok_or("--ring-dump N:FILE")?;
                ring_dump = Some((n.parse::<u64>().map_err(|_| "--ring-dump N:FILE")?, PathBuf::from(f)));
                pipeline = true;
            }
            "--wide" => wide = true,
            // Picture shape, e.g. 21:9 or 2.37 (implies --wide).
            "--aspect" => {
                aspect = ratio(it.next(), "--aspect")?;
                wide = true;
            }
            // HUD area: edges, 16:9 or 4:3.
            "--hud" => hud = ratio(it.next(), "--hud")?,
            "--stretch-2d" => fix_2d = false,
            // Field of view in percent of the game's.
            "--fov" => fov = num(it.next(), "--fov")? as f32 / 100.0,
            "--cutscenes-43" => cut43 = true,
            "--menus-43" => menus43 = true,
            // Wide pictures folder (`sor_mod::wideart`); `--wide-art-dump` also writes its _dump.
            "--wide-art" => wide_art = it.next().map(|d| (d, false)),
            "--wide-art-dump" => wide_art = it.next().map(|d| (d, true)),
            // Per-system share of GS primitives (see `census`).
            "--census" => {
                census = Some(census::Census::default());
                render = false;
            }
            _ if input.is_none() => input = Some(PathBuf::from(a)),
            o => return Err(format!("unknown argument {o}")),
        }
    }
    let input = input.ok_or("usage: gfx-replay REC[.zst] [--out DIR] [--from N] [--every K] [--to N] [--scale S | --display WxH] [--no-render]")?;
    let file = std::fs::File::open(&input).map_err(|e| format!("{}: {e}", input.display()))?;
    let mut head = [0u8; 4];
    {
        use std::io::Read as _;
        std::fs::File::open(&input)
            .and_then(|mut f| f.read_exact(&mut head))
            .map_err(|e| e.to_string())?;
    }
    let src: Box<dyn Read> = if head == [0x28, 0xb5, 0x2f, 0xfd] {
        Box::new(
            ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file))
                .map_err(|e| format!("zstd: {e:?}"))?,
        )
    } else {
        Box::new(file)
    };
    let mut rd = record::Reader::new(std::io::BufReader::with_capacity(1 << 20, src))
        .map_err(|e| e.to_string())?;
    let table = std::mem::take(&mut rd.table);
    println!("recording: {} programs known", table.len());
    // A bug report's ring buffer starts mid-run, from a saved front end.
    let start_state = rd.start_state.take();
    if let Some(st) = &start_state {
        println!("recording: starts from a saved front-end state ({} KB)", st.len() / 1024);
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut r = if render {
        let settings = match display {
            Some((w, h)) => Settings::for_display(w, h),
            None => Settings {
                scale: [scale; 2],
                ..Default::default()
            },
        };
        let mut settings = Settings {
            widescreen: wide,
            aspect,
            fix_2d,
            hud_aspect: hud,
            fov,
            cutscenes_43: cut43,
            cutscenes_fill: false,
            fill_menus: !menus43,
            effects: effects_from_env(),
            ..settings
        };
        if display.is_some() {
            settings.scale = settings.fit(sor_render::GAME_DISPLAY);
        }
        let mut rr = Renderer::new(settings).map_err(|e| e.to_string())?;
        // Ray tracing as `SOR_RT` asks (the renderer only reads it once
        // a setting is applied).
        if std::env::var_os("SOR_RT").is_some() {
            rr.set_ray_tracing(0);
        }
        if let Some((d, dump)) = &wide_art {
            rr.set_wide_art(Some(Box::new(sor_mod::wideart::WideArtDir::new(std::path::Path::new(d), *dump))));
        }
        Some(rr)
    } else {
        None
    };
    if pipeline {
        return run_pipeline(rd, table, start_state, r, from, every, to, tte, &out, ring_dump);
    }
    let mut fe = sor_gfx::Frontend::new(table);
    if let Some(st) = &start_state {
        fe.load_state(st)?;
    }
    fe.vif1.trace = vu_check.is_some() || census.is_some();
    fe.vif1.widescreen = wide;
    fe.vif1.squeeze = sor_vu1::squeeze_for(aspect);
    fe.vif1.fov = fov;
    let t0 = Instant::now();
    let mut f = 0u64;
    while let Some(e) = rd.next_event() {
        match &e {
            Event::Vif1(d) if census.is_some() => {
                let Some(c) = census.as_mut() else { continue };
                c.push(fe.take_commands(), None);
                let outs = fe.vif1.feed(d);
                let mut kicks: std::collections::VecDeque<(Option<sor_vu1::Kind>, Vec<u8>)> =
                    std::mem::take(&mut fe.vif1.traced)
                        .into_iter()
                        .flat_map(|t| t.kicks.into_iter().map(move |k| (t.kind, k)))
                        .collect();
                for o in outs {
                    match o {
                        sor_vu1::Output::Path1(g) | sor_vu1::Output::Skim(g) => {
                            let kind = match kicks.pop_front() {
                                Some((k, bytes)) if bytes == g => k,
                                _ => None,
                            };
                            fe.gs.feed_path(1, &g);
                            c.push(fe.take_commands(), kind);
                        }
                        sor_vu1::Output::Path2(g) => {
                            fe.gs.feed_path(2, &g);
                            c.push(fe.take_commands(), None);
                        }
                        sor_vu1::Output::Unsupported { .. } => {}
                    }
                }
            }
            Event::Vif1(d) => {
                if tte {
                    fe.submit_one(Channel::Vif1, &fix_tte(d));
                } else {
                    fe.submit_one(Channel::Vif1, d);
                }
                if let Some(c) = vu_check.as_mut() {
                    let traced = std::mem::take(&mut fe.vif1.traced);
                    for t in traced.into_iter().filter(|_| f >= from) {
                        c.check(f, t);
                    }
                }
            }
            Event::Gif(d) => fe.submit_one(Channel::Gif, d),
            Event::Write(a, v) => fe.apply_writes(&[(*a, *v)]),
            Event::VSync(field) => {
                fe.vsync(*field);
                let cmds = fe.take_commands();
                if let Some(c) = census.as_mut() {
                    c.push(cmds.clone(), None);
                    c.vsync(f >= from);
                }
                if r.is_none() {
                    // What a renderer would ask the CPU to decode: textures
                    // not read straight from a GPU frame or depth buffer.
                    for c in &cmds {
                        if let sor_gs::Command::Draw(d) = c {
                            fb_bases.insert(d.state.frame.fbp());
                            fb_bases.insert(d.state.zbuf.zbp());
                            if let Some(t) = &d.texture {
                                let tb = t.tex0.tbp0();
                                if tb % 32 != 0 || !fb_bases.contains(&(tb / 32)) {
                                    t.get(&fe.gs.mem);
                                }
                            }
                        }
                    }
                }
                if let (Some(r), true) = (r.as_mut(), f >= from) {
                    r.execute(&cmds, &fe.gs.mem);
                    let tex = r.present(&fe.gs.priv_regs, &fe.gs.mem);
                    if (f - from) % every == 0 {
                        let draws = cmds
                            .iter()
                            .filter(|c| matches!(c, sor_gs::Command::Draw(_)))
                            .count();
                        match tex {
                            Some(t) => {
                                let (w, h, px) = r.read_rgba(&t);
                                let p = out.join(format!("f{f:05}.png"));
                                write_png(&p, w, h, &px)?;
                                println!("frame {f}: {draws} draws -> {}", p.display());
                            }
                            None => println!("frame {f}: {draws} draws, display off"),
                        }
                    }
                }
                f += 1;
                if !render && f % 500 == 0 {
                    println!(
                        "frame {f}: {:.1?}, decodes {}, uploaded {} KB",
                        t0.elapsed(),
                        fe.gs.decodes,
                        fe.gs.upload_bytes / 1024
                    );
                }
                if f > to {
                    break;
                }
            }
        }
    }
    println!(
        "{f} frames in {:.1?}; invalid GS setups dropped {}",
        t0.elapsed(),
        fe.gs.invalid
    );
    println!("{:?}", fe.stats);
    if let Some(c) = &census {
        c.report();
    }
    if let Some(c) = vu_check {
        for (k, (n, bad)) in c.calls {
            println!("vu-check {k}: {n} calls, {bad} differ");
        }
    }
    Ok(())
}

/// `--pipeline`: the front end on its own threads (`sor_gfx::Pipeline`), as
/// the game runs it; this thread reads the recording and renders.
#[allow(clippy::too_many_arguments)]
fn run_pipeline(
    mut rd: record::Reader<std::io::BufReader<Box<dyn Read>>>,
    table: sor_vu1::ProgramTable,
    start_state: Option<Vec<u8>>,
    mut r: Option<Renderer>,
    from: u64,
    every: u64,
    to: u64,
    tte: bool,
    out: &std::path::Path,
    ring_dump: Option<(u64, PathBuf)>,
) -> Result<(), String> {
    use sor_platform::hw::{DmaEnd, DmaPacket};
    let mut p = sor_gfx::Pipeline::new(table, false);
    if ring_dump.is_some() {
        let secs = std::env::var("SOR_BUGREPORT_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
        p.set_ring(secs, usize::MAX);
    }
    if let Some(st) = start_state {
        p.load_state(st)?;
    }
    let t0 = Instant::now();
    let (mut writes, mut packets) = (Vec::new(), Vec::new());
    let (mut submitted, mut shown) = (0u64, 0u64);
    let mut fb_bases = std::collections::HashSet::new();
    let (mut vu1, mut gs, mut busy, mut n) = (0f64, 0f64, 0f64, 0u64);
    let mut window = Instant::now();
    let mut show = |fr: sor_gfx::Frame, r: &mut Option<Renderer>, f: u64| -> Result<(), String> {
        let tb = Instant::now();
        match r.as_mut() {
            Some(r) if f >= from => {
                r.execute(&fr.commands, &fr.mem);
                let tex = r.present(&fr.priv_regs, &fr.mem);
                if (f - from) % every == 0 {
                    if let Some(t) = tex {
                        let (w, h, px) = r.read_rgba(&t);
                        let path = out.join(format!("f{f:05}.png"));
                        write_png(&path, w, h, &px)?;
                    }
                }
            }
            Some(_) => {}
            None => {
                for c in &fr.commands {
                    if let sor_gs::Command::Draw(d) = c {
                        fb_bases.insert(d.state.frame.fbp());
                        fb_bases.insert(d.state.zbuf.zbp());
                        if let Some(t) = &d.texture {
                            let b = t.tex0.tbp0();
                            if b % 32 != 0 || !fb_bases.contains(&(b / 32)) {
                                t.get(&fr.mem);
                            }
                        }
                    }
                }
            }
        }
        if f >= from {
            vu1 += fr.vu1_time.as_secs_f64();
            gs += fr.gs_time.as_secs_f64();
            busy += tb.elapsed().as_secs_f64();
            n += 1;
        }
        Ok(())
    };
    while let Some(e) = rd.next_event() {
        match e {
            Event::Vif1(d) => packets.push(DmaPacket {
                channel: Channel::Vif1,
                data: if tte { fix_tte(&d) } else { d },
                end: DmaEnd::Done,
                chunks: Vec::new(),
            }),
            Event::Gif(d) => packets.push(DmaPacket {
                channel: Channel::Gif,
                data: d,
                end: DmaEnd::Done,
                chunks: Vec::new(),
            }),
            Event::Write(a, v) => writes.push((a, v)),
            Event::VSync(field) => {
                p.submit(
                    std::mem::take(&mut writes),
                    std::mem::take(&mut packets),
                    field,
                );
                submitted += 1;
                if let Some((n, file)) = ring_dump.as_ref().filter(|(n, _)| *n == submitted) {
                    match p.dump_ring() {
                        Some((bytes, frames)) => {
                            std::fs::write(file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
                            println!(
                                "ring: {frames} frames ({} to {}), {} KB ({} KB a frame) -> {}",
                                n - u64::from(frames),
                                n - 1,
                                bytes.len() / 1024,
                                bytes.len() / 1024 / frames.max(1) as usize,
                                file.display()
                            );
                        }
                        None => println!("ring: nothing kept yet"),
                    }
                }
                if submitted == from {
                    window = Instant::now();
                }
                // The game keeps two frames in flight; take the rest.
                while p.in_flight() > 2 {
                    let fr = p.wait_frame().ok_or("pipeline stopped")?;
                    show(fr, &mut r, shown)?;
                    shown += 1;
                }
                if submitted % 500 == 0 {
                    println!("frame {submitted}: {:.1?}", t0.elapsed());
                }
                if submitted > to {
                    break;
                }
            }
        }
    }
    while let Some(fr) = p.wait_frame() {
        show(fr, &mut r, shown)?;
        shown += 1;
    }
    let wall = window.elapsed().as_secs_f64();
    if n > 0 {
        let k = 1000.0 / n as f64;
        println!(
            "from frame {from}: {:.2} ms/frame overall; per frame VU1 {:.2} ms, GS {:.2} ms, render/decode {:.2} ms",
            wall * k,
            vu1 * k,
            gs * k,
            busy * k
        );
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
