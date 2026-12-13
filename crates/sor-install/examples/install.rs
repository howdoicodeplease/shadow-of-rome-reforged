//! `install GAME.iso DEST` then verifies DEST; `install --verify DEST` only checks.
use std::path::Path;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut last = 0u64;
    let mut p = |w: &str, d: u64, t: u64| {
        let pct = d * 100 / t.max(1);
        if pct / 10 != last / 10 { eprintln!("{w}: {pct}%"); last = pct; }
    };
    let t = std::time::Instant::now();
    if a[0] != "--verify" {
        match sor_install::install(Path::new(&a[0]), Path::new(&a[1]), &mut p) {
            Ok(c) => eprintln!("installed {} files in {:?}", c.files.len(), t.elapsed()),
            Err(e) => { eprintln!("install failed: {e}"); std::process::exit(1) }
        }
    }
    let t = std::time::Instant::now();
    match sor_install::verify(Path::new(&a[1]), &mut p) {
        Ok(()) => eprintln!("verify OK (rebuilt disc SHA-1 matches the image) in {:?}", t.elapsed()),
        Err(e) => { eprintln!("verify failed: {e}"); std::process::exit(1) }
    }
}
