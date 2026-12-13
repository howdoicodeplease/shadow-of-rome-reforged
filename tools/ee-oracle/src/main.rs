//! Command-line front end.
//!
//! ```text
//! ee-oracle coverage   <ELF> <retail-functions.json>
//! ee-oracle boundaries <ELF> <retail-functions.json> [--write <table.rs>]
//! ee-oracle callgraph  <ELF> <retail-functions.json> [--tsv <out.tsv>]
//! ee-oracle call       <ELF> <hex address> [options] [int args...]
//!     --stub <addr|name>=<value>   return <value> from that routine
//!     --syscall <number>=<value>   return <value> from that syscall
//!     --unguard                    run system entries as original code
//!     --steps <n>                  step limit (default 10,000,000)
//! ```
//! Integer arguments are hex (`0x...`) or decimal; past the eighth they go
//! on the stack.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::process::ExitCode;

use ee_oracle::boundary::{self, Kind};
use ee_oracle::graph::{functions_from_manifest, names_from_manifest, Class, Graph};
use ee_oracle::{coverage, Args, CallKind, Machine, Stub};

fn parse_num(s: &str) -> Option<u64> {
    match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16).ok(),
        None => s.parse::<i64>().ok().map(|v| v as u64),
    }
}

fn read_manifest(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn label(addr: u32, names: &BTreeMap<u32, String>) -> String {
    match names.get(&addr) {
        Some(n) => format!("{addr:#08x} {n}"),
        None => format!("{addr:#08x}"),
    }
}

fn cmd_coverage(m: &Machine, manifest: &str) -> Result<(), String> {
    let fns = functions_from_manifest(&read_manifest(manifest)?);
    let (mut runnable, mut words, mut vec_words, mut bad_words) = (0, 0u64, 0u64, 0u64);
    let mut vec_fns = 0;
    for f in &fns {
        let c = coverage(&m.mem, f.addr, f.size).map_err(|e| format!("{:#x}: {e:?}", f.addr))?;
        words += c.words as u64;
        vec_words += c.vector_ops as u64;
        bad_words += c.undecodable as u64;
        if c.runnable() {
            runnable += 1;
        } else if c.vector_ops > 0 {
            vec_fns += 1;
        }
    }
    println!("functions            {}", fns.len());
    println!(
        "fully runnable       {runnable} ({:.2}%)",
        100.0 * runnable as f64 / fns.len().max(1) as f64
    );
    println!("blocked by VU0 ops   {vec_fns} ({vec_words} unsupported vector instructions)");
    println!("undecodable words    {bad_words} of {words}");
    Ok(())
}

fn analyse(m: &Machine, manifest: &str) -> Result<(Graph, BTreeMap<u32, String>), String> {
    let text = read_manifest(manifest)?;
    let fns = functions_from_manifest(&text);
    Ok((Graph::build(&m.mem, &fns), names_from_manifest(&text)))
}

fn cmd_boundaries(m: &Machine, manifest: &str, write: Option<&str>) -> Result<(), String> {
    let (g, names) = analyse(m, manifest)?;
    let rows = boundary::rows(&g, &m.mem, &names);
    let mut callers: BTreeMap<u32, usize> = BTreeMap::new();
    for a in g.mapped.keys() {
        for c in &g.reach[a].external_calls {
            *callers.entry(*c).or_default() += 1;
        }
    }
    for r in &rows {
        let sc = r
            .syscall
            .map(|n| format!(" syscall {n}"))
            .unwrap_or_default();
        println!(
            "{:#08x}  {:<11}  {:>4} callers  {}{sc}",
            r.addr,
            format!("{:?}", r.kind),
            callers.get(&r.addr).copied().unwrap_or(0),
            r.name
        );
    }
    let count = |k| rows.iter().filter(|r| r.kind == k).count();
    println!(
        "{} entries: {} run as original code, {} system (guarded), {} unsupported (guarded)",
        rows.len(),
        count(Kind::Runs),
        count(Kind::System),
        count(Kind::Unsupported)
    );
    let current = boundary::table_rows() == rows;
    println!(
        "checked-in table: {}",
        if current { "current" } else { "STALE" }
    );
    if let Some(path) = write {
        std::fs::write(path, boundary::render(&rows)).map_err(|e| format!("{path}: {e}"))?;
        println!("wrote {path}");
    }
    Ok(())
}

fn cmd_callgraph(m: &Machine, manifest: &str, tsv: Option<&str>) -> Result<(), String> {
    let (g, names) = analyse(m, manifest)?;
    let mut by_class: BTreeMap<Class, usize> = BTreeMap::new();
    let mut via: BTreeMap<u32, usize> = BTreeMap::new();
    let mut out = String::from("address\tsize\tclass\tcallees\tjalr\tsystem_via\tsymbol\n");
    for (a, f) in &g.mapped {
        let r = &g.reach[a];
        let b = &g.bodies[a];
        *by_class.entry(r.class).or_default() += 1;
        if let Some(v) = r.via {
            *via.entry(v).or_default() += 1;
        }
        out.push_str(&format!(
            "{a:#08x}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            f.size,
            r.class.label(),
            b.calls.len(),
            b.jalr,
            r.via.map(|v| label(v, &names)).unwrap_or_default(),
            f.symbol
        ));
    }
    println!("functions      {}", g.mapped.len());
    for (c, n) in &by_class {
        println!(
            "  {:<12} {n:>5} ({:.1}%)",
            c.label(),
            100.0 * *n as f64 / g.mapped.len().max(1) as f64
        );
    }
    let mut top: Vec<_> = via.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("system boundaries reached by the most game functions:");
    for (a, n) in top.iter().take(15) {
        println!("  {n:>5}  {}", label(*a, &names));
    }
    if let Some(path) = tsv {
        std::fs::write(path, out).map_err(|e| format!("{path}: {e}"))?;
        println!("wrote {path}");
    }
    Ok(())
}

fn cmd_call(m: &mut Machine, rest: &[String]) -> Result<(), String> {
    let addr = rest
        .first()
        .and_then(|s| parse_num(s))
        .ok_or("missing address")? as u32;
    let mut int = Vec::new();
    let mut max_steps = 10_000_000;
    let mut it = rest[1..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--stub" | "--syscall" => {
                let spec = it.next().ok_or(format!("{a} needs <target>=<value>"))?;
                let (t, v) = spec
                    .split_once('=')
                    .ok_or(format!("{a} needs <target>=<value>"))?;
                let v = parse_num(v).ok_or(format!("bad value {v}"))? as i64;
                if a == "--syscall" {
                    let n = t.parse::<i32>().map_err(|_| format!("bad syscall {t}"))?;
                    m.stub_syscall(n, Stub::Return(v));
                } else if let Some(at) = parse_num(t) {
                    m.stub(at as u32, Stub::Return(v));
                } else {
                    let e = boundary::by_name(t).ok_or(format!("no boundary entry {t}"))?;
                    m.stub(e.addr, Stub::Return(v));
                }
            }
            "--unguard" => m.guarded.clear(),
            "--steps" => {
                max_steps = it
                    .next()
                    .and_then(|s| parse_num(s))
                    .ok_or("--steps needs a number")?;
            }
            _ => int.push(parse_num(a).ok_or(format!("bad argument {a}"))?),
        }
    }
    let out = m
        .run(addr, &Args { int, float: vec![] }, max_steps)
        .map_err(|f| f.to_string())?;
    println!("v0     {:#x}", out.v0 as u64);
    println!("f0     {:?}", out.f0);
    println!("steps  {}", out.steps);
    let visible = out.visible_writes();
    println!(
        "writes {} ({} outside the stack)",
        out.writes.len(),
        visible.len()
    );
    for w in visible.iter().take(32) {
        let mask = if w.size >= 16 {
            u128::MAX
        } else {
            (1u128 << (8 * w.size as u32)) - 1
        };
        println!(
            "  [{:#010x}] <- {:#x} ({} bytes)",
            w.addr,
            w.value & mask,
            w.size
        );
    }
    println!("calls  {}", out.calls.len());
    for c in out.calls.iter().take(64) {
        let indent = "  ".repeat(c.depth as usize);
        let what = match c.kind {
            CallKind::Syscall => format!("syscall {}", c.target as i32),
            CallKind::Stubbed => format!("{:#08x} (stub)", c.target),
            CallKind::Executed => match boundary::by_addr(c.target) {
                Some(e) => format!("{:#08x} {}", c.target, e.name),
                None => format!("{:#08x}", c.target),
            },
        };
        let ret = c
            .ret
            .map(|r| format!(" -> {:#x}", r.v0 as u64))
            .unwrap_or_default();
        println!(
            "{indent}{what}({:#x}, {:#x}, {:#x}, {:#x}){ret}",
            c.int_args[0], c.int_args[1], c.int_args[2], c.int_args[3]
        );
    }
    Ok(())
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: ee-oracle coverage|boundaries|callgraph <elf> <retail-functions.json> [--write <table.rs>|--tsv <out>]\n       ee-oracle call <elf> <addr> [--stub <addr|name>=<v>] [--syscall <n>=<v>] [--unguard] [--steps <n>] [args...]";
    let cmd = args.first().ok_or(usage)?;
    let elf_path = args.get(1).ok_or(usage)?;
    let bytes = std::fs::read(elf_path).map_err(|e| format!("{elf_path}: {e}"))?;
    let mut m = Machine::from_elf_bytes(&bytes).map_err(|e| e.to_string())?;

    match cmd.as_str() {
        "coverage" => cmd_coverage(&m, args.get(2).ok_or(usage)?),
        "boundaries" => cmd_boundaries(&m, args.get(2).ok_or(usage)?, flag(&args, "--write")),
        "callgraph" => cmd_callgraph(&m, args.get(2).ok_or(usage)?, flag(&args, "--tsv")),
        "call" => cmd_call(&mut m, &args[2..]),
        _ => Err(usage.into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
