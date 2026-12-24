//! `scene-test [SCENES.ini] (--game FOLDER | --iso GAME.iso | --partial IMG RANGES [--all]) [--elf ELF]
//!             [--only a,b] [--native SPEC] [--effects all|off|NAMES] [--jobs N] [--out DIR]
//!             [--bless] [--baseline DIR] [--strict] [--list]`
//!
//! The scene regression suite. Every scene in the list (default
//! `tests/scenes/scenes.ini`) is a saved moment of the game: a reforged F5
//! snapshot, a debug-tools start, or a boot with pad presses. Each one is
//! run headless twice, once all on the GS path (the PS2 picture) and once
//! with `SOR_NATIVE` set, and for each shot the two pictures are compared
//! (`native-diff` limits). The RAM hash of every frame must be the same in
//! both runs (native drawing must never change the game). With a baseline
//! (`--bless` stores one), both runs are also compared with the last
//! accepted run, so a change that moves the GS picture or the game's state
//! shows up as CHANGED.
//!
//! Writes into `--out` (default `scene-test-out`): `summary.txt` (one line
//! per scene), `report.html`, `contact-sheet.png` (GS | native | heat map
//! per shot) and each run's pictures, hashes and log. Exits 0 when nothing
//! failed, 1 when a scene failed (or changed, with `--strict`), 2 on a
//! usage error.
//!
//! On a partial image (`--partial`, the cloud) scenes marked `disc = full`
//! are skipped unless `--all` is given; a sector the image lacks is read
//! as zeros and listed, the scene fails, and `missing-sectors.txt` in the
//! output collects every sector to add to the image.
//!
//! `scene-test [SCENES.ini] --capture SCENE --at F --to FILE.sorsnap (disc)`
//! runs SCENE to frame F (or the first frame after it where a snapshot is
//! allowed) and saves a snapshot there, to turn a long boot into a scene
//! that starts right at the moment (reforged's F6 can load it too).
//! `--places` lists the game's areas, sections and arena fights, the
//! values a `start = AREA:DOOR:SCENE` scene takes.

#![forbid(unsafe_code)]

/// The same allocator as the game's.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod run;
mod sheet;
mod suite;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use native_diff::{compare, Image, Metrics};
use suite::{Scene, Suite};

fn die(msg: &str) -> ! {
    eprintln!("scene-test: {msg}");
    std::process::exit(2)
}

#[derive(Default)]
struct Args {
    suite: Option<PathBuf>,
    disc: Vec<String>,
    iso: Option<PathBuf>,
    game: Option<PathBuf>,
    partial: Option<(PathBuf, PathBuf)>,
    elf: Option<PathBuf>,
    only: Vec<String>,
    native: Option<String>,
    effects: Option<String>,
    jobs: Option<usize>,
    out: Option<PathBuf>,
    bless: bool,
    baseline: Option<PathBuf>,
    strict: bool,
    list: bool,
    child: Option<String>,
    mode: Option<String>,
    child_out: Option<PathBuf>,
    capture: Option<String>,
    at: Option<u64>,
    to: Option<PathBuf>,
    places: bool,
    /// `--all`: run `disc = full` scenes on a partial image too (it holds
    /// their sectors, or `missing-sectors.txt` will say which to add).
    full_partial: bool,
}

fn parse_args() -> Args {
    let mut a = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| die(&format!("{x} needs a value")));
        match x.as_str() {
            "--iso" => {
                let v = val();
                a.disc.extend(["--iso".into(), v.clone()]);
                a.iso = Some(v.into());
            }
            "--game" => {
                let v = val();
                a.disc.extend(["--game".into(), v.clone()]);
                a.game = Some(v.into());
            }
            "--partial" => {
                let (i, r) = (val(), val());
                a.disc.extend(["--partial".into(), i.clone(), r.clone()]);
                a.partial = Some((i.into(), r.into()));
            }
            "--elf" => {
                let v = val();
                a.disc.extend(["--elf".into(), v.clone()]);
                a.elf = Some(v.into());
            }
            "--only" => a.only.extend(val().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty())),
            "--native" => a.native = Some(val()),
            "--effects" => a.effects = Some(val()),
            "--jobs" | "-j" => a.jobs = Some(val().parse().unwrap_or_else(|_| die("--jobs N"))),
            "--out" => a.out = Some(val().into()),
            "--bless" => a.bless = true,
            "--baseline" => a.baseline = Some(val().into()),
            "--strict" => a.strict = true,
            "--list" => a.list = true,
            "--child" => a.child = Some(val()),
            "--mode" => a.mode = Some(val()),
            "--child-out" => a.child_out = Some(val().into()),
            "--capture" => a.capture = Some(val()),
            "--at" => a.at = Some(val().parse().unwrap_or_else(|_| die("--at FRAME"))),
            "--to" => a.to = Some(val().into()),
            "--places" => a.places = true,
            "--all" => a.full_partial = true,
            "-h" | "--help" => {
                println!("{}", include_str!("main.rs").lines().take_while(|l| l.starts_with("//!")).map(|l| l.trim_start_matches("//!").trim_start()).collect::<Vec<_>>().join("\n"));
                std::process::exit(0)
            }
            s if s.starts_with("--") => die(&format!("unknown option {s}")),
            _ => a.suite = Some(x.into()),
        }
    }
    if a.iso.is_none() && a.partial.is_none() && a.game.is_none() {
        if let Some(v) = std::env::var_os("SOR_ISO") {
            a.disc.extend(["--iso".into(), v.to_string_lossy().into_owned()]);
            a.iso = Some(v.into());
        }
    }
    a
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Status {
    Pass,
    Changed,
    Skipped,
    Fail,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Pass => "PASS",
            Status::Changed => "CHANGED",
            Status::Skipped => "SKIPPED",
            Status::Fail => "FAIL",
        }
    }
    fn colour(self) -> [u8; 3] {
        match self {
            Status::Pass => [60, 170, 80],
            Status::Changed => [220, 170, 40],
            Status::Skipped => [110, 110, 110],
            Status::Fail => [210, 60, 50],
        }
    }
}

struct Shot {
    frame: u64,
    gs: Option<PathBuf>,
    native: Option<PathBuf>,
    heat: Option<PathBuf>,
    metrics: Option<Metrics>,
    pass: bool,
    note: String,
}

struct Outcome {
    name: String,
    what: String,
    status: Status,
    notes: Vec<String>,
    shots: Vec<Shot>,
    secs: f64,
}

fn read_hashes(dir: &Path) -> Vec<(u64, String)> {
    std::fs::read_to_string(dir.join("hashes.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' ').and_then(|(f, h)| Some((f.parse().ok()?, h.to_string()))))
        .collect()
}

/// First frame where two hash logs differ (or where one stops early).
fn first_diff(a: &[(u64, String)], b: &[(u64, String)]) -> Option<u64> {
    for (x, y) in a.iter().zip(b) {
        if x != y {
            return Some(x.0.min(y.0));
        }
    }
    (a.len() != b.len()).then(|| a.len().min(b.len()) as u64)
}

fn result_of(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("result.txt")).map_or_else(|_| "error: no result (crashed?)".into(), |s| s.trim().to_string())
}

/// Compares a finished scene's two runs (and the baseline).
fn judge(scene: &Scene, dir: &Path, base: Option<&Path>, strict: bool) -> (Status, Vec<String>, Vec<Shot>) {
    let (gd, nd, hd) = (dir.join("gs"), dir.join("native"), dir.join("heat"));
    let _ = std::fs::create_dir_all(&hd);
    let mut notes = Vec::new();
    let mut status = Status::Pass;
    for (label, d) in [("GS run", &gd), ("native run", &nd)] {
        let r = result_of(d);
        if r != "ok" {
            notes.push(format!("{label}: {r}"));
            status = Status::Fail;
        }
    }
    let (gh, nh) = (read_hashes(&gd), read_hashes(&nd));
    match first_diff(&gh, &nh) {
        None if !gh.is_empty() => notes.push(format!("RAM same in both runs ({} frames)", gh.len())),
        None => {}
        Some(f) => {
            notes.push(format!("RAM differs from frame {f}: native drawing changed the game"));
            status = Status::Fail;
        }
    }
    // How much the native run actually drew natively (a system that is
    // switched on but draws nothing passes trivially).
    let stats = std::fs::read_to_string(nd.join("stats.txt")).unwrap_or_default();
    let (mut marks, mut replaced, mut n) = (0u64, 0u64, 0u64);
    for l in stats.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if w.len() >= 7 {
            marks += w[2].parse::<u64>().unwrap_or(0);
            replaced += w[6].parse::<u64>().unwrap_or(0);
            n += 1;
        }
    }
    if n > 0 {
        if marks == 0 {
            notes.push(format!("native run drew nothing natively ({}): pictures are the GS path's", scene.native));
        } else {
            notes.push(format!("native run: {} native items and {} GS primitives replaced per shot frame ({})", marks / n, replaced / n, scene.native));
        }
    }
    let lim = scene.limits.to_diff();
    let exact = native_diff::Limits { threshold: 2, max_over_pct: 0.0, min_psnr: 0.0, alpha: false, ignore: lim.ignore.clone() };
    let mut changed = Vec::new();
    if let Some(b) = base {
        let bg = read_hashes(&b.join("gs"));
        if !bg.is_empty() {
            if let Some(f) = first_diff(&bg, &gh) {
                changed.push(format!("game state differs from the baseline from frame {f}"));
            }
        }
    }
    let mut shots = Vec::new();
    for &f in &scene.shots {
        let name = format!("f{f:05}.png");
        let (gp, np) = (gd.join(&name), nd.join(&name));
        let mut s = Shot { frame: f, gs: None, native: None, heat: None, metrics: None, pass: false, note: String::new() };
        let gi = Image::load(&gp).ok();
        let ni = Image::load(&np).ok();
        if gi.is_some() {
            s.gs = Some(gp);
        }
        if ni.is_some() {
            s.native = Some(np);
        }
        match (&gi, &ni) {
            (Some(a), Some(b)) => match compare(a, b, &lim) {
                Ok((m, heat)) => {
                    s.pass = m.pass(&lim);
                    if m.over > 0 {
                        let hp = hd.join(&name);
                        if heat.save(&hp).is_ok() {
                            s.heat = Some(hp);
                        }
                    }
                    s.metrics = Some(m);
                }
                Err(e) => s.note = e,
            },
            (None, None) => s.note = "no picture (display off?)".into(),
            _ => s.note = "picture missing in one run".into(),
        }
        if !s.pass {
            status = Status::Fail;
        }
        if let Some(b) = base {
            for (label, img, sub) in [("GS", &gi, "gs"), ("native", &ni, "native")] {
                if sub == "native" && std::fs::read_to_string(b.join("native-spec.txt")).ok().as_deref().map(str::trim) != Some(scene.native.as_str()) {
                    continue;
                }
                if let (Some(old), Some(new)) = (Image::load(&b.join(sub).join(&name)).ok(), img) {
                    match compare(&old, new, &exact) {
                        Ok((m, _)) if m.over > 0 => {
                            changed.push(format!("f{f} {label} picture changed from the baseline ({:.3}% of pixels)", m.over_pct))
                        }
                        Ok(_) => {}
                        Err(e) => changed.push(format!("f{f} {label}: {e}")),
                    }
                }
            }
        }
        shots.push(s);
    }
    if !changed.is_empty() && status == Status::Pass {
        status = if strict { Status::Fail } else { Status::Changed };
    }
    notes.extend(changed);
    if base.is_none() {
        notes.push("no baseline yet (run with --bless to store one)".into());
    }
    (status, notes, shots)
}

fn copy_dir_pngs(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    if let Ok(rd) = std::fs::read_dir(to) {
        for e in rd.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    for e in std::fs::read_dir(from)?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.ends_with(".png") || n == "hashes.txt" {
            std::fs::copy(e.path(), to.join(&n))?;
        }
    }
    Ok(())
}

fn rel(p: &Path, base: &Path) -> String {
    p.strip_prefix(base).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn write_report(out: &Path, results: &[Outcome], header: &str) {
    // summary.txt
    let mut sum = String::new();
    let _ = writeln!(sum, "{header}");
    for r in results {
        let worst = r.shots.iter().filter_map(|s| s.metrics.as_ref()).max_by(|a, b| a.over_pct.total_cmp(&b.over_pct));
        let w = worst.map_or(String::new(), |m| format!(", worst shot {:.3}% differing, PSNR {:.1} dB", m.over_pct, m.psnr));
        let _ = writeln!(sum, "{:<8} {:<20} {} shots{w} ({:.0} s)", r.status.word(), r.name, r.shots.len(), r.secs);
        for n in &r.notes {
            let _ = writeln!(sum, "           {n}");
        }
        for s in r.shots.iter().filter(|s| !s.pass && r.status != Status::Skipped) {
            let m = s.metrics.as_ref().map_or(s.note.clone(), |m| {
                format!("{:.3}% differing, PSNR {:.1}, box {:?}", m.over_pct, m.psnr, m.bbox)
            });
            let _ = writeln!(sum, "           f{} FAIL: {m}", s.frame);
        }
    }
    let fails = results.iter().filter(|r| r.status == Status::Fail).count();
    let changed = results.iter().filter(|r| r.status == Status::Changed).count();
    let _ = writeln!(sum, "\n{} scenes: {} failed, {} changed from baseline, {} skipped.", results.len(), fails, changed, results.iter().filter(|r| r.status == Status::Skipped).count());
    let _ = std::fs::write(out.join("summary.txt"), &sum);
    print!("\n{sum}");

    // report.html
    let mut h = String::new();
    let _ = write!(h, "<!DOCTYPE html><meta charset=utf-8><title>Scene tests</title><style>body{{font:14px system-ui;background:#16181c;color:#ddd;margin:20px}}img{{width:320px;display:block}}td,th{{padding:4px 8px;vertical-align:top}}.PASS{{color:#5c5}}.FAIL{{color:#e55}}.CHANGED{{color:#ec4}}.SKIPPED{{color:#999}}h2{{margin-top:28px}}small{{color:#999}}</style><h1>Scene tests</h1><pre>{}</pre>", html_escape(header));
    for r in results {
        let _ = write!(h, "<h2><span class={}>{}</span> {} <small>{}</small></h2><ul>", r.status.word(), r.status.word(), html_escape(&r.name), html_escape(&r.what));
        for n in &r.notes {
            let _ = write!(h, "<li>{}</li>", html_escape(n));
        }
        let _ = write!(h, "</ul><table><tr><th>frame</th><th>GS (PS2 path)</th><th>native</th><th>difference</th></tr>");
        for s in &r.shots {
            let img = |p: &Option<PathBuf>| p.as_ref().map_or("<td>-</td>".into(), |p| format!("<td><a href=\"{0}\"><img src=\"{0}\"></a></td>", rel(p, out)));
            let m = s.metrics.as_ref().map_or(html_escape(&s.note), |m| format!("{:.3}% differing<br>PSNR {:.1} dB<br>max {}", m.over_pct, m.psnr, m.max_diff));
            let _ = write!(
                h,
                "<tr><td>{}<br><span class={}>{}</span><br><small>{m}</small></td>{}{}{}</tr>",
                s.frame,
                if s.pass { "PASS" } else { "FAIL" },
                if s.pass { "pass" } else { "fail" },
                img(&s.gs),
                img(&s.native),
                img(&s.heat)
            );
        }
        let _ = write!(h, "</table>");
    }
    let _ = std::fs::write(out.join("report.html"), h);

    // contact-sheet.png
    let tw = 256u32;
    let th = tw * 3 / 4;
    let label_w = 22 * sheet::CHAR_W;
    let pad = 6u32;
    let row_h = th + pad;
    let rows: usize = results.iter().map(|r| r.shots.len().max(1)).sum();
    let width = pad + label_w + 3 * (tw + pad);
    let height = pad + sheet::LINE_H + pad + rows as u32 * row_h + pad;
    let mut c = sheet::Canvas::new(width, height, [24, 26, 30]);
    let mut y = pad;
    for (i, t) in ["SCENE", "GS (PS2 PATH)", "NATIVE", "DIFFERENCE"].iter().enumerate() {
        let x = if i == 0 { pad } else { pad + label_w + (i as u32 - 1) * (tw + pad) };
        c.text(x, y, t, [200, 200, 200], if i == 0 { label_w } else { tw });
    }
    y += sheet::LINE_H + pad;
    for r in results {
        let n = r.shots.len().max(1);
        c.fill(pad, y, 4 * sheet::SCALE, n as u32 * row_h - pad, r.status.colour());
        if r.shots.is_empty() {
            c.text(pad + 8 * sheet::SCALE, y, &r.name, [230, 230, 230], label_w - 8 * sheet::SCALE);
            c.text(pad + 8 * sheet::SCALE, y + sheet::LINE_H, r.status.word(), r.status.colour(), label_w);
            y += row_h;
            continue;
        }
        for (k, s) in r.shots.iter().enumerate() {
            let lx = pad + 8 * sheet::SCALE;
            let lw = label_w - 8 * sheet::SCALE - pad;
            if k == 0 {
                c.text(lx, y, &r.name, [230, 230, 230], lw);
                c.text(lx, y + sheet::LINE_H, r.status.word(), r.status.colour(), lw);
            }
            let ly = y + 2 * sheet::LINE_H + 4;
            c.text(lx, ly, &format!("F {}", s.frame), [180, 180, 180], lw);
            let (word, col) = if s.pass { ("OK", [90, 190, 100]) } else { ("FAIL", [230, 80, 70]) };
            c.text(lx, ly + sheet::LINE_H, word, col, lw);
            if let Some(m) = &s.metrics {
                c.text(lx, ly + 2 * sheet::LINE_H, &format!("{:.2}% DIFF", m.over_pct), [180, 180, 180], lw);
                let p = if m.psnr.is_finite() { format!("PSNR {:.1}", m.psnr) } else { "IDENTICAL".into() };
                c.text(lx, ly + 3 * sheet::LINE_H, &p, [180, 180, 180], lw);
            }
            for (i, p) in [&s.gs, &s.native, &s.heat].iter().enumerate() {
                let x = pad + label_w + i as u32 * (tw + pad);
                match p.as_ref().and_then(|p| Image::load(p).ok()) {
                    Some(img) => {
                        c.thumb(x, y, &img, tw);
                    }
                    None => {
                        c.fill(x, y, tw, th, [40, 42, 48]);
                        let t = if i == 2 && s.metrics.is_some() { "NO DIFFERENCE" } else { "-" };
                        c.text(x + 8, y + th / 2 - 8, t, [140, 140, 140], tw - 16);
                    }
                }
            }
            y += row_h;
        }
    }
    let _ = c.into_image().save(&out.join("contact-sheet.png"));
}

fn main() {
    let a = parse_args();
    // Detailed crowd (SOR_CROWD=1): its models come from an installed
    // game's IMAGE0 (`--game`, else SOR_CROWD_GAME).
    if let Some(game) = a.game.clone().or_else(|| std::env::var_os("SOR_CROWD_GAME").map(PathBuf::from)) {
        let same = game.clone();
        sor_machine::native::crowd::set_loader(move || sor_extract::crowd::load(&same));
        sor_machine::native::street::set_loader(move || sor_extract::street::load(&game));
    }
    let suite_file = a.suite.clone().unwrap_or_else(|| PathBuf::from("tests/scenes/scenes.ini"));
    let suite = Suite::load(&suite_file).unwrap_or_else(|e| die(&e));
    let mut scenes = suite.scenes.clone();
    if let Some(n) = &a.native {
        for s in &mut scenes {
            s.native = n.clone();
        }
    }
    if let Some(e) = &a.effects {
        for s in &mut scenes {
            s.effects = e.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        }
    }

    // A child: one run of one scene.
    if let Some(name) = &a.child {
        let sc = scenes.iter().find(|s| &s.name == name).unwrap_or_else(|| die(&format!("no scene {name}")));
        let disc = run::DiscArgs { iso: a.iso.clone(), game: a.game.clone(), partial: a.partial.clone(), elf: a.elf.clone() };
        let out = a.child_out.clone().unwrap_or_else(|| die("--child-out"));
        match run::run(sc, &disc, &out, None) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{name} ({}): {e}", a.mode.as_deref().unwrap_or("?"));
                std::process::exit(1)
            }
        }
    }

    if a.places {
        let sc = scenes.iter().find(|s| matches!(s.start, suite::Start::Boot)).cloned().unwrap_or_else(|| die("--places needs a boot scene in the suite"));
        let disc = run::DiscArgs { iso: a.iso.clone(), game: a.game.clone(), partial: a.partial.clone(), elf: a.elf.clone() };
        if let Err(e) = run::places(&sc, &disc) {
            die(&e);
        }
        return;
    }
    if let Some(name) = &a.capture {
        let sc = scenes.iter().find(|s| &s.name == name).unwrap_or_else(|| die(&format!("no scene {name}")));
        let disc = run::DiscArgs { iso: a.iso.clone(), game: a.game.clone(), partial: a.partial.clone(), elf: a.elf.clone() };
        let c = run::Capture { at: a.at.unwrap_or_else(|| die("--capture needs --at FRAME")), to: a.to.clone().unwrap_or_else(|| die("--capture needs --to FILE.sorsnap")) };
        let out = std::env::temp_dir().join(format!("scene-test-capture-{}", std::process::id()));
        match run::run(sc, &disc, &out, Some(&c)) {
            Ok(()) => std::process::exit(0),
            Err(e) => die(&e),
        }
    }

    if a.list {
        for s in &scenes {
            let how = match &s.start {
                suite::Start::Boot => "boot".to_string(),
                suite::Start::Snapshot(p) => format!("snapshot {}", p.display()),
                suite::Start::Debug(p) => format!("debug start {p}"),
            };
            let flags = format!("{}{}", if s.full_disc { ", full disc" } else { "" }, if s.source { ", capture source only" } else { "" });
            println!("{:<20} {how}, {} frames, shots {:?}{flags}  {}", s.name, s.frames, s.shots, s.what);
        }
        return;
    }
    if a.iso.is_none() && a.partial.is_none() && a.game.is_none() {
        die("give --game FOLDER (installed game data), --iso GAME.iso (or set SOR_ISO), or --partial IMG RANGES --elf ELF");
    }
    if !a.only.is_empty() {
        for o in &a.only {
            if !scenes.iter().any(|s| &s.name == o) {
                die(&format!("no scene {o} in {}", suite_file.display()));
            }
        }
        scenes.retain(|s| a.only.contains(&s.name));
    } else {
        scenes.retain(|s| !s.source);
    }
    let full = a.iso.is_some() || a.game.is_some() || a.full_partial;
    let out = a.out.clone().unwrap_or_else(|| PathBuf::from("scene-test-out"));
    let base_root = a.baseline.clone().unwrap_or_else(|| suite.dir.join(format!("baseline-{}", std::env::consts::OS)));
    let exe = std::env::current_exe().unwrap_or_else(|e| die(&e.to_string()));
    let jobs = a.jobs.unwrap_or_else(|| std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 8)));
    std::fs::create_dir_all(&out).unwrap_or_else(|e| die(&format!("{}: {e}", out.display())));

    // Jobs: (scene, mode), longest first so the slowest start early.
    let mut work: Vec<(Scene, &'static str)> = Vec::new();
    for s in scenes.iter().filter(|s| full || !s.full_disc) {
        let dir = out.join(&s.name);
        let _ = std::fs::remove_dir_all(&dir);
        work.push((s.clone(), "gs"));
        work.push((s.clone(), "native"));
    }
    work.sort_by_key(|(s, _)| std::cmp::Reverse(s.frames));
    let total = work.len();
    println!("scene-test: {} scenes, {total} runs, {jobs} at a time, output in {}", work.len() / 2, out.display());
    let queue = Arc::new(Mutex::new(work));
    let times = Arc::new(Mutex::new(std::collections::HashMap::<String, f64>::new()));
    let done = Arc::new(Mutex::new(0usize));
    let mut handles = Vec::new();
    for _ in 0..jobs {
        let (queue, times, done, exe, out, disc, suite_file) =
            (queue.clone(), times.clone(), done.clone(), exe.clone(), out.clone(), a.disc.clone(), suite_file.clone());
        handles.push(std::thread::spawn(move || loop {
            let Some((s, mode)) = queue.lock().ok().and_then(|mut q| q.pop()) else { break };
            let dir = out.join(&s.name).join(mode);
            let _ = std::fs::create_dir_all(&dir);
            let t0 = std::time::Instant::now();
            let mut cmd = Command::new(&exe);
            cmd.arg(&suite_file).args(&disc).args(["--child", &s.name, "--mode", mode, "--native", &s.native, "--effects", &s.effects.join(",")]).arg("--child-out").arg(&dir);
            if mode == "native" {
                cmd.env("SOR_NATIVE", &s.native);
            } else {
                cmd.env_remove("SOR_NATIVE");
            }
            let log = std::fs::File::create(dir.join("run.log")).ok();
            if let Some(l) = log {
                if let Ok(l2) = l.try_clone() {
                    cmd.stdout(l).stderr(l2);
                }
            }
            let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
            if !ok && !dir.join("result.txt").exists() {
                let log = std::fs::read_to_string(dir.join("run.log")).unwrap_or_default();
                let why = match log.lines().find(|l| l.starts_with("MISSING-SECTOR")) {
                    Some(l) => format!("error: the disc image lacks sector{} (this scene needs the full disc: disc = full)\n", l.trim_start_matches("MISSING-SECTOR")),
                    None => "error: the run crashed (see run.log)\n".to_string(),
                };
                let _ = std::fs::write(dir.join("result.txt"), why);
            }
            let secs = t0.elapsed().as_secs_f64();
            if let Ok(mut t) = times.lock() {
                *t.entry(s.name.clone()).or_default() += secs;
            }
            let n = done.lock().map(|mut d| {
                *d += 1;
                *d
            });
            println!("  [{}/{total}] {} {mode}: {} in {secs:.0} s", n.unwrap_or(0), s.name, if ok { "ran" } else { "FAILED" });
        }));
    }
    for h in handles {
        let _ = h.join();
    }

    let times = times.lock().map(|t| t.clone()).unwrap_or_default();
    let mut results = Vec::new();
    for s in &scenes {
        if !full && s.full_disc {
            results.push(Outcome {
                name: s.name.clone(),
                what: s.what.clone(),
                status: Status::Skipped,
                notes: vec!["needs the full disc (--iso)".into()],
                shots: Vec::new(),
                secs: 0.0,
            });
            continue;
        }
        let dir = out.join(&s.name);
        let bdir = base_root.join(&s.name);
        let base = bdir.join("gs").join("hashes.txt").exists().then_some(bdir.as_path());
        let (status, notes, shots) = judge(s, &dir, base, a.strict);
        results.push(Outcome { name: s.name.clone(), what: s.what.clone(), status, notes, shots, secs: times.get(&s.name).copied().unwrap_or(0.0) });
        // Bless only complete runs (a crashed or short run is no baseline).
        if a.bless && result_of(&dir.join("gs")) == "ok" && result_of(&dir.join("native")) == "ok" {
            let ok = copy_dir_pngs(&dir.join("gs"), &bdir.join("gs")).and_then(|_| copy_dir_pngs(&dir.join("native"), &bdir.join("native")));
            let _ = std::fs::write(bdir.join("native-spec.txt"), &s.native);
            match ok {
                Ok(()) => println!("  blessed {} into {}", s.name, bdir.display()),
                Err(e) => println!("  could not bless {}: {e}", s.name),
            }
        }
    }
    let header = format!(
        "scene-test {}: disc {}, native = per scene (default from the suite), baseline {}",
        suite_file.display(),
        if a.game.is_some() { "installed game folder" } else if a.iso.is_some() { "full ISO" } else { "partial image" },
        base_root.display()
    );
    let mut missing: Vec<u32> = Vec::new();
    for s in &scenes {
        for m in ["gs", "native"] {
            if let Ok(t) = std::fs::read_to_string(out.join(&s.name).join(m).join("missing.txt")) {
                missing.extend(t.lines().filter_map(|l| l.trim().parse::<u32>().ok()));
            }
        }
    }
    missing.sort_unstable();
    missing.dedup();
    if !missing.is_empty() {
        let t: String = missing.iter().map(|l| format!("{l}\n")).collect();
        let _ = std::fs::write(out.join("missing-sectors.txt"), t);
        println!("{} disc sectors were missing from the image: listed in {}", missing.len(), out.join("missing-sectors.txt").display());
    }
    write_report(&out, &results, &header);
    println!("Report: {}  Contact sheet: {}", out.join("report.html").display(), out.join("contact-sheet.png").display());
    let failed = results.iter().any(|r| r.status == Status::Fail);
    std::process::exit(if failed { 1 } else { 0 });
}
