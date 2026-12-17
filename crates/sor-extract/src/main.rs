//! `sor-extract GAME_FOLDER OUT [--no-models] [--no-textures]`: every
//! texture and model of the installed game, sorted into folders. The same
//! as `reforged --extract`.
//!
//! `sor-extract --import GAME_FOLDER MODELS_DIR OUT`: builds the game files
//! for the edited models in MODELS_DIR (a mod's `models` folder) into
//! OUT/IMAGE0/NNNN.bin, as the mod loader does at start.
//!
//! `sor-extract --hd GAME_FOLDER HD_MODELS_DIR OUT`: builds the detailed
//! models in HD_MODELS_DIR (a mod's `hd-models` folder, laid out like the
//! export) into OUT (that mod's `hd-meshes` folder): drawn by the renderer
//! in place of the originals when "Detailed models" is on.

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pos: Vec<&String> = a.iter().filter(|x| !x.starts_with("--")).collect();
    if a.iter().any(|x| x == "--hd") {
        if pos.len() < 3 {
            eprintln!("usage: sor-extract --hd GAME_FOLDER HD_MODELS_DIR OUT");
            std::process::exit(2);
        }
        let game = std::path::Path::new(pos[0]);
        let names = std::fs::read(game.join("disc").join("SLES_529.50")).map(|e| sor_extract::pack::file_names(&e)).unwrap_or_default();
        let files: Vec<usize> = (0..622).filter(|n| game.join("IMAGE0").join(format!("{n:04}.bin")).exists()).collect();
        let swaps = sor_extract::swap::find(std::path::Path::new(pos[1]));
        let o = sor_extract::hdmesh::build(
            &names,
            &files,
            &mut |n| std::fs::read(game.join("IMAGE0").join(format!("{n:04}.bin"))).ok(),
            &swaps,
            std::path::Path::new(pos[2]),
            &mut |_, _| {},
        );
        for l in &o.log {
            eprintln!("{l}");
        }
        for e in &o.errors {
            eprintln!("error: {e}");
        }
        eprintln!("{} detailed mesh file(s) written from {} model(s)", o.written, swaps.len());
        std::process::exit(i32::from(!o.errors.is_empty()));
    }
    if a.iter().any(|x| x == "--import") {
        if pos.len() < 3 {
            eprintln!("usage: sor-extract --import GAME_FOLDER MODELS_DIR OUT");
            std::process::exit(2);
        }
        let game = std::path::Path::new(pos[0]);
        let names = std::fs::read(game.join("disc").join("SLES_529.50")).map(|e| sor_extract::pack::file_names(&e)).unwrap_or_default();
        let files: Vec<usize> = (0..622).filter(|n| game.join("IMAGE0").join(format!("{n:04}.bin")).exists()).collect();
        let swaps = sor_extract::swap::find(std::path::Path::new(pos[1]));
        let o = sor_extract::swap::build(&names, &files, &mut |n| std::fs::read(game.join("IMAGE0").join(format!("{n:04}.bin"))).ok(), &swaps, &mut |_, _| {});
        let dir = std::path::Path::new(pos[2]).join("IMAGE0");
        let _ = std::fs::create_dir_all(&dir);
        for l in &o.log {
            eprintln!("{l}");
        }
        for b in &o.built {
            let p = dir.join(format!("{:04}.bin", b.file));
            if let Err(e) = std::fs::write(&p, &b.bytes) {
                eprintln!("{}: {e}", p.display());
            }
        }
        for e in &o.errors {
            eprintln!("error: {e}");
        }
        eprintln!("{} file(s) built", o.built.len());
        std::process::exit(i32::from(!o.errors.is_empty()));
    }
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
