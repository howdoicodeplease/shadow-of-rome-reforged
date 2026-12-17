//! `sor-matgen`: full PBR material sets for every extracted texture.
//!
//! ```text
//! sor-matgen [--game DIR] [--only PREFIX[,PREFIX..]] [--force] [--preview]
//!            [--map-size N] [--extracted DIR] [--enhanced DIR] [--out DIR]
//!            [--threads N]
//! ```
//!
//! Defaults (from the game folder, `.` unless --game): reads
//! `extracted/textures` (made by F1 > Game > Modding > Export textures and
//! models, or `reforged --extract`), takes the upscaled colour from
//! `mods/enhanced-textures/textures` when the enhance step made one, and
//! writes the maps-only mod `mods/pbr-materials` (`_albedo _normal
//! _roughness _metal _ao _height _sss`, at most --map-size wide, default
//! 512; 0 = as big as the colour). The colour stays where it is. `mods/pbr-materials/materials.txt`
//! holds hand corrections (see `sor_matgen::Overrides`). Resumes: textures
//! whose `_albedo` exists are skipped unless --force.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use sor_matgen::{
    build, colour_source, preview_classes, preview_lit, read_index, read_png_rgba, write_png,
    write_set, Entry, Kind, Overrides,
};

const MOD_ID: &str = "pbr-materials";

struct Args {
    extracted: PathBuf,
    enhanced: Option<PathBuf>,
    out: PathBuf,
    only: Vec<String>,
    force: bool,
    preview: bool,
    threads: usize,
    map_size: u32,
}

fn args() -> Result<Args, String> {
    let mut game = PathBuf::from(".");
    let (mut extracted, mut enhanced, mut out) = (None, None, None);
    let (mut only, mut force, mut preview, mut threads) = (Vec::new(), false, false, 0usize);
    let mut map_size = 512u32;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game" => game = PathBuf::from(val()?),
            "--extracted" => extracted = Some(PathBuf::from(val()?)),
            "--enhanced" => enhanced = Some(PathBuf::from(val()?)),
            "--out" => out = Some(PathBuf::from(val()?)),
            "--only" => {
                only = val()?
                    .split(',')
                    .map(|s| s.trim().replace('\\', "/"))
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            "--threads" => threads = val()?.parse().map_err(|_| "bad --threads")?,
            "--map-size" => map_size = val()?.parse().map_err(|_| "bad --map-size")?,
            "--force" => force = true,
            "--preview" => preview = true,
            "-h" | "--help" => {
                println!(
                    "{}",
                    include_str!("main.rs")
                        .lines()
                        .take_while(|l| l.starts_with("//!"))
                        .map(|l| l.trim_start_matches("//!").trim_start_matches(' '))
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                std::process::exit(0);
            }
            _ => return Err(format!("unknown argument {a} (try --help)")),
        }
    }
    let extracted = extracted.unwrap_or_else(|| game.join("extracted").join("textures"));
    let enhanced = enhanced
        .or_else(|| Some(game.join("mods").join("enhanced-textures").join("textures")))
        .filter(|p| p.is_dir());
    let out = out.unwrap_or_else(|| game.join("mods").join(MOD_ID));
    let threads = if threads == 0 {
        std::thread::available_parallelism().map_or(4, |n| n.get())
    } else {
        threads
    };
    Ok(Args {
        extracted,
        enhanced,
        out,
        only,
        force,
        preview,
        threads,
        map_size,
    })
}

fn write_mod_toml(out: &Path) -> Result<(), String> {
    let p = out.join("mod.toml");
    if p.is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    std::fs::write(
        &p,
        "# Made by sor-matgen from extracted/textures (and the enhanced-textures\n\
         # upscales when present): material maps for every texture, no colour.\n\
         # Keep it after enhanced-textures in mods/load-order.txt so its maps\n\
         # win. Hand corrections: materials.txt.\n\
         [mod]\nid = \"pbr-materials\"\nname = \"PBR materials (albedo, normal, roughness, metal, AO, height, subsurface)\"\n\
         version = \"1.0.0\"\nauthor = \"Shadow of Rome: Reforged sor-matgen\"\n\
         description = \"Full material sets for the native renderer's PBR and skin shading.\"\ngameplay = false\napi = 1\n",
    )
    .map_err(|e| e.to_string())?;
    let mt = out.join("materials.txt");
    if !mt.is_file() {
        std::fs::write(
            &mt,
            "# Hand corrections for sor-matgen. One per line:\n\
             #   <texture id> = <class> [roughness=N] [metal=N] [sss=N] [relief=N]\n\
             #   <texture id> x0 y0 x1 y1 = <class> ...   (a box, 0..1 texture coords; later lines win)\n\
             # Classes: skin hair cloth leather metal gold wood stone marble sand foliage plaster\n\
             # Then run sor-matgen --only <id> --force --preview and look in preview/.\n",
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("sor-matgen: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let a = args()?;
    let csv = std::fs::read_to_string(a.extracted.join("index.csv")).map_err(|e| {
        format!(
            "{}: {e} (export textures first: F1 > Game > Modding > Export textures and models)",
            a.extracted.join("index.csv").display()
        )
    })?;
    let entries: Vec<Entry> = read_index(&csv)
        .into_iter()
        .filter(|e| Kind::of_folder(&e.folder) != Kind::Other)
        .filter(|e| {
            a.only.is_empty()
                || a.only
                    .iter()
                    .any(|p| e.folder.starts_with(p.as_str()) || format!("{:016x}", e.id) == *p)
        })
        .collect();
    write_mod_toml(&a.out)?;
    let overrides = Overrides::load(&a.out.join("materials.txt"))?;
    let tex_out = a.out.join("textures");
    let prev_out = a.out.join("preview");
    println!(
        "sor-matgen: {} textures, colour from {}, out {}",
        entries.len(),
        a.enhanced
            .as_deref()
            .map_or("extracted originals".to_string(), |p| format!(
                "{} (else originals)",
                p.display()
            )),
        a.out.display()
    );
    let next = AtomicUsize::new(0);
    let (made, skipped) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let errors = Mutex::new(Vec::new());
    let stats = Mutex::new(std::collections::BTreeMap::<&'static str, f64>::new());
    std::thread::scope(|s| {
        for _ in 0..a.threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(e) = entries.get(i) else { break };
                let stem = format!("{:016x}", e.id);
                let dir = tex_out.join(&e.folder);
                if !a.force && dir.join(format!("{stem}_albedo.png")).is_file() {
                    skipped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let r = (|| -> Result<(), String> {
                    let src = colour_source(e, &a.extracted, a.enhanced.as_deref());
                    let (w, h, rgba) = read_png_rgba(&src)?;
                    let (w, h, rgba) = sor_matgen::shrink_to(w, h, rgba, a.map_size);
                    let set = build(e.id, w, h, &rgba, Kind::of_folder(&e.folder), &overrides);
                    {
                        let mut st = stats.lock().unwrap_or_else(|p| p.into_inner());
                        for (c, share) in set.class_shares() {
                            *st.entry(c.name()).or_default() += f64::from(share) * f64::from(w * h);
                        }
                    }
                    if a.preview {
                        std::fs::create_dir_all(&prev_out).map_err(|e| e.to_string())?;
                        let lit = preview_lit(&set, [-0.5, -0.5, 0.7]);
                        let cls = preview_classes(&set);
                        // colour | lit | classes, side by side
                        let rgb: Vec<u8> = rgba
                            .chunks_exact(4)
                            .flat_map(|p| [p[0], p[1], p[2]])
                            .collect();
                        let mut sheet = Vec::with_capacity((w * h * 9) as usize);
                        for y in 0..h as usize {
                            let row =
                                |v: &[u8]| v[y * w as usize * 3..(y + 1) * w as usize * 3].to_vec();
                            sheet.extend(row(&rgb));
                            sheet.extend(row(&lit));
                            sheet.extend(row(&cls));
                        }
                        write_png(
                            &prev_out.join(format!("{stem}.png")),
                            w * 3,
                            h,
                            png::ColorType::Rgb,
                            &sheet,
                        )?;
                    }
                    write_set(&dir, &stem, &set)
                })();
                match r {
                    Ok(()) => {
                        let n = made.fetch_add(1, Ordering::Relaxed) + 1;
                        if n % 100 == 0 {
                            println!("  {n} / {}", entries.len());
                        }
                    }
                    Err(err) => errors
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .push(format!("{stem}: {err}")),
                }
            });
        }
    });
    let errors = errors.into_inner().unwrap_or_default();
    for e in errors.iter().take(20) {
        eprintln!("  error {e}");
    }
    let st = stats.into_inner().unwrap_or_default();
    let total: f64 = st.values().sum();
    if total > 0.0 {
        let mut v: Vec<_> = st.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!(
            "texel classes: {}",
            v.iter()
                .map(|(c, n)| format!("{c} {:.1}%", n / total * 100.0))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    println!(
        "sor-matgen: made {}, already done {}, errors {}",
        made.into_inner(),
        skipped.into_inner(),
        errors.len()
    );
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("{} textures failed", errors.len()))
    }
}
