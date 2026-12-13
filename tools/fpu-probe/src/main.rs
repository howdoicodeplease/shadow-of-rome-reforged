//! Command-line front end. Run with no arguments for help.

use fpu_probe::cases::Set;
use fpu_probe::vectors::{self, VectorFile};
use fpu_probe::{autotests, import_capture, program};
use std::process::ExitCode;

const HELP: &str = "\
fpu-probe: capture real PS2 float results and check sor-ps2 against them

USAGE:
  fpu-probe build [--set full|oracle] [-o fpu-probe.elf]
      Write the probe ELF. Run it in PCSX2 (or on a PS2) with EE console
      output captured; see tools/fpu-probe/README.md.
  fpu-probe import <emulog.txt> --source <text> [-o vectors.txt]
      Read the probe's output from a PCSX2 log and write a vector file.
      --source says where it came from, e.g. \"PCSX2 2.4 EE recompiler,
      clamping normal\". It is stored in the file.
  fpu-probe import-autotests <ps2autotests>/tests/cpu/ee_fpu [-o vectors.txt]
      Convert the ps2autotests real-hardware .expected files.
  fpu-probe check [--strict] [--examples N] <vectors.txt>...
      Compare vector files with the current sor-ps2 model, per op.
      --strict: exit with status 1 if anything differs.
";

fn arg_value(args: &mut Vec<String>, flag: &str) -> Option<String> {
    let i = args.iter().position(|a| a == flag)?;
    if i + 1 >= args.len() {
        return None;
    }
    let v = args.remove(i + 1);
    args.remove(i);
    Some(v)
}

fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    match args.iter().position(|a| a == flag) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

fn run() -> Result<ExitCode, String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    }
    let cmd = args.remove(0);
    let out = arg_value(&mut args, "-o");
    let write = |path: &str, bytes: &[u8]| {
        std::fs::write(path, bytes).map_err(|e| format!("cannot write {path}: {e}"))
    };
    let read = |path: &str| -> Result<String, String> {
        let b = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    };
    match cmd.as_str() {
        "build" => {
            let set = match arg_value(&mut args, "--set") {
                Some(s) => Set::from_name(&s).ok_or(format!("unknown set {s}"))?,
                None => Set::Full,
            };
            let p = program::build(set);
            let path = out.unwrap_or_else(|| "fpu-probe.elf".into());
            write(&path, &p.elf)?;
            println!(
                "wrote {path}: {} cases, {} bytes, table {:016x}, {} output lines",
                p.cases.len(),
                p.elf.len(),
                p.hash,
                p.lines
            );
        }
        "import" => {
            let source = arg_value(&mut args, "--source")
                .ok_or("--source is required (say which emulator/settings or hardware)")?;
            let log = args.first().ok_or("give the log file")?;
            let vf = import_capture(&read(log)?, &source)?;
            let path = out.unwrap_or_else(|| "vectors.txt".into());
            write(&path, vf.to_text().as_bytes())?;
            println!("wrote {path}: {} cases", vf.records.len());
            let (rep, bad) = vectors::report(&vf, 0);
            print!("{rep}");
            println!("{bad} output words differ from the current sor-ps2 model");
        }
        "import-autotests" => {
            let dir = args.first().ok_or("give the ee_fpu directory")?;
            let mut vf = VectorFile {
                meta: vec![
                    (
                        "source".into(),
                        "real PS2 (ps2autotests tests/cpu/ee_fpu/*.expected, ISC licence, https://github.com/unknownbrackets/ps2autotests)".into(),
                    ),
                ],
                records: Vec::new(),
            };
            for f in ["arithmetic", "muldiv", "sqrt", "convert"] {
                let path = format!("{dir}/{f}.expected");
                let recs = autotests::parse(&read(&path)?).map_err(|e| format!("{path}: {e}"))?;
                vf.records.extend(recs);
            }
            let path = out.unwrap_or_else(|| "ps2autotests-ee_fpu.txt".into());
            write(&path, vf.to_text().as_bytes())?;
            println!("wrote {path}: {} cases", vf.records.len());
        }
        "check" => {
            let strict = take_flag(&mut args, "--strict");
            let examples = match arg_value(&mut args, "--examples") {
                Some(n) => n.parse().map_err(|_| "bad --examples")?,
                None => 5,
            };
            if args.is_empty() {
                return Err("give one or more vector files".into());
            }
            let mut any_bad = 0;
            for path in &args {
                let vf = VectorFile::parse(&read(path)?).map_err(|e| format!("{path}: {e}"))?;
                let src = vf
                    .meta
                    .iter()
                    .find(|(k, _)| k == "source")
                    .map(|(_, v)| v.as_str())
                    .unwrap_or("unknown");
                println!("== {path}\n   source: {src}");
                let (rep, bad) = vectors::report(&vf, examples);
                print!("{rep}");
                println!("   {bad} output words differ from the sor-ps2 model\n");
                any_bad += bad;
            }
            if strict && any_bad > 0 {
                return Ok(ExitCode::FAILURE);
            }
        }
        _ => return Err(format!("unknown command {cmd}\n\n{HELP}")),
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
