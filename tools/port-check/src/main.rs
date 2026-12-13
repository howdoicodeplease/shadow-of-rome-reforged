//! ```text
//! port-check list
//! port-check run <ELF> <retail-functions.json> [options]
//!     --signatures <tsv>  decomp signatures (default: next to the function
//!                         map, ../build/call-pipeline/signatures.tsv)
//!     --cases <n>         cases per function (default 1000)
//!     --seed <n>          input seed
//!     --only <addr>       check only this port (repeatable)
//!     --case <n>          run only case n and print it (with --only)
//!     --steps <n>         oracle step limit per case, and the port's load/store/call budget (default 200,000)
//!     --out <file>        write the report (e.g. PORT_STATUS.md)
//!     --tsv <file>        write results as tab-separated values
//!     --next <n>          unported leaf functions to list (default 25)
//!     --jobs <n>          worker threads (default: all cores)
//!     --hints <tsv>       tools/vcall hints (vcall-hints.tsv): build the
//!                         objects a function calls through
//!     --probe             run only the originals of every function in the
//!                         map, ported or not, and report how often each
//!                         runs to the end on generated inputs (with
//!                         --cases, default 32 here)
//!     --infer             for each port whose original traps, guess which
//!                         argument members are pointers from where it
//!                         faults, and write port_sigs lines for the
//!                         guesses that help to --out (or stdout); cases
//!                         per try with --cases (default 64 here)
//!     --declared <file>   port_sigs lines (`(0xaddr, "decl"),`, as
//!                         --infer writes them) that replace the declared
//!                         signature of those ports for this run
//!     --captures <dir>    also run the real inputs tools/ee-capture took
//!                         from the game (<dir>/<addr>/*.sorcase); a port
//!                         inconclusive on generated inputs is verified
//!                         when enough captured cases pass and none fails
//!     --captured-min <n>  captured passes with distinct inputs that takes (default 5)
//!     --no-defaults       do not pick up the tracker's default inputs. Without
//!                         this, a run uses --hints docs/porting/vcall-hints.tsv,
//!                         --declared docs/porting/structgen-sigs.rs and
//!                         --base-ram captures/base-ram/14ec60_001.ram (under
//!                         --workspace) when the option is not given and the
//!                         file exists; a missing base RAM leaves the ports
//!                         declared state{ram} inconclusive
//!     --base-ram <file>   RAM image (from `structgen ram <state.p2s>`) that
//!                         ports declared `state{ram}` start every case from
//!
//! port-check triage <ELF> <retail-functions.json> [options]
//!     Shrinks each mismatching port's first failing case to a minimal one,
//!     traces both sides and writes where they first part (original pc,
//!     instruction, source line; the port's Rust line). Takes the options
//!     above (--only, --case, --cases, --seed, --steps, --signatures,
//!     --hints, --jobs), and:
//!     --from-tsv <file>   triage the MISMATCH rows of an earlier --tsv
//!     --out-dir <dir>     one <addr>.md per port plus TRIAGE.md (default triage/)
//!     --shrink-runs <n>   case runs the shrinker may spend per port (default 3000)
//!     --workspace <dir>   workspace root, to quote the port's Rust lines (default .)
//! ```
//! Exits with status 1 when any port mismatches.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

use ee_oracle::graph::{functions_from_manifest, Class, Function, Graph};
use ee_oracle::Machine;
use port_check::check::{describe_case, Checker, PortResult, Status};
use port_check::hints::parse_hints;
use port_check::infer::{infer, Inference};
use port_check::inputs::generate;
use port_check::report::{self, Totals};
use port_check::sig::parse_signatures;
use port_check::{ports, Port};

fn num(s: &str) -> Result<u64, String> {
    let r = match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16),
        None => s.parse(),
    };
    r.map_err(|_| format!("not a number: {s}"))
}

struct Opts {
    elf: String,
    manifest: String,
    signatures: Option<String>,
    cases: u64,
    seed: Option<u64>,
    only: Vec<u32>,
    case: Option<u64>,
    steps: Option<u64>,
    out: Option<String>,
    tsv: Option<String>,
    next: usize,
    jobs: usize,
    hints: Option<String>,
    probe: bool,
    infer: bool,
    declared: Option<String>,
    from_tsv: Option<String>,
    out_dir: String,
    shrink_runs: usize,
    workspace: String,
    captures: Option<String>,
    captured_min: u64,
    base_ram: Option<String>,
    no_defaults: bool,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut pos = Vec::new();
    let mut o = Opts {
        elf: String::new(),
        manifest: String::new(),
        signatures: None,
        cases: 1000,
        seed: None,
        only: Vec::new(),
        case: None,
        steps: None,
        out: None,
        tsv: None,
        next: 25,
        jobs: std::thread::available_parallelism().map_or(1, |n| n.get()),
        hints: None,
        probe: false,
        infer: false,
        declared: None,
        from_tsv: None,
        out_dir: "triage".into(),
        shrink_runs: 3000,
        workspace: ".".into(),
        captures: None,
        captured_min: port_check::captured::DEFAULT_MIN_PASSES,
        base_ram: None,
        no_defaults: false,
    };
    let mut cases_given = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--signatures" => o.signatures = Some(val()?),
            "--cases" => {
                o.cases = num(&val()?)?;
                cases_given = true;
            }
            "--hints" => o.hints = Some(val()?),
            "--probe" => o.probe = true,
            "--infer" => o.infer = true,
            "--declared" => o.declared = Some(val()?),
            "--seed" => o.seed = Some(num(&val()?)?),
            "--only" => o.only.push(num(&val()?)? as u32),
            "--case" => o.case = Some(num(&val()?)?),
            "--steps" => o.steps = Some(num(&val()?)?),
            "--out" => o.out = Some(val()?),
            "--tsv" => o.tsv = Some(val()?),
            "--next" => o.next = num(&val()?)? as usize,
            "--jobs" => o.jobs = (num(&val()?)? as usize).max(1),
            "--from-tsv" => o.from_tsv = Some(val()?),
            "--out-dir" => o.out_dir = val()?,
            "--shrink-runs" => o.shrink_runs = num(&val()?)? as usize,
            "--workspace" => o.workspace = val()?,
            "--captures" => o.captures = Some(val()?),
            "--captured-min" => o.captured_min = num(&val()?)?,
            "--base-ram" => o.base_ram = Some(val()?),
            "--no-defaults" => o.no_defaults = true,
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => pos.push(a.clone()),
        }
    }
    let [elf, manifest] = <[String; 2]>::try_from(pos)
        .map_err(|_| "usage: port-check run|triage <ELF> <retail-functions.json> [options]")?;
    o.elf = elf;
    o.manifest = manifest;
    if o.probe && !cases_given {
        o.cases = 32;
    }
    if o.infer && !cases_given {
        o.cases = 64;
    }
    Ok(o)
}

fn default_signatures(manifest: &str) -> PathBuf {
    let dir = Path::new(manifest).parent().unwrap_or(Path::new("."));
    dir.join("..")
        .join("build")
        .join("call-pipeline")
        .join("signatures.tsv")
}

fn cmd_list() {
    for p in ports::all() {
        println!(
            "{:#08x}  {:<28} {:<9} {}",
            p.addr,
            p.name,
            p.source.label(),
            if p.sig.is_some() {
                "declared"
            } else {
                "signatures.tsv"
            }
        );
    }
}

/// The official tracker's inputs, relative to `--workspace`: used when
/// the option is not given and the file exists.
const DEFAULT_HINTS: &str = "docs/porting/vcall-hints.tsv";
const DEFAULT_DECLARED: &str = "docs/porting/structgen-sigs.rs";
/// Save-state memory (git-ignored: players make their own).
const DEFAULT_BASE_RAM: &str = "captures/base-ram/14ec60_001.ram";

/// Fill in the default inputs, and describe what the run uses.
fn apply_defaults(o: &mut Opts) -> Vec<String> {
    let ws = Path::new(&o.workspace);
    let mut notes = Vec::new();
    let mut pick = |slot: &mut Option<String>, rel: &str, what: &str| {
        if slot.is_none() && !o.no_defaults {
            let p = if ws == Path::new(".") {
                PathBuf::from(rel)
            } else {
                ws.join(rel)
            };
            if p.is_file() {
                *slot = Some(p.to_string_lossy().into_owned());
            } else {
                notes.push(format!("{what}: none (`{rel}` not found)"));
                return;
            }
        }
        match slot {
            Some(p) => notes.push(format!("{what}: `{p}`")),
            None => notes.push(format!("{what}: none")),
        }
    };
    pick(&mut o.hints, DEFAULT_HINTS, "vcall hints");
    pick(&mut o.declared, DEFAULT_DECLARED, "declared signatures");
    pick(&mut o.base_ram, DEFAULT_BASE_RAM, "base RAM");
    notes
}

fn cmd_run(mut o: Opts) -> Result<bool, String> {
    let inputs = apply_defaults(&mut o);
    for l in &inputs {
        eprintln!("{l}");
    }
    let bytes = std::fs::read(&o.elf).map_err(|e| format!("{}: {e}", o.elf))?;
    let machine = Machine::from_elf_bytes(&bytes).map_err(|e| e.0)?;
    let manifest =
        std::fs::read_to_string(&o.manifest).map_err(|e| format!("{}: {e}", o.manifest))?;
    let functions = functions_from_manifest(&manifest);
    let sig_path = o
        .signatures
        .clone()
        .map(PathBuf::from)
        .unwrap_or_else(|| default_signatures(&o.manifest));
    let sigs = match std::fs::read_to_string(&sig_path) {
        Ok(t) => {
            let (s, skipped) = parse_signatures(&t);
            eprintln!(
                "signatures: {} from {} ({skipped} lines skipped)",
                s.len(),
                sig_path.display()
            );
            s
        }
        Err(e) => {
            eprintln!(
                "signatures: none ({}: {e}); only declared signatures are used",
                sig_path.display()
            );
            BTreeMap::new()
        }
    };
    let graph = Graph::build(&machine.mem, &functions);
    let callees: BTreeMap<u32, BTreeSet<u32>> = graph
        .mapped
        .keys()
        .map(|a| (*a, graph.bodies[a].calls.clone()))
        .collect();
    let classes = graph
        .mapped
        .keys()
        .map(|a| (*a, graph.reach[a].class))
        .collect();

    let hints = match &o.hints {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let (h, skipped) = parse_hints(&text);
            eprintln!(
                "hints: {} functions from {path} ({skipped} rows not rooted at an argument)",
                h.len()
            );
            h
        }
        None => BTreeMap::new(),
    };

    let all = if o.probe {
        probe_ports(&functions, &graph)
    } else {
        ports::all()
    };
    let mut all = all;
    // Ports whose --declared inputs use zero-filled objects: a pass is
    // flagged for review.
    let mut zero_filled = BTreeSet::new();
    if let Some(path) = &o.declared {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let decls = parse_declared(&text)?;
        let mut used = 0;
        for p in all.iter_mut() {
            if let Some((sig, alias)) = decls.get(&p.addr) {
                if sig.uses_zero_fill() {
                    zero_filled.insert(p.addr);
                }
                p.sig = Some(sig.clone());
                p.allow_alias = *alias;
                used += 1;
            }
        }
        eprintln!(
            "declared: {} signatures from {path}, {used} for registered ports",
            decls.len()
        );
    }
    let selected: Vec<&Port> = all
        .iter()
        .filter(|p| o.only.is_empty() || o.only.contains(&p.addr))
        .collect();
    if selected.is_empty() {
        return Err("no registered port matches --only".into());
    }
    let base_ram = match &o.base_ram {
        Some(path) => {
            let image = machine
                .mem
                .read_bytes(0, ee_oracle::mem::RAM_SIZE)
                .map_err(|f| format!("{f:?}"))?;
            let code: Vec<(u32, u32)> = functions.iter().map(|f| (f.addr, f.size)).collect();
            let b = port_check::base::BaseRam::read(Path::new(path), &image, &code)?;
            eprintln!("base RAM: {path} (for ports declared state{{ram}})");
            Some(std::sync::Arc::new(b))
        }
        None => None,
    };
    let mut checker = Checker::new(machine, sigs, callees, &all);
    checker.entries = graph.mapped.keys().copied().collect();
    checker.hints = hints;
    checker.base_ram = base_ram.clone();
    checker.learn_reads(&functions);
    if let Some(s) = o.seed {
        checker.seed = s;
    }
    if let Some(s) = o.steps {
        checker.max_steps = s;
    }

    let captured = match &o.captures {
        Some(dir) => {
            let c = port_check::captured::load_dir(Path::new(dir))?;
            eprintln!(
                "captures: {} cases for {} functions from {dir}",
                c.values().map(Vec::len).sum::<usize>(),
                c.len()
            );
            c
        }
        None => BTreeMap::new(),
    };
    let captured = &captured;

    if let Some(n) = o.case {
        let mut ok = true;
        for p in &selected {
            let sig = p.sig.clone().or_else(|| checker.sigs.get(&p.addr).cloned());
            println!("{:#08x} {} case {n}", p.addr, p.name);
            if let Some(sig) = &sig {
                let seed = checker.seed ^ u64::from(p.addr).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                for l in describe_case(&generate(sig, seed, n, p.allow_alias)) {
                    println!("  {l}");
                }
            }
            let r = checker.check(p, n..n + 1);
            println!("  result: {}", r.status.label());
            if let Some(t) = &r.first_trap {
                println!("  original trapped: {t}");
            }
            for f in &r.failures {
                for l in &f.diffs {
                    println!("  {l}");
                }
            }
            ok &= r.status != Status::Mismatch;
        }
        return Ok(ok);
    }

    if o.infer {
        return cmd_infer(&o, &checker, &selected, &all, &bytes);
    }

    // Workers each load their own machine (stubs are not thread-safe) and
    // take ports from a shared counter.
    let next = AtomicUsize::new(0);
    let jobs = o.jobs.min(selected.len()).max(1);
    let (seed, steps) = (checker.seed, checker.max_steps);
    let (sigs, callees, entries) = (&checker.sigs, &checker.callees, &checker.entries);
    let hints = &checker.hints;
    let base_ram = &base_ram;
    let reads = &checker.reads;
    let mut results: Vec<PortResult> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..jobs)
            .map(|_| {
                let (next, selected, all, bytes) = (&next, &selected, &all, &bytes);
                let o = &o;
                s.spawn(move || {
                    let mut local = None;
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(p) = selected.get(i) else { break };
                        let c = local.get_or_insert_with(|| {
                            let m = Machine::from_elf_bytes(bytes).expect("loaded once already");
                            let mut c = Checker::new(m, sigs.clone(), callees.clone(), all);
                            c.seed = seed;
                            c.entries = entries.clone();
                            c.hints = hints.clone();
                            c.max_steps = steps;
                            c.base_ram = base_ram.clone();
                            c.reads = reads.clone();
                            c
                        });
                        let mut r = c.check(p, 0..o.cases);
                        if let Some(cases) = captured.get(&p.addr) {
                            let cr = port_check::captured::check_captured(c, p, cases);
                            println!(
                                "{:#08x}  {:<28} captured {}/{} trapped {} failed {}",
                                p.addr, p.name, cr.passed, cr.cases, cr.trapped, cr.failed
                            );
                            if let Some(t) = &cr.first_trap {
                                println!("          first captured trap: {t}");
                            }
                            port_check::captured::merge(&mut r, &cr, o.captured_min);
                        }
                        println!(
                            "{:#08x}  {:<28} {:>5}/{:<5} trapped {:<5} {}",
                            r.addr,
                            r.name,
                            r.passed,
                            r.cases,
                            r.trapped,
                            r.status.label()
                        );
                        out.push(r);
                    }
                    out
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|h| h.join().expect("worker panicked"))
            .collect()
    });
    results.sort_by_key(|r| r.addr);
    for r in &mut results {
        if zero_filled.contains(&r.addr) {
            r.review = Some("zero-filled objects");
        }
    }
    if o.probe {
        print_probe(&results, &classes);
        if let Some(path) = &o.tsv {
            std::fs::write(path, report::tsv(&results)).map_err(|e| format!("{path}: {e}"))?;
            println!("wrote {path}");
        }
        return Ok(true);
    }
    println!("{}", report::headline(&results, &functions));
    if let Some(path) = &o.out {
        let md = report::markdown(
            &results,
            &Totals {
                functions: &functions,
                classes: &classes,
                cases: o.cases,
                seed: checker.seed,
                next: o.next,
                inputs: &inputs,
            },
        );
        std::fs::write(path, md).map_err(|e| format!("{path}: {e}"))?;
        println!("wrote {path}");
    }
    if let Some(path) = &o.tsv {
        std::fs::write(path, report::tsv(&results)).map_err(|e| format!("{path}: {e}"))?;
        println!("wrote {path}");
    }
    Ok(results.iter().all(|r| r.status != Status::Mismatch))
}

/// `--infer`: guesses for every selected port whose original traps.
fn cmd_infer(
    o: &Opts,
    checker: &Checker,
    selected: &[&Port],
    all: &[Port],
    bytes: &[u8],
) -> Result<bool, String> {
    let next = AtomicUsize::new(0);
    let jobs = o.jobs.min(selected.len()).max(1);
    let (sigs, callees, entries, hints) = (
        &checker.sigs,
        &checker.callees,
        &checker.entries,
        &checker.hints,
    );
    let (seed, max_steps) = (checker.seed, checker.max_steps);
    let reads = &checker.reads;
    let mut found: Vec<Inference> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..jobs)
            .map(|_| {
                let next = &next;
                s.spawn(move || {
                    let mut local: Option<Checker> = None;
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(p) = selected.get(i) else { break };
                        let c = local.get_or_insert_with(|| {
                            let m = Machine::from_elf_bytes(bytes).expect("loaded once already");
                            let mut c = Checker::new(m, sigs.clone(), callees.clone(), all);
                            c.seed = seed;
                            c.entries = entries.clone();
                            c.max_steps = max_steps;
                            c.hints = hints.clone();
                            c.reads = reads.clone();
                            c
                        });
                        let Some(inf) = infer(c, p, 8, o.cases) else {
                            continue;
                        };
                        if inf.before.0 == 0 {
                            continue;
                        }
                        println!(
                            "{:#08x}  {:<28} traps {:>3}/{} -> {:>3}/{}  {} -> {}",
                            inf.addr,
                            inf.name,
                            inf.before.0,
                            inf.before.1,
                            inf.after.0,
                            inf.after.1,
                            inf.status_before.label(),
                            inf.status.label()
                        );
                        out.push(inf);
                    }
                    out
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|h| h.join().expect("worker panicked"))
            .collect()
    });
    found.sort_by_key(|i| i.addr);
    let better: Vec<&Inference> = found.iter().filter(|i| i.improved()).collect();
    println!(
        "{} of {} ports whose original traps got a better signature; {} of those now verify",
        better.len(),
        found.len(),
        better
            .iter()
            .filter(|i| i.status == Status::Verified)
            .count()
    );
    let mut text = String::from(
        "// Signatures inferred by `port-check run --infer`. Review each, then\n\
         // move it into sor_sim::port_sigs::SIGNATURES.\n",
    );
    for i in &better {
        text.push_str(&i.line());
        text.push('\n');
    }
    match &o.out {
        Some(path) => {
            std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))?;
            println!("wrote {path}");
        }
        None => print!("{text}"),
    }
    Ok(true)
}

/// A port that does nothing, for every mapped function: `--probe` looks only
/// at whether the original runs.
fn probe_ports(functions: &[Function], graph: &Graph) -> Vec<Port> {
    fn noop(
        _: &mut dyn sor_sim::guest::Guest,
        _: &[u64],
        _: &[sor_ps2::Ps2F32],
    ) -> (u64, sor_ps2::Ps2F32) {
        (0, sor_ps2::Ps2F32::ZERO)
    }
    functions
        .iter()
        .filter(|f| graph.mapped.contains_key(&f.addr))
        .map(|f| Port::new(f.addr, String::leak(f.symbol.clone()), noop))
        .collect()
}

/// Per class: functions whose original ran to the end in at least half of
/// the cases.
fn print_probe(results: &[PortResult], classes: &BTreeMap<u32, Class>) {
    let mut by: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();
    for r in results {
        let class = classes
            .get(&r.addr)
            .map_or("?".into(), |c| format!("{c:?}"));
        let e = by.entry(class).or_default();
        e.0 += 1;
        if r.status == Status::NoSignature {
            e.2 += 1;
        } else if r.trapped * 2 <= r.cases && r.cases > 0 {
            e.1 += 1;
        }
    }
    println!("class         functions  original runs  no signature");
    for (c, (n, ok, nosig)) in by {
        println!("{c:<13} {n:>9}  {ok:>13}  {nosig:>12}");
    }
}

fn main() -> ExitCode {
    // Port panics are caught and reported per case; keep them off stderr.
    // Panics on the main thread are still printed.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().name() == Some("main") {
            default_hook(info);
        }
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("list") => {
            cmd_list();
            Ok(true)
        }
        Some("run") => parse(&args[1..]).and_then(cmd_run),
        Some("triage") => parse(&args[1..]).and_then(cmd_triage),
        _ => Err(
            "usage: port-check list | port-check run|triage <ELF> <retail-functions.json> [options]"
                .into(),
        ),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// Reads port_sigs lines, `(0xaddr, "decl"),`, skipping comments and
/// anything else.
fn parse_declared(text: &str) -> Result<BTreeMap<u32, (port_check::Signature, bool)>, String> {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let l = line.trim();
        let Some(rest) = l.strip_prefix("(0x") else {
            continue;
        };
        let Some((addr, rest)) = rest.split_once(',') else {
            continue;
        };
        let addr = u32::from_str_radix(addr.trim(), 16)
            .map_err(|e| format!("line {}: {addr}: {e}", n + 1))?;
        let decl = rest
            .trim()
            .trim_end_matches(',')
            .trim_end_matches(')')
            .trim()
            .trim_matches('"');
        let parsed = port_check::parse_decl(decl).map_err(|e| format!("line {}: {e}", n + 1))?;
        out.insert(addr, parsed);
    }
    Ok(out)
}

fn cmd_triage(o: Opts) -> Result<bool, String> {
    use port_check::triage::{self, DecompSources, LineTable, Sources};

    let bytes = std::fs::read(&o.elf).map_err(|e| format!("{}: {e}", o.elf))?;
    let machine = Machine::from_elf_bytes(&bytes).map_err(|e| e.0)?;
    let manifest =
        std::fs::read_to_string(&o.manifest).map_err(|e| format!("{}: {e}", o.manifest))?;
    let functions = functions_from_manifest(&manifest);
    let sig_path = o
        .signatures
        .clone()
        .map(PathBuf::from)
        .unwrap_or_else(|| default_signatures(&o.manifest));
    let sigs = std::fs::read_to_string(&sig_path)
        .map(|t| parse_signatures(&t).0)
        .unwrap_or_default();
    let graph = Graph::build(&machine.mem, &functions);
    let callees: BTreeMap<u32, BTreeSet<u32>> = graph
        .mapped
        .keys()
        .map(|a| (*a, graph.bodies[a].calls.clone()))
        .collect();
    let entries: BTreeSet<u32> = graph.mapped.keys().copied().collect();
    let hints = match &o.hints {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            parse_hints(&text).0
        }
        None => BTreeMap::new(),
    };
    let sources = Sources {
        lines: LineTable::from_elf(&bytes),
        decomp: DecompSources::from_manifest(Path::new(&o.manifest), &manifest),
        workspace: PathBuf::from(&o.workspace),
    };

    let mut wanted: BTreeSet<u32> = o.only.iter().copied().collect();
    if let Some(path) = &o.from_tsv {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        for l in t.lines().skip(1) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.get(7) == Some(&"MISMATCH") {
                if let Ok(a) = num(f[0]) {
                    wanted.insert(a as u32);
                }
            }
        }
    }
    let all = ports::all();
    let selected: Vec<&Port> = all
        .iter()
        .filter(|p| wanted.is_empty() || wanted.contains(&p.addr))
        .collect();
    if selected.is_empty() {
        return Err("no registered port matches --only / --from-tsv".into());
    }
    std::fs::create_dir_all(&o.out_dir).map_err(|e| format!("{}: {e}", o.out_dir))?;
    triage::install_panic_hook();

    let seed = o.seed;
    let reads = {
        let m = Machine::from_elf_bytes(&bytes).map_err(|e| e.0)?;
        std::sync::Arc::new(port_check::reads::all_extents(&m.mem, &functions, &|t| {
            sigs.get(&t).map(|s| s.int_count())
        }))
    };
    let reads = &reads;
    let next = AtomicUsize::new(0);
    let jobs = o.jobs.min(selected.len()).max(1);
    let mut reports: Vec<(u32, String, Option<triage::Report>)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..jobs)
            .map(|_| {
                let (next, selected, all, bytes, sigs, callees, entries, sources, o, hints) = (
                    &next, &selected, &all, &bytes, &sigs, &callees, &entries, &sources, &o, &hints,
                );
                s.spawn(move || {
                    let m = Machine::from_elf_bytes(bytes).expect("loaded once already");
                    let mut c = Checker::new(m, sigs.clone(), callees.clone(), all);
                    c.entries = entries.clone();
                    c.hints = hints.clone();
                    c.reads = reads.clone();
                    if let Some(sd) = seed {
                        c.seed = sd;
                    }
                    if let Some(st) = o.steps {
                        c.max_steps = st;
                    }
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(p) = selected.get(i) else { break };
                        let first = match o.case {
                            Some(n) => Some(n),
                            None => {
                                let r = c.check(p, 0..o.cases);
                                r.failures.first().map(|f| f.index)
                            }
                        };
                        let rep = first
                            .and_then(|n| triage::triage(&mut c, p, n, sources, o.shrink_runs));
                        match &rep {
                            Some(r) => {
                                let path = Path::new(&o.out_dir).join(format!("{:06x}.md", p.addr));
                                let _ = std::fs::write(&path, &r.text);
                                println!("{:#08x}  {:<40} {}", p.addr, p.name, r.headline);
                            }
                            None => println!("{:#08x}  {:<40} no failing case", p.addr, p.name),
                        }
                        out.push((p.addr, p.name.to_string(), rep));
                    }
                    out
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|h| h.join().expect("worker panicked"))
            .collect()
    });
    reports.sort_by_key(|r| r.0);

    let mut md = String::from(
        "# Mismatch triage\n\nOne row per mismatching port: what first differs on the minimal case, where in the original (source line from the ELF's line table) and where in the port (Rust line). Click through for the minimal input, the instruction window and the code.\n\n| Address | Function | First divergence | Original | Port |\n| --- | --- | --- | --- | --- |\n",
    );
    let esc = |x: &str| x.replace('|', "\\|").replace('\n', " ");
    // Counts by kind first, so the shared causes stand out.
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, _, r) in &reports {
        *kinds
            .entry(r.as_ref().map_or("no failing case", |r| r.category))
            .or_default() += 1;
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    let mut head = String::from("| Kind | Ports |\n| --- | --- |\n");
    for (k, n) in &kinds {
        head.push_str(&format!("| {k} | {n} |\n"));
    }
    md = md.replacen("| Address |", &format!("{head}\n| Address |"), 1);
    md = md.replacen("| Address | Function |", "| Address | Function | Kind |", 1);
    md = md.replacen(
        "| --- | --- | --- | --- | --- |",
        "| --- | --- | --- | --- | --- | --- |",
        1,
    );
    // Ports that need work now first, the shared runtime issue last.
    reports.sort_by_key(|(a, _, r)| {
        (
            r.as_ref()
                .map_or(2, |r| u8::from(r.category.contains("runtime frame"))),
            *a,
        )
    });
    for (addr, name, r) in &reports {
        match r {
            Some(r) => {
                md.push_str(&format!(
                    "| [{addr:#08x}]({addr:06x}.md) | `{}` | {} | {} | {} | {} |\n",
                    esc(name),
                    r.category,
                    esc(&r.headline),
                    esc(&r.orig_place),
                    esc(&r.port_place)
                ));
            }
            None => md.push_str(&format!(
                "| {addr:#08x} | `{}` | | no failing case | | |\n",
                esc(name)
            )),
        }
    }
    let path = Path::new(&o.out_dir).join("TRIAGE.md");
    std::fs::write(&path, md).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::parse_declared;

    #[test]
    fn declared_lines_parse_and_skip_comments() {
        let text = "// comment\n    // f: inferred\n    (0x12ebc0, \"int(ptr, data[0x100]*{0x14:ptr=ptr}, uint)\"),\n";
        let d = parse_declared(text).unwrap();
        assert_eq!(d.len(), 1);
        let (sig, alias) = &d[&0x12ebc0];
        assert_eq!(sig.args.len(), 3);
        assert!(*alias, "aliasing is allowed without `noalias`");
        assert!(parse_declared("(0x10, \"nonsense(\"),").is_err());
    }
}
