//! `decomp2rs translate` and `decomp2rs one`.

use decomp2rs::driver;
use decomp2rs::emit::SorTypes;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage:
  decomp2rs translate <decomp/src> <retail-functions.json> [--workspace <dir>] [--callgraph <callgraph.tsv> [--classes leaf,direct]] [--leaf-tsv <callgraph.tsv>] [--addrs a,b,..] [--signatures signatures.tsv]
  decomp2rs one <decomp/src> <retail-functions.json> <addr> [--workspace <dir>] [--signatures signatures.tsv]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }
    let src = PathBuf::from(&args[1]);
    let manifest = PathBuf::from(&args[2]);
    let mut workspace = PathBuf::from(".");
    let mut leaf_tsv = None;
    let mut classes: Vec<String> = vec!["leaf".into()];
    let mut addrs: Option<BTreeSet<u32>> = None;
    let mut one = None;
    let mut i = 3;
    if args[0] == "one" {
        one = args
            .get(3)
            .and_then(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok());
        i = 4;
    }
    while i < args.len() {
        match args[i].as_str() {
            "--workspace" => workspace = PathBuf::from(&args[i + 1]),
            "--signatures" => match std::fs::read_to_string(&args[i + 1]) {
                Ok(t) => decomp2rs::emit::set_callee_sigs(decomp2rs::emit::parse_callee_sigs(&t)),
                Err(e) => {
                    eprintln!("{}: {e}", args[i + 1]);
                    return ExitCode::FAILURE;
                }
            },
            "--leaf-tsv" | "--callgraph" => leaf_tsv = Some(PathBuf::from(&args[i + 1])),
            "--classes" => {
                classes = args[i + 1]
                    .split(',')
                    .map(|c| c.trim().to_string())
                    .collect()
            }
            "--addrs" => {
                addrs = Some(
                    args[i + 1]
                        .split(',')
                        .filter_map(|a| {
                            u32::from_str_radix(a.trim().trim_start_matches("0x"), 16).ok()
                        })
                        .collect(),
                )
            }
            other => {
                eprintln!("unknown option {other}\n{USAGE}");
                return ExitCode::FAILURE;
            }
        }
        i += 2;
    }
    let entries = match driver::load_manifest(&manifest) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let (types_dir, gen_dir, report_dir) = driver::default_paths(&workspace);
    let types = SorTypes::load(&types_dir);
    if let Some(a) = one {
        let Some(e) = entries.iter().find(|e| e.addr == a) else {
            eprintln!("no function at {a:#x}");
            return ExitCode::FAILURE;
        };
        return match driver::translate_one(e, &src, &types) {
            Ok(t) => {
                println!("{}", t.code);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        };
    }
    let mut select: Option<BTreeSet<u32>> = addrs;
    if let Some(t) = leaf_tsv {
        let text = std::fs::read_to_string(&t).unwrap_or_default();
        let leaf: BTreeSet<u32> = text
            .lines()
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                c.get(2)
                    .is_some_and(|k| classes.iter().any(|w| w == k))
                    .then(|| u32::from_str_radix(c[0].trim_start_matches("0x"), 16).ok())
                    .flatten()
            })
            .collect();
        select = Some(match select {
            Some(s) => s.intersection(&leaf).copied().collect(),
            None => leaf,
        });
    }
    let chosen: Vec<&driver::Entry> = entries
        .iter()
        .filter(|e| select.as_ref().map_or(true, |s| s.contains(&e.addr)))
        .collect();
    let batch = driver::translate_batch(&chosen, &src, &types);
    if let Err(e) = driver::write_gen(&batch, &gen_dir) {
        eprintln!("writing {}: {e}", gen_dir.display());
        return ExitCode::FAILURE;
    }
    // Format the drafts like the rest of the workspace, if rustfmt is
    // installed (it ships with every rustup toolchain).
    let gen_files: Vec<_> = std::fs::read_dir(&gen_dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "rs"))
                .collect()
        })
        .unwrap_or_default();
    match std::process::Command::new("rustfmt")
        .args(["--edition", "2021"])
        .args(&gen_files)
        .status()
    {
        Ok(s) if s.success() => {}
        Ok(s) => eprintln!("rustfmt exited with {s}; drafts left unformatted"),
        Err(e) => eprintln!("rustfmt not run ({e}); drafts left unformatted"),
    }
    if let Err(e) = driver::write_reports(&batch, &report_dir, chosen.len()) {
        eprintln!("writing {}: {e}", report_dir.display());
        return ExitCode::FAILURE;
    }
    println!(
        "translated {} of {}; {} failed",
        batch.ok.len(),
        chosen.len(),
        batch.failed.len()
    );
    ExitCode::SUCCESS
}
