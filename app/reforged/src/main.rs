//! Shadow of Rome: Reforged.
//!
//! Phase 0: a headless run of the frame loop. There is no window or renderer
//! yet. It shows the timing model working: "frames" run uncapped (or at
//! `--fps N`) on real delta time, the sim ticks at exactly 60 Hz, and a
//! stand-in movie thread is woken by the 60 Hz VBlank signal.
//!
//! Usage: `reforged [--seconds S] [--fps N]` (`--fps 0` = uncapped).
//!
//! `reforged --replay DUMP.gs.zst [--windowed]` opens the PC renderer in a
//! borderless window at the monitor's resolution and plays a PCSX2 GS dump
//! through it (see `viewer`).

#![forbid(unsafe_code)]
// The game exe opens no console window; the debug exe (debug assertions on)
// keeps its console for the log. Started from a terminal, the game exe
// prints there anyway (`win_sched::attach_console`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use sor_platform::VBlank;
use sor_runtime::FixedStep;
use sor_sim::{TickInput, World};

/// Small pieces of memory are asked for and given back thousands of times a
/// picture and a game step, on several threads: about a tenth of the drawing
/// thread's own time with the system's allocator.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod area_ahead;
mod asset_export;
mod char_import;
mod bootlog;
mod bugreport;
mod win_sched;
mod cheats;
mod coop_hud;
mod crowd_hud;
mod drop_prompt;
mod overlay_paint;
mod picture_log;
mod live_input;
mod load_warm;
mod even_pace;
mod coop_tags;
mod arena_editor;
mod boss_rush;
mod weekly;
mod coop_menu;
mod chapter_unlocks;
mod cursor;
mod debug;
mod audio;
mod difficulty;
mod display;
mod framegen;
mod game;
mod game_options;
mod gpu_timer;
mod icon;
mod perf_overlay;
mod timing;
mod gamepad;
mod input;
mod launcher;
mod loading_facts;
mod launcher_ui;
mod menus;
mod minimap;
mod modern;
mod achievements;
mod gfx_preset;
mod mods;
mod octavian_recap;
mod online;
mod online_test;
mod online_lobby;
mod travel_art;
mod travel_map;
mod travel_menu;
mod trial_card;
mod inbetween;
mod bg_work;
mod pacer;
mod pad;
mod prompts;
mod proton;
mod save_browser;
mod saves;
mod settings_menu;
mod settings_test;
mod play_test;
mod slow_keep;
mod snapshots;
mod starting;
mod startup;
mod pause_screen;
mod title_screen;
mod ui;
mod viewer;
mod vr;
mod vr_hands;

struct Args {
    seconds: f64,
    fps: u32,
    replay: Option<std::path::PathBuf>,
    windowed: bool,
    play: Option<std::path::PathBuf>,
    lenient: bool,
    port_status: Option<std::path::PathBuf>,
    original_boot: bool,
    /// `--save-dir`; `None`: the folder `saves.ini` names.
    save_dir: Option<std::path::PathBuf>,
    no_saves: bool,
    import_saves: Option<std::path::PathBuf>,
    show_save_folder: bool,
    pc_boot: sor_machine::pcboot::PcBoot,
    /// --language or --50hz given: they override display.ini.
    language_set: bool,
    hz_set: bool,
    /// `--install ISO`: set up the game data only.
    install: Option<std::path::PathBuf>,
    /// `--verify-data`: check the installed game data.
    verify_data: bool,
    /// `--timing-demo`: the old headless timing run.
    timing_demo: bool,
    /// A disc image given without a flag (dropped onto the exe).
    dropped: Option<std::path::PathBuf>,
    /// `--enhance movies|textures|all`, `--fast`, `--only IMAGE1/0005`.
    enhance: Option<String>,
    /// `--wide-art`: generate the 16:9 menu art on this PC.
    wide_art: bool,
    /// `--launcher`: show the launcher even when it is switched off.
    show_launcher: bool,
    /// `--extract [textures|models|all]`: export the game's textures and
    /// models for modding (see `sor_extract`).
    extract: Option<String>,
    fast: bool,
    only: Vec<String>,
    /// `--renderer`, `--native`, `--api`, `--vulkan`, `--dx12`, `--debug`:
    /// override `display.ini` and `SOR_*` (see `startup`).
    startup: startup::Cli,
}

fn parse_args() -> Args {
    let mut args = Args {
        seconds: 3.0,
        fps: 240,
        replay: None,
        windowed: false,
        play: None,
        lenient: false,
        port_status: None,
        original_boot: false,
        save_dir: None,
        no_saves: false,
        import_saves: None,
        show_save_folder: false,
        pc_boot: Default::default(),
        language_set: false,
        hz_set: false,
        install: None,
        verify_data: false,
        timing_demo: false,
        dropped: None,
        enhance: None,
        wide_art: false,
        show_launcher: false,
        extract: None,
        fast: false,
        only: Vec::new(),
        startup: Default::default(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if args.startup.take(&a, &mut it) {
            continue;
        }
        match a.as_str() {
            "--seconds" => {
                args.seconds = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(args.seconds)
            }
            "--fps" => args.fps = it.next().and_then(|v| v.parse().ok()).unwrap_or(args.fps),
            "--replay" => args.replay = it.next().map(Into::into),
            "--windowed" => args.windowed = true,
            "--play" => args.play = it.next().map(Into::into),
            "--lenient" => args.lenient = true,
            "--port-status" => args.port_status = it.next().map(Into::into),
            "--original-boot" => args.original_boot = true,
            "--save-dir" => args.save_dir = it.next().map(Into::into),
            "--no-saves" => args.no_saves = true,
            "--import-saves" => args.import_saves = it.next().map(Into::into),
            "--save-folder" => args.show_save_folder = true,
            "--50hz" => {
                args.pc_boot.sixty_hz = false;
                args.hz_set = true;
            }
            "--language" => {
                let v = it.next().unwrap_or_default();
                match sor_machine::pcboot::Language::parse(&v) {
                    Some(l) => {
                        args.pc_boot.language = l;
                        args.language_set = true;
                    }
                    None => eprintln!("unknown language {v}: english, french, german, spanish or italian"),
                }
            }
            "--install" => args.install = it.next().map(Into::into),
            "--verify-data" => args.verify_data = true,
            "--timing-demo" => args.timing_demo = true,
            "--enhance" => args.enhance = it.next(),
            "--wide-art" => args.wide_art = true,
            "--launcher" => args.show_launcher = true,
            "--extract" => {
                let mut what = "all".to_string();
                if let Some(v) = it.next() {
                    if matches!(v.as_str(), "textures" | "models" | "all") {
                        what = v;
                    } else {
                        eprintln!("--extract {v}: use textures, models or all");
                    }
                }
                args.extract = Some(what);
            }
            "--fast" => args.fast = true,
            "--only" => args.only.extend(it.next()),
            "-h" | "--help" => {
                println!("reforged [GAME.iso] [--windowed]   (the launcher: on first run, installs the game from your disc image, then plays)");
                println!("reforged --install GAME.iso   (install the game data into the game folder, then exit)");
                println!("reforged --verify-data   (check the installed game data against the disc it came from)");
                println!("reforged --launcher   (show the launcher window even when it is switched off in launcher.ini)");
                println!("reforged --wide-art   (optional: make 16:9 versions of the menu and briefing pictures on this PC with AI outpainting)");
                println!("reforged --enhance movies|textures|remaster|all [--fast] [--only IMAGE1/0005]   (optional: AI-upscale movies; upscale the game's textures and make PBR maps; remaster: every texture 4x with a game-texture model)");
                println!("reforged --extract [textures|models|all]   (export every texture as id-named PNGs and every model as glTF into the extracted folder, for modding)");
                println!("reforged --timing-demo [--seconds S] [--fps N]   (--fps 0 = uncapped)");
                println!("reforged --replay DUMP.gs.zst [--windowed]   (GS dump viewer)");
                println!("reforged --play GAME.iso|GAME-FOLDER [--windowed] [--lenient] [--port-status PORT_STATUS.md]   (play from a disc image or installed game data)");
                println!("    --language english|french|german|spanish|italian   (default english)");
                println!("    --50hz   run the game's 50 Hz mode instead of 60 Hz");
                println!("    --original-boot   show the language, video-mode and memory-card screens");
                println!("    --save-dir DIR   save folder (default: the one saves.ini names, normally saves beside the game)");
                println!("    --no-saves   play with no memory card");
                println!("    --renderer ps2|native   what draws the game (default: display.ini's renderer)");
                println!("    --native   the native renderer (same as --renderer native)");
                println!("    --native-systems LIST   the native renderer for only these systems (as SOR_NATIVE, e.g. model:native,stage:native)");
                println!("    --api auto|vulkan|dx12   graphics API (also --vulkan, --dx12; default: display.ini's graphics_api)");
                println!("    --debug | --no-debug   debug tools on or off (F2 panel, F3 pause, F4 step, F10 views, F12 draw list)");
                println!("    --render-stats   renderer timing lines in the log");
                println!("reforged --import-saves CARD   copy Shadow of Rome saves from a PCSX2 memory card (.ps2/.mcd file or folder card) or a .psu");
                println!("reforged --save-folder   print where the saves are kept");
                std::process::exit(0);
            }
            other if !other.starts_with('-') && std::path::Path::new(other).is_file() => {
                // Relative to where it was given, before the launcher moves.
                let p = std::path::PathBuf::from(other);
                args.dropped = Some(std::fs::canonicalize(&p).unwrap_or(p));
            }
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }
    args
}

fn main() {
    win_sched::attach_console();
    // `--settings-test SNAPSHOT ...`: the automatic settings test (it runs
    // this exe again as the game, see `settings_test`).
    {
        let mut it = std::env::args().skip(1);
        if it.next().as_deref() == Some("--settings-test") {
            let Some(snap) = it.next() else {
                eprintln!("reforged --settings-test SNAPSHOT [--out DIR] [--game DIR|ISO] [--api vulkan|dx12] [--validation] [--phases rows,setups,pairs,random] [--only TEXT,..] [--frames N] [--quick] [--resume] [--plan-only]");
                std::process::exit(2);
            };
            let a = settings_test::parse(&mut it, snap);
            match settings_test::run(a) {
                Ok(true) => std::process::exit(0),
                Ok(false) => std::process::exit(1),
                Err(e) => {
                    eprintln!("settings test: {e}");
                    std::process::exit(2);
                }
            }
        }
    }
    // `--play-test ...`: the play test (runs this exe again as the game,
    // see `play_test`).
    {
        let mut it = std::env::args().skip(1);
        if it.next().as_deref() == Some("--play-test") {
            let a = play_test::parse(&mut it);
            match play_test::run(a) {
                Ok(true) => std::process::exit(0),
                Ok(false) => std::process::exit(1),
                Err(e) => {
                    eprintln!("play test: {e}");
                    std::process::exit(2);
                }
            }
        }
    }
    bootlog::start();
    // Before any thread starts: the environment is read from many.
    slow_keep::init();
    win_sched::init();
    let mut args = parse_args();
    if args.verify_data {
        if let Err(e) = launcher::verify() {
            launcher::show_error(&e);
            std::process::exit(1);
        }
        return;
    }
    if let Some(what) = args.extract.clone() {
        if let Err(e) = launcher::extract(&what) {
            launcher::show_error(&e);
            std::process::exit(1);
        }
        return;
    }
    if let Some(what) = args.enhance.clone() {
        if let Err(e) = launcher::enhance(&what, args.fast, &args.only) {
            launcher::show_error(&e);
            std::process::exit(1);
        }
        return;
    }
    if args.wide_art {
        if let Err(e) = launcher::wide_art() {
            launcher::show_error(&e);
            std::process::exit(1);
        }
        return;
    }
    if let Some(iso) = args.install.clone() {
        if let Err(e) = launcher::ensure_installed(Some(iso)) {
            launcher::show_error(&e);
            std::process::exit(1);
        }
        return;
    }
    // No --play, --replay or --timing-demo: the launcher. Settings, mods and
    // saves are found beside the exe, wherever it was started from.
    let launch = args.play.is_none() && args.replay.is_none() && !args.timing_demo;
    // Renderer, graphics API and debug tools for this run, from display.ini
    // (beside the game in launcher mode, else the current folder), SOR_*
    // and the command line. Set before any thread starts.
    if launch || args.play.is_some() || args.replay.is_some() {
        let dir = if launch { display::game_folder() } else { std::env::current_dir().unwrap_or_default() };
        startup::apply_from(&dir, &args.startup);
    }
    if launch {
        let folder = display::game_folder();
        if let Err(e) = std::env::set_current_dir(&folder) {
            eprintln!("reforged: {}: {e}", folder.display());
        }
        // The launcher window (settings, install, extras, Play), unless the
        // player switched it off and the game is installed, or a disc image
        // was dropped onto the exe (that installs and plays straight away).
        let installed = sor_install::installed(&launcher::data_dir()).is_ok();
        if args.dropped.is_none() && (args.show_launcher || !installed || launcher_ui::wanted(&folder)) {
            if let Err(e) = launcher_ui::run(folder) {
                launcher::show_error(&e);
                std::process::exit(1);
            }
            return;
        }
        match launcher::ensure_installed(args.dropped.take()) {
            Ok(dir) => args.play = Some(dir),
            Err(e) => {
                launcher::show_error(&e);
                std::process::exit(1);
            }
        }
    }
    // Where the saves live: --save-dir, else saves.ini (by default `saves`
    // beside the exe).
    let start_dir = std::env::current_dir().unwrap_or_default();
    let game_dir = saves::game_dir().unwrap_or_else(|| start_dir.clone());
    let save_settings = saves::SaveSettings::load(&start_dir);
    let save_folder = args.save_dir.clone().unwrap_or_else(|| {
        let f = save_settings.resolve(&game_dir);
        if let Some(note) = saves::migrate_old(&start_dir, &f) {
            println!("{note}");
        }
        f
    });
    if args.show_save_folder {
        println!("{}", save_folder.display());
        return;
    }
    if let Some(from) = args.import_saves.clone() {
        match saves::import(&from, &save_folder, save_settings.backups) {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("reforged: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    args.save_dir = (!args.no_saves).then_some(save_folder);
    if let Some(iso) = args.play.clone() {
        if let Err(e) = game::run(game::GameArgs {
            iso,
            windowed: args.windowed,
            lenient: args.lenient,
            port_status: args.port_status.clone(),
            pc_boot: (!args.original_boot).then_some(args.pc_boot),
            language_set: args.language_set,
            hz_set: args.hz_set,
            save_dir: args.save_dir.clone(),
            save_backups: save_settings.backups,
        }) {
            if launch {
                launcher::show_error(&e);
            } else {
                eprintln!("reforged: {e}");
            }
            std::process::exit(1);
        }
        return;
    }
    if let Some(dump) = args.replay.clone() {
        if let Err(e) = viewer::run(viewer::ViewerArgs {
            dump,
            windowed: args.windowed,
        }) {
            eprintln!("reforged: {e}");
            std::process::exit(1);
        }
        return;
    }
    let vblank = Arc::new(VBlank::new());
    let running = Arc::new(AtomicBool::new(true));

    // Stand-in for the original movie/streaming thread, woken every VBlank.
    let movie = {
        let vblank = Arc::clone(&vblank);
        let running = Arc::clone(&running);
        thread::Builder::new()
            .name("movie".into())
            .spawn(move || {
                let mut seen = 0;
                let mut wakes = 0u64;
                while running.load(Ordering::Relaxed) {
                    let now = vblank.wait_after(seen, Duration::from_millis(100));
                    if now > seen {
                        wakes += 1;
                        seen = now;
                    }
                }
                wakes
            })
            .expect("spawn movie thread")
    };

    let mut world = World::default();
    let mut clock = FixedStep::original();
    let frame_budget =
        (args.fps > 0).then(|| Duration::from_nanos(1_000_000_000 / args.fps as u64));

    let start = Instant::now();
    let run_for = Duration::from_secs_f64(args.seconds);
    let mut last = start;
    let (mut frames, mut ticks, mut clamps) = (0u64, 0u64, 0u64);
    let mut alpha_sum = 0.0f64;

    while last.duration_since(start) < run_for {
        let now = Instant::now();
        let step = clock.advance(now - last);
        last = now;

        for _ in 0..step.ticks {
            // Input is sampled per tick, as late as possible.
            let input = TickInput::default();
            sor_sim::tick(&mut world, &input);
            vblank.signal();
            ticks += 1;
        }
        clamps += step.clamped as u64;

        // Render would draw here, blending the last two sim states by alpha.
        alpha_sum += step.alpha as f64;
        frames += 1;

        if let Some(budget) = frame_budget {
            let spent = now.elapsed();
            if spent < budget {
                thread::sleep(budget - spent);
            }
        }
    }

    let secs = start.elapsed().as_secs_f64();
    running.store(false, Ordering::Relaxed);
    let wakes = movie.join().unwrap_or(0);

    println!("Shadow of Rome: Reforged, headless timing run");
    println!("  wall time      {secs:.3} s");
    println!(
        "  frames         {frames} ({:.1} fps)",
        frames as f64 / secs
    );
    println!("  sim ticks      {ticks} ({:.2} Hz)", ticks as f64 / secs);
    println!("  movie wakes    {wakes} (VBlanks {})", vblank.count());
    println!("  mean alpha     {:.3}", alpha_sum / frames.max(1) as f64);
    println!("  hitch clamps   {clamps}");
    println!("  sim frame      {}", world.frame);
    println!("  state hash     {:016x}", world.state_hash());
}
