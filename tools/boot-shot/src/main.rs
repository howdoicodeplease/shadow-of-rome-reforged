//! `boot-shot --partial IMG RANGES | --iso GAME.iso --elf ELF --out DIR
//!            --frames N --every K [--lenient] [--pc-boot] [--press FRAME:BUTTONS ...]`
//!
//! Boots headless, feeds the live GS/VIF packets through sor-gfx and
//! sor-render, and writes every K-th presented frame as PNG.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use sor_machine::disc::{FileDisc, PartialDisc};
use sor_machine::{Boot, BootOptions, RunState};
use sor_platform::cdvd::Disc;
use sor_render::{Renderer, Settings};

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) {
    let f = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("png header").write_image_data(rgba).expect("png data");
}

fn main() {
    let mut iso = None;
    let mut partial = None;
    // `--play GAME_FOLDER`: an installed game\ folder (every area's data).
    let mut play: Option<PathBuf> = None;
    let mut elf = None;
    let mut out = PathBuf::from("shots");
    let mut frames = 600u64;
    let mut every = 60u64;
    let mut presses: Vec<(u64, u16)> = Vec::new();
    // (from, frames, left x, left y): the left stick held over a span.
    let mut sticks: Vec<(u64, u64, u8, u8)> = Vec::new();
    let mut opts = BootOptions::default();
    let mut skip_events = false;
    let mut orbit = false;
    let mut first_person = false;
    // `--vr-hands hands|full`: VR hands held still in front of the head
    // (sor_machine::vr_physical), for a picture of the hands-only body or
    // the arms reaching.
    let mut vr_hands: Option<bool> = None;
    let mut snap_at: Option<u64> = None;
    let mut snap_test: Option<u64> = None;
    // Functions to watch (the menu probe): each frame they run is logged.
    let mut watch: Vec<u32> = Vec::new();
    let mut mods_dir: Option<PathBuf> = None;
    let mut difficulty: Option<sor_machine::difficulty::Level> = None;
    let mut difficulty_hooks = false;
    let mut instant_fades = false;
    // --parry LEVEL (sor_machine::parry: 0 off .. 3 strict).
    let mut parry: Option<u32> = None;
    // `--wide-cull W:T`: the shown view W times wider, T times taller.
    let mut wide_cull: Option<(f32, f32)> = None;
    // `--ram-dump F`: main RAM written to OUT/ram-F.bin after frame F.
    let mut ram_dumps: Vec<u64> = Vec::new();
    // PC button prompts (`--prompts kb|ps|xbox`) and output size.
    let mut prompts: Option<String> = None;
    // `--peek ADDR:LEN`: guest bytes printed whenever they change;
    // `--watch-dump LEN`: the first LEN bytes of each watched call's `this`.
    let mut peeks: Vec<(u32, u32)> = Vec::new();
    let mut watch_dump = 0u32;
    // `--poke-this FRAME:FUNC:OFF:VAL`: at FRAME, writes the 16-bit VAL
    // (hex) at OFF (hex) into the `this` a watched FUNC last ran with.
    let mut pokes: Vec<(u64, u32, u32, u16, bool)> = Vec::new();
    let mut last_this: std::collections::HashMap<u32, u32> = Default::default();
    let mut last_dump: std::collections::HashMap<(u32, u32), Vec<u8>> = Default::default();
    let mut display: Option<(u32, u32)> = None;
    let mut display_from = 0u64;
    // `--snap-in FILE.sorsnap`: start from a save-anywhere snapshot (game
    // and graphics state); frame numbers then go on from the snapshot's.
    let mut snap_in: Option<PathBuf> = None;
    // `--coop N`: N players (sor_machine::coop); `--warp F:AREA` (hex):
    // the debug tools' warp at frame F.
    let mut coop: Option<u8> = None;
    // (frame, area, door, scene).
    let mut warps: Vec<(u64, u16, u8, Option<i16>)> = Vec::new();
    let mut coop_join = false;
    // Player 2's pad: (from, frames, buttons, lx, ly).
    let mut pad2: Vec<(u64, u64, u16, u8, u8)> = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--iso" => iso = it.next().map(PathBuf::from),
            "--play" => play = it.next().map(PathBuf::from),
            "--partial" => partial = Some((PathBuf::from(it.next().expect("img")), PathBuf::from(it.next().expect("ranges")))),
            "--elf" => elf = it.next().map(|p| std::fs::read(p).expect("elf")),
            "--out" => out = it.next().map(PathBuf::from).expect("out"),
            "--frames" => frames = it.next().and_then(|v| v.parse().ok()).expect("frames"),
            "--snap-in" => snap_in = it.next().map(PathBuf::from),
            "--coop-join" => coop_join = true,
            "--parry" => parry = it.next().and_then(|v| v.parse().ok()),
            "--press2" => {
                let v = it.next().expect("--press2 F:HEX");
                let (a, b) = v.split_once(':').expect("--press2 F:HEX");
                pad2.push((a.parse().expect("frame"), 6, u16::from_str_radix(b, 16).expect("buttons"), 0x80, 0x80));
            }
            "--stick2" => {
                let v = it.next().expect("--stick2 F:LEN:LX:LY");
                let p: Vec<&str> = v.split(':').collect();
                pad2.push((p[0].parse().expect("frame"), p[1].parse().expect("len"), 0, u8::from_str_radix(p[2], 16).expect("lx"), u8::from_str_radix(p[3], 16).expect("ly")));
            }
            "--coop" => coop = it.next().and_then(|v| v.parse().ok()),
            "--warp" => {
                let v = it.next().expect("--warp F:AREA[:DOOR[:SCENE]]");
                let p: Vec<&str> = v.split(':').collect();
                assert!((2..=4).contains(&p.len()), "--warp F:AREA[:DOOR[:SCENE]]");
                warps.push((
                    p[0].parse().expect("warp frame"),
                    u16::from_str_radix(p[1], 16).expect("warp area (hex)"),
                    p.get(2).map_or(0, |d| d.parse().expect("warp door")),
                    p.get(3).map(|s| s.parse().expect("warp scene")),
                ));
            }
            "--every" => every = it.next().and_then(|v| v.parse().ok()).expect("every"),
            "--lenient" => opts.lenient = true,
            "--pc-boot" => opts.pc_boot = Some(Default::default()),
            "--skip-logos" => opts.pc_boot.get_or_insert_with(Default::default).skip_logos = true,
            "--skip-intro" => opts.pc_boot.get_or_insert_with(Default::default).skip_intro = true,
            "--save-dir" => opts.save_dir = it.next().map(Into::into),
            "--press" => {
                let v = it.next().expect("FRAME:HEX");
                let (f, b) = v.split_once(':').expect("FRAME:HEX");
                presses.push((f.parse().expect("frame"), u16::from_str_radix(b, 16).expect("hex")));
            }
            "--stick" => {
                let v = it.next().expect("FRAME:LEN:LX:LY");
                let p: Vec<&str> = v.split(':').collect();
                assert_eq!(p.len(), 4, "--stick FRAME:LEN:LX:LY (hex LX/LY)");
                sticks.push((
                    p[0].parse().expect("frame"),
                    p[1].parse().expect("len"),
                    u8::from_str_radix(p[2], 16).expect("lx"),
                    u8::from_str_radix(p[3], 16).expect("ly"),
                ));
            }
            "--skip-events" => skip_events = true,
            "--orbit" => orbit = true,
            "--first-person" => first_person = true,
            "--vr-hands" => vr_hands = it.next().map(|v| v != "full"),
            "--snap-at" => snap_at = it.next().and_then(|v| v.parse().ok()),
            "--snap-test" => snap_test = it.next().and_then(|v| v.parse().ok()),
            "--mods" => mods_dir = it.next().map(PathBuf::from),
            // The PC difficulty hooks, with LEVEL lit and the game's own
            // list not drawn (as reforged runs them).
            "--difficulty-hooks" => difficulty_hooks = true,
            "--instant-fades" => instant_fades = true,
            "--wide-cull" => {
                let v = it.next().expect("W:T");
                let (w, t) = v.split_once(':').expect("W:T");
                wide_cull = Some((w.parse().expect("W"), t.parse().expect("T")));
            }
            "--ram-dump" => ram_dumps.push(it.next().and_then(|v| v.parse().ok()).expect("frame")),
            "--difficulty" => {
                let v = it.next().expect("level");
                difficulty = Some(sor_machine::difficulty::Level::parse(&v).expect("--difficulty LEVEL"));
            }
            "--prompts" => prompts = it.next(),
            "--display-from" => display_from = it.next().and_then(|v| v.parse().ok()).expect("frame"),
            "--poke-this" => {
                let v = it.next().expect("FRAME:FUNC:OFF:VAL");
                let p: Vec<&str> = v.split(':').collect();
                let h = |x: &str| u32::from_str_radix(x.trim_start_matches("0x"), 16).expect("hex");
                // Two hex digits write one byte, more write two.
                pokes.push((p[0].parse().expect("frame"), h(p[1]), h(p[2]), h(p[3]) as u16, p[3].len() > 2));
            }
            "--watch-dump" => watch_dump = it.next().and_then(|v| v.parse().ok()).expect("len"),
            "--peek" => {
                let v = it.next().expect("ADDR:LEN");
                let (a, l) = v.split_once(':').expect("ADDR:LEN");
                peeks.push((u32::from_str_radix(a.trim_start_matches("0x"), 16).expect("hex"), l.parse().expect("len")));
            }
            "--display" => {
                let v = it.next().expect("WxH");
                let (w, h) = v.split_once('x').expect("WxH");
                display = Some((w.parse().expect("w"), h.parse().expect("h")));
            }
            "--watch" => watch.push(
                u32::from_str_radix(it.next().expect("HEXADDR").trim_start_matches("0x"), 16).expect("hex"),
            ),
            o => panic!("unknown argument {o}"),
        }
    }
    let disc: Box<dyn Disc + Send> = match (iso, partial) {
        (Some(p), _) => Box::new(FileDisc::open(&p).expect("iso")),
        (None, Some((i, r))) => Box::new(PartialDisc::open(&i, &r).expect("partial")),
        _ if play.is_some() => Box::new(sor_install::ExtractedDisc::open(play.as_deref().unwrap()).expect("--play folder")),
        _ => panic!("--iso, --partial or --play"),
    };
    std::fs::create_dir_all(&out).expect("out dir");
    let mut mods = mods_dir.map(|d| sor_mod::Mods::load(&d));
    let disc = match &mut mods {
        Some(m) => m.prepare_disc_with_elf(disc, elf.as_deref()),
        None => disc,
    };
    let mut boot = Boot::new(disc, elf, opts).expect("boot");
    if let (true, Some(m)) = (instant_fades, boot.machine()) {
        sor_machine::fades::install(m, sor_machine::fades::Handle::new(true));
    }
    if let (true, Some(m)) = (difficulty.is_some() || difficulty_hooks, boot.machine()) {
        let h: sor_machine::difficulty::Handle = Default::default();
        {
            let mut s = h.lock().expect("difficulty");
            s.highlight = difficulty;
            s.overlay = difficulty.is_some();
        }
        sor_machine::difficulty::install(m, h);
    }
    if let (Some((w, t)), Some(m)) = (wide_cull, boot.machine()) {
        let h = sor_machine::wide_cull::Handle::new();
        h.set(w, t);
        sor_machine::wide_cull::install(m, h);
    }
    // SOR_FX_OFF=name,name (classSCREFC ids, see sor_machine::screen_fx):
    // switch those screen effects off at their source; SOR_FX_LOG=1 prints
    // the effects the game draws and the effect draws the renderer finds.
    let fx_log = std::env::var_os("SOR_FX_LOG").is_some();
    let fx = (std::env::var_os("SOR_FX_OFF").is_some() || fx_log).then(sor_machine::screen_fx::Handle::new);
    if let (Some(h), Some(m)) = (&fx, boot.machine()) {
        let off = std::env::var("SOR_FX_OFF").unwrap_or_default();
        for k in sor_machine::screen_fx::Kind::ALL {
            if off.split(',').any(|n| n == k.name() || n == "all") {
                h.set_off(k, true);
            }
        }
        sor_machine::screen_fx::install(m, h.clone());
    }
    if let Some(m) = boot.machine() {
        sor_machine::fxforce::install_from_env(m);
        sor_machine::hud_census::install_from_env(m);
        // SOR_PC_HUD=1: the gameplay HUD drawn the PC way.
        sor_machine::native::hud::pc::install(m);
    }
    // SOR_PC_MOVIES=1: movies the PC way (decoder planes to the GPU, no
    // macroblocks in game memory); SOR_MOVIE_GAME=DIR (an installed `game`
    // folder): movies known by name, and DIR/movies-hd played when
    // SOR_HD_MOVIES=1.
    let movie_game = std::env::var_os("SOR_MOVIE_GAME").map(PathBuf::from);
    if let Some(m) = boot.machine() {
        m.pc_movies = std::env::var("SOR_PC_MOVIES").is_ok_and(|v| v == "1");
        if let Some(g) = &movie_game {
            let ids = sor_platform::mpeg::movie_ids(g);
            println!("movies known: {}", ids.len());
            m.plat.mpeg.movie_ids = std::sync::Arc::new(ids);
        }
    }
    let mut fx_last = String::new();
    if let (Some(md), Some(m)) = (&mut mods, boot.machine()) {
        md.install(m);
        print!("{}", md.report());
        md.write_report();
    }
    let vr_phys = vr_hands.map(|hands_only| {
        let h = sor_machine::vr_physical::Handle::default();
        h.set_sword(true);
        h.set_hands_only(hands_only);
        h.set_log(true);
        sor_machine::vr_physical::install(boot.machine().expect("machine"), h.clone());
        h
    });
    // SOR_PC_TERMS=FILE ("R1=Left Shift key" lines): the messages' button
    // words, as the game sets them for the device in use.
    if let Some(t) = std::env::var_os("SOR_PC_TERMS").and_then(|p| std::fs::read_to_string(p).ok()) {
        let t = t.lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.to_string(), b.replace("\\t", "\t"))).collect();
        boot.machine().expect("machine").set_pc_terms(Some(t));
    }
    // SOR_SUBS_FORCE=CALL:MSG[:LIST] (sor_machine::subtitles): shows a
    // message at that point, for pictures of text a snapshot does not show.
    if std::env::var_os("SOR_SUBS_FORCE").is_some() {
        sor_machine::subtitles::install(boot.machine().expect("machine"), Default::default());
    }
    if let Some(lv) = parry {
        let h = sor_machine::parry::Handle::default();
        h.set(sor_machine::parry::Timing::from_u32(lv));
        sor_machine::parry::install(boot.machine().expect("machine"), h);
    }
    // SOR_COOP_TITLE=1: the title's "Co-op" line (its sprite skipped; the
    // word is the host's, not drawn here).
    let _coop_title = std::env::var_os("SOR_COOP_TITLE").map(|_| {
        let h = sor_machine::coop_title::install(boot.machine().expect("machine"));
        h.lock().expect("title").enabled = true;
        h
    });
    // SOR_TITLE_SCREEN=1: the PC title (the game's title sprites hidden;
    // what it would draw is printed when it changes).
    let title_screen = std::env::var_os("SOR_TITLE_SCREEN").map(|_| {
        let h = sor_machine::title_screen::install(boot.machine().expect("machine"));
        sor_machine::title_screen::lock(&h).enabled = true;
        h
    });
    // SOR_PAUSE_SCREEN=1: the PC pause menu (the game's list hidden; what
    // it would draw is printed when it changes).
    let pause_screen = std::env::var_os("SOR_PAUSE_SCREEN").map(|_| {
        let h = sor_machine::pause_screen::install(boot.machine().expect("machine"));
        sor_machine::pause_screen::lock(&h).enabled = true;
        h
    });
    let mut pages: Option<Vec<sor_machine::arena_file::Item>> = None;
    let mut pause_last = String::new();
    let mut title_last = String::new();
    let coop_h = coop.map(|n| {
        let h = sor_machine::coop::install(boot.machine().expect("machine"));
        let mut st = h.lock().expect("coop");
        st.want = n;
        st.join_now = coop_join;
        // SOR_COOP_CHARS=HEX,HEX.. (slots 1..): PL_ENTRY ids (0 Agrippa, 10 Octavianus).
        if let Ok(v) = std::env::var("SOR_COOP_CHARS") {
            for (i, c) in v.split(',').enumerate().take(3) {
                st.chars[i + 1] = u16::from_str_radix(c.trim(), 16).ok();
            }
        }
        // SOR_COOP_GEARS=HSX,HSX.. (slots 0..): helmet, shoulder guard,
        // shield per player, one digit each (index in coop::GEAR + 1, 0 none).
        if let Ok(v) = std::env::var("SOR_COOP_GEARS") {
            for (i, c) in v.split(',').enumerate().take(4) {
                for (j, d) in c.trim().chars().take(3).enumerate() {
                    st.gear[i][j] = d.to_digit(10).unwrap_or(0) as u8;
                }
            }
        }
        // BOOT_SHOT_SPLIT=1: split screen (camera on player 1, nothing
        // culled by the game's view); saved frames also as fNNNNN-split.png.
        st.split = std::env::var_os("BOOT_SHOT_SPLIT").is_some();
        drop(st);
        h
    });
    let split_shots = coop_h.as_ref().is_some_and(|h| h.lock().expect("coop").split);
    if split_shots {
        let cull = sor_machine::wide_cull::Handle::new();
        cull.set_all(true);
        sor_machine::wide_cull::install(boot.machine().expect("machine"), cull);
    }
    // SOR_COOP_TINT=RRGGBB[,RRGGBB..] (players 1..4), SOR_COOP_TINT_PARTS=HEX
    // (part mask): armour colours.
    let _look = std::env::var("SOR_COOP_TINT").ok().map(|v| {
        let h = sor_machine::coop_look::install(boot.machine().expect("machine"));
        let mut s = sor_machine::coop_look::lock(&h);
        for (k, c) in v.split(',').take(4).enumerate() {
            if let Ok(x) = u32::from_str_radix(c, 16) {
                s.colour[k] = Some([(x >> 16 & 255) as f32 / 255.0, (x >> 8 & 255) as f32 / 255.0, (x & 255) as f32 / 255.0]);
            }
        }
        s.parts = std::env::var("SOR_COOP_TINT_PARTS").ok().and_then(|m| u64::from_str_radix(&m, 16).ok()).unwrap_or(u64::MAX);
        drop(s);
        h
    });
    // SOR_COOP_MODE=waves + SOR_TRIAL=SEED [SOR_TRIAL_GIVE=1:Quiver,..]:
    // Gladiator's Trial (log printed each frame).
    let coop_mode = std::env::var_os("SOR_COOP_MODE").map(|_| {
        let h = sor_machine::coop_modes::install(boot.machine().expect("machine"));
        h.lock().expect("mode").mode = sor_machine::coop_modes::Mode::Waves;
        h
    });
    let mix = coop_mode.clone().and_then(|modes| sor_machine::arena_mix::from_env(boot.machine().expect("machine"), modes));
    let trial = std::env::var("SOR_TRIAL").ok().and_then(|v| {
        let h = sor_machine::trial::install(boot.machine().expect("machine"), coop_mode.clone()?);
        let mut s = sor_machine::trial::lock(&h);
        s.start(v.parse().unwrap_or(1));
        s.test_auto = std::env::var("SOR_TRIAL_AUTO").ok().and_then(|v| v.parse().ok());
        for g in std::env::var("SOR_TRIAL_GIVE").unwrap_or_default().split(',').filter(|g| !g.is_empty()) {
            let (p, n) = g.split_once(':').unwrap_or(("1", g));
            let p = p.trim().parse::<usize>().unwrap_or(1).clamp(1, 4) - 1;
            if let Some(a) = sor_machine::trial::Ability::parse(n) {
                s.test_give.push((p, a));
            }
        }
        drop(s);
        Some(h)
    });
    // SOR_ARENA_FILE=F: an Arena Maker file (sor_machine::arena_maker).
    let maker = sor_machine::arena_maker::from_env(boot.machine().expect("machine"));
    if std::env::var("SOR_ARENA_TIPS").is_ok_and(|v| v == "0") {
        sor_machine::arena_tips::install(boot.machine().expect("machine")).0.set(true);
    }
    // SOR_DEBUG_START=AREA (hex): the next new game starts there.
    let start_area = std::env::var("SOR_DEBUG_START").ok().and_then(|v| u16::from_str_radix(&v, 16).ok());
    if !warps.is_empty() || start_area.is_some() {
        let h = sor_machine::debug::install(boot.machine().expect("machine"));
        h.lock().expect("debug").start = start_area.map(|area| sor_machine::debug::Place { area, ..Default::default() });
    }
    let mut fe_state = None;
    if let Some(p) = &snap_in {
        let (game, fes) = read_sorsnap(p);
        boot.restore(&game).expect("snapshot restore");
        fe_state = Some(fes);
        println!("SNAPSHOT loaded {}, next frame {}", p.display(), boot.frames);
    }
    let table = sor_vu1::ProgramTable::from_ram(&boot.machine().expect("machine").ram.main);
    println!("VU1 programs recognised: {}", table.len());
    let mut fe = sor_gfx::Frontend::new(table);
    if let Some(s) = &fe_state {
        fe.load_state(s).expect("front-end restore");
    }
    // The output size applies from `--display-from F` on (rendering every
    // frame at full size is slow on a software adapter).
    let mut settings = Settings::default();
    // BOOT_SHOT_SHARP=1: the PS2 texture sampling (no smooth-texture mips),
    // for exact native-vs-GS comparisons.
    settings.smooth_textures = std::env::var_os("BOOT_SHOT_SHARP").is_none();
    // BOOT_SHOT_FX=original: draw the game's full-screen effects as it did
    // (they are off by default on PC).
    if std::env::var("BOOT_SHOT_FX").as_deref() == Ok("original") {
        settings.effects = sor_render::effects::Effects::ALL_ON;
    }
    // BOOT_SHOT_FX=modern: every effect as the PC's modern version (the
    // native post chain).
    if std::env::var("BOOT_SHOT_FX").as_deref() == Ok("modern") {
        settings.modern_effects = sor_render::effects::Effects::ALL_ON;
    }
    // BOOT_SHOT_HUD_ART=1: the life-bar frame from vector art (Modern HUD).
    if std::env::var("BOOT_SHOT_HUD_ART").as_deref() == Ok("1") {
        settings.hud_art = true;
    }
    // BOOT_SHOT_CRISP=0: the game's own text (crisp text is the default).
    if std::env::var("BOOT_SHOT_CRISP").as_deref() == Ok("0") {
        settings.crisp_text = false;
    }
    // BOOT_SHOT_ITEMS=0: the game's own item pictures and coin.
    if std::env::var("BOOT_SHOT_ITEMS").as_deref() == Ok("0") {
        settings.item_art = false;
    }
    // BOOT_SHOT_UPSCALE=1: FSR 1 at Performance (half size), as an
    // upscaler on the PC (needs --display and SOR_PC_FRAME=1).
    let upscale = std::env::var("BOOT_SHOT_UPSCALE").as_deref() == Ok("1");
    // BOOT_SHOT_ASPECT=W:H: widescreen at that aspect (with --display).
    if let Some((w, h)) = std::env::var("BOOT_SHOT_ASPECT").ok().and_then(|v| {
        let (w, h) = v.split_once(':')?;
        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
    }) {
        settings.widescreen = true;
        settings.aspect = w / h;
    }
    let quick: Option<u64> = std::env::var("BOOT_SHOT_QUICK").ok().and_then(|v| v.parse().ok());
    let mut r = Renderer::new(settings).expect("renderer");
    if upscale {
        r.set_anti_aliasing(sor_render::AntiAliasing::Fsr1);
        r.set_upscale_quality(sor_render::UpscaleQuality::Performance);
    }
    r.set_hd_movies(std::env::var("SOR_HD_MOVIES").is_ok_and(|v| v == "1"), movie_game.as_ref().map(|g| g.join("movies-hd")));
    // BOOT_SHOT_VIEW=normal|tint|wire|overdraw|only:N|hide:N (N = position
    // in debug_draws::Class::all()): the debug tools' picture views, with
    // each saved frame's draw list written beside its picture.
    let draw_debug = std::env::var("BOOT_SHOT_VIEW").ok().map(|v| {
        use sor_render::debug_draws::{Class, DrawDebug, View};
        let link = DrawDebug::default();
        {
            let mut c = link.config.lock().expect("config");
            c.capture = true;
            let class = |n: &str| Class::all()[n.parse::<usize>().expect("class number")];
            match v.split_once(':') {
                Some(("only", n)) => c.view = View::Isolate(class(n)),
                Some(("hide", n)) => c.hidden_classes = class(n).bit(),
                _ => {
                    c.view = match v.as_str() {
                        "tint" => View::Tint,
                        "wire" => View::Wire,
                        "overdraw" => View::Overdraw,
                        _ => View::Normal,
                    }
                }
            }
        }
        r.set_draw_debug(Some(link.clone()));
        link
    });
    // SOR_WIDE_ART=DIR: 16:9 versions of the game's full-screen pictures.
    if let Some(d) = std::env::var_os("SOR_WIDE_ART") {
        r.set_wide_art(Some(Box::new(sor_mod::wideart::WideArtDir::new(std::path::Path::new(&d), false))));
    }
    // SOR_LOSE=FRAME:MODE:REASON[:ARG]: leave the area as a loss at FRAME (mode 2 =
    // the player fell, 13 = failed; REASON picks the Game Over words, 0 =
    // Agrippa's own fall), as the game's scripts do.
    let lose: Option<Vec<u64>> = std::env::var("SOR_LOSE").ok().map(|v| v.split(':').map(|x| x.parse().expect("SOR_LOSE F:MODE:REASON")).collect());
    if let Some(md) = &mods {
        r.set_texture_replacer(md.texture_replacer());
    }
    {
        use sor_render::prompts::{Prompt, PromptSet};
        let k = |s: &str| Prompt::Key(s.into());
        let f = |s: &str, c: [u8; 3]| Prompt::Face(s.into(), c);
        r.set_prompts(match prompts.as_deref() {
            None => None,
            Some("ps") => Some(PromptSet::playstation()),
            Some("kb") => Some(PromptSet { cross: k("Space"), circle: k("Z"), square: Prompt::Mouse(0), triangle: Prompt::Mouse(1), start: k("Esc"), r2: k("R"), l1: k("Q"), r1: k("Shift"), title: "Press Enter".into() }),
            Some("xbox") => Some(PromptSet {
                cross: f("A", [118, 196, 92]),
                circle: f("A", [118, 196, 92]),
                square: f("X", [92, 152, 236]),
                triangle: f("B", [232, 92, 82]),
                start: Prompt::Tab("Menu".into()),
                r2: Prompt::Tab("RT".into()),
                l1: Prompt::Tab("LB".into()),
                r1: Prompt::Tab("RB".into()),
                title: "Press Menu".into(),
            }),
            Some(o) => panic!("--prompts kb|ps|xbox, not {o}"),
        });
    }
    // Snapshot test (game and front end): at the first frame >= snap_at a
    // snapshot can be taken, take one; run snap_test frames, load it, run
    // them again and compare the GS output frame by frame.
    let mut taken: Option<(u64, Vec<u8>, Vec<u8>)> = None;
    let mut first: Vec<u64> = Vec::new();
    let mut second: Vec<u64> = Vec::new();
    let mut replaying = false;
    let mut f: u64 = if snap_in.is_some() { boot.frames } else { 0 };
    while f < frames {
        if let Some(m) = boot.machine() {
            for &(_, area, door, scene) in warps.iter().filter(|w| w.0 == f) {
                let p = sor_machine::debug::Place { area, door, scene, ..Default::default() };
                println!("WARP f{f} area {area:03x}: {}", sor_machine::debug::warp(m, p));
            }
        }
        if let Some(h) = &coop_h {
            for l in h.lock().expect("coop").log.drain(..) {
                println!("f{f} {l}");
            }
        }
        if f == display_from && display.is_some() {
            r.set_output(display);
        }
        if let Some(m) = boot.machine() {
            let buttons = presses.iter().filter(|p| p.0 <= f && f < p.0 + 6).fold(0u16, |a, p| a | p.1);
            let mut input = sor_platform::pad::PadInput { buttons, ..Default::default() };
            for &(from, len, lx, ly) in &sticks {
                if from <= f && f < from + len {
                    input.sticks[2] = lx;
                    input.sticks[3] = ly;
                }
            }
            // As reforged does while Start is held: skip in-engine scenes.
            m.skip_event = skip_events && buttons & 0x800 != 0;
            if orbit || first_person {
                m.orbit = Some(sor_machine::OrbitIn::default());
            }
            m.first_person = first_person;
            m.plat.pads.set_input(0, input);
            if !pad2.is_empty() {
                let mut in2 = sor_platform::pad::PadInput::default();
                for &(from, len, b, lx, ly) in &pad2 {
                    if from <= f && f < from + len {
                        in2.buttons |= b;
                        if (lx, ly) != (0x80, 0x80) {
                            in2.sticks[2] = lx;
                            in2.sticks[3] = ly;
                        }
                    }
                }
                m.plat.pads.set_player_input(1, in2);
            }
            for &(pf, func, off, val, wide) in &pokes {
                if pf == f {
                    if let Some(&this) = last_this.get(&func) {
                        let a = this.wrapping_add(off);
                        m.ram.wr(a, val as u8);
                        if wide {
                            m.ram.wr(a.wrapping_add(1), (val >> 8) as u8);
                        }
                        println!("POKE f{f} {a:#x} = {val:#x}");
                    } else {
                        println!("POKE f{f}: {func:#x} has not run");
                    }
                }
            }
            m.menu.watch.clone_from(&watch);
            m.menu.calls.clear();
            m.menu.seen = None;
        }
        if let Some(h) = &vr_phys {
            use sor_machine::vr_physical::{Input, Pose};
            // Hands at chest height in front, grips pointing forward.
            let q = [0.0, 0.0, 0.0, 1.0];
            h.feed(Some(Input {
                head: Some(Pose { pos: [0.0; 3], rot: q }),
                hands: [Some(Pose { pos: [-0.22, -0.12, -0.5], rot: q }), Some(Pose { pos: [0.22, -0.12, -0.5], rot: q })],
                grip: [0.0; 2],
                units_per_metre: 100.0,
            }));
        }
        let o = boot.frame();
        if let Some(h) = &vr_phys {
            for l in h.take_log() {
                println!("VRP f{f} {l}");
            }
        }
        if ram_dumps.contains(&(f as u64)) {
            if let Some(m) = boot.machine() {
                let b: Vec<u8> = (0..0x0200_0000u32).map(|a| m.ram.rd(a)).collect();
                std::fs::write(out.join(format!("ram-{f}.bin")), b).expect("ram dump");
            }
        }
        if let (Some(l), Some(m)) = (lose.as_deref().filter(|l| l[0] == f), boot.machine()) {
            m.ram.wr(0x4be2f8, l[1] as u8);
            m.ram.wr(0x4be2f9, l[2] as u8);
            // The fourth number is the event's own argument: the shop
            // (1 to 8) for mode 5, reason 9 in the market (area 0d1).
            if let Some(&a) = l.get(3) {
                m.ram.wr(0x4be2fe, a as u8);
            }
            let b = m.ram.rd(0x4ea16d);
            m.ram.wr(0x4ea16d, b | 0x08);
            println!("LOSE f{f}: mode {} reason {}", l[1], l[2]);
        }
        if !watch.is_empty() {
            if let Some(m) = boot.machine() {
                let mut seen: Vec<u32> = m.menu.calls.iter().map(|c| c.0).collect();
                seen.dedup();
                if !seen.is_empty() {
                    let s: Vec<String> = seen.iter().map(|a| format!("{a:#x}")).collect();
                    println!("WATCH f{f} {}", s.join(" "));
                }
                let calls = m.menu.calls.clone();
                for c in &calls {
                    last_this.insert(c.0, c.1);
                }
                let mut regions: Vec<(u32, u32)> = peeks.clone();
                if watch_dump > 0 {
                    for c in &calls {
                        if !regions.contains(&(c.1, watch_dump)) {
                            regions.push((c.1, watch_dump));
                        }
                    }
                }
                for (a, l) in regions {
                    let b: Vec<u8> = (0..l).map(|i| m.ram.rd(a.wrapping_add(i))).collect();
                    if last_dump.get(&(a, l)) != Some(&b) {
                        let who = calls.iter().find(|c| c.1 == a).map_or(String::new(), |c| format!(" ({:#x})", c.0));
                        let hex: Vec<String> = b.chunks(4).map(|w| w.iter().map(|x| format!("{x:02x}")).collect()).collect();
                        println!("PEEK f{f} {a:#x}{who}: {}", hex.join(" "));
                        last_dump.insert((a, l), b);
                    }
                }
                if let Some(c) = m.menu.seen {
                    println!("INPUT f{f} caller {:#x} this {:#x} cursor {} min {} max {}", c.caller, c.caller_this, c.cursor, c.min, c.max);
                }
            }
        }
        if std::env::var("BOOT_SHOT_DUMP").ok().and_then(|v| v.parse::<u64>().ok()) == Some(f) {
            for (i, p) in o.packets.iter().enumerate() {
                let path = out.join(format!("pk{f}_{i}_{:?}.bin", p.channel));
                std::fs::write(&path, &p.data).expect("dump");
                println!("dumped {} ({} bytes, {:?})", path.display(), p.data.len(), p.end);
            }
        }
        fe.apply_writes(&o.writes);
        // Native renderer (SOR_NATIVE): claims to the front end, items to
        // the renderer, as the game does.
        if let Some((nf, claims)) = o.native.clone() {
            fe.native.retire_before(nf.frame.saturating_sub(8));
            for (owner, ranges) in claims {
                fe.native.claim(owner, ranges);
            }
            r.add_native(nf);
        }
        if let Some(h) = &maker {
            let mut s = sor_machine::arena_maker::lock(h);
            for l in s.log.drain(..) {
                println!("f{f} {l}");
            }
            // SOR_ARENA_EDIT with --every N: the next wave after each
            // picture (a wave a page).
            if let (Some(_), Some(a)) = (s.editing, s.arena.clone()) {
                let page = ((f + 1) / every) as usize;
                s.editing = Some(page % a.waves.len());
                // SOR_ARENA_ITEMS=1: one item a page.
                if std::env::var_os("SOR_ARENA_ITEMS").is_some() && (f + 1) % every == 0 {
                    let all = pages.get_or_insert_with(|| a.items.clone());
                    let mut one = (*a).clone();
                    one.items = vec![all[page % all.len()]];
                    println!("page f{f}: {:?}", one.items[0].what);
                    s.set(one, Some(0));
                }
            }
        }
        if let Some(h) = &trial {
            for l in sor_machine::trial::lock(h).log.drain(..) {
                println!("f{f} {l}");
            }
        }
        if let Some(h) = &mix {
            for l in sor_machine::arena_mix::lock(h).log.drain(..) {
                println!("f{f} {l}");
            }
        }
        fe.submit(&o.packets);
        let field = boot.machine().map_or(0, |m| m.plat.hw.field() as u8);
        fe.vsync(field);
        let cmds = fe.take_commands();
        if let (true, Some(h)) = (fx_log, &fx) {
            let seen: Vec<&str> = h.take_seen().iter().map(|k| k.name()).collect();
            let mut found: Vec<String> = Vec::new();
            for c in &cmds {
                if let sor_gs::Command::Draw(d) = c {
                    if let Some(e) = sor_render::effects::classify(d) {
                        let n = e.name().to_string();
                        if !found.contains(&n) {
                            found.push(n);
                        }
                    }
                }
            }
            let line = format!("game [{}] draws [{}]", seen.join(" "), found.join(" "));
            if line != fx_last {
                println!("FX f{f}: {line}");
                fx_last = line;
            }
        }
        if let Some(h) = &title_screen {
            let s = sor_machine::title_screen::lock(h);
            let line = format!("{:?} fade {:.2} {:08x?}", s.view, s.fade, s.fade_raw);
            if line != title_last {
                println!("TITLE f{f}: {line}");
                title_last = line;
            }
        }
        if let Some(h) = &pause_screen {
            let line = format!("{:?}", sor_machine::pause_screen::lock(h).view);
            if line != pause_last {
                println!("PAUSE f{f}: {line}");
                pause_last = line;
            }
        }
        if std::env::var_os("BOOT_SHOT_LOG").is_some() {
            let draws = cmds.iter().filter(|c| matches!(c, sor_gs::Command::Draw(_))).count();
            let writes = cmds.len() - draws;
            let pr = &fe.gs.priv_regs;
            println!(
                "f{f}: pk {} (gif {} vif1 {}) draws {draws} other {writes} pmode {:x} dispfb {:x?} display {:x?}",
                o.packets.len(),
                o.packets.iter().filter(|p| p.channel == sor_platform::hw::Channel::Gif).count(),
                o.packets.iter().filter(|p| p.channel == sor_platform::hw::Channel::Vif1).count(),
                pr.pmode, pr.dispfb, pr.display
            );
        }
        if split_shots {
            r.before_frame(&cmds);
        }
        // BOOT_SHOT_QUICK=N: only the N frames up to each saved one are
        // drawn (the front end still runs them all).
        if quick.is_some_and(|n| every - 1 - f % every >= n) {
            f += 1;
            continue;
        }
        r.execute(&cmds, &fe.gs.mem);
        let tex = r.present(&fe.gs.priv_regs, &fe.gs.mem);
        if split_shots && f % every == every - 1 {
            r.keep_frame(cmds.clone(), fe.gs.mem.clone(), fe.gs.priv_regs);
            let views = coop_h.as_ref().map(|h| h.lock().expect("coop").views.clone()).unwrap_or_default();
            r.set_split(sor_render::split_views(&views));
            println!("split f{f}: views {views:?}");
            for (alpha, tag) in [(1.0, "split"), (0.5, "split-half")] {
                if let Some(t) = r.replay(alpha) {
                    let (w, h, px) = r.read_rgba(&t);
                    write_png(&out.join(format!("f{f:05}-{tag}.png")), w, h, &px);
                }
            }
            r.set_split(Vec::new());
        }
        if f % every == every - 1 {
            match tex {
                Some(t) => {
                    let (w, h, px) = r.read_rgba(&t);
                    let p = out.join(format!("f{f:05}.png"));
                    write_png(&p, w, h, &px);
                    if let Some(link) = &draw_debug {
                        let rep = link.report.lock().expect("report").clone();
                        let mut t = format!("# frame {} display {:?}\n", rep.frame, rep.display);
                        for (c, n) in &rep.counts {
                            t += &format!("#   {:<24} {n}\n", c.name());
                        }
                        for d in &rep.draws {
                            t += &d.line();
                            t.push('\n');
                        }
                        let _ = std::fs::write(p.with_extension("draws.txt"), t);
                    }
                    println!("frame {f}: {} cmds -> {}", cmds.len(), p.display());
                }
                None => println!("frame {f}: display off"),
            }
            // BOOT_SHOT_RAMHASH: a hash of main RAM, to check that a
            // renderer option leaves the game's state bit-for-bit the same.
            if std::env::var_os("BOOT_SHOT_RAMHASH").is_some() {
                if let Some(m) = boot.machine() {
                    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                    for w in m.ram.main.chunks_exact(8) {
                        h = (h ^ u64::from_le_bytes(w.try_into().expect("8 bytes"))).wrapping_mul(0x0100_0000_01b3);
                    }
                    println!("RAMHASH f{f} {h:016x}");
                }
            }
        }
        if boot.state != RunState::Running {
            println!("stopped at frame {f}: {:?}", boot.state);
            break;
        }
        if let Some((s, _, _)) = &taken {
            if f > *s {
                use std::hash::Hasher;
                let mut h = std::collections::hash_map::DefaultHasher::new();
                h.write(&fe.gs.mem.bytes);
                h.write(format!("{cmds:?}").as_bytes());
                if replaying { second.push(h.finish()) } else { first.push(h.finish()) }
            }
        }
        if taken.is_none() && snap_at.is_some_and(|a| f >= a) {
            match boot.snapshot() {
                Ok(d) => {
                    println!("SNAPSHOT taken after frame {f}");
                    taken = Some((f, d, fe.save_state()));
                }
                Err(e) => println!("SNAPSHOT not at frame {f}: {e}"),
            }
        }
        if let (Some(k), Some((s, d, fs))) = (snap_test, &taken) {
            if f == s + k {
                if !replaying {
                    boot.restore(d).expect("restore");
                    fe.load_state(fs).expect("front-end restore");
                    replaying = true;
                    f = s + 1;
                    continue;
                }
                match first.iter().zip(&second).position(|(a, b)| a != b) {
                    None => println!("SNAPSHOT-TEST PASS: GS output identical for {k} frames"),
                    Some(i) => println!("SNAPSHOT-TEST FAIL: GS output differs from frame {}", s + 1 + i as u64),
                }
                break;
            }
        }
        f += 1;
    }
    println!("{:?}", fe.stats);
}

/// A `.sorsnap` (as app/reforged/src/snapshots.rs writes it): the game
/// part and the graphics front end's part.
fn read_sorsnap(p: &std::path::Path) -> (Vec<u8>, Vec<u8>) {
    use std::io::Read;
    let file = std::fs::read(p).expect("snapshot file");
    const HEADER: usize = 8 + 4 + 4 + 8 + 8 + 4 + 8;
    assert!(file.starts_with(b"SORSNAP1") && file.len() > HEADER, "not a .sorsnap");
    let len = u64::from_le_bytes(file[36..44].try_into().expect("len"));
    let mut body = Vec::new();
    flate2::read::DeflateDecoder::new(&file[HEADER..]).take(len).read_to_end(&mut body).expect("snapshot body");
    let part = |at: usize| {
        let n = u32::from_le_bytes(body[at..at + 4].try_into().expect("part")) as usize;
        (at + 4, at + 4 + n)
    };
    let (a, b) = part(0);
    let (c, d) = part(b);
    (body[a..b].to_vec(), body[c..d].to_vec())
}
