//! `vu1-dis list <ELF>`          one line per microcode tag
//! `vu1-dis dis <ELF> <tag|all>` full listing (to stdout; never commit it)
//! `vu1-dis census <ELF>`        mnemonic counts per program
//! `vu1-dis hazards <ELF>`       run every program on synthetic input; report
//!                               latency-dependent reads and +-1 cycle sensitivity

use std::process::ExitCode;
use vu1_dis::{elf::Image, listing, programs};

fn parse_hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()
}

fn run(args: &[String]) -> Result<(), String> {
    let (cmd, path) = match args {
        [c, p, ..] => (c.as_str(), p),
        _ => return Err("usage: vu1-dis <list|dis|census> <ELF> [tag|all]".into()),
    };
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let img = Image::parse(&bytes).map_err(|e| e.to_string())?;
    let progs = programs(&img)?;
    match cmd {
        "list" => {
            println!("tag       data      insns  fnv64             users");
            for p in &progs {
                let dup = progs
                    .iter()
                    .find(|q| q.tag < p.tag && !p.code.is_empty() && q.hash() == p.hash())
                    .map(|q| format!(" (same code as {:#x})", q.tag))
                    .unwrap_or_default();
                println!(
                    "{:#08x}  {:#08x}  {:5}  {:016x}  {}{}",
                    p.tag,
                    p.data,
                    p.code.len(),
                    p.hash(),
                    p.users.join(", "),
                    dup
                );
            }
            let real: std::collections::BTreeSet<u64> = progs
                .iter()
                .filter(|p| !p.code.is_empty())
                .map(|p| p.hash())
                .collect();
            let insns: usize = progs.iter().map(|p| p.code.len()).sum();
            println!(
                "{} tags, {} distinct non-empty programs, {} instructions",
                progs.len(),
                real.len(),
                insns
            );
        }
        "dis" => {
            let want = args.get(2).map(String::as_str).unwrap_or("all");
            let tag = if want == "all" {
                None
            } else {
                Some(parse_hex(want).ok_or("bad tag address")?)
            };
            for p in progs.iter().filter(|p| tag.map_or(true, |t| t == p.tag)) {
                println!("{}", listing(p));
            }
        }
        "census" => {
            for p in &progs {
                let c: Vec<String> = p
                    .census()
                    .into_iter()
                    .map(|(m, n)| format!("{m}:{n}"))
                    .collect();
                println!("{:#08x} {}", p.tag, c.join(" "));
            }
        }
        "hazards" => hazards(&progs)?,
        _ => return Err(format!("unknown command {cmd}")),
    }
    Ok(())
}

/// Runs every drivable program on synthetic scenes and reports (1) the
/// reads whose value depends on a pipeline latency, (2) whether the kicked
/// output changes when each latency is moved by one cycle.
fn hazards(progs: &[vu1_dis::Program]) -> Result<(), String> {
    use vu1_dis::scene::{drive, layout_of, Layout};
    use vu1_dis::sim::{HazardKind, Latency};
    const SEEDS: u64 = 12;
    let base = Latency::default();
    let variants = [
        (
            "flag-1",
            Latency {
                flag: base.flag - 1,
                ..base
            },
        ),
        (
            "flag+1",
            Latency {
                flag: base.flag + 1,
                ..base
            },
        ),
        (
            "div-1",
            Latency {
                div: base.div - 1,
                ..base
            },
        ),
        (
            "div+1",
            Latency {
                div: base.div + 1,
                ..base
            },
        ),
        (
            "fmac-1",
            Latency {
                fmac: base.fmac - 1,
                ..base
            },
        ),
        (
            "fmac+1",
            Latency {
                fmac: base.fmac + 1,
                ..base
            },
        ),
    ];
    for p in progs {
        let layout = layout_of(p);
        if matches!(layout, Layout::Empty) {
            continue;
        }
        print!("{:#08x} {:<28}", p.tag, p.users.join(","));
        if matches!(layout, Layout::Other) {
            println!(" not driven (own input layout)");
            continue;
        }
        let runs = match drive(p, SEEDS, base) {
            Ok(r) => r,
            Err(e) => {
                println!(" ERROR {e}");
                continue;
            }
        };
        let covered = (0..p.code.len())
            .filter(|&i| runs.iter().any(|v| v.executed[i] > 0))
            .count();
        let kicks: usize = runs.iter().map(|v| v.kicks.len()).sum();
        print!(" coverage {covered}/{} slots, {kicks} kicks;", p.code.len());
        let mut changed: Vec<String> = Vec::new();
        for (name, lat) in variants {
            match drive(p, SEEDS, lat) {
                Ok(alt) => {
                    if alt.iter().zip(&runs).any(|(a, b)| a.kicks != b.kicks) {
                        changed.push(name.to_string());
                    }
                }
                Err(e) => changed.push(format!("{name} (run failed: {e})")),
            }
        }
        if changed.is_empty() {
            println!(" output unchanged by +-1 cycle on every latency");
        } else {
            println!(" OUTPUT CHANGES with: {}", changed.join(", "));
        }
        let mut merged = std::collections::BTreeMap::new();
        for v in &runs {
            for (k, s) in v.hazard_summary() {
                let e = merged.entry(k).or_insert(s);
                e.count += s.count;
                e.min_slack_old = match (e.min_slack_old, s.min_slack_old) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                e.min_newer_wait = match (e.min_newer_wait, s.min_newer_wait) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                e.newer = e.newer.or(s.newer);
            }
        }
        for ((kind, slot), s) in merged {
            let tight_old = s.min_slack_old == Some(0) && kind != HazardKind::BranchVi;
            let tight_new = s.min_newer_wait == Some(1);
            if !(tight_old || tight_new || kind == HazardKind::BranchVi) {
                continue;
            }
            let fmt_slot = |o: Option<u32>| o.map_or("-".to_string(), |s| format!("@{s:04}"));
            println!(
                "    {kind:?} read @{slot:04} x{}: sees {} (slack {:?}){}",
                s.count,
                fmt_slot(s.seen),
                s.min_slack_old,
                match (s.newer, s.min_newer_wait) {
                    (Some(n), Some(w)) => format!("; newer @{n:04} lands in {w}"),
                    _ => String::new(),
                }
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("vu1-dis: {e}");
            ExitCode::FAILURE
        }
    }
}
