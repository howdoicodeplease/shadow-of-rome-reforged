//! ```text
//! ee-capture plan    <ELF> <retail-functions.json> <targets> [--cave addr:size]...
//!     Which targets can be hooked, and how many hooks fit per batch.
//!
//! ee-capture capture <ELF> <retail-functions.json> <targets> --sstates <dir> [options]
//!     With PCSX2 running the game (PINE on, EE interpreter recommended):
//!     hook the targets, save a state at each hit, write one .sorcase per
//!     hit to <out>/<addr>/, check it against the port once, release.
//!     --out <dir>           (default captures/inputs)
//!     --per-function <n>    hits to capture per function (default 8)
//!     --batch-seconds <s>   how long each batch of hooks stays (default 60)
//!     --gap-ms <ms>         least time between two captures of a function (default 250)
//!     --slot <n>            save-state slot the capture writes (default 77)
//!     --reload <n>          load this slot before every batch
//!     --port <n>            PINE port (default 28011)
//!     --keep-states <dir>   keep each state (+ .hit sidecar) for `extract`
//!     --signatures <tsv>    as port-check (default next to the function map)
//!     --steps <n>           oracle step limit (default 200,000)
//!
//! ee-capture play    <ELF> <retail-functions.json> <targets> --sstates <dir> [options]
//!     Record while someone plays: runs beside PCSX2 until it closes,
//!     keeping up to --per-function distinct cases per function (default 5,
//!     counting those already in <out>), at most one short capture pause
//!     every --gap-seconds (default 4). Waits for PCSX2 to come up.
//!     --rotate-seconds <s>  swap out a function nothing called for this long (default 180)
//!     --seconds <s>         stop after this long
//!
//! ee-capture frames  <ELF> <retail-functions.json> --sstates <dir> --count <n> [--out captures/frames]
//!     Save a state at the top of main_loop's frame loop for n consecutive frames.
//!
//! ee-capture extract <ELF> <retail-functions.json> <kept-states-dir> [--out captures/inputs]
//!     Turn kept states into cases again (after signatures or ports change).
//!
//! ee-capture snapshot <ELF> <retail-functions.json> <targets> --state <file.p2s>... [--out captures/inputs] [--all-ports]
//!     No emulator needed: for call sites whose arguments are all constants
//!     (methods on global singletons, flags), run the function on the RAM
//!     of ordinary save states. One case per state and distinct call.
//!
//! ee-capture frame-diff <ELF> <a.p2s> <b.p2s>   what changed between two frames
//! ee-capture show <case.sorcase>...              print captured cases
//! ee-capture state <file.p2s>...                 list a save state's entries
//!
//! <targets>: any of --only <addr>, --targets <file> (first hex number of
//! each line), --from-tsv <port-check --tsv> (its inconclusive rows).
//! ```

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use ee_capture::frames;
use ee_capture::hook::{self, Plan};
use ee_capture::p2s::SaveState;
use ee_capture::pine::{self, Pine};
use ee_capture::play::{self, Outcome, PlayOptions, PlayTally};
use ee_capture::session::{self, Captured, Options, StateDir, Target};
use ee_oracle::graph::{functions_from_manifest, Function, Graph};
use ee_oracle::Machine;
use port_check::captured::{self, CapturedCase, Entry};
use port_check::sig::parse_signatures;
use port_check::{ports, Checker, Port, Verdict};

fn num(s: &str) -> Result<u64, String> {
    let s = s.trim();
    match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16),
        None => s.parse(),
    }
    .map_err(|_| format!("not a number: {s}"))
}

#[derive(Default)]
struct Opts {
    pos: Vec<String>,
    only: Vec<u32>,
    targets: Vec<String>,
    from_tsv: Vec<String>,
    caves: Vec<(u32, u32)>,
    sstates: Option<String>,
    out: Option<String>,
    per: Option<usize>,
    batch: Option<f64>,
    gap: Option<u64>,
    slot: Option<u8>,
    reload: Option<u8>,
    port: Option<u16>,
    keep: Option<String>,
    signatures: Option<String>,
    steps: Option<u64>,
    count: Option<usize>,
    states: Vec<String>,
    all: bool,
    gap_s: Option<f64>,
    rotate_s: Option<f64>,
    seconds: Option<f64>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--only" => o.only.push(num(&val()?)? as u32),
            "--targets" => o.targets.push(val()?),
            "--from-tsv" => o.from_tsv.push(val()?),
            "--cave" => {
                let v = val()?;
                let (b, n) = v.split_once(':').ok_or("--cave takes addr:size")?;
                o.caves.push((num(b)? as u32, num(n)? as u32));
            }
            "--sstates" => o.sstates = Some(val()?),
            "--out" => o.out = Some(val()?),
            "--per-function" => o.per = Some(num(&val()?)? as usize),
            "--batch-seconds" => o.batch = Some(val()?.parse().map_err(|_| "bad --batch-seconds")?),
            "--gap-ms" => o.gap = Some(num(&val()?)?),
            "--slot" => o.slot = Some(num(&val()?)? as u8),
            "--reload" => o.reload = Some(num(&val()?)? as u8),
            "--port" => o.port = Some(num(&val()?)? as u16),
            "--keep-states" => o.keep = Some(val()?),
            "--signatures" => o.signatures = Some(val()?),
            "--steps" => o.steps = Some(num(&val()?)?),
            "--count" => o.count = Some(num(&val()?)? as usize),
            "--state" => o.states.push(val()?),
            "--all-ports" => o.all = true,
            "--gap-seconds" => o.gap_s = Some(val()?.parse().map_err(|_| "bad --gap-seconds")?),
            "--rotate-seconds" => {
                o.rotate_s = Some(val()?.parse().map_err(|_| "bad --rotate-seconds")?)
            }
            "--seconds" => o.seconds = Some(val()?.parse().map_err(|_| "bad --seconds")?),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => o.pos.push(a.clone()),
        }
    }
    if o.caves.is_empty() {
        o.caves.push(hook::DEFAULT_CAVE);
    }
    Ok(o)
}

/// Everything loaded from the ELF and the decomp's function map.
struct World {
    bytes: Vec<u8>,
    functions: Vec<Function>,
    pristine: ee_oracle::Memory,
    by_addr: BTreeMap<u32, Function>,
}

fn load_world(elf: &str, manifest: &str) -> Result<World, String> {
    let bytes = std::fs::read(elf).map_err(|e| format!("{elf}: {e}"))?;
    let m = Machine::from_elf_bytes(&bytes).map_err(|e| e.0)?;
    let text = std::fs::read_to_string(manifest).map_err(|e| format!("{manifest}: {e}"))?;
    let functions = functions_from_manifest(&text);
    let by_addr = functions.iter().map(|f| (f.addr, f.clone())).collect();
    Ok(World {
        pristine: m.mem,
        bytes,
        functions,
        by_addr,
    })
}

/// A checker set up as `port-check run` sets one up.
fn make_checker(w: &World, manifest: &str, o: &Opts) -> Result<(Checker, Vec<Port>), String> {
    let machine = Machine::from_elf_bytes(&w.bytes).map_err(|e| e.0)?;
    let sig_path = o.signatures.clone().map(PathBuf::from).unwrap_or_else(|| {
        Path::new(manifest)
            .parent()
            .unwrap_or(Path::new("."))
            .join("../build/call-pipeline/signatures.tsv")
    });
    let sigs = match std::fs::read_to_string(&sig_path) {
        Ok(t) => parse_signatures(&t).0,
        Err(e) => {
            eprintln!("signatures: none ({}: {e})", sig_path.display());
            BTreeMap::new()
        }
    };
    let graph = Graph::build(&machine.mem, &w.functions);
    let callees: BTreeMap<u32, BTreeSet<u32>> = graph
        .mapped
        .keys()
        .map(|a| (*a, graph.bodies[a].calls.clone()))
        .collect();
    let all = ports::all();
    let mut c = Checker::new(machine, sigs, callees, &all);
    c.entries = graph.mapped.keys().copied().collect();
    if let Some(s) = o.steps {
        c.max_steps = s;
    }
    Ok((c, all))
}

fn noop(
    _: &mut dyn sor_sim::guest::Guest,
    _: &[u64],
    _: &[sor_ps2::Ps2F32],
) -> (u64, sor_ps2::Ps2F32) {
    (0, sor_ps2::Ps2F32::ZERO)
}

fn port_for(all: &[Port], w: &World, func: u32) -> Port {
    all.iter()
        .find(|p| p.addr == func)
        .cloned()
        .unwrap_or_else(|| {
            let name = w
                .by_addr
                .get(&func)
                .map_or("unported".into(), |f| f.symbol.clone());
            Port::new(func, String::leak(name), noop)
        })
}

fn target_addrs(o: &Opts) -> Result<Vec<u32>, String> {
    let mut v: Vec<u32> = o.only.clone();
    for path in &o.targets {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        for l in t.lines() {
            let l = l.split('#').next().unwrap_or("").trim();
            if let Some(tok) = l.split(|c: char| c.is_whitespace() || c == ',').next() {
                if let Ok(a) = num(tok) {
                    v.push(a as u32);
                }
            }
        }
    }
    for path in &o.from_tsv {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        for l in t.lines().skip(1) {
            let cols: Vec<&str> = l.split('\t').collect();
            // status is column 8 (later columns may follow)
            if cols.get(7) == Some(&"inconclusive") {
                v.push(num(cols[0])? as u32);
            }
        }
    }
    let mut seen = BTreeSet::new();
    v.retain(|a| seen.insert(*a));
    if v.is_empty() && !o.all {
        return Err("no targets: give --only, --targets or --from-tsv".into());
    }
    Ok(v)
}

/// Hookable targets (entry sites), and the reasons the rest are not.
fn resolve_targets(w: &World, plan: &Plan, addrs: &[u32]) -> (Vec<Target>, Vec<String>) {
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for &a in addrs {
        let Some(f) = w.by_addr.get(&a) else {
            bad.push(format!("{a:#08x}  not a function in the map"));
            continue;
        };
        if plan.in_cave(a) || plan.caves.iter().any(|&(b, n)| a < b + n && b < a + f.size) {
            bad.push(format!("{a:#08x} {}  overlaps the cave", f.symbol));
            continue;
        }
        match hook::check_site(&w.pristine, f.addr, f.size, f.addr) {
            Ok(orig) => ok.push(Target {
                func: a,
                name: f.symbol.clone(),
                site: a,
                orig,
            }),
            Err(e) => bad.push(format!("{a:#08x} {}  {e}", f.symbol)),
        }
    }
    (ok, bad)
}

fn cmd_plan(o: &Opts) -> Result<(), String> {
    let [elf, manifest] = two(&o.pos)?;
    let w = load_world(elf, manifest)?;
    let plan = Plan::new(&o.caves)?;
    let (ok, bad) = resolve_targets(&w, &plan, &target_addrs(o)?);
    println!(
        "mailbox {:#x}, save routine {:#x} ({} words), {} hooks per batch",
        plan.mailbox,
        plan.s_addr,
        plan.s_code.len(),
        plan.slots.len()
    );
    println!(
        "{} targets hookable, {} not; {} batches",
        ok.len(),
        bad.len(),
        ok.len().div_ceil(plan.slots.len().max(1))
    );
    for b in &bad {
        println!("  skip {b}");
    }
    match frames::frame_site(&w.pristine) {
        Ok(_) => println!(
            "frame site {:#x} in main_loop: hookable",
            frames::FRAME_SITE
        ),
        Err(e) => println!("frame site {:#x}: {e}", frames::FRAME_SITE),
    }
    Ok(())
}

fn two(pos: &[String]) -> Result<[&str; 2], String> {
    match pos {
        [a, b] => Ok([a, b]),
        _ => Err("expected <ELF> <retail-functions.json>".into()),
    }
}

/// Turn one captured hit into a case file.
fn write_case(
    checker: &mut Checker,
    port: &Port,
    entry: &Entry<'_>,
    out: &Path,
    stem: &str,
) -> Result<String, String> {
    let x = captured::extract(checker, port, entry)?;
    let dir = session::case_dir(out, port.addr);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{stem}.sorcase"));
    std::fs::write(&path, x.case.to_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
    let v = match &x.verdict {
        Some(Verdict::Pass) => "port matches".to_string(),
        Some(Verdict::Fail(d)) => format!("PORT DIFFERS: {}", d.first().map_or("", |s| s)),
        Some(Verdict::Trap(t)) => format!("original trapped: {t}"),
        None => "no signature".into(),
    };
    Ok(format!(
        "{:#08x} {:<32} {} ({} pages read, {} KB kept): {v}",
        port.addr,
        port.name,
        path.display(),
        x.pages_read,
        x.case.memory_bytes() / 1024
    ))
}

fn stamp() -> String {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    format!("{t}")
}

fn cmd_capture(o: &Opts) -> Result<(), String> {
    let [elf, manifest] = two(&o.pos)?;
    let w = load_world(elf, manifest)?;
    let plan = Plan::new(&o.caves)?;
    let (targets, bad) = resolve_targets(&w, &plan, &target_addrs(o)?);
    for b in &bad {
        eprintln!("skip {b}");
    }
    let (mut checker, all) = make_checker(&w, manifest, o)?;
    let ports: BTreeMap<u32, Port> = targets
        .iter()
        .map(|t| (t.func, port_for(&all, &w, t.func)))
        .collect();
    let sstates = o
        .sstates
        .clone()
        .ok_or("--sstates <PCSX2 sstates folder> is required")?;
    let out = PathBuf::from(o.out.clone().unwrap_or_else(|| "captures/inputs".into()));
    let keep = o.keep.clone().map(PathBuf::from);
    if let Some(k) = &keep {
        std::fs::create_dir_all(k).map_err(|e| format!("{}: {e}", k.display()))?;
    }
    let opts = Options {
        per_target: o.per.unwrap_or(8),
        batch_time: Duration::from_secs_f64(o.batch.unwrap_or(60.0)),
        min_gap: Duration::from_millis(o.gap.unwrap_or(250)),
        slot: o.slot.unwrap_or(77),
        reload: o.reload,
        ..Options::default()
    };
    let mut p = Pine::connect(o.port.unwrap_or(pine::DEFAULT_PORT))?;
    let mut states = StateDir(PathBuf::from(sstates));
    let session_id = stamp();
    println!(
        "{} targets, {} per batch; capturing up to {} hits each",
        targets.len(),
        plan.slots.len(),
        opts.per_target
    );
    let mut sink = |c: Captured<'_>| -> Result<String, String> {
        let stem = format!("{session_id}_{:03}", c.n);
        if let Some(k) = &keep {
            let base = k.join(format!("{:06x}_{stem}", c.target.func));
            std::fs::copy(&c.state_file, base.with_extension("p2s"))
                .map_err(|e| format!("keeping state: {e}"))?;
            std::fs::write(base.with_extension("hit"), session::sidecar(&c, &plan))
                .map_err(|e| format!("keeping state: {e}"))?;
        }
        let entry = Entry {
            ram: &c.ram,
            spr: &c.spr,
            gpr: c.hit.gpr,
            fpr: c.hit.fpr,
            source: format!(
                "PCSX2 hit {} of {}, session {session_id}",
                c.n, c.target.name
            ),
        };
        write_case(&mut checker, &ports[&c.target.func], &entry, &out, &stem)
    };
    let tally = session::run(
        &mut p,
        &mut states,
        &w.pristine,
        &plan,
        &targets,
        &opts,
        &mut sink,
        &mut |l| println!("{l}"),
    )?;
    let reached = tally.hits.len();
    let never: Vec<&Target> = targets
        .iter()
        .filter(|t| !tally.hits.contains_key(&t.func))
        .collect();
    println!(
        "done: {} of {} targets reached, {} cases written to {}",
        reached,
        targets.len(),
        tally.captured.values().sum::<usize>(),
        out.display()
    );
    if !never.is_empty() {
        println!("never reached from this state ({}):", never.len());
        for t in never.iter().take(50) {
            println!("  {:#08x} {}", t.func, t.name);
        }
    }
    Ok(())
}

/// Connect to PINE, trying for up to `wait`.
fn connect_within(port: u16, wait: Duration) -> Result<Pine<std::net::TcpStream>, String> {
    let start = std::time::Instant::now();
    loop {
        match Pine::connect(port) {
            Ok(p) => return Ok(p),
            Err(e) if start.elapsed() >= wait => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_secs(1)),
        }
    }
}

fn cmd_play(o: &Opts) -> Result<(), String> {
    let [elf, manifest] = two(&o.pos)?;
    let w = load_world(elf, manifest)?;
    let plan = Plan::new(&o.caves)?;
    let (targets, bad) = resolve_targets(&w, &plan, &target_addrs(o)?);
    let (mut checker, all) = make_checker(&w, manifest, o)?;
    let ports: BTreeMap<u32, Port> = targets
        .iter()
        .map(|t| (t.func, port_for(&all, &w, t.func)))
        .collect();
    let sstates = o
        .sstates
        .clone()
        .ok_or("--sstates <PCSX2 sstates folder> is required")?;
    let out = PathBuf::from(o.out.clone().unwrap_or_else(|| "captures/inputs".into()));
    // Inputs already kept, so a repeat is not kept twice.
    let mut keys: BTreeMap<u32, BTreeSet<u64>> = BTreeMap::new();
    if out.is_dir() {
        for (func, cases) in captured::load_dir(&out)? {
            keys.entry(func)
                .or_default()
                .extend(cases.iter().map(|(_, c)| captured::input_key(c)));
        }
    }
    let have: BTreeMap<u32, usize> = keys.iter().map(|(f, k)| (*f, k.len())).collect();
    let opts = PlayOptions {
        per_target: o.per.unwrap_or(5),
        global_gap: Duration::from_secs_f64(o.gap_s.unwrap_or(4.0)),
        target_gap: Duration::from_secs_f64(o.gap_s.unwrap_or(4.0) * 2.5),
        rotate_after: Duration::from_secs_f64(o.rotate_s.unwrap_or(180.0)),
        slot: o.slot.unwrap_or(77),
        max_time: o.seconds.map(Duration::from_secs_f64),
        ..PlayOptions::default()
    };
    let wanted = targets
        .iter()
        .filter(|t| have.get(&t.func).copied().unwrap_or(0) < opts.per_target)
        .count();
    println!(
        "{} functions to record ({} already have {} cases; {} cannot be hooked)",
        wanted,
        targets.len() - wanted,
        opts.per_target,
        bad.len()
    );
    let port = o.port.unwrap_or(pine::DEFAULT_PORT);
    let mut states = StateDir(PathBuf::from(sstates));
    let session_id = stamp();
    let mut seq = 0usize;
    let mut sink = |c: Captured<'_>| -> Result<Outcome, String> {
        let port = &ports[&c.target.func];
        let entry = Entry {
            ram: &c.ram,
            spr: &c.spr,
            gpr: c.hit.gpr,
            fpr: c.hit.fpr,
            source: format!("PCSX2 play session {session_id}, {}", c.target.name),
        };
        let x = captured::extract(&mut checker, port, &entry)?;
        if !keys
            .entry(port.addr)
            .or_default()
            .insert(captured::input_key(&x.case))
        {
            return Ok(Outcome::Duplicate);
        }
        seq += 1;
        let dir = session::case_dir(&out, port.addr);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(format!("{session_id}_{seq:04}.sorcase"));
        std::fs::write(&path, x.case.to_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        let v = match &x.verdict {
            Some(Verdict::Pass) => "port matches".to_string(),
            Some(Verdict::Fail(d)) => format!("PORT DIFFERS: {}", d.first().map_or("", |s| s)),
            Some(Verdict::Trap(t)) => format!("original trapped: {t}"),
            None => "no signature".into(),
        };
        Ok(Outcome::New(format!(
            "{:#08x} {}: {v}",
            port.addr, port.name
        )))
    };
    let mut log = |l: &str| println!("{} {l}", clock());
    let mut total = PlayTally::default();
    let mut have = have;
    let mut first = true;
    loop {
        let wait = Duration::from_secs(if first { 300 } else { 20 });
        let mut p = match connect_within(port, wait) {
            Ok(p) => p,
            Err(e) if first => return Err(e),
            Err(_) => break,
        };
        if first {
            log("connected to PCSX2");
        }
        first = false;
        let t = play::run_play(
            &mut p,
            &mut states,
            &w.pristine,
            &plan,
            &targets,
            &have,
            &opts,
            &mut sink,
            &mut log,
        )?;
        log(&format!("stopped: {}", t.ended));
        for (f, n) in &t.new {
            *have.entry(*f).or_default() += n;
            *total.new.entry(*f).or_default() += n;
        }
        for (f, n) in &t.hits {
            *total.hits.entry(*f).or_default() += n;
        }
        total.duplicates += t.duplicates;
        total.failed_saves += t.failed_saves;
        if !t.ended.starts_with("PCSX2 stopped answering") {
            break;
        }
    }
    states.clear(opts.slot).ok();
    let complete = targets
        .iter()
        .filter(|t| have.get(&t.func).copied().unwrap_or(0) >= opts.per_target)
        .count();
    let summary = format!(
        "session {session_id}: {} new cases for {} functions ({} repeats not kept, {} saves failed); {} of {} functions now have {} cases; {} were called at least once\n",
        total.new.values().sum::<usize>(),
        total.new.len(),
        total.duplicates,
        total.failed_saves,
        complete,
        targets.len(),
        opts.per_target,
        total.hits.len()
    );
    print!("{summary}");
    if let Some(parent) = out.parent() {
        let log_path = parent.join("play-sessions.log");
        let mut prev = std::fs::read_to_string(&log_path).unwrap_or_default();
        prev.push_str(&summary);
        std::fs::write(&log_path, prev).ok();
    }
    Ok(())
}

/// Local wall-clock time as HH:MM:SS (UTC offset unknown here: the
/// launcher prints local times; this is for ordering lines).
fn clock() -> String {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!(
        "[{:02}:{:02}:{:02} UTC]",
        (t / 3600) % 24,
        (t / 60) % 60,
        t % 60
    )
}

fn cmd_frames(o: &Opts) -> Result<(), String> {
    let [elf, manifest] = two(&o.pos)?;
    let w = load_world(elf, manifest)?;
    let plan = Plan::new(&o.caves)?;
    let orig = frames::frame_site(&w.pristine)?;
    let target = Target {
        func: frames::MAIN_LOOP.0,
        name: "main_loop frame top".into(),
        site: frames::FRAME_SITE,
        orig,
    };
    let count = o.count.ok_or("--count <frames> is required")?;
    let sstates = o
        .sstates
        .clone()
        .ok_or("--sstates <PCSX2 sstates folder> is required")?;
    let out =
        PathBuf::from(o.out.clone().unwrap_or_else(|| "captures/frames".into())).join(stamp());
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let opts = Options {
        per_target: count,
        batch_time: Duration::from_secs(3600),
        min_gap: Duration::ZERO,
        slot: o.slot.unwrap_or(77),
        reload: None,
        ..Options::default()
    };
    let mut p = Pine::connect(o.port.unwrap_or(pine::DEFAULT_PORT))?;
    let mut states = StateDir(PathBuf::from(sstates));
    let mut sink = |c: Captured<'_>| -> Result<String, String> {
        let base = out.join(format!("frame_{:05}", c.n));
        std::fs::copy(&c.state_file, base.with_extension("p2s")).map_err(|e| e.to_string())?;
        std::fs::write(base.with_extension("hit"), session::sidecar(&c, &plan))
            .map_err(|e| e.to_string())?;
        Ok(format!("frame {} saved ({})", c.n, base.display()))
    };
    session::run(
        &mut p,
        &mut states,
        &w.pristine,
        &plan,
        &[target],
        &opts,
        &mut sink,
        &mut |l| println!("{l}"),
    )?;
    println!("frames in {}", out.display());
    Ok(())
}

/// RAM of a kept state with its hooks taken out, using its sidecar.
fn kept_ram(w: &World, p2s: &Path) -> Result<(Vec<u8>, Vec<u8>, session::Sidecar), String> {
    let side = std::fs::read_to_string(p2s.with_extension("hit"))
        .map_err(|e| format!("{}: {e}", p2s.with_extension("hit").display()))?;
    let side = session::parse_sidecar(&side)?;
    let (mut ram, spr) = SaveState::open(p2s)?.ee_ram()?;
    let plan = Plan::new(&side.caves)?;
    hook::unpatch(&mut ram, &w.pristine, &plan, &side.patched);
    Ok((ram, spr, side))
}

fn cmd_extract(o: &Opts) -> Result<(), String> {
    let (elf, manifest, dir) = match o.pos.as_slice() {
        [a, b, c] => (a.as_str(), b.as_str(), c.as_str()),
        _ => {
            return Err("usage: ee-capture extract <ELF> <functions.json> <kept-states-dir>".into())
        }
    };
    let w = load_world(elf, manifest)?;
    let (mut checker, all) = make_checker(&w, manifest, o)?;
    let out = PathBuf::from(o.out.clone().unwrap_or_else(|| "captures/inputs".into()));
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{dir}: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "p2s"))
        .collect();
    files.sort();
    for f in files {
        let r = kept_ram(&w, &f).and_then(|(ram, spr, side)| {
            let port = port_for(&all, &w, side.func);
            let entry = Entry {
                ram: &ram,
                spr: &spr,
                gpr: side.gpr,
                fpr: side.fpr,
                source: format!("kept state {}", f.display()),
            };
            let stem = f
                .file_stem()
                .map_or("case".into(), |s| s.to_string_lossy().into_owned());
            write_case(&mut checker, &port, &entry, &out, &stem)
        });
        match r {
            Ok(l) => println!("{l}"),
            Err(e) => println!("{}: {e}", f.display()),
        }
    }
    Ok(())
}

/// Cases from `sor-boot` call recordings (`SOR_RECORD`): each `.raw`
/// holds a call's arguments and all of main RAM and the scratchpad as the
/// recompiled game had them at the call.
/// Where `raw` puts recorded frame windows: above the stack arguments at
/// `0x01ff_f000`, in the top of RAM the recompiled game leaves unused.
const FRAME_COPY_BASE: u32 = 0x01ff_f400;
const FRAME_COPY_END: u32 = 0x0200_0000;

fn cmd_raw(o: &Opts) -> Result<(), String> {
    let (elf, manifest, dir) = match o.pos.as_slice() {
        [a, b, c] => (a.as_str(), b.as_str(), c.as_str()),
        _ => return Err("usage: ee-capture raw <ELF> <functions.json> <recordings-dir>".into()),
    };
    let w = load_world(elf, manifest)?;
    let (mut checker, all) = make_checker(&w, manifest, o)?;
    let out = PathBuf::from(o.out.clone().unwrap_or_else(|| "captures/inputs".into()));
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{dir}: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "raw"))
        .collect();
    files.sort();
    for f in files {
        let r = (|| -> Result<String, String> {
            let b = std::fs::read(&f).map_err(|e| e.to_string())?;
            if b.get(..8) != Some(b"SORRAW1\0") {
                return Err("not a recording".into());
            }
            let mut i = 8;
            let u32_at = |i: &mut usize| -> Result<u32, String> {
                let v = b.get(*i..*i + 4).ok_or("short file")?;
                *i += 4;
                Ok(u32::from_le_bytes(v.try_into().unwrap()))
            };
            let func = u32_at(&mut i)?;
            let n_int = u32_at(&mut i)? as usize;
            let mut ints = Vec::new();
            for _ in 0..n_int {
                let v = b.get(i..i + 8).ok_or("short file")?;
                ints.push(u64::from_le_bytes(v.try_into().unwrap()));
                i += 8;
            }
            let n_f = u32_at(&mut i)? as usize;
            let mut floats = Vec::new();
            for _ in 0..n_f {
                floats.push(u32_at(&mut i)?);
            }
            let n_ram = u32_at(&mut i)? as usize;
            let mut ram = b.get(i..i + n_ram).ok_or("short file")?.to_vec();
            i += n_ram;
            let n_spr = u32_at(&mut i)? as usize;
            let spr = b.get(i..i + n_spr).ok_or("short file")?.to_vec();
            i += n_spr;
            // Frame windows: the caller's address-taken locals that integer
            // arguments point at. They live outside main RAM in the
            // recompiled game, so they move into the free top of RAM and
            // the arguments follow them.
            if b.get(i..i + 4) == Some(b"FRM1") {
                i += 4;
                let n = u32_at(&mut i)?;
                let mut at = FRAME_COPY_BASE;
                for _ in 0..n {
                    let a = u32_at(&mut i)?;
                    let len = u32_at(&mut i)?;
                    let d = b.get(i..i + len as usize).ok_or("short file")?;
                    i += len as usize;
                    if at + len > FRAME_COPY_END {
                        return Err("frame windows do not fit".into());
                    }
                    ram[at as usize..(at + len) as usize].copy_from_slice(d);
                    for v in ints.iter_mut() {
                        let p = *v as u32;
                        if (a..a + len).contains(&p) {
                            *v = u64::from(at + (p - a));
                        }
                    }
                    at = (at + len + 15) & !15;
                }
            }
            // Stack arguments go just under the top of RAM, where the
            // recompiled game keeps nothing (its frames live elsewhere).
            const SP: u32 = 0x01ff_f000;
            let mut gpr = [0u128; 32];
            for (k, v) in ints.iter().enumerate() {
                match ee_oracle::hle::INT_ARG_REGS.get(k) {
                    Some(&r) => gpr[r] = u128::from(*v),
                    None => {
                        let a = (SP + 8 * (k - 8) as u32) as usize;
                        ram[a..a + 8].copy_from_slice(&v.to_le_bytes());
                    }
                }
            }
            gpr[29] = u128::from(SP);
            let mut fpr = [0u32; 32];
            for (k, v) in floats.iter().take(8).enumerate() {
                fpr[12 + k] = *v;
            }
            let port = port_for(&all, &w, func);
            let entry = Entry {
                ram: &ram,
                spr: &spr,
                gpr,
                fpr,
                source: format!("sor-boot recording {}", f.display()),
            };
            let stem = f
                .file_stem()
                .map_or("case".into(), |s| s.to_string_lossy().into_owned());
            write_case(&mut checker, &port, &entry, &out, &stem)
        })();
        match r {
            Ok(l) => println!("{l}"),
            Err(e) => println!("{}: {e}", f.display()),
        }
    }
    Ok(())
}

fn cmd_frame_diff(o: &Opts) -> Result<(), String> {
    let (elf, a, b) = match o.pos.as_slice() {
        [e, a, b] => (e.as_str(), a.as_str(), b.as_str()),
        _ => return Err("usage: ee-capture frame-diff <ELF> <a.p2s> <b.p2s>".into()),
    };
    let bytes = std::fs::read(elf).map_err(|e| format!("{elf}: {e}"))?;
    let m = Machine::from_elf_bytes(&bytes).map_err(|e| e.0)?;
    let w = World {
        bytes: Vec::new(),
        functions: Vec::new(),
        pristine: m.mem,
        by_addr: BTreeMap::new(),
    };
    let load = |p: &str| -> Result<(Vec<u8>, Vec<u8>), String> {
        let p = Path::new(p);
        if p.with_extension("hit").exists() {
            kept_ram(&w, p).map(|(r, s, _)| (r, s))
        } else {
            SaveState::open(p)?.ee_ram()
        }
    };
    let (ra, sa) = load(a)?;
    let (rb, sb) = load(b)?;
    println!("main RAM:");
    for l in frames::summarize(&frames::diff(&ra, &rb, 16)) {
        println!("{l}");
    }
    println!("scratchpad:");
    for l in frames::summarize(&frames::diff(&sa, &sb, 16)) {
        println!("{l}");
    }
    Ok(())
}

fn cmd_snapshot(o: &Opts) -> Result<(), String> {
    let [elf, manifest] = two(&o.pos)?;
    let w = load_world(elf, manifest)?;
    let (mut checker, all) = make_checker(&w, manifest, o)?;
    let mut targets = target_addrs(o)?;
    if o.all {
        targets.extend(all.iter().map(|p| p.addr));
        let mut seen = BTreeSet::new();
        targets.retain(|a| seen.insert(*a));
    }
    if o.states.is_empty() {
        return Err("give at least one --state <file.p2s>".into());
    }
    let out = PathBuf::from(o.out.clone().unwrap_or_else(|| "captures/inputs".into()));
    let per = o.per.unwrap_or(8);
    let sites = ee_capture::consts::call_sites(&w.pristine, &w.functions);
    let mut states = Vec::new();
    for s in &o.states {
        let (ram, spr) = SaveState::open(Path::new(s))?.ee_ram()?;
        let tag = Path::new(s)
            .file_name()
            .map_or(s.clone(), |n| n.to_string_lossy().into_owned());
        states.push((tag, ram, spr));
    }
    let gp = Machine::from_elf_bytes(&w.bytes).map_err(|e| e.0)?.gp;
    let (mut funcs, mut cases, mut pass, mut fail, mut trap) = (0, 0, 0, 0, 0);
    for &a in &targets {
        let port = port_for(&all, &w, a);
        let Some(sig) = checker.signature(&port) else {
            continue;
        };
        if sig.args.iter().any(|x| x.is_float()) || sig.args.len() > 4 {
            continue;
        }
        let n = sig.args.len();
        let mut tuples: Vec<(u32, [u32; 4])> = Vec::new();
        for &(caller, site) in sites.get(&a).map_or(&[][..], |v| v) {
            let Some(f) = w.by_addr.get(&caller) else {
                continue;
            };
            let c = ee_capture::consts::const_args(&w.pristine, f, site);
            if c[..n].iter().all(Option::is_some) {
                let v = c.map(|x| x.unwrap_or(0));
                if !tuples.iter().any(|t| t.1[..n] == v[..n]) {
                    tuples.push((site, v));
                }
            }
        }
        if tuples.is_empty() {
            continue;
        }
        funcs += 1;
        let mut k = 0;
        'outer: for (tag, ram, spr) in &states {
            for (site, v) in &tuples {
                if k >= per {
                    break 'outer;
                }
                let mut gpr = [0u128; 32];
                for (i, &x) in v.iter().enumerate() {
                    gpr[4 + i] = u128::from(x as i32 as i64 as u64);
                }
                gpr[28] = u128::from(gp);
                gpr[29] = u128::from(ee_oracle::STACK_TOP);
                gpr[31] = u128::from(site + 8);
                let entry = Entry {
                    ram,
                    spr,
                    gpr,
                    fpr: [0; 32],
                    source: format!(
                        "save state {tag}, constant arguments from the call at {site:#x}"
                    ),
                };
                let stem = format!("snap_{}_{site:06x}", tag.replace([' ', '(', ')'], "_"));
                match write_case(&mut checker, &port, &entry, &out, &stem) {
                    Ok(l) => {
                        cases += 1;
                        if l.ends_with("port matches") {
                            pass += 1;
                        } else if l.contains("PORT DIFFERS") {
                            fail += 1;
                        } else {
                            trap += 1;
                        }
                        println!("{l}");
                    }
                    Err(e) => println!("{a:#08x}: {e}"),
                }
                k += 1;
            }
        }
    }
    println!(
        "snapshot: {funcs} functions with constant-argument call sites, {cases} cases: {pass} match, {fail} differ, {trap} trap or unchecked"
    );
    Ok(())
}

fn cmd_state(o: &Opts) -> Result<(), String> {
    for p in &o.pos {
        let s = SaveState::open(Path::new(p))?;
        println!("{p}");
        for e in &s.entries {
            println!(
                "  {:<36} method {:>2}  {:>10} -> {:>10}",
                e.name, e.method, e.compressed, e.size
            );
        }
        let (ram, spr) = s.ee_ram()?;
        let nonzero = ram
            .chunks(4096)
            .filter(|c| c.iter().any(|&b| b != 0))
            .count();
        println!(
            "  EE RAM {} MB ({nonzero} non-zero 4 KB pages), scratchpad {} KB",
            ram.len() >> 20,
            spr.len() >> 10
        );
    }
    Ok(())
}

fn cmd_show(o: &Opts) -> Result<(), String> {
    for p in &o.pos {
        let b = std::fs::read(p).map_err(|e| format!("{p}: {e}"))?;
        let c = CapturedCase::from_bytes(&b).map_err(|e| format!("{p}: {e}"))?;
        println!("{p}");
        println!(
            "  function {:#08x}, entry sp {:#x}, ra {:#x}",
            c.func, c.entry_sp, c.entry_ra
        );
        println!("  source   {}", c.source);
        println!("  ints     {:#x?}", c.ints);
        println!("  floats   {:08x?}", c.floats);
        for (a, b) in &c.regions {
            println!("  memory   {a:#09x} +{:#x}", b.len());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    // Ports run on this thread under catch_unwind; their faults come back
    // as verdicts. Print a panic only when it is not the guest's stop.
    std::panic::set_hook(Box::new(|info| {
        if !info.payload().is::<port_check::guest::Stop>() {
            eprintln!("panic: {info}");
        }
    }));
    let args: Vec<String> = std::env::args().collect();
    let Some(cmd) = args.get(1) else {
        eprintln!("usage: ee-capture plan|capture|play|frames|extract|frame-diff|show ... (see the source header or README)");
        return ExitCode::from(2);
    };
    let r = parse(&args[2..]).and_then(|o| match cmd.as_str() {
        "plan" => cmd_plan(&o),
        "capture" => cmd_capture(&o),
        "play" => cmd_play(&o),
        "frames" => cmd_frames(&o),
        "extract" => cmd_extract(&o),
        "raw" => cmd_raw(&o),
        "frame-diff" => cmd_frame_diff(&o),
        "show" => cmd_show(&o),
        "state" => cmd_state(&o),
        "snapshot" => cmd_snapshot(&o),
        _ => Err(format!("unknown command {cmd}")),
    });
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
