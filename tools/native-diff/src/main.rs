//! `native-diff REF TEST [--out DIR] [--threshold N] [--max-over-pct P]
//!              [--min-psnr DB] [--alpha] [--ignore X,Y,W,H]...`
//!
//! REF and TEST are PNG files, or folders of PNGs matched by file name (for
//! example `gfx-replay --out` runs of the same recording with the system on
//! the GS path and native). Writes `heat-<name>.png` for every frame that
//! differs and `report.md` into `--out` (default `native-diff-out`). Exits
//! 1 when any frame fails, 2 on a usage or file error.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use native_diff::{compare, Image, Limits};

fn usage() -> ! {
    eprintln!(
        "usage: native-diff REF TEST [--out DIR] [--threshold N] [--max-over-pct P] [--min-psnr DB] [--alpha] [--ignore X,Y,W,H]..."
    );
    std::process::exit(2)
}

fn pairs(r: &Path, t: &Path) -> Result<Vec<(String, PathBuf, PathBuf)>, String> {
    if r.is_file() {
        let name = r.file_name().unwrap_or_default().to_string_lossy().into_owned();
        return Ok(vec![(name, r.into(), t.into())]);
    }
    let mut out = Vec::new();
    let rd = std::fs::read_dir(r).map_err(|e| format!("{}: {e}", r.display()))?;
    let mut names: Vec<String> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".png"))
        .collect();
    names.sort();
    for n in names {
        let tp = t.join(&n);
        if tp.exists() {
            out.push((n.clone(), r.join(&n), tp));
        } else {
            eprintln!("{n}: missing in {}", t.display());
        }
    }
    Ok(out)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut pos = Vec::new();
    let mut out = PathBuf::from("native-diff-out");
    let mut l = Limits::default();
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| usage());
        match a.as_str() {
            "--out" => out = val().into(),
            "--threshold" => l.threshold = val().parse().unwrap_or_else(|_| usage()),
            "--max-over-pct" => l.max_over_pct = val().parse().unwrap_or_else(|_| usage()),
            "--min-psnr" => l.min_psnr = val().parse().unwrap_or_else(|_| usage()),
            "--alpha" => l.alpha = true,
            "--ignore" => {
                let v: Vec<u32> = val().split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if v.len() != 4 {
                    usage();
                }
                l.ignore.push([v[0], v[1], v[2], v[3]]);
            }
            s if s.starts_with("--") => usage(),
            _ => pos.push(PathBuf::from(a)),
        }
    }
    let [r, t] = pos.as_slice() else { usage() };
    let list = pairs(r, t).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    if list.is_empty() {
        eprintln!("no frames to compare");
        std::process::exit(2);
    }
    std::fs::create_dir_all(&out).unwrap_or_else(|e| {
        eprintln!("{}: {e}", out.display());
        std::process::exit(2)
    });
    let mut report = String::new();
    let _ = writeln!(
        report,
        "# native-diff\n\nReference `{}`, test `{}`. Limits: threshold {}, at most {}% differing, PSNR at least {} dB{}.\n",
        r.display(),
        t.display(),
        l.threshold,
        l.max_over_pct,
        l.min_psnr,
        if l.alpha { ", alpha compared" } else { "" }
    );
    let _ = writeln!(report, "| frame | result | differing % | PSNR dB | max | box |\n| --- | --- | ---: | ---: | ---: | --- |");
    let mut failed = 0;
    for (name, rp, tp) in &list {
        let res = Image::load(rp).and_then(|a| Image::load(tp).and_then(|b| compare(&a, &b, &l)));
        match res {
            Ok((m, heat)) => {
                let ok = m.pass(&l);
                failed += !ok as usize;
                if m.over > 0 {
                    let _ = heat.save(&out.join(format!("heat-{name}")));
                }
                let _ = writeln!(
                    report,
                    "| {name} | {} | {:.3} | {:.1} | {} | {} |",
                    if ok { "pass" } else { "**FAIL**" },
                    m.over_pct,
                    m.psnr,
                    m.max_diff,
                    m.bbox.map_or("".into(), |b| format!("{},{} to {},{}", b[0], b[1], b[2], b[3]))
                );
            }
            Err(e) => {
                failed += 1;
                let _ = writeln!(report, "| {name} | **ERROR** {e} | | | | |");
            }
        }
    }
    let _ = writeln!(report, "\n{} of {} frames failed.", failed, list.len());
    let _ = std::fs::write(out.join("report.md"), &report);
    println!("{} of {} frames failed; report in {}", failed, list.len(), out.join("report.md").display());
    std::process::exit(if failed > 0 { 1 } else { 0 });
}
