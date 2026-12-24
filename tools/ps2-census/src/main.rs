//! `ps2-census`: what still goes through the PS2 graphics path, and which
//! game routine sends it.
//!
//! Runs a scene headless (no window, no renderer) with the machine's writer
//! map on (`sor_machine::writers`): every 16-byte line of guest memory
//! remembers the guest call path that last wrote it. The front end is fed
//! packet by packet, DMA chunk by DMA chunk, and everything the GS model
//! does for a chunk is put down to the routine that wrote that chunk's data:
//!
//! - draws still made by the GS model (not replaced by a native item),
//! - image transfers into GS local memory (textures, CLUTs, frame copies),
//! - local memory read-backs,
//! - data owned by a native item but still run through VU1/GS (skimmed
//!   program calls, owned GIF data): what "VU1/GS fully off" has to remove.
//!
//! ```text
//! ps2-census tests/scenes/scenes.ini --scene arena-fight --native all:native \
//!     --partial img.iso r.txt --elf elf [--frames N] [--from F] [--list F,..] \
//!     [--blame X,Y,W,H] [--out DIR] [--top N]
//! ps2-census --snap FILE.sorsnap --game game\ ...
//! ```
//!
//! Writes `DIR/census.txt` (per routine, averaged over the frames run),
//! `DIR/census.tsv` (the same, one row per routine and kind), and for each
//! `--list` frame `DIR/frame-NNNNN.txt`: every GS event of that frame in
//! order, native marks included, with target FRAME, TEX0 and the writer.

#![forbid(unsafe_code)]

mod names;
mod refs;
#[path = "../../scene-test/src/suite.rs"]
#[allow(dead_code)]
mod suite;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use sor_gs::Command;
use sor_machine::writers::{Writers, UNKNOWN};
use sor_machine::{Boot, BootOptions};
use sor_platform::cdvd::Disc;
use sor_platform::hw::{Channel, DmaPacket};
use sor_vu1::Output;

struct Args {
    suite: Option<PathBuf>,
    scene: Option<String>,
    snap: Option<PathBuf>,
    iso: Option<PathBuf>,
    game: Option<PathBuf>,
    partial: Option<(PathBuf, PathBuf)>,
    elf: Option<PathBuf>,
    native: Option<String>,
    frames: Option<u64>,
    from: u64,
    /// Skip cutscenes (movies, in-engine events) before counting starts.
    skip_movies: bool,
    list: Vec<u64>,
    /// Frames at which the machine is snapshotted and restored in place.
    resnap: Vec<u64>,
    blame: Option<[f32; 4]>,
    out: Option<PathBuf>,
    top: usize,
    /// Debug-tools start place (AREA[:DOOR[:SCENE]], hex area): boot from
    /// the disc straight into that area, no snapshot needed.
    start: Option<String>,
    /// Door jumps during the run: (frame, place).
    warps: Vec<(u64, String)>,
    /// Translated game source, to name code that uses an unknown packet's
    /// static address.
    src: PathBuf,
}

const USAGE: &str = "usage: ps2-census [SCENES.ini --scene NAME | --snap FILE | --start AREA[:DOOR[:SCENE]]] (--game DIR | --iso ISO | --partial IMG RANGES) [--elf ELF]
       [--native SPEC] [--frames N] [--from F] [--list F,F..] [--blame X,Y,W,H] [--out DIR] [--top N]
  --native SPEC   SOR_NATIVE for the run (default: the suite's native, else all:native; `none` = pure GS path)
  --frames N      frames to run (default: the scene's)
  --warp F:PLACE  at frame F, the game's own door jump to PLACE (hex area[:door[:scene]]), from a snapshot
  --start PLACE   boot from the disc into a debug-tools place (hex area, door, scene; e.g. 71:0, 20:4:1)
  --skip-movies   skip movies + in-engine cutscenes (the game's own skip) before --from;
                  SOR_CENSUS_MASH=1 also taps Cross (text boxes after a cutscene)
  --from F        census counts frames F.. only (default 2: native claims start a frame after a load)
  --list F,..     write frame-NNNNN.txt: that frame's GS events in order (draws, uploads, native marks)
  --blame X,Y,W,H in the --list frames, mark the draws whose box covers that rectangle (GS pixels)
  --top N         routines shown per section (default 25)
  --src DIR       translated game source (default crates/sor-sim/src): names the code that uses
                  the static address of a packet nobody wrote during the run
Screen effects: as the renderer with default settings (every effect with a native pass drawn natively);
SOR_NATIVE_POST (names, ids, all, none) overrides that as in a game run.";

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        suite: None,
        scene: None,
        snap: None,
        iso: None,
        game: None,
        partial: None,
        elf: None,
        native: None,
        frames: None,
        from: 2,
        skip_movies: false,
        list: Vec::new(),
        resnap: Vec::new(),
        blame: None,
        out: None,
        top: 25,
        src: PathBuf::from("crates/sor-sim/src"),
        start: None,
        warps: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    let need = |it: &mut dyn Iterator<Item = String>, k: &str| it.next().ok_or(format!("{k} needs a value"));
    while let Some(k) = it.next() {
        match k.as_str() {
            "--scene" => a.scene = Some(need(&mut it, &k)?),
            "--snap" => a.snap = Some(need(&mut it, &k)?.into()),
            "--iso" => a.iso = Some(need(&mut it, &k)?.into()),
            "--game" => a.game = Some(need(&mut it, &k)?.into()),
            "--partial" => {
                let i = need(&mut it, &k)?;
                let r = need(&mut it, &k)?;
                a.partial = Some((i.into(), r.into()));
            }
            "--elf" => a.elf = Some(need(&mut it, &k)?.into()),
            "--native" => a.native = Some(need(&mut it, &k)?),
            "--frames" => a.frames = Some(need(&mut it, &k)?.parse().map_err(|_| "--frames: number")?),
            "--skip-movies" => a.skip_movies = true,
            "--from" => a.from = need(&mut it, &k)?.parse().map_err(|_| "--from: number")?,
            "--list" => {
                for f in need(&mut it, &k)?.split(',') {
                    a.list.push(f.trim().parse().map_err(|_| "--list: frame numbers")?);
                }
            }
            "--resnap" => {
                for f in need(&mut it, &k)?.split(',') {
                    a.resnap.push(f.trim().parse().map_err(|_| "--resnap: frame numbers")?);
                }
            }
            "--blame" => {
                let v: Vec<f32> = need(&mut it, &k)?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if v.len() != 4 {
                    return Err("--blame X,Y,W,H".into());
                }
                a.blame = Some([v[0], v[1], v[2], v[3]]);
            }
            "--out" => a.out = Some(need(&mut it, &k)?.into()),
            "--start" => a.start = Some(need(&mut it, &k)?),
            "--warp" => {
                let v = need(&mut it, &k)?;
                let (f, p) = v.split_once(':').ok_or("--warp F:AREA[:DOOR[:SCENE]]")?;
                a.warps.push((f.parse().map_err(|_| "--warp: frame number")?, p.to_string()));
            }
            "--src" => a.src = need(&mut it, &k)?.into(),
            "--top" => a.top = need(&mut it, &k)?.parse().map_err(|_| "--top: number")?,
            "-h" | "--help" => return Err(USAGE.into()),
            s if !s.starts_with("--") && a.suite.is_none() => a.suite = Some(s.into()),
            s => return Err(format!("unknown argument `{s}`\n{USAGE}")),
        }
    }
    Ok(a)
}

fn main() {
    // As the renderer does with default settings: every effect with a
    // native pass is taken over and drawn natively (SOR_NATIVE_POST still
    // overrides it).
    sor_native::post::set_native_passes(sor_native::post::NATIVE_PASS_IDS);
    sor_native::post::set_drawn(sor_native::post::NATIVE_PASS_IDS);
    let a = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(&a) {
        eprintln!("ps2-census: {e}");
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------- the run

/// What a scene run needs, from the suite or the command line.
struct Plan {
    name: String,
    start: Option<PathBuf>,
    frames: u64,
    presses: Vec<(u64, u16)>,
    sticks: Vec<(u64, u64, u8, u8)>,
    pc_boot: bool,
    native: String,
    /// Debug-tools start place.
    debug: Option<String>,
    /// Door jumps: (frame, place).
    warps: Vec<(u64, String)>,
}

fn plan(a: &Args) -> Result<Plan, String> {
    if let Some(s) = &a.snap {
        return Ok(Plan {
            name: s.file_stem().map_or("snap".into(), |n| n.to_string_lossy().into_owned()),
            start: Some(s.clone()),
            frames: a.frames.unwrap_or(120),
            presses: Vec::new(),
            sticks: Vec::new(),
            pc_boot: true,
            native: a.native.clone().unwrap_or_else(|| "all:native".into()),
            debug: None,
            warps: a.warps.clone(),
        });
    }
    if let Some(p) = &a.start {
        return Ok(Plan {
            name: format!("start-{}", p.replace(':', "-")),
            start: None,
            frames: a.frames.unwrap_or(900),
            presses: Vec::new(),
            sticks: Vec::new(),
            pc_boot: true,
            native: a.native.clone().unwrap_or_else(|| "all:native".into()),
            debug: Some(p.clone()),
            warps: a.warps.clone(),
        });
    }
    let file = a.suite.as_ref().ok_or(USAGE)?;
    let suite = suite::Suite::load(file)?;
    let want = a.scene.as_ref().ok_or("give --scene NAME (or --snap FILE)")?;
    let s = suite
        .scenes
        .iter()
        .find(|s| &s.name == want)
        .ok_or_else(|| format!("no scene `{want}` in {}", file.display()))?;
    let (start, debug) = match &s.start {
        suite::Start::Snapshot(p) => (Some(p.clone()), None),
        suite::Start::Boot => (None, None),
        suite::Start::Debug(p) => (None, Some(p.clone())),
    };
    Ok(Plan {
        name: s.name.clone(),
        start,
        frames: a.frames.unwrap_or(s.frames),
        presses: s.presses.clone(),
        sticks: s.sticks.clone(),
        pc_boot: s.pc_boot,
        native: a.native.clone().unwrap_or_else(|| s.native.clone()),
        debug,
        warps: s.warps.iter().cloned().chain(a.warps.iter().cloned()).collect(),
    })
}

/// AREA[:DOOR[:SCENE]] as the debug tools take it (area in hex).
fn parse_place(v: &str) -> Result<sor_machine::debug::Place, String> {
    let mut it = v.split(':');
    let area = u16::from_str_radix(it.next().unwrap_or(""), 16).map_err(|_| format!("place `{v}`: hex area"))?;
    let door = it.next().map_or(Ok(0), |d| d.parse().map_err(|_| format!("place `{v}`: door")))?;
    let scene = it.next().map(|d| d.parse().map_err(|_| format!("place `{v}`: scene"))).transpose()?;
    Ok(sor_machine::debug::Place { area, door, scene, ..Default::default() })
}

fn run(a: &Args) -> Result<(), String> {
    let p = plan(a)?;
    let out = a.out.clone().unwrap_or_else(|| PathBuf::from("census-out").join(&p.name));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    // Read when the machine is made.
    if p.native == "none" || p.native.is_empty() {
        std::env::remove_var("SOR_NATIVE");
    } else {
        std::env::set_var("SOR_NATIVE", &p.native);
    }
    let disc = open_disc(a)?;
    let elf = a.elf.as_ref().map(|p| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))).transpose()?;
    let mut opts = BootOptions { lenient: true, ..Default::default() };
    if p.pc_boot {
        opts.pc_boot = Some(Default::default());
    }
    let mut boot = Boot::new(disc, elf, opts)?;
    // Kept alive for the run: the debug tools' start hook.
    let warps: Vec<(u64, sor_machine::debug::Place)> =
        p.warps.iter().map(|(f, w)| parse_place(w).map(|w| (*f, w))).collect::<Result<_, _>>()?;
    let _debug = if p.debug.is_some() || !warps.is_empty() {
        let m = boot.machine().ok_or("no machine")?;
        let h = sor_machine::debug::install(m);
        if let Some(place) = &p.debug {
            h.lock().map_err(|_| "debug lock")?.start = Some(parse_place(place)?);
        }
        Some(h)
    } else {
        None
    };
    let mut fe_state = None;
    if let Some(s) = &p.start {
        let (game, fe) = read_snapshot(s)?;
        boot.restore(&game).map_err(|e| format!("{}: {e}", s.display()))?;
        fe_state = fe;
    }
    {
        let m = boot.machine().ok_or("no machine")?;
        // SOR_CENSUS_WRITERS=0: no writer map (to check it changes nothing:
        // hashes.txt must match).
        if std::env::var("SOR_CENSUS_WRITERS").map_or(true, |v| v != "0") {
            m.writers = Some(Box::new(Writers::new()));
        }
        m.plat.hw.set_tracking(true);
    }
    let table = sor_vu1::ProgramTable::from_ram(&boot.machine().ok_or("no machine")?.ram.main);
    // VU1 work counters (program runs, unpacks), reported at the end.
    if std::env::var_os("SOR_VU1_PROF").is_none() {
        std::env::set_var("SOR_VU1_PROF", "1");
    }
    let mut fe = sor_gfx::Frontend::new(table);
    if let Some(s) = &fe_state {
        fe.load_state(s).map_err(|e| format!("graphics state: {e}"))?;
    }
    let names = names::Names::load();
    let mut census = Census::default();
    let mut hashes = String::new();
    let empty = Writers::new();
    let t0 = std::time::Instant::now();
    eprintln!("ps2-census: {} ({} frames, SOR_NATIVE={})", p.name, p.frames, p.native);
    // Which screen effects the game applies (read-only hook).
    let fx_seen = sor_machine::screen_fx::Handle::new();
    sor_machine::screen_fx::install(boot.machine().ok_or("no machine")?, fx_seen.clone());
    let mut mem_shadow = Box::new(sor_gs::LocalMemory::new());
    let mut lazy_last = [0u64; 4];
    for f in 0..p.frames {
        if let Some(m) = boot.machine() {
            let mut buttons = p.presses.iter().filter(|q| q.0 <= f && f < q.0 + 6).fold(0u16, |acc, q| acc | q.1);
            // --skip-movies: the game's own cutscene skip (movies and
            // in-engine events, PC skip as in a game run) until counting.
            if a.skip_movies {
                m.skip_event = f < a.from;
                // Text boxes after a cutscene: tap Cross too (SOR_CENSUS_MASH=1).
                if f < a.from && f >= 30 && f % 20 < 3 && m.movie_quiet >= 4 && std::env::var_os("SOR_CENSUS_MASH").is_some() {
                    buttons |= 0x40;
                }
                // A movie reads Start from the pad repeat word: tap it.
                if f < a.from && m.movie_quiet < 4 && f % 12 < 3 {
                    buttons |= 0x800;
                }
            }
            let mut input = sor_platform::pad::PadInput { buttons, ..Default::default() };
            for &(from, len, lx, ly) in &p.sticks {
                if from <= f && f < from + len {
                    input.sticks[2] = lx;
                    input.sticks[3] = ly;
                }
            }
            m.plat.pads.set_input(0, input);
            for &(_, w) in warps.iter().filter(|w| w.0 == f) {
                let ok = sor_machine::debug::warp(m, w);
                eprintln!("ps2-census: f{f}: warp to {:03x} {}", w.area, if ok { "requested" } else { "refused" });
            }
        }
        if a.resnap.contains(&(f as u64)) {
            let before = sor_native::textab::current().len();
            let snap = boot.snapshot().map_err(|e| format!("snapshot at f{f}: {e}"))?;
            boot.restore(&snap).map_err(|e| format!("restore at f{f}: {e:?}"))?;
            eprintln!("ps2-census: f{f}: snapshot + restore ({} MB), texture table {before} -> {}", snap.len() >> 20, sor_native::textab::current().len());
        }
        let o = boot.frame();
        fe.apply_writes(&o.writes);
        let mut systems: Vec<(sor_native::System, u32)> = Vec::new();
        if let Some((nf, claims)) = o.native.clone() {
            fe.native.retire_before(nf.frame.saturating_sub(8));
            for (owner, ranges) in claims {
                fe.native.claim(owner, ranges);
            }
            systems = nf.entries.iter().map(|e| (e.system, e.hook)).collect();
            // The table this frame's items took (the renderer's view).
            census.frame_table = nf.tex_table.clone();
        }
        let counting = f >= a.from;
        let listing = a.list.contains(&f);
        let m = boot.machine().ok_or("no machine")?;
        let _ = writeln!(hashes, "{f} {:016x}", ram_hash(&m.ram.main));
        let w = m.writers.as_deref().unwrap_or(&empty);
        let mut fc = FrameCtx { census: &mut census, ram: &m.ram.main, writers: w, counting, events: listing.then(Vec::new), systems: &systems };
        for pk in &o.packets {
            submit(&mut fe, pk, &mut fc);
        }
        let field = m.plat.hw.field() as u8;
        // The front end prints and clears its VU1 counters every 60
        // frames: move them into the census first.
        if let Some(pr) = fe.vif1.prof.as_mut() {
            if counting {
                for (k, v) in pr.calls.drain() {
                    let e = fc.census.vu1_calls.entry(k).or_default();
                    e.0 += v.0;
                    e.1 += v.1;
                    e.2 += v.2;
                }
                for i in 0..2 {
                    fc.census.vu1_unpacks[i] += pr.unpack[i].0;
                }
            }
            **pr = Default::default();
        }
        fe.vsync(field);
        let rest = fe.gs.take_commands();
        fc.commands(Src::default(), &rest, 0);
        // As the pipeline hands memory to the renderer each frame.
        let copied = mem_shadow.sync_from(&fe.gs.mem) as u64;
        let ls = fe.gs.lazy_stats;
        if counting {
            fc.census.mem[0] += copied;
            for i in 0..4 {
                fc.census.mem[1 + i] += ls[i] - lazy_last[i];
            }
        }
        lazy_last = ls;
        for k in fx_seen.take_seen() {
            if counting {
                *fc.census.effects.entry(k as u8).or_default() += 1;
            }
        }
        if let Some(ev) = fc.events.take() {
            write_frame(&out, f, &ev, &names, a.blame, Some(m.writers.as_deref().unwrap_or(&empty)))?;
        }
        if counting {
            census.frames += 1;
        }
        let cur = std::mem::take(&mut census.cur);
        census.per_frame.push((f, cur));
        if (f + 1) % 60 == 0 {
            eprintln!("  frame {} ({:.1} s)", f + 1, t0.elapsed().as_secs_f64());
        }
    }
    std::fs::write(out.join("hashes.txt"), &hashes).map_err(|e| e.to_string())?;
    // Differing table palettes against the GS memory as it is now (the
    // truth when nothing sent to that palette since).
    {
        let table = sor_native::textab::current();
        for &k in &census.table_differ {
            let Some(e) = table.get(k) else { continue };
            let Some(pal) = &e.palette else { continue };
            let cbp = (k >> 37 & 0x3fff) as u32;
            let eight = pal.len() == 256;
            let mem: Vec<u32> = (0..pal.len() as u32)
                .map(|i| {
                    let (x, y) = if eight {
                        let j = (i & 0xe7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1);
                        (j % 16, j / 16)
                    } else {
                        (i % 8, i / 8)
                    };
                    fe.gs.mem.read_pixel(0, cbp, 1, x, y)
                })
                .collect();
            let same = mem.iter().zip(pal.iter()).filter(|(a, b)| a == b).count();
            eprintln!("table palette check {k:#x} cbp {cbp:#x}: GS memory now matches table in {same}/{} entries (mem first {:08x}, table first {:08x})", pal.len(), mem[0], pal[0]);
        }
    }
    let w = boot.machine().and_then(|m| m.writers.as_deref()).unwrap_or(&empty);
    let refs = refs::Refs::load(&a.src);
    if std::env::var_os("SOR_GS_REGCOUNT").is_some() {
        for (o, row) in sor_gs::gs::REGCOUNT.iter().enumerate() {
            let mut v: Vec<(usize, u64)> = row.iter().enumerate().map(|(i, c)| (i, c.load(std::sync::atomic::Ordering::Relaxed))).filter(|x| x.1 > 0).collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1));
            eprintln!("regcount {}: {}", if o == 1 { "owned" } else { "kept" }, v.iter().map(|(r, c)| format!("{r:02x}:{:.1}", *c as f64 / p.frames as f64)).collect::<Vec<_>>().join(" "));
        }
    }
    if std::env::var_os("SOR_GS_REGCOUNT").is_some() {
        let mut v: Vec<_> = census.reg_writers.iter().collect();
        v.sort_by_key(|x| (x.0 .0, std::cmp::Reverse(*x.1)));
        for ((r, wr), n) in v {
            eprintln!("regwriter {r:02x} {:.1}/frame {}", *n as f64 / census.frames.max(1) as f64, names.path(&w.path(*wr)));
        }
    }
    let mut report = census.report(&names, w, &refs, &p, a.top);
    report += &vu1_report(&census);
    report += &table_report(&census, &names, w, &refs);
    if std::env::var_os("SOR_CENSUS_UPLOADS").is_some() {
        for (bp, (n, k)) in &census.last_upload {
            eprintln!("upload bp {bp:#x} blocks {n}: {}", key_name(*k, &names, w, &refs));
        }
    }
    std::fs::write(out.join("census.txt"), &report).map_err(|e| e.to_string())?;
    std::fs::write(out.join("census.tsv"), census.tsv(&names, w, &refs)).map_err(|e| e.to_string())?;
    let mut ft = String::from("frame\tgs_draws\tuploads\tupload_kb\towned_feeds\tnative_marks\n");
    for (f, c) in &census.per_frame {
        let _ = writeln!(ft, "{f}\t{}\t{}\t{:.1}\t{}\t{}", c[0], c[1], c[2] as f64 / 1024.0, c[3], c[4]);
    }
    std::fs::write(out.join("frames.tsv"), ft).map_err(|e| e.to_string())?;
    print!("{report}");
    eprintln!("ps2-census: wrote {}", out.display());
    Ok(())
}

/// Texture table against GS memory, per item routine, with the writer of
/// the last upload to each missed/differing texture's TBP and CBP.
fn table_report(c: &Census, names: &names::Names, w: &Writers, refs: &refs::Refs) -> String {
    let mut s = String::from("\nTexture table vs GS memory, by item routine (native mark textures: same / DIFFER / missing / read from GS memory = render targets / same only with the palette buffer):\n");
    let fr = c.frames.max(1) as f64;
    for (who, n) in &c.table_by {
        let _ = writeln!(s, "  {who}: {} / {} / {} / {} / {} ({:.1} / {:.1} / {:.1} / {:.1} / {:.1} per frame)", n[0], n[1], n[2], n[3], n[4], n[0] as f64 / fr, n[1] as f64 / fr, n[2] as f64 / fr, n[3] as f64 / fr, n[4] as f64 / fr);
        for ((w2, tbp, psm), k) in &c.table_gsmem_by {
            if w2 == who {
                let (tbp, tab) = (tbp & 0x3fff, if tbp >> 31 != 0 { "not in the PC store but in the texture table" } else { "from GS memory only" });
                let _ = writeln!(s, "    {tab}: tbp {tbp:#x} psm {psm:#x} ({:.1}/frame), last uploaded by {}", *k as f64 / fr, c.uploader(tbp).map_or("(no upload: drawn into as a render target, or before this run)".to_string(), |k| key_name(k, names, w, refs)));
            }
        }
        for ((w2, key), (miss, diff, tw, cw)) in &c.table_miss_by {
            if w2 != who {
                continue;
            }
            let name = |k: &Option<Key>| k.map_or("(not sent in this run: before the snapshot)".to_string(), |k| key_name(k, names, w, refs));
            let _ = writeln!(
                s,
                "    tex0 {key:#x} (tbp {:#x} psm {:#x} cbp {:#x}): missing {miss}, differ {diff}; TBP last sent by {}; CBP last sent by {}",
                key & 0x3fff,
                key >> 20 & 0x3f,
                key >> 37 & 0x3fff,
                name(tw),
                name(cw)
            );
        }
    }
    s
}

/// Owned register write counts (SOR_GS_REGCOUNT), per register.
fn regsnap() -> [u64; 0x60] {
    let mut o = [0u64; 0x60];
    for (i, v) in o.iter_mut().enumerate() {
        *v = sor_gs::gs::REGCOUNT[1][i].load(std::sync::atomic::Ordering::Relaxed);
    }
    o
}

/// VU1 work over the whole run (program runs by kind, owned or kept, and
/// VIF unpacks), per frame.
fn vu1_report(c: &Census) -> String {
    let mut s = String::from("\n== VU1 emulation (per counted frame) ==\n");
    let fr = c.frames.max(1) as f64;
    let _ = writeln!(s, "owned calls skipped (no VU1 run, GS takes texture only): {:.1}/frame", c.virtual_kicks as f64 / fr);
    let _ = writeln!(s, "declared items' outputs kept from the GS entirely (textures resolved at the mark): {:.1}/frame", c.dropped_free as f64 / fr);
    let _ = writeln!(s, "unpacks run: kept {:.1}/frame, owned {:.1}/frame", c.vu1_unpacks[0] as f64 / fr, c.vu1_unpacks[1] as f64 / fr);
    let mut v: Vec<_> = c.vu1_calls.iter().collect();
    v.sort_by_key(|(_, x)| std::cmp::Reverse(x.0));
    let (mut runs, mut ns) = (0u64, 0u64);
    for ((k, owned, mscal), (n, t, b)) in &v {
        runs += *n;
        ns += *t;
        let _ = writeln!(
            s,
            "  program {k:?} owned={owned} {}: {:.1} runs/frame, {:.3} ms/frame, {:.1} KB GIF out/frame",
            if *mscal { "MSCAL" } else { "MSCNT" },
            *n as f64 / fr,
            *t as f64 / fr / 1e6,
            *b as f64 / fr / 1024.0
        );
    }
    let _ = writeln!(s, "VU1 program runs: {:.1}/frame ({:.3} ms/frame here)", runs as f64 / fr, ns as f64 / fr / 1e6);
    let kept_out: u64 = v.iter().filter(|((_, owned, _), _)| !*owned).map(|(_, (_, _, b))| *b).sum();
    let _ = writeln!(
        s,
        "VU1 off (the game's default with native items; this census runs it to measure): would lose {:.2} KB/frame of kept program output and {:.1} owned calls/frame of items that are not free (both must be 0)",
        kept_out as f64 / fr / 1024.0,
        c.owned_not_free_calls as f64 / fr
    );
    let _ = writeln!(
        s,
        "GS memory: {:.1} KB/frame copied for the renderer (pages whose bytes changed); uploads kept off GS memory {:.1}/frame ({:.1} KB/frame), written later by {} flushes ({} uploads)",
        c.mem[0] as f64 * 8.0 / fr,
        c.mem[1] as f64 / fr,
        c.mem[2] as f64 / fr / 1024.0,
        c.mem[3],
        c.mem[4]
    );
    let native = sor_native::post::NATIVE_PASS_IDS;
    let _ = writeln!(
        s,
        "Screen effects applied (SCREFC id name: frames, native pass): {}",
        if c.effects.is_empty() {
            "none".to_string()
        } else {
            c.effects
                .iter()
                .map(|(id, n)| {
                    let name = sor_machine::screen_fx::Kind::from_id(*id).map_or("?", |k| k.name());
                    format!("{id} {name}: {n}, {}", if *id == 1 { "draws nothing" } else if native >> id & 1 != 0 { "native" } else { "NO native pass" })
                })
                .collect::<Vec<_>>()
                .join("; ")
        }
    );
    let st = sor_native::textab::stats();
    let hex = |v: &BTreeSet<u64>| v.iter().take(12).map(|k| format!("{k:#x}")).collect::<Vec<_>>().join(" ");
    let _ = writeln!(
        s,
        "Texture table (loaded once): native mark textures same as GS path {}, DIFFER {}, missing {} ({} distinct: {}), not checkable {}; files filed {} ({} pictures), skipped {}; effect animation frames {} (no texture {}), palettes re-sent {}; table now {} textures{}",
        c.table[0],
        c.table[1],
        c.table[2],
        c.table_missing.len(),
        hex(&c.table_missing),
        c.table[3],
        st.files,
        st.pictures,
        st.skipped,
        st.anim,
        st.anim_missing,
        st.repaints,
        sor_native::textab::current().len(),
        if c.table_differ.is_empty() { String::new() } else { format!("; DIFFER tex0s: {}", c.table_differ_n.iter().map(|(k, n)| format!("{k:#x} x{n}")).collect::<Vec<_>>().join(" ")) }
    );
    let _ = writeln!(s, "Front-end time here (writer map on, so slower than the game): VIF1/VU1 {:.3} ms/frame, GS {:.3} ms/frame", c.ns[0] as f64 / fr / 1e6, c.ns[1] as f64 / fr / 1e6);
    s
}

// ---------------------------------------------------------- attribution

/// Where a piece of fed data came from: the writer of its data line and of
/// the DMA tag that sent it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Src {
    data: u32,
    tag: u32,
    /// Writer of the nearest earlier DMA tag of the same transfer that has
    /// one (the chain that led here), when `data` and `tag` are unknown.
    via: u32,
    /// Guest address of the data (0 if unknown).
    addr: u32,
}

/// What a census line is filed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Key {
    /// The routine that wrote the data (or, failing that, its DMA tag).
    Writer(u32),
    /// Data and tag written before the census began (loaded, or built
    /// before the snapshot); reached through a chain this routine wrote.
    Via(u32),
    /// Nothing known but the data's address (16-byte line).
    Addr(u32),
}

impl Src {
    fn key(&self) -> Key {
        if self.data != UNKNOWN {
            Key::Writer(self.data)
        } else if self.tag != UNKNOWN {
            Key::Writer(self.tag)
        } else if self.via != UNKNOWN {
            Key::Via(self.via)
        } else {
            Key::Addr(self.addr & !15)
        }
    }
    fn known(&self) -> bool {
        self.data != UNKNOWN || self.tag != UNKNOWN
    }
}

#[derive(Debug, Default, Clone)]
struct Site {
    draws: u64,
    verts: u64,
    fill: f64,
    uploads: u64,
    upload_bytes: u64,
    reads: u64,
    owned_feeds: u64,
    owned_bytes: u64,
    /// VU1 work its VIF1 data still starts: [kept calls, kept unpacks,
    /// owned calls, owned unpacks] (owned = of an item that is not free).
    vu1: [u64; 4],
    /// Captured bytes still in the transfers: VIF1 [not owned, owned],
    /// then GIF (path 3) [not owned, owned].
    cap: [u64; 4],
    owned_prims: u64,
    skims: u64,
    paths: u8,
    /// (FRAME fbp, psm) -> draws.
    targets: BTreeMap<(u32, u8), u64>,
    /// (TEX0 tbp0, psm) -> draws.
    textures: BTreeMap<(u32, u8), u64>,
    /// Upload destination (bp, psm) -> count.
    dests: BTreeMap<(u32, u8), u64>,
    /// Draw kinds seen.
    kinds: BTreeSet<&'static str>,
    tags: BTreeMap<u32, u64>,
    /// Data addresses (16-byte lines) -> uses, for lines nobody wrote.
    addrs: BTreeMap<u32, u64>,
}

#[derive(Default)]
struct Census {
    frames: u64,
    /// Counted frames each screen effect (SCREFC id) was applied on.
    effects: BTreeMap<u8, u64>,
    /// GS memory, counted frames: 4 MB copies the renderer would get
    /// (bytes changed), uploads kept off memory and their bytes, flushes,
    /// uploads written by flushes.
    mem: [u64; 5],
    /// Per frame: draws, uploads, upload bytes, owned feeds, marks.
    per_frame: Vec<(u64, [u64; 5])>,
    cur: [u64; 5],
    sites: HashMap<Key, Site>,
    marks: BTreeMap<String, u64>,
    total_draws: u64,
    unknown_draws: u64,
    /// Owned program calls skipped (no VU1 run), the GS only taking the
    /// texture (`Gs::virtual_kick`).
    virtual_kicks: u64,
    /// VU1 program runs: (kind, owned, MSCAL) -> (runs, ns, GIF bytes out).
    vu1_calls: HashMap<(Option<sor_vu1::programs::Kind>, bool, bool), (u64, u64, u64)>,
    /// VIF unpacks run: [kept, owned].
    vu1_unpacks: [u64; 2],
    /// Time: [VIF1/VU1, GS feeds].
    ns: [u64; 2],
    /// SOR_GS_REGCOUNT: owned register writes by (register, writer).
    reg_writers: HashMap<(u8, u32), u64>,
    /// Outputs of declared items' packets kept from the GS entirely.
    dropped_free: u64,
    /// Owned program calls of items that are not free (they need VU1).
    owned_not_free_calls: u64,
    /// Texture table (`sor_native::textab`) against the GS path, over the
    /// textures native marks used: [same, differ, missing from the table,
    /// not checkable (decoded from GS memory)].
    table: [u64; 4],
    /// Distinct TEX0s missing from the table / differing.
    table_missing: BTreeSet<u64>,
    table_differ: BTreeSet<u64>,
    /// The texture table of the frame being checked.
    frame_table: Option<std::sync::Arc<sor_native::textab::Table>>,
    table_differ_n: std::collections::BTreeMap<u64, u64>,
    /// Last upload into GS memory by start block: (blocks, writer).
    last_upload: BTreeMap<u32, (u32, Key)>,
    /// Texture table check per item routine ("system hook"): [same, differ, missing].
    table_by: BTreeMap<String, [u64; 5]>,
    /// The palette buffer as the marks' TEX0s load it (`textab::Clut`).
    clut: sor_native::textab::Clut,
    /// Textures read from GS memory (not uploads: render targets) per routine, by (tbp, psm).
    table_gsmem_by: BTreeMap<(String, u32, u8), u64>,
    /// Missed or differing TEX0 keys per item routine: (missed, differed,
    /// writer of the last upload to TBP, to CBP).
    table_miss_by: BTreeMap<(String, u64), (u64, u64, Option<Key>, Option<Key>)>,
}

impl Census {
    /// Checks every texture a native mark used against the texture table
    /// as it is now (the census runs the front end in step with the game).
    /// The writer of the last upload covering GS block `bp`.
    fn uploader(&self, bp: u32) -> Option<Key> {
        let (&start, &(blocks, k)) = self.last_upload.range(..=bp).next_back()?;
        (bp < start + blocks.max(1)).then_some(k)
    }

    fn note_check(&mut self, who: &str, tex0: u64, slot: usize) {
        self.table_by.entry(who.to_string()).or_default()[slot] += 1;
        if slot == 0 {
            return;
        }
        let key = tex0 & sor_native::textab::KEY;
        let tw = self.uploader((tex0 & 0x3fff) as u32);
        let cw = (matches!(tex0 >> 20 & 0x3f, 0x13 | 0x14 | 0x1b | 0x24 | 0x2c)).then(|| self.uploader((tex0 >> 37 & 0x3fff) as u32)).flatten();
        let e = self.table_miss_by.entry((who.to_string(), key)).or_insert((0, 0, None, None));
        if slot == 2 {
            e.0 += 1;
        } else {
            e.1 += 1;
        }
        e.2 = tw.or(e.2);
        e.3 = cw.or(e.3);
    }

    fn check_table(&mut self, ctx: &sor_gs::draw::NativeCtx, who: &str) {
        static NO_MEM: std::sync::OnceLock<Box<sor_gs::LocalMemory>> = std::sync::OnceLock::new();
        let table = self.frame_table.clone().unwrap_or_else(sor_native::textab::current);
        for nt in &ctx.textures {
            if !nt.texture.stored() {
                self.table[3] += 1;
                self.table_by.entry(who.to_string()).or_default()[3] += 1;
                // In the table: the renderer takes it from there, no GS memory needed.
                let in_table = table.lookup(nt.tex0.0, ctx.texa.0).is_some() as u32;
                *self.table_gsmem_by.entry((who.to_string(), nt.tex0.tbp0() | in_table << 31, nt.tex0.psm())).or_default() += 1;
                continue;
            }
            let g = nt.texture.get(NO_MEM.get_or_init(|| Box::new(sor_gs::LocalMemory::new())));
            self.clut.set_tex0(&table, nt.tex0.0);
            let plain = table.lookup(nt.tex0.0, ctx.texa.0);
            if plain.as_ref().is_some_and(|t| t.id != g.id) || plain.is_none() {
                // Palette reuse (CLD 0): the buffer as the TEX0s so far left it.
                if table.lookup_with(nt.tex0.0, ctx.texa.0, &self.clut).is_some_and(|t| t.id == g.id) {
                    self.table[0] += 1;
                    self.table_by.entry(who.to_string()).or_default()[4] += 1;
                    continue;
                }
            }
            match plain {
                None => {
                    self.note_check(who, nt.tex0.0, 2);
                    self.table[2] += 1;
                    self.table_missing.insert(nt.tex0.0 & sor_native::textab::KEY);
                }
                Some(t) if t.id == g.id => {
                    self.note_check(who, nt.tex0.0, 0);
                    self.table[0] += 1
                }
                Some(t) => {
                    self.note_check(who, nt.tex0.0, 1);
                    self.table[1] += 1;
                    *self.table_differ_n.entry(nt.tex0.0 & sor_native::textab::KEY).or_default() += 1;
                    if self.table_differ.insert(nt.tex0.0 & sor_native::textab::KEY) {
                        let e = table.get(nt.tex0.0).expect("looked up");
                        let n = t.texels.iter().zip(&g.texels).filter(|(a, b)| a != b).count();
                        let first = t.texels.iter().zip(&g.texels).position(|(a, b)| a != b);
                        let pal = match (&e.palette, &nt.palette) {
                            (Some(a), Some(b)) => {
                                let d: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
                                format!("palette entries differ: {} (first {:?}: table {:08x?} gs {:08x?})", d.len(), d.first(), d.first().map(|&i| a[i]), d.first().map(|&i| b[i]))
                            }
                            _ => "no palette".into(),
                        };
                        eprintln!(
                            "table DIFFER tex0 {:#x} info {:#x} clut_no {} frame {}: {n} texels differ, first {:?} table {:08x?} gs {:08x?}; {pal}",
                            nt.tex0.0, e.tex_info, e.clut_no, e.frame, first, first.map(|i| t.texels[i]), first.map(|i| g.texels[i])
                        );
                    }
                }
            }
        }
    }
}

/// One GS event of a listed frame.
enum Event {
    Draw { src: Src, path: u8, kind: &'static str, verts: usize, frame: (u32, u32, u8), tex: Option<(u32, u8)>, bbox: [f32; 4], tme: bool, abe: bool },
    Upload { src: Src, bp: u32, psm: u8, rect: [u32; 4] },
    Read { src: Src, bp: u32, rect: [u32; 4] },
    Mark { system: String, hook: u32, anchor: u32 },
    Owned { src: Src, path: u8, bytes: usize, prims: u64, skim: bool },
}

struct FrameCtx<'a> {
    census: &'a mut Census,
    ram: &'a [u8],
    writers: &'a Writers,
    counting: bool,
    events: Option<Vec<Event>>,
    systems: &'a [(sor_native::System, u32)],
}

impl FrameCtx<'_> {
    fn site(&mut self, src: Src) -> Option<&mut Site> {
        if !self.counting {
            return None;
        }
        let s = self.census.sites.entry(src.key()).or_default();
        if !src.known() && src.addr != 0 {
            *s.addrs.entry(src.addr & !15).or_default() += 1;
        }
        Some(s)
    }

    /// Records what the GS model produced for data from `src`.
    fn commands(&mut self, src: Src, cmds: &[Command], path: u8) {
        for c in cmds {
            match c {
                Command::Draw(d) => {
                    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for v in &d.vertices {
                        x0 = x0.min(v.x);
                        y0 = y0.min(v.y);
                        x1 = x1.max(v.x);
                        y1 = y1.max(v.y);
                    }
                    let bbox = if d.vertices.is_empty() { [0.0; 4] } else { [x0, y0, x1, y1] };
                    let area = f64::from(((x1 - x0).clamp(0.0, 4096.0)) * ((y1 - y0).clamp(0.0, 4096.0)));
                    let kind = match d.kind {
                        sor_gs::draw::DrawKind::Triangles => "tri",
                        sor_gs::draw::DrawKind::Sprites => "sprite",
                        sor_gs::draw::DrawKind::Lines => "line",
                        sor_gs::draw::DrawKind::Points => "point",
                    };
                    let st = &d.state;
                    let tex = st.tme.then(|| (st.tex0.tbp0(), st.tex0.psm()));
                    let target = (st.frame.fbp(), st.frame.psm());
                    self.census.cur[0] += 1;
                    if self.counting {
                        self.census.total_draws += 1;
                        if !src.known() {
                            self.census.unknown_draws += 1;
                        }
                    }
                    if let Some(s) = self.site(src) {
                        s.draws += 1;
                        s.verts += d.vertices.len() as u64;
                        s.fill += area;
                        s.paths |= 1 << d.path.min(7);
                        *s.targets.entry(target).or_default() += 1;
                        if let Some(t) = tex {
                            *s.textures.entry(t).or_default() += 1;
                        }
                        s.kinds.insert(kind);
                        *s.tags.entry(src.tag).or_default() += 1;
                    }
                    if let Some(ev) = self.events.as_mut() {
                        ev.push(Event::Draw {
                            src,
                            path: d.path,
                            kind,
                            verts: d.vertices.len(),
                            frame: (st.frame.fbp(), st.frame.fbw(), st.frame.psm()),
                            tex,
                            bbox,
                            tme: st.tme,
                            abe: st.abe,
                        });
                    }
                }
                Command::MemWrite { rect, .. } => {
                    let bytes = u64::from(rect.w) * u64::from(rect.h) * bpp(rect.psm) / 8;
                    self.census.cur[1] += 1;
                    self.census.cur[2] += bytes;
                    self.census.last_upload.insert(rect.bp, ((bytes / 256) as u32, src.key()));
                    if let Some(s) = self.site(src) {
                        s.uploads += 1;
                        s.upload_bytes += bytes;
                        *s.dests.entry((rect.bp, rect.psm)).or_default() += 1;
                        s.paths |= 1 << path.min(7);
                    }
                    if let Some(ev) = self.events.as_mut() {
                        ev.push(Event::Upload { src, bp: rect.bp, psm: rect.psm, rect: [rect.x, rect.y, rect.w, rect.h] });
                    }
                }
                Command::MemRead(rect) => {
                    if let Some(s) = self.site(src) {
                        s.reads += 1;
                    }
                    if let Some(ev) = self.events.as_mut() {
                        ev.push(Event::Read { src, bp: rect.bp, rect: [rect.x, rect.y, rect.w, rect.h] });
                    }
                }
                Command::Native { anchor, ctx, .. } => {
                    let (system, hook) = self
                        .systems
                        .get(*anchor as usize)
                        .map_or(("(item of an earlier frame)".to_string(), 0), |(s, h)| (s.name().to_string(), *h));
                    if self.counting {
                        self.census.check_table(ctx, &format!("{system} hook {hook:#x}"));
                    }
                    self.census.cur[4] += 1;
                    if self.counting {
                        *self.census.marks.entry(system.clone()).or_default() += 1;
                    }
                    if let Some(ev) = self.events.as_mut() {
                        ev.push(Event::Mark { system, hook, anchor: *anchor });
                    }
                }
                Command::VSync { .. } => {}
            }
        }
    }

    fn owned(&mut self, src: Src, path: u8, bytes: usize, prims: u64, skim: bool) {
        self.census.cur[3] += 1;
        if let Some(s) = self.site(src) {
            s.owned_feeds += 1;
            s.owned_bytes += bytes as u64;
            s.owned_prims += prims;
            s.skims += skim as u64;
            s.paths |= 1 << path.min(7);
        }
        if let Some(ev) = self.events.as_mut() {
            ev.push(Event::Owned { src, path, bytes, prims, skim });
        }
    }

    /// The source of byte `at` of packet `p`.
    fn src_of(&self, p: &DmaPacket, at: usize) -> Src {
        let i = p.chunks.partition_point(|c| c.start <= at);
        let Some(c) = i.checked_sub(1).and_then(|i| p.chunks.get(i)) else {
            return Src::default();
        };
        let off = (at.saturating_sub(c.start)) as u32;
        let tag = self.writers.at(c.tag_addr);
        let addr = data_addr(self.ram, c.tag_addr, (c.end - c.start) as u32).map_or(0, |d| d.wrapping_add(off));
        let data = if addr != 0 { self.writers.at(addr) } else { UNKNOWN };
        let mut via = UNKNOWN;
        if data == UNKNOWN && tag == UNKNOWN {
            for c in p.chunks[..i - 1].iter().rev() {
                let t = self.writers.at(c.tag_addr);
                if t != UNKNOWN {
                    via = t;
                    break;
                }
            }
        }
        Src { data, tag, via, addr }
    }
}

fn bpp(psm: u8) -> u64 {
    match psm {
        0x00 | 0x30 => 32,
        0x01 | 0x31 => 24,
        0x02 | 0x0a | 0x32 | 0x3a => 16,
        0x13 => 8,
        0x14 => 4,
        0x1b | 0x24 | 0x2c => 8, // 8H, 4HL, 4HH occupy a 32-bit texel
        _ => 32,
    }
}

/// Where the data of a DMA chunk starts: decoded from the tag at
/// `tag_addr` (REF/REFE/REFS: the tag's address; CNT/NEXT/CALL/RET/END:
/// after the tag). A chunk whose length does not match the tag's QWC is a
/// normal-mode transfer whose "tag address" is MADR, the data itself.
fn data_addr(ram: &[u8], tag_addr: u32, len: u32) -> Option<u32> {
    let a = (tag_addr & 0x01ff_ffff) as usize;
    if tag_addr & 0x8000_0000 != 0 && tag_addr < 0x8000_4000 {
        // Scratchpad: no RAM copy to decode; the tag's own line is the
        // best we know.
        return Some(tag_addr);
    }
    let lo = u64::from_le_bytes(ram.get(a..a + 8)?.try_into().ok()?);
    let qwc = (lo & 0xffff) as u32;
    let id = (lo >> 28) & 7;
    let addr = ((lo >> 32) as u32) & 0x8fff_fff0;
    // Chunks of a VIF transfer with TTE carry 8 bytes of the tag's upper half.
    let fits = qwc * 16 == len || qwc * 16 + 8 == len || qwc * 16 == len + 8;
    if !fits {
        return Some(tag_addr);
    }
    Some(match id {
        0 | 3 | 4 => addr,
        _ => tag_addr.wrapping_add(16),
    })
}

/// The mark of an item the capture left out whole, the first time.
fn mark_skipped(fe: &mut sor_gfx::Frontend, fc: &mut FrameCtx, src: Src, o: sor_native::ownership::Owner) {
    if fe.native.place(o) {
        fe.gs.mark_native(o.frame, o.anchor.0);
        if let Some(t) = sor_native::declared::at_mark_textures(o.frame, o.anchor.0) {
            fe.gs.resolve_declared(&t.tex0s, t.own_sampler, t.env_tex, &t.regs, t.regs_before);
        }
        let c = fe.gs.take_commands();
        fc.commands(src, &c, 0);
    }
}

/// [`sor_gfx::Frontend::submit`], split by DMA chunk, with each piece's
/// GS output put down to its source.
fn submit(fe: &mut sor_gfx::Frontend, p: &DmaPacket, fc: &mut FrameCtx) {
    match p.channel {
        Channel::Vif1 => {
            fe.stats.vif1_packets += 1;
            // Who still starts VU1 work (counted, not done here).
            if fc.counting {
                let (cl, wl) = fe.vif1.cycle();
                for (at, call) in sor_vu1::vif::vu1_work(&p.data, cl, wl) {
                    let owned = fe.native.vif_owned(p, at);
                    if owned && fe.native.vif_free(p, at) {
                        continue;
                    }
                    let src = fc.src_of(p, at);
                    if owned && call {
                        fc.census.owned_not_free_calls += 1;
                    }
                    if let Some(s) = fc.site(src) {
                        s.vu1[(owned as usize) * 2 + !call as usize] += 1;
                    }
                }
            }
            if fc.counting {
                for c in p.chunks.iter().filter(|c| c.end > c.start) {
                    let owned = fe.native.vif_owned(p, c.start);
                    let src = fc.src_of(p, c.start);
                    if let Some(s) = fc.site(src) {
                        s.cap[owned as usize] += (c.end - c.start) as u64;
                    }
                }
            }
            let native = &fe.native;
            // Exactly as the game's front end (`Frontend::submit_routed`):
            // items that name their textures skip VU1 (`feed_owned_free`).
            let t_vif = std::time::Instant::now();
            let outs = fe.vif1.feed_owned_free(&p.data, &mut |at| native.vif_owned(p, at), &mut |at| native.vif_free(p, at));
            fc.census.ns[0] += t_vif.elapsed().as_nanos() as u64 * fc.counting as u64;
            let mut own: Option<((u64, u32), bool)> = None;
            // Items the capture left out whole (`skip_owned`): marks only.
            let mut skipped = fe.native.skipped(p).into_iter().peekable();
            for (at, out) in outs {
                let src = fc.src_of(p, at);
                while let Some((_, o)) = skipped.next_if(|s| s.0 <= at) {
                    mark_skipped(fe, fc, src, o);
                }
                let owned = fe.native.vif_owner(p, at);
                if let Some((o, true)) = owned {
                    fe.gs.mark_native(o.frame, o.anchor.0);
                    if let Some(t) = sor_native::declared::at_mark_textures(o.frame, o.anchor.0) {
                        fe.gs.resolve_declared(&t.tex0s, t.own_sampler, t.env_tex, &t.regs, t.regs_before);
                    }
                    let c = fe.gs.take_commands();
                    fc.commands(src, &c, 0);
                }
                if let Some((o, _)) = owned {
                    let key = (o.frame, o.anchor.0);
                    let skip = match own {
                        Some((k, v)) if k == key => v,
                        _ => {
                            let v = sor_native::declared::at_mark_textures(key.0, key.1).is_some();
                            own = Some((key, v));
                            v
                        }
                    };
                    if skip && fe.native.vif_free(p, at) {
                        fc.census.dropped_free += fc.counting as u64;
                        // Its image transfers still reach GS memory.
                        let (path, g) = match &out {
                            Output::Path1(g) | Output::Skim(g) => (1usize, g),
                            Output::Path2(g) => (2, g),
                            Output::Unsupported { .. } => continue,
                        };
                        if g.is_empty() {
                            continue;
                        }
                        let (u, whole) = match sor_gs::gif::transfers_only(g) {
                            Some(u) => (u, false),
                            None => (g.clone(), true),
                        };
                        if u.is_empty() {
                            continue;
                        }
                        let sup0 = fe.gs.suppressed;
                        fe.gs.draws_enabled = false;
                        fe.gs.feed_path(path, &u);
                        fe.gs.draws_enabled = true;
                        let c = fe.gs.take_commands();
                        if whole {
                            fc.owned(src, path as u8, u.len(), fe.gs.suppressed - sup0, false);
                        }
                        fc.commands(src, &c, path as u8);
                        continue;
                    }
                }
                fe.gs.draws_enabled = owned.is_none();
                let sup0 = fe.gs.suppressed;
                let (path, len, skim) = match &out {
                    Output::Path1(g) => (1u8, g.len(), false),
                    Output::Skim(g) => (1, g.len(), true),
                    Output::Path2(g) => (2, g.len(), false),
                    Output::Unsupported { .. } => (0, 0, false),
                };
                let t_gs = std::time::Instant::now();
                let rc0 = regsnap();
                let out_len = match &out { Output::Path1(g) | Output::Skim(g) | Output::Path2(g) => g.len(), _ => 0 };
                match out {
                    Output::Path1(g) => fe.gs.feed_path(1, &g),
                    Output::Skim(g) => {
                        fe.gs.skim = true;
                        fe.gs.feed_path(1, &g);
                        fe.gs.skim = false;
                    }
                    // A skipped owned call: the GS only takes the texture.
                    Output::Path2(g) if g.is_empty() && owned.is_some() => {
                        fe.gs.virtual_kick();
                        fc.census.virtual_kicks += fc.counting as u64;
                    }
                    Output::Path2(g) => fe.gs.feed_path(2, &g),
                    Output::Unsupported { hash, .. } => {
                        *fe.stats.unsupported_vu1.entry(hash).or_default() += 1;
                    }
                }
                fe.gs.draws_enabled = true;
                fc.census.ns[1] += t_gs.elapsed().as_nanos() as u64 * fc.counting as u64;
                if owned.is_some() && fc.counting {
                    let rc1 = regsnap();
                    for (r, (a, b)) in rc0.iter().zip(rc1.iter()).enumerate() {
                        if b > a {
                            *fc.census.reg_writers.entry((r as u8, src.data.max(src.via))).or_default() += b - a;
                        }
                    }
                    let _ = out_len;
                }
                let c = fe.gs.take_commands();
                if owned.is_some() && path != 0 {
                    fc.owned(src, path, len, fe.gs.suppressed - sup0, skim);
                }
                fc.commands(src, &c, path);
            }
            for (at, o) in skipped {
                let src = fc.src_of(p, at.saturating_sub(1));
                mark_skipped(fe, fc, src, o);
            }
        }
        Channel::Gif => {
            fe.stats.gif_packets += 1;
            if fc.counting {
                for c in p.chunks.iter().filter(|c| c.end > c.start) {
                    let owned = fe.native.vif_owned(p, c.start);
                    let src = fc.src_of(p, c.start);
                    if let Some(s) = fc.site(src) {
                        s.cap[2 + owned as usize] += (c.end - c.start) as u64;
                    }
                }
            }
            for route in fe.native.route_gif(p) {
                match route {
                    sor_gfx::native::Route::Mark(o) => {
                        fe.gs.mark_native(o.frame, o.anchor.0);
                        if let Some(t) = sor_native::declared::at_mark_textures(o.frame, o.anchor.0) {
                            fe.gs.resolve_declared(&t.tex0s, t.own_sampler, t.env_tex, &t.regs, t.regs_before);
                        }
                        let c = fe.gs.take_commands();
                        let src = fc.src_of(p, 0);
                        fc.commands(src, &c, 3);
                    }
                    sor_gfx::native::Route::Feed { range, draws } => {
                        // Split at chunk boundaries so each piece has one source.
                        let mut cuts: Vec<usize> = p.chunks.iter().map(|c| c.start).filter(|&s| s > range.start && s < range.end).collect();
                        cuts.push(range.end);
                        let mut from = range.start;
                        for to in cuts {
                            let src = fc.src_of(p, from);
                            let sup0 = fe.gs.suppressed;
                            fe.gs.draws_enabled = draws;
                            let t_gs = std::time::Instant::now();
                            fe.gs.feed_path(3, &p.data[from..to]);
                            fc.census.ns[1] += t_gs.elapsed().as_nanos() as u64 * fc.counting as u64;
                            fe.gs.draws_enabled = true;
                            let c = fe.gs.take_commands();
                            if !draws {
                                fc.owned(src, 3, to - from, fe.gs.suppressed - sup0, false);
                            }
                            fc.commands(src, &c, 3);
                            from = to;
                        }
                    }
                }
            }
        }
        other => fe.submit_one(other, &p.data),
    }
}

// ---------------------------------------------------------------- output

fn psm_name(psm: u8) -> &'static str {
    match psm {
        0x00 => "CT32",
        0x01 => "CT24",
        0x02 => "CT16",
        0x0a => "CT16S",
        0x13 => "T8",
        0x14 => "T4",
        0x1b => "T8H",
        0x24 => "T4HL",
        0x2c => "T4HH",
        0x30 => "Z32",
        0x31 => "Z24",
        0x32 => "Z16",
        0x3a => "Z16S",
        _ => "?",
    }
}

fn top<K: Copy + Ord>(m: &BTreeMap<K, u64>, n: usize) -> Vec<(K, u64)> {
    let mut v: Vec<(K, u64)> = m.iter().map(|(k, c)| (*k, *c)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(n);
    v
}

fn paths(bits: u8) -> String {
    (1..=3).filter(|p| bits & (1 << p) != 0).map(|p| format!("PATH{p}")).collect::<Vec<_>>().join("+")
}

impl Census {
    fn report(&self, names: &names::Names, w: &Writers, refs: &refs::Refs, p: &Plan, n: usize) -> String {
        let fr = self.frames.max(1) as f64;
        let mut s = String::new();
        let _ = writeln!(s, "ps2-census: scene {} | SOR_NATIVE={} | {} frames counted", p.name, p.native, self.frames);
        let sum = |f: &dyn Fn(&Site) -> f64| self.sites.values().map(f).sum::<f64>() / fr;
        let _ = writeln!(
            s,
            "Per frame: {:.1} GS draws ({:.0} vertices, {:.0} px box fill), {:.1} uploads ({:.1} KB), {:.1} read-backs, {:.1} owned feeds still emulated ({:.1} KB, {:.0} prims suppressed, {:.1} skims)",
            sum(&|x| x.draws as f64),
            sum(&|x| x.verts as f64),
            sum(&|x| x.fill),
            sum(&|x| x.uploads as f64),
            sum(&|x| x.upload_bytes as f64) / 1024.0,
            sum(&|x| x.reads as f64),
            sum(&|x| x.owned_feeds as f64),
            sum(&|x| x.owned_bytes as f64) / 1024.0,
            sum(&|x| x.owned_prims as f64),
            sum(&|x| x.skims as f64),
        );
        let _ = writeln!(s, "Native marks per frame: {}", if self.marks.is_empty() { "none".to_string() } else {
            self.marks.iter().map(|(k, v)| format!("{k} {:.1}", *v as f64 / fr)).collect::<Vec<_>>().join(", ")
        });
        if self.total_draws > 0 {
            let _ = writeln!(s, "Draws with no known writer: {:.1}%", 100.0 * self.unknown_draws as f64 / self.total_draws as f64);
        }
        let site_line = |s: &mut String, id: Key, x: &Site| {
            let _ = writeln!(s, "  {}", key_name(id, names, w, refs));
            if let Key::Via(_) = id {
                for (a, _) in top(&x.addrs, 2) {
                    let r = refs.near(a);
                    let _ = writeln!(s, "      data at {a:#x}{}", if r.is_empty() { String::new() } else { format!("; code using addresses just below it: {}", r.join(", ")) });
                }
            }
            let tag = top(&x.tags, 1);
            if let (Some(&(t, _)), Key::Writer(id)) = (tag.first(), id) {
                if t != id && t != UNKNOWN {
                    let _ = writeln!(s, "      linked by: {}", names.path(&w.path(t)));
                }
            }
        };

        let mut v: Vec<(&Key, &Site)> = self.sites.iter().filter(|(_, x)| x.draws > 0).collect();
        v.sort_by(|a, b| b.1.draws.cmp(&a.1.draws).then(a.0.cmp(b.0)));
        let _ = writeln!(s, "\n== GS draws still made by the GS model (not replaced by a native item), by writer ==");
        if v.is_empty() {
            let _ = writeln!(s, "  none");
        }
        for (id, x) in v.iter().take(n) {
            let _ = writeln!(
                s,
                "{:8.1} draws/frame {:8.0} verts {:9.0} px  [{}; {}]",
                x.draws as f64 / fr,
                x.verts as f64 / fr,
                x.fill / fr,
                paths(x.paths),
                x.kinds.iter().copied().collect::<Vec<_>>().join(",")
            );
            site_line(&mut s, **id, x);
            let t: Vec<String> = top(&x.targets, 3).iter().map(|((fbp, psm), c)| format!("fbp {fbp:#x} {} x{c}", psm_name(*psm))).collect();
            let _ = writeln!(s, "      FRAME: {}", t.join(", "));
            if !x.textures.is_empty() {
                let t: Vec<String> = top(&x.textures, 3).iter().map(|((tbp, psm), c)| format!("tbp {tbp:#x} {} x{c}", psm_name(*psm))).collect();
                let _ = writeln!(s, "      TEX0: {}{}", t.join(", "), if x.textures.len() > 3 { format!(" (+{} more)", x.textures.len() - 3) } else { String::new() });
            }
        }

        let mut v: Vec<(&Key, &Site)> = self.sites.iter().filter(|(_, x)| x.uploads > 0).collect();
        v.sort_by(|a, b| b.1.upload_bytes.cmp(&a.1.upload_bytes).then(a.0.cmp(b.0)));
        let _ = writeln!(s, "\n== Image transfers into GS local memory (textures, CLUTs, copies), by writer ==");
        if v.is_empty() {
            let _ = writeln!(s, "  none");
        }
        for (id, x) in v.iter().take(n) {
            let _ = writeln!(s, "{:8.1} uploads/frame {:9.1} KB  [{}]", x.uploads as f64 / fr, x.upload_bytes as f64 / 1024.0 / fr, paths(x.paths));
            site_line(&mut s, **id, x);
            let t: Vec<String> = top(&x.dests, 4).iter().map(|((bp, psm), c)| format!("bp {bp:#x} {} x{c}", psm_name(*psm))).collect();
            let _ = writeln!(s, "      to: {}{}", t.join(", "), if x.dests.len() > 4 { format!(" (+{} more)", x.dests.len() - 4) } else { String::new() });
        }

        let mut v: Vec<(&Key, &Site)> = self.sites.iter().filter(|(_, x)| x.reads > 0).collect();
        v.sort_by(|a, b| b.1.reads.cmp(&a.1.reads).then(a.0.cmp(b.0)));
        if !v.is_empty() {
            let _ = writeln!(s, "\n== Local memory read-backs (TRXDIR=1), by writer ==");
            for (id, x) in v.iter().take(n) {
                let _ = writeln!(s, "{:8.1} reads/frame", x.reads as f64 / fr);
                site_line(&mut s, **id, x);
            }
        }

        let mut v: Vec<(&Key, &Site)> = self.sites.iter().filter(|(_, x)| x.owned_feeds > 0).collect();
        v.sort_by(|a, b| b.1.owned_bytes.cmp(&a.1.owned_bytes).then(a.0.cmp(b.0)));
        let _ = writeln!(s, "\n== Owned by native items but still run through VU1/GS (state only), by writer ==");
        if v.is_empty() {
            let _ = writeln!(s, "  none");
        }
        for (id, x) in v.iter().take(n) {
            let _ = writeln!(
                s,
                "{:8.1} feeds/frame {:9.1} KB {:8.0} prims suppressed {:6.1} skims  [{}]",
                x.owned_feeds as f64 / fr,
                x.owned_bytes as f64 / 1024.0 / fr,
                x.owned_prims as f64 / fr,
                x.skims as f64 / fr,
                paths(x.paths)
            );
            site_line(&mut s, **id, x);
        }
        let mut v: Vec<(&Key, &Site)> = self.sites.iter().filter(|(_, x)| x.vu1.iter().any(|&n| n > 0)).collect();
        v.sort_by(|a, b| (b.1.vu1[0] + b.1.vu1[2]).cmp(&(a.1.vu1[0] + a.1.vu1[2])).then(b.1.vu1[1].cmp(&a.1.vu1[1])).then(a.0.cmp(b.0)));
        let _ = writeln!(s, "\n== VU1 work still started (program calls, unpacks), by writer ==");
        if v.is_empty() {
            let _ = writeln!(s, "  none");
        }
        for (id, x) in v.iter().take(n) {
            let _ = writeln!(
                s,
                "{:8.1} calls/frame {:8.1} unpacks/frame kept, {:6.1} calls {:6.1} unpacks owned (not free)",
                x.vu1[0] as f64 / fr,
                x.vu1[1] as f64 / fr,
                x.vu1[2] as f64 / fr,
                x.vu1[3] as f64 / fr
            );
            site_line(&mut s, **id, x);
        }
        let mut v: Vec<(&Key, &Site)> = self.sites.iter().filter(|(_, x)| x.cap.iter().any(|&n| n > 0)).collect();
        v.sort_by(|a, b| b.1.cap.iter().sum::<u64>().cmp(&a.1.cap.iter().sum::<u64>()).then(a.0.cmp(b.0)));
        let total: [u64; 4] = self.sites.values().fold([0; 4], |t, x| [t[0] + x.cap[0], t[1] + x.cap[1], t[2] + x.cap[2], t[3] + x.cap[3]]);
        let kb = |b: u64| b as f64 / fr / 1024.0;
        let _ = writeln!(s, "\n== Bytes still captured and read, KB/frame: VIF1 {:.1} not owned, {:.1} owned; GIF {:.1} not owned, {:.1} owned; by writer ==", kb(total[0]), kb(total[1]), kb(total[2]), kb(total[3]));
        for (id, x) in v.iter().take(n) {
            let _ = writeln!(s, "  VIF1 {:6.1} not owned {:6.1} owned | GIF {:6.1} not owned {:6.1} owned", kb(x.cap[0]), kb(x.cap[1]), kb(x.cap[2]), kb(x.cap[3]));
            site_line(&mut s, **id, x);
        }
        let _ = writeln!(s, "\nWriter = innermost guest functions (up to 4) on the call stack when the packet's data line was last written; \"linked by\" = writer of the DMA tag that sent it. Box fill = sum of draw bounding boxes (an upper bound).");
        s
    }

    fn tsv(&self, names: &names::Names, w: &Writers, refs: &refs::Refs) -> String {
        let fr = self.frames.max(1) as f64;
        let mut s = String::from("kind\tper_frame\tverts_or_kb\tfill_px\twriter_addr\twriter\n");
        let mut ids: Vec<&Key> = self.sites.keys().collect();
        ids.sort();
        for id in ids {
            let x = &self.sites[id];
            let path = match id {
                Key::Writer(i) | Key::Via(i) => w.path(*i),
                Key::Addr(a) => [*a, 0, 0, 0],
            };
            let p = key_name(*id, names, w, refs);
            let rows = [
                ("draws", x.draws as f64, x.verts as f64, x.fill),
                ("uploads", x.uploads as f64, x.upload_bytes as f64 / 1024.0, 0.0),
                ("reads", x.reads as f64, 0.0, 0.0),
                ("owned", x.owned_feeds as f64, x.owned_bytes as f64 / 1024.0, 0.0),
            ];
            for (k, c, b, fill) in rows {
                if c > 0.0 {
                    let _ = writeln!(s, "{k}\t{:.2}\t{:.1}\t{:.0}\t{:#x}\t{p}", c / fr, b / fr, fill / fr, path[0]);
                }
            }
        }
        s
    }
}

/// How a census key reads in the report.
fn key_name(k: Key, names: &names::Names, w: &Writers, refs: &refs::Refs) -> String {
    match k {
        Key::Writer(id) => names.path(&w.path(id)),
        Key::Via(id) => format!("(data and tag written before the census) reached via the chain from: {}", names.path(&w.path(id))),
        Key::Addr(a) => {
            let mut s = format!("(unknown writer) data at {a:#x}");
            let r = refs.near(a);
            if r.is_empty() {
                s.push_str(if a >= 0x0100_0000 { " (heap)" } else { "" });
            } else {
                s.push_str("; code using addresses just below it: ");
                s.push_str(&r.join(", "));
            }
            s
        }
    }
}

fn write_frame(out: &Path, f: u64, ev: &[Event], names: &names::Names, blame: Option<[f32; 4]>, w: Option<&Writers>) -> Result<(), String> {
    let Some(w) = w else { return Ok(()) };
    let who = |src: &Src| -> String {
        let mut s = match src.key() {
            Key::Writer(id) => names.path(&w.path(id)[..2]),
            Key::Via(id) => format!("unknown writer, reached via {}", names.path(&w.path(id)[..2])),
            Key::Addr(_) => "unknown writer".into(),
        };
        if src.addr != 0 {
            let _ = write!(s, " @{:#x}", src.addr);
        }
        s
    };
    let mut s = String::new();
    let _ = writeln!(s, "frame {f}: GS events in order ({} events). Columns: index, kind, details, writer (2 innermost functions) @ data address", ev.len());
    if let Some(b) = blame {
        let _ = writeln!(s, "--blame {},{} {}x{}: draws whose box covers it are marked <<", b[0], b[1], b[2], b[3]);
    }
    let mut blamed = Vec::new();
    for (i, e) in ev.iter().enumerate() {
        match e {
            Event::Draw { src, path, kind, verts, frame, tex, bbox, tme, abe } => {
                let hit = blame.is_some_and(|b| bbox[0] <= b[0] + b[2] && bbox[2] >= b[0] && bbox[1] <= b[1] + b[3] && bbox[3] >= b[1]);
                if hit {
                    blamed.push(i);
                }
                let t = match tex {
                    Some((tbp, psm)) => format!("tex {tbp:#x} {}", psm_name(*psm)),
                    None => if *tme { "tex ?".into() } else { "untextured".into() },
                };
                let _ = writeln!(
                    s,
                    "{i:5} DRAW  P{path} {kind:6} {verts:5}v fbp {:#x} w{} {} {t}{} box {:.0},{:.0}-{:.0},{:.0}  {}{}",
                    frame.0, frame.1, psm_name(frame.2),
                    if *abe { " blend" } else { "" },
                    bbox[0], bbox[1], bbox[2], bbox[3],
                    who(src),
                    if hit { "  <<" } else { "" }
                );
            }
            Event::Upload { src, bp, psm, rect } => {
                let _ = writeln!(s, "{i:5} UPLD  bp {bp:#x} {} {}x{} at {},{}  {}", psm_name(*psm), rect[2], rect[3], rect[0], rect[1], who(src));
            }
            Event::Read { src, bp, rect } => {
                let _ = writeln!(s, "{i:5} READ  bp {bp:#x} {}x{} at {},{}  {}", rect[2], rect[3], rect[0], rect[1], who(src));
            }
            Event::Mark { system, hook, anchor } => {
                let _ = writeln!(s, "{i:5} MARK  native {system} item {anchor} (hook {} {hook:#x})", names.name(*hook));
            }
            Event::Owned { src, path, bytes, prims, skim } => {
                let _ = writeln!(s, "{i:5} OWNED P{path} {bytes} bytes, {prims} prims suppressed{}  {}", if *skim { " (skim)" } else { "" }, who(src));
            }
        }
    }
    if blame.is_some() {
        let _ = writeln!(s, "\n{} draws cover the --blame rectangle: {:?}", blamed.len(), blamed);
    }
    std::fs::write(out.join(format!("frame-{f:05}.txt")), s).map_err(|e| e.to_string())
}

/// RAM hash per frame, as scene-test writes it.
fn ram_hash(ram: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for w in ram.chunks_exact(8) {
        h = (h ^ u64::from_le_bytes(w.try_into().unwrap_or([0; 8]))).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

// ------------------------------------------------- disc and snapshot input

struct SparseDisc {
    file: sor_machine::disc::FileDisc,
    present: Vec<(u32, u32)>,
    missing: u32,
}

impl Disc for SparseDisc {
    fn sectors(&self) -> u32 {
        self.file.sectors()
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; 2048]) -> bool {
        if self.present.iter().any(|&(s, n)| lsn >= s && lsn < s.saturating_add(n)) {
            return self.file.read_sector(lsn, out);
        }
        self.missing += 1;
        if self.missing <= 3 {
            eprintln!("ps2-census: sector {lsn} is not in the partial image (read as zeros)");
        }
        out.fill(0);
        true
    }
}

fn open_disc(a: &Args) -> Result<Box<dyn Disc + Send>, String> {
    use sor_machine::disc::FileDisc;
    Ok(match (&a.game, &a.iso, &a.partial) {
        (Some(g), _, _) => Box::new(sor_install::ExtractedDisc::open(g)?),
        (None, Some(p), _) => Box::new(FileDisc::open(p).map_err(|e| format!("{}: {e}", p.display()))?),
        (None, None, Some((i, r))) => {
            let file = FileDisc::open(i).map_err(|e| format!("{}: {e}", i.display()))?;
            let text = std::fs::read_to_string(r).map_err(|e| format!("{}: {e}", r.display()))?;
            let present = text
                .lines()
                .filter_map(|l| {
                    let mut it = l.split_whitespace();
                    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
                })
                .collect();
            Box::new(SparseDisc { file, present, missing: 0 })
        }
        _ => return Err("give --game FOLDER, --iso GAME.iso or --partial IMG RANGES".into()),
    })
}

/// A `.sorsnap` (F5) game part and front-end part, or a bare (maybe
/// gzipped) machine snapshot. Same format as scene-test reads.
fn read_snapshot(path: &Path) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let mut file = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if file.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(&file[..]).read_to_end(&mut out).map_err(|e| format!("{}: {e}", path.display()))?;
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
        let n = body.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("damaged")?;
        if at + 4 + n > body.len() {
            return Err("snapshot file is damaged".into());
        }
        Ok((at + 4, at + 4 + n))
    };
    let (a, b) = part(0)?;
    let (c, d) = part(b)?;
    Ok((body[a..b].to_vec(), Some(body[c..d].to_vec())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_data_address_from_tag() {
        let mut ram = vec![0u8; 0x2000];
        // REF tag at 0x100: qwc 2, data at 0x1000.
        let tag: u64 = 2 | (3 << 28) | (0x1000u64 << 32);
        ram[0x100..0x108].copy_from_slice(&tag.to_le_bytes());
        assert_eq!(data_addr(&ram, 0x100, 32), Some(0x1000));
        // CNT: data follows the tag.
        let tag: u64 = 2 | (1 << 28);
        ram[0x200..0x208].copy_from_slice(&tag.to_le_bytes());
        assert_eq!(data_addr(&ram, 0x200, 32), Some(0x210));
        // Length does not match: normal mode, the address is the data.
        assert_eq!(data_addr(&ram, 0x200, 96), Some(0x200));
    }
}
