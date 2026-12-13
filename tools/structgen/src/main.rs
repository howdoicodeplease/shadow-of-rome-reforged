//! `structgen`: structure-aware inputs for `port-check`.
//!
//! ```text
//! structgen show   <ELF> <addr>...                         DWARF parameters and the objects built for them
//! structgen census <ELF> <retail-functions.json> [options] why the originals trap, by kind
//! structgen gen    <ELF> <retail-functions.json> [options] typed + refined signatures, as port_sigs lines
//! structgen ram    <state.p2s> <out.ram>                   a save state's RAM + scratchpad as a raw image
//!                                                          for --base-ram (game memory: never commit it)
//!
//! options:
//!   --signatures <tsv>   decomp signatures.tsv (required for census/gen)
//!   --hints <tsv>        vcall-hints.tsv (applied by the checker, and used to
//!                        learn each class's vtables)
//!   --from-tsv <tsv>     ports to work on: the inconclusive rows of a port-check --tsv
//!   --only <addr>        a port to work on (repeatable)
//!   --cases <n>          cases per try (default 64)
//!   --rounds <n>         trap-guided rounds after the typed start (default 8)
//!   --confirm <n>        cases for the final check of each result (default 1000)
//!   --jobs <n>           threads (default: all cores)
//!   --out <file>         where gen writes its lines (default stdout)
//!   --base-ram <file>    also try starting cases from this RAM image
//!                        (`state{ram}`); pass the same file to
//!                        `port-check run --base-ram` when checking the result
//! ```
//!
//! `gen` writes `(addr, "decl"),` lines that `port-check run --declared`
//! takes as they are, and that can be reviewed and moved into
//! `sor_sim::port_sigs::SIGNATURES`. Only inputs change: a port still has
//! to match the original bit for bit on every case that runs.

#![forbid(unsafe_code)]

mod build;
mod dwarf;
mod env;
mod gen;
mod knowledge;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use port_check::check::Status;

struct Opts {
    pos: Vec<String>,
    signatures: Option<PathBuf>,
    hints: Option<PathBuf>,
    from_tsv: Option<PathBuf>,
    only: Vec<u32>,
    cases: u64,
    rounds: usize,
    confirm: u64,
    jobs: usize,
    out: Option<PathBuf>,
    base_ram: Option<PathBuf>,
}

fn num(s: &str) -> Result<u64, String> {
    match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16),
        None => s.parse(),
    }
    .map_err(|_| format!("not a number: {s}"))
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        pos: Vec::new(),
        signatures: None,
        hints: None,
        from_tsv: None,
        only: Vec::new(),
        cases: 64,
        rounds: 8,
        confirm: 1000,
        jobs: std::thread::available_parallelism().map_or(1, |n| n.get()),
        out: None,
        base_ram: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--signatures" => o.signatures = Some(val()?.into()),
            "--hints" => o.hints = Some(val()?.into()),
            "--from-tsv" => o.from_tsv = Some(val()?.into()),
            "--only" => o.only.push(num(&val()?)? as u32),
            "--cases" => o.cases = num(&val()?)?,
            "--rounds" => o.rounds = num(&val()?)? as usize,
            "--confirm" => o.confirm = num(&val()?)?,
            "--jobs" => o.jobs = (num(&val()?)? as usize).max(1),
            "--out" => o.out = Some(val()?.into()),
            "--base-ram" => o.base_ram = Some(val()?.into()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => o.pos.push(a.clone()),
        }
    }
    Ok(o)
}

fn main() -> ExitCode {
    // Port panics are caught and reported per case; keep them off stderr.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().name() == Some("main") {
            default_hook(info);
        }
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("show") => parse(&args[1..]).and_then(cmd_show),
        Some("census") => parse(&args[1..]).and_then(cmd_census),
        Some("gen") => parse(&args[1..]).and_then(cmd_gen),
        Some("ram") => cmd_ram(&args[1..]),
        _ => Err("usage: structgen show|census|gen <ELF> ... (see the crate docs)".into()),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("structgen: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_show(o: Opts) -> Result<(), String> {
    let elf = std::fs::read(o.pos.first().ok_or("need the ELF")?).map_err(|e| e.to_string())?;
    let db = dwarf::Db::read(&elf)?;
    let k = match &o.hints {
        Some(p) => knowledge::learn(&db, &std::fs::read_to_string(p).map_err(|e| e.to_string())?),
        None => build::Knowledge::default(),
    };
    println!(
        "{} functions, {} globals; vtables known for {} classes",
        db.functions.len(),
        db.globals.len(),
        k.vtables.len()
    );
    for x in &o.pos[1..] {
        let addr = num(x)? as u32;
        let Some(f) = db.functions.get(&addr) else {
            println!("{addr:#x}: not in DWARF");
            continue;
        };
        println!("{addr:#x} {}", f.name);
        for p in &f.params {
            println!("  {}: {}", p.name, p.ty.describe(&db));
            if let Some(d) = build::arg_decl(&db, &k, &p.ty, build::Budget::default()) {
                match port_check::parse_decl(&format!("void({d})")) {
                    Ok(_) => println!("    {d}"),
                    Err(e) => println!("    {d}\n    does not parse: {e}"),
                }
            }
        }
    }
    Ok(())
}

fn load(o: &Opts) -> Result<(env::Env, Vec<u32>), String> {
    let [elf, manifest] =
        <[String; 2]>::try_from(o.pos.clone()).map_err(|_| "need <ELF> <retail-functions.json>")?;
    let sigs = o.signatures.as_ref().ok_or("--signatures is required")?;
    let mut e = env::Env::load(elf.as_ref(), manifest.as_ref(), sigs, o.hints.as_deref())?;
    if let Some(p) = &o.base_ram {
        e.load_base_ram(p)?;
    }
    let mut targets = o.only.clone();
    if let Some(t) = &o.from_tsv {
        targets.extend(env::tsv_rows(t, &["inconclusive"])?);
    }
    targets.retain(|a| e.port(*a).is_some());
    targets.sort_unstable();
    targets.dedup();
    if targets.is_empty() {
        return Err("no ports to work on: give --from-tsv or --only".into());
    }
    Ok((e, targets))
}

/// Run `f` on every target over `jobs` threads, each with its own checker.
fn par<T: Send>(
    e: &env::Env,
    targets: &[u32],
    jobs: usize,
    f: impl Fn(&mut port_check::check::Checker, u32) -> Option<T> + Sync,
) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.min(targets.len()).max(1) {
            s.spawn(|| {
                let mut c = e.checker();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&a) = targets.get(i) else { break };
                    if let Some(t) = f(&mut c, a) {
                        out.lock().expect("no panics hold the lock").push(t);
                    }
                }
            });
        }
    });
    out.into_inner().expect("no panics hold the lock")
}

fn cmd_census(o: Opts) -> Result<(), String> {
    let (e, targets) = load(&o)?;
    eprintln!("census of {} ports, {} cases each", targets.len(), o.cases);
    let rows = par(&e, &targets, o.jobs, |c, a| {
        let p = e.port(a)?;
        let sig = p.sig.clone().or_else(|| c.sigs.get(&a).cloned())?;
        let r = gen::run(c, p, &sig, p.allow_alias, o.cases);
        let hinted = c.signature(p)?;
        let seed = c.port_seed(a);
        let mut kinds: BTreeMap<&'static str, u64> = BTreeMap::new();
        for (i, t) in &r.traps {
            *kinds
                .entry(gen::trap_kind(&hinted, seed, p.allow_alias, *i, t))
                .or_default() += 1;
        }
        let main = kinds
            .iter()
            .max_by_key(|(_, n)| **n)
            .map(|(k, _)| *k)
            .unwrap_or("none");
        Some((
            a,
            p.name,
            r.trapped,
            r.cases,
            main,
            r.first_trap.clone().unwrap_or_default(),
        ))
    });
    let mut by: BTreeMap<&str, u64> = BTreeMap::new();
    for r in &rows {
        *by.entry(r.4).or_default() += 1;
    }
    println!("main trap kind per port ({} ports):", rows.len());
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (k, n) in v {
        println!("  {n:>5}  {k}");
    }
    let mut rows = rows;
    rows.sort_by_key(|r| r.0);
    for (a, name, t, n, k, first) in rows {
        println!("{a:#08x}\t{name}\t{t}/{n}\t{k}\t{first}");
    }
    Ok(())
}

fn cmd_gen(o: Opts) -> Result<(), String> {
    let (e, targets) = load(&o)?;
    let db = dwarf::Db::read(&e.elf)?;
    let k = knowledge::learn(&db, &e.hint_text);
    eprintln!(
        "gen for {} ports: {} DWARF functions, vtables for {} classes",
        targets.len(),
        db.functions.len(),
        k.vtables.len()
    );
    let done = AtomicUsize::new(0);
    let found = par(&e, &targets, o.jobs, |c, a| {
        let p = e.port(a)?;
        let f = gen::refine(c, &db, &k, p, o.cases, o.rounds, e.base_ram.as_deref())?;
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        if !f.improved() {
            eprintln!(
                "[{n}] {a:#08x} {}: no better inputs ({} traps of {})",
                p.name, f.before.trapped, f.before.cases
            );
            return None;
        }
        // Confirm at full strength.
        let r = gen::run(c, p, &f.sig, f.alias, o.confirm);
        eprintln!(
            "[{n}] {a:#08x} {}: traps {}/{} -> {}/{}; at {}: {}/{} passed, {} trapped, {}",
            p.name,
            f.before.trapped,
            f.before.cases,
            f.after.trapped,
            f.after.cases,
            o.confirm,
            r.passed,
            r.cases,
            r.trapped,
            r.status.label()
        );
        Some((f, r.status, r.passed, r.cases))
    });
    let mut found = found;
    found.sort_by_key(|x| x.0.addr);
    let mut out = String::from(
        "// Generated by tools/structgen: typed inputs from DWARF and the vcall hints,\n\
         // refined from where the original traps. Pass to `port-check run --declared`,\n\
         // or review and move lines into sor_sim::port_sigs::SIGNATURES.\n",
    );
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for (f, status, passed, cases) in &found {
        *counts.entry(status.label()).or_default() += 1;
        out.push_str(&format!(
            "    // at {}: {passed}/{cases} passed, {}\n",
            o.confirm,
            status.label()
        ));
        out.push_str(&f.line());
        out.push('\n');
    }
    match &o.out {
        Some(p) => std::fs::write(p, &out).map_err(|e| format!("{}: {e}", p.display()))?,
        None => print!("{out}"),
    }
    let verified = found.iter().filter(|x| x.1 == Status::Verified).count();
    eprintln!(
        "{} of {} ports got inputs the original traps on less; at {} cases: {:?} ({verified} verified)",
        found.len(),
        targets.len(),
        o.confirm,
        counts
    );
    Ok(())
}

fn cmd_ram(args: &[String]) -> Result<(), String> {
    let [state, out] = <[String; 2]>::try_from(args.to_vec())
        .map_err(|_| "usage: structgen ram <state.p2s> <out.ram>")?;
    let s = ee_capture::p2s::SaveState::open(state.as_ref())?;
    let (mut ram, spr) = s.ee_ram()?;
    if spr.len() == ee_oracle::mem::SPR_SIZE as usize {
        ram.extend_from_slice(&spr);
    }
    std::fs::write(&out, &ram).map_err(|e| format!("{out}: {e}"))?;
    println!("wrote {out} ({} bytes)", ram.len());
    Ok(())
}
