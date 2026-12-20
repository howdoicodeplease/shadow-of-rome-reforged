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
//!
//! `sor-extract --hd-auto GAME_FOLDER OUT [--levels N] [--all]`: automatic
//! detailed models (subdivided, rounded) of the player and every enemy and
//! NPC (`--all`: every character/prop model) into OUT (a mod's
//! `hd-meshes` folder).
//!
//! `sor-extract --character GAME_FOLDER MODEL agrippa|octavianus MODS/<id>
//! [--name NAME] [--atlas SIZE]`: any rigged humanoid (glTF, GLB, VRM) made
//! into a look mod for that character: fitted to the game skeleton, own
//! textures, chosen in F1 (renderer only).

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pos: Vec<&String> = a.iter().filter(|x| !x.starts_with("--")).collect();
    if a.iter().any(|x| x == "--hd-auto") {
        let pos: Vec<&String> = {
            let mut v = Vec::new();
            let mut skip = false;
            for x in &a {
                if skip {
                    skip = false;
                } else if x == "--levels" {
                    skip = true;
                } else if !x.starts_with("--") {
                    v.push(x);
                }
            }
            v
        };
        if pos.len() < 2 {
            eprintln!("usage: sor-extract --hd-auto GAME_FOLDER OUT [--levels 1-3] [--all]");
            std::process::exit(2);
        }
        let levels = a.iter().position(|x| x == "--levels").and_then(|i| a.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(2);
        let all = a.iter().any(|x| x == "--all");
        let game = std::path::Path::new(pos[0]);
        let out = std::path::Path::new(pos[1]);
        let names = std::fs::read(game.join("disc").join("SLES_529.50")).map(|e| sor_extract::pack::file_names(&e)).unwrap_or_default();
        let files: Vec<usize> = (0..622).filter(|n| game.join("IMAGE0").join(format!("{n:04}.bin")).exists()).collect();
        if let Err(e) = std::fs::create_dir_all(out) {
            eprintln!("{}: {e}", out.display());
            std::process::exit(1);
        }
        // A mod of its own when OUT is `mods/<mod>/hd-meshes`.
        if let Some(m) = out.parent().filter(|_| out.file_name().is_some_and(|n| n == "hd-meshes")) {
            let toml = m.join("mod.toml");
            if !toml.is_file() {
                let id = m.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "hd-auto".into());
                let text = format!(
                    "# Made by sor-extract --hd-auto: smoother, subdivided versions of the game's\n\
                     # character models, drawn instead of the originals when F1 > Display >\n\
                     # Detailed models is on. Hand-made remakes in a mod lower in\n\
                     # mods/load-order.txt win over these.\n\
                     [mod]\nid = \"{id}\"\nname = \"Detailed models (automatic)\"\nversion = \"1.0.0\"\nauthor = \"Shadow of Rome: Reforged sor-extract\"\n\
                     description = \"Rounder, subdivided player and enemy models (renderer only).\"\ngameplay = false\napi = 1\n"
                );
                if let Err(e) = std::fs::write(&toml, text) {
                    eprintln!("{}: {e}", toml.display());
                }
            }
        }
        let opt = sor_extract::hdauto::Options { levels, ..Default::default() };
        let mut done = std::collections::HashSet::new();
        let (mut models, mut meshes, mut tris_in, mut tris_out) = (0usize, 0usize, 0usize, 0usize);
        let r = sor_extract::models::scan(
            &names,
            &files,
            &mut |n| std::fs::read(game.join("IMAGE0").join(format!("{n:04}.bin"))).ok(),
            &mut |d, t| eprint!("\rmodels: {}%  ", d * 100 / t.max(1)),
            &mut |f| {
                let m = f.entry.model.to_ascii_lowercase();
                if !f.entry.first || !(all || m.starts_with("player/") || m.starts_with("enemies-and-npcs/")) {
                    return Ok(());
                }
                models += 1;
                for g in sor_extract::hdmesh::groups(&f.link.data) {
                    tris_in += sor_extract::hdauto::triangles(&g.mesh).len();
                }
                for (h, mesh) in sor_extract::hdauto::refine_model(&f.link.data, opt) {
                    if !done.insert(h) {
                        continue;
                    }
                    tris_out += mesh.vertices.len() / 3;
                    let p = out.join(sor_native::hdmesh::file_name(h));
                    std::fs::write(&p, sor_native::hdmesh::encode(&mesh)).map_err(|e| format!("{}: {e}", p.display()))?;
                    meshes += 1;
                }
                Ok(())
            },
        );
        eprintln!();
        if let Err(e) = r {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        eprintln!("{models} model(s), {meshes} detailed mesh file(s): {tris_in} triangles -> {tris_out}");
        std::process::exit(0);
    }
    if a.iter().any(|x| x == "--targets") {
        // The enemies/NPCs a model can be imported as (the game's F1 list).
        match pos.first().map(|g| sor_extract::humanoid::targets(std::path::Path::new(g))) {
            Some(Ok(t)) => {
                println!("{}", t.join(" "));
                std::process::exit(0);
            }
            Some(Err(e)) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
            None => {
                eprintln!("usage: sor-extract --targets GAME_FOLDER");
                std::process::exit(2);
            }
        }
    }
    if a.iter().any(|x| x == "--character") {
        if pos.len() < 4 {
            eprintln!("usage: sor-extract --character GAME_FOLDER MODEL(.glb|.gltf|.vrm) agrippa|octavianus|chNN MODS/<id> [--name NAME] [--atlas SIZE]");
            std::process::exit(2);
        }
        let flag = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
        let Some(character) = sor_extract::humanoid::Character::parse(pos[2]) else {
            eprintln!("error: character must be agrippa, octavianus or an enemy/NPC folder name like ch05, not {}", pos[2]);
            std::process::exit(2);
        };
        let opt = sor_extract::humanoid::Options {
            character,
            name: flag("--name"),
            atlas: flag("--atlas").and_then(|s| s.parse().ok()).unwrap_or(2048),
        };
        match sor_extract::humanoid::import(std::path::Path::new(pos[0]), std::path::Path::new(pos[1]), std::path::Path::new(pos[3]), &opt) {
            Ok(r) => {
                for l in &r.log {
                    eprintln!("{l}");
                }
                eprintln!("{} outfit(s), {} detailed mesh file(s)", r.outfits.len(), r.meshes);
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
    }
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
