//! First-run install and the disc the game plays from.
//!
//! `reforged.exe` on its own is the launcher: if the `game` folder beside it
//! holds installed game data, it plays from that. If not, it asks for the
//! player's disc image (or takes one dropped onto the exe), checks it is the
//! supported disc, extracts it into `game` (see `sor_install`), and then
//! plays. After that the disc image is no longer needed.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use sor_install::ExtractedDisc;
use sor_machine::disc::FileDisc;
use sor_platform::cdvd::Disc;

/// Where installed game data lives: `game` in the game's folder.
pub fn data_dir() -> PathBuf {
    crate::display::game_folder().join("game")
}

/// The disc to play from: an installed `game` folder, or a disc image.
pub fn open_disc(path: &Path) -> Result<Box<dyn Disc + Send>, String> {
    if path.is_dir() {
        let d = ExtractedDisc::open(path)?.read_ahead();
        println!("reforged: playing from the game data in {}", path.display());
        Ok(Box::new(d))
    } else {
        let d = FileDisc::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Box::new(d))
    }
}

/// Prints a progress line that rewrites itself.
fn progress_printer() -> impl FnMut(&str, u64, u64) {
    let start = Instant::now();
    let mut last = (String::new(), u64::MAX);
    move |what: &str, done: u64, total: u64| {
        let pct = if total == 0 { 0 } else { done * 100 / total };
        if what == last.0 && pct == last.1 {
            return;
        }
        if what != last.0 && !last.0.is_empty() {
            println!();
        }
        last = (what.to_string(), pct);
        let gb = |b: u64| b as f64 / 1e9;
        let secs = start.elapsed().as_secs();
        print!(
            "\r  {what}: {pct:3}%  ({:.1} of {:.1} GB, {}:{:02})   ",
            gb(done),
            gb(total),
            secs / 60,
            secs % 60
        );
        let _ = std::io::stdout().flush();
    }
}

/// Makes sure game data is installed and returns the folder to play from.
/// `iso`: a disc image given on the command line (or dropped on the exe).
pub fn ensure_installed(iso: Option<PathBuf>) -> Result<PathBuf, String> {
    let dir = data_dir();
    match sor_install::installed(&dir) {
        Ok(_) => return Ok(dir),
        // A folder we may not read (permissions, antivirus, another program
        // holding it): say so and leave it alone.
        Err(e) if dir.exists() && std::fs::File::open(dir.join("manifest.txt")).is_err_and(|io| io.kind() != std::io::ErrorKind::NotFound) => {
            return Err(format!(
                "Could not read the installed game data: {e}\n\nCheck that no other program \
                 is using the game folder ({}) and that your account can read it.",
                dir.display()
            ));
        }
        Err(e) if dir.exists() => {
            // Damaged or from an older version: keep it aside, install again.
            let aside = dir.with_extension("damaged");
            let _ = std::fs::remove_dir_all(&aside);
            println!("reforged: {e}");
            std::fs::rename(&dir, &aside).map_err(|err| {
                format!("{e}\n\nCould not move {} aside to install again: {err}", dir.display())
            })?;
            println!("reforged: moved it to {} and installing again", aside.display());
        }
        Err(_) => {}
    }
    let iso = match iso {
        Some(p) => p,
        None => pick_iso().ok_or(
            "No disc image chosen. Shadow of Rome: Reforged needs your own copy of the game: \
             start it again and choose your Shadow of Rome .iso (PAL, SLES-52950).",
        )?,
    };
    println!("Shadow of Rome: Reforged: first-time setup");
    println!("  Disc image: {}", iso.display());
    println!("  Installing to: {}", dir.display());
    println!("  This copies about 4.7 GB and takes a minute or two.");
    let mut p = progress_printer();
    let started = Instant::now();
    sor_install::install(&iso, &dir, &mut p)?;
    println!();
    let m = sor_install::installed(&dir)?;
    let exact = if sor_install::is_reference_dump(&m.iso_sha1) {
        "an exact match for the retail disc"
    } else {
        "the game files match the retail disc"
    };
    println!(
        "  Done in {} s: {exact}. The game now runs from {} and no longer needs the disc image.",
        started.elapsed().as_secs(),
        dir.display()
    );
    offer_delete(&iso);
    Ok(dir)
}

/// Checks the installed data sector by sector against the disc it came from.
pub fn verify() -> Result<(), String> {
    let dir = data_dir();
    let mut p = progress_printer();
    sor_install::verify(&dir, &mut p)?;
    println!();
    println!("reforged: the game data in {} is intact", dir.display());
    Ok(())
}

#[cfg(windows)]
fn pick_iso() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Shadow of Rome: Reforged - choose your Shadow of Rome disc image")
        .add_filter("Disc image (*.iso)", &["iso", "ISO"])
        .add_filter("All files", &["*"])
        .pick_file()
}

#[cfg(not(windows))]
fn pick_iso() -> Option<PathBuf> {
    eprintln!("reforged: give your disc image on the command line: reforged GAME.iso");
    None
}

#[cfg(windows)]
fn offer_delete(iso: &Path) {
    if no_dialogs() {
        println!("  You can delete {} now if you like.", iso.display());
        return;
    }
    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
    let name = iso.file_name().map_or_else(|| iso.display().to_string(), |n| n.to_string_lossy().into_owned());
    let r = MessageDialog::new()
        .set_level(MessageLevel::Info)
        .set_title("Shadow of Rome: Reforged")
        .set_description(format!(
            "The game is installed and no longer needs your disc image.\n\n\
             Delete \"{name}\" now to free 4.7 GB?\n\n\
             Choose No to keep it (for an emulator, or as a backup)."
        ))
        .set_buttons(MessageButtons::YesNo)
        .show();
    if r == MessageDialogResult::Yes {
        match std::fs::remove_file(iso) {
            Ok(()) => println!("  Deleted {}", iso.display()),
            Err(e) => println!("  Could not delete {}: {e}", iso.display()),
        }
    }
}

#[cfg(not(windows))]
fn offer_delete(iso: &Path) {
    println!("  You can delete {} now if you like.", iso.display());
}

/// Set by the launcher on jobs whose output it shows itself: no message
/// windows (they want a mouse).
pub const NO_DIALOGS: &str = "SOR_NO_DIALOGS";

#[cfg(windows)]
fn no_dialogs() -> bool {
    std::env::var_os(NO_DIALOGS).is_some()
}

/// Shows an error the player will see even when the console closes.
pub fn show_error(msg: &str) {
    eprintln!("reforged: {msg}");
    #[cfg(windows)]
    if !no_dialogs() {
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Shadow of Rome: Reforged")
            .set_description(msg)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

/// Why an extra does not run under Wine / Proton (its tools are set up with
/// PowerShell or Python).
pub const WINDOWS_ONLY: &str = "Made on a Windows PC: copy its mods folder here (movies: game\\movies-hd).";

/// `--enhance movies|textures|all`: the optional enhance steps (see
/// `sor_enhance`). Downloads the upscaler and FFmpeg on first use.
pub fn enhance(what: &str, fast: bool, only: &[String]) -> Result<(), String> {
    let folder = crate::display::game_folder();
    let _ = std::env::set_current_dir(&folder);
    if what == "remaster" {
        return remaster(&folder, only);
    }
    let (movies, textures) = match what {
        "movies" => (true, false),
        "textures" => (false, true),
        "all" => (true, true),
        other => return Err(format!("--enhance {other}: use movies, textures, remaster or all")),
    };
    if crate::proton::wine() {
        return Err(WINDOWS_ONLY.into());
    }
    let model = if fast { sor_enhance::Model::Fast } else { sor_enhance::Model::Quality };
    let mut log = |m: &str| println!("{m}");
    let tools = sor_enhance::Tools::setup(&folder.join("enhance-tools"), &mut log)?;
    println!("Upscaler: {}", tools.esrgan.display());
    println!("Encoder:  {}", tools.ffmpeg.display());
    if movies {
        let game = ensure_installed(None)?;
        let mut opt = sor_enhance::MovieOptions { model, ..Default::default() };
        for o in only {
            let id = o.trim_start_matches("IMAGE").replace('\\', "/");
            let parsed = id.split_once('/').and_then(|(b, i)| Some((b.parse().ok()?, i.parse().ok()?)));
            match parsed {
                Some(x) => opt.only.push(x),
                None => return Err(format!("--only {o}: use IMAGE1/0005")),
            }
        }
        println!("Enhancing movies into {} (resumes where it stopped; close the window to pause)", game.join("movies-hd").display());
        let mut p = progress_printer();
        sor_enhance::movies(&game, &tools, &opt, &mut |m| println!("\n{m}"), &mut p)?;
        println!("\nHD movies done. They play when display.ini has movies = hd (the default once they exist).");
    }
    if textures {
        let mods = folder.join("mods");
        // The textures to enhance: a texture dump made while playing, if
        // there is one, else every texture of the game, exported from the
        // game files first (no need to play through anything).
        let dump = mods.join("_dump").join("textures");
        let src = if sor_enhance::has_pngs(&dump) {
            println!("Using the texture dump in {}", dump.display());
            dump
        } else {
            let out = extract_dir();
            let src = out.join("textures");
            if !sor_enhance::has_pngs(&src) {
                println!("Exporting every texture from the game files into {} first", src.display());
                let game = ensure_installed(None)?;
                export(&game, &out, sor_extract::What { textures: true, models: false })?;
            }
            src
        };
        let mut p = progress_printer();
        let n = sor_enhance::textures(&src, &mods, &tools, model, &mut |m| println!("{m}"), &mut p)?;
        println!(
            "\n{n} textures enhanced into {}. Turn it on or off in mods\\load-order.txt.",
            mods.join(sor_enhance::TEXTURE_MOD).display()
        );
    }
    Ok(())
}

/// `--enhance remaster`: the remastered texture set (`sor_enhance::remaster`):
/// every texture of the game, exported first if needed, upscaled 4x by a
/// model trained on game textures, on this PC's GPU. `only`: parts of
/// texture paths (e.g. `stage04` or an id) to do just those.
fn remaster(folder: &Path, only: &[String]) -> Result<(), String> {
    let mut log = |m: &str| println!("{m}");
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let tools = sor_enhance::remaster::RemasterTools::setup(&folder.join("enhance-tools"), exe_dir.as_deref(), &mut log)?;
    let out = extract_dir();
    let src = out.join("textures");
    if !sor_enhance::has_pngs(&src) {
        println!("Exporting every texture from the game files into {} first", src.display());
        let game = ensure_installed(None)?;
        export(&game, &out, sor_extract::What { textures: true, models: false })?;
    }
    let mods = folder.join("mods");
    // A worker: one share of the textures, then exit (see below).
    if let Some(limit) = std::env::var(REMASTER_WORKER).ok().and_then(|v| v.parse::<usize>().ok()) {
        let mut p = progress_printer();
        sor_enhance::remaster::remaster(&src, &mods, &tools, only, limit, &mut |m| println!("{m}"), &mut p)?;
        return Ok(());
    }
    // The GPU runtime's memory grows with every texture until Windows ends
    // the process without a word (a few hundred textures in), so the work
    // runs in a row of short worker processes, each starting fresh.
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let first = sor_enhance::remaster::left(&src, &mods, only);
    let started = Instant::now();
    let mut stuck = 0;
    loop {
        let before = sor_enhance::remaster::left(&src, &mods, only);
        if before == 0 {
            break;
        }
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("--enhance").arg("remaster");
        for o in only {
            cmd.arg("--only").arg(o);
        }
        let status = cmd.env(REMASTER_WORKER, REMASTER_SHARE.to_string()).status().map_err(|e| format!("{}: {e}", exe.display()))?;
        let after = sor_enhance::remaster::left(&src, &mods, only);
        println!();
        if after < before {
            stuck = 0;
            if !status.success() {
                println!("  (the worker stopped early, {status}; carrying on with a fresh one)");
            }
        } else {
            stuck += 1;
            if stuck >= 2 {
                return Err(format!("Remastering made no progress twice in a row ({status}); {after} textures are left. Run it again to retry."));
            }
        }
    }
    println!(
        "\n{first} textures remastered in {} s into {}. Choose them in F1 > Display > World > Textures.",
        started.elapsed().as_secs(),
        mods.join(sor_enhance::remaster::REMASTER_MOD).display()
    );
    Ok(())
}

/// Set on a remaster worker process: how many textures it does.
const REMASTER_WORKER: &str = "SOR_REMASTER_WORKER";
const REMASTER_SHARE: usize = 100;

/// Where `--extract` and the menu's export put the game's assets.
pub fn extract_dir() -> PathBuf {
    crate::display::game_folder().join("extracted")
}

/// Runs the exporter with a progress line (see `sor_extract::export_all`).
fn export(game: &Path, out: &Path, what: sor_extract::What) -> Result<sor_extract::Done, String> {
    let mut last = (String::new(), u64::MAX);
    let started = Instant::now();
    let r = sor_extract::export_all(game, out, what, &mut |stage, done, total| {
        let pct = (done * 100 / total.max(1)) as u64;
        if stage != last.0 || pct != last.1 {
            if stage != last.0 && !last.0.is_empty() {
                println!();
            }
            last = (stage.to_string(), pct);
            print!("\r  {stage}: {pct:3}%   ");
            let _ = std::io::stdout().flush();
        }
    });
    println!();
    let d = r?;
    println!("  {} textures and {} models in {} s", d.textures, d.models, started.elapsed().as_secs());
    Ok(d)
}

/// `--extract textures|models|all`: every texture as PNGs named by the id
/// texture packs use, and every model as glTF, sorted into UI, levels,
/// enemies and NPCs, weapons and armour, and the player.
pub fn extract(what: &str) -> Result<(), String> {
    let game = ensure_installed(None)?;
    let out = extract_dir();
    let what = sor_extract::What { textures: what != "models", models: what != "textures" };
    println!("Exporting the game's assets into {} (from {})", out.display(), game.display());
    export(&game, &out, what)?;
    println!("Done. See {} for what is where and how to use it in a mod.", out.join("README.txt").display());
    Ok(())
}

/// The mod folder `--wide-art` writes the 16:9 pictures into.
pub const WIDE_ART_MOD: &str = "widescreen-pictures";

/// `--wide-art`: makes 16:9 versions of the game's full-screen 4:3 pictures
/// on this PC, from the player's own installed game: exports the textures
/// if needed, then runs the outpainting script in `tools\wide-art` (SDXL
/// inpainting through Python; the script sets up its own environment on
/// first use). The pictures go into `mods\widescreen-pictures\wide-art`.
/// Nothing game-derived ships with the release: it is all made here.
pub fn wide_art() -> Result<(), String> {
    let folder = crate::display::game_folder();
    let _ = std::env::set_current_dir(&folder);
    let game = ensure_installed(None)?;
    let out = extract_dir();
    let src = out.join("textures");
    if !src.join("ui").is_dir() {
        println!("Exporting the game's textures into {} first", src.display());
        export(&game, &out, sor_extract::What { textures: true, models: false })?;
    }
    let tools = folder.join("tools").join("wide-art");
    let mod_dir = folder.join("mods").join(WIDE_ART_MOD);
    let status = if cfg!(windows) {
        let script = tools.join("generate.bat");
        if !script.is_file() {
            return Err(format!("{} is missing: download the release again", script.display()));
        }
        std::process::Command::new(&script).arg(&src).arg(&mod_dir).status()
    } else {
        std::process::Command::new("python3")
            .arg(tools.join("generate_wide_art.py"))
            .arg(&src)
            .arg(&mod_dir)
            .arg("--keep")
            .arg(tools.join("keep.csv"))
            .status()
    };
    match status {
        Ok(s) if s.success() => {
            println!("16:9 menu art is in {}. In game: F1 > Display > Menu screens.", mod_dir.join("wide-art").display());
            Ok(())
        }
        Ok(s) => Err(format!("the 16:9 menu art generator stopped ({s})")),
        Err(e) => Err(format!("could not run the 16:9 menu art generator: {e}")),
    }
}
