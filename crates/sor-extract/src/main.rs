//! `sor-extract GAME_FOLDER OUT [--no-models] [--no-textures]`: every
//! texture and model of the installed game, sorted into folders. The same
//! as `reforged --extract`.

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pos: Vec<&String> = a.iter().filter(|x| !x.starts_with("--")).collect();
    if pos.len() < 2 {
        eprintln!("usage: sor-extract GAME_FOLDER OUT [--no-models] [--no-textures]   (GAME_FOLDER = the installed game/ folder)");
        std::process::exit(2);
    }
    let what = sor_extract::What { textures: !a.iter().any(|x| x == "--no-textures"), models: !a.iter().any(|x| x == "--no-models") };
    let t0 = std::time::Instant::now();
    let mut last = (String::new(), usize::MAX);
    let r = sor_extract::export_all(std::path::Path::new(pos[0]), std::path::Path::new(pos[1]), what, &mut |s, d, t| {
        let pct = d * 100 / t.max(1);
        if (s, pct) != (last.0.as_str(), last.1) {
            if s != last.0 && !last.0.is_empty() {
                eprintln!();
            }
            last = (s.to_string(), pct);
            eprint!("\r{s}: {pct}%  ");
        }
    });
    match r {
        Ok(d) => eprintln!("\n{} textures and {} models written in {:.1} s", d.textures, d.models, t0.elapsed().as_secs_f64()),
        Err(e) => {
            eprintln!("\nsor-extract: {e}");
            std::process::exit(1)
        }
    }
}
